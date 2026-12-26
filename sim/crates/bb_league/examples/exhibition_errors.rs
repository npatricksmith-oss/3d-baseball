//! Errors of clubs whose players differ as league players do (issue #908): one game of each
//! exhibition, a club and 162 games, by position, and what the fielder was doing (issue #873).
//! `errors_probe` of bb_game counts the errors of average players.
//!
//! `cargo run --release -p bb_league --example exhibition_errors -- [games] [first seed] [list]`;
//! `list` prints a line for each error on a batted ball.

use bb_game::game::Game;
use bb_league::exhibition::exhibition;
use bb_schema::{
    ev::{ErrorKind, Event, EventBody, PlayRecord, RulingKind, ScorerEvidence, ThrowOutcome},
    log,
};
use bb_stats::{
    errors::{FieldingError, fielding_errors},
    game::game_book,
};

/// What a fielder was doing, and MLB's errors a club and 162 games, pitcher to right field.
/// [S: Retrosheet 2023 and 2024, `analysis/retrosheet/errors_by_kind.py`]
const MLB: [(&str, [f64; 9]); 7] = [
    (
        "batted ball missed",
        [1.4, 0.3, 3.8, 5.2, 7.7, 8.3, 2.9, 3.0, 3.2],
    ),
    (
        "throw not caught",
        [1.3, 0.2, 1.3, 0.9, 0.2, 0.6, 0.0, 0.0, 0.0],
    ),
    (
        "batted ball thrown away",
        [4.1, 0.7, 1.8, 3.6, 8.0, 7.9, 1.2, 1.0, 1.5],
    ),
    (
        "pickoff thrown away",
        [3.7, 0.5, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    ),
    (
        "steal thrown away",
        [0.3, 5.4, 0.1, 0.1, 0.0, 0.0, 0.0, 0.1, 0.0],
    ),
    ("other throw", [0.0, 0.9, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]),
    (
        "bat interference, foul fly",
        [0.0, 3.6, 0.3, 0.0, 0.1, 0.0, 0.1, 0.0, 0.0],
    ),
];

#[derive(Default)]
struct Tally {
    /// By kind (`MLB`) and position.
    errors: [[u32; 9]; 7],
    /// Pickoff throws and throws on steals: all, and those nobody caught.
    throws: [[u32; 2]; 2],
    runs: u32,
    outs: u32,
}

fn main() {
    let list = std::env::args().any(|a| a == "list");
    let mut args = std::env::args()
        .skip(1)
        .filter(|a| a != "list")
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
                        .for_each(|seed| play(seed, list, &mut t));
                    t
                })
            })
            .collect();
        jobs.into_iter().map(|j| j.join().unwrap()).collect()
    });
    let club = 162.0 / (2 * games) as f64;
    println!("errors a club and 162 games, pitcher to right field, and MLB below");
    let mut all = [[0.0; 9]; 2];
    let show = |name: &str, row: [f64; 9]| {
        let cells: String = row.iter().map(|x| format!("{x:6.1}")).collect();
        println!("{name:28}{cells}{:7.1}", row.iter().sum::<f64>());
    };
    for (kind, (name, mlb)) in MLB.iter().enumerate() {
        let ours = std::array::from_fn(|p| {
            club * tallies.iter().map(|t| t.errors[kind][p]).sum::<u32>() as f64
        });
        show(name, ours);
        show("  MLB", *mlb);
        for p in 0..9 {
            all[0][p] += ours[p];
            all[1][p] += mlb[p];
        }
    }
    show("all", all[0]);
    show("  MLB", all[1]);
    for (k, name) in ["pickoff throws", "throws on steals"].iter().enumerate() {
        let [n, past] = [0, 1].map(|i| tallies.iter().map(|t| t.throws[k][i]).sum::<u32>());
        println!(
            "{name}: {:.2} a club and game, {:.1}% past everybody",
            n as f64 / (2 * games) as f64,
            100.0 * past as f64 / n.max(1) as f64
        );
    }
    let (runs, outs) = tallies
        .iter()
        .fold((0, 0), |a, t| (a.0 + t.runs, a.1 + t.outs));
    println!(
        "{games} games, {:.2} runs a club and nine innings",
        27.0 * runs as f64 / outs as f64
    );
}

fn events_of<'a>(play: PlayRecord<'a>) -> impl Iterator<Item = Event<'a>> {
    play.events().into_iter().flat_map(|e| e.iter())
}

/// One line for an error: what the ball and the glove did, and the last throw before it.
fn show_error(seed: u64, play: u32, e: &FieldingError, evidence: Option<ScorerEvidence<'_>>) {
    let rows = evidence.and_then(|x| x.misplays());
    let row = rows
        .into_iter()
        .flat_map(|x| x.iter())
        .find(|m| m.fielder() == e.fielder && m.t() == e.t);
    let throws = evidence.and_then(|x| x.throws());
    let throw = throws
        .into_iter()
        .flat_map(|x| x.iter())
        .filter(|x| x.t_release() <= e.t)
        .last();
    let glove = row.map_or(String::new(), |m| {
        format!(
            "reach {:.2} speed {:.1} margin {:.2}",
            m.reach_frac(),
            m.ball_speed_mps(),
            m.clean_margin_s()
        )
    });
    let from = throw.map_or(String::new(), |x| {
        let (o, g) = (x.origin().unwrap(), x.target().unwrap());
        format!(
            "throw by {} to base {} at {:.2} s, {:.1} m",
            x.thrower() & 0x7f,
            x.base(),
            x.t_release(),
            (o.x() - g.x()).hypot(o.y() - g.y())
        )
    });
    println!(
        "seed {seed} play {play}: {:?} by {} at {:.2} s, out lost {:?}, bases {:?}; {glove}; {from}",
        e.kind,
        e.fielder & 0x7f,
        e.t,
        e.lost_out.map(|x| x.1),
        e.advanced.iter().map(|x| x.2).collect::<Vec<_>>()
    );
}

fn play(seed: u64, list: bool, t: &mut Tally) {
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
        let mut add = |kind: usize, fielder: u16| {
            t.errors[kind][(fielder & 0x7f) as usize - 1] += 1;
        };
        let evidence = events_of(play).find_map(|e| e.body_as_scorer_evidence());
        for e in fielding_errors(play) {
            if list {
                show_error(seed, play.play_index(), &e, evidence);
            }
            let kind = match e.kind {
                ErrorKind::Throwing => 2,
                ErrorKind::Catching => 1,
                _ => 0,
            };
            add(kind, e.fielder);
        }
        // A throw on a steal or a pickoff is ruled in the game (`running::Contest`).
        let events = || play.events().into_iter().flat_map(|e| e.iter());
        let has = |body| events().any(|e| e.body_type() == body);
        let kind = if has(EventBody::StolenBaseAttempt) {
            4
        } else if has(EventBody::PitchReleased) {
            5
        } else {
            3
        };
        for ruling in events().filter_map(|e| e.body_as_scorer_ruling()) {
            if ruling.kind() == RulingKind::Error {
                add(kind, ruling.error_agent());
            }
        }
        if kind != 5 {
            for throw in events().filter_map(|e| e.body_as_throw()) {
                let n = &mut t.throws[kind - 3];
                n[0] += 1;
                n[1] += (throw.outcome() == ThrowOutcome::Past) as u32;
            }
        }
    }
}
