//! Throws for a tag (agent-models §5.5, "Low for a tag"): one line for each runner who comes to
//! second, third or home within a second of a throw's arrival there with no force on him.
//! `-- [first seed] [games]`: seed, play, base, out or safe, how high the ball was taken and how
//! far from the man's body (m), on a hop (1) or on the fly (0), and from the catch to the tag or to
//! the runner's touch of the base (s).
use bb_game::{game::Game, live::read_trace, play::FielderAttrs};
use bb_rules::{Event, Input};

fn main() {
    let arg = |i: usize, d: u64| {
        std::env::args()
            .nth(i)
            .map_or(d, |x| x.parse().expect("a number"))
    };
    let (first, games) = (arg(1, 0), arg(2, 50));
    println!("seed,play,base,out,z,side,hop,dt");
    for seed in first..first + games {
        let mut g =
            Game::new(seed, true).with_fielders(core::array::from_fn(FielderAttrs::average));
        read_trace::ON.with(|x| x.set(true));
        loop {
            read_trace::take();
            read_trace::take_caps();
            let Some(s) = g.step_pitch() else { break };
            let caps = read_trace::take_caps();
            if s.batted.is_none() {
                continue;
            }
            // The last ball taken before `t`, up to `after` later, by a man after the one who
            // fielded it (on the fly or on the hop): when, and how high.
            let taken = |t: f64, after: f64| {
                s.viz
                    .secured
                    .iter()
                    .skip(1)
                    .filter(|x| x.0 <= t + after)
                    .filter_map(|x| {
                        caps.iter()
                            .rfind(|c| (c.t - x.0).abs() < 1e-6)
                            .map(|c| (c.t, (c.z, c.horiz, !c.thrown), x.1))
                    })
                    .next_back()
            };
            let spot = |t: f64, id: u16| {
                let track = &s.viz.actors.iter().find(|x| x.0 == id)?.1;
                let i = track.partition_point(|k| k.0 < t).min(track.len() - 1);
                Some(track[i].1)
            };
            for f in &s.facts {
                match *f {
                    Input::TagContact { t, runner, .. } => {
                        let base = s.rules_events.iter().find_map(|e| match e {
                            Event::RunnerOut {
                                runner: r, base, ..
                            } if *r == runner => Some(*base),
                            _ => None,
                        });
                        if let (Some(base), Some((at, z, _))) = (base, taken(t, 0.0)) {
                            println!(
                                "{seed},{},{base},1,{:.2},{:.2},{},{:.2}",
                                s.play,
                                z.0,
                                z.1,
                                u8::from(z.2),
                                t - at
                            );
                        }
                    }
                    Input::BaseTouched {
                        t,
                        agent,
                        base,
                        holding_ball: false,
                    } if base >= 2 => {
                        let bag = bb_game::play::base_pos(base);
                        if let Some((at, z, by)) = taken(t, 1.0)
                            && (t - at).abs() < 1.0
                            && spot(at, by).is_some_and(|p| (p - bag).norm() < 2.0)
                            && spot(t, agent).is_some()
                        {
                            println!(
                                "{seed},{},{base},0,{:.2},{:.2},{},{:.2}",
                                s.play,
                                z.0,
                                z.1,
                                u8::from(z.2),
                                t - at
                            );
                        }
                    }
                    _ => {}
                }
            }
        }
    }
}
