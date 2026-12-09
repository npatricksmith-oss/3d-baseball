//! Diagnostic (runner from first on doubles, 2026-12-09): for each double with only a runner on
//! first, the runner's own trace: when his goal became third and home, where he was then, his
//! speed through second and third, and the race at home. `-- [games] [first seed] [bases of the hit, default 2]`; four threads.
use bb_game::{game::Game, live::runner_trace, play::FielderAttrs};
use bb_rules::{Event, Input, Touch};
use bb_stats::scorer::Outcome;
const L: f64 = 27.432;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let n: u64 = a.get(1).map_or(300, |x| x.parse().unwrap());
    let first: u64 = a.get(2).map_or(0, |x| x.parse().unwrap());
    let hit: u8 = a.get(3).map_or(2, |x| x.parse().unwrap());
    let rows: Vec<String> = std::thread::scope(|s| {
        let hs: Vec<_> = (0..4u64).map(|k| s.spawn(move || {
            let mut out = Vec::new();
            for seed in (first..first + n).filter(|x| x % 4 == k) {
                let mut g = Game::new(seed, true).with_fielders(core::array::from_fn(FielderAttrs::average));
                loop {
                    let (bases, outs) = (g.st.bases, g.st.outs);
                    let (st, ticks) = runner_trace::capture(|| g.step_pitch());
                    let Some(st) = st else { break };
                    let Some(r1) = bases[0] else { continue };
                    if bases[1].is_some() || bases[2].is_some() { continue; }
                    let Some(r) = st.scorer_ruling else { continue };
                    if r.outcome != Outcome::Hit(hit) { continue; }
                    let Some((ev, la, spray)) = st.record.batted else { continue };
                    let f = &st.facts;
                    let t_c = f.iter().find_map(|x| match *x { Input::BatContact { t } => Some(t), _ => None }).unwrap_or(0.0);
                    let down = f.iter().find_map(|x| match *x { Input::BallTouched { t, what: Touch::Ground { .. } | Touch::Wall { .. } } => Some(t - t_c), _ => None }).unwrap_or(f64::NAN);
                    let secs: Vec<(f64, f64)> = f.iter().filter_map(|x| match *x { Input::GloveSecured { t, x, y, .. } => Some((t - t_c, x.hypot(y))), _ => None }).collect();
                    let tk: Vec<_> = ticks.iter().filter(|t| t.runner == r1).collect();
                    if tk.is_empty() { continue; }
                    let t0 = t_c;
                    let first_goal = |gl: u8| tk.iter().find(|t| t.goal >= gl).map_or((f64::NAN, f64::NAN), |t| (t.t - t0, t.s / L));
                    let cross = |b: f64| { let bs = b * L; tk.windows(2).find(|w| w[0].s < bs && w[1].s >= bs).map_or((f64::NAN, f64::NAN), |w| (w[1].t - t0, w[1].signed_mps)) };
                    let (g3t, g3s) = first_goal(3);
                    let (g4t, g4s) = first_goal(4);
                    let (c2t, c2v) = cross(2.0);
                    let (c3t, c3v) = cross(3.0);
                    let (c4t, _) = cross(4.0);
                    let vmax = tk.iter().map(|t| t.signed_mps).fold(0.0, f64::max);
                    // s at 4.0 s after contact
                    let s_at = |tt: f64| tk.iter().find(|t| t.t - t0 >= tt).map_or(f64::NAN, |t| t.s / L);
                    let mut end = -1;
                    let mut out_base = -1;
                    for e in &st.rules_events {
                        match *e {
                            Event::RunScored { runner } if runner == r1 => end = 4,
                            Event::RunnerAdvanced { runner, to, .. } if runner == r1 => end = end.max(to as i32),
                            Event::RunnerOut { runner, base, .. } if runner == r1 => { end = 0; out_base = base as i32; }
                            _ => {}
                        }
                    }
                    let ball3 = f.iter().find_map(|x| match *x { Input::GloveSecured { t, x, y, .. } if (x - bb_game::play::base_pos(3).x).hypot(y - bb_game::play::base_pos(3).y) < 3.0 => Some(t - t_c), _ => None }).unwrap_or(f64::NAN);
                    let air = tk.iter().filter(|t| t.cause == runner_trace::Cause::Air).last().map_or((0.0, f64::NAN), |t| (t.t - t0, t.s / L));
                    let s0 = secs.first().copied().unwrap_or((f64::NAN, f64::NAN));
                    out.push(format!("{seed},{},{outs},{ev:.1},{:.1},{down:.2},{:.2},{:.1},{g3t:.2},{g3s:.2},{g4t:.2},{g4s:.2},{c2t:.2},{c2v:.2},{c3t:.2},{c3v:.2},{c4t:.2},{vmax:.2},{:.2},{:.2},{end},{out_base},{ball3:.2},{r1},{:.2},{:.2},{spray:.1}",
                        st.play, la.to_degrees(), s0.0, s0.1, s_at(2.0), s_at(4.0), air.0, air.1));
                }
            }
            out
        })).collect();
        hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    println!("seed,play,outs,ev,la,down,sec1,sec1_m,g3t,g3s,g4t,g4s,c2t,c2v,c3t,c3v,c4t,vmax,s2,s4,end,out_base,ball3,r1,air_t,air_s,spray");
    for r in rows { println!("{r}"); }
}
