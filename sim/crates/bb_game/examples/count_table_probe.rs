//! Every pitch of whole games as CSV: count, where it crossed, and what the hitter did. For
//! tables by count beside Statcast (analysis/statcast/count_table.py).
//!
//! Usage: `cargo run --release -p bb_game --example count_table_probe -- [games] [seed0] [late-curve scale]`

use bb_game::game::Game;
use bb_math::Vec3;
use bb_physics::flight::BallState;
use std::fmt::Write;

/// How far spin moved the pitch, m: across and up, against a ball with the same start that only
/// gravity pulls on.
fn moved(release: &BallState, plate: Option<Vec3>, t: Option<f64>) -> (f64, f64) {
    let (Some(p), Some(t)) = (plate, t) else {
        return (f64::NAN, f64::NAN);
    };
    // Drag slows it in every direction alike, so the way left and right goes with the way to the plate.
    let share = (p.y - release.r.y) / release.v.y;
    let x = release.r.x + release.v.x * share;
    let z = release.r.z + release.v.z * share - 0.5 * 9.81 * t * t;
    (p.x - x, p.z - z)
}

fn main() {
    let arg = |i: usize, or: u64| {
        std::env::args()
            .nth(i)
            .and_then(|s| s.parse().ok())
            .unwrap_or(or)
    };
    let (games, seed0) = (arg(1, 200), arg(2, 0));
    let late = std::env::args()
        .nth(3)
        .and_then(|s| s.parse().ok())
        .unwrap_or(1.0);
    let per = games.div_ceil(4);
    let parts: Vec<String> = std::thread::scope(|s| {
        let jobs: Vec<_> = (0..4)
            .map(|j| {
                s.spawn(move || {
                    let mut out = String::new();
                    for seed in seed0 + j * per..seed0 + (j + 1) * per {
                        let population = bb_game::population::Population::default();
                        let mut g = Game::with_population(seed, true, &population)
                            .map_matchups(|mu| mu.knobs.late_curve = late);
                        while let Some(step) = g.step_pitch() {
                            let r = &step.record;
                            let at = r.plate.filter(|_| !r.bounced);
                            let (x, z) = at.map_or((f64::NAN, f64::NAN), |p| (p.x, p.z));
                            let (px, pz) = moved(&r.release, r.plate, r.t_plate);
                            writeln!(
                                out,
                                "{seed},{},{},{:?},{x:.4},{z:.4},{:.4},{:.4},{},{},{:?},{:?},{px:.4},{pz:.4},{:.4}",
                                r.count.balls,
                                r.count.strikes,
                                r.ty,
                                r.zone.bottom,
                                r.zone.top,
                                r.swung as u8,
                                r.contact as u8,
                                r.call,
                                r.approach,
                                r.t_plate.unwrap_or(f64::NAN),
                            )
                            .unwrap();
                        }
                    }
                    out
                })
            })
            .collect();
        jobs.into_iter().map(|j| j.join().unwrap()).collect()
    });
    println!("game,balls,strikes,type,x,z,bottom,top,swung,contact,call,approach,px,pz,t");
    print!("{}", parts.concat());
}
