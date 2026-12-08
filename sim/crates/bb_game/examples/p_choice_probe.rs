//! The pitcher's first throw on ground balls with a runner on first and 0-1 out (measuring
//! only). `-- [games=300] [first_seed=0]`. One `PC` line per play where the pitcher secures the
//! ball first: exit speed mph, launch deg, action, base, the holder's margins (runner minus
//! ball, s) for the force at second and the batter at first as he weighed them, his distance
//! from home, the time from contact, double play (0/1). Compare with Statcast 2024
//! (docs/calibration/2026-12-08-double-plays.md §10).
use bb_game::game::Game;
use bb_game::live::choice_trace::capture;
use bb_rules::{Event, Input};

fn main() {
    let a: Vec<u64> = std::env::args().skip(1).map(|s| s.parse().unwrap()).collect();
    let games = a.first().copied().unwrap_or(300);
    let first = a.get(1).copied().unwrap_or(0);
    for seed in first..first + games {
        let mut g = Game::new(seed, true);
        loop {
            let (outs0, on1, on2, on3) = (g.st.outs, g.st.bases[0].is_some(), g.st.bases[1].is_some(), g.st.bases[2].is_some());
            let (step, choices) = capture(|| g.step_pitch());
            let Some(step) = step else { break };
            let Some((ev, la, _)) = step.record.batted else { continue };
            if !(on1 && outs0 < 2) || la.to_degrees() >= 10.0 {
                continue;
            }
            // `P_ALL=1`: every first fielder, not only the pitcher (the holder's id ends the line).
            let all = std::env::var_os("P_ALL").is_some();
            let Some(f0) = step.viz.secured.first().map(|x| x.1 & 0x7f) else { continue };
            if f0 != 1 && !all {
                continue;
            }
            let tc = step.facts.iter().find_map(|f| if let Input::BatContact { t } = *f { Some(t) } else { None }).unwrap_or(0.0);
            let Some(c) = choices.iter().find(|c| c.holder & 0x7f == f0) else { continue };
            let m = |b: u8| c.options.iter().filter(|o| o.base == b && o.kind != "carry").map(|o| o.runner_at - o.ball_at).fold(f64::NEG_INFINITY, f64::max);
            let outs = step.rules_events.iter().filter(|e| matches!(e, Event::RunnerOut { .. })).count();
            // `CONT` line: the chosen throw's second-out estimate (p, ball at first from contact)
            // against what happened (ball secured at first, batter's touch of first).
            if let Some(o) = c.selected_option.and_then(|i| c.options.get(i)) {
                let bat1 = step.facts.iter().find_map(|f| match *f {
                    Input::BaseTouched { t, agent, base: 1, holding_ball: false } if agent == step.batter => Some(t - tc),
                    _ => None,
                }).unwrap_or(-1.0);
                let ball1 = step.viz.secured.iter().skip(2).find(|x| x.1 & 0x7f == 3).map(|x| x.0 - tc).unwrap_or(-1.0);
                println!("CONT f0 {} base {} p2 {:.2} ball1_est {:.2} ball1 {:.2} bat1 {:.2} dp {} state {}", f0, o.base, o.second_out_p.unwrap_or(-1.0), o.second_ball_at.map(|t| t - tc).unwrap_or(-1.0), ball1, bat1, (step.rules_events.iter().filter(|e| matches!(e, Event::RunnerOut { .. })).count() >= 2) as u8, match (on2, on3) { (false, false) => "r1", (true, false) => "r12", (false, true) => "r13", (true, true) => "r123" });
            }
            let state = match (on2, on3) { (false, false) => "r1", (true, false) => "r12", (false, true) => "r13", (true, true) => "r123" };
            let pv = |b: u8| c.options.iter().filter(|o| o.base == b && o.kind != "carry").map(|o| format!("{:.2}/{:.2}", o.p_out.unwrap_or(-1.0), o.value.unwrap_or(-1.0))).next().unwrap_or("-".into());
            println!("PC {:.1} {:.1} {} {} {:.3} {:.3} {:.1} {:.3} {} {} m3 {:.3} pv1 {} pv2 {} pv3 {} third {:.1},{:.1} f0 {}", ev / 0.44704, la.to_degrees(), c.action, c.base, m(2), m(1), c.from.x.hypot(c.from.y), c.t - tc, (outs >= 2) as u8, state, m(3), pv(1), pv(2), pv(3), {
                let at = |t: f64| step.viz.actors.iter().find(|(id, _)| *id == 0x85).and_then(|(_, tr)| tr.iter().min_by(|a, b| (a.0 - t).abs().total_cmp(&(b.0 - t).abs())).map(|x| x.1));
                let third = bb_game::play::base_pos(3);
                at(tc).map(|p| (p - third).norm()).unwrap_or(-1.0)
            }, {
                let at = |t: f64| step.viz.actors.iter().find(|(id, _)| *id == 0x85).and_then(|(_, tr)| tr.iter().min_by(|a, b| (a.0 - t).abs().total_cmp(&(b.0 - t).abs())).map(|x| x.1));
                let third = bb_game::play::base_pos(3);
                at(c.t).map(|p| (p - third).norm()).unwrap_or(-1.0)
            }, f0);
        }
    }
}
