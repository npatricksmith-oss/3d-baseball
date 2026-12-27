//! Where the pitches that are not hit come to the catcher, for each pitch one line:
//! runners on before it, outs, call, x and z at the front of the plate or, for a pitch that
//! bounced first, x and y of its bounce (m), and its velocity there.
//! Compared with MLB by `analysis/statcast/pitches_that_get_away.py`.
//! Usage: `cargo run --release -p bb_game --example dirt_pitches -- [games] [first seed]`
use bb_game::game::Game;
use std::fmt::Write;

fn one_game(seed: u64, out: &mut String) {
    let env = bb_physics::FlightEnv::default_env();
    let mut g = Game::new(seed, false);
    loop {
        let (bases, outs) = (g.st.bases, g.st.outs);
        let Some(step) = g.step_pitch() else { break };
        let r = &step.record;
        let on: String = (0..3)
            .map(|i| {
                if bases[i].is_some() {
                    ['1', '2', '3'][i]
                } else {
                    '-'
                }
            })
            .collect();
        let end = *bb_world::pitch::pitch_flight(&env, r.release).last();
        let at = if r.bounced {
            end.s.r
        } else {
            r.plate.unwrap_or(end.s.r)
        };
        let first = if r.bounced { "dirt" } else { "air" };
        writeln!(
            out,
            "{on} {outs} {:?} {:?} {first} {:.3} {:.3} {:.3} {:.1} {:.1} {:.1}",
            r.ty, r.call, at.x, at.y, at.z, end.s.v.x, end.s.v.y, end.s.v.z
        )
        .unwrap();
    }
}

fn main() {
    let mut args = std::env::args().skip(1).map(|a| a.parse::<u64>().unwrap());
    let (games, first) = (args.next().unwrap_or(100), args.next().unwrap_or(0));
    std::thread::scope(|s| {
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
        parts
            .into_iter()
            .for_each(|p| print!("{}", p.join().unwrap()));
    });
}
