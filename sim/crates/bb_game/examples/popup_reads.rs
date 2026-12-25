//! How well the fielders read high pop-ups in games (issue #137, agent-models §5.1): for every
//! ball hit 20° up or more that stays in the park, each fielder going for it within 25 m of
//! where it comes down with a read no older than 0.3 s, the miss of his read of the landing point
//! 3, 2, 1 and 0.5 s before it lands, by launch angle, and how many of the fair ones that come
//! down inside 110 m were caught. `-- [games] [first seed]`
use bb_game::live::read_trace;
use bb_math::Vec3;
use bb_rules::Event;

const LEFT: [f64; 4] = [3.0, 2.0, 1.0, 0.5];
const BINS: [(f64, f64); 5] = [
    (20.0, 35.0),
    (35.0, 50.0),
    (50.0, 65.0),
    (65.0, 75.0),
    (75.0, 91.0),
];

#[derive(Default)]
struct Out {
    /// (launch bin, moment, miss m).
    miss: Vec<(usize, usize, f64)>,
    /// (launch bin, caught).
    caught: Vec<(usize, bool)>,
}

fn game(seed: u64) -> Out {
    let mut o = Out::default();
    read_trace::ON.with(|x| x.set(true));
    let mut g = bb_game::game::Game::new(seed, false);
    loop {
        read_trace::take();
        let Some(st) = g.step_pitch() else { break };
        let (Some((_, la, _)), Some(path)) = (st.record.batted, &st.batted) else {
            continue;
        };
        let Some(k) = BINS
            .iter()
            .position(|b| la.to_degrees() >= b.0 && la.to_degrees() < b.1)
        else {
            continue;
        };
        let Some((tl, x, y)) = path.first_bounce() else {
            continue;
        };
        if path.walls.first().is_some_and(|w| w.0 < tl) {
            continue;
        }
        let land = Vec3::new(x, y, 0.0);
        if x.hypot(y) < 110.0
            && st
                .rules_events
                .iter()
                .any(|e| matches!(e, Event::FairFoulDecided { fair: true }))
        {
            o.caught.push((
                k,
                st.rules_events
                    .iter()
                    .any(|e| matches!(e, Event::Catch { .. })),
            ));
        }
        let recs = read_trace::take();
        for (j, left) in LEFT.iter().enumerate() {
            for i in 0..9 {
                let Some(r) = recs
                    .iter()
                    .filter(|r| r.i == i && r.phase == 1)
                    .min_by(|a, b| {
                        (a.t - (tl - left))
                            .abs()
                            .total_cmp(&(b.t - (tl - left)).abs())
                    })
                else {
                    continue;
                };
                if (r.t - (tl - left)).abs() > 0.05
                    || r.role != 1
                    || r.t - r.read_at > 0.3
                    || (r.pos - land).norm() > 25.0
                {
                    continue;
                }
                if let Some((_, bx, by)) = r.land {
                    o.miss.push((k, j, (bx - x).hypot(by - y)));
                }
            }
        }
    }
    o
}

fn q(v: &mut [f64], f: f64) -> f64 {
    if v.is_empty() {
        return f64::NAN;
    }
    v.sort_by(f64::total_cmp);
    v[((v.len() as f64 * f) as usize).min(v.len() - 1)]
}

fn main() {
    let mut a = std::env::args()
        .skip(1)
        .map(|x| x.parse::<u64>().expect("a number"));
    let (n, s0) = (a.next().unwrap_or(100), a.next().unwrap_or(0));
    let next = std::sync::atomic::AtomicU64::new(0);
    let all = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|sc| {
        for _ in 0..std::thread::available_parallelism().map_or(1, |x| x.get()) {
            sc.spawn(|| {
                loop {
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if i >= n {
                        break;
                    }
                    let o = game(s0 + i);
                    all.lock().unwrap().push(o);
                }
            });
        }
    });
    let all = all.into_inner().unwrap();
    println!(
        "{n} games from seed {s0}: miss of the fielders' reads, m, mean / median / 90th (reads), 3, 2, 1 and 0.5 s before landing"
    );
    for (k, b) in BINS.iter().enumerate() {
        let c: Vec<bool> = all
            .iter()
            .flat_map(|o| &o.caught)
            .filter(|c| c.0 == k)
            .map(|c| c.1)
            .collect();
        print!(
            "{:.0}-{:.0} deg: caught {:4} of {:4}",
            b.0,
            b.1,
            c.iter().filter(|c| **c).count(),
            c.len()
        );
        for j in 0..LEFT.len() {
            let mut v: Vec<f64> = all
                .iter()
                .flat_map(|o| &o.miss)
                .filter(|m| m.0 == k && m.1 == j)
                .map(|m| m.2)
                .collect();
            print!(
                " | {:.2} / {:.2} / {:.2} ({})",
                v.iter().sum::<f64>() / v.len().max(1) as f64,
                q(&mut v, 0.5),
                q(&mut v, 0.9),
                v.len()
            );
        }
        println!();
    }
}
