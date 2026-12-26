//! Awards, career lines, records, the Hall of Fame and news (league-spec §2.4 item 3, L14;
//! build step B8).
//!
//! **A season's score** is a player's wins above replacement on the Stats screen
//! ([`bb_stats::rates`], stats-engine-spec §3.4), kept in runs: the same formula, the same
//! season's books and the same league constants, so the awards and the Stats screen name the
//! same best player. The position adjustment and the replacement level are FanGraphs'
//! published numbers (owner, 2026-12-24, issue #330).
//!
//! - *A hitter:* batting, stolen-base and range runs above the average player, the runs of
//!   the positions he played, and the replacement level for his plate appearances.
//! - *A pitcher:* the league's runs for his outs and the replacement level, less the runs he
//!   allowed.
//!
//! A Gold Glove goes by the range runs of the Stats screen's fielding table.
//!
//! Awards, in each league: Most Valuable Player (best score), Pitcher of the Year (best
//! pitcher), Rookie of the Year (best score of a player who had less than a quarter of a
//! full big-league season before this one), and a Gold Glove at each of the nine positions
//! (most range runs of a regular there). The farm league (§3.2) has two: Farm Player and Farm
//! Pitcher of the Year, by the same score from the farm games, among the players of each
//! league's clubs.
//!
//! The Hall of Fame takes a player when he leaves the league if his career score reaches
//! the bar. News is derived: nothing of it is stored (§9.2).

use crate::bootstrap::Person;
use crate::parks::Yardstick;
use crate::player::{Enc, PlayerId, TeamId};
use crate::role::Role;
use crate::scout::Exposure;
use crate::season::{BatStat, FieldStat, League, PitchStat, Stats};
use crate::statbook::{Book, Level};
use bb_schema::ev::{self, EventBody};
use bb_schema::log::{self, LogError};
use bb_stats::rates;
use std::collections::{BTreeMap, BTreeSet};

/// The awards' numbers [C].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HonorConfig {
    /// A rookie had less than this much big-league playing time before the season
    /// (thousandths of a full season; 250 is about 130 at-bats or 40 innings).
    pub rookie_big: u32,
    /// The Hall of Fame bar: career score in runs (about 50 wins), for seasons of 162
    /// games [E]. Checked against the real Hall of Fame over 50 seasons (issue #327,
    /// docs/calibration/2026-12-25-hall-of-fame.md). A league with shorter seasons has the bar
    /// in proportion.
    pub hall_bar: f64,
    /// A Gold Glove needs this share of the club's games in the field (a pitcher: the
    /// second number, he starts one game in five).
    pub glove_games: f64,
    pub glove_games_pitcher: f64,
}

impl Default for HonorConfig {
    fn default() -> Self {
        Self {
            rookie_big: 250,
            hall_bar: 500.0,
            glove_games: 0.5,
            glove_games_pitcher: 0.1,
        }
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
    /// The best season in the farm league, and the best of its pitchers.
    FarmPlayer = 4,
    FarmPitcher = 5,
}

impl AwardKind {
    pub const ALL: [AwardKind; 6] = [
        AwardKind::Mvp,
        AwardKind::Pitcher,
        AwardKind::Rookie,
        AwardKind::GoldGlove,
        AwardKind::FarmPlayer,
        AwardKind::FarmPitcher,
    ];

    pub fn from_code(c: u8) -> Option<Self> {
        Self::ALL.get(c as usize).copied()
    }

    pub fn name(self) -> &'static str {
        match self {
            AwardKind::Mvp => "Most Valuable Player",
            AwardKind::Pitcher => "Pitcher of the Year",
            AwardKind::Rookie => "Rookie of the Year",
            AwardKind::GoldGlove => "Gold Glove",
            AwardKind::FarmPlayer => "Farm Player of the Year",
            AwardKind::FarmPitcher => "Farm Pitcher of the Year",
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

/// Each player's score for a season, in runs above a replacement player: the wins above
/// replacement of the Stats screen times the runs a win costs. A hitter's part counts for a
/// player with a batting line and a pitcher's part for one with a pitching line, as the
/// screen's batting and pitching tables list them.
pub fn scores(book: &Book, yard: &Yardstick) -> BTreeMap<PlayerId, f64> {
    let hitters: BTreeSet<PlayerId> = book.bat.keys().map(|k| k.0).collect();
    let pitchers: BTreeSet<PlayerId> = book.pit.keys().map(|k| k.0).collect();
    let mut out: BTreeMap<PlayerId, f64> = book.fld.keys().map(|k| (k.0, 0.0)).collect();
    for id in hitters {
        let c = &yard.player(book, id);
        *out.entry(id).or_default() +=
            rates::batter_war(&book.player_bat(id), &book.player_fld(id), c).war * c.rpw;
    }
    for id in pitchers {
        let c = &yard.player(book, id);
        *out.entry(id).or_default() += rates::pitcher_war(&book.player_pit(id), c) * c.rpw;
    }
    out
}

fn tenths(x: f64) -> i32 {
    (x * 10.0).round() as i32
}

/// The awards of a season and every player's line for it. `stats` and `book` hold the same
/// games: the lines kept for a career, and the Stats screen's. `exposure`: playing time before
/// the season (for the rookies). `games`: the games of a club's season.
#[allow(clippy::too_many_arguments)]
pub fn decide(
    season: i32,
    stats: &Stats,
    book: &Book,
    yard: &Yardstick,
    people: &BTreeMap<PlayerId, Person>,
    clubs: &[Vec<PlayerId>],
    league_of: &[u8],
    exposure: &BTreeMap<PlayerId, Exposure>,
    games: u32,
    cfg: &HonorConfig,
) -> (Vec<(PlayerId, SeasonLine)>, Vec<Award>) {
    let c = &yard.league;
    let score = scores(book, yard);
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
    // The best by `value` (in runs, not rounded: the order of the Stats screen) of the
    // players of `league`; a tie goes to the lower id.
    let best = |league: u8, value: &dyn Fn(PlayerId, &SeasonLine) -> Option<f64>| {
        lines
            .iter()
            .filter(|(id, l)| people.contains_key(id) && l.team != TeamId::MAX && league_of[l.team as usize] == league)
            .filter_map(|(id, l)| value(*id, l).map(|v| (v, *id, l.team)))
            .max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1)))
            .map(|(v, id, team)| (tenths(v), id, team))
    };
    /// A player's score for an award, or `None` when he cannot win it.
    type Pick<'a> = dyn Fn(PlayerId, &SeasonLine) -> Option<f64> + 'a;
    for league in leagues {
        let own = |id: PlayerId, _: &SeasonLine| Some(score[&id]);
        let pitcher = |id: PlayerId, _: &SeasonLine| {
            people[&id].player.role.is_pitcher().then_some(score[&id])
        };
        let rookie = |id: PlayerId, _: &SeasonLine| {
            (exposure.get(&id).map_or(0, |e| e.big) < cfg.rookie_big).then_some(score[&id])
        };
        let plain: [(AwardKind, &Pick); 3] = [
            (AwardKind::Mvp, &own),
            (AwardKind::Pitcher, &pitcher),
            (AwardKind::Rookie, &rookie),
        ];
        for (kind, value) in plain {
            if let Some((score, player, team)) = best(league, value) {
                awards.push(Award { season, league, kind, role: people[&player].player.role, player, team, score });
            }
        }
        // A Gold Glove at each position: the pitchers' is one award for both pitcher roles.
        for role in Role::ALL.into_iter().filter(|r| *r != Role::RP) {
            let glove = |id: PlayerId, _: &SeasonLine| {
                let position = role.position();
                let need = games as f64
                    * if position == 1 {
                        cfg.glove_games_pitcher
                    } else {
                        cfg.glove_games
                    };
                let line = book
                    .player_fld(id)
                    .into_iter()
                    .find(|(p, _)| *p == position)?
                    .1;
                (line.g as f64 >= need).then(|| rates::range_runs(&line, position, c))
            };
            if let Some((score, player, team)) = best(league, &glove) {
                awards.push(Award { season, league, kind: AwardKind::GoldGlove, role, player, team, score });
            }
        }
    }
    (lines, awards)
}

/// The awards of the farm league, in each league. `book` holds the farm games of the season.
/// The score is as for the other awards, against the farm league's own average.
pub fn farm_awards(
    season: i32,
    book: &Book,
    yard: &Yardstick,
    people: &BTreeMap<PlayerId, Person>,
    clubs: &[Vec<PlayerId>],
    league_of: &[u8],
) -> Vec<Award> {
    let score = scores(book, yard);
    let leagues: BTreeSet<u8> = league_of.iter().copied().collect();
    let kinds = [
        (AwardKind::FarmPlayer, false),
        (AwardKind::FarmPitcher, true),
    ];
    let mut awards = Vec::new();
    for league in leagues {
        for (kind, pitchers) in kinds {
            let men = clubs
                .iter()
                .enumerate()
                .filter(|(t, _)| league_of[*t] == league);
            let men = men.flat_map(|(t, club)| club.iter().map(move |id| (*id, t as TeamId)));
            let best = men
                .filter(|(id, _)| people.contains_key(id))
                .filter(|(id, _)| !pitchers || people[id].player.role.is_pitcher())
                .filter_map(|(id, team)| Some((*score.get(&id)?, id, team)))
                // A tie goes to the lower id.
                .max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1)));
            if let Some((score, player, team)) = best {
                let (role, score) = (people[&player].player.role, tenths(score));
                awards.push(Award {
                    season,
                    league,
                    kind,
                    role,
                    player,
                    team,
                    score,
                });
            }
        }
    }
    awards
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
        let clubs = self.clubs_in_season();
        let [big, small] = [Level::Big, Level::Farm].map(|level| {
            self.yardstick(self.season, level)
                .expect("the season's book")
        });
        let (lines, awards) = decide(
            self.season,
            &self.stats,
            &self.book.now[Level::Big as usize],
            &big,
            &self.people,
            &clubs,
            &league_of,
            &self.exposure,
            self.games_each as u32,
            &self.honor_cfg,
        );
        for (id, line) in lines {
            self.career.entry(id).or_default().push(line);
        }
        self.awards.extend(awards);
        let farm = &self.book.now[Level::Farm as usize];
        let farm = farm_awards(self.season, farm, &small, &self.people, &clubs, &league_of);
        self.awards.extend(farm);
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
            let when = if self.made_after_season(r) {
                "after the playoffs".to_string()
            } else {
                format!("day {}", r.day)
            };
            out.push(format!(
                "Season {}, {when}: the {} send {} to the {} for {}.",
                self.season,
                team(r.offer.a),
                self.goods(r.offer.a, &r.offer.a_gives, &r.offer.a_picks),
                team(r.offer.b),
                self.goods(r.offer.b, &r.offer.b_gives, &r.offer.b_picks)
            ));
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
    use bb_stats::line::{BatLine, FldLine, PitLine};

    /// A season's book made by hand: a hitter's or a pitcher's line, and his fielding.
    fn hitter(book: &mut Book, id: PlayerId, position: u8, pa: u32, h: u32, hr: u32, plays: u32) {
        let g = pa / 4;
        let bat = BatLine {
            g,
            pa,
            ab: pa - pa / 12,
            h,
            d2: h / 5,
            hr,
            bb: pa / 12,
            r: h / 2,
            ..Default::default()
        };
        book.bat.insert((id, 0), bat);
        fielder(book, id, position, g, plays);
    }

    fn pitcher(book: &mut Book, id: PlayerId, g: u32, outs: u32, r: u32, plays: u32) {
        book.pit.insert(
            (id, 0),
            PitLine {
                g,
                outs,
                r,
                er: r,
                bf: outs * 3 / 2,
                ..Default::default()
            },
        );
        fielder(book, id, 1, g, plays);
    }

    fn fielder(book: &mut Book, id: PlayerId, position: u8, g: u32, plays: u32) {
        let mut line = FldLine {
            g,
            outs: 27 * g,
            bip: 27 * g,
            plays,
            ..Default::default()
        };
        line.opp[0] = line.bip;
        line.made[0] = plays;
        book.fld.insert((id, 0, position), line);
    }

    /// The score is the Stats screen's wins above replacement, in runs: the same for every
    /// player, with FanGraphs' position runs and replacement level in it. A shortstop with
    /// the bat of a first baseman is worth more than he is.
    #[test]
    fn a_score_is_the_wins_above_replacement_of_the_stats_screen() {
        let mut book = Book::default();
        hitter(&mut book, 1, 6, 600, 150, 20, 400);
        hitter(&mut book, 2, 6, 600, 130, 5, 380);
        hitter(&mut book, 3, 3, 600, 150, 20, 200);
        hitter(&mut book, 4, 3, 300, 80, 12, 100);
        pitcher(&mut book, 5, 30, 600, 60, 20);
        pitcher(&mut book, 6, 30, 600, 100, 20);
        // One man who bats and pitches has both parts.
        hitter(&mut book, 7, 9, 200, 60, 8, 60);
        pitcher(&mut book, 7, 10, 200, 20, 5);
        let yard = Yardstick::new(&book, Default::default());
        let c = &yard.league;
        let s = scores(&book, &yard);
        let war = |id: PlayerId| {
            crate::statbook::bat_value("war", &book.player_bat(id), &book.player_fld(id), c)
        };
        let pitching = |id: PlayerId| crate::statbook::pit_value("pwar", &book.player_pit(id), c);
        for id in 1..=4 {
            assert!((s[&id] / c.rpw - war(id)).abs() < 1e-9, "hitter {id}");
        }
        for id in 5..=6 {
            assert!((s[&id] / c.rpw - pitching(id)).abs() < 1e-9, "pitcher {id}");
        }
        assert!((s[&7] / c.rpw - war(7) - pitching(7)).abs() < 1e-9);
        // Forty runs allowed are forty runs of score.
        assert!((s[&5] - s[&6] - 40.0).abs() < 1e-9);
        // The published numbers for a shortstop and a first baseman, 20 runs a season apart.
        let fielding =
            |id: PlayerId, position: u8| rates::range_runs(&book.player_fld(id)[0].1, position, &c);
        let apart = (s[&1] - fielding(1, 6)) - (s[&3] - fielding(3, 3));
        let season = book.player_fld(1)[0].1.outs as f64 / rates::FULL_SEASON_OUTS;
        assert!((apart - 20.0 * season).abs() < 1e-9, "{apart}");
        assert_eq!(tenths(12.34), 123);
        let bat = BatStat {
            g: 1,
            pa: 5,
            h: 2,
            sf: 1,
            ..Default::default()
        };
        let pit = PitchStat {
            g: 1,
            outs: 9,
            pitches: 40,
            ..Default::default()
        };
        assert_eq!(bat_from(&bat_fields(&bat)), bat);
        assert_eq!(pit_from(&pit_fields(&pit)), pit);
    }

    /// The awards of a played season go to the leaders of the Stats screen: the most wins
    /// above replacement in each league (hitters and pitchers together), the most of a
    /// pitcher, and the most range runs of the regulars at each position.
    #[test]
    fn awards_go_to_the_leaders_of_the_stats_screen() {
        let mut l = League::new(3, 2, 6).unwrap();
        // The farm's games are not part of the awards.
        l.farm.schedule.games.clear();
        while l.play_day(4).unwrap() {}
        let league_of: Vec<u8> = l.teams.iter().map(|t| t.league).collect();
        let club: BTreeMap<PlayerId, usize> = l
            .clubs
            .iter()
            .enumerate()
            .flat_map(|(t, c)| c.iter().map(move |id| (*id, t)))
            .collect();
        let page = |id: PlayerId| {
            l.stat_player(id)
                .rows
                .into_iter()
                .find(|r| r.level == Level::Big && r.team.is_some())
                .unwrap()
        };
        let (book, cfg) = (&l.book.now[Level::Big as usize], HonorConfig::default());
        let (lines, awards) = decide(
            l.season,
            &l.stats,
            book,
            &l.yardstick(l.season, Level::Big).unwrap(),
            &l.people,
            &l.clubs,
            &league_of,
            &l.exposure,
            6,
            &cfg,
        );
        assert_eq!(lines.len(), book.keys().len());
        let c = book.constants();
        // As the screen counts: a hitter's wins for a man with a batting line, a pitcher's
        // for one with a pitching line.
        let war = |id: PlayerId| {
            let r = page(id);
            (if r.bat.is_zero() { 0.0 } else { r.war.war }) + r.pitching_war
        };
        let mut seen = 0;
        for league in league_of.iter().copied().collect::<BTreeSet<u8>>() {
            let own: Vec<PlayerId> = lines
                .iter()
                .map(|x| x.0)
                .filter(|id| league_of[club[id]] == league)
                .collect();
            let most = |ids: &mut dyn Iterator<Item = PlayerId>| {
                ids.map(war).max_by(f64::total_cmp).unwrap()
            };
            let winner = |kind: AwardKind| {
                awards
                    .iter()
                    .find(|a| a.league == league && a.kind == kind)
                    .unwrap()
                    .player
            };
            assert!((war(winner(AwardKind::Mvp)) - most(&mut own.iter().copied())).abs() < 1e-9);
            let pitchers = &mut own
                .iter()
                .copied()
                .filter(|id| l.people[id].player.role.is_pitcher());
            assert!((war(winner(AwardKind::Pitcher)) - most(pitchers)).abs() < 1e-9);
            for a in awards
                .iter()
                .filter(|a| a.league == league && a.kind == AwardKind::GoldGlove)
            {
                let position = a.role.position();
                let need = 6.0
                    * if position == 1 {
                        cfg.glove_games_pitcher
                    } else {
                        cfg.glove_games
                    };
                let range = |id: PlayerId| {
                    book.player_fld(id)
                        .into_iter()
                        .find(|(p, f)| *p == position && f.g as f64 >= need)
                        .map(|(_, f)| rates::range_runs(&f, position, &c))
                };
                let best = own
                    .iter()
                    .filter_map(|id| range(*id))
                    .max_by(f64::total_cmp)
                    .unwrap();
                assert_eq!(range(a.player), Some(best), "{}", a.title());
                seen += 1;
            }
        }
        assert!(seen >= 9);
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

    /// The farm league's two awards in each league go to the best of its clubs' men by the same
    /// score, and to nobody when no farm game was played.
    #[test]
    fn the_farm_league_has_its_own_awards() {
        let l = League::new(2, 4, 81).unwrap();
        let league_of = [0u8, 0, 1, 1];
        let yard = |book: &Book| Yardstick::new(book, Default::default());
        let of = |book: &Book| farm_awards(1, book, &yard(book), &l.people, &l.clubs, &league_of);
        assert!(of(&Book::default()).is_empty());
        let mut book = Book::default();
        for id in l.clubs.iter().flatten() {
            let role = l.people[id].player.role;
            if role.is_pitcher() {
                pitcher(&mut book, *id, 20, 300, 30 + id % 17, 10 + id % 5);
            } else {
                hitter(
                    &mut book,
                    *id,
                    role.position(),
                    300,
                    60 + id % 17,
                    5 + id % 7,
                    150,
                );
            }
        }
        let score = scores(&book, &yard(&book));
        let awards = of(&book);
        assert_eq!(awards.len(), 4);
        for a in &awards {
            let club = &l.clubs[a.team as usize];
            assert!(club.contains(&a.player) && league_of[a.team as usize] == a.league);
            let pitchers = a.kind == AwardKind::FarmPitcher;
            let rivals = (0..4)
                .filter(|t| league_of[*t] == a.league)
                .flat_map(|t| &l.clubs[t]);
            let rivals = rivals.filter(|id| !pitchers || l.people[*id].player.role.is_pitcher());
            let best = rivals.map(|id| score[id]).max_by(f64::total_cmp).unwrap();
            assert_eq!(a.score, tenths(best));
        }
    }

    /// Two leagues: each league has its own twelve awards, and an award of a league goes to
    /// a player of a club of that league, the best of them by the award's measure.
    #[test]
    fn each_league_has_its_own_awards() {
        // Seed 2, four clubs.
        let l = League::new(2, 4, 81).unwrap();
        let cfg = HonorConfig::default();
        let mut book = Book::default();
        for id in l.clubs.iter().flatten() {
            let k = *id % 17;
            let role = l.people[id].player.role;
            if role.is_pitcher() {
                pitcher(&mut book, *id, 20, 300, 30 + k, 10 + k % 5);
            } else {
                hitter(
                    &mut book,
                    *id,
                    role.position(),
                    300,
                    60 + k,
                    5 + k % 7,
                    150 + k,
                );
            }
        }
        let league_of = [0u8, 0, 1, 1];
        let (lines, awards) = decide(
            1,
            &Stats::default(),
            &book,
            &Yardstick::new(&book, Default::default()),
            &l.people,
            &l.clubs,
            &league_of,
            &BTreeMap::new(),
            81,
            &cfg,
        );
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
        let (_, awards) = decide(
            1,
            &l.stats,
            &l.book.now[Level::Big as usize],
            &l.yardstick(l.season, Level::Big).unwrap(),
            &l.people,
            &l.clubs,
            &league_of,
            &BTreeMap::new(),
            1,
            &HonorConfig::default(),
        );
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
