//! Diagnostic (issue #149): how a fielder comes under a ball in the air and where he takes it, in
//! games of average fielders. One CSV row for each batted ball caught before it came down.
//! `-- [games] [first seed]`; four threads.
//!
//! Columns: `pos` (1–9), `hang` (s from contact to the catch), `apex` (m), `z` (height of the
//! ball as he takes it, m), `out` (ball from his body, m), `speed` (his, m/s), `fall` (the ball's
//! downward speed, m/s), `wait` (s he had been within 1 m of where he took it), `dist` (his spot
//! at contact to there, m), `path` (what he ran, m), `turn` (degrees his way turned in all while
//! he moved at 0.7 m/s or more), `away` (the most he was farther from the catch than at contact,
//! m), `stops` (times he slowed under 0.3 m/s, more than 1.5 m short of the catch, after he had
//! moved at 0.7 m/s or more), `first` (degrees between his first half metre and the way to the
//! catch), `on` (runners on base).
use bb_game::{game::Game, play::FielderAttrs};
use bb_math::Vec3;
use bb_rules::{Input, Touch};

/// A man's place at `t`, from his recorded track.
fn at(track: &[(f64, Vec3)], t: f64) -> Vec3 {
    let i = track.partition_point(|p| p.0 < t);
    match (i.checked_sub(1).and_then(|k| track.get(k)), track.get(i)) {
        (Some(a), Some(b)) => a.1 + (b.1 - a.1) * ((t - a.0) / (b.0 - a.0)),
        (a, b) => a.or(b).map_or(Vec3::ZERO, |p| p.1),
    }
}

fn game(seed: u64, rows: &mut Vec<String>) {
    let mut g = Game::new(seed, true).with_fielders(core::array::from_fn(FielderAttrs::average));
    while let Some(step) = g.step_pitch() {
        let (f, viz) = (&step.facts, &step.viz);
        let contact = f.iter().find_map(|x| match *x {
            Input::BatContact { t } => Some(t),
            _ => None,
        });
        let taken = f.iter().find_map(|x| match *x {
            Input::GloveSecured { t, fielder, .. } => Some((t, fielder)),
            _ => None,
        });
        let (Some(t_c), Some((take, id))) = (contact, taken) else {
            continue;
        };
        // Down first, or off a wall: no catch in the air.
        if f.iter().any(|x| {
            matches!(*x, Input::BallTouched { t, what } if t < take && !matches!(what, Touch::Fielder { .. }))
        }) {
            continue;
        }
        let Some(track) = viz.actors.iter().find(|a| a.0 == id).map(|a| &a.1) else {
            continue;
        };
        let i = viz.batted.partition_point(|b| b[0] < take - 1e-9);
        let (Some(a), Some(b)) = (
            i.checked_sub(1).and_then(|k| viz.batted.get(k)),
            viz.batted.get(i),
        ) else {
            continue;
        };
        let apex = viz.batted[..i].iter().map(|b| b[3]).fold(0.0, f64::max);
        let level = |v: Vec3| Vec3::new(v.x, v.y, 0.0);
        let end = level(at(track, take));
        const DT: f64 = 0.05;
        let n = ((take - t_c) / DT) as usize;
        let spots: Vec<Vec3> = (0..=n)
            .map(|k| level(at(track, take - DT * (n - k) as f64)))
            .collect();
        let dist = (end - spots[0]).norm();
        let wait = DT
            * spots
                .iter()
                .rev()
                .take_while(|p| (**p - end).norm() < 1.0)
                .count() as f64;
        let away = spots
            .iter()
            .map(|p| (*p - end).norm() - dist)
            .fold(0.0, f64::max);
        let (mut path, mut turn, mut stops, mut moved) = (0.0, 0.0, 0, false);
        let mut way: Option<Vec3> = None;
        for w in spots.windows(2) {
            let step = w[1] - w[0];
            path += step.norm();
            let speed = step.norm() / DT;
            if speed >= 0.7 {
                let u = step.normalized();
                if let Some(p) = way {
                    turn += p.dot(u).clamp(-1.0, 1.0).acos().to_degrees();
                }
                (way, moved) = (Some(u), true);
            } else if speed < 0.3 && moved && (w[1] - end).norm() > 1.5 {
                (stops, moved) = (stops + 1, false);
            }
        }
        // Which way his first half metre took him.
        let first = spots
            .iter()
            .find(|p| (**p - spots[0]).norm() >= 0.5)
            .map_or(f64::NAN, |p| {
                let (went, right) = ((*p - spots[0]).normalized(), (end - spots[0]).normalized());
                went.dot(right).clamp(-1.0, 1.0).acos().to_degrees()
            });
        let on = viz.delivery.runners.iter().filter(|r| r.is_some()).count();
        let v = (at(track, take) - at(track, take - 0.02)) * 50.0;
        rows.push(format!(
            "{seed},{},{},{:.2},{apex:.1},{:.2},{:.2},{:.2},{:.1},{wait:.2},{dist:.1},{path:.1},{turn:.0},{away:.2},{stops},{first:.0},{on}",
            viz.play, id & 0x7F, take - t_c, b[3], (b[1] - end.x).hypot(b[2] - end.y),
            v.norm(), (a[3] - b[3]) / (b[0] - a[0]).max(1e-9),
        ));
    }
}

fn main() {
    let a: Vec<u64> = std::env::args()
        .skip(1)
        .filter_map(|s| s.parse().ok())
        .collect();
    let games = a.first().copied().unwrap_or(100);
    let first = a.get(1).copied().unwrap_or(0);
    let workers: Vec<_> = (0..4)
        .map(|w| {
            std::thread::spawn(move || {
                let mut rows = Vec::new();
                for seed in (first..first + games).filter(|s| s % 4 == w) {
                    game(seed, &mut rows);
                }
                rows
            })
        })
        .collect();
    println!("seed,play,pos,hang,apex,z,out,speed,fall,wait,dist,path,turn,away,stops,first,on");
    for w in workers {
        for r in w.join().expect("a worker") {
            println!("{r}");
        }
    }
}
