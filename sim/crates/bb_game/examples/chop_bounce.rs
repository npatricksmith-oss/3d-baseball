//! Steep chops off the dirt in front of the plate (2026-12-08, double-plays note §5): where
//! the ball comes down after its first hop, for exit speed, launch and topspin. Measuring only.
use bb_math::units::{DEG, MPH, RPM};
use bb_math::{Vec3, m};
use bb_physics::ground::{Field, batted_path};
use bb_physics::{BallState, FlightEnv};
fn main() {
    let env = FlightEnv::default_env();
    let field = Field::default();
    for ev in [50.0, 60.0, 70.0] {
        for la in [-45.0, -60.0, -70.0] {
            for top in [0.0, 1500.0, 3000.0, 4500.0] {
                let a = la * DEG;
                let s0 = BallState { r: Vec3::new(0.0, 0.5, 0.8), v: Vec3::new(0.0, m::cos(a), m::sin(a)) * (ev * MPH), w: Vec3::new(-top * RPM, 0.0, 0.0) };
                let p = batted_path(&env, &field, s0, 0.0, |_, _| (0.0, 0.0));
                let b: Vec<String> = p.bounces.iter().take(3).map(|(bt, _, y)| format!("{bt:.2}s@{y:.1}m")).collect();
                // First time after the first hop's apex that the ball is down to 1 m (a glove height).
                let t1 = p.bounces.first().map(|x| x.0).unwrap_or(0.0);
                let mut t = t1 + 0.05;
                while t < p.t_end() && !(p.at(t).0.z < 1.0 && p.at(t).1.z < 0.0) { t += 0.005; }
                let (r, v) = p.at(t);
                let apex = (0..200).map(|k| p.at(t1 + k as f64 * 0.01).0.z).fold(0.0, f64::max);
                println!("EV {ev} LA {la} top {top:5}: hop apex {apex:.1} m, down to 1 m at {t:.2} s, {:.1} m out, {:.1} m/s; bounces {}", r.y.hypot(r.x), v.norm(), b.join(" "));
            }
        }
    }
}
