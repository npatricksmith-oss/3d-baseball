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
/// How many steps the child may play.
const STEPS: &str = "BBL_CRASH_TEST_STEPS";
/// What the child says when the league is open.
const OPENED: &str = "the league is open";
/// More bytes than it takes to open a league (SQLite's shared-memory file has 32 KiB).
const OPENING: f64 = 65_536.0;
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

/// The kinds of step that a kill must undo at least once.
const AIMED: [Step; 3] = [Step::Order, Step::Day, Step::Offseason];

/// What the save holds after a step of the clean run.
struct State {
    what: Step,
    mark: String,
    bytes: u64,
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
    if waiting.is_none() && (order[0] < order[1]) != league.day.is_multiple_of(2) {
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

/// Play on from the file for so many steps at most, and say after each step what is saved.
fn play_on(file: &Path, steps: usize, opened: impl FnOnce(), mut said: impl FnMut(Step, String)) {
    let (mut save, mut league) = Save::open(file).unwrap();
    opened();
    for _ in 0..steps {
        let Some((what, s, l)) = step(file, save, league) else {
            return;
        };
        (save, league) = (s, l);
        said(what, mark(&save));
    }
}

fn new_league(dir: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("bbl-crash-{}-{dir}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("league.bbl");
    let league = League::new(31, 2, 1).unwrap();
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
        let steps = std::env::var(STEPS).unwrap().parse().unwrap();
        let say = |text: String| {
            let mut out = std::io::stdout().lock();
            writeln!(out, "{text}").unwrap();
            out.flush().unwrap();
        };
        let opened = || say(OPENED.into());
        play_on(Path::new(&file), steps, opened, |_, mark| {
            say(format!("saved {mark}"));
        });
        return;
    }
    // The run that nobody kills: every state in order, the step that made it, and how many bytes
    // that step added to the write-ahead log.
    let clean = new_league("clean");
    let wal = clean.with_file_name("league.bbl-wal");
    let size = || std::fs::metadata(&wal).map_or(0, |m| m.len());
    let first = mark(&Save::open(&clean).unwrap().0);
    let mut states = vec![State {
        what: Step::Order,
        mark: first,
        bytes: 0,
    }];
    let mut before = size();
    play_on(
        &clean,
        usize::MAX,
        || (),
        |what, mark| {
            let after = size();
            // A step that closed the file began a new log.
            let bytes = after.checked_sub(before).unwrap_or(after);
            states.push(State { what, mark, bytes });
            before = after;
        },
    );
    let at = |mark: &str| states.iter().position(|s| s.mark == mark);
    let unique: BTreeSet<_> = states.iter().map(|s| &s.mark).collect();
    assert_eq!(unique.len(), states.len());

    let file = new_league("killed");
    let mut now = 0;
    // The steps that a kill undid, and how often the step was in the file already.
    let mut lost = BTreeSet::new();
    // Whether a kill came after an offseason was saved and before its restore point (#830).
    let mut missed = false;
    // The steps that a child was aimed at.
    let mut tried = BTreeSet::new();
    let (mut kills, mut after, mut stuck) = (0, 0, 0);
    // Numbers that look random and are the same every time.
    let mut random = 0x9E37_79B9_u32;
    loop {
        random ^= random << 13;
        random ^= random >> 17;
        random ^= random << 5;
        let part = f64::from(random) / f64::from(u32::MAX);
        // Room for the next step and for a part of the one after it. A child that got nowhere
        // had to write another file, so the next one gets twice the room.
        let bytes = |i: usize| states.get(i).map_or(0, |s| s.bytes) as f64;
        let room = (bytes(now + 1) + bytes(now + 2) * part).max(16_384.0) * f64::from(1 << stuck);
        // Until a kill has undone each kind of step, aim at the next step of a kind that is left:
        // the child gets room for half of it. To open the file takes some room too, so a child
        // aimed at a small step plays the step before it as well. The child before the aimed one
        // stops where that one begins.
        let from = |i: usize| i.saturating_sub(if bytes(i) > OPENING { 1 } else { 2 });
        let aim = (now + 1..states.len()).find(|&i| {
            let what = states[i].what;
            AIMED.contains(&what) && !lost.contains(&what) && !tried.contains(&i) && from(i) >= now
        });
        let aimed = aim.filter(|&i| from(i) == now);
        // After a kill has undone the offseason, the next child gets room to save it, but not for
        // the restore point, which is a copy of the whole league.
        let next = states.get(now + 1).map(|s| s.what);
        let late = !missed && next == Some(Step::Offseason) && lost.contains(&Step::Offseason);
        let (room, steps) = match (aimed, aim) {
            _ if late => (bytes(now + 1) + OPENING * f64::from(1 + stuck), 1),
            (Some(i), _) => (
                (now + 1..i).map(bytes).sum::<f64>() + bytes(i) / 2.0,
                i - now,
            ),
            (None, Some(i)) => (room, from(i) - now),
            (None, None) => (room, usize::MAX),
        };
        tried.extend(aimed);
        // `ulimit -f` counts in blocks of 512 bytes.
        let child = Command::new("sh")
            .args([
                "-c",
                "ulimit -c 0; ulimit -f \"$1\"; shift; exec \"$@\"",
                "sh",
            ])
            .arg(((room / 512.0) as u64).to_string())
            .arg(std::env::current_exe().unwrap())
            .args([NAME, "--exact", "--nocapture"])
            .env(FILE, &file)
            .env(STEPS, steps.to_string())
            .output()
            .unwrap();
        let began = now;
        let text = String::from_utf8_lossy(&child.stdout);
        // The harness begins its own line before the first one.
        for (_, mark) in text.lines().filter_map(|l| l.split_once("saved ")) {
            assert_eq!(at(mark), Some(now + 1), "the child left the clean run");
            now += 1;
        }
        if child.status.success() {
            if steps == usize::MAX {
                break;
            }
            stuck = 0;
            continue;
        }
        let signal = child.status.signal();
        let error = String::from_utf8_lossy(&child.stderr);
        assert!(signal.is_some(), "{error}");
        kills += 1;
        let (save, _) = Save::open(&file).unwrap();
        assert_eq!(save.verify().unwrap().faults, Vec::<String>::new());
        let found = at(&mark(&save)).expect("a state of the clean run");
        assert!(found == now || found == now + 1, "{found} after {now}");
        if found > now {
            after += 1;
            missed |= next == Some(Step::Offseason) && now == began;
        } else if text.contains(OPENED) {
            lost.extend(states.get(now + 1).map(|s| s.what));
        }
        now = found;
        stuck = if now > began || aimed.is_some() {
            0
        } else {
            stuck + 1
        };
        assert!(stuck < 20, "the league does not get past step {now}");
        save.close().unwrap();
    }
    println!("{kills} kills over {now} steps; lost: {lost:?}; {after} came after the commit");
    assert_eq!(now + 1, states.len());
    assert_eq!(points(&file), points(&clean));
    assert_eq!(points(&file).len(), restore::KEEP);
    // No half-written point is left either.
    let folder = restore::points(&file)[0].path.with_file_name("");
    assert_eq!(std::fs::read_dir(folder).unwrap().count(), restore::KEEP);
    for step in AIMED {
        assert!(lost.contains(&step), "no kill undid {step:?}");
    }
    assert!(
        missed,
        "no kill came between the offseason and its restore point"
    );
}
