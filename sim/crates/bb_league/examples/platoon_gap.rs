//! What each hitter of a new league did against pitchers of his own hand and of the other
//! (issue #818), as rows for `analysis/retrosheet/platoon_gap.py`, which works out the lefty/righty
//! gap the same way for this league and for the major leagues.
//! `cargo run --release --locked -p bb_league --example platoon_gap -- [days] [seed] [clubs] > gap.csv`
//! `days` are calendar days: the normal schedule has 162 games in 185 days, so clubs have days off,
//! and the farm clubs have a calendar of their own. Switch hitters are left out. No pitcher bats.
use bb_league::runner::all_threads;
use bb_league::season::League;
use bb_league::statbook::Level;
use bb_observe::Bats;
use bb_stats::game::PaSplit;

/// `PaSplit` numbers in a book's splits start after home and away.
const FIRST_PA_SPLIT: u8 = 2;

fn main() {
    let mut args = std::env::args().skip(1);
    let days: u16 = args.next().map_or(40, |a| a.parse().expect("days"));
    let seed: u64 = args.next().map_or(1, |a| a.parse().expect("seed"));
    let clubs: u16 = args.next().map_or(30, |a| a.parse().expect("clubs"));
    // Thirty clubs with 162 games are the normal league, with its divisions and schedule. Only its
    // first `days` are played.
    let mut league = League::new(seed, clubs, 162).expect("a league");
    let hands: Vec<_> = league
        .people
        .values()
        .map(|p| (p.player.id, p.player.bats))
        .collect();
    for day in 1..=days {
        if !league.play_day(all_threads()).expect("a day") {
            break;
        }
        eprintln!("day {day}");
    }
    println!("level,batter,bats,throws,k,bb,hbp,h1,h2,h3,hr,ab,sf,ibb,pa");
    for (name, level) in [("big", Level::Big), ("farm", Level::Farm)] {
        let book = &league.book.now[level as usize];
        for &(id, bats) in &hands {
            let bats = match bats {
                Bats::Left => "L",
                Bats::Right => "R",
                Bats::Switch => continue,
            };
            for (throws, split) in [("L", PaSplit::VsLeft), ("R", PaSplit::VsRight)] {
                let l = book.player_bat_split(id, FIRST_PA_SPLIT + split as u8);
                if l.pa > 0 {
                    let singles = l.h - l.d2 - l.d3 - l.hr;
                    println!(
                        "{name},{seed}-{id},{bats},{throws},{},{},{},{singles},{},{},{},{},{},{},{}",
                        l.k, l.bb, l.hbp, l.d2, l.d3, l.hr, l.ab, l.sf, l.ibb, l.pa
                    );
                }
            }
        }
    }
}
