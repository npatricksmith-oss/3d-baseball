//! Statistics as pure functions of the event log (PLAN §4.3, data-formats §4). Nothing here
//! looks at the simulation; it reads only the verified log.

mod earned;
pub mod errors;
pub mod game;
pub mod line;
pub mod rates;
pub mod running;
pub mod scorer;
mod scorer_v1;
pub mod streak;
pub mod tracking;

use bb_schema::ev::{self, EventBody};
use bb_schema::log::{self, LogError};

/// Runners in the order they reached, each with a pitcher (side, line index).
#[derive(Default)]
struct RunCharges(Vec<(u16, (usize, usize))>);

impl RunCharges {
    fn remove(&mut self, runner: u16) -> Option<(usize, usize)> {
        let i = self.0.iter().position(|&(id, _)| id == runner)?;
        Some(self.0.remove(i).1)
    }

    /// OBR 9.16(g): on a choice the runners move up in line, but the pitchers
    /// keep their places. Do this before processing any runs on the same play.
    fn replace_on_choice(&mut self, play: ev::PlayRecord<'_>, ruling: Option<scorer::PlayRuling>) {
        let outs = play.events().into_iter().flat_map(|events| events.iter());
        let outs: Vec<u16> = outs
            .filter_map(|e| e.body_as_runner_out())
            .map(|o| o.runner())
            .collect();
        self.replace_on_choice_of(&outs, ruling);
    }

    fn replace_on_choice_of(&mut self, outs: &[u16], ruling: Option<scorer::PlayRuling>) {
        let Some(ruling) = ruling.filter(|r| r.outcome == scorer::Outcome::FieldersChoice) else { return };
        // Skip every retired runner, then add the batter just once. Move only
        // runner IDs so the earliest pitchers remain responsible in order.
        let mut kept = 0;
        for i in 0..self.0.len() {
            let runner = self.0[i].0;
            if !outs.contains(&runner) {
                self.0[kept].0 = runner;
                kept += 1;
            }
        }
        if kept < self.0.len() {
            self.0[kept].0 = ruling.batter;
            self.0.truncate(kept + 1);
        }
    }

    fn reach(&mut self, runner: u16, pitcher: (usize, usize)) {
        // A choice may already have put this batter in the last slot.
        if !self.0.iter().any(|&(id, _)| id == runner) {
            self.0.push((runner, pitcher));
        }
    }
}

/// A throw from the rubber has its own record, with no pitch.
fn is_pickoff(play: &ev::PlayRecord) -> bool {
    play.events().is_some_and(|events| events.iter().any(|e| e.body_as_throw().is_some_and(|t| t.thrower() & 0x7f == 1))
        && !events.iter().any(|e| e.body_type() == EventBody::PitchReleased))
}

/// A running error can award home to someone other than the throw's
/// target. Match the actual advance, including both legs of a steal
/// followed by an overthrow. Full inning reconstruction awaits A17.
fn scored_on_error(play: &ev::PlayRecord, runner: u16) -> bool {
    play.events().is_some_and(|events| {
        events.iter().filter_map(|e| e.body_as_runner_advanced()).any(|a| {
            a.runner() == runner && a.to_base() == 4 && a.cause() == ev::AdvanceCause::Error
        })
    })
}

/// Per-team batting line derived from the log.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TeamLine {
    pub errors: u32,
    pub sb: u32,
    pub cs: u32,
    pub pickoffs: u32,
    pub runs: u32,
    pub pa: u32,
    pub ab: u32,
    pub h: u32,
    pub singles: u32,
    pub doubles: u32,
    pub triples: u32,
    pub rbi: u32,
    pub sf: u32,
    pub sh: u32,
    /// Reached on a fielder's choice (an at-bat without a hit).
    pub fc: u32,
    pub undetermined: u32,
    /// At-bats ended by a base awarded on a thrown ball out of play: no hit, and not yet
    /// ruled an error (rules-spec §10.2).
    pub thrown_award: u32,
    pub k: u32,
    pub bb: u32,
    pub hbp: u32,
    pub hr: u32,
    /// Plate appearances ending on a batted ball (to be split by the official scorer).
    pub batted: u32,
    pub pitches_seen: u32,
    pub left_on_base: u32,
}

/// One player's batting line, with who he is from the log header's roster (data-formats
/// §2.4). Batting statistics are derived by the log-backed scorer (rules-spec §10).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BatterLine {
    pub sb: u32,
    pub cs: u32,
    pub pickoffs: u32,
    /// The id he bats and runs under.
    pub agent: u16,
    /// His league id (data-formats §2.1), from the roster; 0 if the log gave none.
    pub player_id: u32,
    /// Full name, given name first.
    pub name: String,
    pub family: String,
    pub number: u8,
    /// Fielding position, scorer's numbering 1–9.
    pub position: u8,
    /// Place in the batting order, 1–9.
    pub batting_order: u8,
    /// The side he bats from and the hand he throws with: 'L', 'R', or 'S' for a switch
    /// hitter ('?' if the log gave none).
    pub bats: char,
    pub throws: char,
    pub pa: u32,
    pub runs: u32,
    pub ab: u32,
    pub h: u32,
    pub singles: u32,
    pub doubles: u32,
    pub triples: u32,
    pub rbi: u32,
    pub sf: u32,
    pub sh: u32,
    /// Reached on a fielder's choice (an at-bat without a hit).
    pub fc: u32,
    pub undetermined: u32,
    /// At-bats ended by a base awarded on a thrown ball out of play: no hit, and not yet
    /// ruled an error (rules-spec §10.2).
    pub thrown_award: u32,
    pub k: u32,
    pub bb: u32,
    pub hbp: u32,
    pub hr: u32,
    /// Plate appearances ending on a batted ball (to be split by the official scorer).
    pub batted: u32,
}

impl BatterLine {
    /// The scorer's abbreviation of his position ("SS"), or "" if the log gave none.
    pub fn position_code(&self) -> &'static str {
        ["", "P", "C", "1B", "2B", "3B", "SS", "LF", "CF", "RF", "DH", "PH", "PR"].get(self.position as usize).copied().unwrap_or("")
    }
}

/// One pitcher's line: who he is (from the roster in the log's header) and his work, read
/// from the events while he was on the mound (rules-spec §10.6–§10.7).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PitcherLine {
    pub sb: u32,
    pub cs: u32,
    pub pickoffs: u32,
    /// The id he fields under (the event's `pitcher`).
    pub agent: u16,
    /// His league id (data-formats §2.1), from the roster; 0 if the log gave none.
    pub player_id: u32,
    /// Full name, given name first; empty if the log's roster has no pitcher for his side.
    pub name: String,
    pub family: String,
    pub number: u8,
    pub pitches: u32,
    /// The game's starting pitcher of his side.
    pub starter: bool,
    /// Outs made while he pitched (innings pitched × 3).
    pub outs: u32,
    /// Batters faced: plate appearances charged to him (OBR 9.16(h): a walk after a change
    /// in a hitter's count goes to the pitcher who left).
    pub bf: u32,
    pub h: u32,
    /// Runs charged to him, including inherited runs in pitching order (OBR 9.16(g)).
    pub r: u32,
    /// Earned runs. Equal to `r` until the scorer charges errors (A17, rules-spec §10.6).
    pub er: u32,
    pub bb: u32,
    pub k: u32,
    pub hr: u32,
    pub hbp: u32,
    /// Runners on base when he came in, and how many of them scored.
    pub inherited: u32,
    pub inherited_scored: u32,
    /// 'W', 'L' or 'S' (OBR 9.17, 9.19), or ' '.
    pub decision: char,
    /// A hold (unofficial; rules-spec §10.7).
    pub hold: bool,
}

/// One pitcher's stint as the decisions need it: the score and bases when he came in.
#[derive(Clone, Copy, Debug, Default)]
struct Stint {
    /// His side's lead when he came in, and the least it was while he pitched.
    lead_in: i32,
    lead_min: i32,
    /// Runners on base when he came in.
    on_base: u32,
    /// His side's lead when he left (or at the end).
    lead_out: i32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GameWeather {
    /// Missing on reference and pre-catalogue games, including those at altitude.
    pub park_index: Option<u16>,
    pub wind_mph: u8,
    pub toward_deg: u16,
    pub temp_f: i16,
    pub humidity_pct: u8,
    pub elevation_ft: i16,
    pub rain: bool,
    /// First pitch, minutes after midnight by the park's clock (0: not known), the league day
    /// (1 = April 1; 0: not known) and whether the sun is out.
    pub first_pitch_min: u16,
    pub league_day: u16,
    pub sunny: bool,
    /// Milligrams per cubic metre. The log retains the full double in kg/m³.
    pub density_mg_m3: u32,
}

impl GameWeather {
    pub fn read(header: ev::LogHeader<'_>) -> Option<Self> {
        let p = header.config()?.park()?;
        Some(Self {
            park_index: p
                .name()
                .filter(|name| !name.is_empty())
                .map(|_| p.park_id()),
            wind_mph: p.wind_mph(),
            toward_deg: p.wind_toward_deg(),
            temp_f: p.temperature_f(),
            humidity_pct: p.humidity_pct(),
            elevation_ft: (p.elevation_m() / 0.3048).round() as i16,
            rain: p.rain(),
            first_pitch_min: p.first_pitch_min(),
            league_day: p.league_day(),
            sunny: p.sunny(),
            density_mg_m3: (p.air_density_kgm3() * 1e6).round() as u32,
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BoxScore {
    pub weather: Option<GameWeather>,
    pub scorer_version: u16,
    pub teams: [TeamLine; 2],
    /// Each side's batters in batting order (away, home); empty if the log has no rosters.
    pub batting: [Vec<BatterLine>; 2],
    /// Each side's pitchers in the order they first pitched (away, home).
    pub pitching: [Vec<PitcherLine>; 2],
    pub linescore: [Vec<u32>; 2],
    /// Hits by inning, parallel to `linescore` (one entry per half-inning the side batted).
    pub hits_by_inning: [Vec<u32>; 2],
    /// Outs recorded per half-inning, in order (index = half-inning number).
    pub outs_by_half: Vec<u32>,
    /// Runners left on base per half-inning as the scorer counts them from the events (OBR
    /// 9.02(g)), parallel to `outs_by_half`.
    pub lob_by_half: Vec<u32>,
    /// What the engine claimed in `HalfInningEnded.left_on_base` for each half (`None` where the
    /// game ended first). Readers do not use it; tests cross-check it against `lob_by_half`.
    pub engine_lob_by_half: Vec<Option<u32>>,
    pub final_score: Option<(u32, u32)>,
    pub innings: u32,
}

/// Build the box score from a finished log.
pub fn box_score(bytes: &[u8]) -> Result<BoxScore, LogError> {
    box_score_with_options(bytes, scorer::ScorerOptions::default())
}

/// Score a log with an explicitly chosen counterfactual threshold.
pub fn box_score_with_options(bytes: &[u8], options: scorer::ScorerOptions) -> Result<BoxScore, LogError> {
    let hand = |h: bb_schema::Hand| match h {
        bb_schema::Hand::Left => 'L',
        bb_schema::Hand::Right => 'R',
        bb_schema::Hand::Switch => 'S',
        _ => '?',
    };
    let v = log::read(bytes)?;
    let mut b = BoxScore { weather: GameWeather::read(v.header), scorer_version: scorer::SCORER_VERSION, ..Default::default() };
    // Who each player is (every roster entry, the bench and bullpen too), and who is behind
    // each agent id now: a substitute takes the ids of the slot and position he enters
    // (`Substitution` events; data-formats §2.1).
    let mut people: std::collections::BTreeMap<u32, (String, String, u8, char, char)> = Default::default();
    let mut who: std::collections::BTreeMap<u16, u32> = Default::default();
    if let Some(cfg) = v.header.config() {
        for (side, team) in [cfg.away(), cfg.home()].into_iter().enumerate() {
            let Some(roster) = team.and_then(|t| t.roster()) else { continue };
            for e in roster.iter() {
                people.insert(e.player_id(), (e.name().unwrap_or_default().to_string(), e.family_name().unwrap_or_default().to_string(), e.uniform_number(), hand(e.bats()), hand(e.throws())));
                if e.agent_id() != 0 && e.batting_order() > 0 {
                    who.insert(e.agent_id(), e.player_id());
                }
                if e.field_agent_id() != 0 {
                    who.insert(e.field_agent_id(), e.player_id());
                } else if (1..=9).contains(&e.position().0) && e.agent_id() != 0 {
                    who.insert(((side as u16) << 8) | 0x80 | e.position().0 as u16, e.player_id());
                }
            }
            b.batting[side] = roster
                .iter()
                .filter(|e| e.batting_order() > 0 && e.agent_id() != 0)
                .map(|e| BatterLine {
                    agent: e.agent_id(),
                    player_id: e.player_id(),
                    name: e.name().unwrap_or_default().to_string(),
                    family: e.family_name().unwrap_or_default().to_string(),
                    number: e.uniform_number(),
                    position: e.position().0,
                    batting_order: e.batting_order(),
                    bats: hand(e.bats()),
                    throws: hand(e.throws()),
                    ..Default::default()
                })
                .collect();
            b.batting[side].sort_by_key(|l| l.batting_order);
        }
    }
    let pitcher_agent = |side: usize| ((side as u16) << 8) | 0x81;
    let mut side = 0usize;
    let mut outs_in_half = 0u32;
    let mut runners = std::collections::BTreeSet::new();
    let mut half_ended = true;
    let mut resp = RunCharges::default();
    // The runners on base when the pitcher now on the mound came in.
    let mut inherited: std::collections::BTreeSet<u16> = Default::default();
    // Each line's stint, parallel to `b.pitching`.
    let mut stints: [Vec<Stint>; 2] = Default::default();
    // The count now, and changes made during this plate appearance: a pitcher who left in a
    // hitter's count (his walk, 9.16(h)) and a batter who left with two strikes (his
    // strikeout, 9.15(b)).
    let (mut balls, mut strikes) = (0u8, 0u8);
    let mut left_in_count: Option<(usize, usize)> = None;
    let mut left_with_two: Option<u32> = None;
    let mut score = [0i32; 2];
    // The last time each side took the lead: (its pitcher of record, the pitcher charged with
    // the go-ahead run).
    let mut took_lead: [Option<((usize, usize), Option<(usize, usize)>)>; 2] = [None, None];
    let line_of = |b: &mut BoxScore, stints: &mut [Vec<Stint>; 2], fielding: usize, player: u32, agent: u16, score: [i32; 2], on_base: u32| -> usize {
        let lines = &mut b.pitching[fielding];
        if let Some(i) = lines.iter().position(|l| l.player_id == player && player != 0) {
            return i;
        }
        if player == 0 {
            if let Some(i) = lines.iter().position(|l| l.agent == agent && l.player_id == 0) {
                return i;
            }
        }
        let p = people.get(&player);
        let lead = score[fielding] - score[1 - fielding];
        lines.push(PitcherLine {
            agent,
            player_id: player,
            name: p.map(|x| x.0.clone()).unwrap_or_default(),
            family: p.map(|x| x.1.clone()).unwrap_or_default(),
            number: p.map_or(0, |x| x.2),
            starter: lines.is_empty(),
            decision: ' ',
            ..Default::default()
        });
        stints[fielding].push(Stint { lead_in: lead, lead_min: lead, on_base, lead_out: lead });
        lines.len() - 1
    };
    let unearned = earned::unearned_runs(&v.plays, options);
    for (index, play) in v.plays.iter().enumerate() {
        let Some(events) = play.events() else { continue };
        b.teams[1 - side].errors += errors::fielding_errors(*play).len() as u32;
        let pickoff = is_pickoff(play);
        let batted = events.iter().any(|e| e.body_type() == EventBody::BattedBall);
        let ruling = scorer::score_play_with_options(*play, outs_in_half, options);
        resp.replace_on_choice(*play, ruling);
        for e in events.iter() {
            match e.body_type() {
                EventBody::HalfInningStarted => {
                    let h = e.body_as_half_inning_started().unwrap();
                    side = if h.half() == ev::HalfInning::Top { 0 } else { 1 };
                    b.linescore[side].push(0);
                    b.hits_by_inning[side].push(0);
                    b.outs_by_half.push(0);
                    b.lob_by_half.push(0);
                    b.engine_lob_by_half.push(None);
                    b.innings = b.innings.max(h.inning() as u32);
                    outs_in_half = 0;
                    runners.clear();
                    resp = RunCharges::default();
                    inherited.clear();
                    half_ended = false;
                }
                EventBody::Substitution => {
                    let s = e.body_as_substitution().unwrap();
                    let sub_side = (s.in_agent() >> 8) as usize & 1;
                    let player = s.in_player();
                    let (slot, pos) = (s.batting_slot(), s.position().0);
                    if slot > 0 {
                        let agent = ((sub_side as u16) << 8) | slot as u16;
                        let out = who.insert(agent, player);
                        // A pinch hitter with two strikes on the batter: a strikeout is the
                        // other man's (OBR 9.15(b)).
                        if sub_side == side && strikes == 2 && pos == 11 {
                            left_with_two = left_with_two.or(out);
                        }
                        if !b.batting[sub_side].iter().any(|l| l.player_id == player) {
                            let p = people.get(&player);
                            let at = b.batting[sub_side].iter().rposition(|l| l.batting_order <= slot).map_or(0, |i| i + 1);
                            b.batting[sub_side].insert(
                                at,
                                BatterLine {
                                    agent,
                                    player_id: player,
                                    name: p.map(|x| x.0.clone()).unwrap_or_default(),
                                    family: p.map(|x| x.1.clone()).unwrap_or_default(),
                                    number: p.map_or(0, |x| x.2),
                                    position: pos,
                                    batting_order: slot,
                                    bats: p.map_or('?', |x| x.3),
                                    throws: p.map_or('?', |x| x.4),
                                    ..Default::default()
                                },
                            );
                        }
                    }
                    if (1..=9).contains(&pos) {
                        who.insert(((sub_side as u16) << 8) | 0x80 | pos as u16, player);
                    }
                    if s.is_pitching_change() && pos == 1 {
                        // A reliever: his line starts now, with the runners on base he inherits.
                        let fielding = sub_side;
                        let prev = b.pitching[fielding].len().checked_sub(1);
                        let on_base = if fielding != side { runners.len() as u32 } else { 0 };
                        inherited = if fielding != side { runners.clone() } else { Default::default() };
                        if let Some(p) = prev {
                            stints[fielding][p].lead_out = score[fielding] - score[1 - fielding];
                            if fielding != side && (balls > 0 || strikes > 0) && left_in_count.is_none() && matches!((balls, strikes), (2, 0) | (2, 1) | (3, 0) | (3, 1) | (3, 2)) {
                                left_in_count = Some((fielding, p));
                            }
                        }
                        if !b.pitching[fielding].is_empty() {
                            let i = line_of(&mut b, &mut stints, fielding, player, pitcher_agent(fielding), score, on_base);
                            b.pitching[fielding][i].inherited += on_base;
                        }
                    }
                }
                EventBody::Throw if pickoff => {
                    // A throw over may be the pitcher's first action. Give him
                    // a line for the assist and out without charging a pitch.
                    let pitcher = e.body_as_throw().unwrap().thrower();
                    let fielding = (pitcher >> 8) as usize & 1;
                    let player = who.get(&pitcher).copied().unwrap_or(0);
                    line_of(&mut b, &mut stints, fielding, player, pitcher, score, 0);
                }
                EventBody::PitchReleased => {
                    b.teams[side].pitches_seen += 1;
                    let pitcher = e.body_as_pitch_released().unwrap().pitcher();
                    let fielding = 1 - side;
                    let player = who.get(&pitcher).copied().unwrap_or(0);
                    let i = line_of(&mut b, &mut stints, fielding, player, pitcher, score, 0);
                    b.pitching[fielding][i].pitches += 1;
                }
                EventBody::PitchResult => {
                    let r = e.body_as_pitch_result().unwrap();
                    (balls, strikes) = (r.balls(), r.strikes());
                }
                EventBody::RunScored => {
                    let runner = e.body_as_run_scored().unwrap().runner();
                    runners.remove(&runner);
                    let player = who.get(&runner).copied();
                    let at = match player {
                        Some(p) if p != 0 => b.batting[side].iter().position(|l| l.player_id == p),
                        _ => b.batting[side].iter().position(|l| l.agent == runner),
                    };
                    if let Some(i) = at {
                        b.batting[side][i].runs += 1;
                    }
                    b.teams[side].runs += 1;
                    if let Some(x) = b.linescore[side].last_mut() {
                        *x += 1;
                    }
                    // The run is charged to the pitcher who let him on; the man pitching now
                    // if the log does not say (rules-spec §10.6).
                    let fielding = 1 - side;
                    let now = b.pitching[fielding].len().checked_sub(1);
                    let charged = resp.remove(runner).or(now.map(|i| (fielding, i)));
                    if let Some((s2, i)) = charged {
                        b.pitching[s2][i].r += 1;
                        b.pitching[s2][i].er += (!unearned.contains(&(index, runner))) as u32;
                        // An inherited runner is one on base when the man pitching now came in
                        // (a batter who reached after that is not, even when he is charged to
                        // the pitcher who left in his count).
                        if Some(i) != now && inherited.contains(&runner) {
                            if let Some(n) = now {
                                b.pitching[fielding][n].inherited_scored += 1;
                            }
                        }
                    }
                    let was_level_or_behind = score[side] <= score[fielding];
                    score[side] += 1;
                    if let Some(n) = now {
                        let st = &mut stints[fielding][n];
                        st.lead_min = st.lead_min.min(score[fielding] - score[side]);
                    }
                    if was_level_or_behind && score[side] > score[fielding] {
                        // The batting side takes the lead: its pitcher of record is the last
                        // to have pitched for it (OBR 9.17(a)).
                        // A side that has not pitched yet (the away team, in the top of the
                        // first) has its starter, who is line 0 when he first throws.
                        let rec = (side, b.pitching[side].len().saturating_sub(1));
                        took_lead[side] = Some((rec, charged));
                    }
                }
                EventBody::ScorerRuling => {
                    if e.body_as_scorer_ruling().unwrap().kind() == ev::RulingKind::Error { b.teams[1-side].errors += 1; }
                }
                EventBody::RunnerAdvanced => {
                    let a = e.body_as_runner_advanced().unwrap();
                    if a.cause() == ev::AdvanceCause::Steal {
                        b.teams[side].sb += 1;
                        if let Some(l) = b.pitching[1-side].last_mut() { l.sb += 1; }
                        if let Some(l) = b.batting[side].iter_mut().find(|l| who.get(&a.runner()).map_or(l.agent == a.runner(), |&p| p == l.player_id)) { l.sb += 1; }
                    }
                    // Only `RunScored` or `RunnerOut` ends a runner's trip: an advance to home is not a run
                    // (a walk-off's later pending touches never complete, OBR 5.08(b), 9.02(g)).
                    if (1..=3).contains(&a.to_base()) { runners.insert(a.runner()); }
                }
                EventBody::RunnerOut => {
                    let o = e.body_as_runner_out().unwrap();
                    if !batted && o.kind() == ev::OutKind::Tag {
                        let (cs, po) = ((!pickoff) as u32, pickoff as u32);
                        b.teams[side].cs += cs;
                        b.teams[side].pickoffs += po;
                        if let Some(l) = b.pitching[1-side].last_mut() { l.cs += cs; l.pickoffs += po; }
                        if let Some(l) = b.batting[side].iter_mut().find(|l| who.get(&o.runner()).map_or(l.agent == o.runner(), |&p| p == l.player_id)) {
                            l.cs += cs;
                            l.pickoffs += po;
                        }
                    }
                    outs_in_half += 1;
                    let runner = e.body_as_runner_out().unwrap().runner();
                    runners.remove(&runner);
                    resp.remove(runner);
                    if let Some(x) = b.outs_by_half.last_mut() {
                        *x += 1;
                    }
                    if let Some(l) = b.pitching[1 - side].last_mut() {
                        l.outs += 1;
                    }
                }
                EventBody::PlateAppearanceEnded => {
                    let pa = e.body_as_plate_appearance_ended().unwrap();
                    if pa.result() == ev::PaResult::IntentionalWalk {
                        // It may be a new pitcher's first act, before he throws a pitch.
                        let pitcher = ((1 - side as u16) << 8) | 0x81;
                        let player = who.get(&pitcher).copied().unwrap_or(0);
                        line_of(&mut b, &mut stints, 1 - side, player, pitcher, score, 0);
                    }
                    let mut blank = BatterLine::default();
                    let batter_player = who.get(&pa.batter()).copied();
                    let ruling = ruling.expect("PA event exists");
                    // A strikeout after a pinch hitter came in with two strikes is the first
                    // batter's (9.15(b)).
                    let charged_batter = match (ruling.outcome, left_with_two) {
                        (scorer::Outcome::Strikeout, Some(orig)) => Some(orig),
                        _ => batter_player,
                    };
                    let l = match charged_batter {
                        Some(p) if p != 0 => b.batting[side].iter_mut().find(|l| l.player_id == p),
                        _ => b.batting[side].iter_mut().find(|l| l.agent == pa.batter()),
                    }
                    .unwrap_or(&mut blank);
                    let t = &mut b.teams[side];
                    t.pa += 1;
                    l.pa += 1;
                    // OBR 9.02(g): a third out or walk-off can strand the batter
                    // before first, regardless of the ruling or missing scorer evidence.
                    let walk_off = events.iter().filter_map(|e| e.body_as_game_ended())
                        .any(|g| g.reason() == ev::GameEndReason::WalkOff);
                    let reached = events.iter().filter_map(|e| e.body_as_scorer_evidence())
                        .any(|sc| sc.batter() == pa.batter() && sc.has_first_touch());
                    if (outs_in_half >= 3 || walk_off || reached)
                        && !events.iter().filter_map(|e| e.body_as_runner_out()).any(|o| o.runner() == pa.batter())
                        && !events.iter().filter_map(|e| e.body_as_run_scored()).any(|r| r.runner() == pa.batter())
                    {
                        runners.insert(pa.batter());
                    }
                    if ruling.sacrifice_fly {
                        t.sf += 1;
                        l.sf += 1;
                    }
                    if ruling.sacrifice_bunt {
                        t.sh += 1;
                        l.sh += 1;
                    }
                    t.rbi += ruling.rbi;
                    l.rbi += ruling.rbi;
                    // The pitcher charged: the one pitching now, except a walk after a change in
                    // a hitter's count (9.16(h)).
                    let fielding = 1 - side;
                    let now = b.pitching[fielding].len().checked_sub(1);
                    let pcharged = match (ruling.outcome, left_in_count) {
                        (scorer::Outcome::Walk, Some((_, i))) => Some(i),
                        _ => now,
                    };
                    use scorer::Outcome;
                    if let Some(i) = pcharged {
                        let pl = &mut b.pitching[fielding][i];
                        pl.bf += 1;
                        match ruling.outcome {
                            Outcome::Walk => pl.bb += 1,
                            Outcome::HitByPitch => pl.hbp += 1,
                            Outcome::Strikeout => pl.k += 1,
                            Outcome::Hit(base) => {
                                pl.h += 1;
                                pl.hr += u32::from(base == 4);
                            }
                            _ => {}
                        }
                        if runners.contains(&pa.batter()) {
                            resp.reach(pa.batter(), (fielding, i));
                        }
                    }
                    match ruling.outcome {
                        Outcome::Walk => { t.bb += 1; l.bb += 1; }
                        Outcome::HitByPitch => { t.hbp += 1; l.hbp += 1; }
                        Outcome::Strikeout => { t.k += 1; l.k += 1; t.ab += 1; l.ab += 1; }
                        Outcome::Hit(base) => {
                            t.ab += 1; l.ab += 1; t.h += 1; l.h += 1;
                            if let Some(x) = b.hits_by_inning[side].last_mut() { *x += 1; }
                            match base {
                                1 => { t.singles += 1; l.singles += 1; }
                                2 => { t.doubles += 1; l.doubles += 1; }
                                3 => { t.triples += 1; l.triples += 1; }
                                4 => { t.hr += 1; l.hr += 1; }
                                _ => {}
                            }
                            if base != 4 { t.batted += 1; l.batted += 1; }
                        }
                        Outcome::Out
                        | Outcome::ReachedOnError
                        | Outcome::FieldersChoice
                        | Outcome::Undetermined
                        | Outcome::ReachedOnThrowAward => {
                            if !ruling.sacrifice() {
                                t.ab += 1;
                                l.ab += 1;
                            }
                            t.batted += 1;
                            l.batted += 1;
                            if ruling.outcome == Outcome::FieldersChoice {
                                t.fc += 1;
                                l.fc += 1;
                            }
                            if ruling.outcome == Outcome::ReachedOnThrowAward {
                                t.thrown_award += 1;
                                l.thrown_award += 1;
                            }
                            if ruling.outcome == Outcome::Undetermined {
                                t.undetermined += 1;
                                l.undetermined += 1;
                            }
                        }
                    }
                    (balls, strikes) = (0, 0);
                    left_in_count = None;
                    left_with_two = None;
                }
                EventBody::HalfInningEnded => {
                    // A pickoff or caught stealing can leave a count unfinished.
                    left_in_count = None;
                    left_with_two = None;
                    let lob = runners.len() as u32;
                    b.teams[side].left_on_base += lob;
                    if let Some(x) = b.lob_by_half.last_mut() { *x = lob; }
                    if let Some(x) = b.engine_lob_by_half.last_mut() { *x = Some(e.body_as_half_inning_ended().unwrap().left_on_base() as u32); }
                    half_ended = true;
                    (balls, strikes) = (0, 0);
                }
                EventBody::GameEnded => {
                    let g = e.body_as_game_ended().unwrap();
                    if !half_ended {
                        b.teams[side].left_on_base += runners.len() as u32;
                        if let Some(x) = b.lob_by_half.last_mut() { *x = runners.len() as u32; }
                        half_ended = true;
                    }
                    b.final_score = Some((g.score_away() as u32, g.score_home() as u32));
                }
                _ => {}
            }
        }
    }
    if let Some((away, home)) = b.final_score {
        decisions(&mut b, &mut stints, took_lead, [away as i32, home as i32]);
    }
    Ok(b)
}

/// The decisions of a finished game, as (side, line index) of the pitchers who got them.
#[derive(Debug, Default)]
pub(crate) struct Awards {
    pub win: Option<(usize, usize)>,
    pub loss: Option<(usize, usize)>,
    pub save: Option<(usize, usize)>,
    pub holds: Vec<(usize, usize)>,
}

/// Win, loss, save and holds (OBR 9.17, 9.19; rules-spec §10.7) once the game is over, from
/// each side's outs by pitcher and stint, in the order they first pitched. Both the box
/// score and the statistics engine ([`game`]) award them here, so they cannot disagree.
pub(crate) fn awards(outs: &[Vec<u32>; 2], stints: &mut [Vec<Stint>; 2], took_lead: [Option<((usize, usize), Option<(usize, usize)>)>; 2], score: [i32; 2]) -> Awards {
    let mut a = Awards::default();
    if score[0] == score[1] {
        return a;
    }
    let win = usize::from(score[1] > score[0]);
    let lose = 1 - win;
    for side in 0..2 {
        if let Some(s) = stints[side].last_mut() {
            s.lead_out = score[side] - score[1 - side];
        }
    }
    let Some(((_, rec), loser)) = took_lead[win] else { return a };
    // A starter must go five innings (fifteen outs) for the win; otherwise the reliever with
    // the most outs (the scorer's judgment, v1 rule), the earliest on a tie.
    let lines = &outs[win];
    if lines.is_empty() {
        return a;
    }
    let winner = if rec == 0 && lines[0] < 15 { (1..lines.len()).max_by(|&x, &y| lines[x].cmp(&lines[y]).then(y.cmp(&x))).unwrap_or(0) } else { rec };
    a.win = Some((win, winner));
    if let Some((s, i)) = loser {
        if s == lose {
            a.loss = Some((lose, i));
        }
    }
    // A save: the last pitcher of the winning side, not the winner, at least one out, who
    // came in with a lead he never lost and either a lead of three or less with an inning
    // pitched, the tying run on base, at bat or on deck, or three innings (9.19).
    let save_spot = |st: &Stint, outs: u32| st.lead_in > 0 && st.lead_min > 0 && ((st.lead_in <= 3 && outs >= 3) || st.lead_in as u32 <= st.on_base + 2 || outs >= 9);
    let last = lines.len() - 1;
    if last != winner && last > 0 && lines[last] >= 1 && save_spot(&stints[win][last], lines[last]) {
        a.save = Some((win, last));
    }
    // Holds: a reliever who came in a save spot, got an out, and left with the lead intact
    // (either side).
    for side in 0..2 {
        let n = outs[side].len();
        for i in 1..n.saturating_sub(1) {
            let (st, o) = (&stints[side][i], outs[side][i]);
            let spot = st.lead_in > 0 && (st.lead_in <= 3 || st.lead_in as u32 <= st.on_base + 2);
            let decided = [a.win, a.loss, a.save].contains(&Some((side, i)));
            if spot && o >= 1 && st.lead_min > 0 && st.lead_out > 0 && !decided {
                a.holds.push((side, i));
            }
        }
    }
    a
}

/// Win, loss, save and holds on the box score's pitcher lines.
fn decisions(b: &mut BoxScore, stints: &mut [Vec<Stint>; 2], took_lead: [Option<((usize, usize), Option<(usize, usize)>)>; 2], score: [i32; 2]) {
    let outs = [0, 1].map(|s| b.pitching[s].iter().map(|l| l.outs).collect::<Vec<_>>());
    let a = awards(&outs, stints, took_lead, score);
    for (mark, at) in [('W', a.win), ('L', a.loss), ('S', a.save)] {
        if let Some((s, i)) = at {
            b.pitching[s][i].decision = mark;
        }
    }
    for (s, i) in a.holds {
        b.pitching[s][i].hold = true;
    }
}

/// Each side's pitchers in order, with the release speed (m/s) of every pitch each threw:
/// the effort record a league keeps across days (agent-models §2.5, league-spec §3.3). Who
/// pitched comes from the roster and the pitching changes in the log.
pub fn pitcher_releases(bytes: &[u8]) -> Result<[Vec<(u32, Vec<f64>)>; 2], LogError> {
    let v = log::read(bytes)?;
    let mut on_mound = [0u32; 2];
    if let Some(cfg) = v.header.config() {
        for (side, team) in [cfg.away(), cfg.home()].into_iter().enumerate() {
            let Some(roster) = team.and_then(|t| t.roster()) else { continue };
            if let Some(p) = roster.iter().find(|e| e.position().0 == 1 && (e.agent_id() != 0 || e.field_agent_id() != 0)) {
                on_mound[side] = p.player_id();
            }
        }
    }
    let mut out: [Vec<(u32, Vec<f64>)>; 2] = Default::default();
    for play in &v.plays {
        let Some(events) = play.events() else { continue };
        for e in events.iter() {
            if let Some(s) = e.body_as_substitution() {
                if s.position().0 == 1 {
                    on_mound[(s.in_agent() >> 8) as usize & 1] = s.in_player();
                }
            } else if let Some(p) = e.body_as_pitch_released() {
                let side = (p.pitcher() >> 8) as usize & 1;
                let speed = p.v().map_or(0.0, |v| (v.x() * v.x() + v.y() * v.y() + v.z() * v.z()).sqrt());
                match out[side].last_mut() {
                    Some(x) if x.0 == on_mound[side] => x.1.push(speed),
                    _ => out[side].push((on_mound[side], vec![speed])),
                }
            }
        }
    }
    Ok(out)
}
