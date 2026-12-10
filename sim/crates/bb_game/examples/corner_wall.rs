//! Diagnostic (2026-12-10, runner from first on corner doubles): one CSV row per scorer's double
//! fielded first 75-110 m from home and 30° or more from centre: the batted ball, where it first
//! landed, whether it touched the wall before the first secure, the secure's time, distance and
//! gap to the fence along its line, and the bases. `-- [games] [first seed]`; four threads.
use bb_game::{game::Game, play::FielderAttrs};
use bb_physics::ground::Field;
use bb_rules::{Input, Touch};
use bb_stats::scorer::Outcome;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let n: u64 = a.get(1).map_or(300, |x| x.parse().unwrap());
    let first: u64 = a.get(2).map_or(0, |x| x.parse().unwrap());
    let rows: Vec<String> = std::thread::scope(|s| {
        let hs: Vec<_> = (0..4u64).map(|k| s.spawn(move || {
            let field = Field::default();
            let mut out = Vec::new();
            for seed in (first..first + n).filter(|x| x % 4 == k) {
                let mut g = Game::new(seed, true).with_fielders(core::array::from_fn(FielderAttrs::average));
                loop {
                    let (bases, outs) = (g.st.bases, g.st.outs);
                    let Some(st) = g.step_pitch() else { break };
                    let Some(r) = st.scorer_ruling else { continue };
                    if r.outcome != Outcome::Hit(2) { continue; }
                    let Some((ev, la, _)) = st.record.batted else { continue };
                    let f = &st.facts;
                    let t_c = f.iter().find_map(|x| match *x { Input::BatContact { t } => Some(t), _ => None }).unwrap_or(0.0);
                    let Some((ts, x, y)) = f.iter().find_map(|x| match *x { Input::GloveSecured { t, x, y, .. } => Some((t, x, y)), _ => None }) else { continue };
                    let d = x.hypot(y);
                    let th = bb_math::m::atan2(x, y);
                    if !(75.0..110.0).contains(&d) || th.abs().to_degrees() < 30.0 { continue; }
                    let land = f.iter().find_map(|x| match *x { Input::BallTouched { t, what: Touch::Ground { x, y } } => Some((t, x.hypot(y))), _ => None }).unwrap_or((f64::NAN, f64::NAN));
                    let wall = f.iter().find_map(|x| match *x { Input::BallTouched { t, what: Touch::Wall { .. } } if t < ts => Some(t), _ => None }).unwrap_or(f64::NAN);
                    let gap = field.fence_at(th) - d;
                    let on1 = bases[0].is_some() as u8;
                    out.push(format!("{seed},{},{outs},{on1},{:.1},{:.1},{:.1},{:.2},{:.1},{:.2},{:.2},{:.1},{gap:.1}", st.play, ev / 0.44704, la.to_degrees(), th.to_degrees(), land.0 - t_c, land.1, wall - t_c, ts - t_c, d));
                }
            }
            out
        })).collect();
        hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    println!("seed,play,outs,on1,ev_mph,la,ang,land_t,land_m,wall_t,sec_t,sec_m,fence_gap");
    for r in rows { println!("{r}"); }
}
