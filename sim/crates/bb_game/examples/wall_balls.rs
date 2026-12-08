//! Diagnostic (balls at the wall, 2026-12-08): one CSV row per hit (1B/2B/3B) fielded first by an
//! outfielder where the ball reached the outfield wall before it was secured: how it reached it
//! (in the air, after bouncing, or rolling and stopped dead), the ball's height and speed there,
//! when, the securing fielder's distance from the wall point at that moment, and when and how
//! far from the wall he secured it. `-- [games] [first seed]`; four threads.
use bb_game::{game::Game, play::FielderAttrs};
use bb_physics::ground::{Segment, SegmentEnd};
use bb_rules::{Input, Touch};
use bb_stats::scorer::Outcome;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let n: u64 = a.get(1).map_or(300, |x| x.parse().unwrap());
    let first: u64 = a.get(2).map_or(0, |x| x.parse().unwrap());
    let rows: Vec<String> = std::thread::scope(|s| {
        let hs: Vec<_> = (0..4u64).map(|k| s.spawn(move || {
            let mut out = Vec::new();
            for seed in (first..first + n).filter(|x| x % 4 == k) {
                let mut g = Game::new(seed, true).with_fielders(core::array::from_fn(FielderAttrs::average));
                let field = bb_physics::ground::Field::default();
                loop {
                    let Some(st) = g.step_pitch() else { break };
                    let Some(r) = st.scorer_ruling else { continue };
                    let bases = match r.outcome { Outcome::Hit(b) => b, _ => continue };
                    let Some(path) = &st.batted else { continue };
                    let Some((ev, la, _)) = st.record.batted else { continue };
                    let f = &st.facts;
                    let t_c = f.iter().find_map(|x| match *x { Input::BatContact { t } => Some(t), _ => None }).unwrap_or(0.0);
                    let Some((ts, who, sx, sy)) = f.iter().find_map(|x| match *x { Input::GloveSecured { t, fielder, x, y } => Some((t, fielder, x, y)), _ => None }) else { continue };
                    let d_sec = sx.hypot(sy);
                    if d_sec < 70.0 { continue; }
                    // How it reached the wall.
                    let wall_air = f.iter().find_map(|x| match *x { Input::BallTouched { t, what: Touch::Wall { x, y } } if t < ts => Some((t, x, y)), _ => None });
                    let n_bounce_before = |tw: f64| path.bounces.iter().filter(|b| b.0 < tw).count();
                    // A roll stopped dead at the wall: the path's last roll ends within 0.3 m of the boundary.
                    let mut roll_stop = None;
                    let mut v_arrive = f64::NAN; let mut t_arrive = f64::NAN;
                    for seg in &path.segments {
                        if let Segment::Roll { t0, r0, v0, t_stop, .. } = seg {
                            let (p, _) = path.at(*t_stop);
                            if field.ball_clearance(p.x, p.y, 0.037).dist < 0.3 {
                                roll_stop = Some((*t_stop, p.x, p.y));
                                // The law's roll (no stop at the wall): speed and time on reaching it.
                                let law = field.surface_at(r0.x, r0.y).mu_r * 9.80665;
                                let d = (p - *r0).norm(); let u = v0.norm();
                                let v2 = u * u - 2.0 * law * d;
                                if v2 > 0.0 { v_arrive = v2.sqrt(); t_arrive = t0 + (u - v_arrive) / law; }
                            }
                        }
                    }
                    let (kind, tw, wx, wy) = match (wall_air, roll_stop) {
                        (Some((t, x, y)), _) => (if n_bounce_before(t) == 0 { "air" } else { "bounced" }, t, x, y),
                        (None, Some((t, x, y))) if t < ts + 1.0 => ("rolled", t, x, y),
                        _ => ("none", f64::NAN, f64::NAN, f64::NAN),
                    };
                    let ang = bb_math::m::atan2(sx, sy).to_degrees();
                    let (zw, vw) = if tw.is_nan() { (f64::NAN, f64::NAN) } else { let (p, v) = path.at(tw - 1e-6); (p.z, v.norm()) };
                    let Some((_, tr)) = st.viz.actors.iter().find(|(id, _)| *id == who) else { continue };
                    let at = |t: f64| tr.iter().min_by(|a, b| (a.0 - t).abs().total_cmp(&(b.0 - t).abs())).map(|p| p.1).unwrap();
                    let (fd_wall, sec_from_wall) = if tw.is_nan() { (f64::NAN, f64::NAN) } else {
                        let pf = at(tw);
                        ((pf.x - wx).hypot(pf.y - wy), (sx - wx).hypot(sy - wy))
                    };
                    let fence_d = field.fence_at(bb_math::m::atan2(sx, sy)) - d_sec;
                    let _ = SegmentEnd::Wall;
                    out.push(format!("{seed},{},{bases},{who},{:.1},{:.1},{:.2},{d_sec:.1},{ang:.1},{fence_d:.1},{kind},{:.2},{zw:.2},{vw:.1},{fd_wall:.1},{sec_from_wall:.1},{v_arrive:.1},{:.2}",
                        st.play, ev / 0.44704, la.to_degrees(), ts - t_c, tw - t_c, t_arrive - t_c));
                }
            }
            out
        })).collect();
        hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    println!("seed,play,bases,who,ev_mph,la,sec_t,sec_m,sec_ang,sec_to_fence,kind,wall_t,wall_z,wall_v,f_to_wall_at_touch,sec_from_wall,law_v_at_wall,law_t_at_wall");
    for r in rows { println!("{r}"); }
}
