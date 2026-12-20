//! Diagnostic (fly-ball hits, 2026-12-07): one CSV line per ball the batter put in play
//! (fair or caught foul), for the comparison with Statcast's balls in play by exit speed,
//! launch angle, spray and distance (analysis/statcast/fly_hits.py). Changes no game.
//!
//! Columns: exit speed mph, launch angle deg, spray deg (pull side positive, as
//! `ev_la_bins`), carry ft (home plate to where the ball first comes down: ground, wall or
//! past the fence; Statcast's `hit_distance_sc` is the same idea), hang time s (contact to
//! that point), the landing point x and y m, home run, hit (scorer ruling), caught in the air, the position number of the first fielder to
//! secure the ball, and the nearest outfielder's distance ft from his spot at the release
//! to the landing point.
//! `-- <seed-base> <games>` (seeds `base * 1_000_003 + i`, as in `sim-cli games`).
use bb_rules::{Event, PaResult};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let base: u64 = a.first().and_then(|s| s.parse().ok()).unwrap_or(0);
    let games: u64 = a.get(1).and_then(|s| s.parse().ok()).unwrap_or(300);
    println!("seed,play,ev_mph,la_deg,spray_pull_deg,carry_ft,hang_s,land_x,land_y,hr,hit,caught,first_pos,of_dist_ft,lefty");
    for i in 0..games {
        let seed = base * 1_000_003 + i;
        let mut g = bb_game::game::Game::new(seed, true);
        while let Some(step) = g.step_pitch() {
            let Some((ev, la, spray)) = step.record.batted else {
                continue;
            };
            if !step.rules_events.iter().any(|e| {
                matches!(
                    e,
                    Event::PlateAppearanceEnded {
                        result: PaResult::BattedBall | PaResult::HomeRun,
                        ..
                    }
                )
            }) {
                continue;
            }
            let hr = step.rules_events.iter().any(|e| matches!(e, Event::PlateAppearanceEnded { result: PaResult::HomeRun, .. }));
            let Some(path) = &step.batted else { continue };
            let t_contact = step.facts.iter().find_map(|f| if let bb_rules::Input::BatContact { t } = f { Some(*t) } else { None }).unwrap_or(0.0);
            // Where it first comes down: the wall, the ground, or (over the fence) the
            // picture's flight beyond it.
            let (t_down, dx, dy) = if let Some(b) = &step.viz.beyond {
                // Last sample of the flight past the fence.
                let k = b.last();
                (k.t, k.s.r.x, k.s.r.y)
            } else {
                match path.first_bounce() {
                    Some((t, x, y)) => match path.walls.first() {
                        Some(w) if w.0 < t => (w.0, w.1, w.2),
                        _ => (t, x, y),
                    },
                    None => continue,
                }
            };
            let lefty = step.record.swing.map(|s| s.pivot.x > 0.0).unwrap_or(false);
            let pull = if lefty { spray } else { -spray };
            let hit = matches!(
                step.scorer_ruling.map(|r| r.outcome),
                Some(bb_stats::scorer::Outcome::Hit(_))
            );
            let caught = step
                .rules_events
                .iter()
                .any(|e| matches!(e, Event::Catch { .. }));
            let first = step.viz.secured.first().map_or(0, |s| s.1 & 0x7F);
            let of_d = step
                .viz
                .standing
                .iter()
                .filter(|s| (7..=9).contains(&(s.0 & 0x7F)))
                .map(|s| (s.1.x - dx).hypot(s.1.y - dy))
                .fold(f64::INFINITY, f64::min);
            println!(
                "{seed},{},{:.2},{:.2},{:.2},{:.1},{:.3},{dx:.2},{dy:.2},{},{},{},{first},{:.1},{}",
                step.play,
                ev / 0.44704,
                la.to_degrees(),
                pull.to_degrees(),
                dx.hypot(dy) / 0.3048,
                t_down - t_contact,
                hr as u8,
                hit as u8,
                caught as u8,
                of_d / 0.3048,
                lefty as u8
            );
        }
    }
}
