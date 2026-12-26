//! How far a player's results differ from what his exact grades promise (stats-engine-spec
//! §8.2, `EvidenceConfig::model_sd`).
//!
//! `cargo run --release -p bb_league --example results_weight -- <league seed> <first copy> <last copy> <days> <out.csv>`
//!
//! Plays the start of the first season of one 30-club league several times, each time with
//! other game seeds: the same players with the same grades, other luck. What a player does
//! again in every copy, and his grades do not promise, is the part that results can teach.
//! Writes one row for each player and copy; `analysis/league/results_weight.py` reads them.
//! Each row also has the player's exact grades and his main position's fielding, from which
//! `analysis/league/value_weights.py` fits the weights of `ValueModel::first`.
//! Four copies of 47 days have the games of one season (2,430). At the end the copies are
//! put together as one season, and the example prints what the size of that part
//! (`model_sd`) would do to the clubs' readings and to the asking prices.

use bb_league::attr::Attr;
use bb_league::money::{MILLION, Market, MoneyConfig};
use bb_league::role::Role;
use bb_league::scout::FogConfig;
use bb_league::scout::PUBLIC;
use bb_league::season::League;
use bb_league::statbook::{Book, EvidenceConfig, Level};
use bb_league::stream::Seeds;
use bb_league::value::{StatRow, ValueModel};
use bb_stats::rates;
use std::io::Write;

/// Put a copy's games into one book.
fn add(whole: &mut Book, copy: &Book) {
    whole.games += copy.games;
    whole.env.add(&copy.env);
    for (k, n) in &copy.team_games {
        *whole.team_games.entry(*k).or_default() += n;
    }
    for (k, line) in &copy.bat {
        whole.bat.entry(*k).or_default().add(line);
    }
    for (k, line) in &copy.pit {
        whole.pit.entry(*k).or_default().add(line);
    }
    for (k, line) in &copy.fld {
        whole.fld.entry(*k).or_default().add(line);
    }
    bb_league::parks::add(&mut whole.grounds, &copy.grounds);
}

/// For each `model_sd`: the public view's weight on a regular's season, what results add to
/// or take from his Value, and how far asking prices move.
fn effects(l: &League) {
    let (lens, money, cfg) = (l.lens(), MoneyConfig::default(), EvidenceConfig::default());
    let evidence = l.stat_evidence(&cfg);
    let teams = l.teams.len() as u16;
    let plain = Market::new(&lens, teams, &ValueModel::first(), &money);
    for sd in [0.0, 3.0, 5.0, 6.0, 7.0, 8.0, 10.0, 12.0] {
        let rows = evidence
            .iter()
            .map(|r| {
                (
                    r.player,
                    StatRow {
                        model_var: sd * sd,
                        ..r.stat_row()
                    },
                )
            })
            .collect();
        let model = ValueModel::first().with_evidence(rows, cfg.cap);
        let market = Market::new(&lens, teams, &model, &money);
        for (name, least) in [
            ("hitters", 400.0),
            ("starters", 350.0),
            ("relievers", 120.0),
        ] {
            let regulars: Vec<_> = evidence
                .iter()
                .filter(|r| {
                    let role = l.people[&r.player].player.role;
                    let group = match role {
                        Role::SP => "starters",
                        Role::RP => "relievers",
                        _ => "hitters",
                    };
                    group == name && r.sample >= least
                })
                .map(|r| (r.player, lens.view(PUBLIC, r.player)))
                .collect();
            let n = regulars.len().max(1) as f64;
            let mut weights: Vec<f64> = regulars.iter().map(|x| model.stat_weight(&x.1)).collect();
            weights.sort_by(f64::total_cmp);
            let adjust: Vec<f64> = regulars.iter().map(|x| model.stat_adjust(&x.1)).collect();
            let spread = (adjust.iter().map(|a| a * a).sum::<f64>() / n).sqrt();
            let capped = adjust.iter().filter(|a| a.abs() > cfg.cap - 1e-9).count();
            let moves: Vec<f64> = regulars
                .iter()
                .map(|x| {
                    (market.ask(x.0, &money) as f64 - plain.ask(x.0, &money) as f64)
                        / MILLION as f64
                })
                .collect();
            let mean = moves.iter().map(|m| m.abs()).sum::<f64>() / n;
            let most = moves.iter().fold(0.0f64, |a, m| a.max(m.abs()));
            let at = |q: f64| 100.0 * weights.get((q * n) as usize).copied().unwrap_or(0.0);
            println!(
                "  sd {sd}: {name:9} {:3} regulars, weight {:.1}% to {:.1}% (middle {:.1}%), Value moves {spread:.2} runs (sd), {capped} at the cap, asks move ${mean:.2}M on average, ${most:.2}M at most",
                regulars.len(),
                at(0.05),
                at(0.95),
                at(0.5)
            );
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let seed: u64 = args[1].parse().expect("a league seed");
    let first: u64 = args[2].parse().expect("the first copy");
    let last: u64 = args[3].parse().expect("the last copy");
    let days: u16 = args[4].parse().expect("the league days of a copy");
    let mut out = std::fs::File::create(&args[5]).expect("the output file");
    let grades: Vec<String> = Attr::ALL
        .iter()
        .map(|a| format!("g_{}", a.name()))
        .collect();
    writeln!(
        out,
        "copy,player,club,role,value,n,batting,running,fielding,by_runs,by_fip,noise,field_luck,pitches,at,at_bip,at_runs,at_luck,throwing,on_first,scored,h,d2,d3,hr,sample,score,{}",
        grades.join(",")
    )
    .unwrap();
    let start = League::new(seed, 30, 162).expect("a league");
    let model = ValueModel::first();
    let mut whole = Book::default();
    for copy in first..=last {
        let mut l = start.clone();
        // Other games, no farm games (nothing here reads them).
        l.seeds = Seeds::new(seed * 1_000_003 + copy + 1);
        l.farm.schedule.games.clear();
        while l.day < days && l.play_day(4).expect("a league day") {}
        // The evidence with every grade known exactly.
        l.fog = FogConfig::off();
        let lens = l.lens();
        // His club at the season's end (-1: none): club-mates share a park and a defense.
        let club_of = |id| {
            l.clubs
                .iter()
                .position(|c| c.contains(&id))
                .map_or(-1, |t| t as i64)
        };
        let book = l
            .stat_book(l.season, Level::Big)
            .expect("the season's book");
        let yard = l
            .yardstick(l.season, Level::Big)
            .expect("the season's book");
        // The season score of the awards and of the Hall of Fame (runs above a spare player).
        let scores = bb_league::honors::scores(book, &yard);
        add(&mut whole, book);
        for r in l.stat_evidence(&Default::default()) {
            let role = l.people[&r.player].player.role;
            let c = yard.player(book, r.player);
            let value = lens.view(PUBLIC, r.player).value(&model);
            let (b, p) = (book.player_bat(r.player), book.player_pit(r.player));
            let field: f64 = book
                .player_fld(r.player)
                .iter()
                .map(|(pos, f)| rates::range_runs(f, *pos, &c))
                .sum();
            let field_luck: f64 = book
                .player_fld(r.player)
                .iter()
                .map(|(pos, f)| rates::range_luck(f, *pos, &c))
                .sum();
            // The variance of the runs for each plate appearance or out.
            let noise = r.noise * r.per_value_run * r.per_value_run;
            let runs = if role.is_pitcher() {
                [
                    0.0,
                    0.0,
                    0.0,
                    c.park * c.r_out * p.outs as f64 - p.r as f64,
                    rates::fip_runs_saved(&p, &c),
                ]
            } else {
                [
                    rates::park_wraa(&b, &c),
                    rates::baserunning_runs(&b, &c),
                    field,
                    0.0,
                    0.0,
                ]
            };
            // His main position: the balls in play he saw there, his range runs there and
            // their luck; and, for a catcher, the runs of the steals against him.
            let lines = book.player_fld(r.player);
            let main = lines.iter().max_by_key(|(_, f)| f.bip);
            let (at, at_bip, at_runs, at_luck) = main.map_or((0, 0, 0.0, 0.0), |(pos, f)| {
                (
                    *pos,
                    f.bip,
                    rates::range_runs(f, *pos, &c),
                    rates::range_luck(f, *pos, &c),
                )
            });
            let throwing: f64 = lines
                .iter()
                .map(|(_, f)| rates::steals_against_runs(f, &c))
                .sum();
            let on_first = rates::singles(&b) + b.bb + b.hbp;
            let person = &l.people[&r.player];
            let grades: Vec<String> = Attr::ALL
                .iter()
                .map(|a| format!("{:.2}", person.attrs.grade(*a, role)))
                .collect();
            writeln!(
                out,
                "{copy},{},{},{},{value},{},{},{},{},{},{},{noise},{field_luck},{},{at},{at_bip},{at_runs},{at_luck},{throwing},{on_first},{},{},{},{},{},{},{},{}",
                r.player,
                club_of(r.player),
                role.code(),
                r.sample,
                runs[0],
                runs[1],
                runs[2],
                runs[3],
                runs[4],
                person.player.arsenal.len(),
                b.r,
                b.h,
                b.d2,
                b.d3,
                b.hr,
                if role.is_pitcher() { p.outs } else { b.pa },
                scores.get(&r.player).copied().unwrap_or(0.0),
                grades.join(",")
            )
            .unwrap();
        }
        out.flush().unwrap();
        println!(
            "copy {copy}: {} games, {:.2} runs a team a game",
            book.games,
            yard.league.bat.r as f64 / (2 * book.games) as f64
        );
    }
    println!("all copies as one season: {} games", whole.games);
    let mut l = start;
    l.book.now[Level::Big as usize] = whole;
    effects(&l);
}
