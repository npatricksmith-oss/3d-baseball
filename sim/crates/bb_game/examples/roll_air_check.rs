//! Throwaway check (not kept as a test): the MLB grounders timed from video (of-throw-video §3,
//! first-to-third note §11: exit speed, launch, fielded depth, pickup time) against the time the
//! game's ball takes to reach that depth on the same line, with 1,500 rpm topspin, no tilt noise.
use bb_math::units::{DEG, FT, MPH, RPM};
use bb_math::{Vec3, m};
use bb_physics::ground::{Field, batted_path};
use bb_physics::{BallState, FlightEnv};
fn main() {
    let env = FlightEnv::default_env();
    let field = Field::default();
    // (play, EV mph, launch deg, depth ft, spray deg (+ toward 1B), MLB pickup s)
    let plays = [("q09", 108.5, 3.0, 215.0, 25.0, 2.88), ("p26", 101.2, 4.0, 254.0, 25.0, 3.57), ("p30", 101.4, -1.0, 228.0, 25.0, 3.80), ("p11", 96.8, -13.0, 249.0, 0.0, 4.50), ("q19", 81.1, -19.0, 219.0, 25.0, 4.25), ("q01", 71.2, -4.0, 278.0, 25.0, 4.40)];
    let mut sum = 0.0;
    for (name, ev, la, depth, spray, mlb) in plays {
        let (a, s) = (la * DEG, spray * DEG);
        let dir = Vec3::new(m::sin(s), m::cos(s), 0.0);
        let v = (dir * m::cos(a) + Vec3::new(0.0, 0.0, m::sin(a))) * (ev * MPH);
        let w = Vec3::new(-m::cos(s), m::sin(s), 0.0) * (1500.0 * RPM);
        let s0 = BallState { r: Vec3::new(0.0, 0.5, 0.9), v, w };
        let path = batted_path(&env, &field, s0, 0.0, |_, _| (0.0, 0.0));
        let mut t = 0.0;
        let p = |t: f64| { let r = path.at(t).0; m::sqrt(r.x * r.x + r.y * r.y) };
        while t < path.t_end() && p(t) < depth * FT { t += 0.001; }
        let reached = p(t) >= depth * FT - 0.01;
        let far = p(path.t_end()) / FT;
        println!("{name} {ev:5.1} mph {la:4.0} deg {depth:3.0} ft: sim {} (stops at {far:.0} ft), MLB {mlb:.2}", if reached { format!("{t:.2} s, {:.1} m/s", path.at(t).1.norm()) } else { "never".into() });
        if reached { sum += mlb - t; }
    }
    println!("mean MLB minus sim (reached): {:.2} s", sum / 6.0);
    // Roll-out: a ball rolling on grass from 25 m/s and 15 m/s, how far.
    for v0 in [15.0, 25.0, 35.0] {
        let s0 = BallState { r: Vec3::new(0.0, 40.0, env.ball.radius + 0.001), v: Vec3::new(0.0, v0, -0.01), w: Vec3::new(-v0 / env.ball.radius, 0.0, 0.0) };
        let path = batted_path(&env, &field, s0, 0.0, |_, _| (0.0, 0.0));
        println!("roll from {v0} m/s on grass: {:.1} m in {:.2} s", path.at(path.t_end()).0.y - 40.0, path.t_end());
    }
}
