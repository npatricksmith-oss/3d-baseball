//! Diagnostic: flies and pop-ups with an infield fly possible (runners on first and second or the
//! bases full, fewer than two out), who caught them and whether an umpire called an infield fly
//! (docs/calibration/2026-12-26-infield-fly.md). `-- [first seed] [games]`
use bb_rules::{Event, Input, OutKind};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let first: u64 = a.first().and_then(|s| s.parse().ok()).unwrap_or(0);
    let games: u64 = a.get(1).and_then(|s| s.parse().ok()).unwrap_or(300);
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get() as u64);
    std::thread::scope(|s| {
        for k in 0..threads {
            s.spawn(move || {
                for seed in (first..first + games).filter(|x| x % threads == k) {
                    let mut g = bb_game::game::Game::new(seed, false);
                    let mut n = 0;
                    loop {
                        let ok = bb_rules::infield_fly_situation(&g.st);
                        let on3 = g.st.bases[2].is_some();
                        let Some(step) = g.step_pitch() else { break };
                        n += 1;
                        let Some((ev, la, _)) = step.record.batted else { continue };
                        let ev_ = &step.rules_events;
                        let fair = ev_.iter().any(|e| matches!(e, Event::FairFoulDecided { fair: true }));
                        if !ok || !fair || la.to_degrees() < 20.0 { continue }
                        let by = ev_.iter().find_map(|e| if let Event::Catch { fielder } = e { Some(fielder & 0x7f) } else { None }).unwrap_or(0);
                        let called = ev_.iter().find_map(|e| if let Event::InfieldFly { t } = e { Some(*t) } else { None });
                        let tc = step.facts.iter().find_map(|f| if let Input::BatContact { t } = f { Some(*t) } else { None }).unwrap_or(0.0);
                        let down = step.facts.iter().find_map(|f| match f { Input::GloveSecured { t, .. } | Input::BallTouched { t, .. } => Some(*t), _ => None }).unwrap_or(0.0);
                        let outs: Vec<String> = ev_.iter().filter_map(|e| if let Event::RunnerOut { runner, kind, base } = e { Some(format!("{runner}:{kind:?}@{base}")) } else { None }).collect();
                        let drop = ev_.iter().any(|e| matches!(e, Event::RunnerOut { kind: OutKind::InfieldFly, .. }));
                        println!("{seed} {n} la {:.0} ev {:.0} on3 {} by {by} called {} hang {:.2} left {:.2} {} {outs:?}",
                            la.to_degrees(), ev * 2.23694, on3 as u8, called.is_some() as u8, down - tc, called.map_or(-1.0, |t| down - t), if drop { "DROP" } else { "-" });
                    }
                }
            });
        }
    });
}
