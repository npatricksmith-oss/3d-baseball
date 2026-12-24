//! The crash test of league-spec §9.8 item 3: a league is killed in the middle of a write again
//! and again, and it must come out as the league that nobody killed.
//!
//! The parent test starts this same test program as a child that plays the league from its file.
//! The child may write each file only up to a chosen size, and the system kills it at the write
//! that goes past it. That can be a half-written day, front-office change, pitch of a managed
//! game, offseason, clean-up of the write-ahead log or restore point. Then the parent opens the
//! file. It must hold the last thing that the child said was saved, or the one it was saving.
#![cfg(unix)]

use bb_league::live_game::LiveGame;
use bb_league::offseason::OffConfig;
use bb_league::restore;
use bb_league::save::Save;
use bb_league::season::League;
use bb_observe::Hand;
use std::collections::BTreeSet;
use std::io::Write as _;
use std::os::unix::process::ExitStatusExt as _;
use std::path::{Path, PathBuf};
use std::process::Command;

const FILE: &str = "BBL_CRASH_TEST_FILE";
const NAME: &str = "a_league_killed_in_the_middle_of_its_writes_ends_the_same";
/// Pitches of the managed game that are kept one by one.
const KEPT: u32 = 3;
const CLUB: u16 = 0;

/// What one write saved.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Step {
    Order,
    Pitch,
    Day,
    Offseason,
}

/// Where a save stands: its state, and the pitches of the game in progress.
fn mark(save: &Save) -> String {
    let digest = save.state_digest().unwrap();
    let digest: String = digest.iter().map(|b| format!("{b:02x}")).collect();
    let pitches = save.live_game().unwrap().map_or(0, |g| g.played);
    format!("{digest}-{pitches}")
}

/// Do the next thing in this league. What that is follows from the save alone, so a league that
/// was killed goes on with the thing it lost. `None`: the second season has begun.
fn step(file: &Path, mut save: Save, mut league: League) -> Option<(Step, Save, League)> {
    if league.season == 2 && league.day == 1 {
        return None;
    }
    if league.season_over() {
        save.offseason(&mut league, &OffConfig::default()).unwrap();
        return Some((Step::Offseason, save, league));
    }
    let waiting = save.live_game().unwrap();
    // The first two men of the order change places every day.
    let order = league.lineups[usize::from(CLUB)].order;
    if waiting.is_none() && (order[0] < order[1]) != (league.day % 2 == 0) {
        let changed = save.edit_lineup(&mut league, CLUB, order[0], order[1], false, Hand::Right);
        assert!(changed.unwrap());
        return Some((Step::Order, save, league));
    }
    if league.day != 1 {
        assert!(save.advance_day(&mut league, 4).unwrap());
        return Some((Step::Day, save, league));
    }
    // On day 2 a person manages his club's game.
    let next = league.next_game_of(CLUB).unwrap().unwrap();
    let game = waiting.unwrap_or(LiveGame {
        season: league.season,
        game_id: next.game_id,
        club: CLUB,
        orders: "[]".into(),
        played: 0,
        digest: [7; 32],
        inning: 1,
        top: true,
        runs: [0, 0],
        over: false,
    });
    if game.played == KEPT {
        let orders = game.orders.clone();
        let play = |game: &mut bb_game::game::Game| {
            while game.step_action().is_some() {}
            true
        };
        assert!(
            save.advance_managed_day(&mut league, 4, orders, &play)
                .unwrap()
        );
        return Some((Step::Day, save, league));
    }
    if game.played == 0 {
        save.begin_game(&game, "test").unwrap();
    }
    // An open save locks its file, and each pitch opens the file for itself.
    save.close().unwrap();
    let game = LiveGame {
        played: game.played + 1,
        ..game
    };
    Save::keep_game(file, &game, "test").unwrap();
    let (save, league) = Save::open(file).unwrap();
    Some((Step::Pitch, save, league))
}

/// Play on from the file, and say after each step what is saved.
fn play_on(file: &Path, mut said: impl FnMut(Step, String)) {
    let (mut save, mut league) = Save::open(file).unwrap();
    while let Some((what, s, l)) = step(file, save, league) {
        (save, league) = (s, l);
        said(what, mark(&save));
    }
}

fn new_league(dir: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("bbl-crash-{}-{dir}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("league.bbl");
    let league = League::new(31, 2, 2).unwrap();
    Save::create(&file, &league).unwrap().close().unwrap();
    file
}

/// The restore points of a finished run, each with the state it holds.
fn points(file: &Path) -> Vec<(String, String)> {
    let state = |p: &restore::RestorePoint| {
        let (save, _) = Save::open_read_only(&p.path).unwrap();
        assert_eq!(save.verify().unwrap().faults, Vec::<String>::new());
        (p.name(), mark(&save))
    };
    let mut all: Vec<_> = restore::points(file).iter().map(state).collect();
    all.sort();
    all
}

#[test]
fn a_league_killed_in_the_middle_of_its_writes_ends_the_same() {
    if let Some(file) = std::env::var_os(FILE) {
        // This is the child. `println!` would go to the test harness.
        play_on(Path::new(&file), |_, mark| {
            let mut out = std::io::stdout().lock();
            writeln!(out, "saved {mark}").unwrap();
            out.flush().unwrap();
        });
        return;
    }
    // The run that nobody kills: every state in order, and the step that made it.
    let clean = new_league("clean");
    let mut states = vec![(None, mark(&Save::open(&clean).unwrap().0))];
    play_on(&clean, |what, mark| states.push((Some(what), mark)));
    let at = |mark: &str| states.iter().position(|(_, m)| m == mark);
    let unique: BTreeSet<_> = states.iter().map(|(_, m)| m).collect();
    assert_eq!(unique.len(), states.len());

    let file = new_league("killed");
    let mut now = 0;
    // The steps that a kill undid, and how often the step was in the file already.
    let mut lost = BTreeSet::new();
    let (mut kills, mut after) = (0, 0);
    // Sizes from 16 KB to 2 MB, in an order that looks random and is the same every time.
    let mut random = 0x9E37_79B9_u32;
    loop {
        random ^= random << 13;
        random ^= random >> 17;
        random ^= random << 5;
        // `ulimit -f` counts in blocks of 512 bytes. After enough kills the run may end.
        let blocks = (32.0 * 2f64.powf(7.0 * f64::from(random) / f64::from(u32::MAX))) as u32;
        let limit = if kills < 16 {
            blocks.to_string()
        } else {
            "unlimited".into()
        };
        let child = Command::new("sh")
            .args([
                "-c",
                "ulimit -c 0; ulimit -f \"$1\"; shift; exec \"$@\"",
                "sh",
            ])
            .arg(limit)
            .arg(std::env::current_exe().unwrap())
            .args([NAME, "--exact", "--nocapture"])
            .env(FILE, &file)
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&child.stdout);
        // The harness begins its own line before the first one.
        for mark in text.lines().filter_map(|l| Some(l.split_once("saved ")?.1)) {
            assert_eq!(at(mark), Some(now + 1), "the child left the clean run");
            now += 1;
        }
        if child.status.success() {
            break;
        }
        let signal = child.status.signal();
        assert!(
            signal.is_some(),
            "{}",
            String::from_utf8_lossy(&child.stderr)
        );
        kills += 1;
        let (save, _) = Save::open(&file).unwrap();
        assert_eq!(save.verify().unwrap().faults, Vec::<String>::new());
        let found = at(&mark(&save)).expect("a state of the clean run");
        assert!(found == now || found == now + 1, "{found} after {now}");
        if found > now {
            after += 1;
        } else {
            lost.extend(states[now + 1].0);
        }
        now = found;
        save.close().unwrap();
    }
    assert_eq!(now + 1, states.len());
    assert_eq!(points(&file), points(&clean));
    assert_eq!(points(&file).len(), restore::KEEP);
    let folder = restore::points(&file)[0].path.with_file_name("");
    assert_eq!(std::fs::read_dir(folder).unwrap().count(), restore::KEEP);
    println!(
        "{kills} kills over {} steps; lost: {lost:?}; {after} came after the commit",
        now
    );
    assert!(
        lost.contains(&Step::Day) && lost.contains(&Step::Offseason),
        "{lost:?}"
    );
}
