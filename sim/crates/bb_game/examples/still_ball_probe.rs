//! Measuring only: how fielders pick up a ball that lies still or barely rolls (agent-models
//! §5.4, "A ball that lies still").
//! `-- [games=100] [first_seed=0] [list]`.
//!
//! A try counts when a glove or hand goes for a batted or loose ball on the ground that moves
//! slower than 1.5 m/s. "Until held" is the time from a try that did not hold it to the moment
//! that somebody has the ball. The second table has every try with the bare hand, by whether the
//! batter was at first base already (then no infielder is in a hurry for him).
use bb_game::live::{job_trace, read_trace};
use bb_math::Vec3;
use bb_rules::Input;
use std::collections::BTreeMap;

const NAMES: [&str; 9] = ["P", "C", "1B", "2B", "3B", "SS", "LF", "CF", "RF"];
/// A ball slower than this lies still, or nearly, m/s.
const STILL_MPS: f64 = 1.5;
/// Runs of a man, m/s: the upper end of each line of the report.
const RUNS: [f64; 5] = [1.5, 3.0, 4.5, 6.0, 99.0];

#[derive(Default, Clone, Copy)]
struct Line {
    tries: u32,
    held: u32,
    bare: u32,
    /// Not held at first: how many somebody had later, the total time, and those over 1.5 s.
    later: u32,
    wait_s: f64,
    long: u32,
    /// Tries with an out later in the play.
    outs: u32,
}

fn flat(v: Vec3) -> f64 {
    v.x.hypot(v.y)
}

type Lines = BTreeMap<(&'static str, usize), Line>;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let games: u64 = args.first().map_or(100, |a| a.parse().unwrap());
    let first: u64 = args.get(1).map_or(0, |a| a.parse().unwrap());
    let list = args.get(2).is_some_and(|a| a == "list");
    let parts: Vec<_> = (0..4)
        .map(|k| {
            std::thread::spawn(move || {
                let mut lines = Lines::new();
                (first..first + games)
                    .filter(|s| s % 4 == k)
                    .for_each(|s| one_game(s, list, &mut lines));
                lines
            })
        })
        .collect();
    let mut lines = Lines::new();
    for p in parts {
        for (k, l) in p.join().unwrap() {
            let e = lines.entry(k).or_default();
            e.tries += l.tries;
            e.held += l.held;
            e.bare += l.bare;
            e.later += l.later;
            e.wait_s += l.wait_s;
            e.long += l.long;
            e.outs += l.outs;
        }
    }
    println!("{games} games from seed {first}: tries at a ball slower than {STILL_MPS} m/s");
    println!(
        "{:28} {:>10} {:>6} {:>7} {:>6} {:>10} {:>8} {:>6}",
        "who", "his run", "tries", "held", "bare", "then, s", ">1.5 s", "outs"
    );
    for ((who, k), l) in &lines {
        println!(
            "{who:28} {:>10} {:6} {:6.1}% {:6} {:10.2} {:8} {:6}",
            if *k == RUNS.len() {
                "any".into()
            } else if *k + 1 == RUNS.len() {
                "faster".into()
            } else {
                format!("to {:.1}", RUNS[*k])
            },
            l.tries,
            100.0 * f64::from(l.held) / f64::from(l.tries.max(1)),
            l.bare,
            l.wait_s / f64::from(l.later.max(1)),
            l.long,
            l.outs
        );
    }
}

fn one_game(seed: u64, list: bool, lines: &mut Lines) {
    let mut g = bb_game::game::Game::new(seed, false);
    job_trace::ON.set(true);
    read_trace::ON.set(true);
    let mut n = 0;
    loop {
        job_trace::take();
        read_trace::take();
        read_trace::take_caps();
        let Some(step) = g.step_pitch() else { break };
        n += 1;
        let ticks = job_trace::take();
        let caps = read_trace::take_caps();
        let still = |c: &&read_trace::Cap| !c.thrown && !c.in_air && c.z < 0.1;
        // The batter, and when he got to first.
        let at_first = step.facts.iter().find_map(|f| match *f {
            Input::BaseTouched { t, agent, base, .. } if base == 1 && agent == step.batter => {
                Some(t)
            }
            _ => None,
        });
        for c in caps.iter().filter(still) {
            let run = flat(c.vel);
            let k = RUNS
                .iter()
                .position(|&r| run <= r)
                .unwrap_or(RUNS.len() - 1);
            let held = c.d <= 0.06;
            let had = ticks
                .iter()
                .find(|w| w.t > c.t + 1e-6 && w.holder.is_some())
                .and_then(|w| w.holder.map(|h| (w.t - c.t, h)));
            let who = match c.i {
                0 | 1 => "pitcher, catcher",
                2..=5 => "infielders",
                _ => "outfielders",
            };
            let late = at_first.is_some_and(|t| t <= c.t);
            let slow = flat(c.ball_v) < STILL_MPS;
            let foul = c.ball.x.abs() > c.ball.y;
            let bare = match (c.bare, foul, late) {
                (false, ..) => "",
                (_, true, _) => "bare hand, foul ground",
                (_, _, false) => "bare hand, batter on his way",
                _ => "bare hand, batter at first",
            };
            for (key, k) in [(who, k), ("all", k), (bare, RUNS.len())] {
                if k < RUNS.len() && !slow || key.is_empty() {
                    continue;
                }
                let l = lines.entry((key, k)).or_default();
                l.tries += 1;
                l.held += u32::from(held);
                l.bare += u32::from(c.bare);
                l.outs += u32::from(step.calls.iter().any(|o| o.t_out > c.t));
                if let (false, Some((s, _))) = (held, had) {
                    l.later += 1;
                    l.wait_s += s;
                    l.long += u32::from(s > 1.5);
                }
            }
            if list && !held && (slow || c.bare) {
                println!(
                    "seed {seed} pitch {n} t {:.2} {} run {run:.1} ball {:.1} at ({:.1},{:.1}) off by {:.0} cm{}{} then {}",
                    c.t,
                    NAMES[c.i],
                    flat(c.ball_v),
                    c.ball.x,
                    c.ball.y,
                    c.d * 100.0,
                    if c.bare && late {
                        " bare, batter at first"
                    } else if c.bare {
                        " bare"
                    } else {
                        ""
                    },
                    if c.diving { " dive" } else { "" },
                    had.map_or("nobody".into(), |(s, i)| format!(
                        "{} after {s:.2} s",
                        NAMES[i]
                    )),
                );
            }
        }
    }
}
