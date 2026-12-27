//! Diagnostic for Nathan's saved plays on throws and covering (#152, #359). `-- [first seed] [games]`
//!
//! `G`: a ground ball to the right side with first occupied or the bases empty: who fielded it,
//! whether the first baseman went for it, whether it became a hit.
//! `F`: a fly two outfielders went for: who caught it, how far each was, what the other did.
//! `C`: two neighboring outfielders both still going within 6 m of each other as a fly comes down.
//! `B`: a fly an outfielder caught with a runner off his base: what the outfielder did with it.
use bb_game::live::choice_trace::capture;
use bb_game::live::read_trace;
use bb_rules::{Event, Input};

fn main() {
    let a: Vec<u64> = std::env::args()
        .skip(1)
        .filter_map(|s| s.parse().ok())
        .collect();
    let (first, games) = (
        a.first().copied().unwrap_or(0),
        a.get(1).copied().unwrap_or(40),
    );
    let hs: Vec<_> = (0..4u64)
        .map(|w| {
            std::thread::spawn(move || {
                (first..first + games)
                    .filter(|s| (s - first) % 4 == w)
                    .for_each(game)
            })
        })
        .collect();
    for h in hs {
        h.join().unwrap();
    }
}

fn game(seed: u64) {
    read_trace::ON.with(|x| x.set(true));
    let mut g = bb_game::game::Game::new(seed, false);
    loop {
        read_trace::take();
        let (outs, bases) = (g.st.outs, g.st.bases);
        let (step, choices) = capture(|| g.step_pitch());
        let recs = read_trace::take();
        read_trace::take_caps();
        let Some(step) = step else { break };
        let (Some((ev, la, _)), Some(path)) = (step.record.batted, &step.batted) else {
            continue;
        };
        let Some(t_c) = step.facts.iter().find_map(|f| {
            if let Input::BatContact { t } = f {
                Some(*t)
            } else {
                None
            }
        }) else {
            continue;
        };
        let Some((t_land, x, _)) = path.first_bounce() else {
            continue;
        };
        let on: String = bases
            .iter()
            .map(|b| if b.is_some() { '1' } else { '0' })
            .collect();
        let secured = step.facts.iter().find_map(|f| {
            if let Input::GloveSecured {
                t, fielder, x, y, ..
            } = f
            {
                Some((*t, (*fielder & 0x7f) as usize, *x, *y))
            } else {
                None
            }
        });
        let foul = step
            .rules_events
            .iter()
            .any(|e| matches!(e, Event::FairFoulDecided { fair: false }));
        let ruling = step.scorer_ruling.as_ref().map_or("none".into(), |r| {
            format!("{:?}", r.outcome)
                .split(['{', '(', ' '])
                .next()
                .unwrap()
                .to_string()
        });
        let ticks: Vec<&[read_trace::Rec]> = recs.chunks(9).collect();
        let end = ticks
            .windows(2)
            .position(|w| w[1][0].t - w[0][0].t > 0.02)
            .map_or(ticks.len(), |k| k + 1);
        let ticks = &ticks[..end];
        if ticks.is_empty() || foul {
            continue;
        }
        let caught = step
            .rules_events
            .iter()
            .any(|e| matches!(e, Event::Catch { .. }));
        let play = step.play;
        if la.to_degrees() < 10.0 && !caught && x > 0.0 {
            // The nearest the ball's path comes to the first baseman's and second baseman's starts.
            let start = [ticks[0][2].pos, ticks[0][3].pos];
            // where it crosses each man's depth
            let mut cross = [(f64::NAN, f64::NAN); 2];
            for (m, s) in start.iter().enumerate() {
                let r = s.x.hypot(s.y);
                let mut t = t_c;
                while t < path.t_end() {
                    let p = path.at(t).0;
                    if p.x.hypot(p.y) >= r {
                        // lateral, + toward the foul line
                        let lat = (p.x * s.y - p.y * s.x) / r;
                        cross[m] = (lat, t - t_c);
                        break;
                    }
                    t += 1.0 / 120.0;
                }
            }
            let went = ticks
                .iter()
                .find(|c| c[2].role == 1)
                .map_or(f64::NAN, |c| c[2].t - t_c);
            let last = ticks.last().unwrap();
            let gone = ticks.iter().filter(|c| c[2].role == 1).count() as f64 / 60.0;
            let covers = ticks.iter().filter(|c| c[2].role == 2).count() as f64 / 60.0;
            println!(
                "G,{seed},{play},{outs},{on},{:.1},{:.2},{:.2},{:.2},{:.2},{:.2},{:.2},{:.2},{},{:.2},{ruling},{:.1},{:.1}",
                ev * 2.23694,
                cross[0].0,
                cross[0].1,
                cross[1].0,
                cross[1].1,
                went,
                gone,
                covers,
                secured.map_or(0, |s| s.1),
                secured.map_or(f64::NAN, |s| s.0 - t_c),
                start[0].x,
                last[2].pos.x
            );
        }
        {
            let end_t = secured.map_or(t_land, |s| s.0.min(t_land));
            let air: Vec<_> = ticks.iter().filter(|c| c[0].t <= end_t).collect();
            if let Some(l) = air.last().filter(|_| t_land - t_c > 2.0) {
                for (i, j) in [(6, 7), (7, 8)] {
                    let sep = |c: &[read_trace::Rec]| {
                        (c[i].pos.x - c[j].pos.x).hypot(c[i].pos.y - c[j].pos.y)
                    };
                    if l[i].role == 1 && l[j].role == 1 && sep(l) < 6.0 {
                        let s: Vec<String> = [2.0, 1.5, 1.0, 0.7, 0.4, 0.2, 0.0]
                            .iter()
                            .filter_map(|b| {
                                air.iter().rev().find(|c| c[0].t <= end_t - b).map(|c| {
                                    format!(
                                        "{b}:sep{:.1} d{:.1}/{:.1} v{:.1}/{:.1} k{}{} r{}{}",
                                        sep(c),
                                        (c[i].pos.x - l[i].ball.x).hypot(c[i].pos.y - l[i].ball.y),
                                        (c[j].pos.x - l[i].ball.x).hypot(c[j].pos.y - l[i].ball.y),
                                        c[i].vel.norm(),
                                        c[j].vel.norm(),
                                        c[i].call,
                                        c[j].call,
                                        c[i].role,
                                        c[j].role
                                    )
                                })
                            })
                            .collect();
                        println!(
                            "C,{seed},{play},{outs},{on},{},{},{}{},{:.2},{},{}",
                            u8::from(caught),
                            secured.map_or(0, |s| s.1),
                            i + 1,
                            j + 1,
                            t_land - t_c,
                            ruling,
                            s.join(" | ")
                        );
                    }
                }
            }
        }
        if caught && secured.is_some_and(|s| (7..=9).contains(&s.1)) {
            let (ts, who, cx, cy) = secured.unwrap();
            let Some(last) = ticks.iter().rev().find(|c| c[0].t <= ts) else {
                continue;
            };
            // the other outfielder nearest the catch
            let near = (6..9)
                .filter(|&i| i + 1 != who)
                .min_by(|&i, &j| {
                    (last[i].pos.x - cx)
                        .hypot(last[i].pos.y - cy)
                        .total_cmp(&(last[j].pos.x - cx).hypot(last[j].pos.y - cy))
                })
                .unwrap();
            let both = ticks.iter().filter(|c| c[near].role == 1).count() as f64 / 60.0;
            let d_end = (last[near].pos.x - cx).hypot(last[near].pos.y - cy);
            let d0 = |i: usize| (ticks[0][i].pos.x - cx).hypot(ticks[0][i].pos.y - cy);
            // when he left it for good, and how far from the catch each was then
            let left = ticks.iter().rposition(|c| c[near].role == 1);
            let (tl, dl, wl, tier_n, tier_w) =
                left.map_or((f64::NAN, f64::NAN, f64::NAN, 0, 0), |k| {
                    let c = ticks[k];
                    (
                        ts - c[near].t,
                        (c[near].pos.x - cx).hypot(c[near].pos.y - cy),
                        (c[who - 1].pos.x - cx).hypot(c[who - 1].pos.y - cy),
                        c[near].call,
                        c[who - 1].call,
                    )
                });
            let hang = ts - t_c;
            println!(
                "F,{seed},{play},{outs},{on},{hang:.2},{:.1},{:.1},{who},{},{:.1},{:.1},{:.2},{:.1},{:.2},{:.1},{:.1},{tier_n},{tier_w},{},{:.1}",
                cx,
                cy,
                near + 1,
                d0(who - 1),
                d0(near),
                both,
                d_end,
                tl,
                dl,
                wl,
                last[near].role,
                last[near].vel.norm()
            );
            if outs < 2 {
                let c = choices
                    .iter()
                    .find(|c| (c.holder & 0x7f) as usize == who && c.t >= ts);
                let opts = c.map_or(String::new(), |c| {
                    c.options
                        .iter()
                        .map(|o| {
                            format!(
                                "{}@{} p{:.2} v{:.3} ra{:.2} ba{:.2}{}",
                                o.runner & 0x7f,
                                o.base,
                                o.p_out.unwrap_or(f64::NAN),
                                o.value.unwrap_or(f64::NAN),
                                o.runner_at - ts,
                                o.ball_at - ts,
                                if o.kind == "carry" { "c" } else { "" }
                            )
                        })
                        .collect::<Vec<_>>()
                        .join("|")
                });
                let runners = c.map_or(String::new(), |c| {
                    c.runners
                        .iter()
                        .filter(|r| r.start > 0 && !r.out && !r.scored)
                        .map(|r| {
                            format!(
                                "{}:{:.1}/{:.1}g{}",
                                r.start,
                                r.s - 27.432 * r.start as f64,
                                r.speed,
                                r.goal
                            )
                        })
                        .collect::<Vec<_>>()
                        .join(" ")
                });
                let dbl = step
                    .rules_events
                    .iter()
                    .filter(|e| matches!(e, Event::RunnerOut { .. }))
                    .count();
                if on != "000" {
                    println!(
                        "B,{seed},{play},{outs},{on},{hang:.2},{:.1},{:.1},{who},{},{},{},{:.2},{dbl},{runners},{opts}",
                        cx,
                        cy,
                        c.map_or("none", |c| c.action),
                        c.map_or(0, |c| c.base),
                        c.is_some_and(|c| c.through),
                        c.map_or(f64::NAN, |c| c.t - ts)
                    );
                }
            }
        }
    }
}
