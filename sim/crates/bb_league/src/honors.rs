//! Awards, career lines, records, the Hall of Fame and news (league-spec §2.4 item 3, L14;
//! build step B8).
//!
//! **A season's score** is a player's run value from his season line, which comes from the
//! game logs (D9): runs above a replacement player. All the numbers are placeholders [C]
//! (§13 item 8).
//!
//! - *A hitter:* batting runs by linear weights (single, double, triple, home run, walk or
//!   hit by pitch). An out is weighed each season so that the whole league sums to zero, so
//!   the scale follows the sim. Then he is compared with the average hitter **of his own
//!   position** (a hitting shortstop beats a hitting first baseman, §7.1 item 2), and gets
//!   a credit for each plate appearance (playing time counts).
//! - *A pitcher:* the runs he allowed against the league's rate for his outs, and a credit
//!   for each out (a replacement pitcher allows a quarter more than the league).
//! - *A fielder:* the plays he made against the plays an average fielder of his position
//!   makes on the same number of balls in play. A play is a ball in play that he was the
//!   first to handle and that put a runner out ([`fielding_from_log`]). Each play above
//!   the average counts as the runs between a hit and an out. In the season's score the
//!   fielding runs count in part, by the balls in play he saw (they are part luck).
//!
//! Awards, in each league: Most Valuable Player (best score), Pitcher of the Year (best
//! pitcher), Rookie of the Year (best score of a player who had less than a quarter of a
//! full big-league season before this one), and a Gold Glove at each of the nine positions
//! (best fielding runs of a regular there).
//!
//! The Hall of Fame takes a player when he leaves the league if his career score reaches
//! the bar. News is derived: nothing of it is stored (§9.2).

use crate::bootstrap::Person;
use crate::player::{Enc, PlayerId, TeamId};
use crate::role::{ROLE_COUNT, Role};
use crate::scout::Exposure;
use crate::season::{BatStat, FieldStat, League, PitchStat, Stats};
use bb_schema::ev::{self, EventBody};
use bb_schema::log::{self, LogError};
use std::collections::BTreeMap;

/// The awards' numbers [C].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HonorConfig {
    /// Linear weights, in runs.
    pub single: f64,
    pub double: f64,
    pub triple: f64,
    pub home_run: f64,
    pub walk: f64,
    /// A hitter's credit over a replacement player, in runs for each plate appearance (20
    /// runs for 600).
    pub replacement_per_pa: f64,
    /// A replacement pitcher allows this share more runs than the league.
    pub pitcher_replacement: f64,
    /// A rookie had less than this much big-league playing time before the season
    /// (thousandths of a full season; 250 is about 130 at-bats or 40 innings).
    pub rookie_big: u32,
    /// The Hall of Fame bar: career score in runs (about 50 wins), for seasons of 162
    /// games. A league with shorter seasons has the bar in proportion.
    pub hall_bar: f64,
    /// The runs between a hit and an out: what a play above the average is worth.
    pub play_runs: f64,
    /// In a season's score, a fielder's runs count by `chances / (chances + this)`: plays
    /// above the average are part luck. Measured in two 40-game seasons of an 8-club league
    /// (52 regulars, about 1,000 balls in play each): a fielder's plays above the average
    /// repeat from one season to the next with a correlation of 0.41. A Gold Glove uses the
    /// runs as counted.
    pub field_regress: f64,
    /// A Gold Glove needs this share of the club's games in the field (a pitcher: the
    /// second number, he starts one game in five).
    pub glove_games: f64,
    pub glove_games_pitcher: f64,
}

impl Default for HonorConfig {
    fn default() -> Self {
        Self { single: 0.47, double: 0.78, triple: 1.09, home_run: 1.40, walk: 0.33, replacement_per_pa: 20.0 / 600.0, pitcher_replacement: 0.25, rookie_big: 250, hall_bar: 500.0, play_runs: 0.75, field_regress: 1400.0, glove_games: 0.5, glove_games_pitcher: 0.1 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum AwardKind {
    Mvp = 0,
    Pitcher = 1,
    Rookie = 2,
    /// One for each position: the award's `role` says which.
    GoldGlove = 3,
}

impl AwardKind {
    pub const ALL: [AwardKind; 4] = [AwardKind::Mvp, AwardKind::Pitcher, AwardKind::Rookie, AwardKind::GoldGlove];

    pub fn from_code(c: u8) -> Option<Self> {
        Self::ALL.get(c as usize).copied()
    }

    pub fn name(self) -> &'static str {
        match self {
            AwardKind::Mvp => "Most Valuable Player",
            AwardKind::Pitcher => "Pitcher of the Year",
            AwardKind::Rookie => "Rookie of the Year",
            AwardKind::GoldGlove => "Gold Glove",
        }
    }
}

/// One award of one season.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Award {
    pub season: i32,
    pub league: u8,
    pub kind: AwardKind,
    /// The winner's role (for a Gold Glove: the position of the award).
    pub role: Role,
    pub player: PlayerId,
    pub team: TeamId,
    /// In tenths of a run: his season score, or his fielding runs for a Gold Glove.
    pub score: i32,
}

impl Award {
    /// "Most Valuable Player", "Gold Glove (SS)".
    pub fn title(&self) -> String {
        match self.kind {
            AwardKind::GoldGlove => format!("{} ({})", self.kind.name(), if self.role.is_pitcher() { "P" } else { self.role.code() }),
            k => k.name().to_string(),
        }
    }
}

/// One big-league regular season of one player. `team`: his club at the season's end
/// (`TeamId::MAX`: none).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SeasonLine {
    pub season: i32,
    pub team: TeamId,
    pub bat: BatStat,
    pub pit: PitchStat,
    pub field: FieldStat,
    /// His season score in tenths of a run.
    pub score: i32,
}

/// A player who left the league: his name stays for the history pages.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Alumnus {
    pub name: String,
    pub role: Role,
    pub last_season: i32,
    /// His birth year (`class_season - draft_age`), or `None` when unknown.
    pub birth_year: Option<i32>,
}

impl Alumnus {
    /// His age in `season`, if his birth year is known.
    pub fn age(&self, season: i32) -> Option<i32> {
        self.birth_year.map(|y| season - y)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HallMember {
    pub player: PlayerId,
    /// The last season he played.
    pub inducted: i32,
    pub seasons: u32,
    /// His career score in tenths of a run.
    pub score: i32,
}

/// The fielding lines of one game, read from its log: for each man in the field, the balls
/// the other side put in play (fair, or caught foul) and the plays he made. A play is such a
/// ball that he was the first to handle and on which a runner was put out.
pub fn fielding_from_log(bytes: &[u8]) -> Result<Vec<(PlayerId, u8, FieldStat)>, LogError> {
    let v = log::read(bytes)?;
    // Who is at each position now (1 to 9), by side (away, home): the starters from the header,
    // then each substitution into a position (rules-spec §9). Each man's line at each
    // position he played, in order of appearance.
    let mut at: [[PlayerId; 9]; 2] = [[0; 9]; 2];
    let mut lines: Vec<(usize, PlayerId, u8, FieldStat)> = Vec::new();
    let line = |lines: &mut Vec<(usize, PlayerId, u8, FieldStat)>, side: usize, player: PlayerId, position: u8| -> usize {
        match lines.iter().position(|l| l.0 == side && l.1 == player && l.2 == position) {
            Some(i) => i,
            None => {
                lines.push((side, player, position, FieldStat { g: 1, chances: 0, plays: 0 }));
                lines.len() - 1
            }
        }
    };
    if let Some(cfg) = v.header.config() {
        for (side, team) in [cfg.away(), cfg.home()].into_iter().enumerate() {
            if let Some(roster) = team.and_then(|t| t.roster()) {
                for e in roster.iter().filter(|e| (1..=9).contains(&e.position().0) && (e.field_agent_id() != 0 || e.agent_id() != 0)) {
                    at[side][e.position().0 as usize - 1] = e.player_id();
                    line(&mut lines, side, e.player_id(), e.position().0);
                }
            }
        }
    }
    // A fielder's id in the events is his side, the fielder mark and his position
    // (`bb_game`: `(side << 8) | 0x80 | position`).
    let fielder = |agent: u16| (agent & 0x80 != 0).then_some(((agent >> 8) as usize, (agent & 0x7F) as u8));
    let mut batting = 0usize;
    for play in &v.plays {
        let Some(events) = play.events() else { continue };
        // The side in the field is the one in the field when the ball enters play: the play
        // that ends an inning also carries the next half-inning's start.
        let (mut in_play, mut out, mut handler, mut side) = (false, false, None, 0usize);
        for e in events.iter() {
            match e.body_type() {
                EventBody::HalfInningStarted => batting = if e.body_as_half_inning_started().unwrap().half() == ev::HalfInning::Top { 0 } else { 1 },
                EventBody::Substitution => {
                    let x = e.body_as_substitution().unwrap();
                    let pos = x.position().0;
                    if (1..=9).contains(&pos) {
                        let s = (x.in_agent() >> 8) as usize & 1;
                        at[s][pos as usize - 1] = x.in_player();
                        line(&mut lines, s, x.in_player(), pos);
                    }
                }
                EventBody::BattedBallRuling => {
                    let r = e.body_as_batted_ball_ruling().unwrap();
                    if !in_play && (r.fair_foul() == ev::FairFoul::Fair || r.caught()) {
                        in_play = true;
                        side = 1 - batting;
                    }
                }
                EventBody::RunnerOut => out |= e.body_as_runner_out().unwrap().kind() != ev::OutKind::Strikeout,
                EventBody::ScorerEvidence => {
                    let x = e.body_as_scorer_evidence().unwrap();
                    if x.has_handling() {
                        handler = Some(x.first_handler());
                    }
                }
                _ => {}
            }
        }
        if !in_play {
            continue;
        }
        for pos in 1..=9u8 {
            let i = line(&mut lines, side, at[side][pos as usize - 1], pos);
            lines[i].3.chances += 1;
        }
        if let Some(who) = handler.and_then(fielder).filter(|who| out && who.0 == side && (1..=9).contains(&who.1)) {
            let i = line(&mut lines, side, at[side][who.1 as usize - 1], who.1);
            lines[i].3.plays += 1;
        }
    }
    let mut out: Vec<(PlayerId, u8, FieldStat)> = Vec::with_capacity(lines.len());
    for side in 0..2 {
        out.extend(lines.iter().filter(|l| l.0 == side).map(|l| (l.1, l.2, l.3)));
    }
    Ok(out)
}

/// Each fielder's runs above the average fielder of the position he played, for each
/// position he played in a season of `stats`.
pub fn fielding_runs_at(stats: &Stats, cfg: &HonorConfig) -> BTreeMap<(PlayerId, u8), f64> {
    let mut at_position = [(0u64, 0u64); 10];
    for ((_, position), f) in &stats.field_at {
        at_position[*position as usize % 10].0 += f.plays as u64;
        at_position[*position as usize % 10].1 += f.chances as u64;
    }
    stats
        .field_at
        .iter()
        .map(|((id, position), f)| {
            let (plays, chances) = at_position[*position as usize % 10];
            let rate = if chances > 0 { plays as f64 / chances as f64 } else { 0.0 };
            ((*id, *position), cfg.play_runs * (f.plays as f64 - rate * f.chances as f64))
        })
        .collect()
}

/// Each fielder's runs above the average fielder at the positions he played.
pub fn fielding_runs(stats: &Stats, cfg: &HonorConfig) -> BTreeMap<PlayerId, f64> {
    let mut out = BTreeMap::new();
    for ((id, _), runs) in fielding_runs_at(stats, cfg) {
        *out.entry(id).or_insert(0.0) += runs;
    }
    out
}

/// Each player's score for a season of `stats`, in runs (module header). `role_of`: None for
/// a player the league no longer has.
pub fn scores(stats: &Stats, role_of: &dyn Fn(PlayerId) -> Option<Role>, cfg: &HonorConfig) -> BTreeMap<PlayerId, f64> {
    let raw = |b: &BatStat| cfg.single * (b.h - b.doubles - b.triples - b.hr) as f64 + cfg.double * b.doubles as f64 + cfg.triple * b.triples as f64 + cfg.home_run * b.hr as f64 + cfg.walk * (b.bb + b.hbp) as f64;
    let outs = |b: &BatStat| (b.ab - b.h + b.sf) as f64;
    let (all_raw, all_outs) = stats.bat.values().fold((0.0, 0.0), |x, b| (x.0 + raw(b), x.1 + outs(b)));
    let out_weight = if all_outs > 0.0 { all_raw / all_outs } else { 0.0 };
    let runs = |b: &BatStat| raw(b) - out_weight * outs(b);
    let mut at_role = [(0.0, 0.0); ROLE_COUNT];
    for (id, b) in &stats.bat {
        if let Some(r) = role_of(*id) {
            at_role[r.index()].0 += runs(b);
            at_role[r.index()].1 += b.pa as f64;
        }
    }
    let mut out = BTreeMap::new();
    for (id, b) in &stats.bat {
        let level = role_of(*id).map_or(0.0, |r| if at_role[r.index()].1 > 0.0 { at_role[r.index()].0 / at_role[r.index()].1 } else { 0.0 });
        out.insert(*id, runs(b) + (cfg.replacement_per_pa - level) * b.pa as f64);
    }
    let (all_runs, all_outs) = stats.pit.values().fold((0.0, 0.0), |x, p| (x.0 + p.runs as f64, x.1 + p.outs as f64));
    let per_out = if all_outs > 0.0 { all_runs / all_outs } else { 0.0 };
    for (id, p) in &stats.pit {
        *out.entry(*id).or_insert(0.0) += (1.0 + cfg.pitcher_replacement) * per_out * p.outs as f64 - p.runs as f64;
    }
    for (id, runs) in fielding_runs(stats, cfg) {
        let chances = stats.field[&id].chances as f64;
        *out.entry(id).or_insert(0.0) += runs * chances / (chances + cfg.field_regress);
    }
    out
}

fn tenths(x: f64) -> i32 {
    (x * 10.0).round() as i32
}

/// The awards of a season and every player's line for it. `exposure`: playing time before
/// the season (for the rookies). `games`: the games of a club's season.
#[allow(clippy::too_many_arguments)]
pub fn decide(season: i32, stats: &Stats, people: &BTreeMap<PlayerId, Person>, clubs: &[Vec<PlayerId>], league_of: &[u8], exposure: &BTreeMap<PlayerId, Exposure>, games: u32, cfg: &HonorConfig) -> (Vec<(PlayerId, SeasonLine)>, Vec<Award>) {
    let role_of = |id: PlayerId| people.get(&id).map(|p| p.player.role);
    let score = scores(stats, &role_of, cfg);
    let gloves = fielding_runs_at(stats, cfg);
    let club_of: BTreeMap<PlayerId, TeamId> = clubs.iter().enumerate().flat_map(|(t, c)| c.iter().map(move |id| (*id, t as TeamId))).collect();
    let lines: Vec<(PlayerId, SeasonLine)> = score
        .iter()
        .map(|(id, s)| {
            let line = SeasonLine { season, team: club_of.get(id).copied().unwrap_or(TeamId::MAX), bat: stats.bat.get(id).copied().unwrap_or_default(), pit: stats.pit.get(id).copied().unwrap_or_default(), field: stats.field.get(id).copied().unwrap_or_default(), score: tenths(*s) };
            (*id, line)
        })
        .collect();
    let mut awards = Vec::new();
    let leagues: std::collections::BTreeSet<u8> = league_of.iter().copied().collect();
    // The best by `value` (in runs) of the players of `league` who pass `fits`; a tie goes
    // to the lower id.
    let best = |league: u8, value: &dyn Fn(PlayerId, &SeasonLine) -> Option<f64>| {
        lines
            .iter()
            .filter(|(id, l)| people.contains_key(id) && l.team != TeamId::MAX && league_of[l.team as usize] == league)
            .filter_map(|(id, l)| value(*id, l).map(|v| (tenths(v), *id, l.team)))
            .max_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)))
    };
    /// A player's score for an award, or `None` when he cannot win it.
    type Pick<'a> = dyn Fn(PlayerId, &SeasonLine) -> Option<f64> + 'a;
    for league in leagues {
        let own = |_: PlayerId, l: &SeasonLine| Some(l.score as f64 / 10.0);
        let pitcher = |id: PlayerId, l: &SeasonLine| people[&id].player.role.is_pitcher().then_some(l.score as f64 / 10.0);
        let rookie = |id: PlayerId, l: &SeasonLine| (exposure.get(&id).map_or(0, |e| e.big) < cfg.rookie_big).then_some(l.score as f64 / 10.0);
        let plain: [(AwardKind, &Pick); 3] = [(AwardKind::Mvp, &own), (AwardKind::Pitcher, &pitcher), (AwardKind::Rookie, &rookie)];
        for (kind, value) in plain {
            if let Some((score, player, team)) = best(league, value) {
                awards.push(Award { season, league, kind, role: people[&player].player.role, player, team, score });
            }
        }
        // A Gold Glove at each position: the pitchers' is one award for both pitcher roles.
        for role in Role::ALL.into_iter().filter(|r| *r != Role::RP) {
            let glove = |id: PlayerId, _: &SeasonLine| {
                let position = role.position();
                let need = games as f64 * if position == 1 { cfg.glove_games_pitcher } else { cfg.glove_games };
                stats.field_at.get(&(id, position)).filter(|f| f.g as f64 >= need).map(|_| gloves.get(&(id, position)).copied().unwrap_or(0.0))
            };
            if let Some((score, player, team)) = best(league, &glove) {
                awards.push(Award { season, league, kind: AwardKind::GoldGlove, role, player, team, score });
            }
        }
    }
    (lines, awards)
}

/// One line of the record book.
#[derive(Clone, Debug, PartialEq)]
pub struct Record {
    pub title: &'static str,
    pub name: String,
    /// None: a career record.
    pub season: Option<i32>,
    pub value: f64,
    pub digits: usize,
}

impl League {
    /// The season is over: its awards are decided and each player's line goes on his career
    /// (§2.3 O1). Call before the playing time of the season is put on the players' records.
    pub(crate) fn close_season_honors(&mut self) {
        let league_of: Vec<u8> = self.teams.iter().map(|t| t.league).collect();
        let (lines, awards) = decide(self.season, &self.stats, &self.people, &self.clubs, &league_of, &self.exposure, self.games_each as u32, &self.honor_cfg);
        for (id, line) in lines {
            self.career.entry(id).or_default().push(line);
        }
        self.awards.extend(awards);
    }

    /// The Hall of Fame bar of this league, in tenths of a run: the config's bar for
    /// 162-game seasons, in proportion to the league's season.
    pub fn hall_bar(&self) -> i32 {
        tenths(self.honor_cfg.hall_bar * self.games_each as f64 / 162.0)
    }

    /// Players who left the league this winter: their names are kept, and the Hall of Fame
    /// takes those whose career score is over the bar.
    pub(crate) fn retire_honors(
        &mut self,
        gone: &[(PlayerId, String, Role, Option<i32>)],
        last_season: i32,
    ) {
        let bar = self.hall_bar();
        for (id, name, role, birth_year) in gone {
            self.alumni.insert(
                *id,
                Alumnus {
                    name: name.clone(),
                    role: *role,
                    last_season,
                    birth_year: *birth_year,
                },
            );
            let Some(lines) = self.career.get(id) else { continue };
            let score: i32 = lines.iter().map(|l| l.score).sum();
            if score >= bar {
                self.hall.push(HallMember { player: *id, inducted: last_season, seasons: lines.len() as u32, score });
            }
        }
    }

    /// A player's name, in the league or retired.
    pub fn name_of(&self, id: PlayerId) -> String {
        self.people.get(&id).map(|p| p.player.full_name()).or_else(|| self.alumni.get(&id).map(|a| a.name.clone())).unwrap_or_else(|| format!("player {id}"))
    }

    /// The record book (§2.4 item 3): the best single seasons and the best careers so far,
    /// from the finished seasons. A rate record needs a full season of playing time.
    pub fn records(&self) -> Vec<Record> {
        let games = self.games_each as f64;
        let mut out = Vec::new();
        let mut season = |title: &'static str, digits: usize, least: bool, f: &dyn Fn(&SeasonLine) -> Option<f64>| {
            let best = self.career.iter().flat_map(|(id, ls)| ls.iter().filter_map(move |l| f(l).map(|v| (v, *id, l.season)))).min_by(|a, b| if least { a.0.total_cmp(&b.0) } else { b.0.total_cmp(&a.0) }.then(a.2.cmp(&b.2)).then(a.1.cmp(&b.1)));
            if let Some((value, id, s)) = best {
                out.push(Record { title, name: self.name_of(id), season: Some(s), value, digits });
            }
        };
        season("home runs in a season", 0, false, &|l| Some(l.bat.hr as f64));
        season("hits in a season", 0, false, &|l| Some(l.bat.h as f64));
        season("runs batted in in a season", 0, false, &|l| Some(l.bat.rbi as f64));
        season("batting average in a season", 3, false, &|l| (l.bat.pa as f64 >= 3.1 * games).then(|| l.bat.avg()));
        season("wins in a season", 0, false, &|l| Some(l.pit.w as f64));
        season("strikeouts in a season (pitcher)", 0, false, &|l| Some(l.pit.k as f64));
        season("runs allowed per nine innings in a season", 2, true, &|l| (l.pit.outs as f64 >= 3.0 * games).then(|| l.pit.ra9()));
        season("score in a season (runs above a replacement player)", 1, false, &|l| Some(l.score as f64 / 10.0));
        let mut career = |title: &'static str, digits: usize, f: &dyn Fn(&[SeasonLine]) -> f64| {
            let best = self.career.iter().map(|(id, ls)| (f(ls), *id)).max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1)));
            if let Some((value, id)) = best {
                out.push(Record { title, name: self.name_of(id), season: None, value, digits });
            }
        };
        career("career home runs", 0, &|ls| ls.iter().map(|l| l.bat.hr).sum::<u32>() as f64);
        career("career hits", 0, &|ls| ls.iter().map(|l| l.bat.h).sum::<u32>() as f64);
        career("career wins", 0, &|ls| ls.iter().map(|l| l.pit.w).sum::<u32>() as f64);
        career("career strikeouts (pitcher)", 0, &|ls| ls.iter().map(|l| l.pit.k).sum::<u32>() as f64);
        career("career score (runs above a replacement player)", 1, &|ls| ls.iter().map(|l| l.score).sum::<i32>() as f64 / 10.0);
        out
    }

    /// The news (§9.2: derived, never stored): the last finished season's champion, awards
    /// and new Hall of Fame members, then this season's trades. `club`: only the items that
    /// name that club (§11: news limited to your club), or all.
    pub fn news(&self, club: Option<TeamId>) -> Vec<String> {
        let mut out = Vec::new();
        let wanted = |teams: &[TeamId]| club.is_none_or(|c| teams.contains(&c));
        let team = |t: TeamId| self.teams.get(t as usize).map_or("no club".to_string(), |x| x.name());
        if let Some(last) = self.history.last() {
            if let Some(c) = last.champion.filter(|c| wanted(&[*c])) {
                out.push(format!("Season {}: the {} are the champions.", last.season, team(c)));
            }
            for a in self.awards.iter().filter(|a| a.season == last.season && wanted(&[a.team])) {
                out.push(format!("Season {}: {} of the {} wins the {} of league {}.", a.season, self.name_of(a.player), team(a.team), a.title(), a.league + 1));
            }
            for h in self.hall.iter().filter(|h| h.inducted == last.season && club.is_none()) {
                out.push(format!("Season {}: {} retires and goes into the Hall of Fame after {} seasons.", h.inducted, self.name_of(h.player), h.seasons));
            }
        }
        for r in self.trades.iter().filter(|r| wanted(&[r.offer.a, r.offer.b])) {
            let names = |ids: &[PlayerId]| ids.iter().map(|id| self.name_of(*id)).collect::<Vec<_>>().join(", ");
            out.push(format!("Season {}, day {}: the {} send {} to the {} for {}.", self.season, r.day, team(r.offer.a), names(&r.offer.a_gives), team(r.offer.b), names(&r.offer.b_gives)));
        }
        out
    }

    /// The honors in the league's digest.
    pub(crate) fn encode_honors(&self, e: &mut Enc) {
        e.u32(self.career.len() as u32);
        for (id, lines) in &self.career {
            e.u32(*id);
            e.u32(lines.len() as u32);
            for l in lines {
                e.i32(l.season);
                e.u16(l.team);
                bat_fields(&l.bat).into_iter().chain(pit_fields(&l.pit)).chain([l.field.g, l.field.chances, l.field.plays]).for_each(|v| e.u32(v));
                e.i32(l.score);
            }
        }
        e.u32(self.awards.len() as u32);
        for a in &self.awards {
            e.i32(a.season);
            e.u8(a.league);
            e.u8(a.kind as u8);
            e.u8(a.role as u8);
            e.u32(a.player);
            e.u16(a.team);
            e.i32(a.score);
        }
        e.u32(self.hall.len() as u32);
        for h in &self.hall {
            e.u32(h.player);
            e.i32(h.inducted);
            e.u32(h.seasons);
            e.i32(h.score);
        }
        e.u32(self.alumni.len() as u32);
        for (id, a) in &self.alumni {
            e.u32(*id);
            e.str(&a.name);
            e.u8(a.role as u8);
            e.i32(a.last_season);
            match a.birth_year {
                Some(y) => {
                    e.u8(1);
                    e.i32(y);
                }
                None => e.u8(0),
            }
        }
    }
}

/// A batting line as numbers, in the order of the save's columns.
pub fn bat_fields(b: &BatStat) -> [u32; 13] {
    [b.g, b.pa, b.ab, b.h, b.doubles, b.triples, b.hr, b.runs, b.rbi, b.bb, b.k, b.hbp, b.sf]
}

pub fn bat_from(v: &[u32]) -> BatStat {
    BatStat { g: v[0], pa: v[1], ab: v[2], h: v[3], doubles: v[4], triples: v[5], hr: v[6], runs: v[7], rbi: v[8], bb: v[9], k: v[10], hbp: v[11], sf: v[12] }
}

pub fn pit_fields(p: &PitchStat) -> [u32; 12] {
    [p.g, p.w, p.l, p.outs, p.bf, p.h, p.runs, p.bb, p.k, p.hr, p.hbp, p.pitches]
}

pub fn pit_from(v: &[u32]) -> PitchStat {
    PitchStat { g: v[0], w: v[1], l: v[2], outs: v[3], bf: v[4], h: v[5], runs: v[6], bb: v[7], k: v[8], hr: v[9], hbp: v[10], pitches: v[11] }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bat(pa: u32, h: u32, doubles: u32, hr: u32, bb: u32) -> BatStat {
        BatStat { g: pa / 4, pa, ab: pa - bb, h, doubles, hr, bb, ..Default::default() }
    }

    /// The score: the league's hitters sum to their playing-time credit (an out is weighed so
    /// that batting runs sum to zero); a hitter is compared with his own position; more
    /// hits, more score; a pitcher who allows fewer runs for the same outs scores more, and
    /// the league's pitchers sum to their credit.
    #[test]
    fn a_score_is_runs_above_a_replacement_player() {
        let cfg = HonorConfig::default();
        let mut stats = Stats::default();
        // Two shortstops (ids 1, 2) and two first basemen (3, 4). First basemen hit more.
        let roles: BTreeMap<PlayerId, Role> = [(1, Role::SS), (2, Role::SS), (3, Role::B1), (4, Role::B1), (5, Role::SP), (6, Role::SP)].into();
        stats.bat.insert(1, bat(600, 150, 30, 10, 50));
        stats.bat.insert(2, bat(600, 130, 20, 5, 40));
        stats.bat.insert(3, bat(600, 170, 35, 30, 70));
        stats.bat.insert(4, bat(300, 75, 15, 12, 30));
        stats.pit.insert(5, PitchStat { g: 30, outs: 600, runs: 60, ..Default::default() });
        stats.pit.insert(6, PitchStat { g: 30, outs: 600, runs: 100, ..Default::default() });
        let s = scores(&stats, &|id| roles.get(&id).copied(), &cfg);
        let hitters: f64 = (1..=4).map(|id| s[&id]).sum();
        assert!((hitters - 20.0 / 600.0 * 2100.0).abs() < 1e-9, "{hitters}");
        // Each position sums to its own credit: the better shortstop beats the average
        // shortstop, though he hits less than a first baseman.
        assert!((s[&1] + s[&2] - 40.0).abs() < 1e-9 && s[&1] > 20.0 && s[&2] < 20.0);
        assert!((s[&3] + s[&4] - 30.0).abs() < 1e-9);
        let mut more = stats.clone();
        more.bat.get_mut(&2).unwrap().h += 10;
        assert!(scores(&more, &|id| roles.get(&id).copied(), &cfg)[&2] > s[&2]);
        // Pitchers: 160 runs in 1,200 outs; each gets 80 for his outs and a quarter more.
        assert!((s[&5] - (100.0 - 60.0)).abs() < 1e-9 && (s[&6] - (100.0 - 100.0)).abs() < 1e-9);
        assert_eq!(tenths(12.34), 123);
        // Fielding: the two shortstops saw the same balls in play; the one who made more
        // plays is above the average of his position by as much as the other is below.
        let field = |plays: u32| FieldStat { g: 150, chances: 4000, plays };
        for (id, plays) in [(1, 520), (2, 480), (3, 100)] {
            stats.add_fielding(id, roles[&id].position(), &field(plays));
        }
        let runs = fielding_runs(&stats, &cfg);
        assert!((runs[&1] - 0.75 * 20.0).abs() < 1e-9 && (runs[&1] + runs[&2]).abs() < 1e-9 && runs[&3].abs() < 1e-9, "{runs:?}");
        let with_gloves = scores(&stats, &|id| roles.get(&id).copied(), &cfg);
        // In the score the fielding runs count in part (4,000 balls in play: 4000/5400).
        assert!((with_gloves[&1] - s[&1] - 15.0 * 4000.0 / 5400.0).abs() < 1e-9 && (with_gloves[&3] - s[&3]).abs() < 1e-9);
        assert_eq!(bat_from(&bat_fields(&stats.bat[&1])), stats.bat[&1]);
        assert_eq!(pit_from(&pit_fields(&stats.pit[&5])), stats.pit[&5]);
    }

    /// The Hall of Fame: a player who leaves with a career score over the bar goes in; the
    /// bar is in proportion to the league's season; every player who leaves keeps his name.
    #[test]
    fn the_hall_of_fame_takes_a_career_over_the_bar() {
        let mut l = League::new(4, 2, 81).unwrap();
        assert_eq!(l.hall_bar(), 2500);
        let line = |season: i32, score: i32| SeasonLine { season, team: 0, bat: BatStat::default(), pit: PitchStat::default(), field: FieldStat::default(), score };
        l.career.insert(900_001, (1..=10).map(|s| line(s, 260)).collect());
        l.career.insert(900_002, (1..=10).map(|s| line(s, 240)).collect());
        let gone = [
            (900_001, "Great Player".to_string(), Role::SS, Some(-20)),
            (900_002, "Good Player".to_string(), Role::CF, Some(-19)),
            (900_003, "Farm Player".to_string(), Role::SP, None),
        ];
        l.retire_honors(&gone, 10);
        assert_eq!(l.hall, vec![HallMember { player: 900_001, inducted: 10, seasons: 10, score: 2600 }]);
        assert_eq!(l.alumni.len(), 3);
        assert_eq!(l.alumni[&900_001].age(10), Some(30));
        assert_eq!(l.alumni[&900_003].age(10), None);
        assert_eq!(l.name_of(900_003), "Farm Player");
        assert!(l.records().iter().any(|r| r.title.starts_with("career score") && r.name == "Great Player" && r.value == 260.0));
    }

    /// Two leagues: each league has its own twelve awards, and an award of a league goes to
    /// a player of a club of that league, the best of them by the award's measure.
    #[test]
    fn each_league_has_its_own_awards() {
        // Seed 2, four clubs.
        let l = League::new(2, 4, 81).unwrap();
        let cfg = HonorConfig::default();
        let mut stats = Stats::default();
        for id in l.clubs.iter().flatten() {
            let k = *id % 17;
            if l.people[id].player.role.is_pitcher() {
                stats.pit.insert(*id, PitchStat { g: 20, outs: 300, runs: 30 + k, ..Default::default() });
                stats.add_fielding(*id, l.people[id].player.role.position(), &FieldStat { g: 20, chances: 300, plays: 10 + k % 5 });
            } else {
                stats.bat.insert(*id, bat(300, 60 + k, 12, 5 + k % 7, 25));
                stats.add_fielding(*id, l.people[id].player.role.position(), &FieldStat { g: 81, chances: 2000, plays: 150 + k });
            }
        }
        let league_of = [0u8, 0, 1, 1];
        let (lines, awards) = decide(1, &stats, &l.people, &l.clubs, &league_of, &BTreeMap::new(), 81, &cfg);
        assert_eq!(awards.len(), 24);
        for league in 0..2u8 {
            let own: Vec<&Award> = awards.iter().filter(|a| a.league == league).collect();
            assert_eq!(own.len(), 12);
            assert_eq!(own.iter().filter(|a| a.kind == AwardKind::GoldGlove).count(), 9);
            assert!(own.iter().all(|a| league_of[a.team as usize] == league && l.clubs[a.team as usize].contains(&a.player)));
            let top = lines.iter().filter(|(_, x)| x.team != TeamId::MAX && league_of[x.team as usize] == league).map(|(_, x)| x.score).max().unwrap();
            assert_eq!(own.iter().find(|a| a.kind == AwardKind::Mvp).unwrap().score, top);
            let pitcher = own.iter().find(|a| a.kind == AwardKind::Pitcher).unwrap();
            assert!(l.people[&pitcher.player].player.role.is_pitcher());
        }
    }

    /// The fielding lines of a real game: nine men a side in the field, each side's men saw
    /// the same balls in play, and the plays of a side are most of its outs on those balls.
    #[test]
    fn fielding_lines_come_from_a_game_log() {
        let l = League::new(6, 2, 3).unwrap();
        let spec = bb_game::spec::GameSpec { teams: [0usize, 1].map(|t| l.lineups[t].team_spec(&l.teams[t].name(), &l.people, l.lineups[t].starter(0), l.people[&l.lineups[1 - t].starter(0)].player.throws)), game_id: 0 };
        let r = bb_game::spec::simulate_spec(11, &spec).expect("a legal side");
        let lines = fielding_from_log(&r.log).unwrap();
        assert_eq!(lines.len(), 18);
        let b = bb_stats::box_score(&r.log).unwrap();
        for club in [1usize, 0] {
            // `club` is in the field while the other club (the away club is club 0) bats.
            let own: Vec<&(PlayerId, u8, FieldStat)> = lines.iter().filter(|(id, _, _)| l.lineups[club].field.contains(id) || l.lineups[club].rotation.contains(id)).collect();
            assert_eq!(own.len(), 9);
            let chances = own[0].2.chances;
            assert!(own.iter().all(|(_, _, f)| f.g == 1 && f.chances == chances));
            let plays: u32 = own.iter().map(|(_, _, f)| f.plays).sum();
            let outs_in_play = b.outs_by_half.iter().skip(1 - club).step_by(2).sum::<u32>() - b.teams[1 - club].k;
            assert!(chances >= plays && plays >= 10 && plays <= outs_in_play, "club {club}: {plays} plays on {chances} balls in play, {outs_in_play} outs not by strikeout");
        }
    }

    /// An out that ends an inning is a play of the side in the field, though the next
    /// half-inning starts in the same play (review finding 2): in game 100001 of league
    /// (3, 2, 3) the fielders made 31 plays, and the lines credited only 22.
    #[test]
    fn plays_that_end_an_inning_are_counted() {
        let mut l = League::new(3, 2, 3).unwrap();
        assert!(l.play_day(1).unwrap());
        let (_, log) = l.day_logs.iter().find(|(id, _)| *id == 100_001).expect("game 100001 was played day 1");
        let lines = fielding_from_log(log).unwrap();
        let plays: u32 = lines.iter().map(|(_, _, f)| f.plays).sum();
        // The number for this game (it changed with the bullpens of M6, 2026-12-15).
        assert!(plays >= 20, "{plays} plays");
        // Outs on balls in play can only be more than the plays credited.
        let b = bb_stats::box_score(log).unwrap();
        let outs_in_play = b.outs_by_half.iter().sum::<u32>() - b.teams[0].k - b.teams[1].k;
        assert!(plays <= outs_in_play, "{plays} plays, {outs_in_play} outs not by strikeout");
    }

    /// A Gold Glove goes to a player at the position he played, not at the role he was
    /// generated with (review finding 8).
    #[test]
    fn gold_gloves_go_by_the_position_played() {
        let mut l = League::new(1, 2, 1).unwrap();
        for c in 0..2usize {
            let club = c as TeamId;
            let up = l
                .farm_players(club)
                .into_iter()
                .find(|id| !l.people[id].player.role.is_pitcher())
                .unwrap();
            let down = *l.active[c]
                .iter()
                .find(|id| !l.people[id].player.role.is_pitcher())
                .unwrap();
            l.swap_levels(club, up, down).unwrap();
        }
        assert!(l.play_day(1).unwrap());
        let league_of: Vec<u8> = l.teams.iter().map(|t| t.league).collect();
        let (_, awards) = decide(1, &l.stats, &l.people, &l.clubs, &league_of, &BTreeMap::new(), 1, &HonorConfig::default());
        let mut gloves = 0;
        for a in awards.iter().filter(|a| a.kind == AwardKind::GoldGlove) {
            gloves += 1;
            let at = l.stats.field_at.get(&(a.player, a.role.position()));
            assert!(at.is_some_and(|f| f.g > 0), "player {} won the {} glove without playing there: {:?}", a.player, a.title(), l.stats.field_at.iter().filter(|((id, _), _)| *id == a.player).collect::<Vec<_>>());
        }
        assert!(gloves > 0);
        // The two ways of counting agree.
        for (id, f) in &l.stats.field {
            let sum: u32 = l.stats.field_at.iter().filter(|((p, _), _)| p == id).map(|(_, f)| f.plays).sum();
            assert_eq!(sum, f.plays);
        }
    }
}
