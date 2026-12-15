//! Player names (league-spec §4.1 step 9). The league uses the game's four name pools
//! (data-formats §2.4): a full name is a chance pairing of two common names from one pool.
//!
//! A name is unique among the **live** players (every pro, free agent and current draft
//! class) when it is drawn; a retired player's name can come back, as in real baseball. The
//! pools hold about 5,200 pairings for about 1,800 live players.

use crate::player::PlayerId;
use crate::stream::{index, rng};
use bb_game::roster::{NAME_POOLS, NameOrigin, NamePool};
use bb_math::Purpose;
use std::collections::BTreeSet;

/// The full names in use.
pub type NameSet = BTreeSet<(&'static str, &'static str)>;

pub fn pool(origin: NameOrigin) -> &'static NamePool {
    NAME_POOLS.iter().find(|p| p.origin == origin).expect("every origin has a pool")
}

/// How many attempts before a taken name is accepted anyway (never reached at league sizes;
/// it keeps a tiny test pool from looping).
const MAX_ATTEMPTS: u32 = 500;

/// The name of player `id`: stream `PlayerIdentity`, facet 0, draw = the attempt number; two
/// draws in order (given, family). An attempt whose full name is in `taken` is rejected. The
/// name is added to `taken`.
pub fn draw_name(stream: u64, id: PlayerId, origin: NameOrigin, taken: &mut NameSet) -> (&'static str, &'static str) {
    let p = pool(origin);
    let mut last = (p.given[0], p.family[0]);
    for attempt in 0..MAX_ATTEMPTS {
        let mut r = rng(stream, Purpose::PlayerIdentity, id, 0, attempt);
        let given = p.given[index(&mut r, p.given.len())];
        let family = p.family[index(&mut r, p.family.len())];
        last = (given, family);
        if taken.insert(last) {
            return last;
        }
    }
    last
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_unique_while_live_and_repeatable() {
        let mut taken = NameSet::new();
        let a: Vec<_> = (1..=1800u32).map(|id| draw_name(9, id, if id % 3 == 0 { NameOrigin::Spanish } else { NameOrigin::English }, &mut taken)).collect();
        assert_eq!(taken.len(), 1800);
        let mut taken2 = NameSet::new();
        let b: Vec<_> = (1..=1800u32).map(|id| draw_name(9, id, if id % 3 == 0 { NameOrigin::Spanish } else { NameOrigin::English }, &mut taken2)).collect();
        assert_eq!(a, b);
        // A freed name can be drawn again.
        let first = a[0];
        taken.remove(&first);
        assert!(taken.insert(first));
    }

    /// The pools cover the live population by origin with room to spare (§4.1 step 9).
    #[test]
    fn the_pools_are_large_enough() {
        let live = 1_800.0;
        for p in NAME_POOLS.iter() {
            let pairs = (p.given.len() * p.family.len()) as f64;
            assert!(pairs > 2.0 * live * p.weight, "{:?}: {pairs} pairings for {} players", p.origin, live * p.weight);
        }
    }
}
