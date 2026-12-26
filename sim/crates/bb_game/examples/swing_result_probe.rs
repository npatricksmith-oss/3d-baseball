//! What becomes of the swings, one plate appearance after the other: checked swings, whiffs,
//! fouls, balls in play and where they go. For a change to the swing itself: run it before and
//! after with the same seed. Average hitters and pitchers, all four pairs of hands.
//!
//! Usage: `cargo run --release -p bb_game --example swing_result_probe -- [pa_per_pair] [seed]`

use bb_game::pa::{Call, Knobs, Matchup, PA_PLAY_STRIDE, PaResult, simulate_pa};
use bb_math::units::MPH;
use bb_observe::Hand;

/// Balls in play this far from straight center go to the pull or the opposite side.
const MIDDLE_DEG: f64 = 15.0;
const NAMES: [&str; 14] = [
    "strikeouts % of PA",
    "walks % of PA",
    "swings % of pitches",
    "checked % of swings",
    "checked, called a strike %",
    "whiffs % of full swings",
    "fouls % of contact",
    "exit speed mph",
    "launch angle deg",
    "ground balls % (<10 deg)",
    "pull side %",
    "middle %",
    "opposite side %",
    "home-run distance % (>115 m, 20-40 deg)",
];

fn pct(yes: bool) -> f64 {
    100.0 * yes as u32 as f64
}

fn run(throws: Hand, bats: Hand, pas: u32, seed: u64) -> [(f64, f64); 14] {
    let mut mu = Matchup::for_hands(throws, bats);
    mu.knobs = Knobs::calibrated_m3();
    let side = if bats == Hand::Right { 1.0 } else { -1.0 };
    let mut sums = [(0.0, 0.0); 14];
    for i in 0..pas {
        let pa = simulate_pa(&mu, seed, i * PA_PLAY_STRIDE);
        let mut add = |k: usize, x: f64| {
            sums[k].0 += x;
            sums[k].1 += 1.0;
        };
        add(0, pct(matches!(pa.result, PaResult::Strikeout)));
        add(1, pct(matches!(pa.result, PaResult::Walk)));
        for r in &pa.pitches {
            add(2, pct(r.swing.is_some()));
            let Some(sw) = r.swing else { continue };
            add(3, pct(sw.t_brake.is_some()));
            if sw.t_brake.is_some() {
                add(4, pct(r.swung));
                continue;
            }
            add(5, pct(!r.contact));
            if !r.contact {
                continue;
            }
            add(6, pct(matches!(r.call, Call::Foul)));
            if let (Call::InPlay, Some((ev, la, spray))) = (r.call, r.batted) {
                // Spray is positive toward right field.
                let (la, pull) = (la.to_degrees(), -side * spray.to_degrees());
                add(9, pct(la < 10.0));
                add(10, pct(pull > MIDDLE_DEG));
                add(11, pct(pull.abs() <= MIDDLE_DEG));
                add(12, pct(pull < -MIDDLE_DEG));
                add(
                    13,
                    pct((20.0..40.0).contains(&la)
                        && r.projected_distance_m.is_some_and(|d| d > 115.0)),
                );
                add(7, ev / MPH);
                add(8, la);
            }
        }
    }
    sums
}

fn main() {
    let arg = |i: usize, or: u64| {
        std::env::args()
            .nth(i)
            .and_then(|s| s.parse().ok())
            .unwrap_or(or)
    };
    let (pas, seed) = (arg(1, 4000) as u32, arg(2, 3));
    let hands = [Hand::Right, Hand::Left];
    let parts: Vec<_> = std::thread::scope(|s| {
        let jobs: Vec<_> = hands
            .iter()
            .flat_map(|&t| hands.map(|b| s.spawn(move || run(t, b, pas, seed))))
            .collect();
        jobs.into_iter().map(|j| j.join().unwrap()).collect()
    });
    for (k, name) in NAMES.iter().enumerate() {
        let (a, n) = parts
            .iter()
            .fold((0.0, 0.0), |(a, n), p| (a + p[k].0, n + p[k].1));
        println!("{name:42} {:8.2}  of {n:.0}", a / n);
    }
}
