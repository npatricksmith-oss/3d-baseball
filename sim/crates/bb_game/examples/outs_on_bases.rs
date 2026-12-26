//! Runners tagged out at second, third and home on batted balls, one CSV row an out, for
//! `analysis/retrosheet/outs_on_bases.py --sim`. `-- [games] [first seed]`.
//!
//! `base` (2-4), `first`: who had the batted ball first (1-9), `thrower`: who threw it to the
//! man with the tag (0 nobody), `held`: from that man's catch to the tag (s).
use bb_rules::{Event, Input};

fn main() {
    let a: Vec<u64> = std::env::args()
        .skip(1)
        .filter_map(|s| s.parse().ok())
        .collect();
    let games = a.first().copied().unwrap_or(100);
    let from = a.get(1).copied().unwrap_or(0);
    println!("seed,play,base,first,thrower,held");
    for seed in from..from + games {
        let mut g = bb_game::game::Game::new(seed, true);
        while let Some(step) = g.step_pitch() {
            let taken = &step.viz.secured;
            let Some(first) = taken.first().filter(|_| step.batted.is_some()) else {
                continue;
            };
            for fact in &step.facts {
                let Input::TagContact { t, runner, .. } = *fact else {
                    continue;
                };
                let at = step.rules_events.iter().find_map(|e| match e {
                    Event::RunnerOut {
                        runner: r, base, ..
                    } if *r == runner => Some(*base),
                    _ => None,
                });
                let Some(base) = at.filter(|b| *b >= 2) else {
                    continue;
                };
                let last = taken.partition_point(|s| s.0 <= t);
                let (thrower, held) = match last {
                    0 | 1 => (0, 0.0),
                    _ => (taken[last - 2].1 & 127, t - taken[last - 1].0),
                };
                let first = first.1 & 127;
                println!(
                    "{seed},{},{base},{first},{thrower},{held:.2}",
                    step.play
                );
            }
        }
    }
}
