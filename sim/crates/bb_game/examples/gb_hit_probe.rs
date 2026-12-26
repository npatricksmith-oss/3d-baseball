//! Every ground ball in a run of games, one line each, to be set beside the Savant ground-ball
//! files by `analysis/statcast/gb_hits_by_part.py` (docs/calibration/2026-12-23-ground-ball-hits.md).
//! `-- [first seed] [games]`. Average fielders, launch under 10°, fair. The environment variables
//! TAU, SPEED and REACT give the four infielders another start, top speed or reaction, for trials.
use bb_game::live::read_trace;
use bb_rules::{Event, Input, PaResult};

fn main() {
    let a: Vec<u64> = std::env::args()
        .skip(1)
        .map(|s| s.parse().expect("a number"))
        .collect();
    let (first, games) = (
        a.first().copied().unwrap_or(0),
        a.get(1).copied().unwrap_or(100),
    );
    let env = |k: &str| std::env::var(k).ok().and_then(|v| v.parse::<f64>().ok());
    let man = |pos: usize| {
        let mut f = bb_game::play::FielderAttrs::average(pos);
        if (2..=5).contains(&pos) {
            f.tau_a = env("TAU").unwrap_or(f.tau_a);
            f.speed = env("SPEED").unwrap_or(f.speed);
            f.reaction = env("REACT").unwrap_or(f.reaction);
        }
        f
    };
    println!(
        "seed,play,ev,la,spray,side,outs,bases,result,outs_made,first_pos,t_touch,x,y,r_glove,dive,t_through,t_release,to_x,to_y,t_first,hurry,v_take,h_take,miss_pos,miss_d,need_pos,need_m,need_t,went_m,sx,sy"
    );
    for seed in first..first + games {
        let mut g = bb_game::game::Game::new(seed, true).with_fielders(core::array::from_fn(man));
        read_trace::ON.with(|x| x.set(true));
        loop {
            read_trace::take();
            read_trace::take_caps();
            let Some(step) = g.step_pitch() else { break };
            let caps = read_trace::take_caps();
            let (Some(path), Some((ev, la, spray))) = (&step.batted, step.record.batted) else {
                continue;
            };
            let batter = step.rules_events.iter().find_map(|e| match e {
                Event::PlateAppearanceEnded {
                    batter,
                    result: PaResult::BattedBall,
                } => Some(*batter),
                _ => None,
            });
            let (Some(batter), Some(ruling)) = (batter, step.scorer_ruling.as_ref()) else {
                continue;
            };
            if la.to_degrees() >= 10.0 {
                continue;
            }
            use bb_stats::scorer::Outcome as O;
            let outs_made = step
                .rules_events
                .iter()
                .filter(|e| matches!(e, Event::RunnerOut { .. }))
                .count();
            let result = match ruling.outcome {
                O::Hit(b) => format!("hit{b:?}"),
                ref o => format!("{o:?}")
                    .split(['(', ' ', '{'])
                    .next()
                    .unwrap()
                    .to_string(),
            };
            let t0 = path.t_start();
            let side = step
                .viz
                .standing
                .iter()
                .find(|(id, _)| *id == batter)
                .map_or('?', |(_, p)| if p.x < 0.0 { 'R' } else { 'L' });
            let bases: u8 = step
                .viz
                .delivery
                .runners
                .iter()
                .enumerate()
                .map(|(k, r)| (r.is_some() as u8) << k)
                .sum();
            let secured = step.viz.secured.iter().find(|s| s.0 >= t0);
            let cap = secured.and_then(|s| {
                caps.iter()
                    .rfind(|c| !c.thrown && c.i as u16 + 1 == s.1 & 0x7F && (c.t - s.0).abs() < 0.3)
            });
            let miss = caps
                .iter()
                .find(|c| !c.thrown && secured.is_none_or(|s| c.t < s.0 - 0.02) && c.i < 6);
            let at = |id: u16, t: f64| {
                let tr = &step.viz.actors.iter().find(|(i, _)| *i == id)?.1;
                let k = tr.partition_point(|s| s.0 <= t).clamp(1, tr.len() - 1);
                let (a, b) = (tr[k - 1], tr[k]);
                Some((
                    a.1.lerp(b.1, ((t - a.0) / (b.0 - a.0)).clamp(0.0, 1.0)),
                    (b.1 - a.1) * (1.0 / (b.0 - a.0)),
                ))
            };
            let n = f64::NAN;
            let (pos, tt, x, y, r, dive, v, h) = match secured {
                Some(&(t, id)) => {
                    let p = path.at(t.min(path.t_end())).0;
                    let (r, v) = at(id, t).map_or((n, n), |(q, v)| {
                        ((q.x - p.x).hypot(q.y - p.y), v.x.hypot(v.y))
                    });
                    (
                        id & 0x7F,
                        t - t0,
                        p.x,
                        p.y,
                        r,
                        cap.is_some_and(|c| c.diving) as u8,
                        v,
                        p.z,
                    )
                }
                None => (0, n, n, n, n, 0, n, n),
            };
            // When the ball gets 45 m from home, had nobody stopped it.
            let mut t = t0;
            while t < path.t_end() && path.at(t).0.x.hypot(path.at(t).0.y) < 45.0 {
                t += 0.02;
            }
            // The infielder with the best chance and how far off the ball's path is from where he
            // stood: Savant's intercept distance, for the balls nobody fielded too.
            let spots: Vec<(u16, bb_math::Vec3)> = step
                .viz
                .standing
                .iter()
                .filter(|s| s.0 & 0x80 != 0 && (3..=6).contains(&(s.0 & 0x7F)))
                .map(|s| (s.0 & 0x7F, s.1))
                .collect();
            let mut need = (0u16, n, n, f64::NEG_INFINITY);
            let mut u = t0;
            while u < path.t_end().min(t0 + 6.0) {
                let p = path.at(u).0;
                if p.z <= 2.4 && p.x.hypot(p.y) <= 55.0 {
                    for &(id, q) in &spots {
                        let d = (p.x - q.x).hypot(p.y - q.y);
                        let left = u - t0 - bb_game::play::run_time(d, 7.9, 0.7);
                        if left > need.3 {
                            need = (id, d, u - t0, left);
                        }
                    }
                }
                u += 0.02;
            }
            // Where the man who fielded it stood, and how far he went.
            let (sx, sy) = spots
                .iter()
                .find(|s| s.0 == pos)
                .map_or((n, n), |s| (s.1.x, s.1.y));
            let went = (x - sx).hypot(y - sy);
            let rel = step
                .viz
                .released
                .iter()
                .position(|r| secured.is_some_and(|s| r.0 > s.0 && r.1 == s.1));
            let (trel, hurry, to) = match rel {
                Some(k) => {
                    let next = step
                        .viz
                        .secured
                        .iter()
                        .find(|s| s.0 > step.viz.released[k].0);
                    let q = next
                        .and_then(|s| at(s.1, s.0))
                        .map_or((n, n), |q| (q.0.x, q.0.y));
                    (step.viz.released[k].0 - t0, step.viz.hurry[k].0, q)
                }
                None => (n, n, (n, n)),
            };
            let t_first = step.facts.iter().find_map(|f| match f {
                Input::BaseTouched {
                    agent, base: 1, t, ..
                } if *agent == batter => Some(*t - t0),
                _ => None,
            });
            let (mp, md) = miss.map_or((0, n), |c| (c.i + 1, c.d));
            println!(
                "{seed},{},{:.1},{:.1},{:.1},{side},{},{bases},{result},{outs_made},{pos},{tt:.3},{x:.2},{y:.2},{r:.2},{dive},{:.3},{trel:.3},{:.1},{:.1},{:.3},{hurry:.2},{v:.2},{h:.2},{mp},{md:.3},{},{:.2},{:.3},{went:.2},{sx:.2},{sy:.2}",
                step.play,
                ev / 0.44704,
                la.to_degrees(),
                spray.to_degrees(),
                step.outs_before,
                t - t0,
                to.0,
                to.1,
                t_first.unwrap_or(n),
                need.0,
                need.1,
                need.2
            );
        }
    }
}
