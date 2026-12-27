//! Infielders' throws to first as Statcast sorts them (issues #873, #908), one CSV row a throw,
//! for `analysis/statcast/throws_to_first.py --sim`. `-- [games] [first seed]`.
//!
//! `pos` (1–9), `length` of the throw (m), `wide`: how far to the side of the bag it was going
//! as it left the hand (m), `z`: its height 8 ft from the bag or where it was caught before that
//! (m), `kind` (Statcast's zones; Beyond: never within 8 ft), `out` at first, `margin`: how long
//! after the ball got there the batter did (s), `hurry`, `off` balance, `stood`: how far from the
//! bag its catcher was (m, −1 nobody within 3 s), `by` whom, `speed` of the throw (m/s), the
//! height of its `release` (m), how far he `ran` to the ball (m, + to his right), `jump` (1 for
//! a jump throw), `error` (the scorer's kind, 0 none).
use bb_game::play::base_pos;
use bb_stats::errors::fielding_errors;
use std::sync::atomic::{AtomicU64, Ordering};

const FT: f64 = 0.3048;
const NEAR: f64 = 8.0 * FT;

fn main() {
    let a: Vec<u64> = std::env::args()
        .skip(1)
        .filter_map(|s| s.parse().ok())
        .collect();
    let games = a.first().copied().unwrap_or(100);
    let first = a.get(1).copied().unwrap_or(0);
    println!(
        "seed,play,pos,length,wide,z,kind,out,margin,hurry,off,stood,by,t,speed,release,ran,jump,error"
    );
    let next = AtomicU64::new(first);
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    std::thread::scope(|sc| {
        for _ in 0..threads {
            sc.spawn(|| {
                loop {
                    let seed = next.fetch_add(1, Ordering::Relaxed);
                    if seed >= first + games {
                        break;
                    }
                    print!("{}", game(seed));
                }
            });
        }
    });
}

fn game(seed: u64) -> String {
    let mut g = bb_game::game::Game::new(seed, true);
    let mut rows: Vec<(u32, u16, f64, String)> = Vec::new();
    while let Some(step) = g.step_pitch() {
        let Some((_, la, _)) = step.record.batted else {
            continue;
        };
        let viz = &step.viz;
        let Some(&(t, id)) = viz.released.first() else {
            continue;
        };
        let pos = id & 0x7f;
        // The fielder's throw of a grounder he fielded, let go toward first.
        let i = viz.batted.partition_point(|p| p[0] < t - 1e-9);
        let Some(o) = viz.batted.get(i..i + 3).filter(|_| pos <= 6 && la < 0.17) else {
            continue;
        };
        let bag = base_pos(1);
        let line = (bag.x - o[0][1], bag.y - o[0][2]);
        let go = (o[2][1] - o[0][1], o[2][2] - o[0][2]);
        let length = line.0.hypot(line.1);
        let along = (line.0 * go.0 + line.1 * go.1) / length;
        let side = (go.0 * line.1 - go.1 * line.0) / length;
        if along < 4.0 * side.abs() || length < 5.0 {
            continue;
        }
        let take = viz.secured.iter().find(|s| s.0 > t);
        let end = take.map_or(f64::INFINITY, |s| s.0).min(t + 3.0);
        let off = |p: &[f64; 4]| (p[1] - bag.x).hypot(p[2] - bag.y);
        let path = &viz.batted[i..];
        let flown = path.partition_point(|p| p[0] <= end + 1e-9);
        let at = path[..flown]
            .iter()
            .position(|p| off(p) <= NEAR)
            .unwrap_or(flown - 1);
        // How far to the side of the bag it goes, from the last of its way there (it curves).
        let (p, q) = (path[at.saturating_sub(3)], path[at.max(1)]);
        let u = (line.0 / length, line.1 / length);
        let last = (q[1] - p[1], q[2] - p[2]);
        let left = (bag.x - q[1]) * u.0 + (bag.y - q[2]) * u.1;
        let drift = (last.0 * u.1 - last.1 * u.0) / (last.0 * u.0 + last.1 * u.1);
        let wide = (q[1] - bag.x) * u.1 - (q[2] - bag.y) * u.0 + drift * left;
        let bounce = path[..=at]
            .windows(3)
            .find(|w| w[1][3] < 0.12 && w[1][3] <= w[0][3] && w[1][3] <= w[2][3])
            .map(|w| off(&w[1]));
        // A throw caught before the perimeter counts too (a pitcher or first baseman coming to it).
        let near =
            off(&path[at]) <= NEAR || take.is_some_and(|s| s.0 <= t + 3.0 && wide.abs() < NEAR);
        let z = path[at][3];
        let kind = match bounce {
            _ if !near => "Beyond",
            Some(d) if d > 15.0 * FT => "Bounce",
            Some(_) => "Scoop",
            None if z > 7.0 * FT => "High",
            None if z < FT => "Low",
            None if wide.abs() > 5.0 * FT => "Wide",
            None => "On Target",
        };
        // When the batter comes to the bag.
        let batter = viz
            .actors
            .iter()
            .find(|a| a.0 == step.batter)
            .and_then(|a| {
                a.1.iter().find(|p| {
                    (p.1.x - bag.x).hypot(p.1.y - bag.y) < 0.7 || p.1.x + p.1.y > bag.x + bag.y
                })
            })
            .map_or(9.0, |p| p.0);
        let (stood, by) = take.filter(|s| s.0 <= t + 3.0).map_or((-1.0, 0), |s| {
            let who = viz.actors.iter().find(|a| a.0 == s.1).unwrap();
            let p = who
                .1
                .iter()
                .min_by(|p, q| (p.0 - s.0).abs().total_cmp(&(q.0 - s.0).abs()))
                .unwrap();
            ((p.1.x - bag.x).hypot(p.1.y - bag.y), s.1 & 0x7f)
        });
        let gone = path[0][1..]
            .iter()
            .zip(&path[2][1..])
            .map(|(a, b)| (b - a).powi(2));
        let speed = gone.sum::<f64>().sqrt() / (path[2][0] - path[0][0]);
        let man = &viz.actors.iter().find(|a| a.0 == id).unwrap().1;
        let (from, to) = (
            man[0].1,
            man[man.partition_point(|p| p.0 < t).min(man.len() - 1)].1,
        );
        let right = ((to.x - from.x) * -from.y - (to.y - from.y) * -from.x) / from.x.hypot(from.y);
        let ran = (to.x - from.x).hypot(to.y - from.y).copysign(right);
        let out = step.calls.iter().any(|c| c.base == 1 && c.t_out > t);
        rows.push((
            viz.play,
            pos,
            t,
            format!(
                "{seed},{},{pos},{length:.2},{wide:.3},{z:.2},{kind},{},{:.2},{:.2},{},{stood:.2},{by},{t:.2},{speed:.2},{:.2},{ran:.2},{}",
                viz.play,
                out as u8,
                batter - path[at][0] - off(&path[at]).min(NEAR) / 30.0,
                viz.hurry[0].0,
                viz.hurry[0].1 as u8,
                path[0][3],
                viz.jump_throws.contains(&(t, id)) as u8,
            ),
        ));
    }
    let result = g.finish();
    let mut charged = Vec::new();
    for play in bb_schema::log::read(&result.log).unwrap().plays {
        for e in fielding_errors(play) {
            charged.push((play.play_index(), e.fielder & 0x7f, e.t, e.kind.0));
        }
    }
    rows.into_iter()
        .map(|(play, pos, t, row)| {
            let e = charged
                .iter()
                .find(|c| c.0 == play && c.1 == pos && (c.2 - t).abs() < 0.02)
                .map_or(0, |c| c.3);
            format!("{row},{e}\n")
        })
        .collect()
}
