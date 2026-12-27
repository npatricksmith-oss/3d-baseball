//! One game's statistics, read from its event log (stats-engine-spec §5): every batter's,
//! pitcher's and fielder's line with the splits a plate appearance has, and the game's part
//! of the league's run environment.
//!
//! This is a pure function of the log (D9). The hit, out, sacrifice-fly and RBI rulings are
//! the official scorer's ([`crate::scorer`]); the counting statistics here equal the box
//! score's ([`crate::box_score`]) and a test holds them to it. A log that is still being
//! written (`bb_game::Game::log_through`) reads the same way, which is the live view of a
//! game in progress.
//!
//! **How a log reads.** One record is a pitch or a throw over: the pitch's facts first, then the rules
//! events it produced. The next half-inning's start and the next batter's are written at the
//! end of the record that ended the one before, so the side in the field for a record is the
//! side of the pitcher who threw its pitch.

use crate::line::{BatLine, FldLine, HARD_HIT_MPS, PitLine, bucket, trajectory};
use crate::rates::{EV_1B, EV_2B, EV_3B, EV_BB, EV_CS, EV_HBP, EV_HR, EV_OUT, EV_SB, RunEnv, state};
use crate::running;
use crate::scorer::{self, Outcome, ScorerOptions};
use bb_schema::ev::{self, EventBody};
use bb_schema::log::{self, LogError};
use std::collections::BTreeMap;

/// The splits a plate appearance has by itself. A league adds home and away and the month.
/// **Append-only** (stored by number).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum PaSplit {
    Total = 0,
    /// Against a left-handed pitcher (a pitcher's line: against a left-handed batter; a
    /// switch hitter bats from the side opposite the pitcher's arm).
    VsLeft = 1,
    VsRight = 2,
    BasesEmpty = 3,
    MenOn = 4,
    /// A runner on second or third.
    Scoring = 5,
    ScoringTwoOut = 6,
    Loaded = 7,
    /// The seventh inning or later with the batting side tied, ahead by one, or with the
    /// tying run at least on deck [S: MLB glossary, "Late & Close"].
    LateClose = 8,
}

pub const PA_SPLITS: usize = 9;

impl PaSplit {
    pub const ALL: [PaSplit; PA_SPLITS] = [PaSplit::Total, PaSplit::VsLeft, PaSplit::VsRight, PaSplit::BasesEmpty, PaSplit::MenOn, PaSplit::Scoring, PaSplit::ScoringTwoOut, PaSplit::Loaded, PaSplit::LateClose];
    pub fn name(self) -> &'static str {
        ["total", "vs left", "vs right", "bases empty", "men on", "scoring position", "scoring position, two out", "bases loaded", "late and close"][self as usize]
    }
}

/// Who a line belongs to, from the log's roster (data-formats §2.4).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Who {
    /// The id he bats and runs under, and the id he fields under.
    pub agent: u16,
    pub field_agent: u16,
    /// His league id; 0 if the log gave none.
    pub player_id: u32,
    pub name: String,
    pub family: String,
    pub number: u8,
    /// Scorer's numbering: 1 to 9, 10 the designated hitter.
    pub position: u8,
    /// 1 to 9; 0 if he does not bat.
    pub batting_order: u8,
    /// 'L', 'R', 'S' or '?'.
    pub bats: char,
    pub throws: char,
}

impl Who {
    pub fn position_code(&self) -> &'static str {
        ["", "P", "C", "1B", "2B", "3B", "SS", "LF", "CF", "RF", "DH", "PH", "PR"].get(self.position as usize).copied().unwrap_or("")
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BatterStat {
    pub who: Who,
    /// Indexed by [`PaSplit`]. Games, runs scored, stolen bases and caught stealing are in
    /// the total only (they do not belong to one plate appearance).
    pub lines: [BatLine; PA_SPLITS],
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PitcherStat {
    pub who: Who,
    /// Indexed by [`PaSplit`]. Games, decisions, outs on the bases and steals are in the
    /// total only.
    pub lines: [PitLine; PA_SPLITS],
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FielderStat {
    pub who: Who,
    pub line: FldLine,
}

/// One side's lines.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SideBook {
    pub team: String,
    /// In batting order.
    pub batters: Vec<BatterStat>,
    /// In the order they first pitched.
    pub pitchers: Vec<PitcherStat>,
    /// By position, 1 to 9.
    pub fielders: Vec<FielderStat>,
    pub runs: u32,
}

impl SideBook {
    pub fn batting_total(&self) -> BatLine {
        let mut t = BatLine::default();
        self.batters.iter().for_each(|b| t.add(&b.lines[0]));
        t
    }
    pub fn pitching_total(&self) -> PitLine {
        let mut t = PitLine::default();
        self.pitchers.iter().for_each(|p| t.add(&p.lines[0]));
        t
    }
}

/// A game's statistics. Sides: away, home.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GameBook {
    pub weather: Option<crate::GameWeather>,
    pub game_id: u32,
    pub sides: [SideBook; 2],
    pub env: RunEnv,
    pub innings: u32,
    /// The runners who had a chance for an extra base or were out on the bases, in order.
    pub ran: Vec<running::Ran>,
    /// The game ended (the log has its `GameEnded`); false for a game in progress.
    pub finished: bool,
    /// Base-out state now, for a game in progress: outs, bases (bit 0 first base), and the
    /// batting side.
    pub outs: u32,
    pub bases: u8,
    pub batting: usize,
    /// Checks of the reader against the log, for tests: plays where the runners this reader
    /// tracks differ from the runners the scorer's evidence lists.
    pub base_mismatches: u32,
}

pub fn game_book(bytes: &[u8]) -> Result<GameBook, LogError> {
    game_book_with_options(bytes, ScorerOptions::default())
}

/// The facts of one record's pitch.
#[derive(Default)]
struct Pitch {
    pitcher: Option<u16>,
    fastball: bool,
    speed: f64,
    in_zone: Option<bool>,
    swung: bool,
    /// Exit speed (m/s), launch angle and spray angle (degrees).
    batted: Option<(f64, f64, f64)>,
    handler: Option<u16>,
    /// The ball was fair, or a foul that was caught.
    in_play: bool,
    home_run: bool,
    evidence_runners: Option<Vec<(u16, u8)>>,
}

/// A plate appearance in progress.
#[derive(Clone, Copy)]
struct PaCtx {
    batter: u16,
    /// The situation when it began: which of `BasesEmpty..=LateClose` it counts in.
    situation: [bool; PA_SPLITS],
}

struct Reader {
    book: GameBook,
    /// A batter's or runner's place: side, index in `batters`.
    by_agent: BTreeMap<u16, (usize, usize)>,
    /// A fielder's place: side, index in `fielders`.
    by_field: BTreeMap<u16, (usize, usize)>,
    /// Each side's pitcher now: index in `pitchers`.
    pitching: [Option<usize>; 2],
    /// Every roster entry by league id, the bench and bullpen too (they have no ids until a
    /// `Substitution` puts them in).
    people: BTreeMap<u32, Who>,
    /// The league id of the man behind each fielder id now.
    field_player: BTreeMap<u16, u32>,
    /// Each pitcher's stint, parallel to `pitchers`: what the decisions need.
    stints: [Vec<crate::Stint>; 2],
    /// The count now, a pitcher who left in a hitter's count (his walk is his, OBR 9.16(h)),
    /// and the batter line who left with two strikes (his strikeout is his, 9.15(b)).
    balls: u8,
    strikes: u8,
    left_in_count: Option<(usize, usize)>,
    left_with_two: Option<(usize, usize)>,
    side: usize,
    inning: u32,
    outs: u32,
    runs_in_half: u32,
    /// Runners: agent, base.
    on: BTreeMap<u16, u8>,
    /// The pitcher (side, index) charged with each runner on base.
    charged: crate::RunCharges,
    pa: Option<PaCtx>,
    /// Plate appearances of this half: state they began in, runs of the half before them.
    visits: Vec<(usize, u32)>,
    /// The events of this half for the run environment: event, how many, state before, state
    /// after, runs. They are counted when the half ends, with its visits, so a half that a
    /// walk-off cut short is left out whole and both tables are made from the same halves.
    half_events: Vec<(usize, u32, usize, Option<usize>, u32)>,
    /// The pitchers of record: (side, index) of the pitcher who would get the win and of the
    /// pitcher who would get the loss, while the lead that began with them holds.
    record: Option<((usize, usize), (usize, usize))>,
}

fn hand(h: bb_schema::Hand) -> char {
    match h {
        bb_schema::Hand::Left => 'L',
        bb_schema::Hand::Right => 'R',
        bb_schema::Hand::Switch => 'S',
        _ => '?',
    }
}

impl Reader {
    fn bases(&self) -> u8 {
        self.on.values().fold(0, |m, b| m | (1 << (b - 1)))
    }

    /// The pitcher of `side` in its lines, added when he first pitches (or comes in, for a
    /// reliever). Who he is comes from the man behind the fielder id now (a roster pitcher,
    /// or a substitute); a log with no roster keeps the agent id alone. `on_base`: the
    /// runners he inherits.
    fn pitcher_index(&mut self, side: usize, agent: u16, on_base: u32) -> usize {
        let player = self.field_player.get(&agent).copied().filter(|p| *p != 0);
        let lines = &mut self.book.sides[side].pitchers;
        let at = match player {
            Some(p) => lines.iter().position(|l| l.who.player_id == p),
            None => lines.iter().position(|l| l.who.player_id == 0 && l.who.field_agent == agent),
        };
        if let Some(i) = at {
            return i;
        }
        let mut who = player.and_then(|p| self.people.get(&p).cloned()).unwrap_or_default();
        who.field_agent = agent;
        let first = lines.is_empty();
        let mut stat = PitcherStat { who, lines: Default::default() };
        stat.lines[0].g = 1;
        stat.lines[0].gs = first as u32;
        lines.push(stat);
        let lead = self.book.sides[side].runs as i32 - self.book.sides[1 - side].runs as i32;
        self.stints[side].push(crate::Stint { lead_in: lead, lead_min: lead, on_base, lead_out: lead });
        lines.len() - 1
    }

    /// The lines of the fielders in the field now.
    fn active(&self, side: usize) -> Vec<usize> {
        self.by_field.values().filter(|(s, _)| *s == side).map(|(_, i)| *i).collect()
    }

    /// The catcher of `side` now.
    fn catcher(&self, side: usize) -> Option<usize> {
        self.active(side).into_iter().find(|i| self.book.sides[side].fielders[*i].who.position == 2)
    }

    /// A substitution (`Substitution`; data-formats §2.1): the man takes the ids of the slot
    /// and position he enters. A new line for him as batter, fielder and pitcher where he
    /// takes one; the man he replaces keeps what he did.
    fn substitute(&mut self, s: ev::Substitution) {
        let side = (s.in_agent() >> 8) as usize & 1;
        let (player, slot, pos) = (s.in_player(), s.batting_slot(), s.position().0);
        let known = (player != 0).then(|| self.people.get(&player).cloned()).flatten();
        let mut who = known.unwrap_or(Who { player_id: player, bats: '?', throws: '?', ..Default::default() });
        who.position = pos;
        who.batting_order = slot;
        if slot > 0 {
            let agent = ((side as u16) << 8) | slot as u16;
            who.agent = agent;
            let out = self.by_agent.get(&agent).copied();
            // A pinch hitter with two strikes on the batter: a strikeout is the other man's.
            if side == self.side && self.strikes == 2 && pos == 11 {
                self.left_with_two = self.left_with_two.or(out);
            }
            let lines = &mut self.book.sides[side].batters;
            let at = lines.iter().position(|b| player != 0 && b.who.player_id == player).unwrap_or_else(|| {
                let mut stat = BatterStat { who: who.clone(), lines: Default::default() };
                stat.lines[0].g = 1;
                lines.push(stat);
                lines.len() - 1
            });
            self.by_agent.insert(agent, (side, at));
        }
        if (1..=9).contains(&pos) {
            let field_agent = ((side as u16) << 8) | 0x80 | pos as u16;
            who.field_agent = field_agent;
            self.field_player.insert(field_agent, player);
            let lines = &mut self.book.sides[side].fielders;
            let at = lines.iter().position(|f| player != 0 && f.who.player_id == player && f.who.position == pos).unwrap_or_else(|| {
                lines.push(FielderStat { who: who.clone(), line: FldLine { g: 1, ..Default::default() } });
                lines.len() - 1
            });
            self.by_field.insert(field_agent, (side, at));
            if s.is_pitching_change() && pos == 1 {
                // A reliever: his line starts now, with the runners on base he inherits.
                let lead = self.book.sides[side].runs as i32 - self.book.sides[1 - side].runs as i32;
                if let Some(p) = self.pitching[side] {
                    self.stints[side][p].lead_out = lead;
                    if side != self.side && (self.balls > 0 || self.strikes > 0) && self.left_in_count.is_none() && matches!((self.balls, self.strikes), (2, 0) | (2, 1) | (3, 0) | (3, 1) | (3, 2)) {
                        self.left_in_count = Some((side, p));
                    }
                }
                if !self.book.sides[side].pitchers.is_empty() {
                    let on_base = if side != self.side { self.on.len() as u32 } else { 0 };
                    self.pitching[side] = Some(self.pitcher_index(side, field_agent, on_base));
                }
            }
        }
    }

    /// The splits a plate appearance of the batter against the pitcher counts in: for the
    /// batter's line and for the pitcher's.
    fn splits(&self, ctx: &PaCtx, pitcher: (usize, usize)) -> ([bool; PA_SPLITS], [bool; PA_SPLITS]) {
        let mut bat = ctx.situation;
        let mut pit = ctx.situation;
        bat[0] = true;
        pit[0] = true;
        let throws = self.book.sides[pitcher.0].pitchers[pitcher.1].who.throws;
        let bats = self.by_agent.get(&ctx.batter).map_or('?', |(s, i)| self.book.sides[*s].batters[*i].who.bats);
        bat[PaSplit::VsLeft as usize] = throws == 'L';
        bat[PaSplit::VsRight as usize] = throws == 'R';
        let side = match (bats, throws) {
            ('S', 'L') => 'R',
            ('S', 'R') => 'L',
            (b, _) => b,
        };
        pit[PaSplit::VsLeft as usize] = side == 'L';
        pit[PaSplit::VsRight as usize] = side == 'R';
        (bat, pit)
    }

    fn start_pa(&mut self, batter: u16) {
        let bases = self.bases();
        let mut situation = [false; PA_SPLITS];
        situation[PaSplit::BasesEmpty as usize] = bases == 0;
        situation[PaSplit::MenOn as usize] = bases != 0;
        situation[PaSplit::Scoring as usize] = bases & 6 != 0;
        situation[PaSplit::ScoringTwoOut as usize] = bases & 6 != 0 && self.outs == 2;
        situation[PaSplit::Loaded as usize] = bases == 7;
        let lead = self.book.sides[self.side].runs as i64 - self.book.sides[1 - self.side].runs as i64;
        situation[PaSplit::LateClose as usize] = self.inning >= 7 && (lead == 0 || lead == 1 || (lead < 0 && -lead <= self.on.len() as i64 + 2));
        self.pa = Some(PaCtx { batter, situation });
        self.visits.push((state(self.outs, bases), self.runs_in_half));
    }

    /// The half-inning is over: its plate appearances go into the run expectancy counts and
    /// its events into the event counts.
    fn close_half(&mut self) {
        for (s, before) in self.visits.drain(..) {
            self.book.env.re_n[s] += 1;
            self.book.env.re_runs[s] += self.runs_in_half - before;
        }
        for (e, n, start, end, runs) in self.half_events.drain(..) {
            self.book.env.event(e, n, start, end, runs);
        }
    }

    /// One event of the run environment. `closed`: the record that made it also ended its
    /// half-inning (the half's other events are counted already).
    fn env_event(&mut self, closed: bool, e: usize, n: u32, start: usize, end: Option<usize>, runs: u32) {
        if closed {
            self.book.env.event(e, n, start, end, runs);
        } else {
            self.half_events.push((e, n, start, end, runs));
        }
    }
}

/// Read a log with an explicitly chosen scorer threshold.
pub fn game_book_with_options(bytes: &[u8], options: ScorerOptions) -> Result<GameBook, LogError> {
    read_book(bytes, BookScorer::Current(options))
}

/// Only for verifying version 1 caches. Reproduce both the original batting
/// rulings and the original pitcher charges on a fielder's choice.
pub fn game_book_v1(bytes: &[u8]) -> Result<GameBook, LogError> {
    read_book(bytes, BookScorer::V1)
}

/// Only for verifying layout 2 caches from scorer v2. Batting decisions
/// were unchanged from v1, but pitcher charges transferred on a choice.
pub fn game_book_v2(bytes: &[u8]) -> Result<GameBook, LogError> {
    read_book(bytes, BookScorer::V2)
}

/// Verify versioned caches made before errors on balls in play were ruled and innings were
/// played again without them (issue #331): a run was unearned only when an error itself sent
/// the runner home.
pub fn game_book_v10(bytes: &[u8]) -> Result<GameBook, LogError> {
    read_book(bytes, BookScorer::V10)
}

/// Verify versioned caches made before extra bases taken and outs on the bases were counted
/// (issue #874).
pub fn game_book_v11(bytes: &[u8]) -> Result<GameBook, LogError> {
    read_book(bytes, BookScorer::V11)
}

/// Verify versioned caches made before swings without a plate crossing
/// counted as chases. The change shipped while scorer 9 was still in use.
pub fn game_book_v9(bytes: &[u8]) -> Result<GameBook, LogError> {
    read_book(bytes, BookScorer::V9)
}

enum BookScorer {
    Current(ScorerOptions),
    V1,
    V2,
    V9,
    V10,
    V11,
}

fn read_book(bytes: &[u8], scorer: BookScorer) -> Result<GameBook, LogError> {
    let v = log::read(bytes)?;
    let mut r = Reader {
        book: GameBook { weather: crate::GameWeather::read(v.header), game_id: v.header.game_id(), ..Default::default() },
        by_agent: BTreeMap::new(),
        by_field: BTreeMap::new(),
        pitching: [None, None],
        people: BTreeMap::new(),
        field_player: BTreeMap::new(),
        stints: Default::default(),
        balls: 0,
        strikes: 0,
        left_in_count: None,
        left_with_two: None,
        side: 0,
        inning: 0,
        outs: 0,
        runs_in_half: 0,
        on: BTreeMap::new(),
        charged: Default::default(),
        pa: None,
        visits: Vec::new(),
        half_events: Vec::new(),
        record: None,
    };
    if let Some(cfg) = v.header.config() {
        for (side, team) in [cfg.away(), cfg.home()].into_iter().enumerate() {
            let Some(team) = team else { continue };
            r.book.sides[side].team = team.name().unwrap_or_default().to_string();
            let Some(roster) = team.roster() else { continue };
            // The bench and bullpen are listed with no ids; they play only through a
            // `Substitution`.
            let mut everyone: Vec<Who> = Vec::new();
            for e in roster.iter() {
                let position = e.position().0;
                let playing = e.agent_id() != 0 || e.field_agent_id() != 0;
                // A log from before the roster carried it: the fielder id the game gives
                // a position (`(side << 8) | 0x80 | position`).
                let field_agent = if e.field_agent_id() != 0 { e.field_agent_id() } else if playing && (1..=9).contains(&position) { ((side as u16) << 8) | 0x80 | position as u16 } else { 0 };
                let w = Who { agent: e.agent_id(), field_agent, player_id: e.player_id(), name: e.name().unwrap_or_default().to_string(), family: e.family_name().unwrap_or_default().to_string(), number: e.uniform_number(), position, batting_order: e.batting_order(), bats: hand(e.bats()), throws: hand(e.throws()) };
                if e.player_id() != 0 {
                    r.people.insert(w.player_id, w.clone());
                }
                if playing {
                    everyone.push(w);
                }
            }
            everyone.sort_by_key(|w| w.position);
            for w in everyone.iter().filter(|w| (1..=9).contains(&w.position)) {
                r.by_field.insert(w.field_agent, (side, r.book.sides[side].fielders.len()));
                r.field_player.insert(w.field_agent, w.player_id);
                r.book.sides[side].fielders.push(FielderStat { who: w.clone(), line: FldLine { g: 1, gs: 1, ..Default::default() } });
            }
            everyone.retain(|w| w.batting_order > 0 && w.agent != 0);
            everyone.sort_by_key(|w| w.batting_order);
            for w in everyone {
                r.by_agent.insert(w.agent, (side, r.book.sides[side].batters.len()));
                let mut stat = BatterStat { who: w, lines: Default::default() };
                stat.lines[0].g = 1;
                stat.lines[0].gs = 1;
                r.book.sides[side].batters.push(stat);
            }
        }
    }

    let unearned = match scorer {
        BookScorer::Current(options) => Some(crate::earned::unearned_runs(&v.plays, options)),
        BookScorer::V11 => Some(crate::earned::unearned_runs(
            &v.plays,
            ScorerOptions::default(),
        )),
        _ => None,
    };
    for (index, play) in v.plays.iter().enumerate() {
        let Some(events) = play.events() else { continue };
        // The pitch's facts.
        let mut p = Pitch::default();
        let pickoff = super::is_pickoff(play);
        if pickoff { p.pitcher = events.iter().find_map(|e| e.body_as_throw()).map(|x| x.thrower()); }
        for e in events.iter() {
            match e.body_type() {
                EventBody::PitchReleased => {
                    let x = e.body_as_pitch_released().unwrap();
                    p.pitcher = Some(x.pitcher());
                    p.fastball = matches!(x.pitch_type(), bb_schema::PitchType::FourSeam | bb_schema::PitchType::Sinker);
                    p.speed = x.v().map_or(0.0, |v| (v.x() * v.x() + v.y() * v.y() + v.z() * v.z()).sqrt());
                }
                EventBody::PitchCrossed => p.in_zone = Some(e.body_as_pitch_crossed().unwrap().in_zone()),
                EventBody::SwingRecorded => p.swung = e.body_as_swing_recorded().unwrap().swung(),
                EventBody::BattedBall => {
                    let x = e.body_as_batted_ball().unwrap();
                    p.batted = Some((x.exit_velocity_mps(), x.launch_angle_rad().to_degrees(), x.spray_angle_rad().to_degrees()));
                }
                EventBody::BattedBallRuling => {
                    let x = e.body_as_batted_ball_ruling().unwrap();
                    p.in_play |= x.fair_foul() == ev::FairFoul::Fair || x.caught();
                }
                EventBody::ScorerEvidence => {
                    let x = e.body_as_scorer_evidence().unwrap();
                    if x.has_handling() {
                        p.handler = Some(x.first_handler());
                    }
                    p.evidence_runners = x.runners().filter(|rs| !rs.is_empty()).map(|rs| rs.iter().filter(|q| q.base() >= 1).map(|q| (q.agent(), q.base())).collect());
                }
                EventBody::BallDead => p.home_run |= e.body_as_ball_dead().unwrap().reason() == ev::DeadBallReason::HomeRun,
                _ => {}
            }
        }
        // Nobody throws on an intentional walk, but it is still the pitcher's.
        if p.pitcher.is_none()
            && events
                .iter()
                .filter_map(|e| e.body_as_plate_appearance_ended())
                .any(|e| e.result() == ev::PaResult::IntentionalWalk)
        {
            p.pitcher = Some(((1 - r.side as u16) << 8) | 0x81);
        }
        // The side in the field for this record, and its pitcher. (The first record of a game
        // has its half-inning's start after the pitch's facts.)
        // Substitutions come first in a record: the pitch is the new pitcher's, the new batter's
        // and the new fielders'.
        for e in events.iter() {
            if let Some(s) = e.body_as_substitution() {
                r.substitute(s);
            }
        }
        let fielding = p.pitcher.map_or(1 - r.side, |a| (a >> 8) as usize & 1);
        let pitcher = p.pitcher.map(|a| (fielding, r.pitcher_index(fielding, a, 0)));
        if let Some((s, i)) = pitcher {
            r.pitching[s] = Some(i);
        }
        if unearned.is_some() {
            for error in crate::errors::fielding_errors(*play) {
                if let Some(&(s, i)) = r.by_field.get(&error.fielder) {
                    r.book.sides[s].fielders[i].line.errors += 1;
                }
            }
        }
        // The state before the record's events.
        let before = (state(r.outs, r.bases()), r.outs, r.runs_in_half);
        if let (Some(listed), true) = (&p.evidence_runners, p.in_play) {
            let mut mine: Vec<(u16, u8)> = r.on.iter().map(|(a, b)| (*a, *b)).collect();
            let mut theirs = listed.clone();
            mine.sort_unstable();
            theirs.sort_unstable();
            r.book.base_mismatches += (mine != theirs) as u32;
        }
        let batted_out = events.iter().filter_map(|e| e.body_as_runner_out()).any(|o| o.kind() != ev::OutKind::Strikeout);
        let outs_on_play: Vec<ev::RunnerOut> = events.iter().filter_map(|e| e.body_as_runner_out()).collect();
        let ruling = match scorer {
            BookScorer::V1 | BookScorer::V2 => crate::scorer_v1::score_play(*play, before.1),
            BookScorer::V9 | BookScorer::V10 | BookScorer::V11 => {
                scorer::score_play_with_options(*play, before.1, ScorerOptions::default())
            }
            BookScorer::Current(options) => {
                scorer::score_play_with_options(*play, before.1, options)
            }
        };
        if !matches!(scorer, BookScorer::V1) {
            r.charged.replace_on_choice(*play, ruling);
        }
        // A walk in a hitter's count and the runner both belong to the pitcher who left (9.16(h)).
        let walk_of = r.left_in_count.filter(|_| ruling.is_some_and(|r| r.outcome == Outcome::Walk));
        let ran = match (&ruling, &scorer) {
            (Some(ruling), BookScorer::Current(_)) if p.in_play => {
                running::read(*play, ruling, &r.on, before.1)
            }
            _ => Vec::new(),
        };
        let mut ended: Option<ev::PlateAppearanceEnded> = None;
        let mut pa_of_play = r.pa;
        let mut pa_known = false;
        let mut steals = 0u32;
        let mut caught = 0u32;
        let mut runs_on_play = 0u32;
        let mut half_closed = false;

        for e in events.iter() {
            match e.body_type() {
                EventBody::HalfInningStarted => {
                    let h = e.body_as_half_inning_started().unwrap();
                    r.side = if h.half() == ev::HalfInning::Top { 0 } else { 1 };
                    r.inning = h.inning() as u32;
                    r.book.innings = r.book.innings.max(r.inning);
                    r.outs = 0;
                    r.runs_in_half = 0;
                    r.on.clear();
                    r.charged = Default::default();
                    r.visits.clear();
                    r.half_events.clear();
                    r.pa = None;
                }
                EventBody::PlateAppearanceStarted => {
                    r.start_pa(e.body_as_plate_appearance_started().unwrap().batter());
                    if !pa_known {
                        pa_of_play = r.pa;
                    }
                }
                EventBody::PitchResult => {
                    pa_known = true;
                    let x = e.body_as_pitch_result().unwrap();
                    (r.balls, r.strikes) = (x.balls(), x.strikes());
                    let outcome = x.outcome();
                    let (Some(ctx), Some(pit)) = (pa_of_play, pitcher) else { continue };
                    let (bat_in, pit_in) = r.splits(&ctx, pit);
                    let whiff = matches!(
                        outcome,
                        ev::PitchOutcome::SwingingStrike | ev::PitchOutcome::MissedBunt
                    );
                    let called = outcome == ev::PitchOutcome::CalledStrike;
                    let strike = !matches!(outcome, ev::PitchOutcome::Ball | ev::PitchOutcome::HitByPitch);
                    let zone = p.in_zone == Some(true);
                    // Older books required an explicit out-of-zone PitchCrossed.
                    // Today every swing outside the recorded zone is a chase.
                    let chase = p.swung
                        && match p.in_zone {
                            Some(inside) => !inside,
                            None => matches!(
                                scorer,
                                BookScorer::Current(_) | BookScorer::V10 | BookScorer::V11
                            ),
                        };
                    let dms = (p.speed * 10.0).round() as u32;
                    if let Some((s, i)) = r.by_agent.get(&ctx.batter).copied() {
                        for l in r.book.sides[s].batters[i].lines.iter_mut().zip(bat_in).filter_map(|(l, on)| on.then_some(l)) {
                            l.pitches += 1;
                            l.swings += p.swung as u32;
                            l.whiffs += whiff as u32;
                            l.zone += zone as u32;
                            l.zone_swings += (zone && p.swung) as u32;
                            l.chases += chase as u32;
                            l.called += called as u32;
                        }
                    }
                    for l in r.book.sides[pit.0].pitchers[pit.1].lines.iter_mut().zip(pit_in).filter_map(|(l, on)| on.then_some(l)) {
                        l.pitches += 1;
                        l.strikes += strike as u32;
                        l.swings += p.swung as u32;
                        l.whiffs += whiff as u32;
                        l.zone += zone as u32;
                        l.zone_swings += (zone && p.swung) as u32;
                        l.chases += chase as u32;
                        l.called += called as u32;
                        l.fbv_n += p.fastball as u32;
                        l.fbv_dms += if p.fastball { dms } else { 0 };
                    }
                }
                EventBody::RunnerAdvanced => {
                    let a = e.body_as_runner_advanced().unwrap();
                    if (1..=3).contains(&a.to_base()) {
                        r.on.insert(a.runner(), a.to_base());
                    } else {
                        r.on.remove(&a.runner());
                    }
                    if let (0, Some(pit)) = (a.from_base(), pitcher) {
                        r.charged.reach(a.runner(), walk_of.unwrap_or(pit));
                    }
                    if a.cause() == ev::AdvanceCause::Steal {
                        steals += 1;
                        if let Some((s, i)) = r.by_agent.get(&a.runner()).copied() {
                            r.book.sides[s].batters[i].lines[0].sb += 1;
                        }
                        if let Some((s, i)) = pitcher {
                            r.book.sides[s].pitchers[i].lines[0].sb += 1;
                        }
                        if let Some(c) = r.catcher(fielding) {
                            r.book.sides[fielding].fielders[c].line.sb += 1;
                        }
                    }
                }
                EventBody::RunnerOut => {
                    let o = e.body_as_runner_out().unwrap();
                    r.outs += 1;
                    r.on.remove(&o.runner());
                    r.charged.remove(o.runner());
                    if let Some((s, i)) = pitcher {
                        // In the splits of the plate appearance the out was made in (an out on
                        // the bases too), so a split has its innings and its ERA and WHIP.
                        let mut pit_in = [false; PA_SPLITS];
                        pit_in[0] = true;
                        if let Some(ctx) = pa_of_play {
                            pit_in = r.splits(&ctx, (s, i)).1;
                        }
                        for l in r.book.sides[s].pitchers[i].lines.iter_mut().zip(pit_in).filter_map(|(l, on)| on.then_some(l)) {
                            l.outs += 1;
                        }
                    }
                    for i in r.active(fielding) {
                        r.book.sides[fielding].fielders[i].line.outs += 1;
                    }
                    if let Some(&(s, i)) = r.by_field.get(&o.putout()) {
                        r.book.sides[s].fielders[i].line.putouts += 1;
                    }
                    if let Some(assists) = o.assists() {
                        for a in assists {
                            if let Some(&(s, i)) = r.by_field.get(&a) {
                                r.book.sides[s].fielders[i].line.assists += 1;
                            }
                        }
                    }
                    if pickoff {
                        if let Some(&(s, i)) = r.by_agent.get(&o.runner()) { r.book.sides[s].batters[i].lines[0].pickoffs += 1; }
                        if let Some((s, i)) = pitcher { r.book.sides[s].pitchers[i].lines[0].pickoffs += 1; }
                        continue;
                    }
                    // OBR 9.07(h): a tag while trying to steal.
                    let is_batter = pa_of_play.is_some_and(|c| c.batter == o.runner());
                    if !is_batter && !p.in_play && o.kind() == ev::OutKind::Tag {
                        caught += 1;
                        if let Some((s, i)) = r.by_agent.get(&o.runner()).copied() {
                            r.book.sides[s].batters[i].lines[0].cs += 1;
                        }
                        if let Some((s, i)) = pitcher {
                            r.book.sides[s].pitchers[i].lines[0].cs += 1;
                        }
                        if let Some(c) = r.catcher(fielding) {
                            r.book.sides[fielding].fielders[c].line.cs += 1;
                        }
                    }
                }
                EventBody::ScorerRuling => {
                    let x = e.body_as_scorer_ruling().unwrap();
                    if x.kind() == ev::RulingKind::Error {
                        if let Some(&(s,i)) = r.by_field.get(&x.error_agent()) {
                            r.book.sides[s].fielders[i].line.errors += 1;
                        }
                    }
                }
                EventBody::RunScored => {
                    let runner = e.body_as_run_scored().unwrap().runner();
                    r.on.remove(&runner);
                    r.runs_in_half += 1;
                    runs_on_play += 1;
                    let batting = 1 - fielding;
                    if let Some((s, i)) = r.by_agent.get(&runner).copied() {
                        r.book.sides[s].batters[i].lines[0].r += 1;
                    }
                    let charged = r.charged.remove(runner).or(pitcher);
                    if let Some((s, i)) = charged {
                        // In the splits of the plate appearance it scored in, when he is the
                        // pitcher of that plate appearance. A run charged to a pitcher who has
                        // left (an inherited runner) is in his total alone: the batter's side
                        // and the situation are the next pitcher's, not his. So is a run with
                        // no plate appearance (a log that names no batter).
                        let mut pit_in = [false; PA_SPLITS];
                        pit_in[0] = true;
                        if let (Some(ctx), Some(pit)) = (pa_of_play, pitcher) {
                            if pit == (s, i) {
                                pit_in = r.splits(&ctx, pit).1;
                            }
                        }
                        let earned = match &unearned {
                            Some(runs) => !runs.contains(&(index, runner)),
                            None => !super::scored_on_error(play, runner),
                        };
                        for l in r.book.sides[s].pitchers[i].lines.iter_mut().zip(pit_in).filter_map(|(l, on)| on.then_some(l)) {
                            l.r += 1;
                            l.er += earned as u32;
                        }
                    }
                    // The pitchers of record (OBR 9.17, without the five-inning rule for a
                    // starter): they change when the lead changes hands and go when it is lost.
                    let was = r.book.sides[batting].runs as i64 - r.book.sides[fielding].runs as i64;
                    r.book.sides[batting].runs += 1;
                    if let Some(n) = r.pitching[fielding] {
                        let lead = r.book.sides[fielding].runs as i32 - r.book.sides[batting].runs as i32;
                        let st = &mut r.stints[fielding][n];
                        st.lead_min = st.lead_min.min(lead);
                    }
                    if was == 0 {
                        // A side that has not pitched yet has its starter (index 0).
                        r.record = Some(((batting, r.pitching[batting].unwrap_or(0)), charged.unwrap_or((fielding, 0))));
                    } else if was == -1 {
                        r.record = None;
                    }
                }
                EventBody::PlateAppearanceEnded => {
                    ended = e.body_as_plate_appearance_ended();
                    // A plate appearance that starts now is not the one this record ended, also
                    // when no pitch did (an intentional walk).
                    pa_known = true;
                }
                EventBody::HalfInningEnded => {
                    half_closed = true;
                    (r.balls, r.strikes) = (0, 0);
                    // The third out can be a tag during a count or before
                    // pitch one. Keep the pitches and the runner's out, but
                    // exclude the unfinished turn from both RE24 tables.
                    if ended.is_none() {
                        r.visits.pop();
                        r.left_in_count = None;
                        r.left_with_two = None;
                    }
                    r.close_half();
                }
                EventBody::GameEnded => r.book.finished = true,
                _ => {}
            }
        }

        // The plate appearance this record ended.
        if let (Some(pa), Some(ctx), Some(pit)) = (ended, pa_of_play, pitcher) {
            let ruling = ruling.expect("the record has a plate appearance");
            let pit = walk_of.unwrap_or(pit);
            let (bat_in, pit_in) = r.splits(&ctx, pit);
            // The scorer's own ruling (OBR 9.04(b)(1)), so a GIDP and a lost RBI never disagree.
            let gidp = ruling.ground_double_play;
            let intentional = pa.result() == ev::PaResult::IntentionalWalk;
            let mut b = BatLine { pa: 1, rbi: ruling.rbi, gidp: gidp as u32, ..Default::default() };
            let event = match ruling.outcome {
                Outcome::Walk => {
                    b.bb = 1;
                    b.ibb = intentional as u32;
                    EV_BB
                }
                Outcome::HitByPitch => {
                    b.hbp = 1;
                    EV_HBP
                }
                Outcome::Strikeout => {
                    b.k = 1;
                    b.ab = 1;
                    EV_OUT
                }
                Outcome::Hit(bases) => {
                    b.ab = 1;
                    b.h = 1;
                    match bases {
                        2 => b.d2 = 1,
                        3 => b.d3 = 1,
                        4 => b.hr = 1,
                        _ => {}
                    }
                    [EV_1B, EV_1B, EV_2B, EV_3B, EV_HR][(bases as usize).min(4)]
                }
                Outcome::Out | Outcome::ReachedOnError | Outcome::FieldersChoice | Outcome::Undetermined | Outcome::ReachedOnThrowAward => {
                    b.ab = !ruling.sacrifice() as u32;
                    b.sh = ruling.sacrifice_bunt as u32;
                    b.sf = ruling.sacrifice_fly as u32;
                    b.fc = (ruling.outcome == Outcome::FieldersChoice) as u32;
                    EV_OUT
                }
            };
            if let (Some((speed, launch, _)), true) = (p.batted, p.in_play) {
                b.bbe = 1;
                match trajectory(launch) {
                    0 => b.gb = 1,
                    1 => b.ld = 1,
                    2 => b.fb = 1,
                    _ => b.pu = 1,
                }
                b.hard = (speed >= HARD_HIT_MPS) as u32;
                b.ev_dms = (speed * 10.0).round() as u32;
            }
            // A strikeout after a pinch hitter came in with two strikes is the first batter's
            // (OBR 9.15(b)).
            let batter = r.left_with_two.filter(|_| ruling.outcome == Outcome::Strikeout).or_else(|| r.by_agent.get(&ctx.batter).copied());
            if let Some((s, i)) = batter {
                for l in r.book.sides[s].batters[i].lines.iter_mut().zip(bat_in).filter_map(|(l, on)| on.then_some(l)) {
                    l.add(&b);
                }
            }
            let against = PitLine {
                bf: 1,
                ab: b.ab,
                h: b.h,
                d2: b.d2,
                d3: b.d3,
                hr: b.hr,
                bb: b.bb,
                ibb: b.ibb,
                k: b.k,
                hbp: b.hbp,
                sf: b.sf,
                sh: b.sh,
                gidp: b.gidp,
                bbe: b.bbe,
                gb: b.gb,
                ld: b.ld,
                fb: b.fb,
                pu: b.pu,
                hard: b.hard,
                ev_dms: b.ev_dms,
                ..Default::default()
            };
            for l in r.book.sides[pit.0].pitchers[pit.1]
                .lines
                .iter_mut()
                .zip(pit_in)
                .filter_map(|(l, on)| on.then_some(l))
            {
                l.add(&against);
            }
            // The event's part of the run environment. The state after is the state the
            // record left, unless it made the third out. It is counted when its half ends: a
            // half that a walk-off cut short is left out whole (`close_half`).
            let outs_after = before.1 + outs_on_play.len() as u32;
            // (When the record also started the next half-inning the bases are already
            // cleared, but then the third out was made and no state after is used.)
            let end = (outs_after < 3).then(|| state(outs_after, r.bases()));
            r.env_event(half_closed, event, 1, before.0, end, runs_on_play);
            for man in &ran {
                if let Some(&(s, i)) = r.by_agent.get(&man.runner) {
                    let line = &mut r.book.sides[s].batters[i].lines[0];
                    line.xb_chances += man.chance as u32;
                    line.xb_taken += man.taken as u32;
                    line.outs_on_bases += man.out as u32;
                }
                if let Some((event, start, end, runs)) = man.step {
                    r.env_event(half_closed, event, 1, start, end, runs);
                }
            }
            r.book.ran.extend(ran);
            (r.balls, r.strikes) = (0, 0);
            r.left_in_count = None;
            r.left_with_two = None;
        } else if ended.is_none() && (steals > 0 || caught > 0) {
            // A steal or a caught stealing on a pitch that did not end the plate appearance.
            // A double steal is two stolen bases on one change of state, so each is worth
            // half of it.
            let outs_after = before.1 + outs_on_play.len() as u32;
            let end = (outs_after < 3).then(|| state(outs_after, r.bases()));
            let (event, n) = if caught > 0 { (EV_CS, caught) } else { (EV_SB, steals) };
            r.env_event(half_closed, event, n, before.0, end, runs_on_play);
        }

        // Fielding: a ball in play that stayed in the park.
        if p.in_play && !p.home_run {
            let b = p.batted.map_or(0, |(_, launch, spray)| bucket(launch, spray));
            let made_by = p.handler.filter(|_| batted_out).and_then(|a| r.by_field.get(&a).copied()).filter(|(s, _)| *s == fielding);
            let fly = outs_on_play.iter().any(|o| o.kind() == ev::OutKind::FlyOut);
            for i in r.active(fielding) {
                let f = &mut r.book.sides[fielding].fielders[i];
                f.line.bip += 1;
                f.line.opp[b] += 1;
                if made_by == Some((fielding, i)) {
                    f.line.plays += 1;
                    f.line.made[b] += 1;
                    f.line.fly += fly as u32;
                }
            }
        }
    }

    // Decisions and the starters' marks, once the game is over.
    if r.book.finished {
        let (a, h) = (r.book.sides[0].runs, r.book.sides[1].runs);
        // The pitchers of record when the lead was taken for good (a side whose pitcher had
        // not thrown yet has its starter, line 0), and the rest as the box score has them.
        let took_lead = [0, 1].map(|s| r.record.filter(|(w, _)| w.0 == s).map(|(w, l)| (w, Some(l))));
        let outs = [0, 1].map(|s| r.book.sides[s].pitchers.iter().map(|p| p.lines[0].outs).collect::<Vec<_>>());
        let awards = crate::awards(&outs, &mut r.stints, took_lead, [a as i32, h as i32]);
        if let Some((s, i)) = awards.win { r.book.sides[s].pitchers[i].lines[0].w += 1; }
        if let Some((s, i)) = awards.loss { r.book.sides[s].pitchers[i].lines[0].l += 1; }
        if let Some((s, i)) = awards.save { r.book.sides[s].pitchers[i].lines[0].sv += 1; }
        for (s, i) in awards.holds { r.book.sides[s].pitchers[i].lines[0].hld += 1; }
        for side in 0..2 {
            let n = r.book.sides[side].pitchers.len();
            for (i, p) in r.book.sides[side].pitchers.iter_mut().enumerate() {
                let t = &mut p.lines[0];
                if i == 0 {
                    t.cg = (n == 1) as u32;
                    t.sho = (n == 1 && t.r == 0) as u32;
                    t.qs = (t.outs >= 18 && t.er <= 3) as u32;
                } else if i == n - 1 {
                    t.gf = 1;
                }
            }
        }
    }
    // The batters in batting order, a substitute after the man he replaced (as in the box
    // score; the sort keeps the order they came in).
    r.book.sides.iter_mut().for_each(|s| s.batters.sort_by_key(|b| b.who.batting_order));
    r.book.outs = r.outs;
    r.book.bases = r.bases();
    r.book.batting = r.side;
    Ok(r.book)
}
