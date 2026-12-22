//! Throwaway check (not kept as a test). Part 1: a 112.6 km/h ball launched along outfield
//! grass; time to cover 30.5 m (Hoyle & Knudson 2017, K-State turf trial; launch height, angle
//! and spin not stated). Part 2: straight-in grounders from home to CF: bounces, roll start,
//! time to pass 250 ft.
use bb_math::units::{DEG, MPH, RPM};
use bb_math::{Vec3, m};
use bb_physics::ground::{Field, Segment, batted_path};
use bb_physics::{BallState, FlightEnv};
fn main() {
    let env = FlightEnv::default_env();
    let field = Field::default();
    let v0 = 112.6 / 3.6;
    let start = Vec3::new(0.0, 32.0, 0.0);
    for h in [0.3, 0.8] {
        for la in [-10.0, -5.0, 0.0, 5.0] {
            let a = la * DEG;
            let s0 = BallState { r: Vec3::new(start.x, start.y, h), v: Vec3::new(0.0, m::cos(a), m::sin(a)) * v0, w: Vec3::ZERO };
            let path = batted_path(&env, &field, s0, 0.0, |_, _| (0.0, 0.0));
            let mut t = 0.0;
            while t < path.t_end() && path.at(t).0.y - start.y < 30.5 { t += 0.001; }
            println!("K-State h {h} la {la:5.1}: t30.5 {t:.3} s");
            if std::env::var("SEG").is_ok() {
                for sg in &path.segments {
                    match sg {
                        Segment::Roll {
                            t0,
                            r0,
                            v0,
                            decel,
                            drag,
                            air,
                            t_stop,
                            ..
                        } => println!(
                            "  roll t0 {t0:.2} y {:.1} v {:.1} decel {decel:.2} drag {drag} air {air:.5} stop {t_stop:.2}",
                            r0.y,
                            v0.norm()
                        ),
                        Segment::Flight { tr, .. } => println!(
                            "  flight {:.2}-{:.2} y {:.1}-{:.1}",
                            tr.first().t,
                            tr.last().t,
                            tr.first().s.r.y,
                            tr.last().s.r.y
                        ),
                    }
                }
            }
        }
    }
    for ev in [80.0, 90.0, 100.0, 105.0] {
        for la in [-8.0, -3.0, 2.0, 7.0] {
            let a = la * DEG;
            let s0 = BallState { r: Vec3::new(0.0, 0.5, 0.9), v: Vec3::new(0.0, m::cos(a), m::sin(a)) * (ev * MPH), w: Vec3::new(-1500.0 * RPM, 0.0, 0.0) };
            let path = batted_path(&env, &field, s0, 0.0, |_, _| (0.0, 0.0));
            let roll = path.segments.iter().find_map(|s| match s { Segment::Roll { t0, r0, v0, .. } => Some((*t0, r0.y, v0.norm())), _ => None });
            let mut t = 0.0;
            while t < path.t_end() && path.at(t).0.y < 250.0 * 0.3048 { t += 0.001; }
            let b: Vec<String> = path.bounces.iter().map(|(bt, _, y)| format!("{bt:.2}s@{y:.0}m")).collect();
            println!("EV {ev} la {la:4.0}: 250ft at {t:.2} s, speed {:.1}; bounces {}; roll {:?}", path.at(t).1.norm(), b.join(" "), roll.map(|(t, y, v)| format!("{t:.2}s @{y:.0}m {v:.1}m/s")));
        }
    }
}
