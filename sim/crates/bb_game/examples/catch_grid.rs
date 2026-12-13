//! Diagnostic (fielders' reach, stretch and dive, 2026-12-07): every fair fly or liner to the
//! outfield, measured as Statcast's catch-rate breakdown measures it
//! (baseballsavant.mlb.com/statcast_catch_probability): the opportunity time from the pitch's
//! release to where the ball comes down, and the distance from the nearest outfielder's spot
//! at the release to that point. One CSV line per ball: opportunity time s, distance ft,
//! caught (by anyone, before it touched ground or wall), the catcher's position number, how
//! the catch was made (`stand`: glove within the reach, `stretch`, `dive`), the level gap
//! from the catcher's body to the ball at the catch, m, and whether the nearest man dove.
//! `-- [first seed] [games]`; analysed by `analysis/statcast/catch_grid.py`.
use bb_rules::Event;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let first: u64 = a.first().and_then(|s| s.parse().ok()).unwrap_or(0);
    let games: u64 = a.get(1).and_then(|s| s.parse().ok()).unwrap_or(300);
    println!("seed,play,opp_s,dist_ft,hang_s,caught,catcher,how,gap_m,dove,wall_first,jump_ft,dir_deg,carry_ft,of_pos,catch_z,fence_gap_ft");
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
            let (mut how, mut gap, mut catcher, mut catch_z) = ("", f64::NAN, 0u16, f64::NAN);
            if let Some(fid) = catch {
                if let Some(&(ts, who)) = step.viz.secured.first() {
                    catcher = who & 0x7F;
                    let _ = fid;
                    let dove = step.viz.dives.iter().any(|d| d.1 == who && (d.0 - ts).abs() < 1e-6);
                    let body = step.viz.actors.iter().find(|a| a.0 == who).and_then(|a| a.1.iter().rev().find(|s| s.0 <= ts + 1e-9).map(|s| s.1));
                    let ball = step.viz.batted.iter().rev().find(|s| s[0] <= ts + 1e-9);
                    if let (Some(b), Some(p)) = (body, ball) {
                        gap = (b.x - p[1]).hypot(b.y - p[2]);
                        catch_z = p[3];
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
            let carry_ft = dx.hypot(dy) / 0.3048;
            // Projected landing (or wall touch) less the fence at that field angle, ft (2026-12-13:
            // Statcast's wall ball is within 8 ft of the wall).
            let fence_gap_ft = (dx.hypot(dy) - bb_physics::ground::Field::default().fence_at(bb_math::m::atan2(dx, dy))) / 0.3048;
            println!(
                "{seed},{},{:.3},{dist_ft:.1},{:.3},{},{catcher},{how},{gap:.3},{},{},{jump_ft:.1},{dir_deg:.1},{carry_ft:.1},{},{catch_z:.3},{fence_gap_ft:.1}",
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
