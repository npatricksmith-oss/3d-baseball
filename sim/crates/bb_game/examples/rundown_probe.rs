//! Diagnostic: runners caught between bases (the rundown, agent-models §6.4), over many games,
//! for comparison with MLB play-by-play. A "rundown out" is a tag out of a runner on a play in
//! which some fielder secured the ball twice (Retrosheet's sign of a rundown: a fielder repeated
//! in the putout sequence). Also counts throws on those plays, outs by start and base, plays
//! that ran to the time limit, and the longest play. `-- [games] [set]`: the standard sets are
//! `300 0` and `300 1000` (seeds set·1 000 003 + i, as `sim-cli games`).
//! With `BB_RUNDOWN_TRACE=1` the sim also prints a line to stderr when each runner's rundown
//! begins and ends (seed, play, runner, time, where he is, out or scored, throws so far).
//! With `BB_RUNDOWN_LIST=1` it lists every play's runners
//! (start, end; 9 = out) and every tag out with the runners behind him.
use bb_rules::{Event, Input, OutKind, ReleaseKind};
use std::collections::BTreeMap;

#[derive(Default)]
struct Tally {
    plays: u64,
    rundown_outs: u64,
    rundown_plays: u64,
    throws: BTreeMap<usize, u64>,
    by_start_base: BTreeMap<(u8, u8), u64>,
    trailing_adv: u64,
    timeouts: u64,
    longest: (f64, u64, u32),
    runs: u64,
    tag_back: u64,
    /// The other runners behind a rundown out, by (two outs before the play, caught from, put
    /// out at, trailing runner's start, the base he ends on, 9 = out), counted as
    /// `analysis/retrosheet/rundown_trailing.py` counts MLB's.
    trailing: BTreeMap<(bool, u8, u8, u8, u8), u64>,
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let games: u64 = a.first().and_then(|s| s.parse().ok()).unwrap_or(300);
    let set: u64 = a.get(1).and_then(|s| s.parse().ok()).unwrap_or(0);
    let list = std::env::var("BB_RUNDOWN_LIST").is_ok();
    let threads = 4u64;
    let seeds: Vec<u64> = (0..games).map(|i| set * 1_000_003 + i).collect();
    let chunk = (games as usize).div_ceil(threads as usize);
    let hs: Vec<_> = seeds
        .chunks(chunk)
        .map(|c| {
            let c = c.to_vec();
            std::thread::spawn(move || {
                let mut t = Tally::default();
                for seed in c {
                    let fattrs: [bb_game::play::FielderAttrs; 9] = core::array::from_fn(bb_game::play::FielderAttrs::average);
                    let mut g = bb_game::game::Game::new(seed, false).with_fielders(fattrs);
                    while let Some(step) = g.step_pitch() {
                        t.runs += step.rules_events.iter().filter(|e| matches!(e, Event::RunScored { .. })).count() as u64;
                        if step.facts.is_empty() {
                            continue;
                        }
                        let t0 = step.facts.iter().find_map(|f| if let Input::BatContact { t } = f { Some(*t) } else { None });
                        let Some(t0) = t0 else { continue };
                        t.plays += 1;
                        let end = step.facts.iter().rev().find_map(|f| match f {
                            Input::GloveSecured { t, .. } | Input::TagContact { t, .. } | Input::BaseTouched { t, .. } | Input::PlayEndCheck { t } | Input::PlayTimeout { t } => Some(*t),
                            _ => None,
                        });
                        if let Some(e) = end {
                            if e - t0 > t.longest.0 {
                                t.longest = (e - t0, seed, step.play);
                            }
                        }
                        if step.facts.iter().any(|f| matches!(f, Input::PlayTimeout { .. })) {
                            t.timeouts += 1;
                            eprintln!("timeout seed {seed} play {}", step.play);
                        }
                        let secured: Vec<u16> = step.facts.iter().filter_map(|f| if let Input::GloveSecured { fielder, .. } = f { Some(*fielder) } else { None }).collect();
                        let mut seen = std::collections::BTreeSet::new();
                        let repeat = secured.iter().any(|f| !seen.insert(*f));
                        let throws = step.facts.iter().filter(|f| matches!(f, Input::BallReleasedFromGlove { kind: ReleaseKind::Throw, .. })).count();
                        // Where each runner started: the batter at 0, the others at the base they
                        // left at contact.
                        let start_of = |id: u16| -> u8 {
                            step.facts.iter().find_map(|f| if let Input::BaseLeft { t, agent, base } = f { (*agent == id && (*t - t0).abs() < 1e-9).then_some(*base) } else { None }).unwrap_or(0)
                        };
                        let mut tagged = Vec::new();
                        for e in &step.rules_events {
                            if let Event::RunnerOut { runner, base, kind: OutKind::Tag } = e {
                                let s = start_of(*runner);
                                if *base <= s {
                                    t.tag_back += 1;
                                }
                                if repeat {
                                    t.rundown_outs += 1;
                                    *t.by_start_base.entry((s, *base)).or_default() += 1;
                                    tagged.push(s);
                                }
                            }
                        }
                        // The base each runner ends on: his last touch, unless he is out (9).
                        let end_of = |id: u16| -> u8 {
                            if step.rules_events.iter().any(|e| matches!(e, Event::RunnerOut { runner, .. } if *runner == id)) {
                                return 9;
                            }
                            step.facts.iter().rev().find_map(|f| if let Input::BaseTouched { agent, base, .. } = f { (*agent == id).then_some(*base) } else { None }).unwrap_or(start_of(id))
                        };
                        let mut on_base: Vec<u16> = step.facts.iter().filter_map(|f| if let Input::BaseLeft { t, agent, .. } = f { ((*t - t0).abs() < 1e-9).then_some(*agent) } else { None }).collect();
                        on_base.push(step.batter);
                        on_base.sort_unstable();
                        on_base.dedup();
                        if list {
                            let ends: Vec<(u8, u8)> = on_base.iter().map(|&id| (start_of(id), end_of(id))).collect();
                            println!("PLAY seed {seed} play {} outs {} runners {ends:?}", step.play, step.outs_before);
                        }
                        for (n, f) in step.facts.iter().enumerate() {
                            let Input::TagContact { runner, .. } = f else { continue };
                            let Some(base) = step.rules_events.iter().find_map(|e| if let Event::RunnerOut { runner: r, base, kind: OutKind::Tag } = e { (r == runner).then_some(*base) } else { None }) else { continue };
                            // The fielders in his putout sequence: everyone who has had the ball.
                            let seq: Vec<u16> = step.facts[..n].iter().filter_map(|f| if let Input::GloveSecured { fielder, .. } = f { Some(*fielder) } else { None }).collect();
                            let mut seen = std::collections::BTreeSet::new();
                            let twice = seq.iter().any(|f| !seen.insert(*f));
                            let from = start_of(*runner);
                            let others: Vec<(u8, u8)> = on_base.iter().filter(|&&id| id != *runner && start_of(id) < from).map(|&id| (start_of(id), end_of(id))).collect();
                            if list {
                                println!("OUT seed {seed} play {} outs {} from {from} at {base} twice {twice} fielders {} others {others:?}", step.play, step.outs_before, seq.len());
                            }
                            if twice {
                                for (s, e) in others {
                                    *t.trailing.entry((step.outs_before == 2, from, base, s, e)).or_default() += 1;
                                }
                            }
                        }
                        if repeat && !tagged.is_empty() {
                            t.rundown_plays += 1;
                            *t.throws.entry(throws).or_default() += 1;
                            // A trailing runner who took a base more than the batter's first.
                            let lo = *tagged.iter().min().unwrap();
                            let adv = step.rules_events.iter().any(|e| matches!(e, Event::RunnerAdvanced { from, to, .. } if *from < lo && !(*from == 0 && *to == 1)));
                            if adv {
                                t.trailing_adv += 1;
                            }
                        }
                    }
                }
                t
            })
        })
        .collect();
    let mut all = Tally::default();
    for h in hs {
        let t = h.join().unwrap();
        all.plays += t.plays;
        all.rundown_outs += t.rundown_outs;
        all.rundown_plays += t.rundown_plays;
        all.timeouts += t.timeouts;
        all.trailing_adv += t.trailing_adv;
        all.runs += t.runs;
        all.tag_back += t.tag_back;
        for (k, v) in t.throws {
            *all.throws.entry(k).or_default() += v;
        }
        for (k, v) in t.by_start_base {
            *all.by_start_base.entry(k).or_default() += v;
        }
        for (k, v) in t.trailing {
            *all.trailing.entry(k).or_default() += v;
        }
        if t.longest.0 > all.longest.0 {
            all.longest = t.longest;
        }
    }
    println!(
        "games {games} set {set}: balls in play {}, runs/team-game {:.3}",
        all.plays,
        all.runs as f64 / (2.0 * games as f64)
    );
    println!(
        "rundown plays {} (tag outs {}), a trailing runner took an extra base on {}",
        all.rundown_plays, all.rundown_outs, all.trailing_adv
    );
    println!("throws on rundown plays: {:?}", all.throws);
    println!("rundown tag outs by (start, base): {:?}", all.by_start_base);
    for ((two_out, from, base, s, e), n) in &all.trailing {
        println!(
            "  {} caught from {from} at {base}, trailing from {s} ends {}: {n}",
            if *two_out { "two out" } else { "0-1 out" },
            if *e == 9 {
                "out".into()
            } else {
                format!("on {e}")
            }
        );
    }
    println!("all tag outs at or behind the start base: {}", all.tag_back);
    println!(
        "time limit reached: {}; longest play {:.1} s (seed {} play {})",
        all.timeouts, all.longest.0, all.longest.1, all.longest.2
    );
}
