//! Throwaway check (2026-12-13, docs/calibration/2026-12-13-hard-grounder-pickup.md): time for the
//! game's ball to reach the Statcast depth of each timed MLB grounder (stdin: id,ev,la,depth_ft,mlb_s),
//! straight out, 1,500 rpm topspin (`RPM=<rpm>` for another), no tilt noise.
use bb_math::units::{DEG, FT, MPH, RPM};
use bb_math::{Vec3, m};
use bb_physics::ground::{Field, batted_path};
use bb_physics::{BallState, FlightEnv};
use std::io::BufRead;
fn main() {
    let env = FlightEnv::default_env();
    let field = Field::default();
    let mut gaps = Vec::new();
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        let f: Vec<&str> = line.split(',').collect();
        let (id, ev, la, depth, mlb): (&str, f64, f64, f64, f64) = (f[0], f[1].parse().unwrap(), f[2].parse().unwrap(), f[3].parse().unwrap(), f[4].parse().unwrap());
        let s = 0.0f64;
        let a = la * DEG;
        let dir = Vec3::new(m::sin(s), m::cos(s), 0.0);
        let v = (dir * m::cos(a) + Vec3::new(0.0, 0.0, m::sin(a))) * (ev * MPH);
        let w = Vec3::new(-m::cos(s), m::sin(s), 0.0) * (std::env::var("RPM").ok().and_then(|v| v.parse::<f64>().ok()).unwrap_or(1500.0) * RPM);
        let s0 = BallState { r: Vec3::new(0.0, 0.5, 0.9), v, w };
        let path = batted_path(&env, &field, s0, 0.0, |_, _| (0.0, 0.0));
        let p = |t: f64| { let r = path.at(t).0; m::sqrt(r.x * r.x + r.y * r.y) };
        let mut t = 0.0;
        while t < path.t_end() && p(t) < depth * FT { t += 0.001; }
        let reached = p(t) >= depth * FT - 0.01;
        let b: Vec<String> = path.bounces.iter().map(|(bt, x, y)| format!("{bt:.2}@{:.0}", (x * x + y * y).sqrt())).collect();
        println!("{id} {ev:5.1} {la:4.0} {depth:3.0}ft MLB {mlb:.2} sim {} gap {:+.2} v {:.1} | {}", if reached { format!("{t:.2}") } else { "never".into() }, mlb - t, path.at(t).1.norm(), b.join(" "));
        if reached { gaps.push(mlb - t); }
    }
    gaps.sort_by(|a, b| a.partial_cmp(b).unwrap());
    println!("n {} median gap {:+.2}", gaps.len(), gaps[gaps.len() / 2]);
}
