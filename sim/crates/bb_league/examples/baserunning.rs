//! The baserunning of a saved season beside MLB, in the terms of Baseball-Reference's
//! "Baserunning/Misc" table: how often a runner takes the extra base on a hit, and where
//! runners are put out. The file is not changed.
//!
//! `cargo run --release -p bb_league --example baserunning -- league.bbl [season]`

use bb_league::save::Save;
use bb_league::schedule::is_farm;
use bb_stats::game::game_book;
use bb_stats::running::Ran;

/// A row of the table: its name, what counts, of how many, and MLB's two numbers.
struct Row {
    name: &'static str,
    counts: fn(&Ran) -> bool,
    of: fn(&Ran) -> bool,
    mlb: (f64, f64),
}

/// 2024 and 2025 together [S: baseball-reference.com/leagues/majors/2024-baserunning-batting.shtml
/// and the same page for 2025]: 4,859 games.
const MLB_TEAM_GAMES: f64 = 9718.0;
const ROWS: [Row; 4] = [
    Row {
        name: "First to third on a single",
        counts: |r| r.taken && (r.start, r.hit) == (1, 1),
        of: |r| (r.start, r.hit) == (1, 1),
        mlb: (5283.0, 16516.0),
    },
    Row {
        name: "Second to home on a single",
        counts: |r| r.taken && (r.start, r.hit) == (2, 1),
        of: |r| (r.start, r.hit) == (2, 1),
        mlb: (6073.0, 9970.0),
    },
    Row {
        name: "First to home on a double",
        counts: |r| r.taken && (r.start, r.hit) == (1, 2),
        of: |r| (r.start, r.hit) == (1, 2),
        mlb: (1891.0, 4885.0),
    },
    Row {
        name: "All extra bases",
        counts: |r| r.taken,
        of: |r| r.chance,
        mlb: (13247.0, 31371.0),
    },
];

fn main() {
    let mut args = std::env::args().skip(1);
    let file = args.next().expect("the league's file");
    let (save, league) = Save::open_read_only(std::path::Path::new(&file)).expect("a league");
    let season = args
        .next()
        .map_or(league.season, |s| s.parse().expect("a season"));
    let mut games = save.game_rows(season, None).expect("the season's games");
    games.retain(|g| !g.playoff && !is_farm(g.game_id));
    let mut ran = Vec::new();
    for g in &games {
        let log = save.game_log(season, g.game_id).expect("a sound save");
        ran.extend(game_book(&log.expect("the game's log")).expect("a log").ran);
    }
    let team_games = 2.0 * games.len() as f64;
    let count = |of: &dyn Fn(&Ran) -> bool| ran.iter().filter(|r| of(r)).count() as f64;
    println!("Season {season}: {} games\n", games.len());
    println!("| | Taken | Chances | % | MLB % | Chances a team a game | MLB |");
    println!("| --- | ---: | ---: | ---: | ---: | ---: | ---: |");
    for row in &ROWS {
        let (taken, of) = (count(&row.counts), count(&row.of));
        println!(
            "| {} | {taken} | {of} | {:.1} | {:.1} | {:.2} | {:.2} |",
            row.name,
            100.0 * taken / of,
            100.0 * row.mlb.0 / row.mlb.1,
            of / team_games,
            row.mlb.1 / MLB_TEAM_GAMES,
        );
    }
    println!("\n| Outs on the bases a team a game | |\n| --- | ---: |");
    let kinds: [(&str, &dyn Fn(&Ran) -> bool); 6] = [
        ("All (MLB 0.27)", &|r| r.out),
        ("The batter, beyond first, on a hit", &|r| {
            r.out && r.start == 0
        }),
        ("Another runner, on a hit", &|r| {
            r.out && r.start > 0 && r.hit > 0
        }),
        ("From first, not on a hit", &|r| {
            r.out && r.start == 1 && r.hit == 0
        }),
        ("From second, not on a hit", &|r| {
            r.out && r.start == 2 && r.hit == 0
        }),
        ("From third, not on a hit", &|r| {
            r.out && r.start == 3 && r.hit == 0
        }),
    ];
    for (name, of) in kinds {
        println!("| {name} | {:.3} |", count(of) / team_games);
    }
}
