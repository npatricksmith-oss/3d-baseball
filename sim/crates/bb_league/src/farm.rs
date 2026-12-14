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
//! Farm game ids start at [`FARM_GAME_ID_BASE`], so one id names one game of the season at
//! either level and the two levels' game seeds differ.

use crate::lineup::Lineup;
use crate::player::TeamId;
use crate::schedule::{Schedule, ScheduleError, ScheduledGame, Series};
use crate::season::{ClubRecord, GameRecord, Stats};
use crate::stream::{Seeds, rng, shuffle};
use bb_math::Purpose;

/// Farm game ids (and farm series ids in a save) start here. A season has far fewer
/// big-league games, playoffs counted.
pub const FARM_GAME_ID_BASE: u32 = 100_000;
/// Farm series a club plays at full size (league-spec §3.2 item 2) [E].
pub const FARM_SERIES: u16 = 20;
pub const FARM_SERIES_GAMES: u8 = 3;

/// Is this the id of a farm game?
pub fn is_farm(game_id: u32) -> bool {
    game_id >= FARM_GAME_ID_BASE
}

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
    if teams < 2 || teams % 2 != 0 {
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
        g.game_id = FARM_GAME_ID_BASE + i as u32 + 1;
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
    let mut by_day = std::collections::BTreeSet::new();
    let mut ids = std::collections::BTreeSet::new();
    for g in &s.games {
        if !is_farm(g.game_id) || !ids.insert(g.game_id) {
            f.push(format!("farm game id {}", g.game_id));
        }
        for c in [g.home, g.away] {
            if !by_day.insert((g.day, c)) {
                f.push(format!("farm club {c} plays twice on day {}", g.day));
            }
        }
    }
    if s.games.len() != s.series.len() * FARM_SERIES_GAMES as usize {
        f.push(format!("{} farm games for {} series", s.games.len(), s.series.len()));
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

#[cfg(test)]
mod tests {
    use super::*;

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
}
