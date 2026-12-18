use bb_game::roster::{NameOrigin, NAME_POOLS};
use bb_league::generate::{generate, GenConfig};
use bb_league::names::NameSet;
use bb_league::nationality::{nationality, origin_from_byte, Nationality};
use std::collections::BTreeMap;

fn class(stream: u64, n: u32) -> Vec<bb_league::player::Player> {
    let cfg = GenConfig::default();
    let mut taken = NameSet::new();
    (1..=n).map(|id| generate(stream, id, 2027, &cfg, &mut taken).player).collect()
}

#[test]
fn nationality_shares_sum_to_the_pool_weights() {
    for p in NAME_POOLS.iter() {
        let s: f64 = Nationality::ALL.iter().filter(|n| n.origin() == p.origin).map(|n| n.share()).sum();
        assert!((s - p.weight).abs() < 1e-9, "{:?}: {s} vs {}", p.origin, p.weight);
    }
}

#[test]
fn nationality_is_repeatable_and_depends_on_the_seed() {
    for origin in [NameOrigin::Spanish, NameOrigin::English] {
        let countries = |seed| (1..=500).map(|id| nationality(seed, id, origin)).collect::<Vec<_>>();
        let first = countries(11);
        assert_eq!(first, countries(11), "{origin:?}");
        assert_ne!(first, countries(12), "{origin:?}");
    }
}

#[test]
fn nationality_is_independent_of_call_order() {
    for origin in [NameOrigin::Spanish, NameOrigin::English] {
        let country = |id| (id, nationality(11, id, origin));
        let forward: BTreeMap<_, _> = (1..=500).map(country).collect();
        let reverse: BTreeMap<_, _> = (1..=500).rev().map(country).collect();
        assert_eq!(forward, reverse, "{origin:?}");
    }
}

#[test]
fn every_name_belongs_to_the_pool_of_his_nationality() {
    for p in class(5, 1500) {
        let nat = nationality(5, p.id, p.origin);
        assert_eq!(nat.origin(), p.origin);
        let pool = NAME_POOLS.iter().find(|q| q.origin == nat.origin()).unwrap();
        assert!(pool.given.contains(&p.given) && pool.family.contains(&p.family));
    }
}

#[test]
fn the_mix_over_thousands_of_players_is_close_to_the_shares() {
    let mut count: BTreeMap<Nationality, u32> = BTreeMap::new();
    let mut total = 0.0;
    for stream in [1u64, 2, 3] {
        for p in class(stream, 2000) {
            *count.entry(nationality(stream, p.id, p.origin)).or_default() += 1;
            total += 1.0;
        }
    }
    for n in Nationality::ALL {
        let share = *count.get(&n).unwrap_or(&0) as f64 / total;
        assert!((share - n.share()).abs() < 0.015, "{}: {share:.3} vs {}", n.name(), n.share());
    }
}

#[test]
fn old_origin_values_decode_and_an_unknown_one_does_not_panic() {
    assert_eq!(origin_from_byte(1), Some(NameOrigin::English));
    assert_eq!(origin_from_byte(2), Some(NameOrigin::Spanish));
    assert_eq!(origin_from_byte(3), Some(NameOrigin::Japanese));
    assert_eq!(origin_from_byte(4), Some(NameOrigin::Korean));
    for b in [0u8, 5, 6, 200, 255] {
        assert_eq!(origin_from_byte(b), None);
    }
}
