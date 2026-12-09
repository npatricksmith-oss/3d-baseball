//! Throwaway: at the moment a straight-in grounder is switched to rolling, how fast does its
//! contact point slip over the ground? (A ball rolling without slipping has zero slip.)
use bb_math::units::{DEG, MPH, RPM};
use bb_math::{Vec3, m};
use bb_physics::ground::{Field, Segment, batted_path, bounce};
use bb_physics::{BallState, FlightEnv};
fn main() {
    let env = FlightEnv::default_env();
    let field = Field::default();
    let r = env.ball.radius;
    println!("inertia factor {:.3}", env.ball.inertia() / (env.ball.mass * r * r));
    for ev in [70.0, 80.0, 90.0, 100.0, 105.0] {
        for la in [-12.0, -8.0, -3.0, 2.0, 7.0] {
            let a = la * DEG;
            let s0 = BallState { r: Vec3::new(0.0, 0.5, 0.9), v: Vec3::new(0.0, m::cos(a), m::sin(a)) * (ev * MPH), w: Vec3::new(-1500.0 * RPM, 0.0, 0.0) };
            let path = batted_path(&env, &field, s0, 0.0, |_, _| (0.0, 0.0));
            let last_flight = path.segments.iter().rev().find_map(|s| match s { Segment::Flight { tr, .. } => Some(*tr.last()), _ => None }).unwrap();
            let surf = field.surface_at(last_flight.s.r.x, last_flight.s.r.y);
            let nb = bounce(&env, last_flight.s, &surf, (0.0, 0.0));
            let slip = nb.v.y + nb.w.x * r;
            let roll = path.segments.iter().find_map(|s| match s { Segment::Roll { t0, r0, v0, .. } => Some((*t0, r0.y, v0.norm())), _ => None });
            println!("EV {ev} la {la:4.0}: hops {} roll {:?}  v {:.1} spin-speed {:.1} slip {:.1} m/s  -> 5/7 rule v_roll {:.1}", path.bounces.len(), roll.map(|(t, y, v)| format!("{t:.2}s@{y:.0}m {v:.1}")), nb.v.y, -nb.w.x * r, slip, nb.v.y - slip * 2.0 / 7.0);
        }
    }
}
