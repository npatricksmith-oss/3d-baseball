//! Diagnostic (2026-12-10, send-home thread): every runner's last decision on home during a hit
//! (single or double): what he believed (the ball's arrival at home, his own) against what
//! happened (the catcher's catch at home, his touch of home), with the ball's state when he
//! decided. CSV. `-- [games] [first seed]`; four threads.
use bb_game::{game::Game, live::runner_trace, play::{FielderAttrs, base_pos, tag_extra_at}};
use bb_rules::{Event, Input};
use bb_stats::scorer::Outcome;
const L: f64 = 27.432;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let n: u64 = a.get(1).map_or(300, |x| x.parse().unwrap());
    let first: u64 = a.get(2).map_or(0, |x| x.parse().unwrap());
    let tag = bb_agents::running::TagUpParams::default().typical_tag_s + tag_extra_at(4);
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
                    let hit = match r.outcome { Outcome::Hit(h @ 1..=2) => h, _ => continue };
                    let f = &st.facts;
                    let t_c = f.iter().find_map(|x| match *x { Input::BatContact { t } => Some(t), _ => None }).unwrap_or(0.0);
                    let hp = base_pos(4);
                    for start in 1..=3u8 {
                        let Some(id) = bases[start as usize - 1] else { continue };
                        let mode = std::env::var("PICK").unwrap_or_default();
                        let pre: Vec<_> = dec.iter().filter(|d| d.runner == id && d.next == 4 && !(d.ball == 1 && d.holder == 1)).collect();
                        // PICK=first: his first decision to go home (else the last before the catcher has the ball).
                        // PICK=before3: his last decision before he reaches third (the look while rounding it).
                        let t3 = ticks.iter().filter(|t| t.runner == id).collect::<Vec<_>>().windows(2).find(|w| w[0].s < 3.0 * L - 0.3 && w[1].s >= 3.0 * L - 0.3).map_or(f64::NAN, |w| w[1].t);
                        let Some(d) = (if mode == "first" { pre.iter().find(|d| d.go).or(pre.last()).copied() } else if mode == "before3" { pre.iter().filter(|d| d.t < t3).last().copied() } else { pre.last().copied() }) else { continue };
                        let mut end = start as i32;
                        for e in &st.rules_events {
                            match *e {
                                Event::RunScored { runner } if runner == id => end = 4,
                                Event::RunnerAdvanced { runner, to, .. } if runner == id => end = end.max(to as i32),
                                Event::RunnerOut { runner, .. } if runner == id => end = 0,
                                _ => {}
                            }
                        }
                        let catch_home = f.iter().find_map(|x| match *x { Input::GloveSecured { t, x, y, .. } if t >= d.t && (x - hp.x).hypot(y - hp.y) < 3.0 => Some(t), _ => None }).unwrap_or(f64::NAN);
                        let tk: Vec<_> = ticks.iter().filter(|t| t.runner == id).collect();
                        let at_home = tk.windows(2).find(|w| w[0].s < 4.0 * L - 0.3 && w[1].s >= 4.0 * L - 0.3).map_or(f64::NAN, |w| w[1].t);
                        let s_dec = tk.iter().find(|t| t.t >= d.t).map_or(f64::NAN, |t| t.s / L);
                        let n_dec = dec.iter().filter(|x| x.runner == id && x.next == 4).count();
                        out.push(format!("{seed},{},{outs},{hit},{start},{end},{:.3},{s_dec:.3},{},{},{},{},{:.3},{:.3},{:.3},{:.3},{:.3},{n_dec},{},{:.3},{},{},{},{}",
                            st.play, d.t - t_c, d.go as u8, d.ball, d.holder, d.between as u8, d.t_ball - tag - t_c, catch_home - t_c, d.t_self - t_c, at_home - t_c, d.noise, d.read_dest, d.read_arrive - t_c, d.read_relay as u8, d.true_to, d.true_relay as u8, d.true_receiver));
                    }
                }
            }
            out
        })).collect();
        hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    println!("seed,play,outs,hit,start,end,t_dec,s_dec,go,ball,holder,between,ball_home_belief,ball_home_true,self_belief,self_true,noise,n_dec,read_dest,read_arrive,read_relay,true_to,true_relay,true_receiver");
    for r in rows { println!("{r}"); }
}
