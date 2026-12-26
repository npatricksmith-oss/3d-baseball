//! How the swing and its result change with the count, for pitches in the same place.
//!
//! Each swing goes into a cell of the zone (three heights by three sides, or outside), and each
//! group of counts is averaged with the same weight for each cell, as in
//! analysis/statcast/count_swing.py. Average hitters and pitchers, all four pairs of hands.
//!
//! Usage: `cargo run --release -p bb_game --example count_swing_probe -- [pa_per_pair] [seed]`

use bb_game::pa::{Call, Knobs, Matchup, PA_PLAY_STRIDE, PaResult, simulate_pa};
use bb_math::units::{INCH, MPH};
use bb_observe::{Count, Hand};
use bb_physics::bat::sweet_spot;
use bb_physics::contact::BatPose;
use bb_physics::zone::HALF_WIDTH;

const CELLS: usize = 13;
const GROUPS: [&str; 3] = ["two strikes", "ahead (2-0, 3-0, 3-1)", "other counts"];
const NAMES: [&str; 8] = [
    "bat mph",
    "depth in",
    "attack deg",
    "whiff %",
    "foul % of contact",
    "EV mph",
    "LA deg",
    "HH % fair",
];

fn group(c: Count) -> usize {
    match (c.balls, c.strikes) {
        (_, 2..) => 0,
        (2.., 0) | (3.., 1) => 1,
        _ => 2,
    }
}

type Sums = [[[(f64, f64); 8]; CELLS]; 3];

fn run(throws: Hand, bats: Hand, pas: u32, seed: u64) -> (Sums, [u32; 5]) {
    let mut mu = Matchup::for_hands(throws, bats);
    mu.knobs = Knobs::calibrated_m3();
    let side = if bats == Hand::Right { 1.0 } else { -1.0 };
    let (uss, mp) = (sweet_spot(mu.bat.profile.length()), mu.bat.mass);
    let mut sums: Sums = [[[(0.0, 0.0); 8]; CELLS]; 3];
    let mut n = [0u32; 5];
    for i in 0..pas {
        let pa = simulate_pa(&mu, seed, i * PA_PLAY_STRIDE);
        n[0] += 1;
        n[1] += matches!(pa.result, PaResult::Strikeout) as u32;
        n[2] += matches!(pa.result, PaResult::Walk) as u32;
        for r in &pa.pitches {
            n[3] += 1;
            let (Some(sw), true, Some(p)) = (r.swing, r.swung, r.plate) else {
                continue;
            };
            n[4] += 1;
            let u = side * p.x / HALF_WIDTH;
            let v = 2.0 * (p.z - r.zone.bottom) / (r.zone.top - r.zone.bottom) - 1.0;
            let third = |w: f64| {
                if w < -1.0 / 3.0 {
                    0
                } else if w <= 1.0 / 3.0 {
                    1
                } else {
                    2
                }
            };
            let cell = if u.abs() <= 1.0 && v.abs() <= 1.0 {
                3 * third(v) + third(u)
            } else if u.abs() > v.abs() {
                9 + (u > 0.0) as usize
            } else {
                11 + (v > 0.0) as usize
            };
            let cs = &mut sums[group(r.count)][cell];
            let mut add = |k: usize, x: f64| {
                cs[k].0 += x;
                cs[k].1 += 1.0;
            };
            add(3, 100.0 * !r.contact as u32 as f64);
            if let Some((t, ball)) = r.contact_state {
                let k = BatPose::at(&sw, t);
                let vel = k.point_velocity(k.point(uss), mp.u_cm);
                add(0, vel.norm() / MPH);
                add(1, ball.r.y / INCH);
                add(2, vel.z.atan2(vel.x.hypot(vel.y)).to_degrees());
                add(4, 100.0 * matches!(r.call, Call::Foul) as u32 as f64);
                if let (Call::InPlay, Some((ev, la, _))) = (r.call, r.batted) {
                    add(5, ev / MPH);
                    add(6, la.to_degrees());
                    add(7, 100.0 * (ev / MPH >= 95.0) as u32 as f64);
                }
            }
        }
    }
    (sums, n)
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
    let mut n = [0u32; 5];
    let mut sums: Sums = [[[(0.0, 0.0); 8]; CELLS]; 3];
    for (s, m) in &parts {
        for (total, part) in n.iter_mut().zip(m) {
            *total += part;
        }
        for g in 0..3 {
            for c in 0..CELLS {
                for k in 0..8 {
                    sums[g][c][k].0 += s[g][c][k].0;
                    sums[g][c][k].1 += s[g][c][k].1;
                }
            }
        }
    }
    let pct = |a: u32, b: u32| 100.0 * a as f64 / b as f64;
    println!(
        "{} PA, K {:.1}%, BB {:.1}%, swings {:.1}% of pitches",
        n[0],
        pct(n[1], n[0]),
        pct(n[2], n[0]),
        pct(n[4], n[3])
    );
    for (g, name) in GROUPS.iter().enumerate() {
        println!(
            "{name}: {:.0} swings",
            sums[g].iter().map(|c| c[3].1).sum::<f64>()
        );
    }
    println!(
        "{:18} {:>12} {:>12} {:>12} | {:>8} {:>8}",
        "same place", GROUPS[0], "ahead", GROUPS[2], "2K-other", "ahead-o"
    );
    for (k, name) in NAMES.iter().enumerate() {
        let mean = |g: usize| {
            let (mut a, mut b) = (0.0, 0.0);
            for (c, own) in sums[g].iter().enumerate() {
                if (0..3).any(|h| sums[h][c][k].1 < 20.0) {
                    continue;
                }
                let w: f64 = (0..3).map(|h| sums[h][c][k].1).sum();
                a += w * own[k].0 / own[k].1;
                b += w;
            }
            a / b
        };
        let m = [mean(0), mean(1), mean(2)];
        println!(
            "{name:18} {:12.2} {:12.2} {:12.2} | {:8.2} {:8.2}",
            m[0],
            m[1],
            m[2],
            m[0] - m[2],
            m[1] - m[2]
        );
    }
}
