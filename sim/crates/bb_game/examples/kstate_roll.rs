//! Throwaway check: a 112.6 km/h ball launched along outfield grass; time to cover 30.5 m
//! horizontally (Hoyle & Knudson 2017, K-State turf trial). Launch height, angle and spin unknown.
use bb_math::units::{DEG, RPM};
use bb_math::{Vec3, m};
use bb_physics::ground::{Field, batted_path};
use bb_physics::{BallState, FlightEnv};
fn main() {
    let env = FlightEnv::default_env();
    let field = Field::default();
    let v0 = 112.6 / 3.6;
    let start = Vec3::new(0.0, 55.0, 0.0);
    for h in [0.3, 0.8] {
        for la in [-10.0, -5.0, 0.0, 5.0] {
            for rpm in [-1500.0, 0.0, 1500.0] {
                let a = la * DEG;
                let s0 = BallState { r: Vec3::new(start.x, start.y, h), v: Vec3::new(0.0, m::cos(a), m::sin(a)) * v0, w: Vec3::new(rpm * RPM, 0.0, 0.0) };
                let path = batted_path(&env, &field, s0, 0.0, |_, _| (0.0, 0.0));
                let mut t = 0.0;
                while t < path.t_end() && path.at(t).0.y - start.y < 30.5 { t += 0.001; }
                let (p, v) = path.at(t);
                println!("h {h} la {la:5.1} spin {rpm:6.0} rpm(+x=back): t30.5 {t:.3} s  speed there {:.1} m/s  z {:.2}", v.norm(), p.z);
            }
        }
    }
}
