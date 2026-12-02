//! Counterfactual: how the foul share of contact would change if every forward batted ball
//! left `s` degrees further toward the pull side (the spray − attack-direction level gap).
//! Launch direction stands in for the landing direction. Average R/R matchup, calibrated knobs.
//! Usage: `cargo run --release -p bb_game --example foul_shift_probe -- [PAs]`
use bb_game::pa::{Call, Knobs, Matchup, PA_PLAY_STRIDE, simulate_pa};

fn main() {
    let n: u32 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(6000);
    let mut mu = Matchup::average();
    mu.knobs = Knobs::calibrated_m3();
    // (pull-positive launch direction deg, launch angle deg, actual foul, backward)
    let mut c: Vec<(f64, f64, bool, bool)> = Vec::new();
    for i in 0..n {
        let pa = simulate_pa(&mu, 1, i * PA_PLAY_STRIDE);
        for p in &pa.pitches {
            if let Some((_, la, sp)) = p.batted {
                let pull = -sp.to_degrees(); // right-handed batter: pull is −X
                let foul = matches!(p.call, Call::Foul | Call::FoulTip);
                c.push((pull, la.to_degrees(), foul, pull.abs() > 90.0));
            }
        }
    }
    let nn = c.len() as f64;
    let actual = c.iter().filter(|x| x.2).count() as f64 / nn;
    println!("contacts {}, actual foul share {:.1}%", c.len(), 100.0 * actual);
    let bins = [(-90.0, -10.0), (-10.0, 10.0), (10.0, 25.0), (25.0, 50.0), (50.0, 90.0)];
    print!("shift ° | launch-direction foul share |");
    for (lo, hi) in bins { print!(" LA {lo:>4}..{hi:<3}"); }
    println!();
    for s in [0.0, 4.0, 8.0, 12.0, 16.0] {
        let f = |x: &(f64, f64, bool, bool)| x.3 || (x.0 + s).abs() > 45.0;
        let share = c.iter().filter(|x| f(x)).count() as f64 / nn;
        print!("{s:7.0} | {:26.1}% |", 100.0 * share);
        for (lo, hi) in bins {
            let b: Vec<_> = c.iter().filter(|x| x.1 >= lo && x.1 < hi).collect();
            print!(" {:12.1}", 100.0 * b.iter().filter(|x| f(x)).count() as f64 / b.len().max(1) as f64);
        }
        println!();
    }
    println!("MLB by LA bin (R13 F3, approx.): <-10: ~50, -10..10: 22, 10..25: 37, 25..50: ~52, 50+: ~76; all 51");
}
