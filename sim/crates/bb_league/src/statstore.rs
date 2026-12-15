//! The statistics in the league save (stats-engine-spec §6): two cache tables.
//!
//! Statistics follow from the event logs (league-spec §9.2), so they are a **cache**: the
//! tables are named `cache_*`, they are in no digest and under no seal, and they can be
//! deleted. What keeps them honest is [`verify`], which makes every season's statistics
//! again from the stored logs and compares them row for row (league-spec §9.8 item 4).
//!
//! - `cache_stat_line`: one row for each season, level, player and club he played for. The
//!   row holds his batting and pitching totals and splits and his fielding lines
//!   ([`Book::row`]).
//! - `cache_stat_env`: one row for each season and level: the games counted and the league's
//!   run environment ([`Book::env_row`]).
//!
//! **Written** with each league day, in the day's transaction: the rows of the players who
//! played that day. **Read** when a save is opened: the finished seasons' totals come from
//! the cache (the season in progress is made again from its logs, as the season lines of the
//! league are). A season whose cache is missing or short is made again from its logs then,
//! which is also how a save from before this module gets its statistics: **the save's layout
//! version does not change** (the tables are made if they are not there).

use crate::player::{PlayerId, TeamId};
use crate::save::{Save, SaveError};
use crate::schedule::is_farm;
use crate::season::{GameRecord, League};
use crate::statbook::{Book, Level, PastSeason, StatBook};
use rusqlite::{Connection, OptionalExtension, params};
use std::collections::BTreeMap;
use std::sync::Arc;

const TABLES: &str = "
CREATE TABLE IF NOT EXISTS cache_stat_line (season INTEGER NOT NULL, level INTEGER NOT NULL, player_id INTEGER NOT NULL, team INTEGER NOT NULL, line BLOB NOT NULL, PRIMARY KEY (season, level, player_id, team)) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS cache_stat_env (season INTEGER NOT NULL, level INTEGER NOT NULL, games INTEGER NOT NULL, env BLOB NOT NULL, PRIMARY KEY (season, level)) WITHOUT ROWID;
";

fn damaged(why: &'static str) -> SaveError {
    SaveError::Damaged(why.to_string())
}

fn has_tables(conn: &Connection) -> Result<bool, SaveError> {
    let n: i64 = conn.query_row("SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name IN ('cache_stat_line', 'cache_stat_env')", [], |r| r.get(0))?;
    Ok(n == 2)
}

/// Write every row of one season's book at one level, in place of what is stored.
fn write_book(conn: &Connection, season: i32, level: Level, book: &Book) -> Result<(), SaveError> {
    conn.execute("DELETE FROM cache_stat_line WHERE season = ?1 AND level = ?2", params![season, level as u8])?;
    conn.execute("DELETE FROM cache_stat_env WHERE season = ?1 AND level = ?2", params![season, level as u8])?;
    for (id, team) in book.keys() {
        conn.execute("INSERT INTO cache_stat_line VALUES (?1, ?2, ?3, ?4, ?5)", params![season, level as u8, id, team, book.row(id, team)])?;
    }
    conn.execute("INSERT INTO cache_stat_env VALUES (?1, ?2, ?3, ?4)", params![season, level as u8, book.games, book.env_row()])?;
    Ok(())
}

/// The day's part of the commit: the rows of the players whose lines changed, and the run
/// environment of the levels that played. Call inside the day's transaction.
pub(crate) fn write_dirty(conn: &Connection, league: &mut League) -> Result<(), SaveError> {
    conn.execute_batch(TABLES)?;
    let dirty = std::mem::take(&mut league.book.dirty);
    let mut levels = [false; 3];
    for (level, id, team) in dirty {
        let book = &league.book.now[level as usize];
        levels[level as usize] = true;
        conn.execute("INSERT OR REPLACE INTO cache_stat_line VALUES (?1, ?2, ?3, ?4, ?5)", params![league.season, level, id, team, book.row(id, team)])?;
    }
    for level in Level::ALL.into_iter().filter(|l| levels[*l as usize]) {
        let book = &league.book.now[level as usize];
        conn.execute("INSERT OR REPLACE INTO cache_stat_env VALUES (?1, ?2, ?3, ?4)", params![league.season, level as u8, book.games, book.env_row()])?;
    }
    Ok(())
}

/// One season's stored book at one level. `None`: the cache has no such season and level.
fn load(conn: &Connection, season: i32, level: Level, splits: bool) -> Result<Option<Book>, SaveError> {
    let Some((games, env)) = conn.query_row("SELECT games, env FROM cache_stat_env WHERE season = ?1 AND level = ?2", params![season, level as u8], |r| Ok((r.get::<_, u32>(0)?, r.get::<_, Vec<u8>>(1)?))).optional()? else {
        return Ok(None);
    };
    let mut book = Book::default();
    book.take_env_row(games, &env).map_err(damaged)?;
    let mut q = conn.prepare("SELECT player_id, team, line FROM cache_stat_line WHERE season = ?1 AND level = ?2 ORDER BY player_id, team")?;
    for row in q.query_map(params![season, level as u8], |r| Ok((r.get::<_, PlayerId>(0)?, r.get::<_, TeamId>(1)?, r.get::<_, Vec<u8>>(2)?)))? {
        let (id, team, line) = row?;
        book.take_row(id, team, &line, splits).map_err(damaged)?;
    }
    Ok(Some(book))
}

/// How many games of each level the save has for a season.
fn games_stored(conn: &Connection, season: i32) -> Result<[u32; 3], SaveError> {
    let mut n = [0u32; 3];
    let mut q = conn.prepare("SELECT game_id, playoff FROM game_result WHERE season = ?1")?;
    for row in q.query_map(params![season], |r| Ok((r.get::<_, u32>(0)?, r.get::<_, bool>(1)?)))? {
        let (game_id, playoff) = row?;
        n[if is_farm(game_id) { Level::Farm } else if playoff { Level::Post } else { Level::Big } as usize] += 1;
    }
    Ok(n)
}

/// One season's statistics made again from its stored logs, splits and all.
pub fn rebuild(conn: &Connection, season: i32) -> Result<[Book; 3], SaveError> {
    let mut book = StatBook::default();
    let mut q = conn.prepare("SELECT r.game_id, r.day, r.home, r.away, r.playoff, l.log FROM game_result r JOIN game_log l ON l.season = r.season AND l.game_id = r.game_id WHERE r.season = ?1 ORDER BY r.game_id")?;
    let rows = q.query_map(params![season], |r| Ok((GameRecord { game_id: r.get(0)?, day: r.get(1)?, home: r.get(2)?, away: r.get(3)?, runs: [0; 2], innings: 0, starters: [0; 2], playoff: r.get(4)?, digest: [0; 32], log_bytes: 0 }, r.get::<_, Vec<u8>>(5)?)))?;
    for row in rows {
        let (g, stored) = row?;
        let log = zstd::decode_all(&stored[..]).map_err(|e| SaveError::Damaged(format!("the log of game {} does not unpack ({e})", g.game_id)))?;
        book.merge(&g, &log).map_err(|e| SaveError::Damaged(format!("the log of game {}: {e:?}", g.game_id)))?;
    }
    Ok(book.now)
}

/// A save has just been opened and its season in progress made again from the logs: give the
/// league its finished seasons' statistics, and bring the cache up to the logs where it is
/// missing or short (a save from before the cache, or one whose cache was deleted).
pub(crate) fn attach(conn: &Connection, league: &mut League) -> Result<(), SaveError> {
    let tx = conn.unchecked_transaction()?;
    tx.execute_batch(TABLES)?;
    let finished: Vec<i32> = tx.prepare("SELECT season FROM season_history ORDER BY season")?.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?;
    let mut past = Vec::with_capacity(finished.len());
    for season in finished {
        let want = games_stored(&tx, season)?;
        let mut books: Vec<Book> = Vec::with_capacity(3);
        for level in Level::ALL {
            match load(&tx, season, level, false)? {
                Some(b) if b.games == want[level as usize] => books.push(b),
                // A level that played no game has no rows.
                None if want[level as usize] == 0 => books.push(Book::default()),
                _ => break,
            }
        }
        let books: [Book; 3] = match books.try_into() {
            Ok(b) => b,
            Err(_) => {
                let made = rebuild(&tx, season)?;
                for level in Level::ALL {
                    write_book(&tx, season, level, &made[level as usize])?;
                }
                made.map(|b| b.without_splits())
            }
        };
        past.push(PastSeason { season, books });
    }
    league.book.past = Arc::new(past);
    // The season in progress: the league has it from the logs. The cache is brought up to it
    // if it counts other games (it is compared in full by `verify`, not here).
    let stored = |level: Level| -> Result<Option<u32>, SaveError> { Ok(tx.query_row("SELECT games FROM cache_stat_env WHERE season = ?1 AND level = ?2", params![league.season, level as u8], |r| r.get(0)).optional()?) };
    for level in Level::ALL {
        let book = &league.book.now[level as usize];
        if stored(level)?.unwrap_or(0) != book.games {
            write_book(&tx, league.season, level, book)?;
        }
    }
    league.book.dirty.clear();
    tx.commit()?;
    Ok(())
}

/// The cache against the logs (league-spec §9.8 item 4): every season's statistics are made
/// again from its stored logs and compared with the stored rows, row for row.
pub(crate) fn verify(conn: &Connection, faults: &mut Vec<String>) -> Result<(), SaveError> {
    let cached = has_tables(conn)?;
    let seasons: Vec<i32> = conn.prepare("SELECT DISTINCT season FROM game_result ORDER BY season")?.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?;
    for season in seasons {
        let made = match rebuild(conn, season) {
            Ok(m) => m,
            // A log that does not read is reported by the checks of the logs themselves.
            Err(SaveError::Damaged(_)) => continue,
            Err(e) => return Err(e),
        };
        for level in Level::ALL {
            let book = &made[level as usize];
            let want: BTreeMap<(PlayerId, TeamId), Vec<u8>> = book.keys().into_iter().map(|(id, t)| ((id, t), book.row(id, t))).collect();
            let mut have: BTreeMap<(PlayerId, TeamId), Vec<u8>> = BTreeMap::new();
            let mut env: Option<(u32, Vec<u8>)> = None;
            if cached {
                let mut q = conn.prepare("SELECT player_id, team, line FROM cache_stat_line WHERE season = ?1 AND level = ?2")?;
                for row in q.query_map(params![season, level as u8], |r| Ok(((r.get(0)?, r.get(1)?), r.get(2)?)))? {
                    let (k, v) = row?;
                    have.insert(k, v);
                }
                env = conn.query_row("SELECT games, env FROM cache_stat_env WHERE season = ?1 AND level = ?2", params![season, level as u8], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
            }
            if book.games == 0 && have.is_empty() && env.is_none() {
                continue;
            }
            let differ = want.iter().filter(|(k, v)| have.get(k) != Some(v)).count() + have.keys().filter(|k| !want.contains_key(k)).count();
            if differ > 0 {
                faults.push(format!("the statistics of season {season} ({}) are not what the logs give: {differ} player rows differ", level.name()));
            }
            if env != Some((book.games, book.env_row())) {
                faults.push(format!("the run environment of season {season} ({}) is not what the logs give", level.name()));
            }
        }
    }
    Ok(())
}

/// One game of a season, for a list of games.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GameRow {
    pub game_id: u32,
    pub day: u16,
    pub home: TeamId,
    pub away: TeamId,
    /// Runs: away, home.
    pub runs: [u16; 2],
    pub playoff: bool,
}

impl Save {
    /// One season's statistics at one level as the save holds them, with the splits (a
    /// finished season's splits are kept only here). `None`: the save has none for it.
    pub fn stat_book(&self, season: i32, level: Level) -> Result<Option<Book>, SaveError> {
        if !has_tables(self.conn())? {
            return Ok(None);
        }
        load(self.conn(), season, level, true)
    }

    /// The event log of one game, for its box score. `None`: no such game.
    pub fn game_log(&self, season: i32, game_id: u32) -> Result<Option<Vec<u8>>, SaveError> {
        let stored: Option<Vec<u8>> = self.conn().query_row("SELECT log FROM game_log WHERE season = ?1 AND game_id = ?2", params![season, game_id], |r| r.get(0)).optional()?;
        stored.map(|s| zstd::decode_all(&s[..]).map_err(|e| SaveError::Damaged(format!("the log of game {game_id} does not unpack ({e})")))).transpose()
    }

    /// The games of a season in id order (`club`: only that club's).
    pub fn game_rows(&self, season: i32, club: Option<TeamId>) -> Result<Vec<GameRow>, SaveError> {
        let mut q = self.conn().prepare("SELECT game_id, day, home, away, runs_away, runs_home, playoff FROM game_result WHERE season = ?1 ORDER BY game_id")?;
        let rows = q.query_map(params![season], |r| Ok(GameRow { game_id: r.get(0)?, day: r.get(1)?, home: r.get(2)?, away: r.get(3)?, runs: [r.get(4)?, r.get(5)?], playoff: r.get(6)? }))?;
        let all: Vec<GameRow> = rows.collect::<Result<_, _>>()?;
        Ok(all.into_iter().filter(|g| club.is_none_or(|c| g.home == c || g.away == c)).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::offseason::OffConfig;

    fn temp(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("bbl-stat-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("league.bbl")
    }

    /// The statistics through the save (spec §6, §10): a league played from a file, closed
    /// and opened in mid-season, after its offseason and in its second season, has the
    /// statistics of the same league played in memory; the save verifies; a changed row and
    /// a changed run environment are found; and a save with no cache (one from before this
    /// module, or one whose cache was deleted) gets it back from its logs.
    #[test]
    fn statistics_are_the_same_through_a_save() {
        let threads = 4;
        let off = OffConfig::default();
        // A: straight through in memory.
        let mut a = League::new(8, 4, 6).unwrap();
        a.play_out(threads).unwrap();
        let season_one = a.book.now.clone();
        a.offseason(&off).unwrap();
        (0..2).for_each(|_| assert!(a.play_day(threads).unwrap()));

        // B: from a file, reopened on league day 3, after the offseason and at the end.
        let path = temp("b");
        let mut b = League::new(8, 4, 6).unwrap();
        let mut save = Save::create(&path, &b).unwrap();
        let reopen = |save: Save| {
            save.close().unwrap();
            Save::open(&path).unwrap()
        };
        while save.advance_day(&mut b, threads).unwrap() {
            if b.day == 3 && b.playoffs.is_none() {
                let before = b.book.clone();
                (save, b) = reopen(save);
                assert!(b.book == before && b.book.dirty.is_empty());
            }
        }
        assert!(b.book.now == season_one);
        // The save has the season with its splits; memory keeps them only while it is played.
        for level in Level::ALL {
            assert_eq!(save.stat_book(1, level).unwrap().as_ref(), Some(&season_one[level as usize]));
        }
        save.offseason(&mut b, &off).unwrap();
        (save, b) = reopen(save);
        assert_eq!(b.book.past.len(), 1);
        (0..2).for_each(|_| assert!(save.advance_day(&mut b, threads).unwrap()));
        (save, b) = reopen(save);
        assert!(a.book == b.book, "the statistics of the league from the file are not those of the league in memory");
        assert_eq!(a.digest(), b.digest());
        assert_eq!(save.verify().unwrap().faults, Vec::<String>::new());
        assert_eq!(save.stat_book(1, Level::Big).unwrap().unwrap(), season_one[0]);
        assert!(save.stat_book(7, Level::Big).unwrap().is_none());
        // One game's log comes back for its box score, and the list of games names it.
        let games = save.game_rows(1, Some(0)).unwrap();
        assert!(games.len() >= 6 && games.iter().all(|g| g.home == 0 || g.away == 0));
        let book = bb_stats::game::game_book(&save.game_log(1, games[0].game_id).unwrap().unwrap()).unwrap();
        assert_eq!([book.sides[0].runs as u16, book.sides[1].runs as u16], games[0].runs);
        assert!(save.game_log(1, 1).unwrap().is_none());

        // A changed row: one player's line of season 1 is put in place of another's.
        let digest = save.state_digest().unwrap();
        let (one, two): (PlayerId, PlayerId) = save.conn().query_row("SELECT MIN(player_id), MAX(player_id) FROM cache_stat_line WHERE season = 1 AND level = 0", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
        let line: Vec<u8> = save.conn().query_row("SELECT line FROM cache_stat_line WHERE season = 1 AND level = 0 AND player_id = ?1", params![one], |r| r.get(0)).unwrap();
        let kept: Vec<u8> = save.conn().query_row("SELECT line FROM cache_stat_line WHERE season = 1 AND level = 0 AND player_id = ?1", params![two], |r| r.get(0)).unwrap();
        save.conn().execute("UPDATE cache_stat_line SET line = ?1 WHERE season = 1 AND level = 0 AND player_id = ?2", params![line, two]).unwrap();
        let faults = save.verify().unwrap().faults;
        assert!(faults.len() == 1 && faults[0].contains("statistics of season 1 (regular season)") && faults[0].contains("1 player rows differ"), "{faults:?}");
        save.conn().execute("UPDATE cache_stat_line SET line = ?1 WHERE season = 1 AND level = 0 AND player_id = ?2", params![kept, two]).unwrap();
        // A changed run environment, and a row too many.
        save.conn().execute("UPDATE cache_stat_env SET games = games + 1 WHERE season = 2 AND level = 2", []).unwrap();
        save.conn().execute("INSERT INTO cache_stat_line VALUES (2, 0, 999999, 0, x'01')", []).unwrap();
        let faults = save.verify().unwrap().faults;
        assert!(faults.len() == 2 && faults.iter().any(|f| f.contains("run environment of season 2 (farm league)")) && faults.iter().any(|f| f.contains("statistics of season 2 (regular season)")), "{faults:?}");
        // The cache is in no digest: the league's state is what it was.
        assert_eq!(save.state_digest().unwrap(), digest);

        // No cache at all (a save from before this module): opening makes it again from the
        // logs, the league has its history, and the save verifies.
        save.conn().execute_batch("DROP TABLE cache_stat_line; DROP TABLE cache_stat_env;").unwrap();
        assert!(save.stat_book(1, Level::Big).unwrap().is_none());
        assert!(!save.verify().unwrap().faults.is_empty());
        let (save, c) = reopen(save);
        assert!(c.book == a.book);
        assert_eq!(save.verify().unwrap().faults, Vec::<String>::new());
        assert_eq!(save.stat_book(1, Level::Post).unwrap().unwrap(), season_one[1]);
        assert_eq!(save.state_digest().unwrap(), digest);
    }
}
