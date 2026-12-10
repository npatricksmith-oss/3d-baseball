//! Diagnostic (2026-12-10): on doubles with a runner on first, the ball's way back after the
//! outfielder's pickup (first secure, its release, the next secure and release, the catch at the
//! plate) and the runner's touch of third and home, by field (spray), CSV. `-- [games] [first seed]`; four threads.
use bb_game::{game::Game, play::{FielderAttrs, base_pos}};
use bb_rules::{Event, Input};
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
                    let Some(r1) = bases[0] else { continue };
                    let Some(r) = st.scorer_ruling else { continue };
                    if r.outcome != Outcome::Hit(2) { continue; }
                    let Some((ev, la, spray)) = st.record.batted else { continue };
                    let f = &st.facts;
                    let tc = f.iter().find_map(|x| match *x { Input::BatContact { t } => Some(t), _ => None }).unwrap_or(0.0);
                    let secs: Vec<(f64, u16, f64, f64)> = f.iter().filter_map(|x| match *x { Input::GloveSecured { t, fielder, x, y } => Some((t - tc, fielder, x, y)), _ => None }).collect();
                    let rels: Vec<(f64, u16)> = f.iter().filter_map(|x| match *x { Input::BallReleasedFromGlove { t, fielder, .. } => Some((t - tc, fielder)), _ => None }).collect();
                    let hp = base_pos(4);
                    let home_catch = secs.iter().find(|s| (s.2 - hp.x).hypot(s.3 - hp.y) < 3.0).map_or(f64::NAN, |s| s.0);
                    let touch = |b: u8| f.iter().find_map(|x| match *x { Input::BaseTouched { t, agent, base, holding_ball: false } if agent == r1 && base as u8 == b => Some(t - tc), _ => None }).unwrap_or(f64::NAN);
                    let mut end = 1;
                    for e in &st.rules_events { match *e { Event::RunScored { runner } if runner == r1 => end = 4, Event::RunnerAdvanced { runner, to, .. } if runner == r1 => end = end.max(to as i32), Event::RunnerOut { runner, .. } if runner == r1 => end = 0, _ => {} } }
                    let s0 = secs.first().copied().unwrap_or((f64::NAN, 0, f64::NAN, f64::NAN));
                    let s1 = secs.get(1).copied().unwrap_or((f64::NAN, 0, f64::NAN, f64::NAN));
                    let r0 = rels.first().map_or(f64::NAN, |r| r.0);
                    let r1t = rels.get(1).map_or(f64::NAN, |r| r.0);
                    out.push(format!("{seed},{},{outs},{},{ev:.1},{:.1},{:.3},{:.2},{:.1},{:.2},{:.2},{:.1},{:.1},{:.2},{:.2},{:.2},{:.2},{end}",
                        st.play, bases[1].is_some() as u8, la.to_degrees(), spray, s0.0, s0.2.hypot(s0.3), r0, s1.0, s1.2, s1.3, r1t, home_catch, touch(3), touch(4)));
                }
            }
            out
        })).collect();
        hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    println!("seed,play,outs,on2,ev,la,spray,sec1,sec1_m,rel1,sec2,sec2_x,sec2_y,rel2,home_catch,r_at3,r_home,end");
    for r in rows { println!("{r}"); }
}
