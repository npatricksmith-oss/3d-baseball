//! Diagnostic (2026-12-13, docs/calibration/2026-12-13-runner-catch-track.md): every runner's
//! catch looks at a fair ball in the air with 0-1 out, and whether the ball was caught and he
//! was doubled off. One line per look:
//! `L seed play launch_deg ev_mps first_fielder hang_s caught start_base appeal look t_since score`
//! (`first_fielder` 0 when nobody secured it; `hang_s` NaN then). `-- [games] [set]`.
use bb_game::live::runner_trace;
use bb_rules::{Event, Input, OutKind};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let games: u64 = a.first().and_then(|s| s.parse().ok()).unwrap_or(300);
    let set: u64 = a.get(1).and_then(|s| s.parse().ok()).unwrap_or(0);
    let threads = 4usize;
    let seeds: Vec<u64> = (0..games).map(|i| set * 1_000_003 + i).collect();
    let hs: Vec<_> = seeds
        .chunks(games.div_ceil(threads as u64) as usize)
        .map(|c| {
            let c = c.to_vec();
            std::thread::spawn(move || {
                let mut lines = Vec::new();
                for seed in c {
                    let fattrs: [bb_game::play::FielderAttrs; 9] = core::array::from_fn(bb_game::play::FielderAttrs::average);
                    let mut g = bb_game::game::Game::new(seed, false).with_fielders(fattrs);
                    loop {
                        let bases = g.st.bases;
                        let outs = g.st.outs;
                        let (step, looks) = runner_trace::capture(|| {
                            let s = g.step_pitch();
                            (s, runner_trace::take_catch_looks())
                        })
                        .0;
                        let Some(step) = step else { break };
                        let Some((ev, launch, _)) = step.record.batted else { continue };
                        if outs >= 2 || looks.is_empty() || !step.rules_events.iter().any(|e| matches!(e, Event::FairFoulDecided { fair: true })) {
                            continue;
                        }
                        let caught = step.rules_events.iter().any(|e| matches!(e, Event::Catch { .. }));
                        let t0 = step.facts.iter().find_map(|f| if let Input::BatContact { t } = f { Some(*t) } else { None }).unwrap_or(0.0);
                        let (first, ts) = step.facts.iter().find_map(|f| if let Input::GloveSecured { fielder, t, .. } = f { Some(((*fielder & 0x7f) as u8, *t)) } else { None }).unwrap_or((0, f64::NAN));
                        for s in 1..=3u8 {
                            let Some(id) = bases[s as usize - 1] else { continue };
                            let app = step.rules_events.iter().any(|e| matches!(e, Event::RunnerOut { runner, kind: OutKind::Appeal, .. } if *runner == id));
                            for l in looks.iter().filter(|l| l.runner == id) {
                                lines.push(format!("L {seed} {} {:.1} {:.1} {first} {:.2} {} {s} {} {} {:.2} {:.3}", step.play, launch.to_degrees(), ev, ts - t0, u8::from(caught), u8::from(app), l.look, l.t - t0, l.score));
                            }
                        }
                    }
                }
                lines
            })
        })
        .collect();
    for h in hs {
        for l in h.join().unwrap() {
            println!("{l}");
        }
    }
}
