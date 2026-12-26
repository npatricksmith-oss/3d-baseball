//! Pitches that got away from the catcher in games, one line for each with men on or on strike
//! three: seed, play, runners on before it, outs, wild pitch or passed ball, how long the ball
//! was loose (s), then every advance and out on it. The last line counts them in one team's game.
//! Compared with MLB by `analysis/statcast/pitches_that_get_away.py`.
//! Usage: `cargo run --release -p bb_game --example loose_pitches -- [games] [first seed]`
use bb_game::game::Game;
use bb_rules::{AdvanceCause, Event};
use std::fmt::Write;

fn one_game(seed: u64, out: &mut String) {
    let mut g = Game::new(seed, true);
    loop {
        let (bases, outs) = (g.st.bases, g.st.outs);
        let Some(step) = g.step_pitch() else { break };
        let Some(l) = &step.viz.loose else { continue };
        let on: String = (0..3)
            .map(|i| {
                if bases[i].is_some() {
                    ['1', '2', '3'][i]
                } else {
                    '-'
                }
            })
            .collect();
        write!(
            out,
            "{seed} {} {on} {outs} {:?} {:.2}",
            step.viz.play,
            l.charged(),
            l.t_got - l.t_loose
        )
        .unwrap();
        for e in &step.rules_events {
            match e {
                Event::RunnerAdvanced {
                    from, to, cause, ..
                } => write!(out, " {from}>{to}:{cause:?}").unwrap(),
                Event::RunnerOut { base, kind, .. } => write!(out, " out{base}:{kind:?}").unwrap(),
                _ => {}
            }
        }
        out.push('\n');
    }
}

fn main() {
    let mut args = std::env::args().skip(1).map(|a| a.parse::<u64>().unwrap());
    let (games, first) = (args.next().unwrap_or(100), args.next().unwrap_or(0));
    let text: String = std::thread::scope(|s| {
        let parts: Vec<_> = (0..4)
            .map(|k| {
                s.spawn(move || {
                    let mut out = String::new();
                    (first..first + games)
                        .filter(|x| x % 4 == k)
                        .for_each(|seed| one_game(seed, &mut out));
                    out
                })
            })
            .collect();
        parts.into_iter().map(|p| p.join().unwrap()).collect()
    });
    print!("{text}");
    let sides = 2.0 * games as f64;
    for cause in [AdvanceCause::WildPitch, AdvanceCause::PassedBall] {
        let name = format!(":{cause:?}");
        let pitches = text.lines().filter(|l| l.contains(&name)).count() as f64;
        let steps = |s: &str| text.matches(&format!(" {s}{name}")).count() as f64 / sides;
        println!(
            "{cause:?} {:.3} a team's game; first to second {:.3}, second to third {:.3}, home {:.3}",
            pitches / sides,
            steps("1>2"),
            steps("2>3"),
            steps("3>4")
        );
    }
}
