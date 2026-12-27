//! Diagnostic: the pitcher as a fielder. `-- [games=300] [first_seed=0]`, one line for each fair
//! ball in play: `B,ev_mph,la_deg,first man to touch it,s from contact,first man to hold it,s,
//! his distance from home then (m),batter out,pitcher took a throw at first,he had
//! first s before the batter (- = after),runs on the play`.
use bb_game::game::Game;
use bb_rules::{Event, Input, Touch};

fn main() {
    let a: Vec<u64> = std::env::args()
        .skip(1)
        .map(|s| s.parse().unwrap())
        .collect();
    let (games, first) = (
        a.first().copied().unwrap_or(300),
        a.get(1).copied().unwrap_or(0),
    );
    let bag = bb_game::play::base_pos(1);
    let rows: Vec<String> = std::thread::scope(|s| {
        let threads: Vec<_> = (0..4)
            .map(|k| {
                s.spawn(move || {
                    let mut out = Vec::new();
                    for seed in (first..first + games).skip(k).step_by(4) {
                        let mut g = Game::new(seed, true);
                        while let Some(step) = g.step_pitch() {
                            let Some((ev, la, _)) = step.record.batted else { continue };
                            if !step.rules_events.iter().any(|e| matches!(e, Event::FairFoulDecided { fair: true })) {
                                continue;
                            }
                            let tc = step.facts.iter().find_map(|f| match *f { Input::BatContact { t } => Some(t), _ => None }).unwrap_or(0.0);
                            let at = |id: u16, t: f64| {
                                let track = &step.viz.actors.iter().find(|a| a.0 == id)?.1;
                                Some(track.iter().min_by(|a, b| (a.0 - t).abs().total_cmp(&(b.0 - t).abs()))?.1)
                            };
                            let touch = step.facts.iter().find_map(|f| match *f {
                                Input::BallTouched { t, what: Touch::Fielder { x, y, .. } } => {
                                    let near = |id: u16| at(id, t).map_or(f64::INFINITY, |p| (p.x - x).hypot(p.y - y));
                                    let man = step.viz.actors.iter().map(|a| a.0).filter(|id| id & 0x80 != 0).min_by(|a, b| near(*a).total_cmp(&near(*b)))?;
                                    Some((man & 0x7f, t - tc))
                                }
                                _ => None,
                            });
                            let held = step.viz.secured.first().map(|&(t, id)| (id & 0x7f, t - tc, at(id, t).map_or(f64::NAN, |p| p.x.hypot(p.y))));
                            let batter_out = step.rules_events.iter().any(|e| matches!(*e, Event::RunnerOut { runner, .. } if runner == step.batter));
                            let took = step.viz.secured.iter().skip(1).find(|x| x.1 & 0x7f == 1 && at(x.1, x.0).is_some_and(|p| (p.x - bag.x).hypot(p.y - bag.y) < 2.0));
                            let batter_there = step.facts.iter().find_map(|f| match *f { Input::BaseTouched { t, agent, base: 1, .. } if agent == step.batter => Some(t), _ => None });
                            let margin = took.zip(batter_there).map_or(f64::NAN, |(x, b)| b - x.0);
                            let runs = step.rules_events.iter().filter(|e| matches!(e, Event::RunScored { .. })).count();
                            let (t, h) = (touch.unwrap_or((0, f64::NAN)), held.unwrap_or((0, f64::NAN, f64::NAN)));
                            out.push(format!(
                                "B,{:.1},{:.1},{},{:.3},{},{:.3},{:.2},{},{},{margin:.2},{runs}",
                                ev / bb_math::units::MPH, la.to_degrees(), t.0, t.1, h.0, h.1, h.2, u8::from(batter_out), u8::from(took.is_some())
                            ));
                        }
                    }
                    out
                })
            })
            .collect();
        threads
            .into_iter()
            .flat_map(|t| t.join().unwrap())
            .collect()
    });
    println!("{}", rows.join("\n"));
}
