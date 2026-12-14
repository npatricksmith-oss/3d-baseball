//! A17 physical miscues, independent of official scoring. Usage: -- FIRST_SEED GAMES
//! Count contacts on grounded balls and throws. Recovery is the next successful
//! glove capture in the same play. A runner touch can be a retouch and may
//! overlap multiple recovery windows. This does not infer extra bases or errors.
use bb_game::{game::Game, live::read_trace};
use bb_rules::Input;

fn main() {
    let mut args = std::env::args().skip(1);
    let first: u64 = args.next().unwrap().parse().unwrap();
    let n: u64 = args.next().unwrap().parse().unwrap();
    read_trace::ON.with(|x| x.set(true));
    println!("seed,runs,timeouts,ground_rims,throw_rims,recovered,delay_s,runner_touches_during_recovery");
    for seed in first..first + n {
        let mut g = Game::new(seed, false);
        let (mut timeout, mut ground, mut thrown, mut recovered, mut delay, mut touches) = (0, 0, 0, 0, 0., 0);
        while let Some(step) = g.step_pitch() {
            read_trace::take();
            timeout += step.facts.iter().filter(|e| matches!(e, Input::PlayTimeout { .. })).count();
            let caps = read_trace::take_caps();
            for c in &caps {
                if c.d <= 0.06 || c.d > 0.12 || c.in_air { continue; }
                if c.thrown { thrown += 1; } else { ground += 1; }
                if let Some(next) = caps.iter().find(|a| a.t > c.t && a.d <= 0.06) {
                    recovered += 1;
                    delay += next.t - c.t;
                    touches += step.facts.iter().filter(|e| matches!(e, Input::BaseTouched { t, agent, holding_ball: false, .. } if *t > c.t && *t < next.t && agent & 0x80 == 0)).count();
                }
            }
        }
        let runs: u32 = g.st.runs_by_inning.iter().flatten().map(|&r| u32::from(r)).sum();
        println!("{seed},{runs},{timeout},{ground},{thrown},{recovered},{delay:.4},{touches}");
    }
}
