//! Diagnostic (#147): how honest an infielder's running estimate of a batted ball is while the
//! ball is still on its first flight (agent-models §5.1). `-- <first seed> <games>`.
//! For liners and ground balls, by the time since contact and by how long the ball is in the air
//! before it first comes down: his error along his level line of sight, across it and up, of the
//! position and of the velocity: RMS, his own σ (RMS), mean and median of error²/σ².
use bb_game::live::read_trace;
use bb_math::Vec3;
use bb_physics::ground::Segment;
use std::collections::BTreeMap;

type Table = BTreeMap<String, [Vec<(f64, f64)>; 6]>;

fn game(seed: u64, out: &mut Table) {
    read_trace::ON.with(|x| x.set(true));
    let mut g = bb_game::game::Game::new(seed, false);
    loop {
        read_trace::take();
        let Some(step) = g.step_pitch() else { break };
        let Some(path) = step.batted.as_ref() else {
            continue;
        };
        let Some((tb, _, _)) = path.first_bounce() else {
            continue;
        };
        // The path and the trace run on the pitch's clock.
        let Some(Segment::Flight { tr, .. }) = path.segments.first() else {
            continue;
        };
        let contact = tr.first().t;
        let la = step.record.batted.map_or(0.0, |b| b.1.to_degrees());
        let kind = if la < 10.0 {
            "GB"
        } else if la < 25.0 {
            "LD"
        } else {
            "FB"
        };
        let air = match tb - contact {
            x if x < 0.25 => "0.0-0.25 s",
            x if x < 0.4 => "0.25-0.4 s",
            x if x < 0.6 => "0.4-0.6 s",
            x if x < 1.0 => "0.6-1.0 s",
            x if x < 2.0 => "1.0-2.0 s",
            _ => "over 2 s",
        };
        // His last record of the flight, and the first at each age.
        let mut last: BTreeMap<usize, read_trace::Rec> = BTreeMap::new();
        let mut rows: Vec<(String, read_trace::Rec)> = Vec::new();
        let mut done = std::collections::BTreeSet::new();
        for r in read_trace::take() {
            if r.phase != 1 || r.t > tb || r.est.is_none() {
                continue;
            }
            for (k, at) in [0.17, 0.25, 0.35, 0.5, 0.75, 1.0, 1.5, 2.0]
                .into_iter()
                .enumerate()
            {
                let age = r.t - contact;
                if age >= at && age < at + 0.03 && done.insert((r.i, k)) {
                    rows.push((format!("{kind} at {at:.2}"), r.clone()));
                }
            }
            last.insert(r.i, r);
        }
        for r in last.into_values() {
            rows.push((format!("{kind} last, {air}"), r));
        }
        for (what, r) in rows {
            let who = match r.i {
                0 => "P",
                1 => "C",
                2..=5 => "IF",
                _ => "OF",
            };
            let l = Vec3::new(r.ball.x - r.pos.x, r.ball.y - r.pos.y, 0.0).normalized();
            let ax = [l, Vec3::new(-l.y, l.x, 0.0), Vec3::new(0.0, 0.0, 1.0)];
            let (e, ev) = (r.est.unwrap() - r.ball, r.est_v - r.ball_v);
            let mut names = vec![format!("{who} {what}")];
            if r.i == 5 {
                names.push(format!("SS {what}"));
            }
            for name in names {
                let a = out.entry(name).or_default();
                for j in 0..3 {
                    a[j].push((e.dot(ax[j]), r.sd[j]));
                    a[3 + j].push((ev.dot(ax[j]), r.sd[3 + j]));
                }
            }
        }
    }
}

fn main() {
    let a: Vec<u64> = std::env::args()
        .skip(1)
        .map(|x| x.parse().unwrap())
        .collect();
    let (first, n) = (a[0], a[1]);
    let outs: Vec<Table> = std::thread::scope(|s| {
        let hs: Vec<_> = (0..4)
            .map(|k| {
                s.spawn(move || {
                    let mut o = Table::default();
                    for seed in (first + k..first + n).step_by(4) {
                        game(seed, &mut o);
                    }
                    o
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let mut all = Table::default();
    for (k, v) in outs.into_iter().flatten() {
        let e = all.entry(k).or_default();
        for (j, x) in v.into_iter().enumerate() {
            e[j].extend(x);
        }
    }
    println!(
        "mean error / RMS error / RMS σ / mean e²/σ² / median e²/σ² (0.45 when honest): position along, across, up | velocity along, across, up"
    );
    for (k, v) in &all {
        print!("{k:24} n {:5}", v[0].len());
        for x in v {
            let n = x.len() as f64;
            let rms = |f: fn(&(f64, f64)) -> f64| (x.iter().map(f).sum::<f64>() / n).sqrt();
            let mut z: Vec<f64> = x
                .iter()
                .filter(|p| p.1 > 1e-6)
                .map(|p| (p.0 / p.1).powi(2))
                .collect();
            z.sort_by(f64::total_cmp);
            print!(
                " | {:5.2} {:4.2} {:4.2} {:4.2} {:4.2}",
                x.iter().map(|p| p.0).sum::<f64>() / n,
                rms(|p| p.0 * p.0),
                rms(|p| p.1 * p.1),
                z.iter().sum::<f64>() / z.len().max(1) as f64,
                z.get(z.len() / 2).copied().unwrap_or(f64::NAN)
            );
        }
        println!();
    }
}
