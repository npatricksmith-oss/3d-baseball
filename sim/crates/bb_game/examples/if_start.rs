//! Diagnostic (infielders' start, 2026-12-07): when each infielder (1B, 2B, 3B, SS) first moves
//! after contact on every fair ball in play, to compare with Statcast's "first step" (contact to
//! the fielder's first movement toward the ball, MLB.com glossary 2015) and with Kasai et al.
//! 1970 (contact to force onset on a strain-gauge plate). Per infielder per ball: launch angle,
//! whether he secured it first, his move before contact (release to contact), the time from
//! contact until he is 2, 5 and 15 cm from his contact spot, and how far he is at 0.5 and 1.0 s.
//! `-- [first seed] [games]`; docs/calibration/2026-12-07-infield-start.md.
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let first: u64 = a.first().and_then(|s| s.parse().ok()).unwrap_or(0);
    let games: u64 = a.get(1).and_then(|s| s.parse().ok()).unwrap_or(100);
    println!("seed,play,pos,la_deg,ev_mps,first_bounce_m,fielded,pre_m,t2cm,t5cm,t15cm,d05_m,d10_m,toward05_m");
    for seed in first..first + games {
        let mut g = bb_game::game::Game::new(seed, true);
        while let Some(step) = g.step_pitch() {
            let Some(path) = &step.batted else { continue };
            let Some(t_c) = step.facts.iter().find_map(|f| if let bb_rules::Input::BatContact { t } = f { Some(*t) } else { None }) else { continue };
            let b = &step.viz.batted;
            if b.len() < 3 { continue; }
            let (p0, p1) = (b[0], b[1]);
            let dt = p1[0] - p0[0];
            if dt <= 0.0 { continue; }
            let (vx, vy, vz) = ((p1[1] - p0[1]) / dt, (p1[2] - p0[2]) / dt, (p1[3] - p0[3]) / dt);
            let la = vz.atan2(vx.hypot(vy)).to_degrees();
            let ev = (vx * vx + vy * vy + vz * vz).sqrt();
            // Fair only: first bounce (or the ball's direction if none) inside the lines.
            let (fx, fy, fb) = match path.first_bounce() { Some((_, x, y)) => (x, y, x.hypot(y)), None => (vx, vy, f64::NAN) };
            if fy < fx.abs() - 1e-6 { continue; }
            let fielder = step.viz.secured.first().map(|s| s.1 & 0x7F);
            for &(id, at) in step.viz.standing.iter().filter(|s| (3..=6).contains(&(s.0 & 0x7F))) {
                let pos = id & 0x7F;
                let Some(tr) = step.viz.actors.iter().find(|x| x.0 == id).map(|x| &x.1) else { continue };
                let pos_at = |t: f64| {
                    let i = tr.partition_point(|s| s.0 <= t);
                    if i == 0 { return tr.first().map_or(at, |s| s.1); }
                    if i >= tr.len() { return tr[tr.len() - 1].1; }
                    let (a0, a1) = (tr[i - 1], tr[i]);
                    let w = ((t - a0.0) / (a1.0 - a0.0).max(1e-12)).clamp(0.0, 1.0);
                    a0.1 + (a1.1 - a0.1) * w
                };
                let pc = pos_at(t_c);
                let d = |p: bb_math::Vec3, q: bb_math::Vec3| (p.x - q.x).hypot(p.y - q.y);
                let pre = d(pc, at);
                let (mut t2, mut t5, mut t15) = (f64::NAN, f64::NAN, f64::NAN);
                for k in 1..=300 {
                    let t = 0.005 * k as f64;
                    let s = d(pos_at(t_c + t), pc);
                    if t2.is_nan() && s > 0.02 { t2 = t; }
                    if t5.is_nan() && s > 0.05 { t5 = t; }
                    if t15.is_nan() && s > 0.15 { t15 = t; break; }
                }
                let p05 = pos_at(t_c + 0.5);
                // Toward the ball's first bounce (or its direction): the part of his 0.5 s move
                // along the line from him to there.
                let (ux, uy) = { let (ex, ey) = (fx - pc.x, fy - pc.y); let n = ex.hypot(ey).max(1e-9); (ex / n, ey / n) };
                let toward = (p05.x - pc.x) * ux + (p05.y - pc.y) * uy;
                println!(
                    "{seed},{},{pos},{la:.1},{ev:.1},{fb:.1},{},{pre:.3},{t2:.3},{t5:.3},{t15:.3},{:.3},{:.3},{toward:.3}",
                    step.play, (fielder == Some(pos)) as u8, d(p05, pc), d(pos_at(t_c + 1.0), pc)
                );
            }
        }
    }
}
