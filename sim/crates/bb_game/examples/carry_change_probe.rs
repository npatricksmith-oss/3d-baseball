//! Measuring only: fielders who set off to a bag with the ball and then gave it up
//! (agent-models §5.6). `-- [games=75] [first_seed=0] [v]`.
use bb_game::live::choice_trace::{Choice, capture};
use bb_rules::Input;
use std::collections::BTreeMap;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let games: u64 = a.first().map_or(75, |s| s.parse().unwrap());
    let first: u64 = a.get(1).map_or(0, |s| s.parse().unwrap());
    let verbose = a.get(2).is_some();
    let mut tally: BTreeMap<String, u32> = BTreeMap::new();
    for seed in first..first + games {
        let mut g = bb_game::game::Game::new(seed, true);
        loop {
            let (step, ch) = capture(|| g.step_pitch());
            let Some(step) = step else { break };
            let ch: Vec<&Choice> = ch.iter().filter(|c| c.play == step.play).collect();
            for w in 0..ch.len() {
                let c = ch[w];
                if c.action != "carry" {
                    continue;
                }
                *tally.entry("carries (runs of ticks)".into()).or_default() += 1;
                // The next thing he did with the same ball, if he had not touched that bag with it.
                let n = ch
                    .get(w + 1)
                    .filter(|n| n.holder == c.holder && n.possession == c.possession);
                let until = n.map_or(c.until + 1.5, |n| n.t);
                let done = step.facts.iter().any(|f| match *f {
                    Input::BaseTouched {
                        t,
                        agent,
                        base,
                        holding_ball: true,
                    } => {
                        agent == c.holder && base == c.base && t >= c.t - 0.02 && t <= until + 0.02
                    }
                    Input::TagContact { t, fielder, .. } => {
                        fielder == c.holder && t >= c.t - 0.02 && t <= until + 0.02
                    }
                    _ => false,
                });
                if done || n.is_some_and(|n| n.base == c.base && n.action == "carry") {
                    continue;
                }
                let ran = n.map_or(0.0, |n| (n.from - c.from).norm());
                let o = c.selected_option.map(|i| &c.options[i]);
                let key = format!(
                    "pos {} outs {} carry {} ({}) -> {} {}",
                    (c.holder & 0x7f),
                    c.outs,
                    c.base,
                    if o.is_some_and(|o| o.force) {
                        "force"
                    } else {
                        "tag"
                    },
                    n.map_or("nothing", |n| n.action),
                    n.map_or(0, |n| n.base)
                );
                *tally.entry(key.clone()).or_default() += 1;
                if verbose {
                    println!(
                        "seed {seed} play {} t {:.2} carried for {:.2} s, {ran:.1} m; next at {:.2}: {key}",
                        step.play,
                        c.t,
                        c.until - c.t,
                        until
                    );
                }
            }
        }
    }
    for (k, n) in tally {
        println!("{n:5}  {k}");
    }
}
