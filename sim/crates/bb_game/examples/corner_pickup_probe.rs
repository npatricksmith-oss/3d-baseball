//! Diagnostic (runner from first on doubles, 2026-12-08; docs/calibration/2026-12-08-double-race-home.md):
//! one CSV row per scorer's double fielded first 80-105 m from home and 35° or more from centre:
//! the batted ball, the first secure (time from contact, distance), the securing fielder's run
//! from his spot at contact (straight-line distance), his speed at the secure and his top speed,
//! and how long before the secure he was last above 6 m/s. `-- [games] [first seed]`; four threads.
use bb_game::{game::Game, play::FielderAttrs};
use bb_rules::Input;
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
                    let Some(st) = g.step_pitch() else { break };
                    let Some(r) = st.scorer_ruling else { continue };
                    if r.outcome != Outcome::Hit(2) { continue; }
                    let Some((ev, la, _)) = st.record.batted else { continue };
                    let f = &st.facts;
                    let t_c = f.iter().find_map(|x| match *x { Input::BatContact { t } => Some(t), _ => None }).unwrap_or(0.0);
                    let Some((ts, who, x, y)) = f.iter().find_map(|x| match *x { Input::GloveSecured { t, fielder, x, y } => Some((t, fielder, x, y)), _ => None }) else { continue };
                    let d = x.hypot(y);
                    let ang = bb_math::m::atan2(x, y).to_degrees();
                    if !(80.0..105.0).contains(&d) || ang.abs() < 35.0 { continue; }
                    let Some((_, tr)) = st.viz.actors.iter().find(|(id, _)| *id == who) else { continue };
                    let at = |t: f64| tr.iter().min_by(|a, b| (a.0 - t).abs().total_cmp(&(b.0 - t).abs())).map(|p| p.1);
                    let (Some(p0), Some(p1)) = (at(t_c), at(ts)) else { continue };
                    let run = (p1 - p0).norm();
                    let mut v_sec = f64::NAN; let mut v_top: f64 = 0.0; let mut last_fast = f64::NAN;
                    for w in tr.windows(2) {
                        let (t0, a0) = w[0]; let (t1, a1) = w[1];
                        if t1 <= t0 || t1 > ts + 1e-9 { continue; }
                        let v = (a1 - a0).norm() / (t1 - t0);
                        v_top = v_top.max(v);
                        if v > 6.0 { last_fast = t1; }
                        if (t1 - ts).abs() < 0.06 { v_sec = v; }
                    }
                    out.push(format!("{seed},{},{:.1},{:.1},{:.2},{d:.1},{ang:.1},{run:.1},{v_sec:.2},{v_top:.2},{:.2}", st.play, ev / 0.44704, la.to_degrees(), ts - t_c, ts - last_fast));
                }
            }
            out
        })).collect();
        hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    println!("seed,play,ev_mph,la,sec_t,sec_m,sec_ang,run_m,v_secure,v_top,slow_s");
    for r in rows { println!("{r}"); }
}
