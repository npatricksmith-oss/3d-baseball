//! Checked swings in whole games beside MLB: how often a batter tries to stop, how far the bat
//! gets, how many are ruled a swing, how fast the bat still is, and swings by where the pitch
//! crossed (agent-models §3.6).
//!
//! Usage: `cargo run --release -p bb_game --example checked_swing_probe -- [games] [seed0]`

use bb_game::game::Game;
use bb_game::pa::Call;
use bb_math::units::MPH;
use bb_physics::contact::BatPose;

const BALL_R: f64 = 0.0366;
/// The sweet spot's distance from the knob, m.
const SWEET_SPOT_M: f64 = 0.70;

/// What one thread counted: single numbers, and pairs.
type Counts = (Vec<f64>, Vec<(f64, f64)>);

fn main() {
    let arg = |i: usize, or: u64| {
        std::env::args()
            .nth(i)
            .and_then(|s| s.parse().ok())
            .unwrap_or(or)
    };
    let (games, seed0) = (arg(1, 200), arg(2, 0));
    let per = games.div_ceil(4);
    let parts: Vec<Counts> = std::thread::scope(|s| {
        let jobs: Vec<_> = (0..4)
            .map(|j| {
                s.spawn(move || {
                    let mut n = vec![0.0; 24];
                    let mut held = vec![];
                    for seed in seed0 + j * per..seed0 + (j + 1) * per {
                        let population = bb_game::population::Population::default();
                        let mut g = Game::with_population(seed, true, &population);
                        while let Some(step) = g.step_pitch() {
                            let r = &step.record;
                            n[0] += 1.0;
                            n[1] += r.swung as u32 as f64;
                            if let (Some(p), false) = (r.plate, r.bounced) {
                                let z = &r.zone;
                                let hw = z.half_width + BALL_R;
                                let (low, high) = (z.bottom - BALL_R, z.top + BALL_R);
                                let out = (p.x.abs() - hw)
                                    .max(0.0)
                                    .hypot((p.z - high).max(low - p.z).max(0.0));
                                let inside = (hw - p.x.abs()).min(p.z - low).min(high - p.z);
                                let band = match (out, inside) {
                                    (o, i) if o <= 0.0 && i > 0.085 => 0,
                                    (o, _) if o <= 0.0 => 1,
                                    (o, _) if o <= 0.085 => 2,
                                    (o, _) if o <= 0.255 => 3,
                                    _ => 4,
                                };
                                n[2 + band] += 1.0;
                                n[7 + band] += r.swung as u32 as f64;
                            }
                            let Some(sw) = &r.swing else { continue };
                            let whiff = r.swung && !r.contact;
                            n[12] += whiff as u32 as f64;
                            let Some(tb) = sw.t_brake else { continue };
                            let az = sw.max_angle().to_degrees();
                            // How fast the sweet spot still is where the bat meets the ball.
                            let k = sw.at(sw.t_c);
                            let speed = k.point_velocity(k.point(SWEET_SPOT_M), sw.u_cm).norm();
                            n[13] += 1.0;
                            if r.contact {
                                n[14] += 1.0;
                                n[15] += matches!(r.call, Call::InPlay) as u32 as f64;
                            } else if r.swung {
                                n[16] += 1.0;
                                n[17] += (speed < 50.0 * MPH) as u32 as f64;
                                n[18] += (speed < 40.0 * MPH) as u32 as f64;
                            } else {
                                n[19] += 1.0;
                                n[20] += (az > -90.0) as u32 as f64;
                                held.push((az, sw.t_c - tb));
                            }
                        }
                    }
                    (n, held)
                })
            })
            .collect();
        jobs.into_iter().map(|j| j.join().unwrap()).collect()
    });
    let sum = |k: usize| parts.iter().map(|p| p.0[k]).sum::<f64>();
    let g = (4 * per) as f64;
    println!(
        "per game: tries to stop {:.2} (MLB checked swings 4.6), held {:.2} (barrel past 90 deg short of the front {:.2}), ruled a swing {:.2} (under 50 mph {:.2}, MLB 2.7; under 40 mph {:.2}, MLB 1.6), met the ball {:.2} (in play {:.2})",
        sum(13) / g,
        sum(19) / g,
        sum(20) / g,
        sum(16) / g,
        sum(17) / g,
        sum(18) / g,
        sum(14) / g,
        sum(15) / g
    );
    println!(
        "swings % of pitches {:.1}, whiffs a game {:.1}",
        100.0 * sum(1) / sum(0),
        sum(12) / g
    );
    let bands = ["heart", "shadow in", "shadow out", "chase", "waste"];
    let mlb = [73.0, 59.9, 43.6, 23.0, 5.0];
    for k in 0..5 {
        println!(
            "{:11} {:5.1}  (MLB {})",
            bands[k],
            100.0 * sum(7 + k) / sum(2 + k),
            mlb[k]
        );
    }
}
