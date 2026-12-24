//! Diagnostic (issue #124): the batter on an outfield single: did he stay at first, take second,
//! or was he put out there, and by which fielders. Compare with Retrosheet
//! (`analysis/retrosheet/single_batter_second.py`). `-- [games] [first seed]`; four threads.
use bb_game::{game::Game, play::FielderAttrs};
use bb_rules::{Event, Input};
use bb_stats::scorer::Outcome;
use std::collections::BTreeMap;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let n: u64 = a.get(1).map_or(300, |x| x.parse().unwrap());
    let first: u64 = a.get(2).map_or(0, |x| x.parse().unwrap());
    let mut all: BTreeMap<(&str, String), u32> = BTreeMap::new();
    let parts: Vec<BTreeMap<(&str, String), u32>> = std::thread::scope(|s| {
        let hs: Vec<_> = (0..4u64)
            .map(|k| {
                s.spawn(move || {
                    let mut c: BTreeMap<(&str, String), u32> = BTreeMap::new();
                    for seed in (first..first + n).filter(|x| x % 4 == k) {
                        let mut g = Game::new(seed, true)
                            .with_fielders(core::array::from_fn(FielderAttrs::average));
                        loop {
                            let (bat, on) = (g.st.batter, g.st.bases.iter().any(Option::is_some));
                            let Some(st) = g.step_pitch() else { break };
                            if !st
                                .scorer_ruling
                                .as_ref()
                                .is_some_and(|r| matches!(r.outcome, Outcome::Hit(1)))
                            {
                                continue;
                            }
                            // The fielders who had the ball, in order, up to the out.
                            let mut chain = String::new();
                            for f in &st.facts {
                                if let Input::GloveSecured { fielder, .. } = f {
                                    chain.push(char::from(b'0' + (fielder & 0x7f) as u8));
                                }
                            }
                            if !chain.starts_with(['7', '8', '9']) {
                                continue;
                            }
                            let end = st.rules_events.iter().fold(1i32, |e, x| match *x {
                                Event::RunnerOut { runner, base, .. } if runner == bat => {
                                    -(base as i32)
                                }
                                Event::RunnerAdvanced { runner, to, .. }
                                    if runner == bat && e > 0 =>
                                {
                                    e.max(to as i32)
                                }
                                _ => e,
                            });
                            let on = if on { "men on" } else { "empty" };
                            *c.entry((on, "singles".into())).or_default() += 1;
                            if end == -2 {
                                *c.entry((
                                    on,
                                    format!(
                                        "out at second, {}",
                                        if chain.len() == 2 {
                                            "straight"
                                        } else {
                                            "through another man"
                                        }
                                    ),
                                ))
                                .or_default() += 1;
                                *c.entry((on, format!("  {chain}"))).or_default() += 1;
                            } else if end != 1 {
                                *c.entry((on, format!("ends {end}"))).or_default() += 1;
                            }
                        }
                    }
                    c
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    for p in parts {
        for (k, v) in p {
            *all.entry(k).or_default() += v;
        }
    }
    for (k, v) in all {
        println!("{:7} {:40} {v}", k.0, k.1);
    }
}
