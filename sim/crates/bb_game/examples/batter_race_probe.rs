//! Diagnostic (short doubles, 2026-12-07; docs/calibration/2026-12-07-short-doubles.md): one CSV row
//! per scorer's single or double with the bases empty: the batted ball, the first secure (time
//! from contact, distance and field angle), its release, the ball's arrival in a glove at second,
//! the batter's touches of first and second, where he ended (0 = out), and the ball's first
//! ground touch and first wall touch (time from contact, distance from home).
//! `-- [games] [first seed]` (default 300 from 0); four threads.
use bb_game::{game::Game, play::FielderAttrs};
use bb_rules::{Event, Input, Touch};
use bb_stats::scorer::Outcome;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let n: u64 = a.get(1).map_or(300, |x| x.parse().unwrap());
    let first: u64 = a.get(2).map_or(0, |x| x.parse().unwrap());
    let rows: Vec<String> = std::thread::scope(|s| {
        let hs: Vec<_> = (0..4u64).map(|k| s.spawn(move || {
            let mut out = Vec::new();
            for seed in (first..first + n).filter(|x| x % 4 == k) {
                let mut g = Game::new(seed, true).with_fielders(core::array::from_fn(FielderAttrs::average));
                loop {
                    let (bases, outs) = (g.st.bases, g.st.outs);
                    let Some(st) = g.step_pitch() else { break };
                    if bases.iter().any(|b| b.is_some()) { continue; }
                    let Some(r) = st.scorer_ruling else { continue };
                    let hb = match r.outcome { Outcome::Hit(k @ 1..=2) => k, _ => continue };
                    let Some((ev, la, spray)) = st.record.batted else { continue };
                    let f = &st.facts;
                    let t_c = f.iter().find_map(|x| match *x { Input::BatContact { t } => Some(t), _ => None }).unwrap_or(0.0);
                    let secs: Vec<(f64, f64, f64)> = f.iter().filter_map(|x| match *x { Input::GloveSecured { t, x, y, .. } => Some((t - t_c, x, y)), _ => None }).collect();
                    let rels: Vec<f64> = f.iter().filter_map(|x| match *x { Input::BallReleasedFromGlove { t, .. } => Some(t - t_c), _ => None }).collect();
                    let second = 38.795_f64; // second base, m from home along +Y
                    let ball_2b = secs.iter().skip(1).find(|s| s.1.hypot(s.2 - second) < 3.0).map_or(f64::NAN, |s| s.0);
                    let bat = st.batter;
                    let touch = |b: u8| f.iter().find_map(|x| match *x { Input::BaseTouched { t, agent, base, .. } if agent == bat && base == b => Some(t - t_c), _ => None }).unwrap_or(f64::NAN);
                    let land = f.iter().find_map(|x| match *x { Input::BallTouched { t, what: Touch::Ground { x, y } } => Some((t - t_c, x.hypot(y))), _ => None }).unwrap_or((f64::NAN, f64::NAN));
                    let wall = f.iter().find_map(|x| match *x { Input::BallTouched { t, what: Touch::Wall { x, y } } => Some((t - t_c, x.hypot(y))), _ => None }).unwrap_or((f64::NAN, f64::NAN));
                    let mut end = -1;
                    for e in &st.rules_events {
                        match *e {
                            Event::RunnerAdvanced { runner, to, .. } if runner == bat => end = end.max(to as i32),
                            Event::RunnerOut { runner, .. } if runner == bat => end = 0,
                            _ => {}
                        }
                    }
                    let s0 = secs.first().copied().unwrap_or((f64::NAN, f64::NAN, f64::NAN));
                    let ang = bb_math::m::atan2(s0.1, s0.2).to_degrees();
                    out.push(format!("{seed},{},{outs},{hb},{:.1},{:.1},{:.1},{:.2},{:.1},{ang:.1},{:.2},{ball_2b:.2},{:.2},{:.2},{end},{:.2},{:.1},{:.2},{:.1}",
                        st.play, ev / 0.44704, la.to_degrees(), spray.to_degrees(), s0.0, s0.1.hypot(s0.2), rels.first().copied().unwrap_or(f64::NAN), touch(1), touch(2), land.0, land.1, wall.0, wall.1));
                }
            }
            out
        })).collect();
        hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    println!("seed,play,outs,hit,ev_mph,la,spray,sec_t,sec_m,sec_ang,rel_t,ball_2b,bat_1b,bat_2b,bat_end,land_t,land_m,wall_t,wall_m");
    for r in rows { println!("{r}"); }
}
