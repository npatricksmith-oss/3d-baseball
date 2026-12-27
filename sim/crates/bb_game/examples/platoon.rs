//! Plate-appearance rates for the four pairings of pitcher's hand and batter's side
//! (owner backlog A1). Average players; only the hands differ. A left-hander is the
//! right-hander's mirror image, so same-side pairings (R/R, L/L) should agree with each
//! other and opposite-side pairings (R/L, L/R) with each other; any gap between the two
//! groups is a platoon split that comes out of the geometry, not a setting.
//!
//! `cargo run --release -p bb_game --example platoon -- [n_pa] [seed] [change]`
//! A change takes one cause away, with side effects: `pursuit` (the batter's eyes never fall behind
//! the ball), `break` (no pitch moves sideways: it is turned to straight up or straight down, so a
//! changeup also moves more up and down), `release` (over the middle of the rubber, which is also
//! about 20 cm higher) or `both` (`break` and `release`).

use bb_game::pa::{Knobs, Matchup, PaResult, simulate_pa};
use bb_observe::Hand;

fn main() {
    let mut args = std::env::args().skip(1);
    let n: u32 = args.next().and_then(|s| s.parse().ok()).unwrap_or(4000);
    let seed: u64 = args.next().and_then(|s| s.parse().ok()).unwrap_or(1);
    let change = args.next().unwrap_or_default();
    println!("{n} PA each, seed {seed}, calibrated knobs, taken away: {change:?}");
    println!(
        "P/B     K%    BB%   HBP%  in play%  swing%  whiff/swing%  zone%   spray° (+ = right field)  exit mph  hard%  launch°  on the ground%"
    );
    for (throws, bats) in [
        (Hand::Right, Hand::Right),
        (Hand::Left, Hand::Left),
        (Hand::Right, Hand::Left),
        (Hand::Left, Hand::Right),
    ] {
        let mut mu = Matchup::for_hands(throws, bats);
        mu.knobs = Knobs::calibrated_m3();
        if change == "pursuit" {
            mu.perception.pursuit_limit = 1e6;
        }
        // Parts of his error about this pitcher's pitches: how they spin (movement) and how fast
        // they come. `movement` is the three spin parts together.
        if let Some(e) = &mut mu.model_error {
            if change == "axis" || change == "movement" || change == "picture" {
                e.spin_axis_deg = 0.0;
            }
            if change == "rate" || change == "movement" || change == "picture" {
                e.spin_rate_rel = 0.0;
            }
            if change == "efficiency" || change == "movement" || change == "picture" {
                e.efficiency = 0.0;
            }
            if change == "speed" || change == "picture" {
                e.speed = 0.0;
            }
        }
        if change == "break" || change == "both" {
            for a in &mut mu.arsenal {
                let topspin = (a.def.tilt_rhp - 6.0).abs() < 3.0;
                a.def.tilt_rhp = if topspin { 6.0 } else { 12.0 };
            }
        }
        if change == "release" || change == "both" {
            mu.pitcher.arm_slot = (-0.25f64).acos();
        }
        mu.refresh();
        let (mut k, mut bb, mut hbp, mut bip) = (0u32, 0u32, 0u32, 0u32);
        let (mut pitches, mut swings, mut whiffs, mut zone) = (0u32, 0u32, 0u32, 0u32);
        let (mut spray, mut n_spray) = (0.0, 0u32);
        let (mut exit, mut launch, mut hard, mut ground) = (0.0, 0.0, 0u32, 0u32);
        for i in 0..n {
            let pa = simulate_pa(&mu, seed, i * bb_game::pa::PA_PLAY_STRIDE);
            match pa.result {
                PaResult::Strikeout => k += 1,
                PaResult::Walk => bb += 1,
                PaResult::HitByPitch => hbp += 1,
                PaResult::InPlay => bip += 1,
                PaResult::Unresolved => {}
            }
            for p in &pa.pitches {
                pitches += 1;
                swings += p.swung as u32;
                whiffs += (p.swung && p.contact_state.is_none()) as u32;
                zone += p.in_zone as u32;
            }
            if pa.result == PaResult::InPlay {
                if let Some((ev, la, s)) = pa.pitches.last().and_then(|p| p.batted) {
                    let mph = ev / 0.44704;
                    exit += mph;
                    hard += (mph >= 95.0) as u32;
                    launch += la.to_degrees();
                    ground += (la.to_degrees() < 10.0) as u32;
                    spray += s.to_degrees();
                    n_spray += 1;
                }
            }
        }
        let pct = |a: u32, b: u32| 100.0 * a as f64 / b.max(1) as f64;
        let h = |x: Hand| if x == Hand::Right { 'R' } else { 'L' };
        println!(
            "{}/{}   {:5.1}  {:5.1}  {:5.2}  {:7.1}  {:6.1}  {:11.1}  {:5.1}  {:6.1}  {:29.1}  {:5.1}  {:7.1}  {:8.1}",
            h(throws),
            h(bats),
            pct(k, n),
            pct(bb, n),
            pct(hbp, n),
            pct(bip, n),
            pct(swings, pitches),
            pct(whiffs, swings),
            pct(zone, pitches),
            spray / n_spray.max(1) as f64,
            exit / n_spray.max(1) as f64,
            pct(hard, n_spray),
            launch / n_spray.max(1) as f64,
            pct(ground, n_spray)
        );
    }
}
