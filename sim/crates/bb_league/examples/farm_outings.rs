//! Scratch check (2026-12-16): how many pitches do farm-game pitchers throw, and who.
//! cargo run --release -p bb_league --example farm_outings -- <save.bbl>
use bb_league::save::Save;
use std::collections::BTreeMap;

fn main() {
    let path = std::env::args().nth(1).expect("usage: farm_outings <save.bbl>");
    let (save, l) = Save::open_read_only(std::path::Path::new(&path)).expect("open save");
    let mut starts: Vec<u32> = Vec::new();
    let mut rel: Vec<u32> = Vec::new();
    let mut worst: Vec<(u32, u32, u32, usize, bool, u32, usize)> = Vec::new();
    let mut used: BTreeMap<usize, u32> = BTreeMap::new();
    let mut n = 0;
    for g in &l.farm.games {
        let Ok(b) = save.box_score(g.game_id) else { continue };
        n += 1;
        for s in 0..2 {
            let club = if s == 0 { g.away } else { g.home } as usize;
            *used.entry(b.pitching[s].len()).or_default() += 1;
            for p in &b.pitching[s] {
                if p.starter { starts.push(p.pitches) } else { rel.push(p.pitches) }
                if p.pitches > 110 {
                    let farm_p = l.farm_players(club as u16).iter().filter(|id| l.people[id].player.role.is_pitcher()).count();
                    worst.push((p.pitches, g.game_id, g.day as u32, club, p.starter, p.outs, farm_p));
                }
            }
            let _ = club;
        }
        let _ = g.innings;
    }
    println!("{n} farm games read; pitchers per side-game: {used:?}");
    let hist = |v: &Vec<u32>| { let mut h = [0u32; 8]; for &p in v { h[((p / 25) as usize).min(7)] += 1; } h };
    println!("starters {} pitch bands (0-24,25-49,...,175+): {:?}", starts.len(), hist(&starts));
    println!("relievers {} pitch bands: {:?}", rel.len(), hist(&rel));
    worst.sort_by_key(|w| std::cmp::Reverse(w.0));
    println!("{} outings over 110 pitches. worst:", worst.len());
    for w in worst.iter().take(25) {
        println!("  {} pitches game {} day {} club {} starter {} outs {} (club farm pitchers now {})", w.0, w.1, w.2, l.teams[w.3].abbr, w.4, w.5, w.6);
    }
    let starter_over = worst.iter().filter(|w| w.4).count();
    println!("of those, starters {starter_over}, relievers {}", worst.len() - starter_over);
    let mut by_pitchers: BTreeMap<usize, usize> = BTreeMap::new();
    for c in 0..l.teams.len() { let n = l.farm_players(c as u16).iter().filter(|id| l.people[id].player.role.is_pitcher()).count(); *by_pitchers.entry(n).or_default() += 1; }
    println!("farm pitchers per club (count of clubs): {by_pitchers:?}");
}
