//! Diagnostic (gap liners, 2026-12-07): every catch look of the runner from first on a scorer's
//! single or double with 0-1 out, with his score, the same look's score with no read error
//! drawn (his doubt kept), and his state (0 first look, 1 holding, 2 going, 3 tagging). One CSV
//! row per look, with the play's batted ball, the time from contact to its first ground or wall
//! touch, and where the runner ended. `-- [games] [first seed]` (default 300 from 0); four threads.
use bb_game::{game::Game, live::runner_trace, play::FielderAttrs};
use bb_rules::{Event, Input, Touch};
use bb_stats::scorer::Outcome;
fn end_base(ev: &[Event], id: u16) -> i32 {
    let mut b = -1;
    for e in ev {
        match *e {
            Event::RunScored { runner } if runner == id => b = 4,
            Event::RunnerAdvanced { runner, to, .. } if runner == id => b = b.max(to as i32),
            Event::RunnerOut { runner, .. } if runner == id => return 0,
            _ => {}
        }
    }
    b
}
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
                    let ((st, fly), _, _) = runner_trace::capture_with_looks(|| {
                        let st = g.step_pitch();
                        (st, runner_trace::take_fly_looks())
                    });
                    let Some(st) = st else { break };
                    let Some(r1) = bases[0] else { continue };
                    if outs >= 2 { continue; }
                    let Some(r) = st.scorer_ruling else { continue };
                    let hb = match r.outcome { Outcome::Hit(k) => k, _ => 0 };
                    let Some((ev, la, spray)) = st.record.batted else { continue };
                    let t_c = st.facts.iter().find_map(|f| match *f { Input::BatContact { t } => Some(t), _ => None }).unwrap_or(0.0);
                    let down = st.facts.iter().find_map(|f| match *f {
                        Input::BallTouched { t, what: Touch::Ground { .. } | Touch::Wall { .. } } => Some(t - t_c),
                        Input::GloveSecured { t, .. } => Some(-(t - t_c)),
                        _ => None,
                    }).unwrap_or(f64::NAN);
                    let r1_end = end_base(&st.rules_events, r1);
                    for l in fly.iter().filter(|l| l.runner == r1) {
                        out.push(format!("{seed},{},{hb},{outs},{},{ev:.1},{:.1},{:.1},{down:.2},{r1_end},{:.2},{:.3},{:.3},{}", st.play, bases[1].is_some() as u8, la.to_degrees(), spray.to_degrees(), l.t, l.score, l.clean_score, l.state));
                    }
                }
            }
            out
        })).collect();
        hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    println!("seed,play,hit,outs,on2,ev,la,spray,down_s,r1_end,t,score,clean,state");
    for r in rows { println!("{r}"); }
}
