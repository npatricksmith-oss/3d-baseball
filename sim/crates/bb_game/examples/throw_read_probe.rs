//! Diagnostic (issue #124): how a runner's read of a throw in the air compares with the throw.
//! CSV, two kinds of row. `D`: a runner's decision while a throw was in the air: how far his
//! look put the ball from where it was, the base he took the throw to be for, and when he had
//! it there and at his next base against when a glove took it. `X`: a man who took a throw at
//! a base (within 6 m of it) and threw on: his catch to release. `-- [games] [first seed]`; four threads.
use bb_game::{
    game::Game,
    live::runner_trace,
    play::{FielderAttrs, base_pos},
};
use bb_rules::{Event, Input};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let n: u64 = a.get(1).map_or(300, |x| x.parse().unwrap());
    let first: u64 = a.get(2).map_or(0, |x| x.parse().unwrap());
    let near = |x: f64, y: f64| {
        (1..=4u8)
            .map(|b| (b, (x - base_pos(b).x).hypot(y - base_pos(b).y)))
            .min_by(|p, q| p.1.total_cmp(&q.1))
            .unwrap()
    };
    let rows: Vec<String> = std::thread::scope(|s| {
        let hs: Vec<_> = (0..4u64).map(|k| s.spawn(move || {
            let mut out = Vec::new();
            for seed in (first..first + n).filter(|x| x % 4 == k) {
                let mut g = Game::new(seed, true).with_fielders(core::array::from_fn(FielderAttrs::average));
                loop {
                    let ((st, dec), _) = runner_trace::capture(|| { let st = g.step_pitch(); (st, runner_trace::take_decisions()) });
                    let Some(st) = st else { break };
                    // Catches (time, fielder, place) and releases (time, fielder) in time order.
                    let caught: Vec<_> = st.facts.iter().filter_map(|x| match *x { Input::GloveSecured { t, fielder, x, y } => Some((t, fielder, x, y)), _ => None }).collect();
                    let freed: Vec<_> = st.facts.iter().filter_map(|x| match *x { Input::BallReleasedFromGlove { t, fielder, .. } => Some((t, fielder)), _ => None }).collect();
                    for d in dec.iter().filter(|d| d.ball == 2) {
                        let took = caught.iter().find(|c| c.0 >= d.t);
                        let (t_take, off) = took.map_or((f64::NAN, f64::NAN), |c| (c.0, (c.2 - base_pos(d.true_to).x).hypot(c.3 - base_pos(d.true_to).y)));
                        let at_next = caught.iter().find(|c| c.0 >= d.t && near(c.2, c.3).0 == d.next && near(c.2, c.3).1 < 3.0).map_or(f64::NAN, |c| c.0);
                        let ended = st.rules_events.iter().fold(0i32, |e, x| match *x {
                            Event::RunnerOut { runner, base, .. } if runner == d.runner => -(base as i32),
                            Event::RunScored { runner } if runner == d.runner && e >= 0 => 4,
                            Event::RunnerAdvanced { runner, to, .. } if runner == d.runner && e >= 0 => e.max(to as i32),
                            _ => e,
                        });
                        out.push(format!("D,{seed},{},{},{:.3},{},{},{},{:.3},{:.2},{},{:.3},{},{},{},{:.3},{off:.2},{:.3},{:.3},{ended},{:.3}",
                            st.play, d.runner, d.t, d.next, d.between as u8, d.go as u8, d.thrown_for, d.read_off_m, d.read_dest, d.read_arrive - d.t, d.read_relay as u8, d.true_to, d.true_relay as u8, t_take - d.t, d.t_ball - d.t, at_next - d.t, d.t_self - d.t));
                    }
                    for (i, c) in caught.iter().enumerate().skip(1) {
                        // He took a throw: a release, not his own, since the catch before.
                        if !freed.iter().any(|r| r.0 >= caught[i - 1].0 && r.0 < c.0 && r.1 != c.1) { continue }
                        let Some(r) = freed.iter().find(|r| r.0 >= c.0 && caught.get(i + 1).is_none_or(|n| r.0 < n.0)) else { continue };
                        let (b, off) = near(c.2, c.3);
                        if r.1 != c.1 || off > 6.0 { continue }
                        let to = caught.get(i + 1).map_or((0, f64::NAN), |n| near(n.2, n.3));
                        let from_of = freed.iter().rev().find(|r| r.0 < c.0).map_or(0, |r| r.1 & 0x7f);
                        out.push(format!("X,{seed},{},{},{:.3},{b},{off:.2},{from_of},{},{:.2},{:.3},{:.3}", st.play, c.1 & 0x7f, c.0, to.0, to.1, r.0 - c.0, caught.get(i + 1).map_or(f64::NAN, |n| n.0 - r.0)));
                    }
                }
            }
            out
        })).collect();
        hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    for r in rows {
        println!("{r}");
    }
}
