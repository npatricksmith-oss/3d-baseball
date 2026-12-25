//! Diagnostic (two-out wall doubles, 2026-12-04): for fair batted balls in games that come
//! down in the outfield, take the true state `dt` s before the first bounce and fly it to the
//! ground (a) with the world's physics and the true spin, (b) with the true spin's backspin
//! part only, (c) with the observer's believed flight (`believed_flight`). Prints the median
//! depth miss (along home → landing, m) by launch-angle bin. `-- [games]`
use bb_game::live::believed_flight;
use bb_math::Vec3;
use bb_physics::{BallState, FlightEnv};
fn fly(env: &FlightEnv, mut s: BallState) -> Vec3 {
    let dt = 0.001;
    for _ in 0..20000 {
        let n = env.step(&s, dt);
        if n.r.z <= env.ball.radius { let f = (s.r.z - env.ball.radius) / (s.r.z - n.r.z); return s.r + (n.r - s.r) * f; }
        s = n;
    }
    s.r
}
fn med(v: &mut Vec<f64>) -> f64 { if v.is_empty() { return f64::NAN } v.sort_by(|a, b| a.total_cmp(b)); v[v.len() / 2] }
fn main() {
    let n: u64 = std::env::args().nth(1).map_or(60, |x| x.parse().unwrap());
    let bins = [(5.0, 12.0), (12.0, 20.0), (20.0, 25.0), (25.0, 35.0), (35.0, 50.0)];
    let mut spin: Vec<[Vec<f64>; 2]> = (0..bins.len()).map(|_| Default::default()).collect();
    let mut lad: Vec<[Vec<f64>; 3]> = (0..bins.len()).map(|_| Default::default()).collect();
    let mut spin0: Vec<Vec<f64>> = vec![Vec::new(); bins.len()];
    let mut acc: Vec<[Vec<f64>; 9]> = (0..bins.len()).map(|_| Default::default()).collect();
    for seed in 0..n {
        let mut g = bb_game::game::Game::new(seed, false);
        while let Some(st) = g.step_pitch() {
            let (Some((_, la, _)), Some(path)) = (st.record.batted, &st.batted) else { continue };
            let la = la.to_degrees();
            let Some(k) = bins.iter().position(|b| la >= b.0 && la < b.1) else { continue };
            let Some((t_land, lx, ly)) = path.first_bounce() else { continue };
            if path.walls.first().is_some_and(|w| w.0 < t_land) { continue; }
            let land = Vec3::new(lx, ly, 0.0);
            if land.norm() < 50.0 { continue; }
            let Some(bb_physics::ground::Segment::Flight { tr, .. }) = path.segments.first() else { continue };
            let t0 = tr.knots[0].t;
            { let s0 = tr.knots[0].s; let h = Vec3::new(s0.v.x, s0.v.y, 0.0).normalized(); spin0[k].push(s0.w.dot(Vec3::new(h.y, -h.x, 0.0)) * 30.0 / core::f64::consts::PI); }
            let env = FlightEnv::default_env();
            for (j, dt) in [2.0, 1.0, 0.5].iter().enumerate() {
                let t = t_land - dt;
                if t <= t0 + 0.05 { continue; }
                let kn = tr.knots.iter().min_by(|a, b| (a.t - t).abs().total_cmp(&(b.t - t).abs())).unwrap();
                let s = kn.s;
                let out = land.normalized();
                let lnd = |p: Vec3| (Vec3::new(p.x, p.y, 0.0) - land).dot(out);
                let a = fly(&env, s);
                let h = Vec3::new(s.v.x, s.v.y, 0.0).normalized();
                let axis = Vec3::new(h.y, -h.x, 0.0);
                let back = axis * s.w.dot(axis);
                let b = fly(&env, BallState { w: back, ..s });
                let (benv, bw) = believed_flight(&env, s.v, Some((kn.t - t0, tr.knots[0].s.v)));
                let c = fly(&benv, BallState { w: bw, ..s });
                if j == 1 {
                    let since = kn.t - t0; let rpm = core::f64::consts::PI / 30.0;
                    let ve = s.v; let crude = Vec3::new(ve.x, ve.y, ve.z + bb_math::units::G * since);
                    let la_c = bb_math::m::atan2(crude.z, bb_math::m::hypot(crude.x, crude.y));
                    let w0 = axis * (bb_game::live::spin_table(&bb_game::live::SPIN_BACK_RPM, la_c, crude.norm()) * rpm);
                    let env0 = FlightEnv { unseen_spin: bb_game::live::spin_table(&bb_game::live::SPIN_REST_RPM, la_c, crude.norm()) * rpm, ..env };
                    let mut b = BallState { r: Vec3::ZERO, v: ve, w: w0 }; let mut left = since; while left > 1e-9 { let h = left.min(0.01); b = env0.step(&b, -h); left -= h; }
                    lad[k][0].push(la); lad[k][1].push(la_c.to_degrees()); lad[k][2].push(bb_math::m::atan2(b.v.z, bb_math::m::hypot(b.v.x, b.v.y)).to_degrees());
                }
                if j == 1 { spin[k][0].push(s.w.dot(axis) * 30.0 / core::f64::consts::PI); spin[k][1].push(bw.dot(axis) * 30.0 / core::f64::consts::PI); }
                acc[k][j * 3].push(lnd(a)); acc[k][j * 3 + 1].push(lnd(b)); acc[k][j * 3 + 2].push(lnd(c));
            }
        }
    }
    println!("median depth miss, m, at 2 / 1 / 0.5 s before landing: true spin | backspin only | believed");
    for (k, b) in bins.iter().enumerate() {
        let mut row = String::new();
        for j in 0..3 { row += &format!("  {:+6.2} {:+6.2} {:+6.2} |", med(&mut acc[k][j*3].clone()), med(&mut acc[k][j*3+1].clone()), med(&mut acc[k][j*3+2].clone())); }
        println!("LA {:>2}-{:<2} n {:4}:{row}  backspin 1 s out: true {:.0} believed {:.0} rpm", b.0, b.1, acc[k][3].len(), med(&mut spin[k][0].clone()), med(&mut spin[k][1].clone()));
        println!("   launch angle: true {:.1}, crude {:.1}, flown back {:.1}; true launch backspin {:.0}", med(&mut lad[k][0].clone()), med(&mut lad[k][1].clone()), med(&mut lad[k][2].clone()), med(&mut spin0[k].clone()));
    }
}
