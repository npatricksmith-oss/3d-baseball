//! Diagnostic (#135, agent-models §6.2 "Sliding home"): how runners come home on a live play,
//! by how long before (−) or after (+) them the ball was in a fielder's hands at the plate:
//! safe on their feet, safe with a slide, put out on their feet, put out sliding.
//! `-- [games] [first seed]`; with `LIST=1` it also names each play with the ball at the plate.
use bb_game::{game::Game, play::FielderAttrs};
use bb_rules::{Event, Input};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let arg = |i: usize, d: u64| a.get(i).map_or(d, |x| x.parse().unwrap());
    let (n, first) = (arg(1, 100), arg(2, 0));
    let list = std::env::var("LIST").is_ok();
    // [ball: under -0.5 s, to 0, to +0.5, to +1, later or never] -> the four ways.
    let mut c = [[0usize; 4]; 5];
    let mut late = Vec::new();
    for seed in first..first + n {
        let mut g =
            Game::new(seed, true).with_fielders(core::array::from_fn(FielderAttrs::average));
        while let Some(s) = g.step_pitch() {
            if s.batted.is_none() {
                continue;
            }
            // When a fielder held the ball within 2 m of the plate.
            let held = |t: f64| {
                let spot = |ts: f64, id: u16| {
                    let track = &s.viz.actors.iter().find(|x| x.0 == id)?.1;
                    let i = track.partition_point(|k| k.0 < ts).min(track.len() - 1);
                    Some(track[i].1)
                };
                s.viz
                    .secured
                    .iter()
                    .filter(|&&(ts, id)| {
                        spot(ts, id).is_some_and(|p| p.x.hypot(p.y) < 2.0) && ts > t - 5.0
                    })
                    .map(|x| x.0 - t)
                    .find(|d| *d > -3.0)
                    .unwrap_or(f64::INFINITY)
            };
            let mut home: Vec<(u16, f64, bool)> = s
                .facts
                .iter()
                .filter_map(|f| match f {
                    Input::BaseTouched {
                        t,
                        agent,
                        base: 4,
                        holding_ball: false,
                    } => Some((*agent, *t, false)),
                    _ => None,
                })
                .collect();
            for e in &s.rules_events {
                if let Event::RunnerOut {
                    runner, base: 4, ..
                } = e
                    && let Some(call) = s.calls.iter().find(|c| c.runner == *runner)
                {
                    home.push((*runner, call.t_out, true));
                }
            }
            for (id, t, out) in home {
                let slide = s
                    .viz
                    .runner_slides
                    .iter()
                    .find(|x| x.agent == id && x.base == 4);
                let d = held(t);
                if list && d.is_finite() {
                    println!(
                        "seed {seed} play {} runner {id:#x} out {out} t {t:.2} ball {d:+.2} slide {:?}",
                        s.play,
                        slide.map(|x| x.t_leave)
                    );
                }
                let row = if d < -0.5 {
                    0
                } else if d < 0.0 {
                    1
                } else if d < 0.5 {
                    2
                } else if d < 1.0 {
                    3
                } else {
                    4
                };
                c[row][2 * usize::from(out) + usize::from(slide.is_some())] += 1;
                if let Some(x) = slide.filter(|x| x.t_touch.is_finite()) {
                    late.push(x.at_end.norm());
                }
            }
        }
    }
    println!("ball at the plate      safe up  safe slide  out up  out slide");
    for (label, r) in [
        "over 0.5 s before him",
        "up to 0.5 s before",
        "up to 0.5 s after",
        "0.5 to 1 s after",
        "later or never",
    ]
    .iter()
    .zip(c)
    {
        println!("{label:22} {:7} {:11} {:7} {:10}", r[0], r[1], r[2], r[3]);
    }
    late.sort_by(f64::total_cmp);
    if !late.is_empty() {
        println!(
            "stopped past the plate, m: median {:.2}, longest {:.2}",
            late[late.len() / 2],
            late[late.len() - 1]
        );
    }
}
