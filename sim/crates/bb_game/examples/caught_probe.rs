//! Diagnostic: what runners on base do on balls in play, for comparison with MLB 2024
//! play-by-play (Retrosheet, the same categories). For each runner on base when the ball is
//! hit: advanced, held, put out ahead (at a base beyond his own, or forced), or put out going
//! back (tagged at or behind the base he started on). By ball type (ground ball: launch under
//! 10°; caught in the air; other), the first fielder to secure it (infield 1–6, outfield 7–9,
//! nobody), his start base, whether he was forced, and the outs. `-- [games] [set]` as
//! `rundown_probe`. Each out ahead or going back is printed to stderr with its seed and play,
//! and each runner from second or third who is not forced (0–1 out) on an infield ground ball as
//! an `R2` or `R3` line: the bases, his goal after his first look, how hard and how steep the ball
//! was hit, where he was when it was secured and when it was thrown, each of his looks (the time,
//! where the ball was, his idea of its arrival less his own, and go or stay), and the result.
use bb_rules::{Event, Input, OutKind};
use std::collections::BTreeMap;

type Key = (&'static str, &'static str, u8, bool, u8, &'static str);

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let games: u64 = a.first().and_then(|s| s.parse().ok()).unwrap_or(300);
    let set: u64 = a.get(1).and_then(|s| s.parse().ok()).unwrap_or(0);
    let threads = 4usize;
    let seeds: Vec<u64> = (0..games).map(|i| set * 1_000_003 + i).collect();
    let hs: Vec<_> = seeds
        .chunks(games.div_ceil(threads as u64) as usize)
        .map(|c| {
            let c = c.to_vec();
            std::thread::spawn(move || {
                let mut t: BTreeMap<Key, u64> = BTreeMap::new();
                for seed in c {
                    let fattrs: [bb_game::play::FielderAttrs; 9] = core::array::from_fn(bb_game::play::FielderAttrs::average);
                    let mut g = bb_game::game::Game::new(seed, false).with_fielders(fattrs);
                    loop {
                        let bases = g.st.bases;
                        let outs = g.st.outs;
                        let ((step, decisions), ticks) = bb_game::live::runner_trace::capture(|| (g.step_pitch(), bb_game::live::runner_trace::take_decisions()));
                        let Some(step) = step else { break };
                        if step.facts.iter().any(|f| matches!(f, Input::PlayTimeout { .. })) {
                            eprintln!("TIMEOUT seed {seed} play {} bases {:?} outs {outs}", step.play, bases.map(|b| b.is_some()));
                        }
                        let fair = step.rules_events.iter().any(|e| matches!(e, Event::FairFoulDecided { fair: true }));
                        let Some((exit, launch, _)) = step.record.batted else { continue };
                        if !fair {
                            continue;
                        }
                        let caught = step.rules_events.iter().any(|e| matches!(e, Event::Catch { .. }));
                        let typ = if caught { "AIR" } else if launch < 10f64.to_radians() { "GB" } else { "OTHER" };
                        let first = step.facts.iter().find_map(|f| if let Input::GloveSecured { fielder, .. } = f { Some((*fielder & 0x7f) as u8) } else { None }).unwrap_or(0);
                        const IF: [&str; 7] = ["NONE", "IF1", "IF2", "IF3", "IF4", "IF5", "IF6"];
                        let io = match first {
                            1..=6 => IF[first as usize],
                            7..=9 => "OF",
                            _ => "NONE",
                        };
                        for s in 1..=3u8 {
                            let Some(id) = bases[s as usize - 1] else { continue };
                            let forced = (1..s).all(|b| bases[b as usize - 1].is_some());
                            let mut dest = s;
                            let mut res = "";
                            for e in &step.rules_events {
                                match e {
                                    Event::RunnerAdvanced { runner, to, .. } if *runner == id => dest = *to,
                                    Event::RunScored { runner } if *runner == id => dest = 4,
                                    Event::RunnerOut { runner, base, kind } if *runner == id => {
                                        res = if *kind == OutKind::Force {
                                            "out_force"
                                        } else if *kind == OutKind::Appeal {
                                            "out_appeal"
                                        } else if *base <= s {
                                            eprintln!("out_back seed {seed} play {} start {s} base {base} typ {typ} first {first} outs {outs} forced {forced}", step.play);
                                            "out_back"
                                        } else {
                                            eprintln!("out_ahead seed {seed} play {} start {s} base {base} typ {typ} first {first} outs {outs} forced {forced}", step.play);
                                            "out_ahead"
                                        };
                                    }
                                    _ => {}
                                }
                            }
                            if res.is_empty() {
                                res = if dest > s { "adv" } else { "held" };
                            }
                            if s >= 2 && !forced && outs < 2 && typ == "GB" && io.starts_with("IF") {
                                let t0 = step.facts.iter().find_map(|f| if let Input::BatContact { t } = f { Some(*t) } else { None }).unwrap_or(0.0);
                                let ts = step.facts.iter().find_map(|f| if let Input::GloveSecured { t, .. } = f { Some(*t) } else { None }).unwrap_or(f64::NAN);
                                let first_look = ticks.iter().filter(|k| k.runner == id && k.t > t0 + 0.3).find(|k| k.t >= t0 + 0.49).map(|k| k.goal).unwrap_or(0);
                                let at_sec = ticks.iter().filter(|k| k.runner == id).min_by(|a, b| (a.t - ts).abs().total_cmp(&(b.t - ts).abs())).map(|k| (k.s - s as f64 * 27.432, k.signed_mps, k.goal)).unwrap_or((f64::NAN, 0.0, 0));
                                // Where the ball was secured, the first throw, and each of his decisions:
                                // time, ball state (0 free, 1 held, 2 thrown), what he thinks of the ball
                                // and of himself at the next base (s after contact), go or stay.
                                let at = step.facts.iter().find_map(|f| if let Input::GloveSecured { x, y, .. } = f { Some((*x, *y)) } else { None }).unwrap_or((f64::NAN, f64::NAN));
                                let tr = step.facts.iter().find_map(|f| if let Input::BallReleasedFromGlove { t, .. } = f { Some(*t) } else { None }).unwrap_or(f64::NAN);
                                let at_rel = ticks.iter().filter(|k| k.runner == id).min_by(|a, b| (a.t - tr).abs().total_cmp(&(b.t - tr).abs())).map(|k| (k.s - s as f64 * 27.432, k.signed_mps)).unwrap_or((f64::NAN, 0.0));
                                let looks: Vec<String> = decisions.iter().filter(|d| d.runner == id).map(|d| format!("{:.2}:b{}:{:.2}/{:.2}:{}", d.t - t0, d.ball, d.t_ball - t0, d.t_self - t0, if d.go { "GO" } else { "stay" })).collect();
                                let batter_out = step.rules_events.iter().any(|e| matches!(e, Event::RunnerOut { runner, .. } if !bases.contains(&Some(*runner))));
                                let hit = !batter_out && !step.rules_events.iter().any(|e| matches!(e, Event::RunnerOut { .. }));
                                let third_empty = bases[2].is_none();
                                let on: String = (0..3).map(|b| if bases[b].is_some() { ["1", "2", "3"][b] } else { "-" }).collect();
                                eprintln!("R{s} seed {seed} play {} first {first} look_goal {first_look} secured {:.2} off {:.1} v {:.1} goal_at_secure {} res {res} batter_out {batter_out} no_out {hit} third_empty {third_empty} bases {on} outs {outs} ev {:.0} la {:.0} at {:.0},{:.0} throw {:.2} off_throw {:.1} v_throw {:.1} looks [{}]", step.play, ts - t0, at_sec.0, at_sec.1, at_sec.2, exit / 0.44704, launch.to_degrees(), at.0, at.1, tr - t0, at_rel.0, at_rel.1, looks.join(" "));
                            }
                            *t.entry((typ, io, s, forced, outs.min(2), res)).or_default() += 1;
                        }
                    }
                }
                t
            })
        })
        .collect();
    let mut all: BTreeMap<Key, u64> = BTreeMap::new();
    for h in hs {
        for (k, v) in h.join().unwrap() {
            *all.entry(k).or_default() += v;
        }
    }
    println!("games {games} set {set}");
    for ((typ, io, s, forced, outs, res), v) in all {
        println!(
            "{typ}|{io}|{s}|{}|{outs}|{res} {v}",
            if forced { "forced" } else { "free" }
        );
    }
}
