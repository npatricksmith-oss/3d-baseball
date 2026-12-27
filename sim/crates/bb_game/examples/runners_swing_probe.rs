//! What the swing for the runners does to a right-handed hitter's results.
//!
//! The same pitches (same seeds) are thrown with the bases empty and in each situation that
//! changes his swing, in all twelve counts. The averages are over an MLB mix of counts at the
//! swing. Average hitters and pitchers, both hands of the pitcher.
//!
//! Usage: `cargo run --release -p bb_game --example runners_swing_probe -- [pitches] [seed]`,
//! with the number of pitches for each count and pitcher.

use bb_agents::fatigue::Tired;
use bb_agents::runners_swing::Situation;
use bb_game::pa::{Call, Knobs, Matchup, break_doubt, scouting_for_pa, simulate_pitch_called};
use bb_game::tactics::PitchCall;
use bb_math::units::{INCH, MPH};
use bb_observe::{Count, Hand};
use bb_physics::bat::sweet_spot;
use bb_physics::contact::BatPose;

const SITUATIONS: [(&str, [bool; 3], u8); 5] = [
    ("bases empty", [false; 3], 0),
    ("second, 0 out", [false, true, false], 0),
    ("second, 1 out", [false, true, false], 1),
    ("third, 0-1 out", [false, false, true], 0),
    ("first, 0 out", [true, false, false], 0),
];
const NAMES: [&str; 12] = [
    "bat mph",
    "depth in",
    "attack deg",
    "bat to right",
    "swing %",
    "whiff %",
    "foul % contact",
    "EV mph",
    "LA deg",
    "ball to right",
    "right side %",
    "grounder %",
];
/// Swings by strikes in MLB (2025): 0, 1 and 2.
const SHARE: [f64; 3] = [0.30, 0.32, 0.38];

type Sums = [[(f64, f64); 12]; 5];

fn run(throws: Hand, count: Count, pitches: u32, seed: u64) -> Sums {
    let mut mu = Matchup::for_hands(throws, Hand::Right);
    mu.knobs = Knobs::calibrated_m3();
    let (uss, mass) = (sweet_spot(mu.bat.profile.length()), mu.bat.mass);
    let mut sums: Sums = Default::default();
    for i in 0..pitches {
        // A new scouting report now and then, as in different plate appearances.
        let play = i * 16;
        let sc = scouting_for_pa(&mu, seed, play);
        let doubt = break_doubt(&mu, &sc);
        for (k, &(_, on, outs)) in SITUATIONS.iter().enumerate() {
            let call = PitchCall {
                situation: Situation { on, outs },
                ..Default::default()
            };
            let r = simulate_pitch_called(
                &mu,
                &sc,
                count,
                seed,
                play,
                &doubt,
                None,
                None,
                Tired::FRESH,
                call,
            );
            let mut add = |n: usize, x: f64| {
                sums[k][n].0 += x;
                sums[k][n].1 += 1.0;
            };
            add(4, 100.0 * f64::from(r.swung));
            let (Some(swing), true) = (r.swing, r.swung) else {
                continue;
            };
            add(5, 100.0 * f64::from(!r.contact));
            let Some((t, ball)) = r.contact_state else {
                continue;
            };
            let bat = BatPose::at(&swing, t);
            let v = bat.point_velocity(bat.point(uss), mass.u_cm);
            add(0, v.norm() / MPH);
            add(1, ball.r.y / INCH);
            add(2, v.z.atan2(v.x.hypot(v.y)).to_degrees());
            add(3, v.x.atan2(v.y).to_degrees());
            add(6, 100.0 * f64::from(matches!(r.call, Call::Foul)));
            if let (Call::InPlay, Some((ev, la, az))) = (r.call, r.batted) {
                add(7, ev / MPH);
                add(8, la.to_degrees());
                add(9, az.to_degrees());
                add(10, 100.0 * f64::from(az > 0.0));
                add(11, 100.0 * f64::from(la.to_degrees() < 10.0));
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
    let (pitches, seed) = (arg(1, 1500) as u32, arg(2, 3));
    let jobs: Vec<(Hand, Count)> = [Hand::Right, Hand::Left]
        .into_iter()
        .flat_map(|t| (0..4).flat_map(move |b| (0..3).map(move |s| (t, b, s))))
        .map(|(t, balls, strikes)| (t, Count { balls, strikes }))
        .collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let parts: Vec<(Count, Sums)> = std::thread::scope(|s| {
        let work = || {
            let mut done = Vec::new();
            while let Some(&(t, c)) =
                jobs.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
            {
                done.push((c, run(t, c, pitches, seed)));
            }
            done
        };
        let workers: Vec<_> = (0..std::thread::available_parallelism().map_or(4, |n| n.get()))
            .map(|_| s.spawn(work))
            .collect();
        workers
            .into_iter()
            .flat_map(|w| w.join().unwrap())
            .collect()
    });
    let mean = |k: usize, n: usize| -> f64 {
        (0..3)
            .map(|strikes| {
                let (x, m) = parts
                    .iter()
                    .filter(|p| p.0.strikes == strikes)
                    .fold((0.0, 0.0), |a, p| (a.0 + p.1[k][n].0, a.1 + p.1[k][n].1));
                SHARE[strikes as usize] * x / m
            })
            .sum()
    };
    print!("{:15}", "");
    SITUATIONS.iter().for_each(|s| print!("{:>16}", s.0));
    println!();
    for (n, name) in NAMES.iter().enumerate() {
        let empty = mean(0, n);
        print!("{name:15}{empty:16.2}");
        (1..5).for_each(|k| print!("{:>+16.2}", mean(k, n) - empty));
        println!();
    }
}
