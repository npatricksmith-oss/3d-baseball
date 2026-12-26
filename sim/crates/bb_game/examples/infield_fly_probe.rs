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
                        let Some((ev, la, _)) = step.record.batted else {
                            continue;
                        };
                        let events = &step.rules_events;
                        let fair = events
                            .iter()
                            .any(|e| matches!(e, Event::FairFoulDecided { fair: true }));
                        if !ok || !fair || la.to_degrees() < 20.0 {
                            continue;
                        }
                        let by = events.iter().find_map(|e| match e {
                            Event::Catch { fielder } => Some(fielder & 0x7f),
                            _ => None,
                        });
                        let called = events.iter().find_map(|e| match e {
                            Event::InfieldFly { t } => Some(*t),
                            _ => None,
                        });
                        let contact = step.facts.iter().find_map(|f| match f {
                            Input::BatContact { t } => Some(*t),
                            _ => None,
                        });
                        // Somebody has it, or it has touched something.
                        let down = step.facts.iter().find_map(|f| match f {
                            Input::GloveSecured { t, .. } | Input::BallTouched { t, .. } => Some(*t),
                            _ => None,
                        });
                        let (Some(contact), Some(down)) = (contact, down) else {
                            continue;
                        };
                        let dropped = events.iter().any(|e| {
                            matches!(e, Event::RunnerOut { kind: OutKind::InfieldFly, .. })
                        });
                        let call = called.map_or("not called".into(), |t| {
                            let (after, left) = (t - contact, down - t);
                            format!("called {after:.2} s after contact, {left:.2} s left")
                        });
                        println!(
                            "game {seed} pitch {n}: {:.0} deg, {:.0} mph, {:.2} s, third {}, {}, {call}{}",
                            la.to_degrees(),
                            ev * 2.23694,
                            down - contact,
                            if on3 { "occupied" } else { "open" },
                            by.map_or("not caught".into(), |p| format!("caught by {p}")),
                            if dropped { ", dropped" } else { "" },
                        );
                    }
                }
            });
        }
    });
}
