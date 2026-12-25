//! The farm league (league-spec §3.2, L12; build step B4): one farm club for each club, made
//! of the players who are not on its active roster. Farm games are full games through the
//! same `bb_game` call (D3), played on the league days of the big-league season.
//!
//! # The schedule
//!
//! Each farm club plays `series` three-game series (20 at full size: 60 games), against
//! different clubs while there are enough clubs.
//!
//! - *Who.* The circle method splits `n` clubs into `n − 1` rounds in which every pair meets
//!   once. A seeded order (`ScheduleBuild`, with the season) picks the rounds to play.
//! - *Where.* Every club has an even number of series, so the graph of series has an Euler
//!   tour in each connected part. Each series is played at the club the tour leaves: every
//!   club is at home for half its series. Odd seasons are reversed.
//! - *When.* Farm round `r` starts on league day `floor(r × days / series) + 1` and lasts
//!   three days.
//!
//! A farm game's number in its season starts at [`FARM_N`] (league-spec §4.5), so one id names
//! one game of the season at either level and the two levels' game seeds differ.

use crate::bootstrap::Person;
use crate::lineup::{ACTIVE, Lineup, auto_lineup_seen};
use crate::moves::Move;
use crate::player::{PlayerId, TeamId};
pub use crate::schedule::is_farm;
use crate::schedule::{FARM_N, FARM_N_MAX, Schedule, ScheduleError, ScheduledGame, Series, game_id};
use crate::scout::Lens;
use crate::season::{ClubRecord, GameRecord, League, Stats};
use crate::stream::{Seeds, rng, shuffle};
use crate::value::ValueModel;
use bb_math::Purpose;
use std::collections::BTreeMap;

/// Farm series a club plays at full size (league-spec §3.2 item 2) [E].
pub const FARM_SERIES: u16 = 20;
pub const FARM_SERIES_GAMES: u8 = 3;

/// The farm series a club plays in a season of `league_days`: 20, or as many (an even
/// number) as fit in a short test season.
pub fn farm_series_for(league_days: u16) -> u16 {
    FARM_SERIES.min((league_days / FARM_SERIES_GAMES as u16) & !1)
}

/// Each series `(a, b)` gets a direction so that every club leaves as many series as it
/// enters (every club has an even number of series). `true`: from `a` to `b`.
fn orient(n: usize, edges: &[(usize, usize)]) -> Vec<bool> {
    let mut adj: Vec<Vec<(usize, usize)>> = vec![Vec::new(); n];
    for (e, (a, b)) in edges.iter().enumerate() {
        adj[*a].push((*b, e));
        adj[*b].push((*a, e));
    }
    let mut used = vec![false; edges.len()];
    let mut next = vec![0usize; n];
    let mut forward = vec![false; edges.len()];
    for start in 0..n {
        // Walk closed trails from `start` until it has no series left. With even degrees a
        // trail can stop only where it began, so every club on it is left as often as entered.
        let mut v = start;
        loop {
            while next[v] < adj[v].len() && used[adj[v][next[v]].1] {
                next[v] += 1;
            }
            let Some(&(w, e)) = adj[v].get(next[v]) else { break };
            used[e] = true;
            forward[e] = edges[e].0 == v;
            v = w;
        }
    }
    forward
}

/// The farm schedule of `season`: `series_each` three-game series for each of `teams` clubs
/// inside `league_days`. The same league seed, season and sizes give the same schedule.
pub fn farm_season(teams: u16, series_each: u16, league_days: u16, seeds: &Seeds, season: i32) -> Result<Schedule, ScheduleError> {
    if teams < 2 || !teams.is_multiple_of(2) {
        return Err(ScheduleError::OddTeams);
    }
    let n = teams as usize;
    let k = (series_each & !1) as usize;
    let mut r = rng(seeds.stream(), Purpose::ScheduleBuild, season as u32, 2, 0);
    let mut label: Vec<usize> = (0..n).collect();
    shuffle(&mut r, &mut label);
    let mut turns: Vec<usize> = (0..n - 1).collect();
    shuffle(&mut r, &mut turns);
    // The pairs of each round played (the circle method: place n − 1 stays).
    let mut edges = Vec::with_capacity(k * n / 2);
    for round in 0..k {
        let turn = turns[round % (n - 1)];
        let at = |p: usize| if p == n - 1 { label[n - 1] } else { label[(p + turn) % (n - 1)] };
        for p in 0..n / 2 {
            edges.push((at(p), at(n - 1 - p)));
        }
    }
    let forward = orient(n, &edges);
    let flip = season.rem_euclid(2) == 1;
    let series: Vec<Series> = edges
        .iter()
        .zip(&forward)
        .enumerate()
        .map(|(i, ((a, b), f))| {
            let round = i / (n / 2);
            let (home, away) = if *f != flip { (*a, *b) } else { (*b, *a) };
            Series { round: round as u16, home: home as TeamId, away: away as TeamId, games: FARM_SERIES_GAMES, first_day: (round * league_days as usize / k.max(1)) as u16 + 1 }
        })
        .collect();
    let mut games: Vec<ScheduledGame> = series.iter().enumerate().flat_map(|(i, s)| (0..s.games as u16).map(move |g| ScheduledGame { game_id: 0, day: s.first_day + g, home: s.home, away: s.away, series: i as u32 })).collect();
    games.sort_by_key(|g| (g.day, g.home));
    for (i, g) in games.iter_mut().enumerate() {
        g.game_id = game_id(season, FARM_N + i as u32);
    }
    if games.len() as u32 > FARM_N_MAX - FARM_N + 1 {
        return Err(ScheduleError::TooManyGames { games: games.len() as u32, most: FARM_N_MAX - FARM_N + 1 });
    }
    let s = Schedule { season, teams, days: league_days, rounds: k as u16, attempt: 0, series, games };
    match validate_farm(&s, teams, k as u16, league_days) {
        Ok(()) => Ok(s),
        Err(_) => Err(ScheduleError::NoneFound),
    }
}

/// The farm schedule's rules (league-spec §3.2 item 3): three games a series and
/// `series_each` series a club, half of them at home; different opponents while the league
/// has enough clubs; every round a perfect matching; one game a club a day; every game
/// inside the season.
pub fn validate_farm(s: &Schedule, teams: u16, series_each: u16, league_days: u16) -> Result<(), Vec<String>> {
    let n = teams as usize;
    let mut f = Vec::new();
    let (mut count, mut home) = (vec![0u32; n], vec![0u32; n]);
    let mut opponents = vec![std::collections::BTreeSet::new(); n];
    let mut in_round = vec![vec![0u32; n]; s.rounds as usize];
    for (i, x) in s.series.iter().enumerate() {
        let (h, a) = (x.home as usize, x.away as usize);
        if h >= n || a >= n || h == a || x.round >= s.rounds {
            f.push(format!("farm series {i}: clubs {} and {}, round {}", x.home, x.away, x.round));
            continue;
        }
        if x.games != FARM_SERIES_GAMES {
            f.push(format!("farm series {i} has {} games", x.games));
        }
        if x.first_day < 1 || x.first_day + x.games as u16 - 1 > league_days {
            f.push(format!("farm series {i} runs outside the season"));
        }
        for c in [h, a] {
            count[c] += 1;
            in_round[x.round as usize][c] += 1;
        }
        home[h] += 1;
        opponents[h].insert(a);
        opponents[a].insert(h);
    }
    for c in 0..n {
        if count[c] != series_each as u32 || home[c] * 2 != series_each as u32 {
            f.push(format!("farm club {c}: {} series, {} at home; want {series_each}, half at home", count[c], home[c]));
        }
        let want = (series_each as usize).min(n - 1);
        if opponents[c].len() != want {
            f.push(format!("farm club {c}: {} different opponents, want {want}", opponents[c].len()));
        }
    }
    for (r, clubs) in in_round.iter().enumerate() {
        if clubs.iter().any(|x| *x != 1) {
            f.push(format!("farm round {r} is not a perfect matching"));
        }
    }
    if s.days != league_days {
        f.push(format!("the farm season has {} days, the league's has {league_days}", s.days));
    }
    // The game list is the series, game by game: made again from the series and compared,
    // game for game (id, day, site, series). A game moved to a day past the season, to the
    // other park or to another series is found here.
    let mut want: Vec<ScheduledGame> = s.series.iter().enumerate().flat_map(|(i, x)| (0..x.games as u16).map(move |k| ScheduledGame { game_id: 0, day: x.first_day + k, home: x.home, away: x.away, series: i as u32 })).collect();
    want.sort_by_key(|g| (g.day, g.home));
    for (i, g) in want.iter_mut().enumerate() {
        g.game_id = game_id(s.season, FARM_N + i as u32);
    }
    if s.games.len() != want.len() {
        f.push(format!("{} farm games for {} series ({} games)", s.games.len(), s.series.len(), want.len()));
    }
    for (i, g) in s.games.iter().enumerate() {
        if !is_farm(g.game_id) {
            f.push(format!("farm game id {}", g.game_id));
        }
        if g.day < 1 || g.day > league_days {
            f.push(format!("farm game {} is on day {}, outside the season", g.game_id, g.day));
        }
        if want.get(i).is_some_and(|w| w != g) {
            f.push(format!("farm game {} is not the game its series gives (day {}, club {} at club {})", g.game_id, g.day, g.away, g.home));
        }
    }
    let mut by_day = std::collections::BTreeSet::new();
    let (mut played, mut hosted) = (vec![0u32; n], vec![0u32; n]);
    for g in s.games.iter().filter(|g| (g.home as usize) < n && (g.away as usize) < n) {
        for c in [g.home, g.away] {
            played[c as usize] += 1;
            if !by_day.insert((g.day, c)) {
                f.push(format!("farm club {c} plays twice on day {}", g.day));
            }
        }
        hosted[g.home as usize] += 1;
    }
    let each = series_each as u32 * FARM_SERIES_GAMES as u32;
    for c in 0..n {
        if played[c] != each || hosted[c] * 2 != each {
            f.push(format!("farm club {c}: {} games, {} at home; want {each}, half at home", played[c], hosted[c]));
        }
    }
    if f.is_empty() { Ok(()) } else { Err(f) }
}

/// The farm league's season: its schedule, each farm club's lineup, and its books.
#[derive(Clone, Debug, PartialEq)]
pub struct Farm {
    pub schedule: Schedule,
    /// Each farm club's lineup and rotation (the players not on the active roster).
    pub lineups: Vec<Lineup>,
    /// How many games each farm club has started.
    pub turn: Vec<u32>,
    pub games: Vec<GameRecord>,
    pub records: Vec<ClubRecord>,
    pub stats: Stats,
}

/// Each farm club's automatic lineup as its parent club's scouts see its players. With the
/// fog off this matches [`farm_lineups`] identically.
/// `Err`: this club's farm cannot field a side and a rotation (a farm club has at least eight
/// hitters and eight pitchers, league-spec §3.1 item 2).
pub fn farm_lineups_seen(
    lens: &Lens,
    clubs: &[Vec<PlayerId>],
    active: &[Vec<PlayerId>],
    model: &ValueModel,
) -> Result<Vec<Lineup>, TeamId> {
    clubs
        .iter()
        .zip(active)
        .enumerate()
        .map(|(t, (club, on))| {
            let farm: Vec<PlayerId> = club.iter().copied().filter(|id| !on.contains(id)).collect();
            auto_lineup_seen(lens, t as TeamId, &farm, model).ok_or(t as TeamId)
        })
        .collect()
}

/// Each farm club's automatic lineup from its players' truth (tests and labs).
/// `Err`: this club's farm cannot field a side and a rotation (a farm club has at least eight
/// hitters and eight pitchers, league-spec §3.1 item 2).
pub fn farm_lineups(
    people: &BTreeMap<PlayerId, Person>,
    clubs: &[Vec<PlayerId>],
    active: &[Vec<PlayerId>],
    model: &ValueModel,
) -> Result<Vec<Lineup>, TeamId> {
    farm_lineups_seen(&Lens::truth(people, 0), clubs, active, model)
}

impl Farm {
    /// The farm league of a season about to start, with each farm club's lineup
    /// ([`farm_lineups`]).
    pub fn new(seeds: &Seeds, season: i32, league_days: u16, lineups: Vec<Lineup>) -> Result<Farm, ScheduleError> {
        let n = lineups.len();
        let schedule = farm_season(n as u16, farm_series_for(league_days), league_days, seeds, season)?;
        Ok(Farm { schedule, lineups, turn: vec![0; n], games: Vec::new(), records: vec![ClubRecord::default(); n], stats: Stats::default() })
    }
}

/// A player sent down may not come back for this many league days (league-spec §3.1 item 3) [E].
pub const RECALL_DAYS: u16 = 10;
/// The fewest and the most pitchers, and hitters, on an active roster, and the fewest of each
/// on a farm club (league-spec §3.1 item 2).
pub const ACTIVE_KIND: (usize, usize) = (11, 15);
pub const FARM_KIND_MIN: usize = 8;

/// Why a move between the active roster and the farm is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoveError {
    NoSuchClub,
    /// The player to call up is not on this club's farm.
    NotOnFarm,
    /// The player to send down is not on this club's active roster.
    NotActive,
    /// The season and the playoffs are over: the rosters are the offseason's to change.
    SeasonOver,
    /// He was sent down less than ten league days ago; he may come back on `day`.
    TooSoon { day: u16 },
    /// The active roster would not have 11 to 15 pitchers and 11 to 15 hitters.
    ActiveShape,
    /// The farm club would have fewer than eight pitchers or eight hitters.
    FarmShape,
}

impl League {
    /// Does this club have its shape at both levels (league-spec §3.1 items 1 and 2)? 26
    /// active players, 11 to 15 of them pitchers and 11 to 15 hitters, and a farm club with at
    /// least eight pitchers and eight hitters.
    pub fn levels_whole(&self, club: TeamId) -> bool {
        self.levels_fit(club, &self.active[club as usize])
    }

    /// The same if these were its active players.
    pub(crate) fn levels_fit(&self, club: TeamId, active: &[PlayerId]) -> bool {
        let pitcher = |id: &PlayerId| self.people[id].player.role.is_pitcher();
        let farm: Vec<PlayerId> = self.clubs[club as usize]
            .iter()
            .copied()
            .filter(|id| !active.contains(id))
            .collect();
        let (ap, fp) = (
            active.iter().filter(|id| pitcher(id)).count(),
            farm.iter().filter(|id| pitcher(id)).count(),
        );
        let in_band = |n: usize| (ACTIVE_KIND.0..=ACTIVE_KIND.1).contains(&n);
        active.len() == ACTIVE && in_band(ap) && in_band(active.len() - ap) && fp >= FARM_KIND_MIN && farm.len() - fp >= FARM_KIND_MIN
    }

    /// A club's players who are not on its active roster: its farm club.
    pub fn farm_players(&self, club: TeamId) -> Vec<PlayerId> {
        let on = &self.active[club as usize];
        self.clubs[club as usize].iter().copied().filter(|id| !on.contains(id)).collect()
    }

    /// Call `up` from the farm into the active place of `down`, who goes to the farm
    /// (league-spec §3.1 items 1 to 3): the active roster stays at 26, both levels keep their
    /// shape, and a player sent down stays down for ten league days. The move is free and
    /// takes effect for the next league day; both clubs' automatic lineups are made again.
    pub fn swap_levels(&mut self, club: TeamId, up: PlayerId, down: PlayerId) -> Result<(), MoveError> {
        let c = club as usize;
        if c >= self.clubs.len() {
            return Err(MoveError::NoSuchClub);
        }
        if self.season_over() {
            return Err(MoveError::SeasonOver);
        }
        if !self.active[c].contains(&down) {
            return Err(MoveError::NotActive);
        }
        if !self.clubs[c].contains(&up) || self.active[c].contains(&up) {
            return Err(MoveError::NotOnFarm);
        }
        let next_day = self.day + 1;
        if let Some(day) = self.return_day.get(&up).copied().filter(|d| *d > next_day) {
            return Err(MoveError::TooSoon { day });
        }
        let pitcher = |id: &PlayerId| self.people[id].player.role.is_pitcher();
        let mut active: Vec<PlayerId> = self.active[c].iter().copied().filter(|id| *id != down).chain([up]).collect();
        active.sort_unstable();
        let pitchers = active.iter().filter(|id| pitcher(id)).count();
        let in_band = |n: usize| (ACTIVE_KIND.0..=ACTIVE_KIND.1).contains(&n);
        if active.len() != ACTIVE || !in_band(pitchers) || !in_band(active.len() - pitchers) {
            return Err(MoveError::ActiveShape);
        }
        let farm: Vec<PlayerId> = self.clubs[c].iter().copied().filter(|id| !active.contains(id)).collect();
        let farm_pitchers = farm.iter().filter(|id| pitcher(id)).count();
        if farm_pitchers < FARM_KIND_MIN || farm.len() - farm_pitchers < FARM_KIND_MIN {
            return Err(MoveError::FarmShape);
        }
        let model = ValueModel::first();
        let (big, small) = {
            let lens = self.lens();
            let Some(big) = auto_lineup_seen(&lens, club, &active, &model) else {
                return Err(MoveError::ActiveShape);
            };
            let Some(small) = auto_lineup_seen(&lens, club, &farm, &model) else {
                return Err(MoveError::ActiveShape);
            };
            (big, small)
        };
        self.lineups[c] = big;
        self.farm.lineups[c] = small;
        self.rank_with_splits(std::iter::once(c), &model);
        self.active[c] = active;
        self.return_day.remove(&up);
        self.return_day.insert(down, next_day + RECALL_DAYS);
        self.moves.push(Move {
            day: self.next_day(),
            club,
            up,
            down,
        });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// League-spec §3.1 items 1 to 3: a call-up is a swap that keeps 26 active players, the
    /// shape of both levels and the ten-day rule; a refused move changes nothing.
    #[test]
    fn call_ups_keep_the_rules() {
        let mut l = League::new(4, 2, 3).unwrap();
        let pitcher = |l: &League, id: &PlayerId| l.people[id].player.role.is_pitcher();
        let farm = l.farm_players(0);
        assert_eq!((l.active[0].len(), farm.len()), (26, 20));
        let farm_hitters: Vec<PlayerId> = farm.iter().copied().filter(|id| !pitcher(&l, id)).collect();
        let active_hitters: Vec<PlayerId> = l.active[0].iter().copied().filter(|id| !pitcher(&l, id)).collect();
        let active_pitchers: Vec<PlayerId> = l.active[0].iter().copied().filter(|id| pitcher(&l, id)).collect();
        let (up, down) = (farm_hitters[0], l.lineups[0].order[8]);
        assert_eq!(l.swap_levels(0, up, down), Ok(()));
        assert_eq!(l.active[0].len(), 26);
        assert!(l.active[0].contains(&up) && !l.active[0].contains(&down));
        assert!(l.lineups[0].order.iter().chain(&l.lineups[0].rotation).all(|id| l.active[0].contains(id)));
        assert!(l.farm.lineups[0].order.iter().chain(&l.farm.lineups[0].rotation).all(|id| !l.active[0].contains(id)));
        assert!(!l.lineups[0].order.contains(&down));
        // He was sent down before day 1: he may come back on day 11.
        let other = *active_hitters.iter().find(|id| **id != down).unwrap();
        assert_eq!(l.swap_levels(0, down, other), Err(MoveError::TooSoon { day: 11 }));
        l.day = 9;
        assert_eq!(l.swap_levels(0, down, other), Err(MoveError::TooSoon { day: 11 }));
        l.day = 10;
        assert_eq!(l.swap_levels(0, down, other), Ok(()));
        assert_eq!(l.return_day.get(&other), Some(&21));
        assert_eq!(l.return_day.get(&down), None);
        // Refused moves.
        let before = (l.active.clone(), l.lineups.clone(), l.farm.lineups.clone(), l.return_day.clone());
        assert_eq!(l.swap_levels(9, up, down), Err(MoveError::NoSuchClub));
        assert_eq!(l.swap_levels(0, up, down), Err(MoveError::NotOnFarm));
        assert_eq!(l.swap_levels(0, farm_hitters[1], farm_hitters[2]), Err(MoveError::NotActive));
        assert_eq!(l.swap_levels(0, l.farm_players(1)[0], down), Err(MoveError::NotOnFarm));
        assert_eq!((l.active.clone(), l.lineups.clone(), l.farm.lineups.clone(), l.return_day.clone()), before);
        // The shape: hitters for pitchers until a level would break its shape.
        let mut moved = 0;
        let last = loop {
            match l.swap_levels(0, farm_hitters[1 + moved], active_pitchers[moved]) {
                Ok(()) => moved += 1,
                Err(e) => break e,
            }
        };
        assert!(matches!(last, MoveError::ActiveShape | MoveError::FarmShape), "{last:?}");
        assert!(moved <= 2);
        let pitchers = l.active[0].iter().filter(|id| pitcher(&l, id)).count();
        assert!((ACTIVE_KIND.0..=ACTIVE_KIND.1).contains(&pitchers) && l.active[0].len() == 26);
    }

    /// League-spec §3.2 item 3: the full-size farm schedule passes its validator for 20
    /// seeds and two seasons, a seed gives one schedule, and small leagues work.
    #[test]
    fn farm_schedules_are_valid_and_repeat() {
        let mut digests = std::collections::BTreeSet::new();
        for seed in 0..20u64 {
            for season in 1..=2 {
                let s = farm_season(30, FARM_SERIES, 185, &Seeds::new(seed), season).unwrap_or_else(|e| panic!("seed {seed}: {e:?}"));
                assert_eq!(validate_farm(&s, 30, 20, 185), Ok(()));
                assert_eq!(s.games.len(), 900);
                assert_eq!(s.games.iter().filter(|g| g.home == 7).count(), 30);
                assert_eq!(s.games.iter().filter(|g| g.home == 7 || g.away == 7).count(), 60);
                assert!(s.games.iter().all(|g| g.day >= 1 && g.day <= 185));
                assert_eq!(s, farm_season(30, FARM_SERIES, 185, &Seeds::new(seed), season).unwrap());
                digests.insert(*s.digest().as_bytes());
            }
        }
        assert_eq!(digests.len(), 40);
        // Small leagues: the series that fit; two clubs meet again and again.
        assert_eq!(farm_series_for(185), 20);
        assert_eq!(farm_series_for(23), 6);
        assert_eq!(farm_series_for(7), 2);
        assert_eq!(farm_series_for(2), 0);
        for (teams, days) in [(2u16, 7u16), (4, 7), (8, 23), (4, 40)] {
            let k = farm_series_for(days);
            let s = farm_season(teams, k, days, &Seeds::new(3), 1).unwrap();
            assert_eq!(validate_farm(&s, teams, k, days), Ok(()));
            assert_eq!(s.games.len(), teams as usize * k as usize * 3 / 2);
        }
        assert_eq!(farm_season(4, 0, 2, &Seeds::new(3), 1).unwrap().games.len(), 0);
    }

    /// GitHub issue 8, item 7: the validator compares every game with its series and the
    /// season's days. A game moved past the last day, to the other park or to another day,
    /// a game left out and a wrong id are all refused.
    #[test]
    fn the_farm_validator_refuses_a_game_that_does_not_fit_its_series() {
        let good = farm_season(30, FARM_SERIES, 185, &Seeds::new(1), 1).unwrap();
        assert_eq!(validate_farm(&good, 30, 20, 185), Ok(()));
        let refused = |change: &dyn Fn(&mut Schedule)| {
            let mut s = good.clone();
            change(&mut s);
            validate_farm(&s, 30, 20, 185).expect_err("a changed farm schedule passed")
        };
        // The reviewer's case: the last game of the season moved to day 186.
        let last = good.games.len() - 1;
        assert!(good.games[last].day <= 185);
        let f = refused(&|s| s.games[last].day = 186);
        assert!(f.iter().any(|x| x.contains("outside the season")) && f.iter().any(|x| x.contains("not the game its series gives")), "{f:?}");
        // The other park; another day inside the season; a game gone; a big-league id.
        assert!(refused(&|s| { let g = &mut s.games[10]; (g.home, g.away) = (g.away, g.home); }).iter().any(|x| x.contains("not the game its series gives")));
        assert!(refused(&|s| s.games[10].day += 40).iter().any(|x| x.contains("not the game its series gives")));
        assert!(!refused(&|s| { s.games.pop(); }).is_empty());
        assert!(refused(&|s| s.games[0].game_id = 100_001).iter().any(|x| x.contains("farm game id")));
        // A series that ends after the season, and a season of another length.
        assert!(refused(&|s| s.series[0].first_day = 184).iter().any(|x| x.contains("outside the season")));
        assert!(validate_farm(&good, 30, 20, 180).is_err());
    }
}
