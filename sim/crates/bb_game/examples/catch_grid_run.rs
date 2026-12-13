//! Diagnostic (fly-ball hits, fielding, 2026-12-13; docs/calibration/2026-12-13-going-back-catches.md):
//! `catch_grid` plus where and how the catch was made. Extra columns: the ball's height at the
//! catch, m; the distance from the nearest outfielder's spot to the ball at the catch, ft; the
//! catch time from the release, s; the catcher's body distance from that spot, ft; his speed
//! at the catch, m/s; how long he had been under 2 m/s before it, s; the ball's place at the
//! catch along and across his run, m; the ball's level speed along his run, m/s; and the
//! nearest man's progress toward the landing point 1, 2, 4 and 4.5 s after the release, ft
//! (3 s is `jump_ft`). `-- [first seed] [games]`.
use bb_rules::Event;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let first: u64 = a.first().and_then(|s| s.parse().ok()).unwrap_or(0);
    let games: u64 = a.get(1).and_then(|s| s.parse().ok()).unwrap_or(300);
    println!("seed,play,opp_s,dist_ft,hang_s,caught,catcher,how,gap_m,dove,wall_first,jump_ft,dir_deg,carry_ft,of_pos,catch_z,catch_dist_ft,catch_t_s,body_dist_ft,speed_at_catch,wait_s,rel_fwd,rel_side,ball_vh_along,j1,j2,j4,j45");
    for seed in first..first + games {
        let mut g = bb_game::game::Game::new(seed, true);
        while let Some(step) = g.step_pitch() {
            let Some(path) = &step.batted else { continue };
            if step.viz.beyond.is_some() {
                continue;
            }
            let Some((t_land, lx, ly)) = path.first_bounce() else { continue };
            // Fair territory, out past the infield.
            if ly < lx.abs() - 1e-6 || (lx * lx + ly * ly).sqrt() < 45.0 {
                continue;
            }
            let wall = path.walls.first().is_some_and(|w| w.0 < t_land);
            let t_rel = step.pitch_flight.first().t;
            let t_contact = step.facts.iter().find_map(|f| if let bb_rules::Input::BatContact { t } = f { Some(*t) } else { None });
            let Some(t_contact) = t_contact else { continue };
            let t_down = if wall { path.walls[0].0 } else { t_land };
            let (dx, dy) = if wall { (path.walls[0].1, path.walls[0].2) } else { (lx, ly) };
            // The nearest outfielder's spot at the release.
            let Some(&(of, at)) = step.viz.standing.iter().filter(|s| (7..=9).contains(&(s.0 & 0x7F))).min_by(|p, q| {
                let d = |v: bb_math::Vec3| (v.x - dx).hypot(v.y - dy);
                d(p.1).total_cmp(&d(q.1))
            }) else {
                continue;
            };
            let dist_ft = (at.x - dx).hypot(at.y - dy) / 0.3048;
            let catch = step.rules_events.iter().find_map(|e| if let Event::Catch { fielder } = e { Some(*fielder) } else { None });
            let (mut how, mut gap, mut catcher) = ("", f64::NAN, 0u16);
            let (mut cz, mut cd, mut ct, mut bd) = (f64::NAN, f64::NAN, f64::NAN, f64::NAN);
            let (mut vc, mut wait) = (f64::NAN, f64::NAN);
            let (mut rf, mut rs, mut bva) = (f64::NAN, f64::NAN, f64::NAN);
            if let Some(fid) = catch {
                if let Some(&(ts, who)) = step.viz.secured.first() {
                    catcher = who & 0x7F;
                    let _ = fid;
                    let dove = step.viz.dives.iter().any(|d| d.1 == who && (d.0 - ts).abs() < 1e-6);
                    let body = step.viz.actors.iter().find(|a| a.0 == who).and_then(|a| a.1.iter().rev().find(|s| s.0 <= ts + 1e-9).map(|s| s.1));
                    let ball = step.viz.batted.iter().rev().find(|s| s[0] <= ts + 1e-9);
                    if let (Some(b), Some(p)) = (body, ball) {
                        gap = (b.x - p[1]).hypot(b.y - p[2]);
                        cz = p[3]; cd = (p[1] - at.x).hypot(p[2] - at.y) / 0.3048; ct = ts - t_rel; bd = (b.x - at.x).hypot(b.y - at.y) / 0.3048;
                    }
                    if let Some(a) = step.viz.actors.iter().find(|a| a.0 == who) {
                        let sm: Vec<_> = a.1.iter().filter(|s| s.0 <= ts + 1e-9).collect();
                        let n = sm.len();
                        if n >= 3 {
                            let sp = |i: usize| { let (p, q) = (sm[i - 1], sm[i]); (q.1.x - p.1.x).hypot(q.1.y - p.1.y) / (q.0 - p.0).max(1e-9) };
                            vc = sp(n - 1);
                            // time since he was last moving faster than 2 m/s
                            let mut k = n - 1;
                            while k >= 1 && sp(k) < 2.0 { k -= 1; }
                            wait = ts - sm[k].0;
                            let (p0, q0) = (sm[n - 2].1, sm[n - 1].1);
                            let (vx, vy) = (q0.x - p0.x, q0.y - p0.y);
                            let vn = vx.hypot(vy);
                            if vn > 1e-6 {
                                let (ux, uy) = (vx / vn, vy / vn);
                                if let Some(bp) = step.viz.batted.iter().rev().find(|s| s[0] <= ts + 1e-9) {
                                    let (rx, ry) = (bp[1] - q0.x, bp[2] - q0.y);
                                    rf = rx * ux + ry * uy; rs = (rx * uy - ry * ux).abs();
                                    let i = step.viz.batted.iter().position(|s| s[0] > ts).unwrap_or(1).max(1);
                                    let (b0, b1) = (step.viz.batted[i - 1], step.viz.batted[i.min(step.viz.batted.len() - 1)]);
                                    let dtb = (b1[0] - b0[0]).max(1e-9);
                                    bva = ((b1[1] - b0[1]) * ux + (b1[2] - b0[2]) * uy) / dtb;
                                }
                            }
                        }
                    }
                    how = if dove { "dive" } else if gap > bb_game::live::REACH_M + 1e-6 { "stretch" } else { "stand" };
                }
            }
            let dove = step.viz.dives.iter().any(|d| d.1 == of);
            // Statcast's jump: feet the nearest man covered toward the ball's spot in the
            // first 3 s after the release.
            let u = ((dx - at.x) / (at.x - dx).hypot(at.y - dy).max(1e-9), (dy - at.y) / (at.x - dx).hypot(at.y - dy).max(1e-9));
            let jump_ft = step.viz.actors.iter().find(|a| a.0 == of).and_then(|a| a.1.iter().rev().find(|s| s.0 <= t_rel + 3.0 + 1e-9)).map_or(f64::NAN, |s| ((s.1.x - at.x) * u.0 + (s.1.y - at.y) * u.1) / 0.3048);
            // Direction of the ball's spot from the nearest man, as Statcast's catch probability
            // splits it: 0 deg = toward home plate, 180 = straight back (2026-12-07).
            let dir_deg = {
                let (hx, hy) = (-at.x, -at.y);
                let (bx, by) = (dx - at.x, dy - at.y);
                bb_math::m::atan2(hx * by - hy * bx, hx * bx + hy * by).to_degrees().abs()
            };
            let jt = |tt: f64| step.viz.actors.iter().find(|a| a.0 == of).and_then(|a| a.1.iter().rev().find(|s| s.0 <= t_rel + tt + 1e-9)).map_or(f64::NAN, |s| ((s.1.x - at.x) * u.0 + (s.1.y - at.y) * u.1) / 0.3048);
            let (j1, j2, j4, j45) = (jt(1.0), jt(2.0), jt(4.0), jt(4.5));
            let carry_ft = dx.hypot(dy) / 0.3048;
            println!(
                "{seed},{},{:.3},{dist_ft:.1},{:.3},{},{catcher},{how},{gap:.3},{},{},{jump_ft:.1},{dir_deg:.1},{carry_ft:.1},{},{cz:.2},{cd:.1},{ct:.3},{bd:.1},{vc:.2},{wait:.2},{rf:.2},{rs:.2},{bva:.1},{j1:.1},{j2:.1},{j4:.1},{j45:.1}",
                step.play,
                t_down - t_rel,
                t_down - t_contact,
                catch.is_some() as u8,
                dove as u8,
                wall as u8,
                of & 0x7F
            );
        }
    }
}
