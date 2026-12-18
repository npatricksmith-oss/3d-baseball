//! Lab probe for the across-the-body throw penalty: league rates over many seeded games, so a
//! build with the penalty can be set beside one without. Usage: `across_body_probe [games]`.
//! Prints runs per game and, for ground balls (launch under 10°) by side of the field (spray
//! sign), the share where the batter was put out and outs per ball. Deterministic: seeds 0..N.
use bb_game::game::simulate_game;

fn main() {
    let n: u64 = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(400);
    let threads = 4u64;
    let parts: Vec<_> = (0..threads)
        .map(|t| {
            std::thread::spawn(move || {
                // [runs, games, bip, outs, then per side (neg, pos): gb count, gb batter out, gb outs]
                let mut a = [0f64; 10];
                for seed in (t..n).step_by(threads as usize) {
                    let g = simulate_game(seed);
                    a[0] += (g.runs[0] + g.runs[1]) as f64;
                    a[1] += 1.0;
                    for b in &g.bip_detail {
                        a[2] += 1.0;
                        a[3] += b.outs as f64;
                        if b.launch_rad < 10f64.to_radians() {
                            let k = if b.spray_rad < 0.0 { 4 } else { 7 };
                            a[k] += 1.0;
                            a[k + 1] += (!b.batter_safe) as u8 as f64;
                            a[k + 2] += b.outs as f64;
                        }
                    }
                }
                a
            })
        })
        .collect();
    let mut s = [0f64; 10];
    for p in parts {
        for (x, y) in s.iter_mut().zip(p.join().unwrap()) {
            *x += y;
        }
    }
    println!("games {} runs/game {:.3} outs/bip {:.4}", s[1], s[0] / s[1], s[3] / s[2]);
    for (name, k) in [("spray<0", 4), ("spray>=0", 7)] {
        println!("grounders {name}: n {} batter out {:.4} outs/ball {:.4}", s[k], s[k + 1] / s[k], s[k + 2] / s[k]);
    }
}
