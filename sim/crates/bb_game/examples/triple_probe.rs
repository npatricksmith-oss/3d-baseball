//! Diagnostic (2026-12-13, triples thread; docs/calibration/2026-12-13-triples.md): one CSV row
//! per double or triple: the batted ball (EV, launch, spray, hang, landing), the first wall touch
//! and glove secure, every secure/release in order, and the batter-runner's decisions on third
//! (first and last look: believed ball at third with tag, believed own arrival). With the trial
//! patch docs/calibration/patches/2026-12-13-force-triple-trial.patch and FORCE_TRIPLE=1 the
//! batter always goes for third. `-- [games] [first seed]`.
use bb_game::{game::Game, live::runner_trace, play::FielderAttrs};
use bb_rules::Input;
use bb_stats::scorer::Outcome;
const L: f64 = 27.432;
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
                    let ((st, dec), ticks) = runner_trace::capture(|| { let st = g.step_pitch(); (st, runner_trace::take_decisions()) });
                    let Some(st) = st else { break };
                    let Some(r) = st.scorer_ruling else { continue };
                    let hit = match r.outcome { Outcome::Hit(h @ 2..=3) => h, _ => continue };
                    let Some((ev, la, spray)) = st.record.batted else { continue };
                    let f = &st.facts;
                    let t_c = f.iter().find_map(|x| match *x { Input::BatContact { t } => Some(t), _ => None }).unwrap_or(0.0);
                    let (mut hang, mut land) = (-1.0, -1.0);
                    if let Some(p) = &st.batted {
                        let b = p.bounces.first().map(|&(t, x, y)| (t, x.hypot(y)));
                        let w = p.walls.first().map(|&(t, x, y)| (t, x.hypot(y)));
                        let e = match (b, w) { (Some(b), Some(w)) => if w.0 < b.0 { w } else { b }, (Some(b), None) => b, (None, Some(w)) => w, _ => (-1.0, -1.0) };
                        hang = e.0 - p.t_start(); land = e.1;
                    }
                    let wall_t = f.iter().find_map(|x| match *x { Input::BallTouched { t, what: bb_rules::Touch::Wall { .. } } => Some(t - t_c), _ => None });
                    let wall = wall_t.is_some();
                    let wall_t = wall_t.unwrap_or(f64::NAN);
                    let (sec_t, sec_d) = f.iter().find_map(|x| match *x { Input::GloveSecured { t, x, y, .. } => Some((t - t_c, x.hypot(y))), _ => None }).unwrap_or((-1.0, -1.0));
                    let on: Vec<u16> = bases.iter().flatten().copied().collect();
                    let bd: Vec<_> = dec.iter().filter(|d| !on.contains(&d.runner)).collect();
                    let Some(bid) = bd.first().map(|d| d.runner) else { continue };
                    let d3: Vec<_> = bd.iter().filter(|d| d.runner == bid && d.next == 3).collect();
                    let anygo = d3.iter().any(|d| d.go) as u8;
                    let tk: Vec<_> = ticks.iter().filter(|t| t.runner == bid).collect();
                    let at2 = tk.windows(2).find(|w| w[0].s < 2.0 * L - 0.3 && w[1].s >= 2.0 * L - 0.3).map_or(f64::NAN, |w| w[1].t - t_c);
                    let at3 = tk.windows(2).find(|w| w[0].s < 3.0 * L - 0.3 && w[1].s >= 3.0 * L - 0.3).map_or(f64::NAN, |w| w[1].t - t_c);
                    let ball3 = f.iter().find_map(|x| match *x { Input::GloveSecured { t, x, y, .. } if (x + 19.4).hypot(y - 19.4) < 3.5 => Some(t - t_c), _ => None }).unwrap_or(f64::NAN);
                    let fd = d3.first().map_or(String::from(",,,"), |d| format!("{:.2},{:.2},{:.2},{}", d.t - t_c, d.t_ball - t_c, d.t_self - t_c, d.ball));
                    let bout = st.rules_events.iter().any(|e| matches!(*e, bb_rules::Event::RunnerOut { runner, .. } if runner == bid)) as u8;
                    let (v_in, v_out, wall_to_sec) = match (&st.batted, f.iter().find_map(|x| match *x { Input::BallTouched { what: bb_rules::Touch::Wall { x, y }, .. } => Some((x, y)), _ => None }), f.iter().find_map(|x| match *x { Input::GloveSecured { x, y, .. } => Some((x, y)), _ => None })) {
                        (Some(p), Some(_), sec) if !p.walls.is_empty() => {
                            let (tw, wx, wy) = p.walls[0];
                            let h = |v: bb_math::Vec3| v.x.hypot(v.y);
                            (h(p.at(tw - 0.02).1), h(p.at(tw + 0.1).1), sec.map_or(f64::NAN, |(sx, sy)| (sx - wx).hypot(sy - wy)))
                        }
                        _ => (f64::NAN, f64::NAN, f64::NAN),
                    };
                    let chain: Vec<String> = f.iter().filter_map(|x| match *x { Input::GloveSecured { t, x, y, .. } => Some(format!("S{:.2}@{:.0}/{:.0}", t - t_c, x, y)), Input::BallReleasedFromGlove { t, .. } => Some(format!("R{:.2}", t - t_c)), _ => None }).collect();
                    let chain = chain.join(" ");
                    let best = d3.iter().map(|d| d.t_ball - d.t_self + d.noise).fold(f64::NEG_INFINITY, f64::max);
                    let (dt, ds, db, dsf, dn, dball, dbetw) = d3.last().map_or((f64::NAN, f64::NAN, f64::NAN, f64::NAN, f64::NAN, 9, 9), |d| {
                        let s_dec = tk.iter().find(|t| t.t >= d.t).map_or(f64::NAN, |t| t.s / L);
                        (d.t - t_c, s_dec, d.t_ball - t_c, d.t_self - t_c, d.noise, d.ball, d.between as u8)
                    });
                    out.push(format!("{seed},{},{outs},{},{hit},{:.1},{:.1},{:.1},{hang:.2},{land:.1},{},{sec_t:.2},{sec_d:.1},{},{anygo},{best:.3},{dt:.2},{ds:.2},{db:.2},{dsf:.2},{dn:.3},{dball},{dbetw},{at2:.2},{at3:.2},{ball3:.2},{fd},{bout},{chain},{wall_t:.2},{v_in:.1},{v_out:.1},{wall_to_sec:.1}",
                        st.play, bases[0].is_some() as u8 + 2 * bases[1].is_some() as u8 + 4 * bases[2].is_some() as u8, ev * 2.23694, la.to_degrees(), spray.to_degrees(), wall as u8, d3.len()));
                }
            }
            out
        })).collect();
        hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    println!("seed,play,outs,bases,hit,ev_mph,la,spray,hang,land,wall,sec_t,sec_d,n3,anygo,best_margin,t_dec,s_dec,ball3_belief,self3_belief,noise,ball,between,at2,at3,ball3_true,f_t,f_ball,f_self,f_state,bout,chain,wall_t,v_in,v_out,wall_to_sec");
    for r in rows { println!("{r}"); }
}
