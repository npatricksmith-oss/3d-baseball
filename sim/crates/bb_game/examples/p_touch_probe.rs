//! Balls first touched by the pitcher (measuring only). `-- [games=300] [first_seed=0]`.
//!
//! Statcast's `hit_location` names the first fielder to touch a batted ball, a deflection
//! included. For every fair ground ball (launch < 10°) whose first touch is the pitcher's,
//! one `PT` line: exit speed mph, launch deg, who first secured it, how many glove touches
//! came before that, whether any out was made, whether the batter reached safely, and the
//! time from contact to the first touch. Compare with Statcast 2024 by exit speed
//! (docs/calibration/2026-12-08-double-plays.md §9).
use bb_game::game::Game;
use bb_rules::{Event, Input};

const POS: [&str; 10] = ["?", "P", "C", "1B", "2B", "3B", "SS", "LF", "CF", "RF"];

fn main() {
    let a: Vec<u64> = std::env::args().skip(1).map(|s| s.parse().unwrap()).collect();
    let games = a.first().copied().unwrap_or(300);
    let first = a.get(1).copied().unwrap_or(0);
    let mut gb = 0u64;
    for seed in first..first + games {
        let mut g = Game::new(seed, true);
        loop {
            let Some(step) = g.step_pitch() else { break };
            let Some((ev, la, _)) = step.record.batted else { continue };
            let fair = step.rules_events.iter().any(|e| matches!(e, Event::FairFoulDecided { fair: true }));
            if !fair || la.to_degrees() >= 10.0 {
                continue;
            }
            gb += 1;
            println!("G {:.1}", ev / 0.44704);
            let tc = step.facts.iter().find_map(|f| if let Input::BatContact { t } = *f { Some(t) } else { None }).unwrap_or(0.0);
            let who = |t: f64, x: f64, y: f64| {
                step.viz.actors.iter().filter(|(id, _)| *id & 0x80 != 0).filter_map(|(id, tr)| {
                    let p = tr.iter().min_by(|a, b| (a.0 - t).abs().total_cmp(&(b.0 - t).abs()))?.1;
                    Some(((p.x - x).hypot(p.y - y), *id & 0x7f))
                }).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, id)| id).unwrap_or(0)
            };
            let touches: Vec<(f64, u16)> = step.facts.iter().filter_map(|f| match *f {
                Input::BallTouched { t, what: bb_rules::Touch::Fielder { x, y, .. } } => Some((t, who(t, x, y))),
                _ => None,
            }).collect();
            let (ft_t, ft) = touches.first().copied().unwrap_or((-1.0, 0));
            // Balls that pass the pitcher untouched: the nearest the ball (below 1.2 m) comes
            // to his body's centre line before any touch, and the time of it.
            if ft != 1 {
                if let (Some(p), Some((_, tr))) = (&step.batted, step.viz.actors.iter().find(|(id, _)| *id == 0x81)) {
                    let t_end = if ft_t > 0.0 { ft_t } else { tc + 2.0 };
                    let mut best = (f64::INFINITY, 0.0, 0.0);
                    for &(t, q) in tr.iter().filter(|x| x.0 > tc && x.0 < t_end) {
                        let (r, _) = p.at(t);
                        if r.z < 1.2 {
                            let d = (r.x - q.x).hypot(r.y - q.y);
                            if d < best.0 { best = (d, t - tc, r.z); }
                        }
                    }
                    if best.0 < 1.0 {
                        let safe = !step.rules_events.iter().any(|e| matches!(*e, Event::RunnerOut { runner, .. } if runner == step.batter));
                        println!("PASS {:.1} {:.1} {:.2} {:.3} {:.2} {} {}", ev / 0.44704, la.to_degrees(), best.0, best.1, best.2, POS[ft as usize], safe as u8);
                    }
                }
                continue;
            }
            let sec = step.viz.secured.first().map(|x| x.1 & 0x7f).unwrap_or(0);
            let t_sec = step.viz.secured.first().map(|x| x.0).unwrap_or(f64::INFINITY);
            let before = touches.iter().filter(|x| x.0 < t_sec - 1e-9).count();
            let outs = step.rules_events.iter().filter(|e| matches!(e, Event::RunnerOut { .. })).count();
            let bat_out = step.rules_events.iter().any(|e| matches!(*e, Event::RunnerOut { runner, .. } if runner == step.batter));
            println!("PT {:.1} {:.1} {} {} {} {} {:.3}", ev / 0.44704, la.to_degrees(), POS[sec as usize], before, outs, !bat_out as u8, ft_t - tc);
        }
    }
    println!("GB {gb}");
}
