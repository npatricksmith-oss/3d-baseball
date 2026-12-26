//! Diagnostic: what the pitcher does with a ground ball he fields and throws to first (#258).
//! `-- [games=300] [first_seed=0]`. One `PT` line for each such play, times in s from his
//! catch, lengths in m: how hard the ball was hit (mph), his distance from first at the catch,
//! when he let the ball go, his distance from first then, how far he had gone, his speed at the
//! release, the ball's speed and height at the release, when the man at first got within reach
//! of the bag and when he took the throw, and when the batter got to first (or was out).
//! A `PX` line for each other grounder he fields: he kept it, nobody got his throw, or it was
//! not to first (or got away there).
use bb_game::game::Game;
use bb_math::Vec3;
use bb_rules::{Event, Input};

fn at(track: &[(f64, Vec3)], t: f64) -> Vec3 {
    let i = track.partition_point(|s| s.0 < t).clamp(1, track.len() - 1);
    let (a, b) = (track[i - 1], track[i]);
    let u = if b.0 > a.0 {
        ((t - a.0) / (b.0 - a.0)).clamp(0.0, 1.0)
    } else {
        0.0
    };
    a.1 + (b.1 - a.1) * u
}

fn main() {
    let a: Vec<u64> = std::env::args()
        .skip(1)
        .map(|s| s.parse().unwrap())
        .collect();
    let games = a.first().copied().unwrap_or(300);
    let first = a.get(1).copied().unwrap_or(0);
    let bag = bb_game::play::base_pos(1);
    let gap = |p: Vec3| (p.x - bag.x).hypot(p.y - bag.y);
    for seed in first..first + games {
        let mut g = Game::new(seed, true);
        while let Some(step) = g.step_pitch() {
            let Some((ev, la, _)) = step.record.batted else {
                continue;
            };
            let Some(&(caught, who)) = step.viz.secured.first() else {
                continue;
            };
            if who & 0x7f != 1 || la.to_degrees() >= 10.0 {
                continue;
            }
            let Some(&(let_go, _)) = step.viz.released.first().filter(|r| r.1 == who) else {
                println!("PX {seed} {} kept", step.play);
                continue;
            };
            let Some(&(taken, man)) = step.viz.secured.iter().find(|s| s.0 > let_go) else {
                println!("PX {seed} {} lost", step.play);
                continue;
            };
            let track = |id: u16| step.viz.actors.iter().find(|a| a.0 == id).map(|a| &a.1[..]);
            let (Some(p), Some(m)) = (track(who), track(man)) else {
                continue;
            };
            if gap(at(m, taken)) > 3.0 {
                let from = at(p, let_go);
                println!(
                    "PX {seed} {} elsewhere man {} takes it at {:.1} m from first, let go {:.2} s after the catch from {:.1} m, outs {} runners {}",
                    step.play,
                    man & 0x7f,
                    gap(at(m, taken)),
                    let_go - caught,
                    gap(from),
                    step.outs_before,
                    step.viz.delivery.runners.len()
                );
                continue;
            }
            let there = m
                .iter()
                .find(|s| s.0 >= caught && gap(s.1) <= 1.5)
                .map_or(f64::NAN, |s| s.0);
            let out = step
                .rules_events
                .iter()
                .any(|e| matches!(e, Event::RunnerOut { base: 1, .. }));
            let (from, to) = (at(p, caught), at(p, let_go));
            let v = (at(p, let_go) - at(p, let_go - 0.05)).norm() / 0.05;
            let i = step.viz.batted.partition_point(|s| s[0] < let_go + 0.03);
            let ball = step
                .viz
                .batted
                .get(i)
                .zip(step.viz.batted.get(i + 1))
                .map_or([f64::NAN; 2], |(a, b)| {
                    [
                        ((b[1] - a[1]).powi(2) + (b[2] - a[2]).powi(2) + (b[3] - a[3]).powi(2))
                            .sqrt()
                            / (b[0] - a[0]),
                        a[3],
                    ]
                });
            let batter = step.facts.iter().find_map(|f| match *f {
                Input::BaseTouched {
                    t,
                    agent,
                    base: 1,
                    holding_ball: false,
                } if agent == step.batter => Some(t - caught),
                _ => None,
            });
            println!(
                "PT {seed} {} man {} ev {:.0} from {:.1} release {:.2} at {:.1} ran {:.1} speed {:.1} ball {:.1} high {:.2} there {:.2} taken {:.2} batter {} out {}",
                step.play,
                man & 0x7f,
                ev / 0.44704,
                gap(from),
                let_go - caught,
                gap(to),
                (to - from).norm(),
                v,
                ball[0],
                ball[1],
                there - caught,
                taken - caught,
                batter.map_or("-".into(), |b| format!("{b:.2}")),
                u8::from(out)
            );
        }
    }
}
