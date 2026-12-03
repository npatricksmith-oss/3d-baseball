//! Diagnostic (first to home on a double, 2026-12-03): one CSV row per scorer's single or
//! double, with the outs, whether first was taken at the pitch, the batted ball, the first
//! secure's distance from home, and where the runner from first and the batter ended.
//! `-- [games] [first seed]` (default 300 from 0); four threads.
use bb_game::{game::Game, play::FielderAttrs};
use bb_rules::{Event, Input};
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
                    let Some(st) = g.step_pitch() else { break };
                    let Some(r) = st.scorer_ruling else { continue };
                    let hb = match r.outcome { Outcome::Hit(k @ 1..=2) => k, _ => continue };
                    let Some((ev, la, spray)) = st.record.batted else { continue };
                    let sec = st.facts.iter().find_map(|f| match *f { Input::GloveSecured { x, y, .. } => Some((x * x + y * y).sqrt()), _ => None }).unwrap_or(-1.0);
                    let r1 = bases[0].map_or(-2, |id| end_base(&st.rules_events, id));
                    let bat = end_base(&st.rules_events, st.batter);
                    out.push(format!("{seed},{},{hb},{outs},{},{},{ev:.1},{:.1},{:.1},{sec:.1},{r1},{bat},{}", st.play, bases[0].is_some() as u8, bases[1].is_some() as u8, la.to_degrees(), spray.to_degrees(), bases[0].unwrap_or(0)));
                }
            }
            out
        })).collect();
        hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    println!("seed,play,hit,outs,on1,on2,ev,la,spray,secure_m,r1_end,bat_end,r1_id");
    for r in rows { println!("{r}"); }
}
