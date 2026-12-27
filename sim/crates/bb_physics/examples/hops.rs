//! Where and when each hop of a ground ball comes down. `-- <ev mph> <launch deg> <topspin rpm>...`
use bb_math::units::{DEG, MPH, RPM};
use bb_math::{Vec3, m};
use bb_physics::ground::{Field, batted_path};
use bb_physics::{BallState, FlightEnv};
fn main() {
    let a: Vec<f64> = std::env::args()
        .skip(1)
        .map(|x| x.parse().unwrap())
        .collect();
    let (env, field) = (FlightEnv::default_env(), Field::default());
    for &rpm in &a[2..] {
        let l = a[1] * DEG;
        let v = Vec3::new(0.0, m::cos(l), m::sin(l)) * (a[0] * MPH);
        let s0 = BallState {
            r: Vec3::new(0.0, 0.5, 0.8),
            v,
            w: Vec3::new(-rpm * RPM, 0.0, 0.0),
        };
        let p = batted_path(&env, &field, s0, 0.0, |_, _| (0.0, 0.0));
        let hops: Vec<String> = p
            .bounces
            .iter()
            .take(7)
            .map(|&(t, _, y)| {
                let (b, c) = (p.at(t - 1e-3).1, p.at(t + 1e-3).1);
                format!(
                    "{t:.2}s {y:.1}m v{:.1},{:.1}>{:.1},{:.1}",
                    b.y, b.z, c.y, c.z
                )
            })
            .collect();
        println!(
            "{rpm:5.0} rpm | {} | at 1.7 s {:.1} 2.2 s {:.1} 2.7 s {:.1} 3.0 s {:.1} m",
            hops.join(" | "),
            p.at(1.7).0.y,
            p.at(2.2).0.y,
            p.at(2.7).0.y,
            p.at(3.0).0.y
        );
    }
}
