//! Check every outing in a save, including previous seasons. Use each farm game's
//! own roster, since a trade or call-up can change the number of pitchers later.
//! cargo run --release -p bb_league --example farm_outings -- <save.bbl>
use bb_game::manager::EMERGENCY_PITCHES;
use bb_league::schedule::{is_farm, is_playoff};
use rusqlite::{Connection, OpenFlags};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
struct Totals {
    games: usize,
    outings: usize,
    max_pitches: u32,
    over_limit: usize,
    unused: BTreeMap<usize, usize>,
}

fn main() {
    let path = std::env::args()
        .nth(1)
        .expect("usage: farm_outings <save.bbl>");
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    let mut query = db.prepare(
        "SELECT season, game_id, log FROM game_result LEFT JOIN game_log USING (season, game_id)
         ORDER BY season, game_id",
    ).unwrap();
    let mut rows = query.query([]).unwrap();
    let mut totals = BTreeMap::new();
    while let Some(row) = rows.next().unwrap() {
        let season: i32 = row.get(0).unwrap();
        let id: u32 = row.get(1).unwrap();
        let compressed: Vec<u8> = row.get(2).expect("missing game log");
        let bytes = zstd::decode_all(&compressed[..]).unwrap();
        let log = bb_schema::log::read(&bytes).unwrap();
        assert_eq!(log.header.game_id(), id);
        let config = log.header.config().unwrap();
        let category = if is_farm(id) {
            "farm"
        } else if is_playoff(id) {
            "playoff"
        } else {
            "regular"
        };
        let total = totals
            .entry((season, category))
            .or_insert_with(Totals::default);
        total.games += 1;
        let score = bb_stats::box_score(&bytes).unwrap();
        for (side, team) in [config.away(), config.home()].into_iter().enumerate() {
            let mut available: BTreeSet<_> = team
                .unwrap()
                .roster()
                .unwrap()
                .iter()
                .filter(|p| p.position().0 == 1)
                .map(|p| p.player_id())
                .collect();
            assert!(!score.pitching[side].is_empty());
            for p in &score.pitching[side] {
                assert!(
                    available.remove(&p.player_id),
                    "unexpected pitcher in game {id}"
                );
                total.outings += 1;
                total.max_pitches = total.max_pitches.max(p.pitches);
                if p.pitches > EMERGENCY_PITCHES {
                    total.over_limit += 1;
                    println!(
                        "game {id}, player {} threw {} pitches",
                        p.player_id, p.pitches
                    );
                }
            }
            if is_farm(id) {
                *total.unused.entry(available.len()).or_default() += 1;
                if available.is_empty() {
                    println!("game {id}, side {side} used its last pitcher");
                }
            }
        }
    }
    assert!(!totals.is_empty());
    for ((season, category), t) in &totals {
        println!(
            "season {season} {category}: {} games, {} outings, max {} pitches, {} over {EMERGENCY_PITCHES}",
            t.games, t.outings, t.max_pitches, t.over_limit
        );
        if !t.unused.is_empty() {
            println!(
                "  unused pitchers per farm side (number: frequency): {:?}",
                t.unused
            );
        }
    }
    assert!(
        totals
            .values()
            .all(|t| t.over_limit == 0 && !t.unused.contains_key(&0))
    );
}
