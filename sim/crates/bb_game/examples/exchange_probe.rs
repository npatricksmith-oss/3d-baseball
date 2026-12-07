//! Diagnostic: infielders' catch-to-release (glove secured to throw released) in games with
//! average fielders, for comparison with Statcast's exchange time. By position (1-6) and by
//! whether he fielded the batted ball or took a throw, on plays where the batter was put out
//! (an assist), and the share released quicker than 0.55 s. `-- [games] [set]`.
use bb_rules::{Event, Input};
use std::collections::BTreeMap;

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
                let mut tab: BTreeMap<(u8, bool), Vec<f64>> = BTreeMap::new();
                for seed in c {
                    let fattrs: [bb_game::play::FielderAttrs; 9] = core::array::from_fn(bb_game::play::FielderAttrs::average);
                    let mut g = bb_game::game::Game::new(seed, false).with_fielders(fattrs);
                    loop {
                        let Some(step) = g.step_pitch() else { break };
                        let Some(_) = step.record.batted else { continue };
                        let batter_out = step.rules_events.iter().any(|e| matches!(e, Event::RunnerOut { base: 1, .. }));
                        if !batter_out {
                            continue;
                        }
                        let mut first = true;
                        let mut held: Option<(u16, f64, bool)> = None;
                        for f in &step.facts {
                            match f {
                                Input::GloveSecured { t: tt, fielder, .. } => {
                                    held = Some((*fielder, *tt, first));
                                    first = false;
                                }
                                Input::BallReleasedFromGlove { t, fielder, .. } => {
                                    if let Some((h, ts, fielded)) = held.take() {
                                        let pos = (h & 0x7f) as u8;
                                        if h == *fielder && (1..=6).contains(&pos) {
                                            tab.entry((pos, fielded)).or_default().push(*t - ts);
                                        }
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                }
                tab
            })
        })
        .collect();
    let mut all: BTreeMap<(u8, bool), Vec<f64>> = BTreeMap::new();
    for h in hs {
        for (k, v) in h.join().unwrap() {
            all.entry(k).or_default().extend(v);
        }
    }
    println!("pos fielded n mean p10 p50 p90 share<0.55");
    for ((pos, fielded), mut v) in all {
        v.sort_by(f64::total_cmp);
        let n = v.len();
        let mean = v.iter().sum::<f64>() / n as f64;
        let q = |p: f64| v[((n - 1) as f64 * p) as usize];
        let fast = v.iter().filter(|&&x| x < 0.55).count() as f64 / n as f64;
        println!("{pos} {fielded} {n} {mean:.3} {:.3} {:.3} {:.3} {:.3}", q(0.1), q(0.5), q(0.9), fast);
    }
}
