//! How often clubs bunt in whole games, next to Statcast 2025 (docs/calibration/2026-12-27-bunts.md).
//!
//! `cargo run --release -p bb_game --example bunts_in_games -- [games] [first seed]`

use bb_game::game::Game;
use bb_game::running::Action;
use bb_rules::{Event, PitchCall};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};

/// MLB's shares of plate appearances with a try, percent, by the runners and the outs.
const MLB: [(&str, [f64; 3]); 8] = [
    ("---", [0.9, 0.9, 0.6]),
    ("1--", [4.5, 1.1, 0.7]),
    ("-2-", [9.1, 0.7, 0.4]),
    ("12-", [13.6, 1.1, 0.4]),
    ("--3", [0.0, 2.2, 0.4]),
    ("1-3", [2.9, 5.2, 1.0]),
    ("-23", [0.9, 1.0, 0.3]),
    ("123", [0.6, 0.3, 0.0]),
];

#[derive(Default)]
struct Count {
    /// Plate appearances and those with a try, by the runners and the outs.
    at_bats: BTreeMap<(usize, u8), [f64; 2]>,
    in_play: f64,
    foul: f64,
    missed: f64,
    /// In play with nobody on, and safe at first.
    alone: [f64; 2],
}

fn play(seed: u64, c: &mut Count) {
    let mut g = Game::new(seed, false);
    let mut tried = false;
    loop {
        let spot = (
            g.st.bases
                .iter()
                .enumerate()
                .map(|(i, b)| usize::from(b.is_some()) << i)
                .sum(),
            g.st.outs,
        );
        let first = g.st.balls == 0 && g.st.strikes == 0;
        let Some(action) = g.step_action() else {
            return;
        };
        let Action::Pitch(p) = action else { continue };
        if first {
            c.at_bats.entry(spot).or_default()[0] += 1.0;
            tried = false;
        }
        if p.record.bunt.is_some_and(|b| b.offered()) {
            let called = |want: PitchCall| {
                p.rules_events
                    .iter()
                    .any(|e| matches!(e, Event::PitchResult { call, .. } if *call == want))
            };
            if !std::mem::replace(&mut tried, true) {
                c.at_bats.entry(spot).or_default()[1] += 1.0;
            }
            if called(PitchCall::FoulBunt) {
                c.foul += 1.0;
            } else if called(PitchCall::MissedBunt) {
                c.missed += 1.0;
            } else {
                c.in_play += 1.0;
                if spot.0 == 0 {
                    let out = p
                        .rules_events
                        .iter()
                        .any(|e| matches!(e, Event::RunnerOut { .. }));
                    c.alone[0] += 1.0;
                    c.alone[1] += f64::from(u8::from(!out));
                }
            }
        }
    }
}

fn main() {
    let arg = |i: usize, or: u64| {
        std::env::args()
            .nth(i)
            .and_then(|s| s.parse().ok())
            .unwrap_or(or)
    };
    let (games, seed) = (arg(1, 200), arg(2, 0));
    let next = AtomicU64::new(seed);
    let parts: Vec<Count> = std::thread::scope(|s| {
        let men: Vec<_> = (0..4)
            .map(|_| {
                s.spawn(|| {
                    let mut c = Count::default();
                    loop {
                        let n = next.fetch_add(1, Ordering::Relaxed);
                        if n >= seed + games {
                            return c;
                        }
                        play(n, &mut c);
                    }
                })
            })
            .collect();
        men.into_iter().map(|m| m.join().unwrap()).collect()
    });
    let sum = |f: fn(&Count) -> f64| parts.iter().map(f).sum::<f64>() / games as f64;
    println!(
        "a game: in play {:.2} (MLB 0.52), foul {:.2} (0.49), missed {:.2} (0.08)",
        sum(|c| c.in_play),
        sum(|c| c.foul),
        sum(|c| c.missed)
    );
    let alone = |k: usize| parts.iter().map(|c| c.alone[k]).sum::<f64>();
    println!(
        "nobody on: {} in play, safe {:.0}% (MLB 37)",
        alone(0),
        100.0 * alone(1) / alone(0).max(1.0)
    );
    for (bases, (name, mlb)) in MLB.iter().enumerate() {
        let row: Vec<String> = (0..3u8)
            .map(|outs| {
                let [n, k] = parts
                    .iter()
                    .filter_map(|c| c.at_bats.get(&(bases, outs)))
                    .fold([0.0; 2], |a, b| [a[0] + b[0], a[1] + b[1]]);
                format!(
                    "{:.1}% of {n} ({})",
                    100.0 * k / n.max(1.0),
                    mlb[usize::from(outs)]
                )
            })
            .collect();
        println!("{name}: {}", row.join(", "));
    }
}
