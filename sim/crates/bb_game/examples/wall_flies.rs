//! Diagnostic (deep flies at the wall, 2026-12-07; docs/calibration/2026-12-07-wall-flies.md):
//! one CSV line per fair fly launched 25-50 deg, no home run, that comes down (ground or wall)
//! within 60 ft of the fence. Columns: launch deg, carry minus fence ft (negative: short of
//! it), wall first, hang s, caught, catcher, ball height at the catch m, the catcher's time in
//! hand s (catch time minus the first time he was within 1 m, level, of where he caught it),
//! his speed 0.3 s before the catch m/s, his body's distance to the fence at the catch ft.
//! `-- <first seed> <games>`.
use bb_rules::Event;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let first: u64 = a.first().and_then(|s| s.parse().ok()).unwrap_or(0);
    let games: u64 = a.get(1).and_then(|s| s.parse().ok()).unwrap_or(300);
    println!("seed,play,la_deg,rel_ft,wall_first,hang_s,caught,catcher,catch_z,spare_s,v_before,body_fence_ft");
    for seed in first..first + games {
        let mut g = bb_game::game::Game::new(seed, true);
        let field = g.field().clone();
        while let Some(step) = g.step_pitch() {
            let Some((_, la, _)) = step.record.batted else { continue };
            let la = la.to_degrees();
            if !(25.0..=50.0).contains(&la) || step.viz.beyond.is_some() {
                continue;
            }
            let Some(path) = &step.batted else { continue };
            let Some((t_land, lx, ly)) = path.first_bounce() else { continue };
            if ly < lx.abs() - 1e-6 {
                continue;
            }
            let wall = path.walls.first().is_some_and(|w| w.0 < t_land);
            let (t_down, dx, dy) = if wall { path.walls[0] } else { (t_land, lx, ly) };
            let theta = bb_math::m::atan2(dx, dy);
            let fence = field.fence_at(theta);
            let rel_ft = (dx.hypot(dy) - fence) / 0.3048;
            if rel_ft < -60.0 {
                continue;
            }
            let Some(t_contact) = step.facts.iter().find_map(|f| if let bb_rules::Input::BatContact { t } = f { Some(*t) } else { None }) else { continue };
            let caught = step.rules_events.iter().any(|e| matches!(e, Event::Catch { .. }));
            let (mut catcher, mut cz, mut spare, mut vb, mut bf) = (0u16, f64::NAN, f64::NAN, f64::NAN, f64::NAN);
            if caught {
                if let Some(&(tc, who)) = step.viz.secured.first() {
                    catcher = who & 0x7F;
                    if let Some(b) = step.viz.batted.iter().rev().find(|s| s[0] <= tc + 1e-9) {
                        cz = b[3];
                    }
                    if let Some((_, tr)) = step.viz.actors.iter().find(|a| a.0 == who) {
                        if let Some(&(_, pc)) = tr.iter().rev().find(|s| s.0 <= tc + 1e-9) {
                            let arr = tr.iter().find(|s| (s.1.x - pc.x).hypot(s.1.y - pc.y) < 1.0).map(|s| s.0);
                            spare = arr.map_or(f64::NAN, |ta| tc - ta);
                            let r = pc.x.hypot(pc.y);
                            bf = (field.fence_at(bb_math::m::atan2(pc.x, pc.y)) - r) / 0.3048;
                            let p0 = tr.iter().rev().find(|s| s.0 <= tc - 0.3 + 1e-9);
                            let p1 = tr.iter().rev().find(|s| s.0 <= tc - 0.2 + 1e-9);
                            if let (Some(a0), Some(a1)) = (p0, p1) {
                                if a1.0 > a0.0 {
                                    vb = (a1.1 - a0.1).norm() / (a1.0 - a0.0);
                                }
                            }
                        }
                    }
                }
            }
            println!(
                "{seed},{},{la:.1},{rel_ft:.1},{},{:.3},{},{catcher},{cz:.2},{spare:.3},{vb:.2},{bf:.1}",
                step.play,
                wall as u8,
                t_down - t_contact,
                caught as u8
            );
        }
    }
}
