//! Diagnostic (gather review, 2026-12-08; docs/calibration/2026-12-08-double-race-home.md §7): one
//! CSV row per ball in play: the batted ball, the bases and outs before it, the first secure
//! (fielder, time from contact, distance) and the scorer's outcome. Two builds' files matched on
//! seed, play and batted ball give the paired change. `-- [games] [first seed]`; four threads.
use bb_game::{game::Game, play::FielderAttrs};
use bb_rules::Input;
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
                    let Some((ev, la, sp)) = st.record.batted else { continue };
                    let f = &st.facts;
                    let t_c = f.iter().find_map(|x| match *x { Input::BatContact { t } => Some(t), _ => None }).unwrap_or(0.0);
                    let sec = f.iter().find_map(|x| match *x { Input::GloveSecured { t, fielder, x, y } => Some((t, fielder, x, y)), _ => None });
                    let (ts, who, d) = sec.map_or((f64::NAN, 0, f64::NAN), |(t, w, x, y)| (t - t_c, w & 0x7f, x.hypot(y)));
                    out.push(format!("{seed},{},{:.3},{:.3},{:.3},{who},{ts:.3},{d:.1},{:?}", st.play, ev, la, sp, r.outcome));
                }
            }
            out
        })).collect();
        hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    println!("seed,play,ev,la,spray,who,sec_t,sec_m,outcome");
    for r in rows { println!("{r}"); }
}
