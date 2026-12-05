//! Throwaway: the ground bounce's pace (speed after / speed before) by impact angle, spinless
//! ball, as Pennbounce and the cricket rigs measure it (physics-spec §9.2).
use bb_math::units::DEG;
use bb_math::{Vec3, m};
use bb_physics::ground::{DIRT, GRASS, bounce};
use bb_physics::{BallState, FlightEnv};
fn main() {
    let env = FlightEnv::default_env();
    for v in [31.0, 32.0, 40.2] {
        for deg in [8.0, 10.0, 14.0, 16.0, 25.0, 35.0] {
            let a = deg * DEG;
            let s = BallState { r: Vec3::new(0.0, 0.0, env.ball.radius), v: Vec3::new(0.0, m::cos(a), -m::sin(a)) * v, w: Vec3::ZERO };
            let pace = |surf| { let o = bounce(&env, s, surf, (0.0, 0.0)); (o.v.norm() / v, o.v.y / (v * m::cos(a))) };
            let (d, dh) = pace(&DIRT); let (g, gh) = pace(&GRASS);
            println!("v {v:4.1} angle {deg:4.1}: pace dirt {d:.3} (horizontal {dh:.3}), grass {g:.3} (horizontal {gh:.3})");
        }
    }
}
