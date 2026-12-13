//! Diagnostic: runners doubled off (appeal outs) on caught fair balls with 0-1 out, for
//! comparison with Retrosheet 2024 (analysis/retrosheet/runners_on_bip.py, out_back on LD/AIR
//! by infield/outfield). One line per runner on base with fewer than two out on a caught fair
//! ball: `R seed play launch_deg ev_mps first_fielder hang_s start_base appeal(0/1)`.
//! `-- [games] [set]` as `caught_probe`.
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
                        let Some(step) = g.step_pitch() else { break };
                        let Some((ev, launch, _)) = step.record.batted else { continue };
                        if outs >= 2 || !step.rules_events.iter().any(|e| matches!(e, Event::FairFoulDecided { fair: true })) {
                            continue;
                        }
                        if !step.rules_events.iter().any(|e| matches!(e, Event::Catch { .. })) {
                            continue;
                        }
                        let t0 = step.facts.iter().find_map(|f| if let Input::BatContact { t } = f { Some(*t) } else { None }).unwrap_or(0.0);
                        let (first, ts) = step.facts.iter().find_map(|f| if let Input::GloveSecured { fielder, t, .. } = f { Some(((*fielder & 0x7f) as u8, *t)) } else { None }).unwrap_or((0, f64::NAN));
                        for s in 1..=3u8 {
                            let Some(id) = bases[s as usize - 1] else { continue };
                            let app = step.rules_events.iter().any(|e| matches!(e, Event::RunnerOut { runner, kind: OutKind::Appeal, .. } if *runner == id));
                            lines.push(format!("R {seed} {} {:.1} {:.1} {first} {:.2} {s} {}", step.play, launch.to_degrees(), ev, ts - t0, u8::from(app)));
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
