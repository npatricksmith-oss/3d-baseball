//! What a quick delivery costs the pitcher against the batter in the sim (agent-models §6.1,
//! "The steal"; note docs/calibration/2026-12-13-steal-choice.md §7): the same games (same
//! seeds) with the quick delivery forced off and forced on for every pitch with a runner on
//! first alone. Reports the called-ball share on those pitches and the runs a game; the cost
//! per pitch is the runs' difference over the number of such pitches.
//!
//! cargo run --release -p bb_game --example quick_cost [games] [first seed]
use bb_game::game::Game;
use bb_game::pa::Call;

#[derive(Default, Clone, Copy)]
struct C { opp: u64, balls: u64, runs: u64, games: u64 }

fn run(seeds: std::ops::Range<u64>, quick: bool) -> C {
    let mut c = C::default();
    for seed in seeds {
        let mut g = Game::new(seed, false);
        g.quick_override = Some(quick);
        loop {
            let st = g.st.clone();
            let opp = st.bases[0].is_some() && st.bases[1].is_none() && st.bases[2].is_none();
            let Some(step) = g.step_pitch() else { break };
            if opp {
                c.opp += 1;
                if step.record.call == Call::Ball { c.balls += 1 }
            }
        }
        let r = g.finish();
        c.runs += (r.runs[0] + r.runs[1]) as u64;
        c.games += 1;
    }
    c
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let n: u64 = a.get(1).map(|x| x.parse().unwrap()).unwrap_or(400);
    let s0: u64 = a.get(2).map(|x| x.parse().unwrap()).unwrap_or(0);
    const THREADS: u64 = 4;
    for quick in [false, true] {
        let parts: Vec<C> = std::thread::scope(|sc| {
            let hs: Vec<_> = (0..THREADS).map(|i| sc.spawn(move || run(s0 + n * i / THREADS..s0 + n * (i + 1) / THREADS, quick))).collect();
            hs.into_iter().map(|h| h.join().unwrap()).collect()
        });
        let t = parts.iter().fold(C::default(), |a, p| C { opp: a.opp + p.opp, balls: a.balls + p.balls, runs: a.runs + p.runs, games: a.games + p.games });
        println!("quick {quick}: {} games, R1-alone pitches {} ({:.2}/game), called balls {:.2}%, runs/team-game {:.3}", t.games, t.opp, t.opp as f64 / t.games as f64, 100.0 * t.balls as f64 / t.opp as f64, t.runs as f64 / (2.0 * t.games as f64));
    }
}
