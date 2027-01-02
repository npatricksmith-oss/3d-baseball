//! Diagnostic (outfielders' jump, 2026-12-07): Statcast's Outfielder Jump split for every fair
//! fly or liner to the outfield, measured on the nearest outfielder (his spot at the pitch's
//! release to where the ball comes down, as `catch_grid`). From the release: reaction = feet
//! from his spot at 1.5 s (any direction); burst = feet from his 1.5 s point to his 3.0 s point
//! (any direction); jump = feet toward the ball's spot at 3.0 s; route = reaction + burst - jump.
//! Also path length in each window, time of contact after release, when he first moves, and
//! his top speed by 3 s. `-- [first seed] [games]`; analysed by `analysis/statcast/of_jump.py`.
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let first: u64 = a.first().and_then(|s| s.parse().ok()).unwrap_or(0);
    let games: u64 = a.get(1).and_then(|s| s.parse().ok()).unwrap_or(300);
    println!("seed,play,opp_s,dist_ft,contact_s,caught,reaction_ft,burst_ft,jump_ft,path15_ft,path30_ft,move_s,vmax3_fps,v15_fps,catcher_is_of,lateral_ft,depth_ft,sprint1s_fps,path_all_ft,end_gap_ft,disp_end_ft");
    for seed in first..first + games {
        let mut g = bb_game::game::Game::new(seed, true);
        // `BB_OUTFIELD_FLY` turns the physical outfield on (see `live::outfield_fly::Config::parse`).
        if let Ok(text) = std::env::var("BB_OUTFIELD_FLY") {
            let config =
                bb_game::live::outfield_fly::Config::parse(&text).expect("BB_OUTFIELD_FLY");
            g = g.with_outfield_fly(config);
        }
        while let Some(step) = g.step_pitch() {
            let Some(path) = &step.batted else { continue };
            if step.viz.beyond.is_some() {
                continue;
            }
            let Some((t_land, lx, ly)) = path.first_bounce() else { continue };
            if ly < lx.abs() - 1e-6 || (lx * lx + ly * ly).sqrt() < 45.0 {
                continue;
            }
            let wall = path.walls.first().is_some_and(|w| w.0 < t_land);
            let t_rel = step.pitch_flight.first().t;
            let Some(t_contact) = step.facts.iter().find_map(|f| if let bb_rules::Input::BatContact { t } = f { Some(*t) } else { None }) else { continue };
            let t_down = if wall { path.walls[0].0 } else { t_land };
            let (dx, dy) = if wall { (path.walls[0].1, path.walls[0].2) } else { (lx, ly) };
            let Some(&(of, at)) = step.viz.standing.iter().filter(|s| (7..=9).contains(&(s.0 & 0x7F))).min_by(|p, q| {
                let d = |v: bb_math::Vec3| (v.x - dx).hypot(v.y - dy);
                d(p.1).total_cmp(&d(q.1))
            }) else {
                continue;
            };
            let dist = (at.x - dx).hypot(at.y - dy);
            let u = ((dx - at.x) / dist.max(1e-9), (dy - at.y) / dist.max(1e-9));
            // Lateral and depth parts of the way to the ball (depth: away from home, +back).
            let r = (at.x.hypot(at.y)).max(1e-9);
            let (ox, oy) = (at.x / r, at.y / r);
            let depth = (dx - at.x) * ox + (dy - at.y) * oy;
            let lat = ((dx - at.x) * oy - (dy - at.y) * ox).abs();
            let Some(tr) = step.viz.actors.iter().find(|a| a.0 == of).map(|a| &a.1) else { continue };
            let pos_at = |t: f64| {
                let i = tr.partition_point(|s| s.0 <= t);
                if i == 0 { return tr.first().map_or(at, |s| s.1); }
                if i >= tr.len() { return tr[tr.len() - 1].1; }
                let (a0, a1) = (tr[i - 1], tr[i]);
                let w = ((t - a0.0) / (a1.0 - a0.0).max(1e-12)).clamp(0.0, 1.0);
                a0.1 + (a1.1 - a0.1) * w
            };
            let p15 = pos_at(t_rel + 1.5);
            let p30 = pos_at(t_rel + 3.0);
            let fd = |p: bb_math::Vec3, q: bb_math::Vec3| (p.x - q.x).hypot(p.y - q.y) / 0.3048;
            let reaction = fd(p15, at);
            let burst = fd(p30, p15);
            let jump = ((p30.x - at.x) * u.0 + (p30.y - at.y) * u.1) / 0.3048;
            let (mut l15, mut l30, mut moved, mut vmax, mut v15) = (0.0, 0.0, f64::NAN, 0.0f64, 0.0);
            let n = 300;
            let mut prev = pos_at(t_rel);
            for k in 1..=n {
                let t = t_rel + 3.0 * k as f64 / n as f64;
                let p = pos_at(t);
                let s = fd(p, prev);
                if t <= t_rel + 1.5 + 1e-9 { l15 += s } else { l30 += s }
                let v = s / (3.0 / n as f64);
                if moved.is_nan() && fd(p, at) > 0.5 / 0.3048 * 0.1 { moved = t - t_rel; }
                vmax = vmax.max(v);
                if (t - t_rel - 1.5).abs() < 0.006 { v15 = v; }
                prev = p;
            }
            // Statcast sprint speed's window: the most ground covered in any 1 s, from the
            // release until the ball comes down (path length, 0.02 s steps).
            let mut sprint = 0.0f64;
            let t_end = t_down.min(t_rel + 12.0);
            let mut t0 = t_rel;
            while t0 + 1.0 <= t_end + 1e-9 {
                let mut l = 0.0;
                let mut q = pos_at(t0);
                for k in 1..=25 {
                    let p = pos_at(t0 + 0.04 * k as f64);
                    l += fd(p, q);
                    q = p;
                }
                sprint = sprint.max(l);
                t0 += 0.04;
            }
            // The whole run, release to the ball coming down: ground covered, and where he
            // ended against the ball's spot.
            let (mut path_all, mut q) = (0.0, pos_at(t_rel));
            let nn = ((t_down - t_rel) / 0.02).ceil() as usize;
            for k in 1..=nn {
                let p = pos_at((t_rel + 0.02 * k as f64).min(t_down));
                path_all += fd(p, q);
                q = p;
            }
            let pe = pos_at(t_down);
            let end_gap = (pe.x - dx).hypot(pe.y - dy) / 0.3048;
            let disp_end = fd(pe, at);
            let caught = step.rules_events.iter().any(|e| matches!(e, bb_rules::Event::Catch { .. }));
            let catcher_of = step.viz.secured.first().is_some_and(|s| (7..=9).contains(&(s.1 & 0x7F)));
            println!(
                "{seed},{},{:.3},{:.1},{:.3},{},{reaction:.2},{burst:.2},{jump:.2},{l15:.2},{l30:.2},{moved:.3},{vmax:.2},{v15:.2},{},{:.1},{:.1},{sprint:.2},{path_all:.1},{end_gap:.1},{disp_end:.1}",
                step.play, t_down - t_rel, dist / 0.3048, t_contact - t_rel, caught as u8, catcher_of as u8, lat / 0.3048, depth / 0.3048
            );
        }
    }
}
