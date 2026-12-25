//! Restore points (league-spec §9.4 item 6): the way back in a league.
//!
//! At the start of each regular season and at its end, when the offseason starts, the save
//! writes a full copy of itself into `backups/<name of the save>/` beside it and keeps the last
//! [`KEEP`]. A copy is a complete save, made with SQLite's online backup, and it appears under
//! its name only when it is whole. To go back, copy a point to a new save
//! ([`Save::copy_to`]): the league itself is never written over.
//!
//! A copy that fails never fails the day or the offseason, which is in the file already. The
//! save remembers why ([`Save::restore_fault`]), and tries again when it is next opened or next
//! writes from the same point.

use crate::save::{Save, SaveError};
use crate::season::League;
use rusqlite::{Connection, OpenFlags, OptionalExtension};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// How many restore points a league keeps [E].
pub const KEEP: usize = 3;

/// The moment of a season that a point holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Moment {
    /// Before the first day.
    Start,
    /// After the last playoff game, before the offseason.
    End,
}

impl Moment {
    const ALL: [Moment; 2] = [Moment::Start, Moment::End];

    pub fn name(self) -> &'static str {
        match self {
            Moment::Start => "start",
            Moment::End => "end",
        }
    }

    /// Where the league stands now, if a point belongs there.
    fn of(league: &League) -> Option<Moment> {
        if league.season_over() {
            Some(Moment::End)
        } else {
            (league.day == 0).then_some(Moment::Start)
        }
    }
}

/// One restore point of a league.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RestorePoint {
    pub season: i32,
    pub moment: Moment,
    pub path: PathBuf,
}

impl RestorePoint {
    /// `season-2-start`: the name of its file, which also asks for it on the command line.
    pub fn name(&self) -> String {
        file_name(self.season, self.moment)
    }
}

fn file_name(season: i32, moment: Moment) -> String {
    format!("season-{season}-{}", moment.name())
}

/// The folder with the points of the save at `file`.
fn folder(file: &Path) -> Option<PathBuf> {
    Some(file.parent()?.join("backups").join(file.file_stem()?))
}

/// The restore points of the save at `file`, the newest first. A folder that cannot be read
/// has none.
pub fn points(file: &Path) -> Vec<RestorePoint> {
    let entries = folder(file).and_then(|dir| std::fs::read_dir(dir).ok());
    let mut found: Vec<(SystemTime, RestorePoint)> = entries
        .into_iter()
        .flatten()
        .filter_map(|entry| {
            let path = entry.ok()?.path();
            let name = path.file_name()?.to_str()?.strip_suffix(".bbl")?;
            let (season, moment) = name.strip_prefix("season-")?.split_once('-')?;
            let season = season.parse().ok()?;
            let moment = Moment::ALL.into_iter().find(|m| m.name() == moment)?;
            let written = path.metadata().ok()?.modified().ok()?;
            let point = RestorePoint {
                season,
                moment,
                path,
            };
            Some((written, point))
        })
        .collect();
    // A league that went back can have older points of later seasons, so the time comes first.
    found.sort_by_key(|(written, p)| std::cmp::Reverse((*written, p.season, p.moment)));
    found.into_iter().map(|(_, point)| point).collect()
}

/// The digest chain of the last day in the save at `path`.
fn chain_of(path: &Path) -> Result<Option<Vec<u8>>, SaveError> {
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    Ok(conn
        .query_row(
            "SELECT chain FROM day_commit ORDER BY season DESC, day DESC LIMIT 1",
            [],
            |r| r.get(0),
        )
        .optional()?)
}

/// Remove a file that may not be there.
fn remove(path: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

impl Save {
    /// Write the restore point of this moment, if the league is at one and has not kept it.
    pub(crate) fn keep_restore_point(&mut self, league: &League) {
        if let Some(moment) = Moment::of(league) {
            let kept = self.write_point(league.season, moment);
            self.restore_fault = kept.err().map(|e| e.to_string());
        }
    }

    /// Write the point that a program did not get to when it stopped just after the last day or
    /// the offseason was saved (#830). This comes before any new change, so the point holds what
    /// it would have held. A league without points gets its first one when it plays on.
    pub(crate) fn keep_missed_point(&mut self, league: &League) {
        let file = self.conn().path().map(PathBuf::from);
        if file.is_some_and(|f| !points(&f).is_empty()) {
            self.keep_restore_point(league);
        }
    }

    fn write_point(&self, season: i32, moment: Moment) -> Result<(), SaveError> {
        let Some(file) = self.conn().path().map(PathBuf::from) else {
            return Ok(());
        };
        let Some(dir) = folder(&file) else {
            return Ok(());
        };
        let path = dir.join(file_name(season, moment) + ".bbl");
        // The same day of the same league is kept already. (A file that cannot be read, or one
        // from an older league with this name, is written again.)
        if path.exists() && matches!(chain_of(&path), Ok(Some(c)) if c[..] == self.chain()[..]) {
            return Ok(());
        }
        std::fs::create_dir_all(&dir)?;
        let part = dir.join("new.part");
        let journal = dir.join("new.part-journal");
        let written = remove(&part)
            .and_then(|()| remove(&journal))
            .map_err(SaveError::from)
            .and_then(|()| self.copy_to(&part))
            .and_then(|()| {
                let copy = Connection::open(&part)?;
                // A person may have begun the first game before the point was due. The point is
                // from before it (nothing else changes while a game waits).
                let tx = copy.unchecked_transaction()?;
                crate::live_game::clear(&tx)?;
                tx.commit()?;
                // One file with no write-ahead log beside it, so that it can be moved and read
                // as it is.
                copy.pragma_update(None, "journal_mode", "DELETE")?;
                copy.close().map_err(|(_, e)| SaveError::Sqlite(e))
            })
            .and_then(|()| Ok(std::fs::rename(&part, &path)?));
        if written.is_err() {
            // The reason of the first fault is the one to tell.
            let _ = remove(&part).and_then(|()| remove(&journal));
        }
        written?;
        for old in points(&file).into_iter().skip(KEEP) {
            remove(&old.path)?;
        }
        Ok(())
    }

    /// Why the last restore point could not be written; the league itself is saved. `None`: it
    /// was written, or none was due.
    pub fn restore_fault(&self) -> Option<&str> {
        self.restore_fault.as_deref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::live_game::LiveGame;
    use crate::offseason::OffConfig;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("bbl-restore-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("My league.bbl")
    }

    fn names(file: &Path) -> Vec<String> {
        points(file).iter().map(RestorePoint::name).collect()
    }

    #[test]
    fn a_league_keeps_its_last_three_starts_and_ends_and_can_go_back() {
        // A league at the start of season 2 (`statstore` tests), with an older point.
        let file = temp("points");
        let fixture = std::fs::read("tests/fixtures/scorer-v1.bbl.zst").unwrap();
        std::fs::write(&file, zstd::decode_all(&fixture[..]).unwrap()).unwrap();
        let old = folder(&file).unwrap().join("season-1-end.bbl");
        std::fs::create_dir_all(old.parent().unwrap()).unwrap();
        std::fs::write(&old, "an older point").unwrap();
        let (mut save, mut league) = Save::open(&file).unwrap();
        let start = save.state_digest().unwrap();
        while save.advance_day(&mut league, 4).unwrap() {}
        assert_eq!(
            names(&file),
            ["season-2-end", "season-2-start", "season-1-end"]
        );
        let end = save.state_digest().unwrap();
        save.offseason(&mut league, &OffConfig::default()).unwrap();
        assert_eq!(save.restore_fault(), None);
        assert_eq!(
            names(&file),
            ["season-3-start", "season-2-end", "season-2-start"]
        );
        let states = [save.state_digest().unwrap(), end, start];
        for (point, state) in points(&file).iter().zip(states) {
            // Going back makes another league, with no points of its own yet.
            let back = file.with_file_name(point.name() + " again.bbl");
            let (copy, _) = Save::open_read_only(&point.path).unwrap();
            copy.copy_to(&back).unwrap();
            copy.close().unwrap();
            let (again, l) = Save::open(&back).unwrap();
            assert_eq!(
                (l.season, Moment::of(&l)),
                (point.season, Some(point.moment))
            );
            assert_eq!(again.state_digest().unwrap(), state);
            assert_eq!(again.verify().unwrap().faults, Vec::<String>::new());
            assert_eq!(names(&back), Vec::<String>::new());
        }
        // Nothing but the points is left in the folder.
        let left = std::fs::read_dir(old.parent().unwrap()).unwrap().count();
        assert_eq!(left, KEEP);
    }

    #[test]
    fn a_point_that_a_stopped_program_missed_is_made_when_the_league_opens() {
        let file = temp("missed");
        let fixture = std::fs::read("tests/fixtures/scorer-v1.bbl.zst").unwrap();
        std::fs::write(&file, zstd::decode_all(&fixture[..]).unwrap()).unwrap();
        let (mut save, mut league) = Save::open(&file).unwrap();
        while save.advance_day(&mut league, 4).unwrap() {}
        save.offseason(&mut league, &OffConfig::default()).unwrap();
        let start = save.state_digest().unwrap();
        save.close().unwrap();
        // The offseason was saved, but the program stopped before it wrote the point.
        std::fs::remove_file(&points(&file)[0].path).unwrap();
        assert_eq!(names(&file), ["season-2-end", "season-2-start"]);
        // To look at the league writes nothing.
        Save::open_read_only(&file).unwrap().0.close().unwrap();
        assert_eq!(names(&file).len(), 2);
        // The first thing the person does is a change to a lineup. The point is from before it.
        let (mut save, mut league) = Save::open(&file).unwrap();
        let order = league.lineups[0].order;
        let right = bb_observe::Hand::Right;
        let changed = save.edit_lineup(&mut league, 0, order[0], order[1], false, right);
        assert!(changed.unwrap());
        assert_ne!(save.state_digest().unwrap(), start);
        assert!(save.advance_day(&mut league, 4).unwrap());
        assert_eq!(
            names(&file),
            ["season-3-start", "season-2-end", "season-2-start"]
        );
        let (point, _) = Save::open_read_only(&points(&file)[0].path).unwrap();
        assert_eq!(point.state_digest().unwrap(), start);
    }

    #[test]
    fn a_fault_does_not_stop_the_league() {
        let file = temp("faults");
        let mut league = League::new(22, 2, 1).unwrap();
        let mut save = Save::create(&file, &league).unwrap();
        // Something stands where the folder must be.
        let backups = file.with_file_name("backups");
        std::fs::write(&backups, "in the way").unwrap();
        assert!(save.advance_day(&mut league, 4).unwrap());
        assert!(save.restore_fault().is_some());
        // The next day has no point of its own, so there is nothing to say.
        assert!(save.advance_day(&mut league, 4).unwrap());
        assert_eq!(save.restore_fault(), None);
        assert_eq!(names(&file), Vec::<String>::new());
    }

    #[test]
    fn a_point_is_from_before_a_game_that_waits() {
        let file = temp("waiting");
        let league = League::new(22, 2, 1).unwrap();
        let mut save = Save::create(&file, &league).unwrap();
        let game = LiveGame {
            season: 1,
            game_id: 100_001,
            club: 0,
            orders: String::new(),
            played: 3,
            digest: [7; 32],
            inning: 1,
            top: true,
            runs: [0, 0],
            over: false,
        };
        save.begin_game(&game, "test").unwrap();
        save.keep_restore_point(&league);
        assert_eq!(save.restore_fault(), None);
        assert_eq!(save.live_game().unwrap(), Some(game));
        let (point, _) = Save::open_read_only(&points(&file)[0].path).unwrap();
        assert_eq!(point.live_game().unwrap(), None);
        assert_eq!(point.state_digest().unwrap(), save.state_digest().unwrap());
    }

    #[test]
    fn a_point_is_written_once_for_each_league() {
        let file = temp("once");
        let league = League::new(22, 2, 1).unwrap();
        let mut save = Save::create(&file, &league).unwrap();
        save.keep_restore_point(&league);
        assert_eq!(names(&file), ["season-1-start"]);
        let point = &points(&file)[0].path;
        let kept = std::fs::read(point).unwrap();
        // What is changed on the same day does not change the point.
        save.set_my_club(1).unwrap();
        save.keep_restore_point(&league);
        assert!(std::fs::read(point).unwrap() == kept);
        // A damaged point is made again, and so is one of an older league with this name.
        std::fs::write(point, "not a save").unwrap();
        std::fs::write(point.with_file_name("new.part"), "left by a crash").unwrap();
        save.keep_restore_point(&league);
        assert_eq!(save.restore_fault(), None);
        let chain = save.chain();
        assert_eq!(chain_of(point).unwrap().unwrap(), chain);
        save.close().unwrap();
        std::fs::remove_file(&file).unwrap();
        let other = League::new(23, 2, 1).unwrap();
        let mut save = Save::create(&file, &other).unwrap();
        save.keep_restore_point(&other);
        assert_ne!(save.chain(), chain);
        assert_eq!(chain_of(point).unwrap().unwrap(), save.chain());
    }
}
