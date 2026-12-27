//! What the first baseman does with a ground ball he fields with a runner on first and fewer
//! than two out (measuring only). `-- [games=100] [first_seed=0]`.
//!
//! One `ROW` for each: seed, play, how far from first he took it (m), when (s from contact),
//! what he did first (`second`: threw there; `bag`: touched first with the ball; `toss`: threw to
//! a man at first; `other`), the outs, and for `bag` the time of the touch, how far the runner
//! then was from second and how fast he went there, when the ball left his hand for second, and
//! when the runner touched a base. Then a table by distance
//! (docs/calibration/2026-12-26-first-then-second.md).
use bb_game::game::Game;
use bb_game::play::base_pos;
use bb_rules::{Event, Input, OutKind};
use std::collections::BTreeMap;

fn main() {
    let a: Vec<u64> = std::env::args()
        .skip(1)
        .map(|s| s.parse().unwrap())
        .collect();
    let (games, first) = (
        a.first().copied().unwrap_or(100),
        a.get(1).copied().unwrap_or(0),
    );
    let mut table: BTreeMap<u64, BTreeMap<String, u64>> = BTreeMap::new();
    for seed in first..first + games {
        let mut g = Game::new(seed, true);
        loop {
            let (outs0, r1) = (g.st.outs, g.st.bases[0]);
            let Some(step) = g.step_pitch() else { break };
            let Some((_, launch, _)) = step.record.batted else {
                continue;
            };
            let fair = step
                .rules_events
                .iter()
                .any(|e| matches!(e, Event::FairFoulDecided { fair: true }));
            let Some(r1) = r1.filter(|_| fair && outs0 < 2 && launch.to_degrees() < 10.0) else {
                continue;
            };
            let Some(&(t0, who)) = step.viz.secured.first() else {
                continue;
            };
            if who & 0x7f != 3 {
                continue;
            }
            let track = |id: u16| step.viz.actors.iter().find(|x| x.0 == id).map(|x| &x.1);
            let at = |id: u16, t: f64| {
                track(id)?
                    .iter()
                    .min_by(|x, y| (x.0 - t).abs().total_cmp(&(y.0 - t).abs()))
                    .map(|p| p.1)
            };
            let contact = step
                .facts
                .iter()
                .find_map(|f| {
                    if let Input::BatContact { t } = *f {
                        Some(t)
                    } else {
                        None
                    }
                })
                .unwrap_or(0.0);
            let Some(spot) = at(who, t0) else { continue };
            let from_bag = (spot - base_pos(1)).norm();
            let touch = step.facts.iter().find_map(|f| match *f {
                Input::BaseTouched {
                    t,
                    agent,
                    base: 1,
                    holding_ball: true,
                } if agent == who => Some(t),
                _ => None,
            });
            let release = step.viz.released.iter().find(|r| r.1 == who).map(|r| r.0);
            let taker = release.and_then(|t| step.viz.secured.iter().find(|s| s.0 > t));
            let near = |b: u8| {
                taker
                    .and_then(|s| at(s.1, s.0))
                    .is_some_and(|p| (p - base_pos(b)).norm() < 5.0)
            };
            let did = match (touch, release) {
                (Some(t), r) if r.is_none_or(|r| r > t) => "bag",
                (_, Some(_)) if near(2) => "second",
                (_, Some(_)) if near(1) => "toss",
                _ => "other",
            };
            let outs: Vec<(u16, OutKind, u8)> = step
                .rules_events
                .iter()
                .filter_map(|e| match *e {
                    Event::RunnerOut { runner, base, kind } => Some((runner, kind, base)),
                    _ => None,
                })
                .collect();
            let then = if did == "bag" && near(2) {
                "+second"
            } else {
                ""
            };
            let key = format!("{did}{then} {}", outs.len());
            *table
                .entry((from_bag / 2.0).min(5.0) as u64 * 2)
                .or_default()
                .entry(key)
                .or_default() += 1;
            print!(
                "ROW {seed} {} {from_bag:.1} {:.2} {did}{then} outs {:?}",
                step.play,
                t0 - contact,
                outs.iter()
                    .map(|o| (o.2, o.0 == step.batter))
                    .collect::<Vec<_>>()
            );
            if let (Some(t), "bag") = (touch, did) {
                let left = |t: f64| at(r1, t).map_or(f64::NAN, |p| (p - base_pos(2)).norm());
                let reached = step.facts.iter().find_map(|f| match *f {
                    Input::BaseTouched {
                        t: at,
                        agent,
                        base,
                        holding_ball: false,
                    } if agent == r1 && at > contact + 0.3 => Some((at - contact, base)),
                    _ => None,
                });
                print!(
                    " touch {:.2} left {:.1} speed {:.1} release {:.2} runner {:?}",
                    t - contact,
                    left(t),
                    (left(t - 0.1) - left(t + 0.1)) / 0.2,
                    release.map_or(f64::NAN, |r| r - contact),
                    reached
                );
            }
            println!();
        }
    }
    for (metres, row) in table {
        let n: u64 = row.values().sum();
        println!(
            "{metres} m+ n {n}: {}",
            row.iter()
                .map(|(k, v)| format!("{k} outs {v} ({:.0}%)", 100.0 * *v as f64 / n as f64))
                .collect::<Vec<_>>()
                .join(", ")
        );
    }
}
