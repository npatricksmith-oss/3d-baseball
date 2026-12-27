//! Which hop fielders take ground balls on, where the ball is from the body, and how often the
//! glove misses it (docs/calibration/2026-12-26-fielding-techniques.md). The first try of each
//! man on each ball that has touched the ground, on his feet. `-- [first seed] [games]`.
use bb_game::live::read_trace;
use std::collections::BTreeMap;

fn main() {
    let a: Vec<u64> = std::env::args()
        .skip(1)
        .filter_map(|s| s.parse().ok())
        .collect();
    let (first, games) = (
        a.first().copied().unwrap_or(0),
        a.get(1).copied().unwrap_or(100),
    );
    let next = std::sync::atomic::AtomicU64::new(first);
    let rows = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|sc| {
        for _ in 0..4 {
            sc.spawn(|| {
                read_trace::ON.with(|x| x.set(true));
                loop {
                    let seed = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if seed >= first + games {
                        break;
                    }
                    let mut g = bb_game::game::Game::new(seed, false);
                    loop {
                        read_trace::take();
                        read_trace::take_caps();
                        let Some(step) = g.step_pitch() else { break };
                        read_trace::take();
                        let caps = read_trace::take_caps();
                        if step.batted.is_none() {
                            continue;
                        }
                        if let Some(c) = caps.into_iter().next()
                            && !c.thrown
                            && c.touched.is_some()
                        {
                            rows.lock().unwrap().push((seed, step.play, c));
                        }
                    }
                }
            });
        }
    });
    let rows = rows.into_inner().unwrap();
    if std::env::var("BB_DUMP").is_ok() {
        println!(
            "seed,play,man,view,z,vz,vh,front,side,speed,sigma,d,ext,dive,since_m,closing,hand"
        );
    }
    let mut t: BTreeMap<(&str, &str), [f64; 6]> = BTreeMap::new();
    for (seed, play, c) in &rows {
        let vh = c.ball_v.x.hypot(c.ball_v.y);
        let u = if vh > 0.1 {
            (c.ball_v.x / vh, c.ball_v.y / vh)
        } else {
            (0.0, 0.0)
        };
        let to = (c.ball.x - c.pos.x, c.ball.y - c.pos.y);
        // In front of him: where the ball comes from. Side: to his left as he faces it.
        let front = -(to.0 * u.0 + to.1 * u.1);
        let side = -(to.0 * u.1 - to.1 * u.0);
        let speed = c.vel.x.hypot(c.vel.y);
        let tp = c.touched.unwrap();
        let since = (c.ball.x - tp.x).hypot(c.ball.y - tp.y);
        let closing = -(c.vel.x * u.0 + c.vel.y * u.1);
        if std::env::var("BB_DUMP").is_ok() {
            println!(
                "{seed},{play},{},{:.3},{:.2},{:.2},{:.2},{front:.2},{side:.2},{speed:.2},{:.4},{:.4},{},{},{since:.2},{closing:.2},{}",
                c.i + 1,
                c.view,
                c.z,
                c.ball_v.z,
                vh,
                c.sigma,
                c.d,
                c.extending as u8,
                c.diving as u8,
                if c.bare { "Bare" } else { "Glove" }
            );
        }
        let who = if c.i >= 6 {
            "OF"
        } else if c.i >= 2 {
            "IF"
        } else {
            "P/C"
        };
        let hop = if c.extending {
            "past his reach"
        } else if c.ball_v.z.abs() < 0.05 {
            "rolling"
        } else if c.ball_v.z < 0.0 {
            "long hop, coming down"
        } else if since < 0.6 {
            "short hop"
        } else {
            "in between, coming up"
        };
        let e = t.entry((who, hop)).or_default();
        for (k, x) in [
            1.0,
            (c.d > 0.06) as u8 as f64,
            c.view,
            since,
            speed,
            c.horiz,
        ]
        .into_iter()
        .enumerate()
        {
            e[k] += x;
        }
    }
    println!(
        "{games} games from seed {first}\nwho hop                        n  share%  miss%  since bounce s   m   his speed  from body m"
    );
    let mut tot: BTreeMap<&str, f64> = BTreeMap::new();
    for ((who, _), e) in &t {
        *tot.entry(who).or_default() += e[0];
    }
    for ((who, hop), e) in &t {
        println!(
            "{who:3} {hop:22} {:6} {:6.1} {:6.2} {:9.3} {:9.2} {:8.2} {:8.2}",
            e[0],
            100.0 * e[0] / tot[who],
            100.0 * e[1] / e[0],
            e[2] / e[0],
            e[3] / e[0],
            e[4] / e[0],
            e[5] / e[0]
        );
    }
}
