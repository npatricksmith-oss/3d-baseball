//! Diagnostic: runners doubled off (appeal outs) on caught fair balls with 0-1 out, for
//! comparison with Retrosheet 2024 (analysis/retrosheet/runners_on_bip.py, out_back on LD/AIR
//! by infield/outfield). One line per runner on base with fewer than two out on a caught fair
//! ball: `R seed play launch_deg ev_mps first_fielder hang_s start_base appeal(0/1)`.
//! `-- [games] [set]` as `caught_probe`. With a third argument (`why`), each line goes on with
//! what the runner did: ` off_at_contact mps_at_contact first_look_score off_at_catch
//! mps_at_catch back_s went_s` (m, m/s and s; `back_s`: from the catch until he is on his base
//! again, NaN if he never was; `went_s`: from contact until he first moved back, NaN likewise),
//! then the play on him: ` bases x y throw_s by to got_s cover ball_s runner_s looks` (the bases
//! occupied; where the ball was caught, m; the first throw after the catch, from the catch, its
//! thrower and the next man to have the ball and when; the first fielder on his base with the
//! ball and when; when the runner touched it again; his catch looks, seconds after contact and
//! score). Positions are 1-9, times are s from the catch, 0 and NaN mean it did not happen.
use bb_game::live::runner_trace::{capture, take_catch_looks};
use bb_rules::{Event, Input, OutKind};

/// The play on the runner who started on `base` after the catch at `ts` (see the file's head).
fn play_on_him(facts: &[Input], occupied: [bool; 3], base: u8, id: u16, ts: f64) -> String {
    let pos = |f: u16| (f & 0x7f) as u8;
    let at = facts
        .iter()
        .find_map(|f| {
            if let Input::GloveSecured { x, y, .. } = f {
                Some((*x, *y))
            } else {
                None
            }
        })
        .unwrap_or((f64::NAN, f64::NAN));
    let throw = facts.iter().find_map(|f| match f {
        Input::BallReleasedFromGlove { t, fielder, .. } if *t >= ts => Some((*t, pos(*fielder))),
        _ => None,
    });
    let got = throw.and_then(|(t0, _)| {
        facts.iter().find_map(|f| match f {
            Input::GloveSecured { t, fielder, .. } if *t > t0 => Some((*t, pos(*fielder))),
            _ => None,
        })
    });
    let touch = |hers: &dyn Fn(u16, bool) -> bool| {
        facts.iter().find_map(|f| match f {
            Input::BaseTouched {
                t,
                agent,
                base: b,
                holding_ball,
            } if *t >= ts && *b == base && hers(*agent, *holding_ball) => Some((*t, pos(*agent))),
            _ => None,
        })
    };
    let (cover, him) = (touch(&|a, ball| a != id && ball), touch(&|a, _| a == id));
    let on: String = (1..=3)
        .filter(|b| occupied[b - 1])
        .map(|b| b.to_string())
        .collect();
    let since = |e: Option<(f64, u8)>| e.map_or(f64::NAN, |e| e.0 - ts);
    let who = |e: Option<(f64, u8)>| e.map_or(0, |e| e.1);
    format!(
        " {on} {:.1} {:.1} {:.2} {} {} {:.2} {} {:.2} {:.2}",
        at.0,
        at.1,
        since(throw),
        who(throw),
        who(got),
        since(got),
        who(cover),
        since(cover),
        since(him)
    )
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let games: u64 = a.first().and_then(|s| s.parse().ok()).unwrap_or(300);
    let set: u64 = a.get(1).and_then(|s| s.parse().ok()).unwrap_or(0);
    let why = a.get(2).is_some();
    let threads = 4usize;
    let seeds: Vec<u64> = (0..games).map(|i| set * 1_000_003 + i).collect();
    let hs: Vec<_> = seeds
        .chunks(games.div_ceil(threads as u64) as usize)
        .map(|c| {
            let c = c.to_vec();
            std::thread::spawn(move || {
                let mut lines = Vec::new();
                for seed in c {
                    let fattrs: [bb_game::play::FielderAttrs; 9] = core::array::from_fn(bb_game::play::FielderAttrs::average);
                    let mut g = bb_game::game::Game::new(seed, false).with_fielders(fattrs);
                    loop {
                        let bases = g.st.bases;
                        let outs = g.st.outs;
                        let (step, ticks, looks) = if why {
                            let ((step, looks), ticks) = capture(|| {
                                let step = g.step_pitch();
                                (step, take_catch_looks())
                            });
                            (step, ticks, looks)
                        } else {
                            (g.step_pitch(), Vec::new(), Vec::new())
                        };
                        let Some(step) = step else { break };
                        let Some((ev, launch, _)) = step.record.batted else { continue };
                        if outs >= 2 || !step.rules_events.iter().any(|e| matches!(e, Event::FairFoulDecided { fair: true })) {
                            continue;
                        }
                        if !step.rules_events.iter().any(|e| matches!(e, Event::Catch { .. })) {
                            continue;
                        }
                        let t0 = step.facts.iter().find_map(|f| if let Input::BatContact { t } = f { Some(*t) } else { None }).unwrap_or(0.0);
                        let (first, ts) = step.facts.iter().find_map(|f| if let Input::GloveSecured { fielder, t, .. } = f { Some(((*fielder & 0x7f) as u8, *t)) } else { None }).unwrap_or((0, f64::NAN));
                        for s in 1..=3u8 {
                            let Some(id) = bases[s as usize - 1] else { continue };
                            let app = step.rules_events.iter().any(|e| matches!(e, Event::RunnerOut { runner, kind: OutKind::Appeal, .. } if *runner == id));
                            let mut line = format!("R {seed} {} {:.1} {:.1} {first} {:.2} {s} {}", step.play, launch.to_degrees(), ev, ts - t0, u8::from(app));
                            if why {
                                let bag = f64::from(s) * 27.432;
                                let his: Vec<_> = ticks.iter().filter(|x| x.runner == id).collect();
                                let at = |t: f64| his.iter().rfind(|x| x.t <= t + 1e-6).or(his.first()).map_or((f64::NAN, f64::NAN), |x| (x.s - bag, x.signed_mps));
                                let score = looks.iter().find(|x| x.runner == id && x.look == 0).map_or(f64::NAN, |x| x.score);
                                let back = his.iter().find(|x| x.t >= ts && (x.s - bag).abs() < 0.05).map_or(f64::NAN, |x| x.t - ts);
                                let went = his.iter().find(|x| x.signed_mps < 0.0).map_or(f64::NAN, |x| x.t - t0);
                                let (c, k) = (at(t0), at(ts));
                                line += &format!(" {:.2} {:.2} {score:.2} {:.2} {:.2} {back:.2} {went:.2}", c.0, c.1, k.0, k.1);
                                line += &play_on_him(&step.facts, bases.map(|b| b.is_some()), s, id, ts);
                                let his_looks: Vec<_> = looks.iter().filter(|x| x.runner == id).map(|x| format!("{:.2}:{:.2}", x.t - t0, x.score)).collect();
                                line += &format!(" {}", if his_looks.is_empty() { "-".into() } else { his_looks.join(",") });
                            }
                            lines.push(line);
                        }
                    }
                }
                lines
            })
        })
        .collect();
    for h in hs {
        for l in h.join().unwrap() {
            println!("{l}");
        }
    }
}
