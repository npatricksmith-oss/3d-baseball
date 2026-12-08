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
            if step.viz.secured.first().map(|x| x.1 & 0x7f) != Some(1) {
                continue;
            }
            let tc = step.facts.iter().find_map(|f| if let Input::BatContact { t } = *f { Some(t) } else { None }).unwrap_or(0.0);
            let Some(c) = choices.iter().find(|c| c.holder & 0x7f == 1) else { continue };
            let m = |b: u8| c.options.iter().filter(|o| o.base == b && o.kind != "carry").map(|o| o.runner_at - o.ball_at).fold(f64::NEG_INFINITY, f64::max);
            let outs = step.rules_events.iter().filter(|e| matches!(e, Event::RunnerOut { .. })).count();
            println!("PC {:.1} {:.1} {} {} {:.3} {:.3} {:.1} {:.3} {} {}", ev / 0.44704, la.to_degrees(), c.action, c.base, m(2), m(1), c.from.x.hypot(c.from.y), c.t - tc, (outs >= 2) as u8, if on2 || on3 { "more" } else { "r1" });
        }
    }
}
