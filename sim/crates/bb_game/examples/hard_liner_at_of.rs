//! Diagnostic (hard liners at an outfielder, 2026-12-05): fair balls launched 15–35° at
//! 85–105 mph that come down in the park (not on a wall) within 15 m of the nearest
//! outfielder's starting spot, split as `analysis/statcast/of_catch_near_fielder.py` splits
//! them (level ±3 m / behind / in front; within 6 m to his side or 6–15 m). For each ball
//! level with him and within 6 m to his side, one line: speed, launch, caught, and what the
//! nearest man did (his read's landing error along home → landing at 2, 1, 0.5 s before it
//! lands and the same read with no draws, how close his body came to the ball below 2.4 m and
//! the ball's height there, his speed and distance from the landing point when it lands,
//! whether he dove). `-- [first seed] [games]`.
use bb_game::live::read_prediction_k;
use bb_game::live::read_trace::{self, Rec};
use bb_math::Vec3;
use bb_rules::{Event, Input};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let first: u64 = a.first().and_then(|s| s.parse().ok()).unwrap_or(0);
    let games: u64 = a.get(1).and_then(|s| s.parse().ok()).unwrap_or(300);
    let fattrs: [bb_game::play::FielderAttrs; 9] = core::array::from_fn(bb_game::play::FielderAttrs::average);
    let field = bb_physics::ground::Field::default();
    let mu = bb_game::pa::Matchup::average();
    let of = fattrs[7];
    read_trace::ON.with(|x| x.set(true));
    let mut cells: std::collections::BTreeMap<(&str, &str, &str), [u32; 2]> = Default::default();
    for seed in first..first + games {
        let mut g = bb_game::game::Game::new(seed, false).with_fielders(fattrs);
        loop {
            read_trace::take();
            let Some(step) = g.step_pitch() else { break };
            let recs = read_trace::take();
            let (Some((ev, la, _)), Some(path)) = (step.record.batted, &step.batted) else { continue };
            let (ev_mph, la) = (ev / 0.44704, la.to_degrees());
            if !(15.0..35.0).contains(&la) || !(85.0..105.0).contains(&ev_mph) {
                continue;
            }
            if !step.rules_events.iter().any(|e| matches!(e, Event::FairFoulDecided { fair: true })) {
                continue;
            }
            let Some((t_land, lx, ly)) = path.first_bounce() else { continue };
            if path.walls.first().is_some_and(|w| w.0 < t_land) {
                continue;
            }
            let land = Vec3::new(lx, ly, 0.0);
            let dist = land.norm();
            if !(60.0..125.0).contains(&dist) || lx.atan2(ly).abs() > 45f64.to_radians() {
                continue;
            }
            let starts: Vec<&Rec> = (6..9).filter_map(|i| recs.iter().find(|r| r.i == i)).collect();
            if starts.len() < 3 {
                continue;
            }
            let resp = starts.iter().min_by(|x, y| (x.pos - land).norm().total_cmp(&(y.pos - land).norm())).unwrap();
            let o = Vec3::new(resp.pos.x, resp.pos.y, 0.0);
            let u = o.normalized();
            let dep = land.dot(u) - o.norm();
            let lat = (land.x * -u.y + land.y * u.x).abs();
            if m_hypot(dep, lat) > 15.0 {
                continue;
            }
            let caught = step.rules_events.iter().any(|e| matches!(e, Event::Catch { .. }));
            let k = (
                if dep > 3.0 { "behind" } else if dep < -3.0 { "front" } else { "level" },
                if lat > 6.0 { "side>6" } else { "side<6" },
                if ev_mph >= 95.0 { "95-105" } else { "85-95" },
            );
            let c = cells.entry(k).or_default();
            c[0] += 1;
            c[1] += caught as u32;

            let Some(t_c) = step.facts.iter().find_map(|f| if let Input::BatContact { t } = f { Some(*t) } else { None }) else { continue };
            let Some(bb_physics::ground::Segment::Flight { tr, .. }) = path.segments.first() else { continue };
            let contact = tr.first().s.r;
            let i = resp.i;
            let mine: Vec<&Rec> = recs.iter().filter(|r| r.i == i && r.t <= t_land + 1e-9).collect();
            let out = land.normalized();
            let at = |dt: f64| mine.iter().min_by(|x, y| (x.t - (t_land - dt)).abs().total_cmp(&(y.t - (t_land - dt)).abs())).copied();
            let mut errs = String::new();
            for dt in [2.0, 1.0, 0.5] {
                let r = at(dt);
                let e = r.and_then(|r| r.land).map(|(_, x, y)| (Vec3::new(x, y, 0.0) - land).dot(out));
                let z = r.and_then(|rr| {
                    let t = t_land - dt;
                    let view = (t - t_c - of.reaction).max(0.0);
                    let p0 = read_prediction_k(&mu.env, &field, path.at(t), t, rr.pos, of.read_sigma0, of.read_vel_frac, of.tau_read, view, [0.0; 4], Some((t - t_c, contact)));
                    p0.first_bounce().map(|(_, x, y)| (Vec3::new(x, y, 0.0) - land).dot(out))
                });
                errs += &format!(" {:+5.1}/{:+5.1}", e.unwrap_or(f64::NAN), z.unwrap_or(f64::NAN));
            }
            let (mut closest, mut zc, mut tcl) = (f64::INFINITY, f64::NAN, f64::NAN);
            for r in &mine {
                let (b, _) = path.at(r.t);
                if b.z <= 2.4 && r.t > t_c + 0.5 {
                    let d = Vec3::new(b.x - r.pos.x, b.y - r.pos.y, 0.0).norm();
                    if d < closest {
                        (closest, zc, tcl) = (d, b.z, t_land - r.t);
                    }
                }
            }
            // Where the ball passed him (closest level distance, any height) after the first
            // half second, and the ball's height there.
            let (mut pass, mut zp) = (f64::INFINITY, f64::NAN);
            for r in &mine {
                let (b, _) = path.at(r.t);
                if r.t > t_c + 0.5 {
                    let d = Vec3::new(b.x - r.pos.x, b.y - r.pos.y, 0.0).norm();
                    if d < pass {
                        (pass, zp) = (d, b.z);
                    }
                }
            }
            let last = mine.last().unwrap();
            let gap_along = (Vec3::new(last.pos.x, last.pos.y, 0.0) - land).dot(out);
            let dove = mine.iter().any(|r| r.dove);
            let other = step.rules_events.iter().find_map(|e| if let Event::Catch { fielder } = e { Some(format!("{fielder:?}")) } else { None }).unwrap_or_default();
            println!(
                "{} seed {seed:4} play {:3} F{} ev {ev_mph:5.1} la {la:4.1} hang {:.2} dep {dep:+4.1} lat {lat:4.1} {} | err(read/nodraw) 2/1/.5 s{errs} | closest {closest:4.2} at z {zc:4.2} {tcl:.2}s before land | pass {pass:4.2} at z {zp:4.2} | at land: along {gap_along:+5.1} v {:4.1} role {} dove {dove} {other}",
                k.0,
                step.play,
                i + 1,
                t_land - t_c,
                if caught { "CAUGHT" } else { "missed" },
                last.vel.norm(),
                last.role
            );
        }
    }
    for (k, v) in &cells {
        println!("{:7} {:7} {:7}: caught {:3} of {:3} = {:.2}", k.0, k.1, k.2, v[1], v[0], v[1] as f64 / v[0].max(1) as f64);
    }
}

fn m_hypot(a: f64, b: f64) -> f64 {
    (a * a + b * b).sqrt()
}
