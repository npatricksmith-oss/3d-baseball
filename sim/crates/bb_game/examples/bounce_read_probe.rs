//! Diagnostic (#143): a fielder's running estimate of a batted ball across its bounces
//! (agent-models §5.1). `-- <first seed> <games>`. Two tables:
//! - what he believes of a bounce against what the ball does: its spin coming in about the two
//!   level axes (rpm; along its way, across it), and its speed going out;
//! - how honest he is: his error along, across and up his line of sight, position and velocity,
//!   RMS, his own σ (RMS), and the mean of error²/σ², from just before the first bounce on.
use bb_game::live::read_trace;
use bb_math::Vec3;
use std::collections::BTreeMap;

#[derive(Default)]
struct Out {
    /// key -> per axis (error, σ)
    honest: BTreeMap<String, [Vec<(f64, f64)>; 6]>,
    touch: BTreeMap<String, Vec<[f64; 4]>>,
    spin_out: BTreeMap<String, Vec<[f64; 3]>>,
    slow: BTreeMap<String, Vec<f64>>,
    wall: Vec<(f64, f64, u8, f64)>,
    let_go: [u32; 2],
}

fn game(seed: u64, out: &mut Out) {
    read_trace::ON.with(|x| x.set(true));
    let field = bb_physics::ground::Field::default();
    let mut g = bb_game::game::Game::new(seed, false);
    loop {
        read_trace::take();
        read_trace::take_touches();
        let Some(step) = g.step_pitch() else { break };
        let Some(path) = step.batted.as_ref() else {
            continue;
        };
        let Some((tb, _, _)) = path.first_bounce() else {
            continue;
        };
        let la = step.record.batted.map_or(0.0, |b| b.1.to_degrees());
        let kind = if la < 10.0 {
            "GB"
        } else if la < 25.0 {
            "LD"
        } else {
            "FB"
        };
        for t in read_trace::take_touches() {
            // One row a man and bounce; the ball's own spin is the same for all.
            let [v, w, vo, wo] = t.truth;
            let [_, wb, vob, wob] = t.belief;
            let h = Vec3::new(v.x, v.y, 0.0).normalized();
            let c = Vec3::new(-h.y, h.x, 0.0);
            let rpm = 30.0 / core::f64::consts::PI;
            let who = if t.i >= 6 { "OF" } else { "IF" };
            out.touch
                .entry(format!(
                    "{who} {kind} {}{}",
                    if t.first { "first" } else { "later" },
                    if t.rolls { " rolls" } else { "" }
                ))
                .or_default()
                .push([
                    (wb - w).dot(h) * rpm,
                    (wb - w).dot(c) * rpm,
                    vo.norm(),
                    (vob - vo).norm(),
                ]);
            if wo.x.is_finite() {
                let (h, e) = (Vec3::new(vo.x, vo.y, 0.0).normalized(), (wob - wo) * rpm);
                let c = Vec3::new(-h.y, h.x, 0.0);
                out.spin_out
                    .entry(format!(
                        "{who} {kind} {}",
                        if t.first { "first" } else { "later" }
                    ))
                    .or_default()
                    .push([e.dot(h), e.dot(c), e.z]);
            }
        }
        roll(path, &field, kind, out);
        let rs = roll_start(path);
        let wall = path.walls.first().map_or(f64::INFINITY, |w| w.0);
        let mut done = std::collections::BTreeSet::new();
        for r in read_trace::take() {
            let Some(est) = r.est else { continue };
            if r.t > wall && r.role == 1 {
                let off = ((est.x - r.ball.x).powi(2) + (est.y - r.ball.y).powi(2)).sqrt();
                out.wall.push((r.t - wall, off, r.phase, r.ball_v.norm()));
            }
            if r.phase == 0 || r.t > wall {
                continue;
            }
            // From the start of the roll on.
            if let Some((t0, slide)) = rs {
                for (k, at) in [0.05, 0.2, 0.4, 0.7, 1.0, 1.5, 2.0, 3.0]
                    .into_iter()
                    .enumerate()
                {
                    if r.phase != 3
                        || r.t < t0 + at
                        || r.t > t0 + at + 0.03
                        || !done.insert((r.i, 100 + k))
                    {
                        continue;
                    }
                    let l = Vec3::new(r.ball.x - r.pos.x, r.ball.y - r.pos.y, 0.0).normalized();
                    let ax = [l, Vec3::new(-l.y, l.x, 0.0)];
                    let (e, ev) = (est - r.ball, r.est_v - r.ball_v);
                    let who = if r.i >= 6 { "OF" } else { "IF" };
                    let sl = if slide > 0.1 { "slide" } else { "roll " };
                    let a = out
                        .honest
                        .entry(format!("{who} {sl} {at:3.1}"))
                        .or_default();
                    for j in 0..2 {
                        a[j].push((e.dot(ax[j]), r.sd[j]));
                        a[3 + j].push((ev.dot(ax[j]), r.sd[3 + j]));
                    }
                    let h = r.ball_v.normalized();
                    a[2].push((e.dot(h), 0.0));
                    a[5].push((ev.dot(h), 0.0));
                }
            }
            for (k, at) in [
                (0, -0.5),
                (1, -0.05),
                (2, 0.05),
                (3, 0.5),
                (4, 1.0),
                (5, 2.0),
            ] {
                if r.t < tb + at || r.t > tb + at + 0.03 || !done.insert((r.i, k)) {
                    continue;
                }
                let l = Vec3::new(r.ball.x - r.pos.x, r.ball.y - r.pos.y, 0.0).normalized();
                let ax = [l, Vec3::new(-l.y, l.x, 0.0), Vec3::new(0.0, 0.0, 1.0)];
                let (e, ev) = (est - r.ball, r.est_v - r.ball_v);
                let who = if r.i >= 6 { "OF" } else { "IF" };
                for name in [
                    format!("{who} all {k} {at:+.2}"),
                    format!("{who} {kind} {k} {at:+.2}"),
                ] {
                    let a = out.honest.entry(name).or_default();
                    for j in 0..3 {
                        a[j].push((e.dot(ax[j]), r.sd[j]));
                        a[3 + j].push((ev.dot(ax[j]), r.sd[3 + j]));
                    }
                }
            }
        }
    }
}

/// When the ball starts to roll for good before any wall, and how long it slides first.
fn roll_start(path: &bb_physics::ground::BallPath) -> Option<(f64, f64)> {
    use bb_physics::ground::Segment;
    let k = path
        .segments
        .iter()
        .position(|s| matches!(s, Segment::Roll { .. }))?;
    let Segment::Roll {
        t0, decel, t_stop, ..
    } = path.segments[k]
    else {
        return None;
    };
    if path.walls.first().is_some_and(|w| w.0 < t0) {
        return None;
    }
    Some((t0, if decel > 3.0 { t_stop - t0 } else { 0.0 }))
}

/// How much more the ball slows than a pure roll does, by time since it began to roll.
fn roll(
    path: &bb_physics::ground::BallPath,
    field: &bb_physics::ground::Field,
    kind: &str,
    out: &mut Out,
) {
    let Some((t0, _)) = roll_start(path) else {
        return;
    };
    let air = bb_physics::ground::roll_air(&bb_physics::FlightEnv::default_env());
    let end = path.walls.first().map_or(f64::INFINITY, |w| w.0);
    for at in [0.02, 0.1, 0.2, 0.3, 0.5, 0.7, 1.0, 1.5, 2.0] {
        let t = t0 + at;
        let ((a, va), (_, vb)) = (path.at(t), path.at(t + 0.01));
        if vb.norm() < 0.5 || t > end {
            break;
        }
        let law = field.surface_at(a.x, a.y).mu_r * bb_math::units::G + air * va.norm().powi(2);
        for k in [kind, "all"] {
            out.slow
                .entry(format!("{k} {at:4.2}"))
                .or_default()
                .push((va.norm() - vb.norm()) / 0.01 - law);
        }
    }
}

fn main() {
    let a: Vec<u64> = std::env::args()
        .skip(1)
        .map(|x| x.parse().unwrap())
        .collect();
    let (first, n) = (a[0], a[1]);
    let outs: Vec<Out> = std::thread::scope(|s| {
        let hs: Vec<_> = (0..4)
            .map(|k| {
                s.spawn(move || {
                    let mut o = Out::default();
                    for seed in (first + k..first + n).step_by(4) {
                        game(seed, &mut o);
                    }
                    o.let_go = read_trace::LET_GO.with(|n| n.get());
                    o
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let mut all = Out::default();
    for o in outs {
        for (k, v) in o.honest {
            let e = all.honest.entry(k).or_default();
            for (j, x) in v.into_iter().enumerate() {
                e[j].extend(x);
            }
        }
        for (k, v) in o.touch {
            all.touch.entry(k).or_default().extend(v);
        }
        for (k, v) in o.spin_out {
            all.spin_out.entry(k).or_default().extend(v);
        }
        for (k, v) in o.slow {
            all.slow.entry(k).or_default().extend(v);
        }
        all.wall.extend(o.wall);
        for k in 0..2 {
            all.let_go[k] += o.let_go[k];
        }
    }
    let med = |mut v: Vec<f64>, p: f64| {
        v.sort_by(f64::total_cmp);
        v[((v.len() - 1) as f64 * p) as usize]
    };
    println!(
        "bounce: his spin less the ball's, rpm, about the axis along its way and across it (mean, RMS, robust σ); speed out: median ball, median and p90 miss"
    );
    for (k, v) in &all.touch {
        let st = |j: usize| {
            let n = v.len() as f64;
            let m = v.iter().map(|x| x[j]).sum::<f64>() / n;
            let r = (v.iter().map(|x| x[j] * x[j]).sum::<f64>() / n).sqrt();
            let q = med(v.iter().map(|x| x[j].abs()).collect(), 0.683);
            format!("{m:6.0} {r:6.0} {q:6.0}")
        };
        println!(
            "{k:18} n {:6} | {} | {} | {:5.1} {:5.2} {:5.2}",
            v.len(),
            st(0),
            st(1),
            med(v.iter().map(|x| x[2]).collect(), 0.5),
            med(v.iter().map(|x| x[3]).collect(), 0.5),
            med(v.iter().map(|x| x[3]).collect(), 0.9)
        );
    }
    println!(
        "\nthe spin a bounce leaves it with, his less the ball's, rpm: along its way, across it, vertical (mean, RMS)"
    );
    for (k, v) in &all.spin_out {
        let n = v.len() as f64;
        let st = |j: usize| {
            format!(
                "{:5.0} {:5.0}",
                v.iter().map(|x| x[j]).sum::<f64>() / n,
                (v.iter().map(|x| x[j] * x[j]).sum::<f64>() / n).sqrt()
            )
        };
        println!("{k:18} n {:6} | {} | {} | {}", v.len(), st(0), st(1), st(2));
    }
    println!(
        "\nslowing beyond a pure roll's, m/s², by time since the roll began: mean, RMS, share above 1"
    );
    for (k, v) in &all.slow {
        let n = v.len() as f64;
        println!(
            "{k:10} n {:5} {:5.2} {:5.2} {:4.2}",
            v.len(),
            v.iter().sum::<f64>() / n,
            (v.iter().map(|x| x * x).sum::<f64>() / n).sqrt(),
            v.iter().filter(|x| **x > 1.0).count() as f64 / n
        );
    }
    println!(
        "\nhonesty: RMS error / RMS σ / mean e²/σ² / median e²/σ² (0.45 when honest): along, across, up; then velocity along, across, up"
    );
    for (k, v) in &all.honest {
        print!("{k:16} n {:5}", v[0].len());
        for x in v {
            let n = x.len() as f64;
            let e = (x.iter().map(|p| p.0 * p.0).sum::<f64>() / n).sqrt();
            let s = (x.iter().map(|p| p.1 * p.1).sum::<f64>() / n).sqrt();
            let z: Vec<f64> = x
                .iter()
                .filter(|p| p.1 > 1e-6)
                .map(|p| (p.0 / p.1).powi(2))
                .collect();
            if z.is_empty() {
                print!(
                    " | mean {:5.2} rms {e:4.2}",
                    x.iter().map(|p| p.0).sum::<f64>() / n
                );
                continue;
            }
            print!(
                " | {e:4.2} {s:4.2} {:4.2} {:4.2}",
                z.iter().sum::<f64>() / z.len() as f64,
                med(z, 0.5)
            );
        }
        println!();
    }
    println!(
        "looks his estimate could not explain: {} on hops, {} on rolling balls",
        all.let_go[0], all.let_go[1]
    );
    for (name, lo, hi) in [
        ("ball at rest after a wall", -1.0, 1e-9),
        ("ball moving after a wall", 1e-9, 1e9),
    ] {
        let v: Vec<f64> = all
            .wall
            .iter()
            .filter(|w| w.3 > lo && w.3 <= hi)
            .map(|w| w.1)
            .collect();
        if !v.is_empty() {
            println!(
                "{name}: n {} level miss median {:.2} p90 {:.2} max {:.2}",
                v.len(),
                med(v.clone(), 0.5),
                med(v.clone(), 0.9),
                med(v.clone(), 1.0)
            );
        }
    }
}
