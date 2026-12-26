//! Errors of clubs whose players differ as league players do (issue #908): one game of each
//! exhibition, a club and 162 games, by position. `errors_probe` of bb_game counts the same with
//! average players.
//!
//! `cargo run --release -p bb_league --example exhibition_errors -- [games] [first seed]`

use bb_game::game::Game;
use bb_league::exhibition::exhibition;
use bb_schema::{ev::ErrorKind, log};
use bb_stats::{errors::fielding_errors, game::game_book};

/// Errors a club and 162 games, MLB 2024, pitcher to right field: fielding and catching, then
/// throwing [S: statsapi.mlb.com, fielding by position].
const MLB: [(f64, f64); 9] = [
    (2.5, 8.5),
    (3.6, 6.5),
    (6.0, 2.2),
    (6.8, 4.4),
    (8.4, 8.2),
    (8.6, 8.5),
    (3.1, 1.3),
    (3.1, 1.1),
    (3.3, 1.5),
];

#[derive(Default)]
struct Tally {
    /// By position: fielding and catching errors, and throwing errors.
    errors: [[u32; 2]; 9],
    runs: u32,
    outs: u32,
}

fn main() {
    let mut args = std::env::args()
        .skip(1)
        .map(|a| a.parse().expect("a number"));
    let games: u64 = args.next().unwrap_or(120);
    let first: u64 = args.next().unwrap_or(0);
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get() as u64);
    let tallies: Vec<Tally> = std::thread::scope(|sc| {
        let jobs: Vec<_> = (0..threads)
            .map(|k| {
                sc.spawn(move || {
                    let mut t = Tally::default();
                    (first + k..first + games)
                        .step_by(threads as usize)
                        .for_each(|seed| play(seed, &mut t));
                    t
                })
            })
            .collect();
        jobs.into_iter().map(|j| j.join().unwrap()).collect()
    });
    let club = 162.0 / (2 * games) as f64;
    let sum = |p: usize, kind: usize| {
        club * tallies.iter().map(|t| t.errors[p][kind]).sum::<u32>() as f64
    };
    println!("errors a club and 162 games: position, fielding (MLB), throwing (MLB)");
    let mut all = [0.0; 4];
    for (p, mlb) in MLB.iter().enumerate() {
        let row = [sum(p, 0), mlb.0, sum(p, 1), mlb.1];
        println!(
            "{:>4} {:>6.1} ({:>4.1}) {:>6.1} ({:>4.1})",
            p + 1,
            row[0],
            row[1],
            row[2],
            row[3]
        );
        for (a, x) in all.iter_mut().zip(row) {
            *a += x;
        }
    }
    println!(
        " all {:>6.1} ({:>4.1}) {:>6.1} ({:>4.1}): {:.1} together (MLB {:.1})",
        all[0],
        all[1],
        all[2],
        all[3],
        all[0] + all[2],
        all[1] + all[3]
    );
    let (runs, outs) = tallies
        .iter()
        .fold((0, 0), |a, t| (a.0 + t.runs, a.1 + t.outs));
    println!(
        "{games} games, {:.2} runs a club and nine innings",
        27.0 * runs as f64 / outs as f64
    );
}

fn play(seed: u64, t: &mut Tally) {
    let spec = exhibition(seed).expect("two clubs").spec;
    let mut game = Game::from_spec(seed, false, &spec).expect("a game");
    while !game.finished() && game.step_action().is_some() {}
    let result = game.finish();
    for side in &game_book(&result.log).expect("the game's book").sides {
        let p = side.pitching_total();
        t.runs += p.r;
        t.outs += p.outs;
    }
    for play in log::read(&result.log).expect("the log").plays {
        for e in fielding_errors(play) {
            let position = (e.fielder & 0x7f) as usize;
            t.errors[position - 1][(e.kind == ErrorKind::Throwing) as usize] += 1;
        }
    }
}
