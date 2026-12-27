//! Measuring only: the cutoff and relay jobs on balls to the outfield (#161, #162, #163,
//! agent-models §5.7): jobs that change hands, two men on one bag, the pitcher's backups, and
//! where the throw and the cutoff man go with a runner on third.
//! `-- [games=100] [first_seed=0] [list]`. `PLAY=seed:play` prints every man's job on one play.
use bb_game::live::job_trace::{self, Tick};
use bb_rules::Input;
use std::collections::BTreeMap;

const NAMES: [&str; 9] = ["P", "C", "1B", "2B", "3B", "SS", "LF", "CF", "RF"];
/// Two men are on one bag when both have the job and both are this near it, m, for longer than
/// this, s.
const AT_BAG_M: f64 = 3.0;
const DOUBLED_S: f64 = 0.5;

type Sums = BTreeMap<String, (u32, f64)>;

fn add(n: &mut Sums, k: String, x: f64) {
    let e = n.entry(k).or_default();
    e.0 += 1;
    e.1 += x;
}

/// The men with a cutoff job, by the base it is toward.
fn cutoff(w: &Tick, men: &[usize]) -> Vec<(usize, u8)> {
    men.iter()
        .filter(|&&i| (20..25).contains(&w.job[i]))
        .map(|&i| (i, w.job[i] - 20))
        .collect()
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
        for (k, (c, x)) in p.join().unwrap() {
            let e = all.entry(k).or_default();
            e.0 += c;
            e.1 += x;
        }
    }
    println!("{games} games from seed {first}\n count     mean  what");
    for (k, (c, x)) in all {
        println!("{c:6} {:8.2}  {k}", x / f64::from(c));
    }
}

fn one_game(seed: u64, list: bool, n: &mut Sums) {
    if std::env::var("PLAY").is_ok_and(|p| !p.starts_with(&format!("{seed}:"))) {
        return;
    }
    let mut g = bb_game::game::Game::new(seed, false);
    let bases: [bb_math::Vec3; 4] = core::array::from_fn(|b| bb_game::play::base_pos(b as u8));
    job_trace::ON.set(true);
    loop {
        job_trace::take();
        let Some(step) = g.step_pitch() else { break };
        let ticks = job_trace::take();
        let Some(path) = &step.batted else { continue };
        if ticks.len() < 3 {
            continue;
        }
        let t0 = path.t_start();
        let dt = ticks[1].t - ticks[0].t;
        let say = |what: String| {
            if list {
                println!("seed {seed} play {}: {what}", step.play);
            }
        };
        let on = match step.viz.delivery.runners {
            [None, None, None] => "---",
            [Some(_), None, None] => "1--",
            [None, Some(_), None] => "-2-",
            [Some(_), Some(_), None] => "12-",
            [None, None, Some(_)] => "--3",
            [Some(_), None, Some(_)] => "1-3",
            [None, Some(_), Some(_)] => "-23",
            [Some(_), Some(_), Some(_)] => "123",
        };
        let got = step.facts.iter().find_map(|f| match *f {
            Input::GloveSecured { t, fielder, .. } => Some((t, (fielder & 0x7F) as usize - 1)),
            _ => None,
        });
        let to_of = got.is_some_and(|(_, by)| by >= 6);
        let hit = got.is_some_and(|(t, _)| path.bounces.first().is_some_and(|b| b.0 < t));
        if let Ok(want) = std::env::var("PLAY")
            && want == format!("{seed}:{}", step.play)
        {
            let mut last = [255u8; 9];
            println!(
                "== {want} {on} got {got:?} bounce {:?}",
                path.bounces.first()
            );
            for w in &ticks {
                let mut key = w.job;
                key[8] = key[8].wrapping_add(w.throw.map_or(0, |x| 100 + x.0));
                if key != last {
                    let j: Vec<String> = (0..9)
                        .map(|i| {
                            format!(
                                "{}:{}@{:.0},{:.0}",
                                NAMES[i], w.job[i], w.pos[i].x, w.pos[i].y
                            )
                        })
                        .collect();
                    println!(
                        "{:.2} hold {:?} throw {:?} {}",
                        w.t - t0,
                        w.holder.map(|h| NAMES[h]),
                        w.throw.map(|x| (x.0, NAMES[x.1], x.2)),
                        j.join(" ")
                    );
                    last = key;
                }
            }
        }
        // 1. The middle infielders' and the corner men's cutoff job changing hands.
        for (men, what) in [([3usize, 5], "middle"), ([2, 4], "corner")] {
            let mut last: Option<usize> = None;
            let mut hands = vec![];
            for w in &ticks {
                if w.throw.is_some() && w.holder.is_none() && hands.is_empty() && last.is_none() {
                    break;
                }
                let c = cutoff(w, &men);
                if let [(i, b)] = c[..] {
                    if let Some(l) = last.filter(|&l| l != i) {
                        hands.push((w.t - t0, i, b));
                        let ran = (w.pos[l] - ticks[0].pos[l]).norm();
                        if ran > 5.0 {
                            add(
                                n,
                                format!("1 {what}: hands over after a run of 5 m and more, m"),
                                ran,
                            );
                        }
                    }
                    last = Some(i);
                }
            }
            if last.is_some() {
                add(n, format!("1 {what} infielder out on a cutoff"), 1.0);
                if !hands.is_empty() {
                    add(
                        n,
                        format!("1 {what}: job changed hands {} times", hands.len()),
                        1.0,
                    );
                    let s: Vec<String> = hands
                        .iter()
                        .map(|h| format!("{:.2} s {} to {}", h.0, NAMES[h.1], h.2))
                        .collect();
                    say(format!("{what} hands: {}", s.join(", ")));
                }
            }
        }
        // 2. Two men on one bag.
        for b in 1..=4u8 {
            let bag = bases[b as usize % 4];
            let mut run = 0usize;
            for (k, w) in ticks.iter().enumerate() {
                let men: Vec<usize> = (0..9)
                    .filter(|&i| w.job[i] == 10 + b && (w.pos[i] - bag).norm() < AT_BAG_M)
                    .collect();
                let two = men.len() > 1;
                if two {
                    run += 1;
                }
                if (!two || k + 1 == ticks.len()) && run > 0 {
                    let s = run as f64 * dt;
                    if s > DOUBLED_S {
                        add(n, format!("2 two men on base {b}, seconds"), s);
                        let v = &ticks[k - 1];
                        let who: Vec<&str> = (0..9)
                            .filter(|&i| v.job[i] == 10 + b)
                            .map(|i| NAMES[i])
                            .collect();
                        say(format!(
                            "two on {b}: {} for {s:.2} s to {:.2}",
                            who.join(" "),
                            w.t - t0
                        ));
                    }
                    run = 0;
                }
            }
        }
        // 3. The pitcher's backup going from one base to another.
        let mut last = 0u8;
        let mut turns = vec![];
        for w in &ticks {
            let b = if w.job[0] == 30 { w.backs[0] } else { continue };
            if last != 0 && b != 0 && b != last {
                turns.push((w.t - t0, b));
            }
            if b != 0 {
                last = b;
            }
        }
        if last != 0 {
            add(n, "3 pitcher backs a base".into(), 1.0);
            if !turns.is_empty() {
                add(
                    n,
                    format!("3 pitcher changes base {} times", turns.len()),
                    1.0,
                );
                say(format!("pitcher turns {turns:.2?}"));
            }
        }
        // 4. With a runner on third, a hit to the outfield: the first throw.
        if to_of && hit {
            let (t_got, by) = got.unwrap();
            let far = ticks
                .iter()
                .find(|w| w.t >= t_got)
                .map_or(0.0, |w| w.pos[by].norm());
            let deep = if far > 85.0 { "deep" } else { "single" };
            let Some(k) = ticks.iter().position(|w| w.t > t_got && w.throw.is_some()) else {
                add(n, format!("4 {on} {deep}: no throw"), 1.0);
                continue;
            };
            let w = &ticks[k];
            let (base, to, relay, _) = w.throw.unwrap();
            let c: Vec<String> = cutoff(w, &[2, 3, 4, 5])
                .iter()
                .map(|c| format!("{} to {}", NAMES[c.0], c.1))
                .collect();
            add(
                n,
                format!(
                    "4 {on} {deep}: throw to base {base}{}",
                    if relay { " by the cutoff man" } else { "" }
                ),
                1.0,
            );
            add(
                n,
                format!("5 {on} {deep}: cutoff men at the release: {}", c.join(", ")),
                1.0,
            );
            if let Some(&(i, _)) = cutoff(w, &[3, 5]).first().filter(|_| deep == "deep") {
                add(
                    n,
                    "7 deep: relay man from his spot at the release, m".into(),
                    (w.pos[i] - w.target[i]).norm(),
                );
            }
            let third = (0..9).any(|i| (w.pos[i] - bases[3]).norm() < 4.0);
            add(
                n,
                format!("6 {on} {deep}: a man at third at the release (share)"),
                f64::from(u8::from(third)),
            );
            if on.ends_with('3') {
                say(format!(
                    "{on} {deep} by {} t {:.2} throw {base} to {} relay {relay}; {}",
                    NAMES[by],
                    w.t - t0,
                    NAMES[to],
                    c.join(", ")
                ));
            }
        }
    }
    job_trace::ON.set(false);
}
