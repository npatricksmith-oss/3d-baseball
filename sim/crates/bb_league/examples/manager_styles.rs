//! What each manager style does (`bb_game::style`): the same games between the clubs of one new
//! league, played again with both managers of each style. Compare with the 30 big-league clubs
//! (`analysis/retrosheet/manager_habits.py`).
//! `cargo run --release -p bb_league --example manager_styles -- [games] [seed] [style ...]`
//! (`common`: the calls of a game between no clubs.)
use bb_game::game::GameResult;
use bb_game::spec::{GameSpec, TeamSpec, simulate_spec};
use bb_game::style::Style;
use bb_league::runner::{all_threads, par_map};
use bb_league::scout::FogConfig;
use bb_league::season::League;
use bb_rules::{Event, PaResult};

const CLUBS: usize = 12;
/// A pinch hitter's and a pinch runner's position in a substitution.
const PH: u8 = 11;
const PR: u8 = 12;
const MEASURES: [&str; 17] = [
    "starter pitches",
    "starter batters",
    "starter 100+ %",
    "pitchers",
    "relief 4+ outs %",
    "pinch hitters",
    "pinch runners",
    "glove changes",
    "int. walks",
    "walks from 7th %",
    "steal tries",
    "runs",
    "BB",
    "warnings",
    "not loose",
    "cold",
    "most pitches",
];

fn measure(r: &GameResult) -> [f64; MEASURES.len()] {
    let mut m = [0.0; MEASURES.len()];
    let (mut relievers, mut long) = (0, 0);
    for staff in &r.pitchers {
        m[0] += f64::from(staff[0].pitches);
        m[1] += f64::from(staff[0].batters);
        m[2] += if staff[0].pitches >= 100 { 100.0 } else { 0.0 };
        m[3] += staff.len() as f64;
        relievers += staff.len() - 1;
        long += staff[1..].iter().filter(|w| w.batters >= 6).count();
    }
    m[4] = 200.0 * long as f64 / relievers.max(1) as f64;
    let (mut inning, mut late) = (0, 0.0);
    for e in &r.events {
        match e {
            Event::HalfInningStarted { inning: i, .. } => inning = *i,
            Event::Substitution { position: PH, .. } => m[5] += 1.0,
            Event::Substitution { position: PR, .. } => m[6] += 1.0,
            Event::Substitution {
                position: 7..=9,
                slot: 1..,
                ..
            } if inning >= 8 => m[7] += 1.0,
            Event::PlateAppearanceEnded {
                result: PaResult::IntentionalWalk,
                ..
            } => {
                m[8] += 1.0;
                late += if inning >= 7 { 1.0 } else { 0.0 };
            }
            _ => {}
        }
    }
    m[9] = late;
    m[10] = r.steals.len() as f64;
    m[11] = f64::from(r.runs[0] + r.runs[1]);
    m[12] = f64::from(r.bb);
    m[13] = 2.0 * r.warnings.len() as f64;
    // Relievers who came in lacking up to six warm-up pitches, and lacking more.
    let lack = |n: f64| {
        let relievers = r.pitchers.iter().flat_map(|staff| &staff[1..]);
        relievers.filter(|w| w.entered_cold > n).count() as f64
    };
    m[15] = lack(6.0);
    m[14] = lack(0.0) - m[15];
    let all = r.pitchers.iter().flatten().map(|w| w.pitches);
    m[16] = 2.0 * f64::from(all.max().unwrap_or(0));
    m
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let games: usize = args.first().map_or(40, |a| a.parse().expect("games"));
    let seed: u64 = args.get(1).map_or(1, |a| a.parse().expect("seed"));
    let asked = |name: &str| args.len() <= 2 || args[2..].iter().any(|a| a == name);
    let league = League::with_fog(seed, CLUBS as u16, 12, FogConfig::off()).expect("a league");
    let spec = |game: usize, manager: Option<Style>| {
        let away = game % CLUBS;
        let home = (away + 1 + (game / CLUBS) % (CLUBS - 1)) % CLUBS;
        let clubs = [away, home];
        let starters = clubs.map(|c| league.lineups[c].starter(game / CLUBS));
        GameSpec {
            teams: [0, 1].map(|side: usize| {
                let c = clubs[side];
                let facing = league.people[&starters[1 - side]].player.throws;
                TeamSpec {
                    manager,
                    ..league.lineups[c].team_spec_full(
                        &league.teams[c].name(),
                        &league.people,
                        starters[side],
                        facing,
                        &league.active[c],
                        &|_| Default::default(),
                    )
                }
            }),
            game_id: 0,
        }
    };
    let styles = std::iter::once(("common", None)).chain(Style::ALL.map(|s| (s.name(), Some(s))));
    let styles: Vec<_> = styles.filter(|(name, _)| asked(name)).collect();
    let jobs: Vec<_> = (0..styles.len() * games)
        .map(|i| (i / games, i % games))
        .collect();
    let played = par_map(&jobs, all_threads(), |&(style, game)| {
        let result = simulate_spec(seed << 32 | game as u64, &spec(game, styles[style].1));
        measure(&result.expect("legal lineups"))
    });
    print!("{:<20}", format!("{games} games, a side"));
    MEASURES.iter().for_each(|m| print!("{m:>17}"));
    println!();
    for ((name, _), rows) in styles.iter().zip(played.chunks(games)) {
        print!("{name:<20}");
        for k in 0..MEASURES.len() {
            let mean = rows.iter().map(|r| r[k]).sum::<f64>() / (2 * games) as f64;
            print!("{mean:>17.2}");
        }
        println!();
    }
}
