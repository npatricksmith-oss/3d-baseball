//! Where a steep chop is when it passes a distance from the plate (2026-12-08, double-plays
//! note §7): time and height at 13, 14.5 and 16 m, for the exit speed and launch of each timed
//! MLB clip and a range of topspin. Measuring only.
use bb_math::units::{DEG, MPH, RPM};
use bb_math::{Vec3, m};
use bb_physics::ground::{Field, batted_path};
use bb_physics::{BallState, FlightEnv};
fn main() {
    let env = FlightEnv::default_env();
    let field = Field::default();
    for (clip, ev, la) in [(3, 79.0, -58.0), (43, 77.5, -48.0), (61, 49.1, -65.0), (70, 70.1, -57.0), (73, 54.9, -67.0), (74, 59.8, -63.0)] {
        for top in [0.0, 3000.0, 6000.0, 9000.0] {
            let a = la * DEG;
            let s0 = BallState { r: Vec3::new(0.0, 0.5, 0.8), v: Vec3::new(0.0, m::cos(a), m::sin(a)) * (ev * MPH), w: Vec3::new(-top * RPM, 0.0, 0.0) };
            let p = batted_path(&env, &field, s0, 0.0, |_, _| (0.0, 0.0));
            let mut out = String::new();
            for d in [13.0, 14.5, 16.0] {
                let mut t = 0.0;
                while t < p.t_end() && p.at(t).0.y < d { t += 0.005; }
                out += &if t < p.t_end() { format!("  {d} m: {t:.2} s at {:.1} m high", p.at(t).0.z) } else { format!("  {d} m: never") };
            }
            println!("clip {clip} EV {ev} LA {la} top {top:5}:{out}");
        }
    }
}
