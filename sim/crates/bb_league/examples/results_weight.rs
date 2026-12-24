//! How far a player's results differ from what his exact grades promise (stats-engine-spec
//! §8.2, `EvidenceConfig::model_sd`).
//!
//! `cargo run --release -p bb_league --example results_weight -- <league seed> <seasons> <out.csv>`
//!
//! Plays the same first season of one 30-club league several times, each time with other
//! game seeds: the same players with the same grades, other luck. What a player does again
//! in every copy, and his grades do not promise, is the part that results can teach. Writes
//! one row for each player and copy; `analysis/league/results_weight.py` reads them.

use bb_league::scout::FogConfig;
use bb_league::season::League;
use bb_league::statbook::Level;
use bb_league::stream::Seeds;
use bb_league::value::ValueModel;
use bb_stats::rates;
use std::io::Write;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let seed: u64 = args[1].parse().expect("a league seed");
    let copies: u64 = args[2].parse().expect("the number of seasons");
    let mut out = std::fs::File::create(&args[3]).expect("the output file");
    writeln!(out, "copy,player,club,role,value,n,batting,running,fielding,by_runs,by_fip,noise").unwrap();
    let start = League::new(seed, 30, 162).expect("a league");
    let model = ValueModel::first();
    for copy in 0..copies {
        let mut l = start.clone();
        // Other games, no farm games (nothing here reads them).
        l.seeds = Seeds::new(seed * 1_000_003 + copy + 1);
        l.farm.schedule.games.clear();
        while l.play_day(4).expect("a league day") {}
        // The evidence with every grade known exactly.
        l.fog = FogConfig::off();
        let lens = l.lens();
        // His club at the season's end (-1: none): club-mates share a park and a defense.
        let club_of = |id| l.clubs.iter().position(|c| c.contains(&id)).map_or(-1, |t| t as i64);
        let book = l.stat_book(l.season, Level::Big).expect("the season's book");
        let c = book.constants();
        for r in l.stat_evidence(&Default::default()) {
            let role = l.people[&r.player].player.role;
            let value = lens.view(bb_league::scout::PUBLIC, r.player).value(&model);
            let (b, p) = (book.player_bat(r.player), book.player_pit(r.player));
            let field: f64 = book.player_fld(r.player).iter().map(|(pos, f)| rates::range_runs(f, *pos, &c)).sum();
            // The variance of the runs for each plate appearance or out.
            let noise = r.noise * r.per_value_run * r.per_value_run;
            let runs = if role.is_pitcher() {
                [0.0, 0.0, 0.0, c.r_out * p.outs as f64 - p.r as f64, rates::fip_runs_saved(&p, &c)]
            } else {
                [rates::wraa(&b, &c), rates::sb_runs(&b, &c), field, 0.0, 0.0]
            };
            writeln!(out, "{copy},{},{},{},{value},{},{},{},{},{},{},{noise}", r.player, club_of(r.player), role.code(), r.sample, runs[0], runs[1], runs[2], runs[3], runs[4]).unwrap();
        }
        out.flush().unwrap();
        println!("copy {copy}: {} games, {:.2} runs a team a game", book.games, c.bat.r as f64 / (2 * book.games) as f64);
    }
}
