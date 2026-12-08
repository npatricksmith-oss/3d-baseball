//! Diagnostic (the race home on doubles, Q121, 2026-12-07): one CSV row per scorer's double
//! with a runner on first (first base only), the times from contact of the parts of the race:
//! first ground or wall touch, first secure (and how far from home), its release, the second
//! secure and release (a relay), the ball's arrival at the catcher, and the runner from first
//! at second, third and home; where he ended. `-- [games] [first seed] [bases of the hit, default 2]`; four threads.
use bb_game::{game::Game, play::FielderAttrs};
use bb_rules::{Event, Input, Touch};
use bb_stats::scorer::Outcome;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let n: u64 = a.get(1).map_or(300, |x| x.parse().unwrap());
    let first: u64 = a.get(2).map_or(0, |x| x.parse().unwrap());
    let bases_hit: u8 = a.get(3).map_or(2, |x| x.parse().unwrap());
    let rows: Vec<String> = std::thread::scope(|s| {
        let hs: Vec<_> = (0..4u64).map(|k| s.spawn(move || {
            let mut out = Vec::new();
            for seed in (first..first + n).filter(|x| x % 4 == k) {
                let mut g = Game::new(seed, true).with_fielders(core::array::from_fn(FielderAttrs::average));
                loop {
                    let (bases, outs) = (g.st.bases, g.st.outs);
                    let Some(st) = g.step_pitch() else { break };
                    let Some(r1) = bases[0] else { continue };
                    if bases[1].is_some() || bases[2].is_some() { continue; }
                    let Some(r) = st.scorer_ruling else { continue };
                    if r.outcome != Outcome::Hit(bases_hit) { continue; }
                    let Some((ev, la, spray)) = st.record.batted else { continue };
                    let f = &st.facts;
                    let t_c = f.iter().find_map(|x| match *x { Input::BatContact { t } => Some(t), _ => None }).unwrap_or(0.0);
                    let rel = |t: f64| t - t_c;
                    let down = f.iter().find_map(|x| match *x { Input::BallTouched { t, what: Touch::Ground { .. } | Touch::Wall { .. } } => Some(rel(t)), _ => None }).unwrap_or(f64::NAN);
                    let secs: Vec<(f64, f64, f64)> = f.iter().filter_map(|x| match *x { Input::GloveSecured { t, x, y, .. } => Some((rel(t), x, y)), _ => None }).collect();
                    let rels: Vec<f64> = f.iter().filter_map(|x| match *x { Input::BallReleasedFromGlove { t, .. } => Some(rel(t)), _ => None }).collect();
                    let home_ball = secs.iter().find(|s| s.1.hypot(s.2) < 3.0).map_or(f64::NAN, |s| s.0);
                    let touch = |b: u8| f.iter().find_map(|x| match *x { Input::BaseTouched { t, agent, base, .. } if agent == r1 && base == b => Some(rel(t)), _ => None }).unwrap_or(f64::NAN);
                    let mut end = -1;
                    for e in &st.rules_events {
                        match *e {
                            Event::RunScored { runner } if runner == r1 => end = 4,
                            Event::RunnerAdvanced { runner, to, .. } if runner == r1 => end = end.max(to as i32),
                            Event::RunnerOut { runner, .. } if runner == r1 => end = 0,
                            _ => {}
                        }
                    }
                    let g = |v: &[f64], i: usize| v.get(i).copied().unwrap_or(f64::NAN);
                    let s0 = secs.first().copied().unwrap_or((f64::NAN, f64::NAN, f64::NAN));
                    let s1 = secs.get(1).map_or(f64::NAN, |s| s.0);
                    out.push(format!("{seed},{},{outs},{ev:.1},{:.1},{:.1},{down:.2},{:.2},{:.1},{:.2},{s1:.2},{:.2},{home_ball:.2},{:.2},{:.2},{:.2},{end}",
                        st.play, la.to_degrees(), spray.to_degrees(), s0.0, s0.1.hypot(s0.2), g(&rels, 0), g(&rels, 1), touch(2), touch(3), touch(4)));
                }
            }
            out
        })).collect();
        hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    println!("seed,play,outs,ev,la,spray,down,sec1,sec1_m,rel1,sec2,rel2,ball_home,r1_2b,r1_3b,r1_home,r1_end");
    for r in rows { println!("{r}"); }
}
