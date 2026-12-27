//! Measuring only: how long the second baseman and the shortstop have no job while a batted
//! ball is loose (issue #160, agent-models §5.7). `-- [games=120] [first_seed=0] [list]`.
//!
//! A stretch: a middle infielder has no job for more than `MIN_S` between the defense's first
//! call and the moment somebody has the ball. Each is counted by the ball (on the ground, in the
//! air and dropped, caught), by who got it, by the runners, and by his jobs before and after.
use bb_game::live::job_trace;
use bb_rules::{Event, Input, OutKind};
use std::collections::BTreeMap;

const MIN_S: f64 = 0.1;
/// The infield dirt's edge, as the defense uses it (rules-spec §5.8).
const INFIELD_M: f64 = 47.4;

#[derive(Default)]
struct Sum {
    balls: u32,
    stretches: u32,
    seconds: f64,
    /// Balls with nobody assigned to second base as somebody gets the ball.
    second_open: u32,
}

type Counts = BTreeMap<String, Sum>;

fn job(j: u8) -> String {
    match j {
        0 => "none".into(),
        1 => "ball".into(),
        10..=14 => format!("base {}", j - 10),
        20..=24 => format!("cut {}", j - 20),
        _ => "backup".into(),
    }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let games: u64 = a.first().map_or(120, |s| s.parse().unwrap());
    let first: u64 = a.get(1).map_or(0, |s| s.parse().unwrap());
    let list = a.get(2).is_some_and(|s| s == "list");
    let parts: Vec<_> = (0..4)
        .map(|k| {
            std::thread::spawn(move || {
                let mut n = Counts::new();
                (first..first + games)
                    .filter(|s| s % 4 == k)
                    .for_each(|s| one_game(s, list, &mut n));
                n
            })
        })
        .collect();
    let mut all = Counts::new();
    for p in parts {
        for (k, s) in p.join().unwrap() {
            let e = all.entry(k).or_default();
            e.balls += s.balls;
            e.stretches += s.stretches;
            e.seconds += s.seconds;
            e.second_open += s.second_open;
        }
    }
    println!("{games} games from seed {first}\n balls  stretches  seconds  second open");
    for (k, s) in all {
        println!(
            "{:6} {:10} {:8.1} {:12}  {k}",
            s.balls, s.stretches, s.seconds, s.second_open
        );
    }
}

fn one_game(seed: u64, list: bool, n: &mut Counts) {
    let mut g = bb_game::game::Game::new(seed, false);
    job_trace::ON.set(true);
    loop {
        job_trace::take();
        let Some(step) = g.step_pitch() else { break };
        let ticks = job_trace::take();
        let (Some(path), Some(t0)) = (&step.batted, ticks.first().map(|w| w.t)) else {
            continue;
        };
        let Some((t_got, by)) = step.facts.iter().find_map(|f| match *f {
            Input::GloveSecured { t, fielder, .. } => Some((t, (fielder & 0x7F) as usize)),
            _ => None,
        }) else {
            continue;
        };
        let t_c = path.t_start();
        let caught = step.rules_events.iter().any(|e| {
            matches!(
                e,
                Event::RunnerOut {
                    kind: OutKind::FlyOut,
                    ..
                }
            )
        });
        let down = path.bounces.first().copied();
        let ball = match down {
            _ if caught => "caught",
            Some((_, x, y)) if x.hypot(y) < INFIELD_M => "down in the infield",
            Some((_, x, y)) if x.hypot(y) < 80.0 => "down in short outfield",
            _ => "down deep",
        };
        let who = if by >= 7 { "outfielder" } else { "infielder" };
        let on = match step.viz.delivery.runners {
            [_, Some(_), _] | [_, _, Some(_)] => "scoring position",
            [Some(_), ..] => "runner on first",
            _ => "nobody on",
        };
        let key = format!("{ball}, {who} has it, {on}");
        let loose: Vec<_> = ticks.iter().filter(|w| w.t < t_got).collect();
        let sum = n.entry(key.clone()).or_default();
        sum.balls += 1;
        sum.second_open += loose.last().map_or(0, |w| u32::from(!w.job.contains(&12)));
        for i in [3usize, 5] {
            let mut from: Option<usize> = None;
            for k in 0..=loose.len() {
                let idle = loose.get(k).is_some_and(|w| w.job[i] == 0);
                if idle {
                    from.get_or_insert(k);
                    continue;
                }
                let Some(k0) = from.take() else { continue };
                let (a, b) = (loose[k0], loose[k - 1]);
                let s = b.t - a.t;
                if s <= MIN_S {
                    continue;
                }
                let before = if k0 == 0 {
                    "start".into()
                } else {
                    job(loose[k0 - 1].job[i])
                };
                let after = loose.get(k).map_or("end".into(), |w| job(w.job[i]));
                for key in [
                    key.clone(),
                    format!("{ball}, {who} has it: {before} > {after}"),
                ] {
                    let e = n.entry(key).or_default();
                    e.stretches += 1;
                    e.seconds += s;
                }
                if list {
                    println!(
                        "seed {seed} play {} {} {:.2}-{:.2} ({s:.2} s) {before} > {after}; {key}; ball down {:.2} s, had at {:.2} s by {by}; moved {:.1} m; t0 {:.2}",
                        step.play,
                        if i == 3 { "2B" } else { "SS" },
                        a.t - t_c,
                        b.t - t_c,
                        down.map_or(f64::NAN, |d| d.0 - t_c),
                        t_got - t_c,
                        (b.pos[i] - a.pos[i]).norm(),
                        t0 - t_c,
                    );
                }
            }
        }
    }
    job_trace::ON.set(false);
}
