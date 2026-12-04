//! Diagnostic (two-out wall doubles, 2026-12-04): one CSV row per fair ball in play, with
//! outs, runner on first, the batted ball, where its free path first lands (or first meets
//! the wall), whether it was caught in the air, where it was first secured, and the scorer's
//! hit (0 = no hit). `-- [games] [first seed]` (default 300 from 0); four threads.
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
                    if !st.rules_events.iter().any(|e| matches!(e, Event::FairFoulDecided { fair: true })) { continue; }
                    let Some((ev, la, spray)) = st.record.batted else { continue };
                    let hit = match st.scorer_ruling.map(|r| r.outcome) { Some(Outcome::Hit(k)) => k as i32, Some(_) => 0, None => -1 };
                    let (mut land_m, mut land_kind, mut lx, mut ly, mut hang) = (-1.0, "none", 0.0, 0.0, -1.0);
                    if let Some(p) = &st.batted {
                        let t0 = p.t_start();
                        let b = p.bounces.first().map(|&(t, x, y)| (t, (x * x + y * y).sqrt(), x, y));
                        let w = p.walls.first().map(|&(t, x, y)| (t, (x * x + y * y).sqrt(), x, y));
                        match (b, w) {
                            (Some(b), Some(w)) if w.0 < b.0 => { land_m = w.1; land_kind = "wall"; (lx, ly, hang) = (w.2, w.3, w.0 - t0) }
                            (Some(b), _) => { land_m = b.1; land_kind = "ground"; (lx, ly, hang) = (b.2, b.3, b.0 - t0) }
                            (None, Some(w)) => { land_m = w.1; land_kind = "wall"; (lx, ly, hang) = (w.2, w.3, w.0 - t0) }
                            _ => {}
                        }
                    }
                    let oop = st.facts.iter().any(|f| matches!(f, Input::BallTouched { what: Touch::OutOfPlay { in_flight: true, .. }, .. }));
                    if oop { land_kind = "over" }
                    let first_touch = st.facts.iter().find_map(|f| match f { Input::BallTouched { what, .. } => Some(match what { Touch::Ground { .. } => "g", Touch::Wall { .. } => "w", Touch::OutOfPlay { .. } => "o", _ => "x" }), Input::GloveSecured { .. } => Some("glove"), _ => None }).unwrap_or("-");
                    let wall_hit = st.facts.iter().any(|f| matches!(f, Input::BallTouched { what: Touch::Wall { .. }, .. }));
                    let sec = st.facts.iter().find_map(|f| match *f { Input::GloveSecured { x, y, .. } => Some((x * x + y * y).sqrt()), _ => None }).unwrap_or(-1.0);
                    out.push(format!("{seed},{},{outs},{},{ev:.2},{:.1},{:.1},{hit},{land_kind},{land_m:.1},{first_touch},{},{sec:.1},{lx:.1},{ly:.1},{hang:.2}", st.play, bases[0].is_some() as u8, la.to_degrees(), spray.to_degrees(), wall_hit as u8));
                }
            }
            out
        })).collect();
        hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    println!("seed,play,outs,on1,ev_mps,la,spray,hit,land_kind,land_m,first_touch,wall_hit,secure_m,land_x,land_y,hang_s");
    for r in rows { println!("{r}"); }
}
