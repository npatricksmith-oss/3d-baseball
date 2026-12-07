//! Diagnostic (short fly balls, 2026-12-07; docs/calibration/2026-12-07-short-flies.md): one
//! CSV line per fair fly launched 20-60 deg that first comes down 120-280 ft from home plate.
//! Columns: exit speed mph, launch deg, carry ft, hang s (contact to coming down), landing x, y
//! (m), caught, catcher position number (0 none), for the catcher (else the nearest man) his
//! distance ft from his spot at the release to the landing point and the direction of that
//! run (deg, 0 = toward home plate, 180 = straight back), the nearest infielder's and the
//! nearest outfielder's distance ft, and lefty batter.
//! `-- <first seed> <games>`.
use bb_rules::Event;

fn dir_deg(at: bb_math::Vec3, dx: f64, dy: f64) -> f64 {
    let (hx, hy) = (-at.x, -at.y);
    let (bx, by) = (dx - at.x, dy - at.y);
    bb_math::m::atan2(hx * by - hy * bx, hx * bx + hy * by).to_degrees().abs()
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let first: u64 = a.first().and_then(|s| s.parse().ok()).unwrap_or(0);
    let games: u64 = a.get(1).and_then(|s| s.parse().ok()).unwrap_or(300);
    println!("seed,play,ev_mph,la_deg,carry_ft,hang_s,land_x,land_y,caught,catcher,run_ft,run_dir,if_ft,of_ft,lefty");
    for seed in first..first + games {
        let mut g = bb_game::game::Game::new(seed, true);
        while let Some(step) = g.step_pitch() {
            let Some((ev, la, _)) = step.record.batted else { continue };
            let (ev, la) = (ev / 0.44704, la.to_degrees());
            if !(20.0..=60.0).contains(&la) {
                continue;
            }
            let Some(path) = &step.batted else { continue };
            if step.viz.beyond.is_some() {
                continue;
            }
            let Some((t_land, lx, ly)) = path.first_bounce() else { continue };
            if ly < lx.abs() - 1e-6 {
                continue; // foul
            }
            let carry = lx.hypot(ly) / 0.3048;
            if !(120.0..=280.0).contains(&carry) {
                continue;
            }
            let Some(t_contact) = step.facts.iter().find_map(|f| if let bb_rules::Input::BatContact { t } = f { Some(*t) } else { None }) else { continue };
            let caught = step.rules_events.iter().any(|e| matches!(e, Event::Catch { .. }));
            let catcher = if caught { step.viz.secured.first().map_or(0, |s| s.1 & 0x7F) } else { 0 };
            let d = |p: &bb_math::Vec3| (p.x - lx).hypot(p.y - ly) / 0.3048;
            let near = |lo: u16, hi: u16| {
                step.viz.standing.iter().filter(|s| (lo..=hi).contains(&(s.0 & 0x7F))).map(|s| d(&s.1)).fold(f64::INFINITY, f64::min)
            };
            let who = if catcher > 0 {
                step.viz.standing.iter().find(|s| s.0 & 0x7F == catcher)
            } else {
                step.viz.standing.iter().filter(|s| (1..=9).contains(&(s.0 & 0x7F)) && s.0 & 0x7F != 2).min_by(|p, q| d(&p.1).total_cmp(&d(&q.1)))
            };
            let Some(&(_, at)) = who else { continue };
            let lefty = step.record.swing.map(|s| s.pivot.x > 0.0).unwrap_or(false);
            println!(
                "{seed},{},{ev:.1},{la:.1},{carry:.1},{:.3},{lx:.2},{ly:.2},{},{catcher},{:.1},{:.1},{:.1},{:.1},{}",
                step.play,
                t_land - t_contact,
                caught as u8,
                d(&at),
                dir_deg(at, lx, ly),
                near(3, 6),
                near(7, 9),
                lefty as u8
            );
        }
    }
}
