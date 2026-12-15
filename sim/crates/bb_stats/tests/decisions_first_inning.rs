//! The decisions of a game (and, on the same games, inherited runners) the away team leads from the top of the first inning and wins.
//! The away starter first throws in the bottom of the first, after the lead was taken, so the
//! lead must be recorded against the side's starter before he has a line.

use bb_game::game::simulate_game;
use bb_stats::box_score;
use bb_stats::game::game_book;

/// Seeds whose away team was ahead after the top of the first and after every half-inning
/// that followed, and won.
fn away_led_throughout(log: &[u8]) -> bool {
    let b = box_score(log).unwrap();
    let (mut away, mut home) = (0u32, 0u32);
    for (i, a) in b.linescore[0].iter().enumerate() {
        away += a;
        if i > 0 && home >= away {
            return false;
        }
        home += b.linescore[1].get(i).copied().unwrap_or(0);
        if home >= away && i + 1 < b.linescore[0].len() {
            return false;
        }
    }
    away > home && away > 0 && b.linescore[0][0] > 0
}

/// Logs of `count` games from seed `first`, simulated four at a time.
fn games(first: u64, count: u64) -> Vec<(u64, Vec<u8>)> {
    std::thread::scope(|s| {
        let hs: Vec<_> = (0..4u64).map(|k| s.spawn(move || (0..count).filter(|i| i % 4 == k).map(|i| (first + i, simulate_game(first + i).log)).collect::<Vec<_>>())).collect();
        hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
    })
}

#[test]
fn a_lead_taken_in_the_top_of_the_first_and_kept_is_a_win_and_a_loss() {
    let mut found = 0;
    for (seed, log) in games(4000, 100) {
        // Inherited runners who scored are runners who were on when the pitcher came in.
        for side in box_score(&log).unwrap().pitching {
            assert!(side.iter().all(|l| l.inherited_scored <= l.inherited), "seed {seed}");
        }
        if !away_led_throughout(&log) {
            continue;
        }
        found += 1;
        let b = box_score(&log).unwrap();
        let decisions = |side: usize, d: char| b.pitching[side].iter().filter(|l| l.decision == d).count();
        assert_eq!((decisions(0, 'W'), decisions(1, 'L')), (1, 1), "seed {seed}: the away winners' W and the home losers' L");
        assert_eq!((decisions(0, 'L'), decisions(1, 'W')), (0, 0), "seed {seed}");
        // The statistics engine gives the same two.
        let g = game_book(&log).unwrap();
        assert_eq!((g.sides[0].pitching_total().w, g.sides[1].pitching_total().l), (1, 1), "seed {seed}");
        assert_eq!((g.sides[0].pitching_total().l, g.sides[1].pitching_total().w), (0, 0), "seed {seed}");
    }
    assert!(found > 0, "no game in 100 had the away team ahead from the top of the first to the end");
}
