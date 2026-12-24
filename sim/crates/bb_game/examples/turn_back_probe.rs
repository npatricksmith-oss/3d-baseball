//! Diagnostic (issue #128): runners who turn back between bases after a ball is down. CSV, two
//! kinds of row. `B`: a runner going on past base `from` whose goal turned back to it: how far
//! past it he was, his speed, the seconds since the last release or glove, his own times and
//! the ball's as he believed them, how he ended, and how far the runner from second got (9:
//! put out). `O`: every runner tagged out on a ball in
//! play, and whether he had turned back (and from where). `D`: each look at third by a runner
//! from first with the ball down (what he believed, what he chose, how the play ended for him,
//! and when the ball really was at third or first came into a fielder's hand).
//! `-- [games] [first seed]`; four threads.
use bb_game::{game::Game, live::runner_trace, play::FielderAttrs};
use bb_rules::{Event, Input, OutKind};
const BASE_L: f64 = 27.432;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let n: u64 = a.get(1).map_or(300, |x| x.parse().unwrap());
    let first: u64 = a.get(2).map_or(0, |x| x.parse().unwrap());
    let rows: Vec<String> = std::thread::scope(|s| {
        let hs: Vec<_> = (0..4u64)
            .map(|k| {
                s.spawn(move || {
                    let mut out = Vec::new();
                    for seed in (first..first + n).filter(|x| x % 4 == k) {
                        let mut g = Game::new(seed, true).with_fielders(core::array::from_fn(FielderAttrs::average));
                        loop {
                            let (bases, outs) = (g.st.bases, g.st.outs);
                            let ((st, dec), ticks) = runner_trace::capture(|| {
                                let st = g.step_pitch();
                                (st, runner_trace::take_decisions())
                            });
                            let Some(st) = st else { break };
                            if st.record.batted.is_none() {
                                continue;
                            }
                            // Everything that changes hands: 0 a glove, 1 a release.
                            let hands: Vec<(f64, u8)> = st
                                .facts
                                .iter()
                                .filter_map(|f| match *f {
                                    Input::GloveSecured { t, .. } => Some((t, 0)),
                                    Input::BallReleasedFromGlove { t, .. } => Some((t, 1)),
                                    _ => None,
                                })
                                .collect();
                            let caught = st.rules_events.iter().any(|e| matches!(e, Event::Catch { .. }));
                            let mut ids: Vec<u16> = ticks.iter().map(|t| t.runner).collect();
                            ids.sort_unstable();
                            ids.dedup();
                            // How far the runner from second got (0: nobody there).
                            let lead_to = bases[1].map_or(0, |id| {
                                st.rules_events.iter().fold(2, |b, e| match *e {
                                    Event::RunScored { runner } if runner == id => 4,
                                    Event::RunnerAdvanced { runner, to, .. } if runner == id => b.max(to),
                                    Event::RunnerOut { runner, .. } if runner == id => 9,
                                    _ => b,
                                })
                            });
                            for id in ids {
                                let start = bases.iter().position(|b| *b == Some(id)).map_or(0, |b| b + 1);
                                let tr: Vec<_> = ticks.iter().filter(|t| t.runner == id).collect();
                                let end = st.rules_events.iter().fold((String::from("safe"), start as u8), |e, x| match *x {
                                    Event::RunnerOut { runner, base, kind } if runner == id => (format!("{kind:?}"), base),
                                    Event::RunScored { runner } if runner == id => ("safe".into(), 4),
                                    Event::RunnerAdvanced { runner, to, .. } if runner == id && e.0 == "safe" => ("safe".into(), e.1.max(to)),
                                    _ => e,
                                });
                                if start == 1 && !caught {
                                    let near3 = |x: f64, y: f64| (x + BASE_L / 2f64.sqrt()).hypot(y - BASE_L / 2f64.sqrt()) < 3.0;
                                    for d in dec.iter().filter(|d| d.runner == id && d.next == 3) {
                                        let took = st.facts.iter().find_map(|f| match *f {
                                            Input::GloveSecured { t, x, y, .. } if t >= d.t && near3(x, y) => Some(t),
                                            _ => None,
                                        });
                                        let at = tr.iter().find(|q| q.t >= d.t - 1e-6);
                                        let let_go = hands.iter().rev().find(|h| h.1 == 1 && h.0 <= d.t + 1e-6);
                                        out.push(format!(
                                            "D,{seed},{},{id},{:.2},{:.2},{:.2},{},{},{:.2},{:.2},{:.2},{:.2},{:.2},{},{},{outs},{:?}",
                                            st.play,
                                            d.t,
                                            at.map_or(f64::NAN, |q| q.s - 2.0 * BASE_L),
                                            at.map_or(f64::NAN, |q| q.signed_mps),
                                            d.ball,
                                            d.go as u8,
                                            d.t_ball - d.t,
                                            d.t_self - d.t,
                                            d.noise,
                                            took.map_or(f64::NAN, |t| t - d.t),
                                            let_go.map_or(f64::NAN, |h| d.t - h.0),
                                            end.0,
                                            end.1,
                                            st.scorer_ruling.map(|r| r.outcome),
                                        ));
                                    }
                                }
                                let mut turned: Option<(u8, f64, f64)> = None;
                                for w in tr.windows(2) {
                                    let (p, q) = (w[0], w[1]);
                                    let from = (q.s / BASE_L).floor() as u8;
                                    let past = q.s - f64::from(from) * BASE_L;
                                    if q.ball_down && !caught && from >= 1 && p.goal > from && q.goal <= from && past > 0.5 {
                                        turned = Some((from, past, p.signed_mps));
                                        let (dt, what) = hands.iter().rev().find(|h| h.0 <= q.t + 1e-6).map_or((f64::NAN, 9), |h| (q.t - h.0, h.1));
                                        let d = dec.iter().rev().find(|d| d.runner == id && d.t <= q.t + 1e-6);
                                        out.push(format!(
                                            "B,{seed},{},{start},{from},{past:.2},{:.2},{:.2},{what},{dt:.2},{},{:.2},{:.2},{:.2},{},{},{},{outs},{:?},{lead_to}",
                                            st.play,
                                            p.signed_mps,
                                            q.t,
                                            d.map_or(9, |d| d.ball),
                                            d.map_or(f64::NAN, |d| d.t - q.t),
                                            d.map_or(f64::NAN, |d| d.t_ball - d.t),
                                            d.map_or(f64::NAN, |d| d.t_self - d.t),
                                            d.map_or(9, |d| d.true_to),
                                            end.0,
                                            end.1,
                                            st.scorer_ruling.map(|r| r.outcome),
                                        ));
                                    }
                                }
                                if end.0 == format!("{:?}", OutKind::Tag) && !caught {
                                    let last = tr.iter().rev().find(|t| t.signed_mps.abs() > 0.01);
                                    out.push(format!(
                                        "O,{seed},{},{start},{},{:.2},{:.2},{},{:.2},{:.2},{outs},{:?}",
                                        st.play,
                                        end.1,
                                        last.map_or(f64::NAN, |t| t.s / BASE_L),
                                        last.map_or(f64::NAN, |t| t.signed_mps),
                                        turned.map_or(0, |x| x.0),
                                        turned.map_or(f64::NAN, |x| x.1),
                                        turned.map_or(f64::NAN, |x| x.2),
                                        st.scorer_ruling.map(|r| r.outcome),
                                    ));
                                }
                            }
                        }
                    }
                    out
                })
            })
            .collect();
        hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    for r in rows {
        println!("{r}");
    }
}
