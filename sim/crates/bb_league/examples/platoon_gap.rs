//! What each hitter of a new league did against pitchers of his own hand and of the other
//! (issue #818), as rows for `analysis/retrosheet/platoon_gap.py`, which works out the lefty/righty
//! gap the same way for this league and for the major leagues.
//! `cargo run --release --locked -p bb_league --example platoon_gap -- [days] [seed] [clubs] > gap.csv`
//! `days` are calendar days: the normal schedule has 162 games in 185 days, so clubs have days off,
//! and the farm clubs have a calendar of their own. Switch hitters are left out. No pitcher bats.
//! The last twelve columns are his balls in play by launch angle (`bb_stats::line::trajectory`):
//! for ground balls, line drives, flies and pop-ups, how many, hits that stayed in the park, and
//! home runs (issue #831). They come from the day's game logs and are checked against the book.
use bb_league::runner::{all_threads, par_map};
use bb_league::schedule::is_farm;
use bb_league::season::League;
use bb_league::statbook::Level;
use bb_observe::Bats;
use bb_schema::cfg::RosterEntry;
use bb_schema::ev::{self, FairFoul, HalfInning, PlayRecord, Substitution};
use bb_schema::log::{self, LogError};
use bb_stats::game::PaSplit;
use bb_stats::line::trajectory;
use bb_stats::scorer::{Outcome, ScorerOptions, score_play_with_options};
use std::collections::{BTreeMap, BTreeSet};

/// `PaSplit` numbers in a book's splits start after home and away.
const FIRST_PA_SPLIT: u8 = 2;

/// Balls in play, hits that stayed in the park and home runs, for each kind of batted ball.
type Kinds = [[u32; 3]; 4];
/// Whether the hitter's level is the farm, the hitter, whether the pitcher is left-handed.
type Key = (bool, u32, bool);

/// The pitcher's fielder id on each side (`(side << 8) | 0x80 | position`).
fn pitcher_of(side: usize) -> u16 {
    ((side as u16) << 8) | 0x81
}

/// Who is who in a game as it goes: the men behind the batters' and the two pitchers' ids.
#[derive(Default)]
struct Men {
    left: BTreeMap<u32, bool>,
    now: BTreeMap<u16, u32>,
}

impl Men {
    fn start(&mut self, side: usize, e: RosterEntry) {
        self.left
            .insert(e.player_id(), e.throws() == bb_schema::Hand::Left);
        if e.agent_id() != 0 && e.batting_order() > 0 {
            self.now.insert(e.agent_id(), e.player_id());
        }
        // The starting pitcher is listed with a fielder id, a reliever with none.
        if e.position().0 == 1 && e.field_agent_id() != 0 {
            self.now.insert(pitcher_of(side), e.player_id());
        }
    }

    fn change(&mut self, s: Substitution) {
        let side = usize::from(s.in_agent() >> 8) & 1;
        if s.batting_slot() > 0 {
            let agent = ((side as u16) << 8) | u16::from(s.batting_slot());
            self.now.insert(agent, s.in_player());
        }
        if s.position().0 == 1 {
            self.now.insert(pitcher_of(side), s.in_player());
        }
    }
}

/// One finished ball in play: launch angle in degrees. A caught foul is one, as in the books.
fn ball_in_play(play: PlayRecord) -> Option<f64> {
    let events = play.events()?;
    let live = events
        .iter()
        .filter_map(|e| e.body_as_batted_ball_ruling())
        .any(|r| r.fair_foul() == FairFoul::Fair || r.caught());
    let ball = events.iter().find_map(|e| e.body_as_batted_ball())?;
    live.then(|| ball.launch_angle_rad().to_degrees())
}

fn kinds_of_game(game: u32, bytes: &[u8]) -> Result<BTreeMap<Key, Kinds>, LogError> {
    let view = log::read(bytes)?;
    let mut men = Men::default();
    if let Some(cfg) = view.header.config() {
        for (side, team) in [cfg.away(), cfg.home()].into_iter().enumerate() {
            for e in team.and_then(|t| t.roster()).into_iter().flatten() {
                men.start(side, e);
            }
        }
    }
    let mut out: BTreeMap<Key, Kinds> = BTreeMap::new();
    // The batting side and the outs.
    let (mut side, mut outs) = (0usize, 0u32);
    for play in &view.plays {
        let Some(events) = play.events() else {
            continue;
        };
        for s in events.iter().filter_map(|e| e.body_as_substitution()) {
            men.change(s);
        }
        let start = events.iter().find_map(|e| e.body_as_half_inning_started());
        // A record that ends one half and starts the next has its pitch in the first; the
        // first record of a game starts its own half.
        let ends = events
            .iter()
            .any(|e| e.body_type() == ev::EventBody::HalfInningEnded);
        let set = |side: &mut usize, outs: &mut u32| {
            if let Some(h) = start {
                *side = usize::from(h.half() != HalfInning::Top);
                *outs = 0;
            }
        };
        if !ends {
            set(&mut side, &mut outs);
        }
        let ruling = score_play_with_options(*play, outs, ScorerOptions::default());
        if let (Some(ruling), Some(launch)) = (ruling, ball_in_play(*play)) {
            let batter = men.now[&ruling.batter];
            let left = men.left[&men.now[&pitcher_of(1 - side)]];
            let cell =
                &mut out.entry((is_farm(game), batter, left)).or_default()[trajectory(launch)];
            cell[0] += 1;
            match ruling.outcome {
                Outcome::Hit(4) => cell[2] += 1,
                Outcome::Hit(_) => cell[1] += 1,
                _ => {}
            }
        }
        outs += events
            .iter()
            .filter(|e| e.body_type() == ev::EventBody::RunnerOut)
            .count() as u32;
        if ends {
            set(&mut side, &mut outs);
        }
    }
    Ok(out)
}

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
    let mut kinds: BTreeMap<Key, Kinds> = BTreeMap::new();
    // On a day without games the league keeps the logs of the last day that had some.
    let mut read = BTreeSet::new();
    let mut odd = Vec::new();
    for day in 1..=days {
        if !league.play_day(all_threads()).expect("a day") {
            break;
        }
        let mut logs = league.day_logs.clone();
        logs.retain(|(id, _)| read.insert(*id));
        for game in par_map(&logs, all_threads(), |(id, bytes)| {
            kinds_of_game(*id, bytes).expect("a finished game has a readable log")
        }) {
            for (key, k) in game {
                let sum = kinds.entry(key).or_default();
                for (a, b) in sum.iter_mut().flatten().zip(k.iter().flatten()) {
                    *a += b;
                }
            }
        }
        eprintln!("day {day}");
    }
    println!(
        "level,batter,bats,throws,k,bb,hbp,h1,h2,h3,hr,ab,sf,ibb,pa,gb,gb_h,gb_hr,ld,ld_h,ld_hr,fb,fb_h,fb_hr,pu,pu_h,pu_hr"
    );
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
                    let key = (level == Level::Farm, id, throws == "L");
                    let k = kinds.get(&key).copied().unwrap_or_default();
                    // The books counted the same balls and the same hits.
                    let hits: u32 = k.iter().map(|x| x[1] + x[2]).sum();
                    let homers: u32 = k.iter().map(|x| x[2]).sum();
                    if (k.map(|x| x[0]), hits, homers) != ([l.gb, l.ld, l.fb, l.pu], l.h, l.hr) {
                        odd.push(key);
                    }
                    let balls: String = k.iter().flatten().map(|n| format!(",{n}")).collect();
                    let singles = l.h - l.d2 - l.d3 - l.hr;
                    println!(
                        "{name},{seed}-{id},{bats},{throws},{},{},{},{singles},{},{},{},{},{},{},{}{balls}",
                        l.k, l.bb, l.hbp, l.d2, l.d3, l.hr, l.ab, l.sf, l.ibb, l.pa
                    );
                }
            }
        }
    }
    // After the rows, so that a long run is not lost.
    assert!(
        odd.is_empty(),
        "{} rows differ from the books: {odd:?}",
        odd.len()
    );
}
