//! How a bunt comes off the bat: fair, foul and missed shares, exit speed, launch angle and
//! direction, next to Statcast 2025 (docs/calibration/2026-12-27-bunts.md).
//!
//! `cargo run --release -p bb_game --example bunt_probe -- [pitches]`

use bb_agents::bunt::BuntKind;
use bb_agents::fatigue::Tired;
use bb_agents::runners_swing::Situation;
use bb_game::pa::{
    Call, Knobs, Matchup, PitchRecord, break_doubt, scouting_for_pa, simulate_pitch_called,
};
use bb_game::tactics::{PitchCall, SwingCall};
use bb_observe::{Count, Hand};

fn quantiles(mut v: Vec<f64>) -> String {
    v.sort_by(f64::total_cmp);
    [0.05, 0.1, 0.25, 0.5, 0.75, 0.9, 0.95]
        .map(|q| format!("{:6.1}", v[(q * (v.len() - 1) as f64) as usize]))
        .join(" ")
}

fn main() {
    let n: u32 = std::env::args()
        .nth(1)
        .map_or(4000, |s| s.parse().expect("a number"));
    let mut fair: Vec<(f64, f64, f64)> = Vec::new();
    for (bats, on) in [
        (Hand::Right, [true, false, false]),
        (Hand::Left, [true, false, false]),
        (Hand::Right, [false; 3]),
        (Hand::Left, [false; 3]),
    ] {
        let kind = if on[0] {
            BuntKind::Sacrifice
        } else {
            BuntKind::ForHit
        };
        let mut mu = Matchup::for_hands(Hand::Right, bats);
        mu.knobs = Knobs::calibrated_m3();
        let count = Count {
            balls: 0,
            strikes: 0,
        };
        let sc = scouting_for_pa(&mu, 1, 0);
        let doubt = break_doubt(&mu, &sc);
        let call = PitchCall {
            swing: SwingCall::Bunt(kind),
            situation: Situation { on, outs: 0 },
            ..Default::default()
        };
        let all: Vec<PitchRecord> = (0..n)
            .map(|play| {
                let fresh = Tired::FRESH;
                simulate_pitch_called(&mu, &sc, count, 1, play, &doubt, None, None, fresh, call)
            })
            .collect();
        let tries: Vec<_> = all.iter().filter(|r| r.swung).collect();
        let share = |f: &dyn Fn(&PitchRecord) -> bool| {
            100.0 * tries.iter().filter(|r| f(r)).count() as f64 / tries.len() as f64
        };
        let strikes = all.iter().filter(|r| r.in_zone);
        println!(
            "{bats:?} {kind:?}: offers at {:.0}% of pitches ({:.0}% of strikes); outside the zone {:.0}% (MLB 30); \
             fair {:.0}% (47), foul {:.0}% (45), missed {:.0}% (8)",
            100.0 * tries.len() as f64 / f64::from(n),
            100.0 * strikes.clone().filter(|r| r.swung).count() as f64 / strikes.count() as f64,
            share(&|r| !r.in_zone),
            share(&|r| r.call == Call::InPlay),
            share(&|r| r.call == Call::Foul),
            share(&|r| !r.contact),
        );
        let sigma = |k: fn(&bb_math::Vec3) -> f64| {
            let v: Vec<f64> = tries
                .iter()
                .filter_map(|r| r.aim_error.as_ref().map(k))
                .collect();
            (v.iter().map(|x| x * x).sum::<f64>() / v.len() as f64).sqrt()
        };
        println!(
            "  his error at the ball: across {:.3} m, height {:.3} m, time {:.3} s",
            sigma(|e| e.x),
            sigma(|e| e.y),
            sigma(|e| e.z)
        );
        fair.extend(
            tries
                .iter()
                .filter(|r| r.call == Call::InPlay)
                .filter_map(|r| r.batted),
        );
    }
    let deg = f64::to_degrees;
    println!("fair bunts, quantiles 5 10 25 50 75 90 95");
    println!(
        "exit speed {}",
        quantiles(fair.iter().map(|b| b.0 / 0.44704).collect())
    );
    println!("  MLB        17.2   22.6   27.8   34.1   39.6   45.7   48.2");
    println!(
        "launch     {}",
        quantiles(fair.iter().map(|b| deg(b.1)).collect())
    );
    println!("  MLB       -72.9  -68.9  -54.2  -28.0    6.0   36.9   63.4");
    println!(
        "|spray|    {}",
        quantiles(fair.iter().map(|b| deg(b.2).abs()).collect())
    );
    for (lo, hi, mlb) in [
        (-90.0, -55.0, 40.7),
        (-55.0, -25.0, 35.7),
        (-25.0, 10.0, 30.8),
        (10.0, 90.0, 27.4),
    ] {
        let v: Vec<f64> = fair
            .iter()
            .filter(|b| (lo..hi).contains(&deg(b.1)))
            .map(|b| b.0 / 0.44704)
            .collect();
        println!(
            "launch {lo} to {hi}: {:.0}% of them, mean {:.1} mph (MLB {mlb})",
            100.0 * v.len() as f64 / fair.len() as f64,
            v.iter().sum::<f64>() / v.len() as f64
        );
    }
}
