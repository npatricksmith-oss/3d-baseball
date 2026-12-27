//! The league's statistics (docs/stats-engine-spec.md): every player's lines for the season
//! in progress and for every finished season, at each level, with splits; the league's own
//! constants; and the questions the screens ask (leaders, club tables, the league page, a
//! player's career page).
//!
//! **Where the numbers come from.** Each game's lines are read from its event log by
//! `bb_stats::game` (D9) when the game is put in the books ([`StatBook::merge`]). Lines are
//! whole-number counters, so a season is the sum of its games in any order. The automatic
//! batting orders use splits only when a club sets its lineup, never during a game.
//!
//! **What is kept.** The season in progress: totals and splits for each player and club he
//! played for, at each level (big league, playoffs, farm). Finished seasons: totals in memory
//! (`past`), totals and splits in the save's cache tables ([`crate::statstore`]).
//!
//! **Decisions** (spec §8). [`League::stat_model`] gives the offseason's general
//! managers a Value model that also knows how each player's results compared with what his
//! grades promised; a general manager goes by that only as far as his scouts are unsure of
//! the player and the sample is large ([`ValueModel::stat_adjust`]). With the fog off it
//! changes nothing.

use crate::parks::{self, Yardstick};
use crate::player::{PlayerId, TeamId};
use crate::role::Role;
use crate::schedule::is_farm;
use crate::scout::PUBLIC;
use crate::season::{GameRecord, League};
use crate::value::ValueModel;
use bb_schema::log::LogError;
use bb_stats::game::{GameBook, PA_SPLITS, PaSplit, game_book};
use bb_stats::line::{BatLine, FldLine, PitLine, read_counts, read_varint, write_counts, write_varint};
use bb_stats::rates::{self, Constants, RunEnv};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// **Append-only** (stored by number).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Level {
    /// The regular season.
    Big = 0,
    /// The playoffs.
    Post = 1,
    Farm = 2,
}

impl Level {
    pub const ALL: [Level; 3] = [Level::Big, Level::Post, Level::Farm];
    pub fn name(self) -> &'static str {
        ["regular season", "playoffs", "farm league"][self as usize]
    }
    pub fn of(g: &GameRecord) -> Level {
        if is_farm(g.game_id) {
            Level::Farm
        } else if g.playoff {
            Level::Post
        } else {
            Level::Big
        }
    }
}

/// A split, by number: 0 the total, 1 home, 2 away, 3 to 10 the splits of a plate appearance
/// (`PaSplit` 1 to 8), 11 to 17 the months April to October. **Append-only.**
pub type Split = u8;
pub const SPLIT_TOTAL: Split = 0;
pub const SPLIT_HOME: Split = 1;
pub const SPLIT_AWAY: Split = 2;
const SPLIT_PA: Split = 2;
pub const SPLIT_MONTH: Split = 11;
pub const SPLIT_COUNT: Split = 18;

pub fn split_name(s: Split) -> &'static str {
    match s {
        0 => "total",
        1 => "home",
        2 => "away",
        3..=10 => PaSplit::ALL[(s - SPLIT_PA) as usize].name(),
        11..=17 => ["April", "May", "June", "July", "August", "September", "October"][(s - SPLIT_MONTH) as usize],
        _ => "?",
    }
}

/// The month of a league day, 0 April to 6 October [C, a label only]: league day 1 is April 1
/// and the days run on with no gap (the playoffs continue the count).
pub fn month_of(day: u16) -> u8 {
    const ENDS: [u16; 6] = [30, 61, 91, 122, 153, 183];
    ENDS.iter().filter(|e| day > **e).count() as u8
}

/// One season at one level.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Book {
    pub games: u32,
    /// Games each club has played.
    pub team_games: BTreeMap<TeamId, u32>,
    /// Totals: player and the club he played for.
    pub bat: BTreeMap<(PlayerId, TeamId), BatLine>,
    pub pit: BTreeMap<(PlayerId, TeamId), PitLine>,
    /// Player, club, position (1 to 9).
    pub fld: BTreeMap<(PlayerId, TeamId, u8), FldLine>,
    /// Player, club, split (never the total). Empty for a finished season in memory.
    pub bat_split: BTreeMap<(PlayerId, TeamId, Split), BatLine>,
    pub pit_split: BTreeMap<(PlayerId, TeamId, Split), PitLine>,
    pub env: RunEnv,
    /// The scoring in each club's park and on its road trips.
    pub grounds: parks::AllGrounds,
}

impl Book {
    /// Put one game's lines in. `teams`: away, home.
    pub fn add_game(&mut self, g: &GameBook, teams: [TeamId; 2], month: u8, touched: &mut BTreeSet<(PlayerId, TeamId)>) {
        self.games += 1;
        self.env.add(&g.env);
        parks::count(&mut self.grounds, g, teams, true);
        for (side, team) in teams.into_iter().enumerate() {
            *self.team_games.entry(team).or_default() += 1;
            let place = if side == 1 { SPLIT_HOME } else { SPLIT_AWAY };
            for b in &g.sides[side].batters {
                let id = b.who.player_id;
                touched.insert((id, team));
                self.bat.entry((id, team)).or_default().add(&b.lines[0]);
                for s in [place, SPLIT_MONTH + month.min(6)] {
                    self.bat_split.entry((id, team, s)).or_default().add(&b.lines[0]);
                }
                for k in 1..PA_SPLITS {
                    if !b.lines[k].is_zero() {
                        self.bat_split.entry((id, team, SPLIT_PA + k as u8)).or_default().add(&b.lines[k]);
                    }
                }
            }
            for p in &g.sides[side].pitchers {
                let id = p.who.player_id;
                touched.insert((id, team));
                self.pit.entry((id, team)).or_default().add(&p.lines[0]);
                for s in [place, SPLIT_MONTH + month.min(6)] {
                    self.pit_split.entry((id, team, s)).or_default().add(&p.lines[0]);
                }
                for k in 1..PA_SPLITS {
                    if !p.lines[k].is_zero() {
                        self.pit_split.entry((id, team, SPLIT_PA + k as u8)).or_default().add(&p.lines[k]);
                    }
                }
            }
            for f in &g.sides[side].fielders {
                touched.insert((f.who.player_id, team));
                self.fld.entry((f.who.player_id, team, f.who.position)).or_default().add(&f.line);
            }
        }
    }

    /// The season's totals (no splits) as they were without `g`, a game that is in this book.
    /// Lines are whole-number counters, so this is exact. `teams`: away, home.
    pub fn without_game(&self, g: &GameBook, teams: [TeamId; 2]) -> Book {
        fn less(all: Vec<u32>, game: Vec<u32>) -> Vec<u32> {
            all.iter().zip(game).map(|(a, g)| a - g).collect()
        }
        let mut book = self.without_splits();
        book.games -= 1;
        book.env.take(&g.env);
        parks::count(&mut book.grounds, g, teams, false);
        for (side, team) in g.sides.iter().zip(teams) {
            *book.team_games.entry(team).or_default() -= 1;
            for b in &side.batters {
                let line = book.bat.entry((b.who.player_id, team)).or_default();
                *line = BatLine::from_values(&less(line.values(), b.lines[0].values()));
            }
            for p in &side.pitchers {
                let line = book.pit.entry((p.who.player_id, team)).or_default();
                *line = PitLine::from_values(&less(line.values(), p.lines[0].values()));
            }
            for f in &side.fielders {
                let key = (f.who.player_id, team, f.who.position);
                let line = book.fld.entry(key).or_default();
                *line = FldLine::from_values(&less(line.values(), f.line.values()));
            }
        }
        book.team_games.retain(|_, n| *n > 0);
        book.bat.retain(|_, line| !line.is_zero());
        book.pit.retain(|_, line| !line.is_zero());
        book.fld.retain(|_, line| !line.is_zero());
        book
    }

    /// The league's batting and pitching totals and its fielding totals by position.
    pub fn totals(&self) -> (BatLine, PitLine, [FldLine; 10]) {
        let (mut b, mut p, mut f) = (BatLine::default(), PitLine::default(), [FldLine::default(); 10]);
        self.bat.values().for_each(|x| b.add(x));
        self.pit.values().for_each(|x| p.add(x));
        for ((_, _, pos), x) in &self.fld {
            f[(*pos as usize).min(9)].add(x);
        }
        (b, p, f)
    }

    /// The league's constants for this season and level, computed from the league itself.
    pub fn constants(&self) -> Constants {
        let (b, p, f) = self.totals();
        let mut c = Constants::new(&self.env, &b, &p, &f);
        // The league adjustment of wins above replacement: the hitters' positional runs.
        let ids: BTreeSet<PlayerId> = self.bat.keys().map(|k| k.0).collect();
        let position: f64 = ids.into_iter().map(|id| rates::position_runs(&self.player_bat(id), &self.player_fld(id))).sum();
        c.league_adj_pa = rates::league_adjustment(position, b.pa);
        c
    }

    /// A player's batting line with all his clubs added.
    pub fn player_bat(&self, id: PlayerId) -> BatLine {
        let mut t = BatLine::default();
        self.bat.range((id, 0)..=(id, TeamId::MAX)).for_each(|(_, x)| t.add(x));
        t
    }
    pub fn player_pit(&self, id: PlayerId) -> PitLine {
        let mut t = PitLine::default();
        self.pit.range((id, 0)..=(id, TeamId::MAX)).for_each(|(_, x)| t.add(x));
        t
    }
    /// A player's fielding lines by position, with all his clubs added.
    pub fn player_fld(&self, id: PlayerId) -> Vec<(u8, FldLine)> {
        let mut by: BTreeMap<u8, FldLine> = BTreeMap::new();
        self.fld.range((id, 0, 0)..=(id, TeamId::MAX, u8::MAX)).for_each(|((_, _, pos), x)| by.entry(*pos).or_default().add(x));
        by.into_iter().collect()
    }
    /// One split of a player's batting, with all his clubs added.
    pub fn player_bat_split(&self, id: PlayerId, s: Split) -> BatLine {
        let mut t = BatLine::default();
        self.bat_split.range((id, 0, 0)..=(id, TeamId::MAX, u8::MAX)).filter(|((_, _, x), _)| *x == s).for_each(|(_, x)| t.add(x));
        t
    }
    pub fn player_pit_split(&self, id: PlayerId, s: Split) -> PitLine {
        let mut t = PitLine::default();
        self.pit_split.range((id, 0, 0)..=(id, TeamId::MAX, u8::MAX)).filter(|((_, _, x), _)| *x == s).for_each(|(_, x)| t.add(x));
        t
    }
    /// The clubs a player has a line with, in id order.
    pub fn clubs_of(&self, id: PlayerId) -> Vec<TeamId> {
        let mut t: BTreeSet<TeamId> = self.bat.range((id, 0)..=(id, TeamId::MAX)).map(|(k, _)| k.1).collect();
        t.extend(self.pit.range((id, 0)..=(id, TeamId::MAX)).map(|(k, _)| k.1));
        t.extend(self.fld.range((id, 0, 0)..=(id, TeamId::MAX, u8::MAX)).map(|(k, _)| k.1));
        t.into_iter().collect()
    }
    pub fn team_bat(&self, team: TeamId) -> BatLine {
        let mut t = BatLine::default();
        self.bat.iter().filter(|(k, _)| k.1 == team).for_each(|(_, x)| t.add(x));
        t
    }
    pub fn team_pit(&self, team: TeamId) -> PitLine {
        let mut t = PitLine::default();
        self.pit.iter().filter(|(k, _)| k.1 == team).for_each(|(_, x)| t.add(x));
        t
    }

    /// The season as it is kept in memory once it is finished: totals only.
    pub fn without_splits(&self) -> Book {
        Book { bat_split: BTreeMap::new(), pit_split: BTreeMap::new(), ..self.clone() }
    }

    /// Every player and club with a line.
    pub fn keys(&self) -> BTreeSet<(PlayerId, TeamId)> {
        let mut k: BTreeSet<(PlayerId, TeamId)> = self.bat.keys().copied().collect();
        k.extend(self.pit.keys().copied());
        k.extend(self.fld.keys().map(|x| (x.0, x.1)));
        k
    }

    /// One player's lines with one club, as stored (spec §6.2): a version byte, then
    /// sections, each a tag (1 batting, 2 pitching, 3 fielding), a split or a position, and
    /// the line's counters. The batting and pitching totals are split 0.
    pub fn row(&self, id: PlayerId, team: TeamId) -> Vec<u8> {
        let mut out = vec![ROW_VERSION];
        let mut section = |tag: u8, n: u8, v: Vec<u32>| {
            out.push(tag);
            out.push(n);
            // Keep pre-pickoff rows byte-for-byte when the appended counters
            // are zero. Verification compares the original bytes and checksum.
            // Missing trailing counters already read as zero (line.rs).
            // The lengths a line has had, the shortest that leaves nothing out.
            let lengths: &[usize] = match tag {
                1 => &[34, 35],                          // batting through ev_dms, through pickoffs
                2 => &[45],                              // pitching through fbv_dms
                3 => &[8 + 2 * bb_stats::line::BUCKETS], // fielding through made
                _ => unreachable!(),
            };
            let kept = lengths.iter().find(|&&n| v[n..].iter().all(|&x| x == 0));
            write_counts(&mut out, &v[..kept.copied().unwrap_or(v.len())]);
        };
        if let Some(l) = self.bat.get(&(id, team)) {
            section(1, SPLIT_TOTAL, l.values());
        }
        for ((_, _, s), l) in self.bat_split.range((id, team, 0)..=(id, team, u8::MAX)) {
            section(1, *s, l.values());
        }
        if let Some(l) = self.pit.get(&(id, team)) {
            section(2, SPLIT_TOTAL, l.values());
        }
        for ((_, _, s), l) in self.pit_split.range((id, team, 0)..=(id, team, u8::MAX)) {
            section(2, *s, l.values());
        }
        for ((_, _, pos), l) in self.fld.range((id, team, 0)..=(id, team, u8::MAX)) {
            section(3, *pos, l.values());
        }
        out
    }

    /// Read a stored row into the book. `splits`: keep the splits, or the totals only.
    pub fn take_row(&mut self, id: PlayerId, team: TeamId, bytes: &[u8], splits: bool) -> Result<(), &'static str> {
        let (version, mut b) = bytes.split_first().ok_or("a statistics row is empty")?;
        if *version != ROW_VERSION {
            return Err("a statistics row has an unknown version");
        }
        while let Some((tag, rest)) = b.split_first() {
            let (n, rest) = rest.split_first().ok_or("a statistics row ends early")?;
            b = rest;
            let v = read_counts(&mut b).ok_or("a statistics row ends early")?;
            match (*tag, *n) {
                (1, SPLIT_TOTAL) => drop(self.bat.insert((id, team), BatLine::from_values(&v))),
                (2, SPLIT_TOTAL) => drop(self.pit.insert((id, team), PitLine::from_values(&v))),
                (1, s) if splits => drop(self.bat_split.insert((id, team, s), BatLine::from_values(&v))),
                (2, s) if splits => drop(self.pit_split.insert((id, team, s), PitLine::from_values(&v))),
                (1 | 2, _) => {}
                (3, pos) => drop(self.fld.insert((id, team, pos), FldLine::from_values(&v))),
                _ => return Err("a statistics row has an unknown section"),
            }
        }
        Ok(())
    }

    /// The season's run environment and games, as stored.
    pub fn env_row(&self) -> Vec<u8> {
        let mut out = vec![ROW_VERSION];
        self.env.write(&mut out);
        write_varint(&mut out, self.team_games.len() as u64);
        for (t, g) in &self.team_games {
            write_varint(&mut out, *t as u64);
            write_varint(&mut out, *g as u64);
        }
        parks::write(&self.grounds, &mut out);
        out
    }

    pub fn take_env_row(&mut self, games: u32, bytes: &[u8]) -> Result<(), &'static str> {
        let (version, mut b) = bytes.split_first().ok_or("a statistics row is empty")?;
        if *version != ROW_VERSION {
            return Err("a statistics row has an unknown version");
        }
        self.games = games;
        self.env = RunEnv::read(&mut b).ok_or("a run environment row ends early")?;
        let n = read_varint(&mut b).ok_or("a run environment row ends early")?;
        for _ in 0..n {
            let t = read_varint(&mut b).ok_or("a run environment row ends early")?;
            let g = read_varint(&mut b).ok_or("a run environment row ends early")?;
            self.team_games.insert(t as TeamId, g as u32);
        }
        self.grounds = parks::read(&mut b).ok_or("a run environment row ends early")?;
        Ok(())
    }
}

/// The version of a stored statistics row.
pub const ROW_VERSION: u8 = 1;

/// A finished season: its three levels, totals only.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PastSeason {
    pub season: i32,
    pub books: [Book; 3],
}

/// The league's statistics.
#[derive(Clone, Debug, Default)]
pub struct StatBook {
    /// The season in progress, by [`Level`].
    pub now: [Book; 3],
    /// The finished seasons, oldest first. Shared, so that copying a league (every league
    /// day is played on a copy) does not copy its history.
    pub past: Arc<Vec<PastSeason>>,
    /// The players whose lines changed since the save last wrote them: level, player, club.
    /// For the save to take; not part of the league's state.
    pub dirty: BTreeSet<(u8, PlayerId, TeamId)>,
}

impl PartialEq for StatBook {
    /// The statistics are equal; what is waiting to be saved is not compared.
    fn eq(&self, o: &Self) -> bool {
        self.now == o.now && self.past == o.past
    }
}

impl StatBook {
    /// Put one played game in the books, from its log.
    pub fn merge(&mut self, g: &GameRecord, log: &[u8]) -> Result<(), LogError> {
        let book = game_book(log)?;
        self.merge_book(g, &book);
        Ok(())
    }

    /// Put one already-parsed game book in the books.
    pub(crate) fn merge_book(&mut self, g: &GameRecord, book: &GameBook) {
        let level = Level::of(g);
        let mut touched = BTreeSet::new();
        self.now[level as usize].add_game(book, [g.away, g.home], month_of(g.day), &mut touched);
        self.dirty
            .extend(touched.into_iter().map(|(id, t)| (level as u8, id, t)));
    }

    /// The season is over: its books go to the history (totals only) and new ones begin.
    pub fn close_season(&mut self, season: i32) {
        let books = std::mem::take(&mut self.now).map(|b| b.without_splits());
        Arc::make_mut(&mut self.past).push(PastSeason { season, books });
        self.dirty.clear();
    }

    pub fn past_season(&self, season: i32) -> Option<&PastSeason> {
        self.past.iter().find(|p| p.season == season)
    }
}

/// The numbers of the stat evidence a general manager reads (spec §8.2).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EvidenceConfig {
    /// How much the season just played, the one before and the one before that count, for a
    /// hitter and for a pitcher [S: Tango's Marcel forecasts weigh three seasons 5/4/3 for
    /// hitters and 3/2/1 for pitchers].
    pub hitter_weights: [f64; 3],
    pub pitcher_weights: [f64; 3],
    /// A full season: plate appearances of a regular and outs of a starter. Value is in
    /// runs a season, so a run for each plate appearance is this many Value runs.
    pub full_pa: f64,
    pub full_outs: f64,
    /// The league's own measure of how many runs a Value run is worth on the field is used
    /// only between these shares of the expected one [E]: with few games it is noise.
    /// A full season measured 3.0 for hitters (2026-12-25; [`ValueModel::hitter_scale`])
    /// and 3.7 for relievers (2026-12-24).
    pub slope_bounds: (f64, f64),
    /// How far a player's results can truly differ from what his grades promise even when
    /// the grades are known exactly, in Value runs a season (a standard deviation) [E]. 0:
    /// the Value formula is taken as right, results only help to see through the fog, and
    /// with the fog off they add nothing. For hitters, starters and relievers, measured from
    /// seasons' games played again with other luck and rounded down to a half
    /// (docs/calibration/2026-12-24-results-and-pay.md; hitters again with the measured Value
    /// weights, 2026-12-25-value-weights.md).
    pub model_sd: [f64; 3],
    /// At most this much is added to or taken from one player's Value [E].
    pub cap: f64,
}

impl Default for EvidenceConfig {
    fn default() -> Self {
        Self {
            hitter_weights: [5.0, 4.0, 3.0],
            pitcher_weights: [3.0, 2.0, 1.0],
            full_pa: 650.0,
            full_outs: 600.0,
            slope_bounds: (0.5, 4.0),
            model_sd: [3.0, 6.5, 2.5],
            cap: 6.0,
        }
    }
}

/// One player's results against his grades (spec §8.2).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EvidenceRow {
    pub player: PlayerId,
    /// The size of his sample: plate appearances (a hitter) or outs (a pitcher) of the last
    /// three seasons, the older seasons counted for less.
    pub sample: f64,
    /// Runs above the average of his role for each plate appearance or out, as played.
    pub played: f64,
    /// The same as his public grades promise.
    pub promised: f64,
    /// Runs for each plate appearance or out that one Value run a season stands for.
    pub per_value_run: f64,
    /// What his results say that his **public** grades do not, in Value runs a season:
    /// `(played - promised) / per_value_run`. For the tables and the asking prices; a club
    /// takes the difference from its own reading ([`ValueModel::stat_difference`]).
    pub residual: f64,
    /// How unsure that number is from the size of the sample alone: its variance.
    pub noise: f64,
    /// The average public Value of his role, by playing time: the level results are
    /// measured from.
    pub level: f64,
    /// The fitted runs for each Value run, as a share of `per_value_run` (1 or less).
    pub share: f64,
    /// The variance of what exact grades of a player of his kind leave out
    /// ([`EvidenceConfig::model_sd`]).
    pub model_var: f64,
}

impl EvidenceRow {
    /// The row a Value model keeps: the results alone, with no club's reading in them.
    pub fn stat_row(&self) -> crate::value::StatRow {
        crate::value::StatRow {
            played: self.played / self.per_value_run,
            level: self.level,
            share: self.share,
            noise: self.noise,
            model_var: self.model_var,
        }
    }
}

/// What a player's fielding lines are worth: his range runs at each position and, for a
/// catcher, the steals against him.
fn field_total(fld: &[(u8, FldLine)], c: &Constants) -> f64 {
    let runs = |f, p| rates::range_runs(f, p, c) + rates::steals_against_runs(f, c);
    fld.iter().map(|(p, f)| runs(f, *p)).sum()
}

/// The variance of the run value of one plate appearance in this league: how much one trip
/// to the plate can differ from the average one.
fn pa_variance(c: &Constants) -> f64 {
    let b = &c.bat;
    let n = [0.0, (b.bb - b.ibb.min(b.bb)) as f64, b.hbp as f64, rates::singles(b) as f64, b.d2 as f64, b.d3 as f64, b.hr as f64];
    let pa = b.pa as f64;
    if pa == 0.0 {
        return 0.2;
    }
    let outs = pa - n.iter().sum::<f64>();
    let (mut mean, mut square) = (outs * c.lw[rates::EV_OUT], outs * c.lw[rates::EV_OUT] * c.lw[rates::EV_OUT]);
    for (count, value) in n.iter().zip(&c.lw).skip(rates::EV_BB) {
        mean += count * value;
        square += count * value * value;
    }
    square / pa - (mean / pa) * (mean / pa)
}

impl League {
    /// The book of a season at a level: the season in progress, or a finished one (totals).
    pub fn stat_book(&self, season: i32, level: Level) -> Option<&Book> {
        if season == self.season { Some(&self.book.now[level as usize]) } else { self.book.past_season(season).map(|p| &p.books[level as usize]) }
    }

    /// How each player's big-league results of the last three seasons compare with what his
    /// public grades promise (spec §8.2). Statistics are public; the grades are read through
    /// the public scouting view, so this uses nothing a general manager may not see. The
    /// public view is used for two league-wide numbers only (each role's average Value and
    /// the runs a Value run was worth); a club holds a player's results against its own
    /// reading of him, not the public one.
    pub fn stat_evidence(&self, cfg: &EvidenceConfig) -> Vec<EvidenceRow> {
        let base = ValueModel::first();
        let lens = self.lens();
        // The last three seasons, newest first, each with its constants.
        let seasons: Vec<(&Book, Yardstick)> = (0..3)
            .map(|k| self.season - k)
            .filter_map(|s| {
                Some((
                    self.stat_book(s, Level::Big)?,
                    self.yardstick(s, Level::Big)?,
                ))
            })
            .collect();
        // For each player of the league now: his runs above average and his sample, the older
        // seasons counted for less, and the noise of one plate appearance or out.
        struct Raw {
            id: PlayerId,
            role: Role,
            /// Sum of weight x sample, of weight^2 x sample, of weight x runs, and of
            /// weight^2 x the variance that luck gives his runs.
            n: f64,
            n2: f64,
            runs: f64,
            var: f64,
            value: f64,
        }
        let mut raw: Vec<Raw> = Vec::new();
        for p in self.people.values() {
            let (id, role) = (p.player.id, p.player.role);
            let mut r = Raw { id, role, n: 0.0, n2: 0.0, runs: 0.0, var: 0.0, value: 0.0 };
            for (k, (book, yard)) in seasons.iter().enumerate() {
                // In his own parks: what a park gave him is not his doing.
                let c = &yard.player(book, id);
                // `luck`: the variance of his runs from the size of the sample alone.
                let (w, sample, runs, luck) = if role.is_pitcher() {
                    let l = book.player_pit(id);
                    // Runs kept off the board against the league's rate: half by the runs he
                    // allowed, half by his FIP (walks, strikeouts and home runs alone).
                    let by_runs = c.park * c.r_out * l.outs as f64 - l.r as f64;
                    let by_fip = rates::fip_runs_saved(&l, c);
                    // An out's noise: a plate appearance's, for the batters an out takes.
                    let per_out = if c.pit.outs > 0 {
                        c.pit.bf as f64 / c.pit.outs as f64
                    } else {
                        1.4
                    };
                    (
                        cfg.pitcher_weights[k] / cfg.pitcher_weights[0],
                        l.outs as f64,
                        0.5 * (by_runs + by_fip),
                        pa_variance(c) * per_out * l.outs as f64,
                    )
                } else {
                    let (l, fld) = (book.player_bat(id), book.player_fld(id));
                    let luck_in_field: f64 =
                        fld.iter().map(|(p, f)| rates::range_luck(f, *p, c)).sum();
                    (
                        cfg.hitter_weights[k] / cfg.hitter_weights[0],
                        l.pa as f64,
                        rates::park_wraa(&l, c)
                            + rates::baserunning_runs(&l, c)
                            + field_total(&fld, c),
                        pa_variance(c) * l.pa as f64 + luck_in_field,
                    )
                };
                r.n += w * sample;
                r.n2 += w * w * sample;
                r.runs += w * runs;
                r.var += w * w * luck;
            }
            if r.n > 0.0 {
                r.value = lens.view(PUBLIC, id).value(&base);
                raw.push(r);
            }
        }
        // Each role's own average, of the results and of the Value, by playing time.
        let mut mean = [(0.0, 0.0, 0.0); crate::role::ROLE_COUNT];
        for r in &raw {
            let m = &mut mean[r.role.index()];
            m.0 += r.n;
            m.1 += r.runs;
            m.2 += r.n * r.value;
        }
        let dev = |r: &Raw| {
            let m = mean[r.role.index()];
            (r.runs / r.n - m.1 / m.0, r.value - m.2 / m.0)
        };
        // How many runs for each plate appearance (or out) a Value run was worth on the field:
        // one slope for the hitters, one for the starters, one for the relievers.
        let group = |role: Role| if !role.is_pitcher() { 0 } else if role == Role::SP { 1 } else { 2 };
        let mut fit = [(0.0, 0.0); 3];
        for r in &raw {
            let (y, x) = dev(r);
            let f = &mut fit[group(r.role)];
            f.0 += r.n * x * y;
            f.1 += r.n * x * x;
        }
        let slope = |g: usize| {
            let expected = 1.0 / if g == 0 { cfg.full_pa } else { cfg.full_outs };
            let fitted = if fit[g].1 > 0.0 { fit[g].0 / fit[g].1 } else { expected };
            fitted.clamp(cfg.slope_bounds.0 * expected, cfg.slope_bounds.1 * expected)
        };
        raw.iter()
            .map(|r| {
                let (y, x) = dev(r);
                let s = slope(group(r.role));
                // Runs for each plate appearance become Value runs a season at the expected
                // rate, or at the league's own when a Value run was worth more than that on the
                // field (never less: a weak fit must not blow the difference up).
                let expected = 1.0 / if r.role.is_pitcher() { cfg.full_outs } else { cfg.full_pa };
                let per_value_run = s.max(expected);
                let level = mean[r.role.index()].2 / mean[r.role.index()].0;
                EvidenceRow {
                    player: r.id,
                    sample: r.n * r.n / r.n2,
                    played: y,
                    promised: s * x,
                    per_value_run,
                    residual: (y - s * x) / per_value_run,
                    noise: r.var / (r.n * r.n) / (per_value_run * per_value_run),
                    level,
                    share: s / per_value_run,
                    model_var: cfg.model_sd[group(r.role)].powi(2),
                }
            })
            .collect()
    }

    /// The Value model the offseason's general managers use: the league's weights, and how
    /// each player's results compared with his grades (spec §8.2).
    pub fn stat_model(&self) -> ValueModel {
        let cfg = EvidenceConfig::default();
        let rows: BTreeMap<PlayerId, crate::value::StatRow> = self.stat_evidence(&cfg).into_iter().map(|r| (r.player, r.stat_row())).collect();
        ValueModel::first().with_evidence(rows, cfg.cap)
    }
}

// ---- The questions the screens ask (spec §7) ---------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Bat,
    Pit,
    Fld,
}

/// One statistic a table can show or rank by.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stat {
    pub key: &'static str,
    pub title: &'static str,
    pub kind: Kind,
    pub digits: usize,
    /// The best value is the lowest (ERA).
    pub low: bool,
    /// A rate: a leader needs a qualifying amount of playing time (OBR 9.22: 3.1 plate
    /// appearances or one inning pitched for each game of his club).
    pub rate: bool,
}

const fn stat(key: &'static str, title: &'static str, kind: Kind, digits: usize, low: bool, rate: bool) -> Stat {
    Stat { key, title, kind, digits, low, rate }
}

/// Every statistic the tables know, by key.
pub const STATS: &[Stat] = &[
    stat("g", "games", Kind::Bat, 0, false, false),
    stat("pa", "plate appearances", Kind::Bat, 0, false, false),
    stat("ab", "at-bats", Kind::Bat, 0, false, false),
    stat("r", "runs", Kind::Bat, 0, false, false),
    stat("h", "hits", Kind::Bat, 0, false, false),
    stat("2b", "doubles", Kind::Bat, 0, false, false),
    stat("3b", "triples", Kind::Bat, 0, false, false),
    stat("hr", "home runs", Kind::Bat, 0, false, false),
    stat("rbi", "runs batted in", Kind::Bat, 0, false, false),
    stat("bb", "walks", Kind::Bat, 0, false, false),
    stat("so", "strikeouts (batter)", Kind::Bat, 0, false, false),
    stat("sb", "stolen bases", Kind::Bat, 0, false, false),
    stat("cs", "caught stealing", Kind::Bat, 0, false, false),
    stat("tb", "total bases", Kind::Bat, 0, false, false),
    stat("avg", "batting average", Kind::Bat, 3, false, true),
    stat("obp", "on-base percentage", Kind::Bat, 3, false, true),
    stat("slg", "slugging percentage", Kind::Bat, 3, false, true),
    stat("ops", "on-base plus slugging", Kind::Bat, 3, false, true),
    stat("ops+", "OPS+", Kind::Bat, 0, false, true),
    stat("iso", "isolated power", Kind::Bat, 3, false, true),
    stat("babip", "average on balls in play", Kind::Bat, 3, false, true),
    stat("k%", "strikeout rate", Kind::Bat, 1, true, true),
    stat("bb%", "walk rate", Kind::Bat, 1, false, true),
    stat("woba", "wOBA", Kind::Bat, 3, false, true),
    stat("wrc+", "wRC+", Kind::Bat, 0, false, true),
    stat("wraa", "batting runs above average", Kind::Bat, 1, false, false),
    stat("bsr", "baserunning runs", Kind::Bat, 1, false, false),
    stat("wsb", "stolen-base runs", Kind::Bat, 1, false, false),
    stat(
        "xb",
        "extra bases taken on hits",
        Kind::Bat,
        0,
        false,
        false,
    ),
    stat(
        "xbt%",
        "extra bases taken, % of chances",
        Kind::Bat,
        0,
        false,
        true,
    ),
    stat("oob", "outs on the bases", Kind::Bat, 0, true, false),
    stat("ev", "average exit speed, mph", Kind::Bat, 1, false, true),
    stat("hard%", "hard-hit rate", Kind::Bat, 1, false, true),
    stat("chase%", "chase rate", Kind::Bat, 1, true, true),
    stat("whiff%", "whiff rate", Kind::Bat, 1, true, true),
    stat("war", "wins above replacement", Kind::Bat, 1, false, false),
    stat("w", "wins", Kind::Pit, 0, false, false),
    stat("l", "losses", Kind::Pit, 0, false, false),
    stat("gs", "games started", Kind::Pit, 0, false, false),
    stat("cg", "complete games", Kind::Pit, 0, false, false),
    stat("sho", "shutouts", Kind::Pit, 0, false, false),
    stat("ip", "innings pitched", Kind::Pit, 1, false, false),
    stat("k", "strikeouts", Kind::Pit, 0, false, false),
    stat("era", "earned run average", Kind::Pit, 2, true, true),
    stat("ra9", "runs allowed per nine innings", Kind::Pit, 2, true, true),
    stat("fip", "FIP", Kind::Pit, 2, true, true),
    stat("era+", "ERA+", Kind::Pit, 0, false, true),
    stat("whip", "walks and hits per inning", Kind::Pit, 2, true, true),
    stat("k/9", "strikeouts per nine innings", Kind::Pit, 1, false, true),
    stat("bb/9", "walks per nine innings", Kind::Pit, 1, true, true),
    stat("hr/9", "home runs per nine innings", Kind::Pit, 2, true, true),
    stat("pk%", "strikeout rate (pitcher)", Kind::Pit, 1, false, true),
    stat("pbb%", "walk rate (pitcher)", Kind::Pit, 1, true, true),
    stat("oavg", "batting average against", Kind::Pit, 3, true, true),
    stat("velo", "average fastball, mph", Kind::Pit, 1, false, true),
    stat("pwar", "wins above replacement (pitcher)", Kind::Pit, 1, false, false),
    stat("fwar", "wins above replacement from FIP", Kind::Pit, 1, false, false),
    stat("inn", "innings in the field", Kind::Fld, 1, false, false),
    stat("plays", "plays made", Kind::Fld, 0, false, false),
    stat("range", "range runs", Kind::Fld, 1, false, false),
    stat("putouts", "putouts", Kind::Fld, 0, false, false),
    stat("assists", "assists", Kind::Fld, 0, false, false),
    stat("errors", "errors", Kind::Fld, 0, false, false),
];

pub fn stat_def(key: &str) -> Option<&'static Stat> {
    STATS.iter().find(|s| s.key == key)
}

fn pct(a: u32, b: u32) -> f64 {
    if b == 0 { 0.0 } else { 100.0 * a as f64 / b as f64 }
}

/// A batting statistic by key. `fld`: the player's fielding lines (for WAR). `c`: the season's
/// constants as the player sees them ([`Yardstick::player`]).
pub fn bat_value(key: &str, b: &BatLine, fld: &[(u8, FldLine)], c: &Constants) -> f64 {
    match key {
        "g" => b.g as f64,
        "pa" => b.pa as f64,
        "ab" => b.ab as f64,
        "r" => b.r as f64,
        "h" => b.h as f64,
        "2b" => b.d2 as f64,
        "3b" => b.d3 as f64,
        "hr" => b.hr as f64,
        "rbi" => b.rbi as f64,
        "bb" => b.bb as f64,
        "so" => b.k as f64,
        "sb" => b.sb as f64,
        "cs" => b.cs as f64,
        "tb" => rates::total_bases(b) as f64,
        "avg" => rates::avg(b),
        "obp" => rates::obp(b),
        "slg" => rates::slg(b),
        "ops" => rates::ops(b),
        "ops+" => rates::ops_plus(b, c),
        "iso" => rates::iso(b),
        "babip" => rates::babip(b),
        "k%" => 100.0 * rates::k_pct(b),
        "bb%" => 100.0 * rates::bb_pct(b),
        "woba" => rates::woba(b, c),
        "wrc+" => rates::wrc_plus(b, c),
        "wraa" => rates::wraa(b, c),
        "bsr" => rates::baserunning_runs(b, c),
        "wsb" => rates::sb_runs(b, c),
        "xb" => b.xb_taken as f64,
        "xbt%" => rates::xbt_pct(b),
        "oob" => b.outs_on_bases as f64,
        "ev" => rates::avg_exit_mph(b.bbe, b.ev_dms),
        "hard%" => pct(b.hard, b.bbe),
        "chase%" => pct(b.chases, b.pitches - b.zone.min(b.pitches)),
        "whiff%" => pct(b.whiffs, b.swings),
        "war" => rates::batter_war(b, fld, c).war,
        _ => f64::NAN,
    }
}

pub fn pit_value(key: &str, p: &PitLine, c: &Constants) -> f64 {
    match key {
        "w" => p.w as f64,
        "l" => p.l as f64,
        "g" => p.g as f64,
        "gs" => p.gs as f64,
        "cg" => p.cg as f64,
        "sho" => p.sho as f64,
        "ip" => rates::innings(p),
        "k" => p.k as f64,
        "era" => rates::era(p),
        "ra9" => rates::ra9(p),
        "fip" => rates::fip(p, c),
        "era+" => rates::era_plus(p, c),
        "whip" => rates::whip(p),
        "k/9" => rates::per9(p.k, p),
        "bb/9" => rates::per9(p.bb, p),
        "hr/9" => rates::per9(p.hr, p),
        "pk%" => pct(p.k, p.bf),
        "pbb%" => pct(p.bb, p.bf),
        "oavg" => rates::opp_avg(p),
        "velo" => rates::fastball_mph(p),
        "pwar" => rates::pitcher_war(p, c),
        "fwar" => rates::pitcher_fip_war(p, c),
        _ => f64::NAN,
    }
}

/// Plate appearances and innings a rate leader needs for each game of his club [S: OBR 9.22].
pub const QUALIFY_PA: f64 = 3.1;
pub const QUALIFY_INNINGS: f64 = 1.0;

/// One row of a leader table.
#[derive(Clone, Debug, PartialEq)]
pub struct LeaderRow {
    pub player: PlayerId,
    pub name: String,
    /// His club's short name; "2TM", "3TM" when he played for more than one; for a fielding
    /// statistic the position follows ("BOS SS").
    pub team: String,
    pub value: f64,
}

/// One club's line in the club table.
#[derive(Clone, Debug, PartialEq)]
pub struct TeamRow {
    pub team: TeamId,
    pub name: String,
    pub games: u32,
    pub bat: BatLine,
    pub pit: PitLine,
    /// Share of balls in play (home runs aside) that its fielders turned into outs.
    pub der: f64,
}

/// The league page: totals, rates and the constants made from them.
#[derive(Clone, Debug, PartialEq)]
pub struct Overview {
    pub season: i32,
    pub level: Level,
    pub games: u32,
    pub constants: Constants,
    pub runs_per_team_game: f64,
    pub hr_per_team_game: f64,
    pub sb_per_team_game: f64,
    pub k_pct: f64,
    pub bb_pct: f64,
    pub babip: f64,
    pub whip: f64,
    pub der: f64,
    /// Errors a team a game and fielding percentage; nothing when games do not say who made
    /// each out ([`Constants::credited`]).
    pub fielding: Option<(f64, f64)>,
    /// Extra bases taken for each hundred chances, and outs on the bases a team a game.
    pub running: (f64, f64),
}

/// One season of a player at one level, with one club (or all his clubs: `team` is `None`).
#[derive(Clone, Debug, PartialEq)]
pub struct CareerRow {
    pub season: i32,
    pub level: Level,
    pub team: Option<TeamId>,
    /// How many clubs the row covers (a career row: the most in one season).
    pub clubs: usize,
    /// `None`: not known (for example, an alumnus record without a birth year).
    pub age: Option<i32>,
    pub bat: BatLine,
    pub pit: PitLine,
    pub fld: Vec<(u8, FldLine)>,
    /// The parts of his wins above replacement that season (a pitcher: `pitching`).
    pub war: rates::WarParts,
    pub pitching_war: f64,
    /// That season's constants at that level in his parks, for the rates (a career row: those of the last
    /// season; its league-relative rates are in `adjusted`).
    pub constants: Constants,
    /// The rates that are measured against a league. A career's are made season by season,
    /// each against its own league, never all against the last one.
    pub adjusted: Adjusted,
}

/// A line's league-relative rates.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Adjusted {
    pub woba: f64,
    pub ops_plus: f64,
    pub wrc_plus: f64,
    pub fip: f64,
    pub era_plus: f64,
}

/// A career's league-relative rates, added up season by season.
#[derive(Clone, Copy, Debug, Default)]
struct CareerSums {
    /// The league's OBP and SLG, each season's weighed by his plate appearances in it.
    pa: f64,
    /// His parks, by his plate appearances.
    park: f64,
    lg_obp: f64,
    lg_slg: f64,
    /// His wOBA by the plate appearances it is taken over.
    woba: f64,
    woba_pa: f64,
    /// His runs created with the park taken out, and the league's runs for his plate appearances.
    wrc: f64,
    lg_runs: f64,
    /// The league's ERA in his parks and its FIP constant, each season's weighed by his outs.
    outs: f64,
    lg_era: f64,
    fip_c: f64,
}

impl CareerSums {
    fn add(&mut self, bat: &BatLine, pit: &PitLine, c: &Constants) {
        let (pa, outs) = (bat.pa as f64, pit.outs as f64);
        self.pa += pa;
        self.park += c.park * pa;
        self.lg_obp += c.obp * pa;
        self.lg_slg += c.slg * pa;
        self.woba += rates::woba(bat, c) * rates::woba_pa(bat);
        self.woba_pa += rates::woba_pa(bat);
        self.wrc += rates::wrc_park(bat, c);
        self.lg_runs += c.r_pa * pa;
        self.outs += outs;
        self.lg_era += c.park * c.era * outs;
        self.fip_c += c.fip_c * outs;
    }

    /// OPS+ against the league's OBP and SLG of his seasons, by his plate appearances [S:
    /// Baseball-Reference weighs a career's league numbers the same way]; wRC+ = the sum of
    /// his park-free runs created over the sum of the league's runs for his plate appearances;
    /// FIP with the constants of his seasons by his outs; ERA+ against the league's ERA of his
    /// seasons by his outs.
    fn adjusted(&self, bat: &BatLine, pit: &PitLine) -> Adjusted {
        let per = |x: f64, n: f64| if n > 0.0 { x / n } else { 0.0 };
        let fip_c = per(self.fip_c, self.outs);
        let core = rates::fip_core(pit);
        Adjusted {
            woba: per(self.woba, self.woba_pa),
            ops_plus: rates::ops_plus_of(
                rates::obp(bat),
                rates::slg(bat),
                bat.pa,
                per(self.lg_obp, self.pa),
                per(self.lg_slg, self.pa),
                per(self.park, self.pa),
            ),
            wrc_plus: 100.0 * per(self.wrc, self.lg_runs),
            fip: if pit.outs > 0 { core / rates::innings(pit) + fip_c } else if core > 0.0 { f64::INFINITY } else { f64::NAN },
            era_plus: rates::era_plus_of(rates::era(pit), per(self.lg_era, self.outs), 1.0),
        }
    }
}

/// A player's career page.
#[derive(Clone, Debug, PartialEq)]
pub struct PlayerPage {
    pub player: PlayerId,
    pub name: String,
    pub role: Option<Role>,
    /// Season rows in order, each level's seasons together; a season with two clubs has a
    /// row for each and one for both.
    pub rows: Vec<CareerRow>,
    /// Career totals by level (constants: those of the last season he played at it).
    pub career: Vec<CareerRow>,
    /// The splits of the season in progress at the big-league level: split, batting, pitching.
    pub splits: Vec<(Split, BatLine, PitLine)>,
}

/// The club column of a player with more than one club in a season: "2TM", "3TM".
pub fn clubs_label(clubs: usize) -> String {
    format!("{clubs}TM")
}

fn der(p: &PitLine) -> f64 {
    let in_park = p.bbe.saturating_sub(p.hr);
    if in_park == 0 { 0.0 } else { 1.0 - (p.h - p.hr) as f64 / in_park as f64 }
}

impl League {
    fn team_abbr(&self, t: TeamId) -> String {
        self.teams.get(t as usize).map_or("-".to_string(), |x| x.abbr.clone())
    }

    fn clubs_text(&self, book: &Book, id: PlayerId) -> String {
        match book.clubs_of(id)[..] {
            [t] => self.team_abbr(t),
            [] => "-".to_string(),
            ref many => clubs_label(many.len()),
        }
    }

    /// The leaders in one statistic, best first (spec §7). A rate needs a qualifying season
    /// unless `everyone` is set. `None`: no such season or statistic.
    pub fn stat_leaders(&self, season: i32, level: Level, key: &str, top: usize, everyone: bool) -> Option<Vec<LeaderRow>> {
        let (book, def) = (self.stat_book(season, level)?, stat_def(key)?);
        let yard = self.yardstick(season, level)?;
        let c = &yard.league;
        // A club's games: a player with two clubs needs the most of them.
        let games = |id: PlayerId| book.clubs_of(id).iter().map(|t| book.team_games.get(t).copied().unwrap_or(0)).max().unwrap_or(0) as f64;
        let mut rows: Vec<LeaderRow> = match def.kind {
            Kind::Bat => {
                let ids: BTreeSet<PlayerId> = book.bat.keys().map(|k| k.0).collect();
                ids.into_iter()
                    .filter_map(|id| {
                        let b = book.player_bat(id);
                        let ok = everyone || !def.rate || b.pa as f64 >= QUALIFY_PA * games(id);
                        (ok && b.pa > 0).then(|| LeaderRow {
                            player: id,
                            name: self.name_of(id),
                            team: self.clubs_text(book, id),
                            value: bat_value(key, &b, &book.player_fld(id), &yard.player(book, id)),
                        })
                    })
                    .collect()
            }
            Kind::Pit => {
                let ids: BTreeSet<PlayerId> = book.pit.keys().map(|k| k.0).collect();
                ids.into_iter()
                    .filter_map(|id| {
                        let p = book.player_pit(id);
                        let ok = everyone
                            || !def.rate
                            || rates::innings(&p) >= QUALIFY_INNINGS * games(id);
                        (ok && p.bf > 0).then(|| LeaderRow {
                            player: id,
                            name: self.name_of(id),
                            team: self.clubs_text(book, id),
                            value: pit_value(key, &p, &yard.player(book, id)),
                        })
                    })
                    .collect()
            }
            // The games do not say who made each out.
            Kind::Fld if matches!(key, "putouts" | "assists" | "errors") && !c.credited => {
                Vec::new()
            }
            Kind::Fld => {
                let mut by: BTreeMap<(PlayerId, u8), FldLine> = BTreeMap::new();
                for ((id, _, pos), f) in &book.fld {
                    by.entry((*id, *pos)).or_default().add(f);
                }
                by.into_iter()
                    .map(|((id, pos), f)| {
                        let value = match key {
                            "inn" => f.outs as f64 / 3.0,
                            "plays" => f.plays as f64,
                            "putouts" => f.putouts as f64,
                            "assists" => f.assists as f64,
                            "errors" => f.errors as f64,
                            _ => rates::range_runs(&f, pos, c),
                        };
                        LeaderRow { player: id, name: self.name_of(id), team: format!("{} {}", self.clubs_text(book, id), POSITION_CODES[(pos as usize).min(10)]), value }
                    })
                    .collect()
            }
        };
        // A rate nobody can have (no innings and nothing given up) is left out. An infinite
        // one (no innings and runs in) stays: it is the worst there is, and ranks so.
        rows.retain(|r| !r.value.is_nan());
        rows.sort_by(|a, b| if def.low { a.value.total_cmp(&b.value) } else { b.value.total_cmp(&a.value) }.then(a.player.cmp(&b.player)));
        rows.truncate(top);
        Some(rows)
    }

    /// Every club's batting and pitching totals, in club order.
    pub fn stat_teams(&self, season: i32, level: Level) -> Option<Vec<TeamRow>> {
        let book = self.stat_book(season, level)?;
        Some(
            self.teams
                .iter()
                .map(|t| {
                    let pit = book.team_pit(t.id);
                    TeamRow { team: t.id, name: t.name(), games: book.team_games.get(&t.id).copied().unwrap_or(0), bat: book.team_bat(t.id), der: der(&pit), pit }
                })
                .collect(),
        )
    }

    /// The league page of a season at a level.
    pub fn stat_overview(&self, season: i32, level: Level) -> Option<Overview> {
        let book = self.stat_book(season, level)?;
        let c = book.constants();
        let team_games = (2 * book.games).max(1) as f64;
        let mut fielding = FldLine::default();
        book.fld.values().for_each(|line| fielding.add(line));
        Some(Overview {
            season,
            level,
            games: book.games,
            runs_per_team_game: c.bat.r as f64 / team_games,
            hr_per_team_game: c.bat.hr as f64 / team_games,
            sb_per_team_game: c.bat.sb as f64 / team_games,
            k_pct: 100.0 * rates::k_pct(&c.bat),
            bb_pct: 100.0 * rates::bb_pct(&c.bat),
            babip: rates::babip(&c.bat),
            whip: rates::whip(&c.pit),
            der: der(&c.pit),
            fielding: c.credited.then(|| {
                (
                    f64::from(fielding.errors) / team_games,
                    rates::fielding_pct(&fielding),
                )
            }),
            running: (
                rates::xbt_pct(&c.bat),
                f64::from(c.bat.outs_on_bases) / team_games,
            ),
            constants: c,
        })
    }

    /// A player's career page: every season at every level, his career totals, and the
    /// splits of the season in progress. A retired player has one too.
    pub fn stat_player(&self, id: PlayerId) -> PlayerPage {
        let person = self.people.get(&id);
        let role = person.map(|p| p.player.role).or_else(|| self.alumni.get(&id).map(|a| a.role));
        let age = |season: i32| {
            person
                .map(|p| p.player.age(season))
                .or_else(|| self.alumni.get(&id).and_then(|a| a.age(season)))
        };
        let mut rows = Vec::new();
        let mut career = Vec::new();
        for level in Level::ALL {
            let mut total: Option<CareerRow> = None;
            let mut sums = CareerSums::default();
            let seasons = self.book.past.iter().map(|p| (p.season, &p.books[level as usize])).chain([(self.season, &self.book.now[level as usize])]);
            for (season, book) in seasons {
                let clubs = book.clubs_of(id);
                if clubs.is_empty() {
                    continue;
                }
                let yard = self.yardstick(season, level).expect("a season with a book");
                let row =
                    |team: Option<TeamId>, bat: BatLine, pit: PitLine, fld: Vec<(u8, FldLine)>| {
                        let c = team.map_or_else(|| yard.player(book, id), |t| yard.club(t));
                        let mut one = CareerSums::default();
                        one.add(&bat, &pit, &c);
                        CareerRow {
                            season,
                            level,
                            team,
                            clubs: if team.is_some() { 1 } else { clubs.len() },
                            age: age(season),
                            war: rates::batter_war(&bat, &fld, &c),
                            pitching_war: rates::pitcher_war(&pit, &c),
                            adjusted: one.adjusted(&bat, &pit),
                            bat,
                            pit,
                            fld,
                            constants: c,
                        }
                    };
                if clubs.len() > 1 {
                    for t in &clubs {
                        let fld: Vec<(u8, FldLine)> = book.fld.range((id, *t, 0)..=(id, *t, u8::MAX)).map(|(k, f)| (k.2, *f)).collect();
                        rows.push(row(Some(*t), book.bat.get(&(id, *t)).copied().unwrap_or_default(), book.pit.get(&(id, *t)).copied().unwrap_or_default(), fld));
                    }
                }
                let whole = row(if clubs.len() == 1 { Some(clubs[0]) } else { None }, book.player_bat(id), book.player_pit(id), book.player_fld(id));
                sums.add(&whole.bat, &whole.pit, &whole.constants);
                match &mut total {
                    None => total = Some(CareerRow { team: None, ..whole.clone() }),
                    Some(t) => {
                        t.season = season;
                        t.age = whole.age;
                        t.clubs = t.clubs.max(whole.clubs);
                        t.bat.add(&whole.bat);
                        t.pit.add(&whole.pit);
                        for (pos, f) in &whole.fld {
                            match t.fld.iter_mut().find(|x| x.0 == *pos) {
                                Some(x) => x.1.add(f),
                                None => t.fld.push((*pos, *f)),
                            }
                        }
                        // Wins add season by season, each against its own league.
                        let (a, b) = (&mut t.war, &whole.war);
                        a.batting += b.batting;
                        a.running += b.running;
                        a.fielding += b.fielding;
                        a.position += b.position;
                        a.league += b.league;
                        a.replacement += b.replacement;
                        a.war += b.war;
                        t.pitching_war += whole.pitching_war;
                        t.constants = whole.constants.clone();
                    }
                }
                rows.push(whole);
            }
            if let Some(t) = &mut total {
                t.adjusted = sums.adjusted(&t.bat, &t.pit);
            }
            career.extend(total);
        }
        let now = &self.book.now[Level::Big as usize];
        let splits = (1..SPLIT_COUNT).map(|s| (s, now.player_bat_split(id, s), now.player_pit_split(id, s))).filter(|(_, b, p)| !b.is_zero() || !p.is_zero()).collect();
        PlayerPage { player: id, name: self.name_of(id), role, rows, career, splits }
    }

    /// What a manager would want to know about a hitter's or a pitcher's platoon split
    /// (spec §8.3): his wOBA (a pitcher: wOBA against) by the other
    /// man's side this season, and the same pulled toward the league's by the sample.
    pub fn stat_platoon(&self, id: PlayerId) -> PlatoonCard {
        let book = &self.book.now[Level::Big as usize];
        let c = book.constants();
        let side = |split: PaSplit| {
            let s = SPLIT_PA + split as u8;
            let b = book.player_bat_split(id, s);
            let p = book.player_pit_split(id, s);
            // A pitcher's line against: the same weights on what batters did against him.
            let against = BatLine { pa: p.bf, ab: p.ab, h: p.h, d2: p.d2, d3: p.d3, hr: p.hr, bb: p.bb, ibb: p.ibb, hbp: p.hbp, sf: p.sf, ..Default::default() };
            let line = if b.pa >= p.bf { b } else { against };
            platoon_line(&line, &c)
        };
        PlatoonCard { player: id, vs_left: side(PaSplit::VsLeft), vs_right: side(PaSplit::VsRight), league: c.woba }
    }
}

fn platoon_line(line: &BatLine, c: &Constants) -> (u32, f64, f64) {
    let pa = line.pa as f64;
    let woba = rates::woba(line, c);
    (line.pa, woba, (pa * woba + PLATOON_REGRESS_PA * c.woba) / (pa + PLATOON_REGRESS_PA))
}

impl Book {
    /// Batting only, even for a spare pitcher playing DH. Convert the platoon
    /// card's excess over league wOBA to runs for a regular (as in wRAA).
    /// Give the unobserved share to the grade and handedness estimate.
    pub(crate) fn projected_bat(&self, id: PlayerId, hand: bb_observe::Hand, prior: f64, c: &Constants) -> f64 {
        let split = if hand == bb_observe::Hand::Left { PaSplit::VsLeft } else { PaSplit::VsRight };
        let line = self.player_bat_split(id, SPLIT_PA + split as u8);
        if line.pa == 0 || c.woba_scale <= 0.0 {
            return prior;
        }
        let (pa, _, regressed) = platoon_line(&line, c);
        prior * PLATOON_REGRESS_PA / (pa as f64 + PLATOON_REGRESS_PA)
            + (regressed - c.woba) / c.woba_scale * EvidenceConfig::default().full_pa
    }
}

/// A platoon split counts against this many plate appearances of the league's average [S:
/// Tango, Lichtman and Dolphin, "The Book" (2007), ch. 6: a right-handed hitter's split
/// regresses with about 2,200 plate appearances, a left-handed hitter's with about 1,000;
/// one number here, between them] [E].
pub const PLATOON_REGRESS_PA: f64 = 1500.0;

/// A player's platoon split for a manager: plate appearances, wOBA, and wOBA pulled toward the
/// league's, against left-handers and right-handers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlatoonCard {
    pub player: PlayerId,
    pub vs_left: (u32, f64, f64),
    pub vs_right: (u32, f64, f64),
    pub league: f64,
}

pub const POSITION_CODES: [&str; 11] = ["", "P", "C", "1B", "2B", "3B", "SS", "LF", "CF", "RF", "DH"];

/// Recent MLB, to hold the league's numbers against (calibration-targets B1 to B3: [R]
/// reference values for 2023 to 2025, an orientation and never a target): runs a team a game,
/// AVG, OBP, SLG, K%, BB%, BABIP, home runs a team a game. ERA is not in that table: 4.05 is
/// 92% of 4.4 runs [E]. Errors and fielding percentage: the mean of the same three seasons [S:
/// statsapi.mlb.com, team fielding]. Extra bases and outs on the bases: 2024 and 2025 [S:
/// baseball-reference.com, "Baserunning/Misc": 13,247 of 31,371 chances, 2,665 outs in 9,718
/// team games].
pub const MLB_REFERENCE: [(&str, f64); 13] = [
    ("runs a team a game", 4.4),
    ("AVG", 0.243),
    ("OBP", 0.312),
    ("SLG", 0.400),
    ("K%", 22.5),
    ("BB%", 8.3),
    ("BABIP", 0.291),
    ("home runs a team a game", 1.1),
    ("ERA", 4.05),
    ("errors a team a game", 0.52),
    ("fielding percentage", 0.985),
    ("extra bases taken, % of chances", 42.2),
    ("outs on the bases a team a game", 0.27),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::money::{Market, MoneyConfig};
    use crate::scout::FogConfig;

    fn played(seed: u64, clubs: u16, games: u16, fog: FogConfig) -> League {
        let mut l = League::with_fog(seed, clubs, games, fog).unwrap();
        while l.play_day(4).unwrap() {}
        l
    }

    #[test]
    fn stored_rows_keep_pickoffs_and_running_play_credits() {
        let mut book = Book::default();
        book.bat.insert((1, 0), BatLine { pickoffs: 1, ..Default::default() });
        book.pit.insert((1, 0), PitLine { pickoffs: 2, ..Default::default() });
        book.fld.insert((1, 0, 1), FldLine { putouts: 3, assists: 4, errors: 5, ..Default::default() });
        let mut back = Book::default();
        back.take_row(1, 0, &book.row(1, 0), true).unwrap();
        assert_eq!(back, book);
        // A counter that came later costs a line without it nothing: a row that an earlier
        // scorer stored is still the same bytes.
        let mut stored = |bat: BatLine| {
            book.bat.insert((1, 0), bat);
            let row = book.row(1, 0);
            back.take_row(1, 0, &row, true).unwrap();
            assert_eq!(back.bat, book.bat);
            row.len()
        };
        let line = |pickoffs, outs_on_bases| BatLine {
            g: 1,
            pickoffs,
            outs_on_bases,
            ..Default::default()
        };
        let [plain, picked, ran] = [line(0, 0), line(1, 0), line(0, 1)].map(&mut stored);
        assert_eq!((picked, ran), (plain + 1, plain + 4));
    }

    /// Taking a game out gives the book, and so the league's constants, from before it.
    #[test]
    fn a_book_without_a_game_is_the_book_before_it() {
        let league = League::new(21, 2, 1).unwrap();
        let mut book = Book::default();
        for seed in 1..=3 {
            let mut game = league.practice_game(0, 1, seed, false).unwrap();
            while game.step_action().is_some() {}
            let played = game_book(&game.log_through(u32::MAX)).unwrap();
            let before = book.clone();
            book.add_game(&played, [0, 1], 0, &mut BTreeSet::new());
            assert_ne!(book.totals(), before.totals());
            assert_eq!(book.without_game(&played, [0, 1]), before.without_splits());
        }
    }

    #[test]
    fn offseason_uses_last_years_left_split_only_against_lefties() {
        use crate::offseason::OffConfig;
        let mut league = League::new(21, 2, 1).unwrap();
        league.play_out(4).unwrap();
        let cfg = OffConfig::default();
        // Run the same offseason twice so aging and roster moves are identical.
        let mut control = league.clone();
        control.offseason(&cfg).unwrap();
        let order = &control.lineups[0];
        let id = order.vs_left[8];
        let book = &mut league.book.now[Level::Big as usize];
        // Against left-handers the last man hit only homers and the others made only outs, so
        // often that the results outweigh any grades.
        let sample = 50 * PLATOON_REGRESS_PA as u32;
        for man in order.vs_left {
            let hits = if man == id { sample } else { 0 };
            let line = BatLine {
                pa: sample,
                ab: sample,
                h: hits,
                hr: hits,
                ..Default::default()
            };
            let split = SPLIT_PA + PaSplit::VsLeft as u8;
            book.bat_split.insert((man, 0, split), line);
        }

        league.offseason(&cfg).unwrap();
        assert_eq!(league.lineups[0].vs_left[0], id);
        assert_eq!(league.lineups[0].order, order.order);
    }

    /// A season's lines are the sums of its games' lines: the engine's totals equal the
    /// league's own season lines (which come from the official scorer's box scores), at both
    /// levels; the splits of one kind add up to the total; the constants come from the league.
    #[test]
    fn only_the_matching_batting_split_pulls_the_grade_toward_results() {
        use bb_observe::Hand;
        let mut l = League::new(12, 2, 3).unwrap();
        let id = l.lineups[0].order[8];
        let prior = 12.0;
        let book = &mut l.book.now[Level::Big as usize];
        book.games = 1;
        let sample = PLATOON_REGRESS_PA as u32;
        let hits = BatLine { pa: sample, ab: sample, h: sample, hr: sample, ..Default::default() };
        book.bat.insert((id, 0), hits);
        book.bat.insert((0, 0), BatLine { pa: sample * 2, ab: sample * 2, ..Default::default() });
        book.bat_split.insert((id, 0, SPLIT_PA + PaSplit::VsLeft as u8), hits);
        let c = book.constants();
        let projected = book.projected_bat(id, Hand::Left, prior, &c);
        assert_eq!(book.projected_bat(id, Hand::Right, prior, &c), prior);
        // At 1,500 PA the grade and this batter's results have equal weight.
        let card = l.stat_platoon(id);
        let observed = (card.vs_left.1 - card.league) / c.woba_scale * EvidenceConfig::default().full_pa;
        assert!((projected - (prior + observed) / 2.0).abs() < 1e-9);
        let right = l.lineups[0].order;
        l.rank_with_splits(std::iter::once(0), &ValueModel::first());
        assert_eq!(l.lineups[0].vs_left[0], id);
        assert_eq!(l.lineups[0].order, right);
    }

    #[test]
    fn a_seasons_statistics_are_the_leagues_books() {
        // With the two batting orders this seed includes a fielder's choice
        // replacing an inherited runner (pitcher 1362, OBR 9.16(g)).
        let l = played(6, 4, 6, FogConfig::default());
        for (book, stats, games) in [(&l.book.now[Level::Big as usize], &l.stats, &l.games), (&l.book.now[Level::Farm as usize], &l.farm.stats, &l.farm.games)] {
            assert_eq!(book.games as usize, games.len());
            assert!(book.games > 0);
            assert_eq!(book.bat.keys().map(|k| k.0).collect::<BTreeSet<_>>(), stats.bat.keys().copied().collect::<BTreeSet<_>>());
            for (id, s) in &stats.bat {
                let b = book.player_bat(*id);
                assert_eq!([b.g, b.pa, b.ab, b.h, b.d2, b.d3, b.hr, b.r, b.rbi, b.bb, b.k, b.hbp, b.sf], [s.g, s.pa, s.ab, s.h, s.doubles, s.triples, s.hr, s.runs, s.rbi, s.bb, s.k, s.hbp, s.sf], "player {id}");
                // Home and away, and the months, each add up to the total.
                let (mut places, mut months) = (BatLine::default(), BatLine::default());
                [SPLIT_HOME, SPLIT_AWAY].into_iter().for_each(|x| places.add(&book.player_bat_split(*id, x)));
                (SPLIT_MONTH..SPLIT_COUNT).for_each(|x| months.add(&book.player_bat_split(*id, x)));
                assert_eq!(places, b);
                assert_eq!(months, b);
                let (left, right) = (book.player_bat_split(*id, 3), book.player_bat_split(*id, 4));
                assert_eq!((left.pa + right.pa, left.h + right.h, left.pitches + right.pitches), (b.pa, b.h, b.pitches));
            }
            for (id, s) in &stats.pit {
                let p = book.player_pit(*id);
                assert_eq!([p.g, p.w, p.l, p.outs, p.bf, p.h, p.r, p.bb, p.k, p.hr, p.hbp, p.pitches], [s.g, s.w, s.l, s.outs, s.bf, s.h, s.runs, s.bb, s.k, s.hr, s.hbp, s.pitches], "pitcher {id}");
                // With relievers a complete game is a start that was never relieved.
                assert!(p.cg <= p.gs && p.gs <= p.g, "pitcher {id}");
            }
            // Each side of every game has one starter, and the decisions are as many wins as losses.
            let lines: Vec<_> = stats.pit.keys().map(|id| book.player_pit(*id)).collect();
            assert_eq!(lines.iter().map(|p| p.gs).sum::<u32>(), 2 * games.len() as u32);
            assert_eq!(lines.iter().map(|p| p.w).sum::<u32>(), lines.iter().map(|p| p.l).sum::<u32>());
            // Fielding: the same games in the field as the award lines. In all, this engine
            // counts at least their plays (they miss the plays that end a half-inning, GitHub
            // issue 23 item 2) on no more balls in play (a home run is not one here).
            for (id, s) in &stats.field {
                assert_eq!(book.player_fld(*id).iter().map(|x| x.1.g).sum::<u32>(), s.g);
            }
            let theirs = stats.field.values().fold((0, 0), |x, f| (x.0 + f.plays, x.1 + f.chances));
            let mine = book.fld.values().fold((0, 0), |x, f| (x.0 + f.plays, x.1 + f.bip));
            assert!(mine.0 >= theirs.0 && mine.1 <= theirs.1, "{mine:?} {theirs:?}");
            // Every club played its games, and the clubs' lines add up to the league's.
            let (bat, pit, fld) = book.totals();
            assert_eq!(book.team_games.values().sum::<u32>(), 2 * book.games);
            let mut clubs = BatLine::default();
            l.teams.iter().for_each(|t| clubs.add(&book.team_bat(t.id)));
            assert_eq!(clubs, bat);
            assert_eq!((bat.pa, bat.h, bat.r, bat.k, bat.sb), (pit.bf, pit.h, pit.r, pit.k, pit.sb));
            assert_eq!(fld[1].outs, pit.outs);
            // The constants: league wOBA is league OBP (which counts intentional walks), the
            // league's batting runs are zero over the plate appearances wOBA counts, each
            // position's range runs are zero, league FIP is league ERA.
            let c = book.constants();
            assert!((rates::woba(&bat, &c) - rates::obp(&bat)).abs() < 1e-12);
            let ids: BTreeSet<PlayerId> = book.bat.keys().map(|k| k.0).collect();
            let raa: f64 = ids.iter().map(|id| rates::wraa(&book.player_bat(*id), &c)).sum();
            // Batting runs count his intentional walks and sacrifice bunts as average plate
            // appearances of his own (FanGraphs: wOBA leaves them out, wRAA is for every PA), so
            // they add up to that.
            let left_out = |id: &PlayerId| {
                let b = book.player_bat(*id);
                rates::wraa(&b, &c) * (f64::from(b.pa) - rates::woba_pa(&b))
                    / f64::from(b.pa.max(1))
            };
            let not_counted: f64 = ids.iter().map(left_out).sum();
            assert!((raa - not_counted).abs() < 1e-6, "{raa} {not_counted}");
            for pos in 1..=9u8 {
                let runs: f64 = book.fld.iter().filter(|(k, _)| k.2 == pos).map(|(_, f)| rates::range_runs(f, pos, &c)).sum();
                assert!(runs.abs() < 1e-6, "position {pos}: {runs}");
            }
            assert!((rates::fip(&pit, &c) - rates::era(&pit)).abs() < 1e-9);
            // Wins above replacement: the hitters' sum is their replacement level (batting cancels
            // but for the intentional walks and sacrifice bunts; fielding, the positional and league adjustments and
            // stolen-base runs do too), and the pitchers' sum is theirs.
            let hitters: f64 = ids.iter().map(|id| rates::batter_war(&book.player_bat(*id), &book.player_fld(*id), &c).war).sum();
            let pitcher_fielding: f64 = book.fld.iter().filter(|(k, _)| !ids.contains(&k.0)).map(|(k, f)| rates::range_runs(f, k.2, &c)).sum();
            let expected = (c.repl_pa * bat.pa as f64 + raa - pitcher_fielding) / c.rpw;
            assert!((hitters - expected).abs() < 1e-6, "{hitters}");
            let pitchers: f64 = book.pit.values().map(|p| rates::pitcher_war(p, &c)).sum();
            assert!((pitchers - c.repl_out * pit.outs as f64 / c.rpw).abs() < 1e-6, "{pitchers}");
            // The order of the linear weights is baseball's.
            assert!(c.lw[rates::EV_HR] > c.lw[rates::EV_3B] && c.lw[rates::EV_3B] > c.lw[rates::EV_2B] && c.lw[rates::EV_2B] > c.lw[rates::EV_1B] && c.lw[rates::EV_1B] > c.lw[rates::EV_BB] && c.lw[rates::EV_BB] > 0.0 && c.lw[rates::EV_OUT] < 0.0, "{:?}", c.lw);
        }
        assert_eq!(l.book.now[Level::Post as usize].games, 0);
    }

    /// The same seed gives the same statistics, to the stored byte; and a row read back is
    /// the row written.
    #[test]
    fn the_same_seed_gives_the_same_statistics() {
        let (a, b) = (played(9, 2, 3, FogConfig::default()), played(9, 2, 3, FogConfig::default()));
        assert!(a.book == b.book);
        for level in Level::ALL {
            let (x, y) = (&a.book.now[level as usize], &b.book.now[level as usize]);
            assert_eq!(x.env_row(), y.env_row());
            let mut back = Book::default();
            back.take_env_row(x.games, &x.env_row()).unwrap();
            for (id, team) in x.keys() {
                assert_eq!(x.row(id, team), y.row(id, team));
                back.take_row(id, team, &x.row(id, team), true).unwrap();
            }
            assert_eq!(&back, x);
            // Without the splits: the season as memory keeps it once it is over.
            let mut totals = Book::default();
            totals.take_env_row(x.games, &x.env_row()).unwrap();
            x.keys().into_iter().for_each(|(id, team)| totals.take_row(id, team, &x.row(id, team), false).unwrap());
            assert_eq!(totals, x.without_splits());
        }
        assert!(Book::default().take_row(1, 0, &[9], true).is_err() && Book::default().take_row(1, 0, &[ROW_VERSION, 7, 0, 0], true).is_err());
        assert_ne!(played(10, 2, 3, FogConfig::default()).book.now[0], a.book.now[0]);
    }

    /// The questions the screens ask: leaders in order, a rate needs a qualifying season, the
    /// club table and the league page are the book's numbers, and a career page has a row for
    /// each season and level.
    #[test]
    fn the_queries_answer_from_the_books() {
        let mut l = played(6, 4, 6, FogConfig::default());
        let (season, book) = (l.season, l.book.now[0].clone());
        let hr = l.stat_leaders(season, Level::Big, "hr", 5, false).unwrap();
        assert!(hr.len() == 5 && hr.windows(2).all(|w| w[0].value >= w[1].value));
        assert_eq!(hr[0].value, book.bat.keys().map(|k| book.player_bat(k.0).hr).max().unwrap() as f64);
        let era = l.stat_leaders(season, Level::Big, "era", 50, false).unwrap();
        assert!(era.windows(2).all(|w| w[0].value <= w[1].value));
        // Qualified: an inning for each game of his club. Everyone: all pitchers with a reportable ERA.
        assert!(era.iter().all(|r| rates::innings(&book.player_pit(r.player)) >= 6.0));
        let everyone = l.stat_leaders(season, Level::Big, "era", usize::MAX, true).unwrap();
        // A reliever can leave without an out. Zero earned runs in zero innings
        // has no ERA, but a positive number in zero innings ranks last.
        let expected: BTreeSet<_> = book.pit.keys().map(|k| k.0).filter(|&id| {
            let p = book.player_pit(id);
            p.bf > 0 && (p.outs > 0 || p.er > 0)
        }).collect();
        assert!(everyone.len() >= era.len());
        assert_eq!(everyone.len(), expected.len());
        assert_eq!(everyone.iter().map(|row| row.player).collect::<BTreeSet<_>>(), expected);
        let range = l.stat_leaders(season, Level::Big, "range", 3, false).unwrap();
        assert!(range[0].value > 0.0 && range[0].team.split(' ').count() == 2);
        assert!(l.stat_leaders(season, Level::Big, "no such", 3, false).is_none() && l.stat_leaders(season + 1, Level::Big, "hr", 3, false).is_none());
        for s in STATS {
            let rows = l.stat_leaders(season, Level::Big, s.key, 3, true).unwrap_or_else(|| panic!("{}", s.key));
            assert!(!rows.is_empty() && rows.iter().all(|r| !r.value.is_nan()), "{}", s.key);
        }
        // Every out has one putout, and each error is a chance he did not make.
        let c = book.constants();
        let sum = |of: fn(&FldLine) -> u32| book.fld.values().map(of).sum::<u32>();
        assert!(c.credited && sum(|f| f.putouts) == c.pit.outs);
        let most = l
            .stat_leaders(season, Level::Big, "putouts", 1, true)
            .unwrap();
        assert!(most[0].value > 0.0);
        // The league's extra bases and outs on the bases are its players'.
        let bat = |of: fn(&BatLine) -> u32| f64::from(book.bat.values().map(of).sum::<u32>());
        let (taken, chances) = (bat(|b| b.xb_taken), bat(|b| b.xb_chances));
        let running = l.stat_overview(season, Level::Big).unwrap().running;
        assert!(taken > 0.0 && taken < chances);
        assert!((running.0 - 100.0 * taken / chances).abs() < 1e-9);
        assert!((running.1 * 24.0 - bat(|b| b.outs_on_bases)).abs() < 1e-9);
        let teams = l.stat_teams(season, Level::Big).unwrap();
        assert_eq!(teams.len(), 4);
        assert_eq!(teams.iter().map(|t| t.bat.r).sum::<u32>(), l.records.iter().map(|r| r.rs).sum::<u32>());
        assert!(teams.iter().all(|t| t.games == 6 && t.der > 0.5 && t.der < 0.9));
        let o = l.stat_overview(season, Level::Big).unwrap();
        assert_eq!(o.games, 12);
        let (errors, percentage) = o.fielding.unwrap();
        assert!(
            (errors * 24.0 - f64::from(sum(|f| f.errors))).abs() < 1e-9
                && percentage > 0.9
                && percentage <= 1.0
        );
        assert!(
            (o.runs_per_team_game - teams.iter().map(|t| t.bat.r).sum::<u32>() as f64 / 24.0).abs()
                < 1e-12
        );
        // A career page, before and after the season is closed: the same line, as the season
        // in progress and then as a finished one.
        let hitter = l.lineups[0].order[0];
        let before = l.stat_player(hitter);
        assert_eq!(before.rows.len(), 1);
        assert_eq!(before.rows[0].bat, book.player_bat(hitter));
        assert!(!before.splits.is_empty() && before.career.len() == 1);
        assert!(
            (before.rows[0].war.war
                - rates::batter_war(
                    &before.rows[0].bat,
                    &before.rows[0].fld,
                    &l.yardstick(season, Level::Big)
                        .unwrap()
                        .player(&book, hitter)
                )
                .war)
                .abs()
                < 1e-12
        );
        l.book.close_season(season);
        l.season += 1;
        let after = l.stat_player(hitter);
        assert_eq!(after.rows[0].bat, before.rows[0].bat);
        assert!(after.splits.is_empty());
        assert_eq!(l.stat_book(season, Level::Big).unwrap(), &book.without_splits());
        assert!(l.stat_player(999_999).rows.is_empty());
        let card = l.stat_platoon(hitter);
        assert_eq!(card.vs_left.0 + card.vs_right.0, 0);
        assert_eq!(month_of(1), 0);
        assert_eq!((month_of(30), month_of(31), month_of(185), month_of(400)), (0, 1, 6, 6));
        assert_eq!((split_name(SPLIT_HOME), split_name(5), split_name(SPLIT_MONTH + 6)), ("home", "bases empty", "October"));
    }

    /// The luck of one plate appearance, from the batting totals of MLB's 2024 season [S: MLB
    /// Stats API, team hitting] and MLB's run values: 0.1785 by hand. (Twelve games of a small
    /// league give from 0.10 to 0.33, by how much it happens to score.)
    #[test]
    fn one_plate_appearance_in_mlb_has_the_variance_of_its_run_values() {
        let bat = BatLine {
            pa: 182_449,
            h: 39_823,
            d2: 7_771,
            d3: 697,
            hr: 5_453,
            bb: 14_929,
            ibb: 509,
            hbp: 2_020,
            ..Default::default()
        };
        let none = std::array::from_fn(|_| FldLine::default());
        let c = Constants::new(&RunEnv::default(), &bat, &PitLine::default(), &none);
        assert_eq!(c.lw, rates::MLB_LW, "no plays: MLB's run values");
        let one = pa_variance(&c);
        assert!((one - 0.1785).abs() < 0.0005, "{one}");
    }

    /// Statistics and valuation (spec §8.2). A club goes by a player's results as far as its
    /// scouts are unsure of him against the noise of his sample: his own club less than
    /// another; the numbers are the formulas' by hand; the market's order moves and its price
    /// scale does not; with the fog off results add nothing.
    #[test]
    fn a_club_reads_results_as_far_as_its_scouts_are_unsure() {
        let cfg = EvidenceConfig::default();
        let l = played(6, 4, 6, FogConfig::default());
        let rows = l.stat_evidence(&cfg);
        assert!(rows.len() >= 4 * 9);
        let book = &l.book.now[0];
        let c = book.constants();
        let one = pa_variance(&c);
        assert!(one > 0.0, "{one}");
        let mut in_field = 0.0;
        for r in &rows {
            assert!((r.residual - (r.played - r.promised) / r.per_value_run).abs() < 1e-12 && r.noise > 0.0);
            // One season: the sample is his plate appearances or outs, and the noise is one
            // plate appearance's (an out's: for the batters an out takes) over the sample. A
            // hitter's has the luck of the balls hit to him too: each is made or not made at
            // the average fielder's rate.
            let (role, bat, pit) = (l.people[&r.player].player.role, book.player_bat(r.player), book.player_pit(r.player));
            let (n, var) = if role.is_pitcher() { (pit.outs as f64, one * c.pit.bf as f64 / c.pit.outs as f64) } else { (bat.pa as f64, one) };
            let mut field = 0.0;
            if !role.is_pitcher() {
                for (position, f) in book.player_fld(r.player) {
                    for (rate, seen) in c.range[position as usize].iter().zip(&f.opp) {
                        field += rate * (1.0 - rate) * *seen as f64 * c.play_runs * c.play_runs;
                    }
                }
                in_field += field;
            }
            let noise = (var / n + field / (n * n)) / (r.per_value_run * r.per_value_run);
            assert!(
                (r.sample - n).abs() < 1e-9 && (r.noise - noise).abs() < 1e-9,
                "{r:?}"
            );
            assert!(
                r.per_value_run
                    >= 1.0
                        / if role.is_pitcher() {
                            cfg.full_outs
                        } else {
                            cfg.full_pa
                        }
                        - 1e-15
            );
        }
        assert!(in_field > 0.0);
        let (base, model) = (ValueModel::first(), l.stat_model());
        let lens = l.lens();
        let best = rows.iter().filter(|r| !l.people[&r.player].player.role.is_pitcher()).max_by(|a, b| a.residual.total_cmp(&b.residual)).unwrap();
        assert!(best.residual > 0.0);
        let own = l.clubs.iter().position(|c| c.contains(&best.player)).unwrap() as TeamId;
        let other = (own + 1) % 4;
        let (public, mine, theirs) = (lens.view(PUBLIC, best.player), lens.view(own, best.player), lens.view(other, best.player));
        for v in [&public, &mine, &theirs] {
            let unknown = model.scout_variance(v) + best.model_var;
            let weight = best.share * unknown / (best.share * best.share * unknown + best.noise);
            assert!(unknown > 0.0 && (model.stat_weight(v) - weight).abs() < 1e-12 && weight < 0.5, "{weight}");
            // Each view holds the results against its own reading of him: his results in
            // Value runs, less the share of its own Value above the role's level.
            let difference = best.played / best.per_value_run - best.share * (v.value(&base) - best.level);
            assert!((model.stat_difference(v).unwrap() - difference).abs() < 1e-9);
            assert!((v.value(&model) - v.value(&base) - (weight * difference).clamp(-cfg.cap, cfg.cap)).abs() < 1e-9);
        }
        // For the public view that difference is the row's (what the tables show).
        assert!((model.stat_difference(&public).unwrap() - best.residual).abs() < 1e-9 && public.value(&model) > public.value(&base));
        assert!(best.share > 0.0 && best.share <= 1.0);
        // His own club knows him better (its ranges are 40% narrower) and goes by results less.
        assert!((model.scout_variance(&mine) - 0.36 * model.scout_variance(&theirs)).abs() < 1e-9 && model.stat_weight(&mine) < model.stat_weight(&theirs));
        // The public view of a starting pitcher by hand: of his Value's weights only Command
        // is not measured; its public half-width is 4 and the error up to 0.9 of it, so the
        // variance is (9 / 10 x 4 x 0.9)^2 / 3.
        let starter = l.lineups[0].rotation[0];
        assert!((base.scout_variance(&lens.view(PUBLIC, starter)) - (0.9f64 * 4.0 * 0.9).powi(2) / 3.0).abs() < 1e-9);
        // A player with no big-league results is valued by his grades alone.
        let farmhand = l.clubs[0].iter().copied().find(|id| book.clubs_of(*id).is_empty()).unwrap();
        assert_eq!(lens.view(PUBLIC, farmhand).value(&model), lens.view(PUBLIC, farmhand).value(&base));
        // The market: the same players in another order, on the same prices.
        let money = MoneyConfig::default();
        let (before, after) = (Market::new(&lens, 4, &base, &money), Market::new(&lens, 4, &model, &money));
        assert_ne!(before.order.iter().map(|x| x.0).collect::<Vec<_>>(), after.order.iter().map(|x| x.0).collect::<Vec<_>>());
        let rank = |m: &Market, id: PlayerId| m.order.iter().position(|x| x.0 == id).unwrap();
        // His own good results never cost him a place or money. (With everybody's results
        // others can pass him, so this market knows only his.)
        let his = ValueModel::first().with_evidence([(best.player, best.stat_row())].into(), cfg.cap);
        let alone = Market::new(&lens, 4, &his, &money);
        assert!(rank(&alone, best.player) <= rank(&before, best.player));
        assert!(alone.ask(best.player, &money) >= before.ask(best.player, &money));
        let total = |m: &Market| m.asks.values().sum::<crate::money::Money>();
        assert_eq!(total(&before), total(&after));
        // The cap holds whatever the sample says.
        let wild = ValueModel::first().with_evidence(
            [(
                best.player,
                crate::value::StatRow {
                    played: 500.0,
                    level: 0.0,
                    share: 1.0,
                    noise: 0.0001,
                    model_var: 0.0,
                },
            )]
            .into(),
            cfg.cap,
        );
        assert!((public.value(&wild) - public.value(&base) - cfg.cap).abs() < 1e-9);

        // The fog off: every view is the truth, and results add nothing if the grades hold
        // all there is to know.
        let clear = played(6, 4, 6, FogConfig::off());
        let evidence = |cfg: &EvidenceConfig| {
            ValueModel::first().with_evidence(
                clear
                    .stat_evidence(cfg)
                    .iter()
                    .map(|r| (r.player, r.stat_row()))
                    .collect(),
                cfg.cap,
            )
        };
        let (lens, model) = (
            clear.lens(),
            evidence(&EvidenceConfig {
                model_sd: [0.0; 3],
                ..cfg
            }),
        );
        assert!(model.evidence.as_ref().is_some_and(|e| !e.rows.is_empty()));
        for id in clear.clubs.iter().flatten() {
            let v = lens.view(0, *id);
            assert_eq!((v.u_max, model.stat_weight(&v)), (0.0, 0.0));
            assert_eq!(v.value(&model), v.value(&base));
        }
        // They do not: grades leave out part of what a player does (`model_sd`, more for a
        // hitter than for a pitcher), so his results count with the fog off too.
        let model = clear.stat_model();
        for r in &clear.stat_evidence(&cfg) {
            let role = clear.people[&r.player].player.role;
            let kind = if !role.is_pitcher() {
                0
            } else if role == Role::SP {
                1
            } else {
                2
            };
            let (s, var) = (r.share, cfg.model_sd[kind] * cfg.model_sd[kind]);
            let v = lens.view(0, r.player);
            assert!(
                var > 0.0
                    && (model.stat_weight(&v) - s * var / (s * s * var + r.noise)).abs() < 1e-12
            );
        }
    }

    /// Results never make a club's reading of a player worse (spec §8.2; the review finding
    /// of 2026-12-15). Every club holds a player's results against **its own** reading. With
    /// results that are exactly what the true grades give, every club's error on every player
    /// shrinks, also when the club and the public view err on opposite sides (the case where
    /// adding the public view's difference moved a club away from both the results and the
    /// truth). With results that carry the noise the formula assumes, the clubs' mean squared
    /// error goes down, and under the old rule it went up.
    #[test]
    fn results_never_make_a_clubs_reading_worse() {
        use crate::value::StatRow;
        let l = League::new(8, 8, 6).unwrap();
        assert!(l.fog.on);
        let (base, lens) = (ValueModel::first(), l.lens());
        let truth = |id: PlayerId| l.people[&id].value(&base);
        let ids: Vec<PlayerId> = l.clubs.iter().flatten().copied().collect();
        let (level, noise) = (1.5, 4.0);
        let with = |eps: &dyn Fn(PlayerId) -> f64| {
            ValueModel::first().with_evidence(
                ids.iter()
                    .map(|id| {
                        (
                            *id,
                            StatRow {
                                played: truth(*id) - level + eps(*id),
                                level,
                                share: 1.0,
                                noise,
                                model_var: 0.0,
                            },
                        )
                    })
                    .collect(),
                6.0,
            )
        };

        // 1. Exact results.
        let exact = with(&|_| 0.0);
        let (mut opposite, mut moved) = (0, 0);
        for id in &ids {
            let public = lens.view(PUBLIC, *id).value(&base) - truth(*id);
            for team in (0..8).chain([PUBLIC]) {
                let v = lens.view(team, *id);
                let (before, after) = (v.value(&base) - truth(*id), v.value(&exact) - truth(*id));
                // Toward the truth, never past it.
                assert!(after.abs() <= before.abs() + 1e-12 && after * before >= -1e-12, "club {team}, player {id}: {before} to {after}");
                if before.abs() > 1e-9 {
                    assert!(after.abs() < before.abs(), "club {team}, player {id}: {before} to {after}");
                    moved += 1;
                }
                if before * public < 0.0 {
                    opposite += 1;
                    assert!((v.value(&exact) - v.value(&base)) * before < 0.0);
                }
            }
        }
        assert!(moved > 1000 && opposite > 100, "{moved} {opposite}");

        // 2. Results with noise of the variance the weight assumes: two runs up or down.
        let eps = |id: PlayerId| if (id.wrapping_mul(2_654_435_761) >> 16) & 1 == 0 { 2.0 } else { -2.0 };
        assert!(ids.iter().map(|id| eps(*id)).sum::<f64>().abs() < 0.2 * ids.len() as f64);
        let noisy = with(&eps);
        let (mut before2, mut after2, mut old2) = (0.0, 0.0, 0.0);
        for id in &ids {
            let seen = lens.view(PUBLIC, *id);
            let public = seen.value(&base) - truth(*id);
            for team in 0..8 {
                let v = lens.view(team, *id);
                let before = v.value(&base) - truth(*id);
                let after = v.value(&noisy) - truth(*id);
                // The rule before the fix: the club's weight times the public view's difference.
                let old = before + noisy.stat_weight(&v) * noisy.stat_difference(&seen).unwrap();
                assert!((noisy.stat_difference(&seen).unwrap() - (eps(*id) - public)).abs() < 1e-9);
                before2 += before * before;
                after2 += after * after;
                old2 += old * old;
            }
        }
        assert!(after2 < 0.95 * before2, "{after2} {before2}");
        assert!(old2 > before2, "{old2} {before2}");
    }

    /// A player with three clubs in a season, a career over two seasons in two different
    /// leagues, and a player who has left the league (review findings of 2026-12-15).
    #[test]
    fn a_career_is_made_season_by_season() {
        let mut l = League::new(6, 4, 6).unwrap();
        let (h, q, gone) = (l.lineups[0].order[0], l.lineups[0].rotation[0], 4_000_000);
        let hit = |pa: u32, h: u32, hr: u32, bb: u32| BatLine { g: pa / 4, pa, ab: pa - bb, h, d2: h / 5, hr, bb, k: pa / 5, r: h / 2, ..Default::default() };
        let pitch = |outs: u32, r: u32, hr: u32, bb: u32, k: u32| PitLine { g: outs / 18, gs: outs / 18, outs, bf: outs + r * 3, ab: outs + r * 2, h: r * 2, r, er: r, hr, bb, k, ..Default::default() };
        // Season 1, a league that hits little: he plays for three clubs. Season 2, a league
        // that hits a lot: one club.
        let mut one = Book { games: 40, ..Default::default() };
        for t in 0..3 {
            one.bat.insert((h, t), hit(100, 30, 4, 10));
            one.fld.insert((h, t, 6), FldLine { g: 25, gs: 25, outs: 600, ..Default::default() });
        }
        one.bat.insert((gone, 3), hit(3000, 600, 40, 200));
        one.pit.insert((q, 0), pitch(300, 30, 8, 30, 110));
        one.pit.insert((gone, 3), pitch(3000, 330, 100, 300, 800));
        let mut two = Book { games: 40, ..Default::default() };
        two.bat.insert((h, 0), hit(600, 180, 30, 60));
        two.bat.insert((gone + 1, 3), hit(3000, 900, 150, 300));
        two.pit.insert((q, 0), pitch(600, 110, 30, 60, 150));
        two.pit.insert((gone + 1, 3), pitch(3000, 600, 180, 300, 600));
        let (c1, c2) = (one.constants(), two.constants());
        assert!(c2.obp > c1.obp + 0.05 && c2.era > c1.era + 1.0);
        // Each club's row is stored and read back by itself.
        for t in 0..3 {
            let mut back = Book::default();
            back.take_row(h, t, &one.row(h, t), true).unwrap();
            assert_eq!((back.bat.len(), back.bat[&(h, t)], back.fld[&(h, t, 6)]), (1, one.bat[&(h, t)], one.fld[&(h, t, 6)]));
        }
        assert_eq!(one.keys().iter().filter(|k| k.0 == h).count(), 3);
        l.book.now = [two.clone(), Book::default(), Book::default()];
        Arc::make_mut(&mut l.book.past).push(PastSeason { season: 1, books: [one.clone(), Book::default(), Book::default()] });
        l.season = 2;

        // Three clubs: "3TM", not "2TM", and a qualifying season is by his clubs' games.
        assert_eq!(l.stat_leaders(1, Level::Big, "pa", 9, true).unwrap().iter().find(|r| r.player == h).unwrap().team, "3TM");
        let page = l.stat_player(h);
        let rows: Vec<&CareerRow> = page.rows.iter().filter(|r| r.season == 1).collect();
        assert_eq!(rows.iter().map(|r| (r.team, r.clubs)).collect::<Vec<_>>(), vec![(Some(0), 1), (Some(1), 1), (Some(2), 1), (None, 3)]);
        assert_eq!((rows[3].bat, rows[3].age), (one.player_bat(h), Some(l.people[&h].player.age(1))));
        assert_eq!(page.rows.len(), 5);

        // The career line: OPS+ against the leagues of his seasons by his plate appearances,
        // wRC+ from the sum of his runs created, both between his two seasons' numbers. With
        // the last season's constants alone (the fault) his weak-league season would be held
        // against the strong league.
        let (b1, b2, career) = (one.player_bat(h), two.player_bat(h), &page.career[0]);
        let mut all = b1;
        all.add(&b2);
        assert_eq!(career.bat, all);
        let a = career.adjusted;
        let lg = |x: f64, y: f64| (x * 300.0 + y * 600.0) / 900.0;
        assert!(
            (a.ops_plus
                - 100.0
                    * (rates::obp(&all) / lg(c1.obp, c2.obp)
                        + rates::slg(&all) / lg(c1.slg, c2.slg)
                        - 1.0))
                .abs()
                < 1e-9
        );
        assert!(
            (a.wrc_plus
                - 100.0 * (rates::wrc_park(&b1, &c1) + rates::wrc_park(&b2, &c2))
                    / (c1.r_pa * 300.0 + c2.r_pa * 600.0))
                .abs()
                < 1e-9
        );
        let (s1, s2) = (rates::wrc_plus(&b1, &c1), rates::wrc_plus(&b2, &c2));
        assert!(
            a.wrc_plus > s1.min(s2) && a.wrc_plus < s1.max(s2),
            "{} {s1} {s2}",
            a.wrc_plus
        );
        assert!(
            (a.wrc_plus - rates::wrc_plus(&all, &c2)).abs() > 1.0
                && (a.ops_plus - rates::ops_plus(&all, &c2)).abs() > 1.0
        );
        // A season row's are that season's.
        assert!(
            (rows[3].adjusted.ops_plus - rates::ops_plus(&b1, &c1)).abs() < 1e-9
                && (rows[3].adjusted.wrc_plus - s1).abs() < 1e-9
                && (rows[3].adjusted.woba - rates::woba(&b1, &c1)).abs() < 1e-12
        );
        // His wins add season by season (as before).
        assert!((career.war.war - (rows[3].war.war + page.rows[4].war.war)).abs() < 1e-9);

        // A pitcher: FIP with each season's constant by his outs, ERA+ against each season's
        // league ERA by his outs.
        let page = l.stat_player(q);
        let (p1, p2, career) = (one.player_pit(q), two.player_pit(q), &page.career[0]);
        let mut all = p1;
        all.add(&p2);
        let a = career.adjusted;
        assert!(
            (a.fip
                - (rates::fip_core(&all) / 300.0 + (c1.fip_c * 300.0 + c2.fip_c * 600.0) / 900.0))
                .abs()
                < 1e-9
        );
        assert!(
            (a.era_plus - 100.0 * ((c1.era * 300.0 + c2.era * 600.0) / 900.0) / rates::era(&all))
                .abs()
                < 1e-9
        );
        assert!(
            (a.fip - rates::fip(&all, &c2)).abs() > 0.05
                && (a.era_plus - rates::era_plus(&all, &c2)).abs() > 1.0
        );
        // Runs-saved form: his FIP runs are the sum of his seasons'.
        assert!(((c1.era - rates::fip(&p1, &c1)) / 27.0 * 300.0 - rates::fip_runs_saved(&p1, &c1)).abs() < 1e-9);

        // A player who has left the league keeps his page: his age is shown when his birth
        // year is recorded on his alumnus entry, and omitted (`None`) when it is not.
        let page = l.stat_player(gone);
        assert!(page.rows.len() == 1 && page.rows[0].age.is_none() && page.career[0].age.is_none());
        l.alumni.insert(
            gone,
            crate::honors::Alumnus {
                name: "Former Star".to_string(),
                role: Role::SS,
                last_season: 1,
                birth_year: None,
            },
        );
        let unknown_age = l.stat_player(gone);
        assert!(
            unknown_age.rows.len() == 1
                && unknown_age.rows[0].age.is_none()
                && unknown_age.career[0].age.is_none()
        );
        l.alumni.insert(
            gone,
            crate::honors::Alumnus {
                name: "Former Star".to_string(),
                role: Role::SS,
                last_season: 1,
                birth_year: Some(-24),
            },
        );
        let known_age = l.stat_player(gone);
        assert_eq!(
            (known_age.rows[0].age, known_age.career[0].age),
            (Some(25), Some(25))
        );
    }

    /// Closing a season: the winter's model is made from the season, the books go to the
    /// history and new ones begin; an offseason with statistics gives the same league twice.
    #[test]
    fn an_offseason_reads_the_seasons_statistics() {
        let run = || {
            let mut l = League::new(8, 4, 6).unwrap();
            l.play_out(4).unwrap();
            let evidence = l.stat_model().evidence.unwrap();
            let books = l.book.now.clone();
            l.offseason(&crate::offseason::OffConfig::default()).unwrap();
            (l, evidence, books)
        };
        let (a, evidence, books) = run();
        assert!(!evidence.rows.is_empty());
        assert_eq!(a.season, 2);
        assert_eq!(a.book.past.len(), 1);
        assert_eq!(a.book.past[0].season, 1);
        assert_eq!(a.book.past[0].books, books.clone().map(|b| b.without_splits()));
        assert!(books[Level::Post as usize].games > 0 && a.book.now.iter().all(|b| b.games == 0) && a.book.dirty.is_empty());
        let (b, _, _) = run();
        assert_eq!(a.digest(), b.digest());
        assert!(a.book == b.book);
    }

    /// Multi-offseason regression record (spec §11 item 13): playing several seasons and
    /// offseasons on a fixed seed repeats rosters, payrolls, dead money, free agents and
    /// digests exactly; a different seed differs; and clearing the stats book before each
    /// offseason changes roster or payroll decisions while keeping fog and games identical.
    #[test]
    fn multi_offseason_stats_repeatability_and_sensitivity() {
        #[derive(Debug, PartialEq, Eq)]
        struct OffseasonSnap {
            season: i32,
            clubs: Vec<Vec<PlayerId>>,
            free_agents: Vec<PlayerId>,
            payrolls: Vec<crate::money::Money>,
            dead: Vec<((TeamId, i32), crate::money::Money)>,
            alumni: usize,
            digest: blake3::Hash,
        }
        let snap = |l: &League| OffseasonSnap {
            season: l.season,
            clubs: l.clubs.clone(),
            free_agents: l.free_agents.clone(),
            payrolls: (0..l.clubs.len())
                .map(|t| l.books.payroll(t as TeamId, &l.clubs[t], l.season))
                .collect(),
            dead: l.books.dead.iter().map(|(&k, &v)| (k, v)).collect(),
            alumni: l.alumni.len(),
            digest: l.digest(),
        };
        let cfg = crate::offseason::OffConfig::default();
        let run_three = |seed: u64| {
            let mut l = League::new(seed, 2, 1).unwrap();
            let mut after_s1 = None;
            let mut snaps = Vec::new();
            for i in 0..3 {
                l.play_out(1).unwrap();
                assert!(!l.stat_evidence(&EvidenceConfig::default()).is_empty());
                if i == 0 {
                    after_s1 = Some(l.clone());
                }
                l.offseason(&cfg).unwrap();
                snaps.push(snap(&l));
            }
            // Every retired player produced by the offseason carries his birth year and age.
            assert!(
                !l.alumni.is_empty(),
                "expected at least one retiree over three offseasons"
            );
            for (&id, a) in &l.alumni {
                assert!(a.birth_year.is_some(), "alumnus {id} missing birth year");
                let page = l.stat_player(id);
                for row in &page.rows {
                    assert_eq!(
                        row.age,
                        a.age(row.season),
                        "alumnus {id} season {}",
                        row.season
                    );
                }
            }
            (snaps, after_s1.unwrap())
        };
        let ((a, after_s1), (b, _), other) = std::thread::scope(|s| {
            let h1 = s.spawn(|| run_three(14));
            let h2 = s.spawn(|| run_three(14));
            let h3 = s.spawn(|| {
                let mut l = League::new(15, 2, 1).unwrap();
                l.play_out(1).unwrap();
                l.offseason(&cfg).unwrap();
                snap(&l)
            });
            (h1.join().unwrap(), h2.join().unwrap(), h3.join().unwrap())
        });
        assert_eq!(a, b);
        assert_ne!(a[0], other);
        // The same roster and payroll decisions, whatever the seasons' statistics were.
        let same = |got: &OffseasonSnap, expected: &OffseasonSnap| {
            got.clubs == expected.clubs
                && got.payrolls == expected.payrolls
                && got.dead == expected.dead
                && got.free_agents == expected.free_agents
        };
        let mut no_stats = after_s1;
        let mut changed = false;
        for (i, expected) in a.iter().enumerate() {
            if i > 0 {
                no_stats.play_out(1).unwrap();
            }
            no_stats.book = StatBook::default();
            no_stats.offseason(&cfg).unwrap();
            if !same(&snap(&no_stats), expected) {
                changed = true;
                break;
            }
        }
        // Two clubs and a one-round season give little evidence, so all three winters can come
        // out the same without it. Then look at the first winter of leagues with more clubs
        // and games, until one differs.
        for seed in 14..20 {
            if changed {
                break;
            }
            let mut with = League::new(seed, 6, 2).unwrap();
            with.play_out(1).unwrap();
            let mut without = with.clone();
            without.book = StatBook::default();
            with.offseason(&cfg).unwrap();
            without.offseason(&cfg).unwrap();
            changed = !same(&snap(&without), &snap(&with));
        }
        assert!(
            changed,
            "clearing stats before each offseason should alter at least one roster or payroll decision"
        );
    }
}
