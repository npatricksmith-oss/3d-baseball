//! Throwaway: ploughing loss p that gives a target Pennbounce pace (spinless, 40.2 m/s, 0.44 rad).
use bb_math::{Vec3, m};
use bb_physics::ground::{DIRT, GRASS, Surface, bounce};
use bb_physics::{BallState, FlightEnv};
fn pace(s: &Surface, v: f64, a: f64) -> f64 {
    let env = FlightEnv::default_env();
    let b = BallState {
        r: Vec3::new(0.0, 0.0, env.ball.radius),
        v: Vec3::new(0.0, v * m::cos(a), -v * m::sin(a)),
        w: Vec3::ZERO,
    };
    bounce(&env, b, s, (0.0, 0.0)).v.norm() / v
}
fn main() {
    for (name, base, target) in [
        ("dirt all", DIRT, 0.562),
        ("dirt MLB", DIRT, 0.5387),
        ("grass all", GRASS, 0.479),
        ("grass MLB", GRASS, 0.4303),
        ("grass OF all", GRASS, 0.4738),
    ] {
        let (mut lo, mut hi) = (0.0, 0.05);
        for _ in 0..60 {
            let mid = 0.5 * (lo + hi);
            let s = Surface {
                plough: mid,
                ..base
            };
            if pace(&s, 40.2, 0.44) > target {
                lo = mid
            } else {
                hi = mid
            }
        }
        let s = Surface { plough: lo, ..base };
        println!(
            "{name}: p {lo:.5}  pace25 {:.3} pace35/25 {:.3}",
            pace(&s, 40.2, 0.44),
            pace(&s, 40.2, 0.61) / pace(&s, 40.2, 0.44)
        );
        let both = |v: f64| pace(&s, v, 0.44) + pace(&s, v, 0.61);
        println!(
            "  pace at 40.2 m/s over 31.0 m/s {:.3}",
            both(40.2) / both(31.0)
        );
    }
}
