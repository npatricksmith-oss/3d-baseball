//! Measuring only: men with no part in the catch of a ball in the air who stop hard
//! (agent-models §5.7, "No hurry"). `-- [games=40] [first_seed=0]`.
//!
//! A hard stop: a man not going for the ball slows from 4 m/s or more to 0.7 m/s or less at
//! 3.5 m/s² or more on average (most of `BRAKE`, 4.75).
use bb_game::live::job_trace;
use bb_rules::{Event, Input, OutKind};
use std::collections::BTreeMap;

const FAST_MPS: f64 = 4.0;
const STOPPED_MPS: f64 = 0.7;
const HARD_MPS2: f64 = 3.5;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let games: u64 = a.first().map_or(40, |s| s.parse().unwrap());
    let first: u64 = a.get(1).map_or(0, |s| s.parse().unwrap());
    let parts: Vec<_> = (0..4)
        .map(|k| {
            std::thread::spawn(move || {
                let mut n: BTreeMap<String, u32> = BTreeMap::new();
                (first..first + games)
                    .filter(|s| s % 4 == k)
                    .for_each(|s| one_game(s, &mut n));
                n
            })
        })
        .collect();
    let mut all: BTreeMap<String, u32> = BTreeMap::new();
    for p in parts {
        for (k, n) in p.join().unwrap() {
            *all.entry(k).or_default() += n;
        }
    }
    for (k, n) in all {
        println!("{n:6}  {k}");
    }
}

fn one_game(seed: u64, n: &mut BTreeMap<String, u32>) {
    let mut g = bb_game::game::Game::new(seed, false);
    job_trace::ON.set(true);
    loop {
        job_trace::take();
        let Some(step) = g.step_pitch() else { break };
        let ticks = job_trace::take();
        // Balls caught for an out, and when.
        let fly = step.rules_events.iter().any(|e| {
            matches!(
                e,
                Event::RunnerOut {
                    kind: OutKind::FlyOut,
                    ..
                }
            )
        });
        let secured = step.facts.iter().find_map(|f| match *f {
            Input::GloveSecured { t, .. } => Some(t),
            _ => None,
        });
        let Some(t_catch) = secured.filter(|_| fly) else {
            continue;
        };
        *n.entry("balls caught in the air".into()).or_default() += 1;
        for i in 0..9 {
            let mut fast: Option<f64> = None;
            let mut from = (0.0, 0.0);
            for w in &ticks {
                let v = w.vel[i].norm();
                if w.job[i] == 1 {
                    fast = None;
                } else if v >= FAST_MPS {
                    fast = Some(w.t);
                    from = (w.t, v);
                } else if v <= STOPPED_MPS && fast.take().is_some() {
                    let hard = (from.1 - v) / (w.t - from.0).max(1e-9) >= HARD_MPS2;
                    let job = match w.job[i] {
                        0 => "no job",
                        10..=14 => "base",
                        20..=24 => "cutoff",
                        _ => "backup",
                    };
                    let when = if w.t >= t_catch {
                        "after the catch"
                    } else if w.t >= t_catch - 1.0 {
                        "in the last second"
                    } else {
                        "1 s or more before the catch"
                    };
                    *n.entry(format!(
                        "{when}, {job}: {}",
                        if hard { "hard" } else { "easy" }
                    ))
                    .or_default() += 1;
                }
            }
        }
    }
    job_trace::ON.set(false);
}
