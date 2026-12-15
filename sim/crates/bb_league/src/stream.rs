//! League random streams (league-spec §4.6, data-formats §2.3).
//!
//! The league reuses the game's Philox generator and key layout. In a league stream the key's
//! `play_index` is the **subject** (a PlayerId, TeamId, season or virtual year), `agent_id` a
//! **facet** (an attribute index, a TeamId, 0xFFFF for the public view, a round) and
//! `sub_index` the **draw number**. Every draw is a pure function of its key, so no RNG state
//! is ever saved, and a draw added in one place never moves another.

use bb_math::rng::derive;
use bb_math::{KeyedRng, Purpose, RngKey};

/// The child number of the league's stream seed: "LEAG".
pub const LEAGUE_STREAM_TAG: u64 = 0x4C45_4147;

/// The seeds of one league, all derived from the league seed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Seeds {
    pub league_seed: u64,
}

impl Seeds {
    pub fn new(league_seed: u64) -> Self {
        Self { league_seed }
    }

    /// The seed of every league stream (creation, scouting error, schedule, ties).
    pub fn stream(&self) -> u64 {
        derive(self.league_seed, LEAGUE_STREAM_TAG)
    }

    /// `season_seed = derive(league_seed, season)` (PLAN §4.2).
    pub fn season(&self, season: u32) -> u64 {
        derive(self.league_seed, season as u64)
    }

    /// `game_seed = derive(season_seed, game_id)` (PLAN §4.2).
    pub fn game(&self, season: u32, game_id: u32) -> u64 {
        derive(self.season(season), game_id as u64)
    }
}

/// The stream of one league draw.
pub fn rng(stream_seed: u64, purpose: Purpose, subject: u32, facet: u16, draw: u32) -> KeyedRng {
    debug_assert!((256..512).contains(&(purpose as u16)), "a league stream uses a league purpose");
    KeyedRng::new(RngKey { game_seed: stream_seed, play_index: subject, agent_id: facet, purpose, sub_index: draw })
}

/// A draw of an index below `n`: `floor(u · n)` (data-formats §2.4).
pub fn index(rng: &mut KeyedRng, n: usize) -> usize {
    ((rng.uniform() * n as f64) as usize).min(n - 1)
}

/// A draw from a list of weights (they need not sum to 1): the index picked.
pub fn weighted(rng: &mut KeyedRng, weights: &[f64]) -> usize {
    let total: f64 = weights.iter().sum();
    let mut u = rng.uniform() * total;
    for (i, w) in weights.iter().enumerate() {
        if u < *w {
            return i;
        }
        u -= *w;
    }
    weights.len() - 1
}

/// A Fisher–Yates shuffle (the form of data-formats §2.4 step 3).
pub fn shuffle<T>(rng: &mut KeyedRng, v: &mut [T]) {
    for i in (1..v.len()).rev() {
        v.swap(i, index(rng, i + 1));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_seeds_differ_and_repeat() {
        let s = Seeds::new(2026);
        assert_eq!(s.stream(), Seeds::new(2026).stream());
        assert_ne!(s.stream(), s.season(1));
        assert_ne!(s.season(1), s.season(2));
        assert_ne!(s.game(1, 100_001), s.game(1, 100_002));
        assert_ne!(s.game(1, 100_001), s.game(2, 100_001));
        assert_ne!(Seeds::new(2027).stream(), s.stream());
    }

    #[test]
    fn weighted_follows_the_weights() {
        let mut r = rng(1, Purpose::Bootstrap, 0, 0, 0);
        let mut n = [0u32; 3];
        for _ in 0..30_000 {
            n[weighted(&mut r, &[1.0, 2.0, 7.0])] += 1;
        }
        assert!((n[0] as f64 / 30_000.0 - 0.1).abs() < 0.01 && (n[2] as f64 / 30_000.0 - 0.7).abs() < 0.01, "{n:?}");
        let mut v: Vec<u32> = (0..10).collect();
        shuffle(&mut r, &mut v);
        let mut s = v.clone();
        s.sort();
        assert_eq!(s, (0..10).collect::<Vec<_>>());
    }
}
