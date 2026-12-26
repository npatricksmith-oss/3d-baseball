//! Measuring only: who is behind the man fielding a hit and behind each throw, and what the
//! outfielders do when they do not have the ball (#939, agent-models §5.7).
//! `-- [games=100] [first_seed=0] [list]`.
//!
//! A play counts when a batted ball comes down and an outfielder is the first to have it.
//! A throw is backed up when, as it gets to its man, another fielder stands 4 to 45 m past him
//! and within 4 m of the throw's line.
use bb_game::live::job_trace::{self, Tick};
use bb_math::Vec3;
use bb_rules::Input;
use std::collections::BTreeMap;

const NAMES: [&str; 9] = ["P", "C", "1B", "2B", "3B", "SS", "LF", "CF", "RF"];
/// Past the man, and beside the line, m.
const PAST_M: (f64, f64) = (4.0, 45.0);
const BESIDE_M: f64 = 4.0;

#[derive(Default)]
struct Sums {
    /// Count and total by line of the report.
    n: BTreeMap<String, (u32, f64)>,
}

impl Sums {
    fn add(&mut self, k: String, x: f64) {
        let e = self.n.entry(k).or_default();
        e.0 += 1;
        e.1 += x;
    }
}

fn job(w: &Tick, i: usize) -> String {
    match w.job[i] {
        0 => "nothing".into(),
        1 => "going for the ball".into(),
        j @ 10..=14 => format!("on base {}", j - 10),
        j @ 20..=24 => format!("cutoff toward {}", j - 20),
        _ if w.backs[i] == 0 => "behind the fielder".into(),
        _ => format!("behind base {}", w.backs[i]),
    }
}

/// Who stands in the line of a throw from `from` past `to` (not `not`), and how far past.
fn behind(w: &Tick, from: Vec3, to: Vec3, not: [usize; 2]) -> Option<(usize, f64)> {
    let u = Vec3::new(to.x - from.x, to.y - from.y, 0.0).normalized();
    (0..9)
        .filter(|i| !not.contains(i))
        .filter_map(|i| {
            let d = Vec3::new(w.pos[i].x - to.x, w.pos[i].y - to.y, 0.0);
            let past = d.dot(u);
            let beside = (d - u * past).norm();
            (past >= PAST_M.0 && past <= PAST_M.1 && beside <= BESIDE_M).then_some((i, past))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let games: u64 = a.first().map_or(100, |s| s.parse().unwrap());
    let first: u64 = a.get(1).map_or(0, |s| s.parse().unwrap());
    let list = a.get(2).is_some_and(|s| s == "list");
    let parts: Vec<_> = (0..4)
        .map(|k| {
            std::thread::spawn(move || {
                let mut n = Sums::default();
                (first..first + games)
                    .filter(|s| s % 4 == k)
                    .for_each(|s| one_game(s, list, &mut n));
                n
            })
        })
        .collect();
    let mut all = Sums::default();
    for p in parts {
        for (k, (c, x)) in p.join().unwrap().n {
            let e = all.n.entry(k).or_default();
            e.0 += c;
            e.1 += x;
        }
    }
    println!("{games} games from seed {first}\n count     mean  what");
    for (k, (c, x)) in all.n {
        println!("{c:6} {:8.2}  {k}", x / f64::from(c));
    }
}

fn one_game(seed: u64, list: bool, n: &mut Sums) {
    let mut g = bb_game::game::Game::new(seed, false);
    job_trace::ON.set(true);
    loop {
        job_trace::take();
        let Some(step) = g.step_pitch() else { break };
        let ticks = job_trace::take();
        let Some(path) = &step.batted else { continue };
        let Some((t_got, by)) = step.facts.iter().find_map(|f| match *f {
            Input::GloveSecured { t, fielder, .. } => Some((t, (fielder & 0x7F) as usize - 1)),
            _ => None,
        }) else {
            continue;
        };
        if by < 6 || path.bounces.first().is_none_or(|b| b.0 >= t_got) {
            continue;
        }
        let Some(k0) = ticks.iter().position(|w| w.holder == Some(by)) else {
            continue;
        };
        let on = match step.viz.delivery.runners {
            [_, Some(_), _] | [_, _, Some(_)] => "c scoring position",
            [Some(_), ..] => "b runner on first",
            _ => "a nobody on",
        };
        let got = &ticks[k0];
        let at = got.pos[by];
        let far = if at.norm() > 85.0 { "deep" } else { "single" };
        let sit = format!("{on}, {far} to {}", NAMES[by]);
        n.add(format!("0 plays: {sit}"), 1.0);
        // As he gets it: who is behind him.
        let there = behind(got, Vec3::new(0.0, 0.0, 0.0), at, [by, by]);
        n.add(
            format!("1 a man behind him as he gets it: {on}, {far}"),
            f64::from(u8::from(there.is_some())),
        );
        // The outfielder sent there: how far he still has to go, how far he is from the ball's
        // line, and how far he has run, against what he could have run.
        if let Some(i) = (6..9).find(|&i| i != by && got.job[i] == 30 && got.backs[i] == 0) {
            let u = Vec3::new(at.x, at.y, 0.0).normalized();
            let d = Vec3::new(got.pos[i].x, got.pos[i].y, 0.0);
            let k = format!("{on}, {far} to {}, by {}", NAMES[by], NAMES[i]);
            n.add(
                format!("6 man behind, m from his spot: {k}"),
                (got.target[i] - got.pos[i]).norm(),
            );
            n.add(
                format!("6 man behind, m beside the line: {k}"),
                (d - u * d.dot(u)).norm(),
            );
            n.add(
                format!("6 man behind, m past the fielder: {k}"),
                d.dot(u) - at.norm(),
            );
            n.add(
                format!("6 man behind, m run: {k}"),
                (got.pos[i] - ticks[0].pos[i]).norm(),
            );
            n.add(
                format!("6 man behind, his speed m/s: {k}"),
                got.vel[i].norm(),
            );
            n.add(
                format!("6 man behind, m from start to spot: {k}"),
                (got.target[i] - ticks[0].pos[i]).norm(),
            );
            n.add(
                format!("6 man behind, s since contact: {k}"),
                t_got - path.t_start(),
            );
        }
        // After it: seconds with no job, for the two others and the pitcher.
        let dt = ticks.get(1).map_or(0.0, |w| w.t - ticks[0].t);
        for i in [0usize, 6, 7, 8].into_iter().filter(|&i| i != by) {
            let idle = ticks[k0..].iter().filter(|w| w.job[i] == 0).count() as f64 * dt;
            let who = if i == 0 {
                "pitcher"
            } else {
                "other outfielders"
            };
            n.add(
                format!("2 seconds with no job after it, {who}: {on}, {far}"),
                idle,
            );
        }
        // Each throw.
        let mut k = k0;
        let mut order = 0;
        while k < ticks.len() {
            let Some((base, to, relay, aim)) = ticks[k].throw else {
                k += 1;
                continue;
            };
            let from = ticks[k.saturating_sub(1)]
                .holder
                .map_or(ticks[k].pos[by], |h| ticks[k].pos[h]);
            let thrower = ticks[k.saturating_sub(1)].holder.unwrap_or(by);
            let mut end = k;
            while end + 1 < ticks.len() && ticks[end + 1].throw.is_some_and(|x| x.1 == to) {
                end += 1;
            }
            order += 1;
            let kind = match (thrower >= 6, relay) {
                (true, true) => "outfielder to the cutoff man".to_string(),
                (true, false) => format!("outfielder to base {base}"),
                (false, _) => format!("infielder to base {base}"),
            };
            let back = behind(&ticks[end], from, aim, [to, thrower]);
            n.add(
                format!("3 throw backed up: {kind}, {on}"),
                f64::from(u8::from(back.is_some())),
            );
            if order == 1 {
                for i in (6..9).filter(|&i| i != by) {
                    n.add(
                        format!(
                            "4 at the first throw's end: {sit}: {} {}",
                            NAMES[i],
                            job(&ticks[end], i)
                        ),
                        1.0,
                    );
                }
            }
            // Did it get away: nobody has it at the next tick.
            if let Some(w) = ticks.get(end + 1) {
                if w.holder.is_none() && w.throw.is_none() {
                    let next = ticks[end + 1..].iter().find(|w| w.holder.is_some());
                    let s = next.map_or(f64::NAN, |x| x.t - w.t);
                    if s > 0.5 {
                        n.add(
                            format!(
                                "5 got away, seconds loose: {kind}, backed {}",
                                back.is_some()
                            ),
                            s,
                        );
                        if list {
                            println!(
                                "seed {seed} play {} t {:.2}: {sit}: {} {kind} got away {s:.2} s, had by {:?}, behind {:?}; jobs {}",
                                step.play,
                                w.t - path.t_start(),
                                NAMES[thrower],
                                next.and_then(|x| x.holder).map(|h| NAMES[h]),
                                back.map(|b| (NAMES[b.0], b.1)),
                                (0..9)
                                    .map(|i| format!("{} {}", NAMES[i], job(&ticks[end], i)))
                                    .collect::<Vec<_>>()
                                    .join(", ")
                            );
                        }
                    }
                }
            }
            k = end + 1;
        }
    }
    job_trace::ON.set(false);
}
