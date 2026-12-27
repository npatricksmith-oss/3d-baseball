//! The statistics and current-season derived caches in the league save (stats-engine-spec §6).
//!
//! Statistics and per-game derived facts (weather, pitcher arm-load outings, award fielding
//! lines) follow from the event logs (league-spec §9.2), so they are **caches**: the tables
//! are named `cache_*`, they are in no digest and under no seal, and they can be deleted.
//! Two things keep them honest. **Opening a save** trusts no cached number it has not
//! checked: both finished seasons and the season in progress are loaded from the cache only
//! when every row counts the games the save has, matches its BLAKE3 checksum (bound to the
//! scorer version and, for the current season's derived rows, to the season's day-0 player
//! digest and every `game_result.digest`), and decodes cleanly; anything else is rebuilt from
//! the logs in parallel before any valuation or screen can read it. And [`verify`] makes
//! every season's statistics and the current season's derived rows again from the stored logs
//! and compares them row for row (league-spec §9.8 item 4).
//!
//! - `cache_stat_line`: one row for each season, level, player and club he played for. The
//!   row holds his batting and pitching totals and splits and his fielding lines
//!   ([`Book::row`]).
//! - `cache_stat_env`: one row for each season and level: the games counted and the league's
//!   run environment ([`Book::env_row`]).
//! - `cache_stat_sum`: one row for each season and level: a checksum of the scorer version
//!   and that season's rows in the two tables above ([`checksum`]), written with them.
//! - `cache_game_derived`: one row per played game of the current season holding its weather,
//!   pitcher arm-load outings and award fielding lines (cleared when the offseason starts the
//!   next season).
//! - `cache_season_sum`: one row for the current season holding its game count and a BLAKE3
//!   checksum over the day-0 player digest, every `game_result.digest` and every
//!   `cache_game_derived` row.
//!
//! **Written** with each league day, in the day's transaction: the dirty player rows, the
//! day's derived game rows and the updated checksums. **Read** when a save is opened: both
//! finished seasons and the season in progress come from the checked caches without touching
//! `game_log` blobs (existence of every current-season `game_log` row is still verified via
//! the primary-key index). A season whose cache is missing, short, changed or without a
//! matching checksum is made again from its logs in parallel, which is also how an older save
//! gets its caches: **the save's layout version does not change**.

use crate::attr::{Attr, Attrs};
use crate::codec::Dec;
use crate::player::{PlayerId, TeamId};
use crate::runner::{all_threads, par_map};
use crate::save::{Save, SaveError};
use crate::schedule::is_farm;
use crate::season::{DerivedGame, GameRecord, League};
use crate::statbook::{Book, Level, PastSeason, month_of};
use bb_stats::game::{
    game_book, game_book_v1, game_book_v2, game_book_v9, game_book_v10, game_book_v11,
};
use rusqlite::{Connection, OptionalExtension, params};
use std::collections::BTreeMap;
use std::sync::Arc;

const TABLES: &str = "
CREATE TABLE IF NOT EXISTS cache_stat_line (season INTEGER NOT NULL, level INTEGER NOT NULL, player_id INTEGER NOT NULL, team INTEGER NOT NULL, line BLOB NOT NULL, PRIMARY KEY (season, level, player_id, team)) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS cache_stat_env (season INTEGER NOT NULL, level INTEGER NOT NULL, games INTEGER NOT NULL, env BLOB NOT NULL, PRIMARY KEY (season, level)) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS cache_stat_sum (season INTEGER NOT NULL, level INTEGER NOT NULL, sum BLOB NOT NULL, PRIMARY KEY (season, level)) WITHOUT ROWID;
";

const DERIVED_TABLES: &str = "
CREATE TABLE IF NOT EXISTS cache_game_derived (season INTEGER NOT NULL, game_id INTEGER NOT NULL, data BLOB NOT NULL, PRIMARY KEY (season, game_id)) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS cache_season_sum (season INTEGER PRIMARY KEY, games INTEGER NOT NULL, sum BLOB NOT NULL) WITHOUT ROWID;
";

/// Format version of `cache_game_derived` / `cache_season_sum`.
const DERIVED_CACHE_VERSION: u16 = 1;

/// Chunk size for parallel log decompression and parsing during cache-miss rebuilds.
const REBUILD_CHUNK: usize = 128;

// Only verification may accept an old checksum, never cache loading.
#[derive(Clone, Copy)]
enum CacheFormat {
    V1,
    V2,
    Versioned(u16),
}

const CURRENT: CacheFormat = CacheFormat::Versioned(bb_stats::scorer::SCORER_VERSION);

/// The checksum of one season's cached statistics at one level: its games, its run
/// environment row and every player row, in key order.
fn checksum<'a>(
    format: CacheFormat,
    season: i32,
    level: u8,
    games: u32,
    env: &[u8],
    rows: impl Iterator<Item = (PlayerId, TeamId, &'a [u8])>,
) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(match format {
        CacheFormat::V2 => b"bb stat cache 4",
        CacheFormat::V1 | CacheFormat::Versioned(_) => b"bb stat cache 1",
    });
    if let CacheFormat::Versioned(version) = format {
        h.update(&version.to_le_bytes());
    }
    h.update(&season.to_le_bytes());
    h.update(&[level]);
    h.update(&games.to_le_bytes());
    h.update(&(env.len() as u64).to_le_bytes());
    h.update(env);
    for (id, team, row) in rows {
        h.update(&(id as u64).to_le_bytes());
        h.update(&(team as u64).to_le_bytes());
        h.update(&(row.len() as u64).to_le_bytes());
        h.update(row);
    }
    *h.finalize().as_bytes()
}

/// The checksum of a book as it would be stored.
fn book_checksum(format: CacheFormat, season: i32, level: Level, book: &Book) -> [u8; 32] {
    let rows: Vec<(PlayerId, TeamId, Vec<u8>)> = book
        .keys()
        .into_iter()
        .map(|(id, t)| (id, t, book.row(id, t)))
        .collect();
    checksum(
        format,
        season,
        level as u8,
        book.games,
        &book.env_row(),
        rows.iter().map(|(id, t, r)| (*id, *t, &r[..])),
    )
}

fn write_sum(conn: &Connection, season: i32, level: Level, book: &Book) -> Result<(), SaveError> {
    conn.execute(
        "INSERT OR REPLACE INTO cache_stat_sum VALUES (?1, ?2, ?3)",
        params![
            season,
            level as u8,
            book_checksum(CURRENT, season, level, book).to_vec()
        ],
    )?;
    Ok(())
}

fn damaged(why: &'static str) -> SaveError {
    SaveError::Damaged(why.to_string())
}

fn has_tables(conn: &Connection) -> Result<bool, SaveError> {
    let n: i64 = conn.query_row("SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name IN ('cache_stat_line', 'cache_stat_env')", [], |r| r.get(0))?;
    Ok(n == 2)
}

fn has_sums(conn: &Connection) -> Result<bool, SaveError> {
    let n: i64 = conn.query_row("SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'cache_stat_sum'", [], |r| r.get(0))?;
    Ok(n == 1)
}

fn derived_table_count(conn: &Connection) -> Result<i64, SaveError> {
    Ok(conn.query_row(
        "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name IN ('cache_game_derived', 'cache_season_sum')",
        [],
        |r| r.get(0),
    )?)
}

fn has_derived_tables(conn: &Connection) -> Result<bool, SaveError> {
    Ok(derived_table_count(conn)? == 2)
}

fn day_zero_digest(conn: &Connection, season: i32) -> Result<[u8; 32], SaveError> {
    let digest: Option<Vec<u8>> = conn
        .query_row(
            "SELECT digest FROM day_commit WHERE season = ?1 AND day = 0",
            params![season],
            |r| r.get(0),
        )
        .optional()?;
    Ok(digest.and_then(|b| b.try_into().ok()).unwrap_or([0u8; 32]))
}

/// Checksum of the current season's per-game derived cache, anchored to the season's day-0
/// player digest and every game's `game_result.digest`.
fn derived_checksum<'a>(
    season: i32,
    day0: &[u8; 32],
    games: u32,
    rows: impl Iterator<Item = (u32, &'a [u8], &'a [u8])>,
) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"bb derived cache 1");
    h.update(&DERIVED_CACHE_VERSION.to_le_bytes());
    h.update(&season.to_le_bytes());
    h.update(day0);
    h.update(&games.to_le_bytes());
    for (game_id, result_digest, data) in rows {
        h.update(&game_id.to_le_bytes());
        h.update(&(result_digest.len() as u64).to_le_bytes());
        h.update(result_digest);
        h.update(&(data.len() as u64).to_le_bytes());
        h.update(data);
    }
    *h.finalize().as_bytes()
}

fn write_derived_sum(conn: &Connection, season: i32) -> Result<(), SaveError> {
    let mut q = conn.prepare(
        "SELECT r.game_id, r.digest, c.data FROM game_result r \
         LEFT JOIN cache_game_derived c ON c.season = r.season AND c.game_id = r.game_id \
         WHERE r.season = ?1 ORDER BY r.game_id",
    )?;
    let rows: Vec<(u32, Vec<u8>, Option<Vec<u8>>)> = q
        .query_map(params![season], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<Result<_, _>>()?;
    if rows.is_empty() {
        conn.execute(
            "DELETE FROM cache_season_sum WHERE season = ?1",
            params![season],
        )?;
        return Ok(());
    }
    if rows.iter().any(|(_, _, data)| data.is_none()) {
        // Incomplete cache (for example if the table was dropped mid-session): leave no sum
        // so the next open rebuilds cleanly from the logs.
        conn.execute(
            "DELETE FROM cache_season_sum WHERE season = ?1",
            params![season],
        )?;
        return Ok(());
    }
    let day0 = day_zero_digest(conn, season)?;
    let sum = derived_checksum(
        season,
        &day0,
        rows.len() as u32,
        rows.iter()
            .map(|(id, digest, data)| (*id, digest.as_slice(), data.as_deref().unwrap_or(&[]))),
    );
    conn.execute(
        "INSERT OR REPLACE INTO cache_season_sum VALUES (?1, ?2, ?3)",
        params![season, rows.len() as u32, &sum[..]],
    )?;
    Ok(())
}

/// Write the per-game derived cache rows for the games played today and refresh the season
/// checksum. Call inside the day's transaction after `game_result` rows have been inserted.
pub(crate) fn write_derived_day(
    conn: &Connection,
    league: &League,
    games: &[GameRecord],
    logs: &[(u32, Vec<u8>)],
) -> Result<(), SaveError> {
    if games.is_empty() {
        return Ok(());
    }
    conn.execute_batch(DERIVED_TABLES)?;
    let people = &league.people;
    let threads = if games.len() >= 8 { all_threads() } else { 1 };
    let encoded: Vec<Result<(u32, Vec<u8>), SaveError>> = par_map(games, threads, |g| {
        let log = &logs
            .iter()
            .find(|(id, _)| *id == g.game_id)
            .ok_or_else(|| SaveError::Damaged(format!("game {} has no log to save", g.game_id)))?
            .1;
        let derived = DerivedGame::extract(log, |id| {
            people.get(&id).map_or(0.0, |p| p.attrs.get(Attr::ArmSpeed))
        })
        .map_err(|e| SaveError::Damaged(format!("the log of game {}: {e:?}", g.game_id)))?;
        Ok((g.game_id, derived.encode()))
    });
    let mut ins =
        conn.prepare_cached("INSERT OR REPLACE INTO cache_game_derived VALUES (?1, ?2, ?3)")?;
    for row in encoded {
        let (game_id, data) = row?;
        ins.execute(params![league.season, game_id, data])?;
    }
    drop(ins);
    write_derived_sum(conn, league.season)
}

/// Drop current-season derived rows for finished seasons (they only need `cache_stat_*`).
pub(crate) fn clear_derived_before(conn: &Connection, season: i32) -> Result<(), SaveError> {
    if derived_table_count(conn)? == 0 {
        return Ok(());
    }
    if conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'cache_game_derived')",
        [],
        |r| r.get::<_, bool>(0),
    )? {
        conn.execute("DELETE FROM cache_game_derived WHERE season < ?1", params![season])?;
    }
    if conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'cache_season_sum')",
        [],
        |r| r.get::<_, bool>(0),
    )? {
        conn.execute("DELETE FROM cache_season_sum WHERE season < ?1", params![season])?;
    }
    Ok(())
}

/// Checked current-season cache payload: the three stat books (with splits) and the
/// per-game derived rows in `game_id` order.
pub(crate) type CurrentCache = ([Book; 3], Vec<DerivedGame>);

/// Load the current season's full statistics (with splits) and per-game derived data
/// (`weather`, pitcher outings, fielding lines) from the cache tables, if every table exists,
/// every checksum matches, and every row decodes. `None`: rebuild from the logs.
pub(crate) fn load_current_checked(
    conn: &Connection,
    season: i32,
    results: &[GameRecord],
) -> Result<Option<CurrentCache>, SaveError> {
    if results.is_empty() || !has_tables(conn)? || !has_sums(conn)? || !has_derived_tables(conn)? {
        return Ok(None);
    }
    let mut want = [0u32; 3];
    for g in results {
        want[Level::of(g) as usize] += 1;
    }
    let mut books = Vec::with_capacity(3);
    for level in Level::ALL {
        match load_checked(conn, season, level, want[level as usize], true)? {
            Some(b) => books.push(b),
            None => return Ok(None),
        }
    }
    let books: [Book; 3] = books.try_into().expect("three levels");

    let Some((sum_games, expected_sum)): Option<(u32, Vec<u8>)> = conn
        .query_row(
            "SELECT games, sum FROM cache_season_sum WHERE season = ?1",
            params![season],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?
    else {
        return Ok(None);
    };
    if sum_games as usize != results.len() {
        return Ok(None);
    }

    let mut q = conn.prepare(
        "SELECT game_id, data FROM cache_game_derived WHERE season = ?1 ORDER BY game_id",
    )?;
    let rows: Vec<(u32, Vec<u8>)> = q
        .query_map(params![season], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    if rows.len() != results.len()
        || rows
            .iter()
            .zip(results)
            .any(|((id, _), g)| *id != g.game_id)
    {
        return Ok(None);
    }
    let day0 = day_zero_digest(conn, season)?;
    let made = derived_checksum(
        season,
        &day0,
        results.len() as u32,
        results
            .iter()
            .zip(&rows)
            .map(|(g, (_, data))| (g.game_id, &g.digest[..], data.as_slice())),
    );
    if expected_sum.as_slice() != made {
        return Ok(None);
    }

    let mut derived = Vec::with_capacity(rows.len());
    for (_, data) in &rows {
        match DerivedGame::decode(data) {
            Ok(d) => derived.push(d),
            Err(_) => return Ok(None),
        }
    }
    Ok(Some((books, derived)))
}

/// Write every row of one season's book at one level, in place of what is stored.
fn write_book(conn: &Connection, season: i32, level: Level, book: &Book) -> Result<(), SaveError> {
    conn.execute("DELETE FROM cache_stat_line WHERE season = ?1 AND level = ?2", params![season, level as u8])?;
    conn.execute("DELETE FROM cache_stat_env WHERE season = ?1 AND level = ?2", params![season, level as u8])?;
    // A short season may have no farm games. Keep that level absent on rebuild too.
    if book.games == 0 {
        conn.execute("DELETE FROM cache_stat_sum WHERE season = ?1 AND level = ?2", params![season, level as u8])?;
        return Ok(());
    }
    for (id, team) in book.keys() {
        conn.execute("INSERT INTO cache_stat_line VALUES (?1, ?2, ?3, ?4, ?5)", params![season, level as u8, id, team, book.row(id, team)])?;
    }
    conn.execute("INSERT INTO cache_stat_env VALUES (?1, ?2, ?3, ?4)", params![season, level as u8, book.games, book.env_row()])?;
    write_sum(conn, season, level, book)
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
        write_sum(conn, league.season, level, book)?;
    }
    Ok(())
}

/// One season's stored rows at one level, as they are: games, the run environment row, and
/// the player rows in key order. `None`: the cache has no such season and level.
type Stored = (u32, Vec<u8>, Vec<(PlayerId, TeamId, Vec<u8>)>);
fn stored_rows(conn: &Connection, season: i32, level: Level) -> Result<Option<Stored>, SaveError> {
    let Some((games, env)) = conn.query_row("SELECT games, env FROM cache_stat_env WHERE season = ?1 AND level = ?2", params![season, level as u8], |r| Ok((r.get::<_, u32>(0)?, r.get::<_, Vec<u8>>(1)?))).optional()? else {
        return Ok(None);
    };
    let mut q = conn.prepare("SELECT player_id, team, line FROM cache_stat_line WHERE season = ?1 AND level = ?2 ORDER BY player_id, team")?;
    let rows = q.query_map(params![season, level as u8], |r| Ok((r.get::<_, PlayerId>(0)?, r.get::<_, TeamId>(1)?, r.get::<_, Vec<u8>>(2)?)))?.collect::<Result<Vec<_>, _>>()?;
    Ok(Some((games, env, rows)))
}

fn book_of(stored: &Stored, splits: bool) -> Result<Book, SaveError> {
    let mut book = Book::default();
    book.take_env_row(stored.0, &stored.1).map_err(damaged)?;
    for (id, team, line) in &stored.2 {
        book.take_row(*id, *team, line, splits).map_err(damaged)?;
    }
    Ok(book)
}

/// One season's stored book at one level. `None`: the cache has no such season and level.
fn load(conn: &Connection, season: i32, level: Level, splits: bool) -> Result<Option<Book>, SaveError> {
    stored_rows(conn, season, level)?.map(|s| book_of(&s, splits)).transpose()
}

/// A season's stored book at one level, if the cache can be gone by: it
/// counts the games the save has, its rows are the rows its checksum was made from, and
/// they read. `None`: make it again from the logs.
fn load_checked(
    conn: &Connection,
    season: i32,
    level: Level,
    games: u32,
    splits: bool,
) -> Result<Option<Book>, SaveError> {
    let Some(stored) = stored_rows(conn, season, level)? else {
        // A level that played no game has no rows.
        let stray: i64 = conn.query_row("SELECT COUNT(*) FROM cache_stat_line WHERE season = ?1 AND level = ?2", params![season, level as u8], |r| r.get(0))?;
        let stray_sum: i64 = conn.query_row("SELECT COUNT(*) FROM cache_stat_sum WHERE season = ?1 AND level = ?2", params![season, level as u8], |r| r.get(0))?;
        return Ok((games == 0 && stray == 0 && stray_sum == 0).then(Book::default));
    };
    let sum: Option<Vec<u8>> = conn
        .query_row(
            "SELECT sum FROM cache_stat_sum WHERE season = ?1 AND level = ?2",
            params![season, level as u8],
            |r| r.get(0),
        )
        .optional()?;
    let made = checksum(
        CURRENT,
        season,
        level as u8,
        stored.0,
        &stored.1,
        stored.2.iter().map(|(id, t, r)| (*id, *t, &r[..])),
    );
    if stored.0 != games || sum.as_deref() != Some(&made[..]) {
        return Ok(None);
    }
    Ok(book_of(&stored, splits).ok())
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
    rebuild_with(conn, season, game_book)
}

/// A season as an earlier scorer stored it: no version before 12 kept the scoring by park.
fn rebuild_old(
    conn: &Connection,
    season: i32,
    score: fn(&[u8]) -> Result<bb_stats::game::GameBook, bb_schema::log::LogError>,
) -> Result<[Book; 3], SaveError> {
    let mut books = rebuild_with(conn, season, score)?;
    books.iter_mut().for_each(|book| book.grounds.clear());
    Ok(books)
}

fn rebuild_with(conn: &Connection, season: i32, score: fn(&[u8]) -> Result<bb_stats::game::GameBook, bb_schema::log::LogError>) -> Result<[Book; 3], SaveError> {
    let mut books: [Book; 3] = Default::default();
    let mut q = conn.prepare("SELECT r.game_id, r.day, r.home, r.away, r.playoff, l.log FROM game_result r JOIN game_log l ON l.season = r.season AND l.game_id = r.game_id WHERE r.season = ?1 ORDER BY r.game_id")?;
    let mut rows = q.query_map(params![season], |r| Ok((GameRecord { weather: None, game_id: r.get(0)?, day: r.get(1)?, home: r.get(2)?, away: r.get(3)?, runs: [0; 2], innings: 0, starters: [0; 2], playoff: r.get(4)?, digest: [0; 32], log_bytes: 0 }, r.get::<_, Vec<u8>>(5)?)))?;
    let mut chunk: Vec<(GameRecord, Vec<u8>)> = Vec::with_capacity(REBUILD_CHUNK);
    loop {
        chunk.clear();
        for _ in 0..REBUILD_CHUNK {
            match rows.next() {
                Some(row) => chunk.push(row?),
                None => break,
            }
        }
        if chunk.is_empty() {
            break;
        }
        let threads = if chunk.len() >= 8 { all_threads() } else { 1 };
        let parsed: Vec<Result<(GameRecord, bb_stats::game::GameBook), SaveError>> =
            par_map(&chunk, threads, |(g, stored)| {
                let log = zstd::decode_all(&stored[..]).map_err(|e| {
                    SaveError::Damaged(format!("the log of game {} does not unpack ({e})", g.game_id))
                })?;
                let game = score(&log).map_err(|e| {
                    SaveError::Damaged(format!("the log of game {}: {e:?}", g.game_id))
                })?;
                Ok((*g, game))
            });
        for item in parsed {
            let (g, game) = item?;
            books[Level::of(&g) as usize].add_game(
                &game,
                [g.away, g.home],
                month_of(g.day),
                &mut Default::default(),
            );
        }
    }
    Ok(books)
}

/// The finished seasons' books: each from the cache where the cache checks, otherwise made
/// again from the logs (`write`: and stored again; a spectator's read-only open writes nothing).
fn past_seasons(conn: &Connection, write: bool) -> Result<Vec<PastSeason>, SaveError> {
    // A read-only open of a save from before the cache cannot make the tables: it has no cache
    // to check and makes every finished season again from the logs.
    // During migration these totals also become sealed career records. Always derive
    // them from the logs, even if a cache with a current checksum is present.
    let version: i32 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    let cached = version >= 2 && (write || (has_tables(conn)? && has_sums(conn)?));
    let finished: Vec<i32> = conn.prepare("SELECT season FROM season_history ORDER BY season")?.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?;
    let mut past = Vec::with_capacity(finished.len());
    for season in finished {
        let want = games_stored(conn, season)?;
        let mut books: Vec<Book> = Vec::with_capacity(3);
        for level in Level::ALL {
            if !cached {
                break;
            }
            match load_checked(conn, season, level, want[level as usize], false)? {
                Some(b) => books.push(b),
                None => break,
            }
        }
        let books: [Book; 3] = match books.try_into() {
            Ok(b) => b,
            Err(_) => {
                let made = rebuild(conn, season)?;
                if write {
                    if made.each_ref().map(|book| book.games) != want {
                        return Err(SaveError::Damaged(format!("season {season} is missing game logs")));
                    }
                    for level in Level::ALL {
                        write_book(conn, season, level, &made[level as usize])?;
                    }
                }
                made.map(|b| b.without_splits())
            }
        };
        past.push(PastSeason { season, books });
    }
    Ok(past)
}

/// A read-only open (the spectator, `Save::open_read_only`): give the league its finished
/// seasons' statistics for a player's career page. Nothing is written: a cache that does not
/// check is not repaired, the season is made again from its logs in memory.
pub(crate) fn attach_read_only(conn: &Connection, league: &mut League) -> Result<(), SaveError> {
    league.book.past = Arc::new(past_seasons(conn, false)?);
    Ok(())
}

/// A save has just been opened: give the league its finished seasons' statistics, and bring
/// the current season's caches up to the logs wherever they were not already verified on load
/// (a save from before a cache; a cache that was deleted, in whole or in part; rows that were
/// changed). After this every cached number is either checked or made again, so nothing stale
/// reaches a valuation or a screen.
pub(crate) fn attach(
    tx: &rusqlite::Transaction,
    league: &mut League,
    current_cache_clean: bool,
    rebuilt_derived: Option<&[(u32, Vec<u8>)]>,
) -> Result<(), SaveError> {
    if !has_tables(tx)? || !has_sums(tx)? {
        tx.execute_batch(TABLES)?;
    }
    if !has_derived_tables(tx)? {
        tx.execute_batch(DERIVED_TABLES)?;
    }
    league.book.past = Arc::new(past_seasons(tx, true)?);
    if !current_cache_clean {
        // The season in progress: the league has it from the logs. The cache is compared with it
        // in full, splits and all, and written again if anything differs.
        for level in Level::ALL {
            let book = &league.book.now[level as usize];
            // A level that has played no game has no rows.
            let empty = book.games == 0 && book.keys().is_empty();
            let same = match stored_rows(tx, league.season, level)? {
                Some(s) => !empty && book_of(&s, true).is_ok_and(|b| &b == book),
                None => empty,
            };
            if empty {
                for table in ["cache_stat_line", "cache_stat_env", "cache_stat_sum"] {
                    let has_any: bool = tx.query_row(
                        &format!("SELECT EXISTS (SELECT 1 FROM {table} WHERE season = ?1 AND level = ?2)"),
                        params![league.season, level as u8],
                        |r| r.get(0),
                    )?;
                    if has_any {
                        tx.execute(
                            &format!("DELETE FROM {table} WHERE season = ?1 AND level = ?2"),
                            params![league.season, level as u8],
                        )?;
                    }
                }
            } else if !same {
                write_book(tx, league.season, level, book)?;
            } else {
                write_sum(tx, league.season, level, book)?;
            }
        }
        // Refresh the per-game derived cache for the current season.
        let has_derived_rows: bool = tx.query_row(
            "SELECT EXISTS (SELECT 1 FROM cache_game_derived WHERE season = ?1)",
            params![league.season],
            |r| r.get(0),
        )?;
        let has_sum_row: bool = tx.query_row(
            "SELECT EXISTS (SELECT 1 FROM cache_season_sum WHERE season = ?1)",
            params![league.season],
            |r| r.get(0),
        )?;
        match rebuilt_derived {
            Some(rows) if !rows.is_empty() => {
                tx.execute(
                    "DELETE FROM cache_game_derived WHERE season = ?1",
                    params![league.season],
                )?;
                let mut ins =
                    tx.prepare_cached("INSERT INTO cache_game_derived VALUES (?1, ?2, ?3)")?;
                for (game_id, data) in rows {
                    ins.execute(params![league.season, game_id, data])?;
                }
                drop(ins);
                write_derived_sum(tx, league.season)?;
            }
            _ => {
                if has_derived_rows {
                    tx.execute(
                        "DELETE FROM cache_game_derived WHERE season = ?1",
                        params![league.season],
                    )?;
                }
                if has_sum_row {
                    tx.execute(
                        "DELETE FROM cache_season_sum WHERE season = ?1",
                        params![league.season],
                    )?;
                }
            }
        }
    }
    // Rows that belong to nothing: a season the league has not played, a level that does not
    // exist, or player rows of a season and level with no run environment row.
    // Check with EXISTS first so a clean open does not start a SQLite write transaction.
    for table in ["cache_stat_line", "cache_stat_env", "cache_stat_sum"] {
        let stray: bool = tx.query_row(
            &format!("SELECT EXISTS (SELECT 1 FROM {table} WHERE level NOT IN (0, 1, 2) OR (season <> ?1 AND season NOT IN (SELECT season FROM season_history)))"),
            params![league.season],
            |r| r.get(0),
        )?;
        if stray {
            tx.execute(
                &format!("DELETE FROM {table} WHERE level NOT IN (0, 1, 2) OR (season <> ?1 AND season NOT IN (SELECT season FROM season_history))"),
                params![league.season],
            )?;
        }
    }
    for table in ["cache_stat_line", "cache_stat_sum"] {
        let orphan: bool = tx.query_row(
            &format!("SELECT EXISTS (SELECT 1 FROM {table} WHERE NOT EXISTS (SELECT 1 FROM cache_stat_env e WHERE e.season = {table}.season AND e.level = {table}.level))"),
            [],
            |r| r.get(0),
        )?;
        if orphan {
            tx.execute(
                &format!("DELETE FROM {table} WHERE NOT EXISTS (SELECT 1 FROM cache_stat_env e WHERE e.season = {table}.season AND e.level = {table}.level)"),
                [],
            )?;
        }
    }
    for table in ["cache_game_derived", "cache_season_sum"] {
        let stray: bool = tx.query_row(
            &format!("SELECT EXISTS (SELECT 1 FROM {table} WHERE season <> ?1)"),
            params![league.season],
            |r| r.get(0),
        )?;
        if stray {
            tx.execute(
                &format!("DELETE FROM {table} WHERE season <> ?1"),
                params![league.season],
            )?;
        }
    }
    league.book.dirty.clear();
    Ok(())
}

/// The cache against the logs (league-spec §9.8 item 4): every season's statistics are made
/// again from its stored logs and compared with the stored rows, row for row. A row for a
/// season with no games or for a level that does not exist is a fault too.
pub(crate) fn verify(conn: &Connection, schema_version: i32, faults: &mut Vec<String>) -> Result<(), SaveError> {
    let cached = has_tables(conn)?;
    let sums = has_sums(conn)?;
    let mut needs_migration = false;
    let mut seasons: std::collections::BTreeSet<i32> = conn.prepare("SELECT DISTINCT season FROM game_result")?.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?;
    if cached {
        // Every season and level the cache names, so that a row for a season the logs do
        // not have, or for a level that does not exist, is looked at too.
        let mut named: Vec<(&str, i32, i64, i64)> = Vec::new();
        for table in ["cache_stat_line", "cache_stat_env"].into_iter().chain(sums.then_some("cache_stat_sum")) {
            let mut q = conn.prepare(&format!("SELECT season, level, COUNT(*) FROM {table} GROUP BY season, level ORDER BY season, level"))?;
            for row in q.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))? {
                let (season, level, n) = row?;
                named.push((table, season, level, n));
            }
        }
        for (table, season, level, n) in named {
            if (0..3).contains(&level) {
                seasons.insert(season);
            } else {
                faults.push(format!("{table} has {n} rows for season {season} at level {level}, which is no level"));
            }
        }
    }
    for season in seasons {
        let made = match rebuild(conn, season) {
            Ok(m) => m,
            // A log that does not read is reported by the checks of the logs themselves.
            Err(SaveError::Damaged(_)) => continue,
            Err(e) => return Err(e),
        };
        // A layout 1 cache must match the original scorer throughout. Even the
        // run environment can change when a double is rescored as a single.
        let mut before_chase_change = None;
        let mut before_errors = None;
        let mut before_running = None;
        let mut legacy = (schema_version == 1)
            .then(|| rebuild_old(conn, season, game_book_v1))
            .transpose()?;
        for level in Level::ALL {
            let mut have: BTreeMap<(PlayerId, TeamId), Vec<u8>> = BTreeMap::new();
            let mut env: Option<(u32, Vec<u8>)> = None;
            let mut sum: Option<Vec<u8>> = None;
            if cached {
                let mut q = conn.prepare("SELECT player_id, team, line FROM cache_stat_line WHERE season = ?1 AND level = ?2")?;
                for row in q.query_map(params![season, level as u8], |r| Ok(((r.get(0)?, r.get(1)?), r.get(2)?)))? {
                    let (k, v) = row?;
                    have.insert(k, v);
                }
                env = conn.query_row("SELECT games, env FROM cache_stat_env WHERE season = ?1 AND level = ?2", params![season, level as u8], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
                if sums {
                    sum = conn.query_row("SELECT sum FROM cache_stat_sum WHERE season = ?1 AND level = ?2", params![season, level as u8], |r| r.get(0)).optional()?;
                }
            }
            // Layout 2 also predates versioned checksums. A matching old
            // checksum selects the replay rules only. The logs must still
            // account for every stored row, the environment and the sum.
            let format = if schema_version == 1 {
                CacheFormat::V1
            } else if schema_version == 2
                && let (Some((games, bytes)), Some(sum)) = (&env, &sum)
            {
                use CacheFormat::{V2, Versioned};
                [
                    CURRENT,
                    V2,
                    Versioned(11),
                    Versioned(10),
                    Versioned(9),
                    Versioned(8),
                    Versioned(7),
                ]
                .into_iter()
                .find(|&format| {
                    sum.as_slice()
                        == checksum(
                            format,
                            season,
                            level as u8,
                            *games,
                            bytes,
                            have.iter()
                                .map(|(&(id, team), row)| (id, team, row.as_slice())),
                        )
                })
                .unwrap_or(CURRENT)
            } else {
                CURRENT
            };
            let current = &made[level as usize];
            if matches!(format, CacheFormat::Versioned(9 | 10)) && before_errors.is_none() {
                before_errors = Some(rebuild_old(conn, season, game_book_v10)?);
            }
            let errors_as_made = before_errors.as_ref().map(|made| &made[level as usize]);
            let book = match format {
                CacheFormat::V1 | CacheFormat::V2 => {
                    if legacy.is_none() {
                        legacy = Some(rebuild_old(conn, season, game_book_v2)?);
                    }
                    &legacy.as_ref().unwrap()[level as usize]
                }
                CacheFormat::Versioned(11) => {
                    if before_running.is_none() {
                        before_running = Some(rebuild_old(conn, season, game_book_v11)?);
                    }
                    &before_running.as_ref().unwrap()[level as usize]
                }
                CacheFormat::Versioned(10) => errors_as_made.unwrap(),
                // Scorer 9 wrote both conventions. Require one complete reconstruction
                // per level, never a choice between the two for individual rows.
                CacheFormat::Versioned(9)
                    if errors_as_made.is_some_and(|book| {
                        sum.as_deref() == Some(&book_checksum(format, season, level, book))
                    }) =>
                {
                    errors_as_made.unwrap()
                }
                CacheFormat::Versioned(7..=9) => {
                    if before_chase_change.is_none() {
                        before_chase_change = Some(rebuild_old(conn, season, game_book_v9)?);
                    }
                    &before_chase_change.as_ref().unwrap()[level as usize]
                }
                CacheFormat::Versioned(_) => current,
            };
            if book.games == 0 && have.is_empty() && env.is_none() && sum.is_none() {
                continue;
            }
            if book.games == 0 {
                faults.push(format!("the save has statistics for season {season} ({}) and no game of it: {} player rows{}", level.name(), have.len(), if env.is_some() { " and a run environment" } else { "" }));
                continue;
            }
            if schema_version == 1 && book != current {
                needs_migration = true;
            }
            let want: BTreeMap<(PlayerId, TeamId), Vec<u8>> = book
                .keys()
                .into_iter()
                .map(|(id, t)| ((id, t), book.row(id, t)))
                .collect();
            // The rows that differ, by name: changed, missing, or one too many.
            let mut differ: Vec<String> = want.iter().filter(|(k, v)| have.get(k) != Some(v)).map(|(k, _)| format!("player {} club {} ({})", k.0, k.1, if have.contains_key(k) { "changed" } else { "missing" })).collect();
            differ.extend(have.keys().filter(|k| !want.contains_key(k)).map(|k| format!("player {} club {} (not in the logs)", k.0, k.1)));
            if !differ.is_empty() {
                let shown = differ.iter().take(5).cloned().collect::<Vec<_>>().join(", ");
                faults.push(format!("the statistics of season {season} ({}) are not what the logs give: {} player rows differ: {shown}{}", level.name(), differ.len(), if differ.len() > 5 { ", ..." } else { "" }));
            }
            if env != Some((book.games, book.env_row())) {
                faults.push(format!("the run environment of season {season} ({}) is not what the logs give", level.name()));
            }
            let expected = checksum(
                format,
                season,
                level as u8,
                book.games,
                &book.env_row(),
                want.iter()
                    .map(|(&(id, team), row)| (id, team, row.as_slice())),
            );
            if sum.as_deref() != Some(&expected) {
                faults.push(format!("the checksum of the statistics of season {season} ({}) is not that of what the logs give", level.name()));
            }
        }
    }
    verify_derived(conn, faults)?;
    if needs_migration && faults.is_empty() {
        return Err(SaveError::NeedsMigration { found: 1 });
    }
    Ok(())
}

/// Verify `cache_game_derived` and `cache_season_sum` against the current season's logs when
/// those cache tables are present. Saves predating them have neither table and pass cleanly.
fn verify_derived(conn: &Connection, faults: &mut Vec<String>) -> Result<(), SaveError> {
    let present = derived_table_count(conn)?;
    if present == 0 {
        return Ok(());
    }
    let has_rows_table: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'cache_game_derived')",
        [],
        |r| r.get(0),
    )?;
    let has_sum_table: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'cache_season_sum')",
        [],
        |r| r.get(0),
    )?;
    if !has_rows_table {
        faults.push("the derived game cache table cache_game_derived is missing".to_string());
    }
    if !has_sum_table {
        faults.push("the derived game checksum table cache_season_sum is missing".to_string());
    }
    let now: i32 = conn.query_row("SELECT season FROM league_state WHERE id = 1", [], |r| r.get(0))?;
    if has_rows_table {
        let mut q = conn.prepare(
            "SELECT season, COUNT(*) FROM cache_game_derived WHERE season <> ?1 GROUP BY season ORDER BY season",
        )?;
        for row in q.query_map(params![now], |r| {
            Ok((r.get::<_, i32>(0)?, r.get::<_, i64>(1)?))
        })? {
            let (season, n) = row?;
            faults.push(format!(
                "cache_game_derived has {n} rows for season {season}, which is not the current season {now}"
            ));
        }
    }
    if has_sum_table {
        let mut q = conn.prepare(
            "SELECT season, COUNT(*) FROM cache_season_sum WHERE season <> ?1 GROUP BY season ORDER BY season",
        )?;
        for row in q.query_map(params![now], |r| {
            Ok((r.get::<_, i32>(0)?, r.get::<_, i64>(1)?))
        })? {
            let (season, n) = row?;
            faults.push(format!(
                "cache_season_sum has {n} rows for season {season}, which is not the current season {now}"
            ));
        }
    }
    if !has_rows_table || !has_sum_table {
        return Ok(());
    }

    let mut have: BTreeMap<u32, Vec<u8>> = BTreeMap::new();
    {
        let mut q =
            conn.prepare("SELECT game_id, data FROM cache_game_derived WHERE season = ?1")?;
        for row in q.query_map(params![now], |r| {
            Ok((r.get::<_, u32>(0)?, r.get::<_, Vec<u8>>(1)?))
        })? {
            let (id, data) = row?;
            have.insert(id, data);
        }
    }
    let sum_row: Option<(u32, Vec<u8>)> = conn
        .query_row(
            "SELECT games, sum FROM cache_season_sum WHERE season = ?1",
            params![now],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;

    let mut arm_speeds: BTreeMap<PlayerId, f64> = BTreeMap::new();
    {
        let mut q = conn.prepare(
            "SELECT p.id, a.attrs FROM player p JOIN player_attr a ON a.player_id = p.id WHERE p.left_season IS NULL",
        )?;
        for row in q.query_map([], |r| {
            Ok((r.get::<_, PlayerId>(0)?, r.get::<_, Vec<u8>>(1)?))
        })? {
            let (id, bytes) = row?;
            if let Ok(attrs) = Attrs::decode(&mut Dec::new(&bytes)) {
                arm_speeds.insert(id, attrs.get(Attr::ArmSpeed));
            }
        }
    }

    let mut want: BTreeMap<u32, (Vec<u8>, Vec<u8>)> = BTreeMap::new();
    {
        let mut q = conn.prepare(
            "SELECT r.game_id, r.digest, l.log FROM game_result r \
             JOIN game_log l ON l.season = r.season AND l.game_id = r.game_id \
             WHERE r.season = ?1 ORDER BY r.game_id",
        )?;
        let mut rows = q.query_map(params![now], |r| {
            Ok((
                r.get::<_, u32>(0)?,
                r.get::<_, Vec<u8>>(1)?,
                r.get::<_, Vec<u8>>(2)?,
            ))
        })?;
        let mut chunk: Vec<(u32, Vec<u8>, Vec<u8>)> = Vec::with_capacity(REBUILD_CHUNK);
        loop {
            chunk.clear();
            for _ in 0..REBUILD_CHUNK {
                match rows.next() {
                    Some(row) => chunk.push(row?),
                    None => break,
                }
            }
            if chunk.is_empty() {
                break;
            }
            let threads = if chunk.len() >= 8 { all_threads() } else { 1 };
            let parsed = par_map(&chunk, threads, |(game_id, digest, stored)| {
                let log = zstd::decode_all(&stored[..]).ok()?;
                let derived =
                    DerivedGame::extract(&log, |id| arm_speeds.get(&id).copied().unwrap_or(0.0))
                        .ok()?;
                Some((*game_id, digest.clone(), derived.encode()))
            });
            for item in parsed.into_iter().flatten() {
                want.insert(item.0, (item.1, item.2));
            }
        }
    }

    if want.is_empty() {
        if !have.is_empty() || sum_row.is_some() {
            faults.push(format!(
                "the save has derived game cache entries for season {now} and no game of it"
            ));
        }
        return Ok(());
    }
    let mut differ: Vec<String> = want
        .iter()
        .filter(|(id, (_, data))| have.get(id) != Some(data))
        .map(|(id, _)| {
            format!(
                "game {id} ({})",
                if have.contains_key(id) {
                    "changed"
                } else {
                    "missing"
                }
            )
        })
        .collect();
    differ.extend(
        have.keys()
            .filter(|id| !want.contains_key(id))
            .map(|id| format!("game {id} (not in the logs)")),
    );
    if !differ.is_empty() {
        let shown = differ
            .iter()
            .take(5)
            .cloned()
            .collect::<Vec<_>>()
            .join(", ");
        faults.push(format!(
            "the derived game cache of season {now} is not what the logs give: {} rows differ: {shown}{}",
            differ.len(),
            if differ.len() > 5 { ", ..." } else { "" }
        ));
    }
    let day0 = day_zero_digest(conn, now)?;
    let expected_sum = derived_checksum(
        now,
        &day0,
        want.len() as u32,
        want.iter()
            .map(|(&id, (digest, data))| (id, digest.as_slice(), data.as_slice())),
    );
    if sum_row
        .as_ref()
        .is_none_or(|(g, s)| *g as usize != want.len() || s.as_slice() != expected_sum)
    {
        faults.push(format!(
            "the checksum of the derived game cache of season {now} is not that of what the logs give"
        ));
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
        let conn = self.conn();
        if conn.is_readonly("main")? {
            // A spectator's open corrected the in-memory totals only. Never serve
            // splits from an earlier scorer alongside those totals.
            let games = games_stored(conn, season)?[level as usize];
            if games == 0 {
                return Ok(None);
            }
            if has_tables(conn)?
                && has_sums(conn)?
                && let Some(book) = load_checked(conn, season, level, games, true)?
            {
                return Ok(Some(book));
            }
            return Ok(Some(std::mem::take(
                &mut rebuild(conn, season)?[level as usize],
            )));
        }
        if !has_tables(conn)? {
            return Ok(None);
        }
        load(conn, season, level, true)
    }

    /// The event log of one game, for its box score. `None`: no such game.
    pub fn game_log(&self, season: i32, game_id: u32) -> Result<Option<Vec<u8>>, SaveError> {
        let stored: Option<Vec<u8>> = self.conn().query_row("SELECT log FROM game_log WHERE season = ?1 AND game_id = ?2", params![season, game_id], |r| r.get(0)).optional()?;
        stored.map(|s| zstd::decode_all(&s[..]).map_err(|e| SaveError::Damaged(format!("the log of game {game_id} does not unpack ({e})")))).transpose()
    }

    /// The same log as it is stored, compressed. It is an error if the save has no such game.
    pub(crate) fn stored_log(&self, season: i32, game_id: u32) -> Result<Vec<u8>, SaveError> {
        Ok(self.conn().query_row(
            "SELECT log FROM game_log WHERE season = ?1 AND game_id = ?2",
            params![season, game_id],
            |r| r.get(0),
        )?)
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

    // Scorer v1 at 6795ad05: League::new(24, 2, 2), advanced through the
    // default offseason, verified and compressed with zstd. Game 110004,
    // play 140 was a double with the runner from first out at third.
    #[test]
    fn a_finished_season_saved_by_scorer_v1_is_rescored_on_open() {
        let path = temp("scorer-v1");
        let fixture = std::fs::read("tests/fixtures/scorer-v1.bbl.zst").unwrap();
        let original = zstd::decode_all(&fixture[..]).unwrap();
        std::fs::write(&path, &original).unwrap();

        let (spectator, view) = Save::open_read_only(&path).unwrap();
        let digest = spectator.state_digest().unwrap();
        let made = rebuild(spectator.conn(), 1).unwrap();
        let old = load(spectator.conn(), 1, Level::Post, true)
            .unwrap()
            .unwrap();
        let rescored = &made[Level::Post as usize];
        assert_eq!(old.totals().0.d2, rescored.totals().0.d2 + 1);
        assert_eq!(old.totals().0.h, rescored.totals().0.h);
        assert_ne!(old.env_row(), rescored.env_row());
        assert!(matches!(
            spectator.verify(),
            Err(SaveError::NeedsMigration { found: 1 })
        ));
        for level in Level::ALL {
            let i = level as usize;
            assert!(
                view.book.past[0].books[i] == made[i].without_splits(),
                "stale {} totals",
                level.name()
            );
            let expected = (made[i].games > 0).then_some(&made[i]);
            assert!(
                spectator.stat_book(1, level).unwrap().as_ref() == expected,
                "stale {} splits",
                level.name()
            );
        }
        drop(spectator);
        assert!(std::fs::read(&path).unwrap() == original);

        let (save, league) = Save::open(&path).unwrap();
        assert!(league.book.past == view.book.past);
        assert_eq!(save.state_digest().unwrap(), digest);
        assert_eq!(save.verify().unwrap().faults, Vec::<String>::new());
        assert!(save.stat_book(1, Level::Post).unwrap().as_ref() == Some(rescored));
        assert!(save.stat_book(1, Level::Farm).unwrap().is_none());
    }

    // Main at 9e33686a upgraded this fixture without changing its player
    // rows or run environments. Restore those rows and main's two checksums
    // after the layout upgrade, without keeping a second copy of the logs.
    fn layout_two_from_main(path: &std::path::Path) {
        let bytes = include_bytes!("../tests/fixtures/scorer-v1.bbl.zst");
        std::fs::write(path, zstd::decode_all(&bytes[..]).unwrap()).unwrap();
        let original = {
            let conn = Connection::open(path).unwrap();
            Level::ALL.map(|level| load(&conn, 1, level, true).unwrap())
        };
        let (save, _) = Save::open(path).unwrap();
        for (level, book) in Level::ALL.into_iter().zip(original) {
            if let Some(book) = book {
                write_book(save.conn(), 1, level, &book).unwrap();
            }
        }
        save.conn().execute_batch("
            UPDATE cache_stat_sum SET sum = x'5218F151D0F3B3E6220074AD8EF9793EBDD79DA8C489CF7C0CDB81A2F2A53454' WHERE level = 0;
            UPDATE cache_stat_sum SET sum = x'FF7B173D4394013F060BA8BA645EC0DA8694F4400153E17F3364D0A073A7BE5B' WHERE level = 1;
        ").unwrap();
    }

    #[test]
    fn layout_two_verifies_main_cache_without_serving_stale_stats_or_writing() {
        let path = temp("main-v2");
        layout_two_from_main(&path);
        let original = std::fs::read(&path).unwrap();
        let (reader, _) = Save::open_read_only(&path).unwrap();
        let report = reader.verify().unwrap();
        assert_eq!(report.schema_version, 2);
        assert!(report.faults.is_empty(), "{:?}", report.faults);
        let made = rebuild(reader.conn(), 1).unwrap();
        let mut changed = 0;
        for level in Level::ALL {
            let Some(old) = load(reader.conn(), 1, level, true).unwrap() else {
                continue;
            };
            let new = &made[level as usize];
            if old.env_row() != new.env_row() {
                changed += 1;
                assert!(
                    old.keys()
                        .iter()
                        .any(|&(p, t)| old.row(p, t) != new.row(p, t))
                );
            }
            assert!(reader.stat_book(1, level).unwrap().as_ref() == Some(new));
        }
        assert!(changed > 0);
        drop(reader);
        assert!(std::fs::read(&path).unwrap() == original);
        let (writer, _) = Save::open(&path).unwrap();
        assert!(writer.verify().unwrap().faults.is_empty());
        for level in Level::ALL {
            let new = &made[level as usize];
            assert!(
                load_checked(writer.conn(), 1, level, new.games, true)
                    .unwrap()
                    .as_ref()
                    == Some(new)
            );
        }
    }

    #[test]
    fn layout_two_verifies_older_scorers_but_never_loads_their_caches() {
        for version in [7, 8, 9] {
            check_versioned_cache(version);
        }
    }

    #[test]
    fn swings_without_a_crossing_change_both_lines_but_never_mix_scorers() {
        let path = temp("chases");
        let bytes = include_bytes!("../tests/fixtures/league-v1.bbl.zst");
        std::fs::write(&path, zstd::decode_all(&bytes[..]).unwrap()).unwrap();
        let (save, _) = Save::open(&path).unwrap();
        let conn = save.conn();
        let current = rebuild(conn, 1).unwrap();
        let original = rebuild_old(conn, 1, game_book_v1).unwrap();
        let rescored = rebuild_old(conn, 1, game_book_v10).unwrap();
        let mut missing = 0;
        for level in Level::ALL {
            let i = level as usize;
            let (bat, pit, _) = current[i].totals();
            let (old_bat, old_pit, _) = original[i].totals();
            assert_eq!(bat.swings, bat.zone_swings + bat.chases);
            assert_eq!(pit.swings, pit.zone_swings + pit.chases);
            assert_eq!(bat.chases, pit.chases);
            assert_eq!(old_bat.chases, old_pit.chases);
            assert_eq!(bat.swings, old_bat.swings);
            assert_eq!(pit.swings, old_pit.swings);
            assert_eq!(bat.zone_swings, old_bat.zone_swings);
            assert_eq!(pit.zone_swings, old_pit.zone_swings);
            if bat.chases == old_bat.chases {
                continue;
            }
            missing += bat.chases - old_bat.chases;

            // The same logs were upgraded before and after the chase rule
            // changed. Both were written as scorer 9, including the splits.
            let store = |format, book: &Book| {
                write_book(conn, 1, level, book).unwrap();
                let sum = book_checksum(format, 1, level, book);
                conn.execute(
                    "UPDATE cache_stat_sum SET sum = ?1 WHERE season = 1 AND level = ?2",
                    params![sum, level as u8],
                )
                .unwrap();
            };
            for format in [CacheFormat::V2, CacheFormat::Versioned(9)] {
                store(format, &original[i]);
                assert!(save.verify().unwrap().faults.is_empty());
                assert!(
                    load_checked(conn, 1, level, current[i].games, true)
                        .unwrap()
                        .is_none()
                );
            }
            store(CacheFormat::Versioned(9), &rescored[i]);
            assert!(save.verify().unwrap().faults.is_empty());

            // Even a matching checksum cannot excuse old pitching lines
            // paired with current batting lines.
            let mut mixed = rescored[i].clone();
            mixed.pit.clone_from(&original[i].pit);
            mixed.pit_split.clone_from(&original[i].pit_split);
            store(CacheFormat::Versioned(9), &mixed);
            let faults = save.verify().unwrap().faults;
            assert!(
                faults.iter().any(|f| f.contains("player rows differ")),
                "{faults:?}"
            );
            write_book(conn, 1, level, &current[i]).unwrap();
        }
        assert!(
            missing > 0,
            "fixture needs a swing without a plate crossing"
        );
    }

    /// A save from before extra bases, outs on the bases and the parks were counted verifies, and
    /// its statistics are made again. The new numbers under an old scorer's name are a fault.
    #[test]
    fn a_save_from_before_the_parks_were_counted_verifies_and_is_scored_again() {
        let path = temp("before-parks");
        let bytes = include_bytes!("../tests/fixtures/scorer-v1.bbl.zst");
        std::fs::write(&path, zstd::decode_all(&bytes[..]).unwrap()).unwrap();
        let (save, _) = Save::open(&path).unwrap();
        let conn = save.conn();
        let (now, old) = (
            rebuild(conn, 1).unwrap(),
            rebuild_old(conn, 1, game_book_v11).unwrap(),
        );
        let (now, old) = (&now[0], &old[0]);
        assert!(!now.grounds.is_empty() && old.grounds.is_empty());
        assert!(now.totals().0.xb_chances > 0 && old.totals().0.xb_chances == 0);
        for (book, sound) in [(old, true), (now, false)] {
            write_book(conn, 1, Level::Big, book).unwrap();
            let sum = book_checksum(CacheFormat::Versioned(11), 1, Level::Big, book);
            conn.execute(
                "UPDATE cache_stat_sum SET sum = ?1 WHERE season = 1 AND level = 0",
                [sum],
            )
            .unwrap();
            assert_eq!(save.verify().unwrap().faults.is_empty(), sound);
        }
        let read = load_checked(conn, 1, Level::Big, now.games, true).unwrap();
        assert!(read.is_none());
    }

    fn check_versioned_cache(version: u16) {
        let path = temp(&format!("scorer-{version}"));
        let bytes = include_bytes!("../tests/fixtures/scorer-v1.bbl.zst");
        std::fs::write(&path, zstd::decode_all(&bytes[..]).unwrap()).unwrap();
        // Upgrade the layout, then store the older scorer's rows with its
        // versioned checksum. Keep the unrescored environment as a negative case.
        let level = Level::Post;
        let old_env = {
            let conn = Connection::open(&path).unwrap();
            stored_rows(&conn, 1, level).unwrap().unwrap().1
        };
        let sign = |conn: &Connection| {
            let (games, env, rows) = stored_rows(conn, 1, level).unwrap().unwrap();
            let sum = checksum(
                CacheFormat::Versioned(version),
                1,
                level as u8,
                games,
                &env,
                rows.iter().map(|(p, t, r)| (*p, *t, r.as_slice())),
            );
            assert_eq!(
                conn.execute(
                    "UPDATE cache_stat_sum SET sum = ?1 WHERE season = 1 AND level = ?2",
                    params![sum, level as u8]
                )
                .unwrap(),
                1
            );
        };
        let made = {
            let (save, _) = Save::open(&path).unwrap();
            let old = rebuild_old(save.conn(), 1, game_book_v9).unwrap();
            write_book(save.conn(), 1, level, &old[level as usize]).unwrap();
            sign(save.conn());
            rebuild(save.conn(), 1).unwrap()
        };
        let current = &made[level as usize];
        assert_ne!(old_env, current.env_row());
        let original = std::fs::read(&path).unwrap();
        let (reader, _) = Save::open_read_only(&path).unwrap();
        let report = reader.verify().unwrap();
        assert_eq!(report.schema_version, 2);
        assert!(report.faults.is_empty(), "{:?}", report.faults);
        assert!(
            load_checked(reader.conn(), 1, level, current.games, true)
                .unwrap()
                .is_none()
        );
        assert!(reader.stat_book(1, level).unwrap().as_ref() == Some(current));
        drop(reader);
        assert!(std::fs::read(&path).unwrap() == original);

        // Recomputing an old checksum over a mix of old and new data must
        // neither pass verification nor supply the spectator's statistics.
        {
            let conn = Connection::open(&path).unwrap();
            conn.execute(
                "UPDATE cache_stat_env SET env = ?1 WHERE season = 1 AND level = ?2",
                params![old_env, level as u8],
            )
            .unwrap();
            sign(&conn);
        }
        let (reader, _) = Save::open_read_only(&path).unwrap();
        let faults = reader.verify().unwrap().faults;
        assert!(
            faults.iter().any(|f| f.contains("run environment")),
            "{faults:?}"
        );
        assert!(reader.stat_book(1, level).unwrap().as_ref() == Some(current));
    }

    #[test]
    fn layout_two_old_checksum_cannot_hide_a_mixed_run_environment() {
        let path = temp("mixed-v2");
        layout_two_from_main(&path);
        {
            let conn = Connection::open(&path).unwrap();
            let made = rebuild(&conn, 1).unwrap();
            let mut changed = 0;
            for level in Level::ALL {
                let Some((games, old_env, rows)) = stored_rows(&conn, 1, level).unwrap() else {
                    continue;
                };
                let env = made[level as usize].env_row();
                if env == old_env {
                    continue;
                }
                let sum = checksum(
                    CacheFormat::V2,
                    1,
                    level as u8,
                    games,
                    &env,
                    rows.iter().map(|(p, t, r)| (*p, *t, r.as_slice())),
                );
                changed += conn
                    .execute(
                        "UPDATE cache_stat_env SET env = ?1 WHERE season = 1 AND level = ?2",
                        params![env, level as u8],
                    )
                    .unwrap();
                conn.execute(
                    "UPDATE cache_stat_sum SET sum = ?1 WHERE season = 1 AND level = ?2",
                    params![sum, level as u8],
                )
                .unwrap();
            }
            assert!(changed > 0);
        }
        let (reader, _) = Save::open_read_only(&path).unwrap();
        let faults = reader.verify().unwrap().faults;
        assert!(
            faults.iter().any(|f| f.contains("run environment")),
            "{faults:?}"
        );
    }

    #[test]
    fn version_one_with_intact_but_rescored_lines_needs_migration() {
        let path = temp("rescore-v1");
        let bytes = include_bytes!("../tests/fixtures/league-v1-force-third.bbl.zst");
        std::fs::write(&path, zstd::decode_all(&bytes[..]).unwrap()).unwrap();
        let (reader, _) = Save::open_read_only(&path).unwrap();
        assert!(matches!(reader.verify(), Err(SaveError::NeedsMigration { found: 1 })));
        drop(reader);
        let (writer, _) = Save::open(&path).unwrap();
        assert!(writer.verify().unwrap().faults.is_empty());
    }

    #[test]
    fn version_one_recomputed_checksum_cannot_hide_a_changed_run_environment() {
        let path = temp("changed-env-v1");
        let bytes = include_bytes!("../tests/fixtures/scorer-v1.bbl.zst");
        std::fs::write(&path, zstd::decode_all(&bytes[..]).unwrap()).unwrap();
        {
            let conn = Connection::open(&path).unwrap();
            // Mix today's environment with the original player lines. Each
            // is plausible alone, but no single scorer produced this cache.
            let made = rebuild(&conn, 1).unwrap();
            let level = Level::Post;
            let (games, old_env, rows) = stored_rows(&conn, 1, level).unwrap().unwrap();
            let env = made[level as usize].env_row();
            assert_ne!(env, old_env);
            let sum = checksum(
                CacheFormat::V1,
                1,
                level as u8,
                games,
                &env,
                rows.iter().map(|(p, t, r)| (*p, *t, r.as_slice())),
            );
            assert_eq!(
                conn.execute(
                    "UPDATE cache_stat_env SET env = ?1 WHERE season = 1 AND level = ?2",
                    params![env, level as u8]
                )
                .unwrap(),
                1
            );
            assert_eq!(
                conn.execute(
                    "UPDATE cache_stat_sum SET sum = ?1 WHERE season = 1 AND level = ?2",
                    params![sum, level as u8]
                )
                .unwrap(),
                1
            );
        }
        let (reader, _) = Save::open_read_only(&path).unwrap();
        let faults = reader.verify().unwrap().faults;
        assert!(
            faults.iter().any(|f| f.contains("run environment")),
            "{faults:?}"
        );
    }

    #[test]
    fn version_one_recomputed_checksum_cannot_hide_an_empty_pitcher_row() {
        let path = temp("empty-pitcher-v1");
        let bytes = include_bytes!("../tests/fixtures/league-v1-force-third.bbl.zst");
        std::fs::write(&path, zstd::decode_all(&bytes[..]).unwrap()).unwrap();
        {
            let conn = Connection::open(&path).unwrap();
            assert_eq!(conn.execute("UPDATE cache_stat_line SET line = ?1 WHERE season = 1 AND level = 0 AND player_id = 612",
                params![Book::default().row(612, 0)]).unwrap(), 1);
            let (games, env, rows) = stored_rows(&conn, 1, Level::Big).unwrap().unwrap();
            let old = checksum(
                CacheFormat::V1,
                1,
                0,
                games,
                &env,
                rows.iter().map(|(p, t, r)| (*p, *t, r.as_slice())),
            );
            conn.execute(
                "UPDATE cache_stat_sum SET sum = ?1 WHERE season = 1 AND level = 0",
                params![old],
            )
            .unwrap();
        }
        let (reader, _) = Save::open_read_only(&path).unwrap();
        let faults = reader.verify().unwrap().faults;
        assert!(faults.iter().any(|f| f.contains("player 612")), "{faults:?}");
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
        assert!(faults.len() == 1 && faults[0].contains("statistics of season 1 (regular season)") && faults[0].contains(&format!("1 player rows differ: player {two} club")) && faults[0].contains("(changed)"), "{faults:?}");
        save.conn().execute("UPDATE cache_stat_line SET line = ?1 WHERE season = 1 AND level = 0 AND player_id = ?2", params![kept, two]).unwrap();
        // A changed run environment, and a row too many.
        save.conn().execute("UPDATE cache_stat_env SET games = games + 1 WHERE season = 2 AND level = 2", []).unwrap();
        save.conn().execute("INSERT INTO cache_stat_line VALUES (2, 0, 999999, 0, x'01')", []).unwrap();
        let faults = save.verify().unwrap().faults;
        assert!(faults.len() == 2 && faults.iter().any(|f| f.contains("run environment of season 2 (farm league)")) && faults.iter().any(|f| f.contains("statistics of season 2 (regular season)") && f.contains("player 999999 club 0 (not in the logs)")), "{faults:?}");
        // The cache is in no digest: the league's state is what it was.
        assert_eq!(save.state_digest().unwrap(), digest);

        // No cache at all (a save from before this module): opening makes it again from the
        // logs, the league has its history, and the save verifies.
        save.conn().execute_batch("DROP TABLE cache_stat_line; DROP TABLE cache_stat_env; DROP TABLE cache_stat_sum;").unwrap();
        assert!(save.stat_book(1, Level::Big).unwrap().is_none());
        assert!(!save.verify().unwrap().faults.is_empty());
        let (save, c) = reopen(save);
        assert!(c.book == a.book);
        assert_eq!(save.verify().unwrap().faults, Vec::<String>::new());
        assert_eq!(save.stat_book(1, Level::Post).unwrap().unwrap(), season_one[1]);
        assert_eq!(save.state_digest().unwrap(), digest);

        // A cache that is there but wrong (the review finding of 2026-12-15): opening the
        // save goes by no cached number it has not checked. Each time, the league that comes
        // back has the statistics and the winter's Value model of the league played in
        // memory, the cache is whole again, and the save verifies.
        let model = a.stat_model();
        let rows = |save: &Save, season: i32| -> i64 { save.conn().query_row("SELECT COUNT(*) FROM cache_stat_line WHERE season = ?1", params![season], |r| r.get(0)).unwrap() };
        let (full_one, full_two) = (rows(&save, 1), rows(&save, 2));
        let mut save = save;
        let check = |save: Save, what: &str| -> Save {
            assert!(!save.verify().unwrap().faults.is_empty(), "{what}: verify did not find it");
            let (save, c) = reopen(save);
            assert!(c.book == a.book, "{what}: the league has the damaged statistics");
            assert!(c.stat_model() == model, "{what}: the damaged statistics reached the Value model");
            assert_eq!((rows(&save, 1), rows(&save, 2)), (full_one, full_two), "{what}");
            assert_eq!(save.verify().unwrap().faults, Vec::<String>::new(), "{what}");
            for level in Level::ALL {
                assert_eq!(save.stat_book(1, level).unwrap().as_ref(), Some(&season_one[level as usize]), "{what}");
                let now = &a.book.now[level as usize];
                assert_eq!(save.stat_book(2, level).unwrap().as_ref(), (now.games > 0).then_some(now), "{what}");
            }
            save
        };
        // Every player row of the finished season deleted; its games count still matches.
        save.conn().execute("DELETE FROM cache_stat_line WHERE season = 1", []).unwrap();
        save = check(save, "all rows of season 1 deleted");
        // Some of them deleted.
        save.conn().execute("DELETE FROM cache_stat_line WHERE season = 1 AND level = 0 AND player_id % 3 = 0", []).unwrap();
        save = check(save, "a third of the rows of season 1 deleted");
        // Two players' rows swapped.
        save.conn().execute("UPDATE cache_stat_line SET line = ?1 WHERE season = 1 AND level = 0 AND player_id = ?2", params![line, two]).unwrap();
        save.conn().execute("UPDATE cache_stat_line SET line = ?1 WHERE season = 1 AND level = 0 AND player_id = ?2", params![kept, one]).unwrap();
        save = check(save, "two rows of season 1 swapped");
        // One counter changed in a row that still reads.
        let mut edited = kept.clone();
        edited[4] ^= 1;
        assert!(Book::default().take_row(two, 0, &edited, true).is_ok());
        save.conn().execute("UPDATE cache_stat_line SET line = ?1 WHERE season = 1 AND level = 0 AND player_id = ?2", params![edited, two]).unwrap();
        save = check(save, "a counter of season 1 changed");
        // A row that does not read at all, and a checksum that is gone.
        save.conn().execute("UPDATE cache_stat_line SET line = x'0109' WHERE season = 1 AND level = 2 AND player_id = (SELECT MIN(player_id) FROM cache_stat_line WHERE season = 1 AND level = 2)", []).unwrap();
        save.conn().execute("DELETE FROM cache_stat_sum WHERE season = 1 AND level = 1", []).unwrap();
        save = check(save, "an unreadable row and a missing checksum");
        // The season in progress: rows deleted and a row changed, with its games count right.
        save.conn().execute("DELETE FROM cache_stat_line WHERE season = 2 AND level = 0 AND player_id % 2 = 0", []).unwrap();
        save.conn().execute("UPDATE cache_stat_line SET line = ?1 WHERE season = 2 AND level = 2", params![edited]).unwrap();
        save = check(save, "the season in progress changed");
        // Rows that belong to nothing: a season the league has not played, a level that does
        // not exist. `verify` names each; opening removes them.
        save.conn().execute_batch("INSERT INTO cache_stat_line VALUES (99, 0, 5, 0, x'01'); INSERT INTO cache_stat_env VALUES (98, 1, 3, x'01'); INSERT INTO cache_stat_line VALUES (1, 7, 5, 0, x'01');").unwrap();
        let faults = save.verify().unwrap().faults;
        assert!(faults.len() == 3 && faults.iter().any(|f| f.contains("season 99") && f.contains("no game")) && faults.iter().any(|f| f.contains("season 98") && f.contains("no game")) && faults.iter().any(|f| f.contains("level 7")), "{faults:?}");
        save = check(save, "rows for a season and a level that do not exist");
        assert_eq!(save.state_digest().unwrap(), digest);
    }
    /// A spectator's read-only open (the league screens) has the finished seasons' statistics,
    /// the same ones a normal open has, and writes nothing: not when the cache checks, and not
    /// when a row of it was changed (the season is then made again from the logs in memory).
    #[test]
    fn a_read_only_open_has_the_finished_seasons_and_writes_nothing() {
        let off = OffConfig::default();
        let path = temp("readonly");
        let mut l = League::new(6, 2, 4).unwrap();
        let mut save = Save::create(&path, &l).unwrap();
        while save.advance_day(&mut l, 2).unwrap() {}
        save.offseason(&mut l, &off).unwrap();
        assert!(save.advance_day(&mut l, 2).unwrap());
        save.close().unwrap();
        let (full, a) = Save::open(&path).unwrap();
        assert_eq!(a.book.past.len(), 1);
        full.close().unwrap();
        let before = std::fs::read(&path).unwrap();
        let (ro, b) = Save::open_read_only(&path).unwrap();
        assert!(b.book.past == a.book.past && b.book.now == a.book.now);
        // The career page of a player of season 1 has his season 1 row.
        let id = *b.book.past[0].books[0].bat.keys().next().map(|(id, _)| id).unwrap();
        assert!(b.stat_player(id).rows.iter().any(|r| r.season == 1 && r.level == Level::Big));
        drop(ro);
        assert_eq!(std::fs::read(&path).unwrap(), before, "a read-only open wrote to the file");
        // A changed cache row: the read-only open makes the season again and still writes nothing.
        let (save, _) = Save::open(&path).unwrap();
        save.conn().execute("UPDATE cache_stat_line SET line = x'01' WHERE season = 1 AND level = 0 AND player_id = ?1", params![id]).unwrap();
        save.close().unwrap();
        let before = std::fs::read(&path).unwrap();
        let (ro, c) = Save::open_read_only(&path).unwrap();
        assert!(c.book.past == a.book.past, "the finished season was not made again from the logs");
        drop(ro);
        assert_eq!(std::fs::read(&path).unwrap(), before, "a read-only open wrote to the file");
        // A save from before the cache has no cache tables: the read-only open still makes the season.
        let (save, _) = Save::open(&path).unwrap();
        save.conn().execute_batch("DROP TABLE cache_stat_line; DROP TABLE cache_stat_env; DROP TABLE cache_stat_sum;").unwrap();
        save.close().unwrap();
        let before = std::fs::read(&path).unwrap();
        let (ro, d) = Save::open_read_only(&path).unwrap();
        assert!(d.book.past == a.book.past, "a save without the cache tables was not read");
        drop(ro);
        assert_eq!(std::fs::read(&path).unwrap(), before, "a read-only open wrote to the file");
    }

    /// A player traded in mid-season who plays for both clubs through a real save, reload,
    /// cache rebuild, offseason and `verify` (spec §11 item 13).
    #[test]
    fn a_mid_season_traded_player_through_save_and_verify() {
        use crate::trade::{Offer, Verdict};
        let threads = 2;
        let path = temp("traded");
        let mut league = League::new(8, 2, 3).unwrap();
        let mut save = Save::create(&path, &league).unwrap();
        let reopen = |save: Save| {
            save.close().unwrap();
            Save::open(&path).unwrap()
        };

        // Play day 1 so regular hitters on every club have plate appearances.
        assert!(save.advance_day(&mut league, threads).unwrap());
        assert!(league.trade_window_open());
        let book_now = &league.book.now[Level::Big as usize];
        let played_hitters = |l: &League, t: TeamId| -> Vec<PlayerId> {
            l.active[t as usize]
                .iter()
                .copied()
                .filter(|&id| {
                    !l.people[&id].player.role.is_pitcher()
                        && book_now.bat.get(&(id, t)).is_some_and(|b| b.pa > 0)
                })
                .collect()
        };
        let mut picked = None;
        'find: for a in 0..league.clubs.len() as TeamId {
            let ha = played_hitters(&league, a);
            for b in 0..league.clubs.len() as TeamId {
                if a == b {
                    continue;
                }
                for &pa in &ha {
                    for &pb in &played_hitters(&league, b) {
                        let o = Offer {
                            a,
                            b,
                            a_gives: vec![pa],
                            b_gives: vec![pb],
                            ..Offer::default()
                        };
                        // One whom his new club puts in its lineup, so that he bats there too.
                        let plays = |l: &League| {
                            let bats = |c: TeamId, id| l.lineups[c as usize].order.contains(&id);
                            bats(b, pa) || bats(a, pb)
                        };
                        let mut after = league.clone();
                        if league.floor().answer(b, &o) == Verdict::Yes
                            && after.trade(&o).is_ok()
                            && plays(&after)
                        {
                            picked = Some(o);
                            break 'find;
                        }
                    }
                }
            }
        }
        let offer =
            picked.expect("found a legal mid-season swap of two hitters who already batted");
        let rec = save
            .trade(&mut league, &offer)
            .unwrap()
            .expect("trade committed");
        assert!(league.clubs[offer.b as usize].contains(&offer.a_gives[0]));
        assert!(league.clubs[offer.a as usize].contains(&offer.b_gives[0]));
        assert!(rec.cut.is_empty() && rec.signed.is_empty());

        // Make sure both traded hitters are in their new clubs' active lineups so they bat for both clubs.
        for (club, id) in [(offer.b, offer.a_gives[0]), (offer.a, offer.b_gives[0])] {
            let c = club as usize;
            if !league.active[c].contains(&id) {
                let down = *league.active[c]
                    .iter()
                    .find(|&&x| {
                        !league.people[&x].player.role.is_pitcher()
                            && !league.lineups[c].order.contains(&x)
                            && !league.lineups[c].vs_left.contains(&x)
                    })
                    .expect("reserve hitter to swap down");
                assert_eq!(
                    save.swap_levels(&mut league, club, id, down).unwrap(),
                    Ok(())
                );
            }
            if !league.lineups[c].order.contains(&id) {
                let out = league.lineups[c].order[8];
                assert!(
                    save.edit_lineup(&mut league, club, id, out, false, bb_observe::Hand::Right)
                        .unwrap()
                );
            }
        }

        // Reload immediately after the trade and verify before finishing the season.
        (save, league) = reopen(save);
        assert_eq!(save.verify().unwrap().faults, Vec::<String>::new());

        while save.advance_day(&mut league, threads).unwrap() {}
        let season_one = league.book.now.clone();
        (save, league) = reopen(save);
        assert!(league.book.now == season_one);
        assert_eq!(save.verify().unwrap().faults, Vec::<String>::new());

        // Every player who batted for two clubs has both club rows, a combined 2TM row, and exact sums.
        let big = &league.book.now[Level::Big as usize];
        let mut both_clubs: Vec<PlayerId> = [offer.a_gives[0], offer.b_gives[0]]
            .into_iter()
            .filter(|&id| {
                let clubs = big.clubs_of(id);
                clubs.len() == 2
                    && clubs
                        .iter()
                        .all(|&t| big.bat.get(&(id, t)).is_some_and(|b| b.pa > 0))
            })
            .collect();
        both_clubs.sort_unstable();
        assert!(
            !both_clubs.is_empty(),
            "expected at least one traded hitter to bat for both clubs"
        );
        let saved_big = save.stat_book(1, Level::Big).unwrap().unwrap();
        assert_eq!(saved_big, *big);
        let leaders = league
            .stat_leaders(1, Level::Big, "pa", usize::MAX, true)
            .unwrap();
        for id in &both_clubs {
            let clubs = big.clubs_of(*id);
            let page = league.stat_player(*id);
            let s1: Vec<_> = page
                .rows
                .iter()
                .filter(|r| r.season == 1 && r.level == Level::Big)
                .collect();
            assert_eq!(
                s1.iter().map(|r| (r.team, r.clubs)).collect::<Vec<_>>(),
                vec![(Some(clubs[0]), 1), (Some(clubs[1]), 1), (None, 2)]
            );
            let mut sum = big.bat[&(*id, clubs[0])];
            sum.add(&big.bat[&(*id, clubs[1])]);
            assert_eq!(s1[2].bat, sum);
            assert_eq!(
                leaders.iter().find(|r| r.player == *id).unwrap().team,
                "2TM"
            );
        }

        // Drop the cache and reopen: the logs rebuild the same two-club rows cleanly.
        save.conn()
            .execute_batch(
                "DROP TABLE cache_stat_line; DROP TABLE cache_stat_env; DROP TABLE cache_stat_sum;",
            )
            .unwrap();
        assert!(!save.verify().unwrap().faults.is_empty());
        (save, league) = reopen(save);
        assert!(league.book.now == season_one);
        assert_eq!(save.verify().unwrap().faults, Vec::<String>::new());

        // Through an offseason and reload, the finished season retains both clubs' rows.
        save.offseason(&mut league, &OffConfig::default()).unwrap();
        (save, league) = reopen(save);
        assert_eq!(save.verify().unwrap().faults, Vec::<String>::new());
        assert_eq!(
            save.stat_book(1, Level::Big).unwrap().unwrap(),
            season_one[Level::Big as usize]
        );
        assert_eq!(
            league.stat_book(1, Level::Big).unwrap(),
            &season_one[Level::Big as usize].without_splits()
        );
        for id in &both_clubs {
            let page = league.stat_player(*id);
            let s1: Vec<_> = page
                .rows
                .iter()
                .filter(|r| r.season == 1 && r.level == Level::Big)
                .collect();
            assert_eq!(s1.len(), 3);
            assert_eq!(s1[2].clubs, 2);
        }
    }

    /// Issue #731: the current season's checked caches (`cache_stat_*`, `cache_game_derived`,
    /// and `cache_season_sum`) rebuild the exact same in-memory `League` as full log replay,
    /// catch any tampering or missing log row, fall back cleanly without writing on read-only
    /// open, repair on writable open, and clear finished seasons on offseason.
    #[test]
    fn current_season_derived_cache_matches_replay_and_catches_tampering() {
        let threads = 4;
        let path = temp("derived-cache");
        let mut league = League::new(11, 4, 6).unwrap();
        let mut save = Save::create(&path, &league).unwrap();
        while save.advance_day(&mut league, threads).unwrap() {}
        assert!(league.games.len() >= 12 && !league.farm.games.is_empty());
        assert_eq!(save.verify().unwrap().faults, Vec::<String>::new());
        let expected_digest = save.state_digest().unwrap();
        let total_games = (league.games.len() + league.farm.games.len()) as i64;
        let cached_rows: i64 = save
            .conn()
            .query_row(
                "SELECT COUNT(*) FROM cache_game_derived WHERE season = 1",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(cached_rows, total_games);

        // Full equality check between in-memory, cache-hit read-only open, cache-hit RW open,
        // and a cache-dropped copy (forced full log replay).
        let assert_same_league = |a: &League, b: &League, label: &str| {
            assert_eq!(a.games, b.games, "{label}: games");
            assert_eq!(a.records, b.records, "{label}: records");
            assert_eq!(a.wins, b.wins, "{label}: wins");
            assert_eq!(a.stats, b.stats, "{label}: stats");
            assert_eq!(a.post, b.post, "{label}: post");
            assert_eq!(a.turn, b.turn, "{label}: turn");
            assert_eq!(a.farm, b.farm, "{label}: farm");
            assert_eq!(a.arms, b.arms, "{label}: arms");
            assert_eq!(a.book, b.book, "{label}: book");
            assert_eq!(a.playoffs, b.playoffs, "{label}: playoffs");
            assert_eq!(a.digest(), b.digest(), "{label}: digest");
        };

        save.close().unwrap();
        let (ro, from_ro_cache) = Save::open_read_only(&path).unwrap();
        assert_same_league(&league, &from_ro_cache, "read-only cache hit");
        assert_eq!(ro.state_digest().unwrap(), expected_digest);
        ro.close().unwrap();

        let (rw, from_rw_cache) = Save::open(&path).unwrap();
        assert_same_league(&league, &from_rw_cache, "read-write cache hit");
        assert_eq!(rw.state_digest().unwrap(), expected_digest);

        // Copy and drop the derived cache tables: simulates an older save before this cache.
        let legacy_path = path.with_file_name("legacy-no-derived.bbl");
        rw.copy_to(&legacy_path).unwrap();
        {
            let raw = Connection::open(&legacy_path).unwrap();
            raw.execute_batch("DROP TABLE cache_game_derived; DROP TABLE cache_season_sum;")
                .unwrap();
        }
        let legacy_bytes = std::fs::read(&legacy_path).unwrap();
        let (legacy_ro, from_replay) = Save::open_read_only(&legacy_path).unwrap();
        assert_same_league(&league, &from_replay, "read-only fallback replay");
        assert_eq!(legacy_ro.verify().unwrap().faults, Vec::<String>::new());
        assert_eq!(legacy_ro.state_digest().unwrap(), expected_digest);
        legacy_ro.close().unwrap();
        assert_eq!(
            std::fs::read(&legacy_path).unwrap(),
            legacy_bytes,
            "read-only open must not modify a save without derived cache tables"
        );
        // Writable open populates the derived cache tables cleanly.
        let (legacy_rw, from_upgraded) = Save::open(&legacy_path).unwrap();
        assert_same_league(&league, &from_upgraded, "writable fallback + populate");
        assert_eq!(legacy_rw.verify().unwrap().faults, Vec::<String>::new());
        assert_eq!(legacy_rw.state_digest().unwrap(), expected_digest);
        let populated: i64 = legacy_rw
            .conn()
            .query_row(
                "SELECT COUNT(*) FROM cache_game_derived WHERE season = 1",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(populated, total_games);
        legacy_rw.close().unwrap();

        // Missing game_log row is still rejected on open even when all caches are intact.
        let missing_log = path.with_file_name("missing-log.bbl");
        rw.copy_to(&missing_log).unwrap();
        let first_id = league.games[0].game_id;
        {
            let raw = Connection::open(&missing_log).unwrap();
            raw.execute(
                "DELETE FROM game_log WHERE season = 1 AND game_id = ?1",
                params![first_id],
            )
            .unwrap();
        }
        match Save::open(&missing_log) {
            Err(SaveError::Damaged(msg)) => {
                assert_eq!(msg, format!("game {first_id} has no log"));
            }
            Err(e) => panic!("expected Damaged missing log error, got {e:?}"),
            Ok(_) => panic!("expected missing log save to fail to open"),
        }

        // Tampering cases: each must be reported by verify(), bypassed without writing on
        // open_read_only(), and repaired on open().
        let second_id = league.games[1].game_id;
        let row_a: Vec<u8> = rw
            .conn()
            .query_row(
                "SELECT data FROM cache_game_derived WHERE season = 1 AND game_id = ?1",
                params![first_id],
                |r| r.get(0),
            )
            .unwrap();
        let row_b: Vec<u8> = rw
            .conn()
            .query_row(
                "SELECT data FROM cache_game_derived WHERE season = 1 AND game_id = ?1",
                params![second_id],
                |r| r.get(0),
            )
            .unwrap();
        let mut flipped = row_a.clone();
        *flipped.last_mut().unwrap() ^= 1;
        rw.close().unwrap();

        type TamperCase = (&'static str, Box<dyn Fn(&Connection)>);
        let cases: Vec<TamperCase> = vec![
            (
                "edited derived row",
                Box::new(move |c| {
                    c.execute(
                        "UPDATE cache_game_derived SET data = ?1 WHERE season = 1 AND game_id = ?2",
                        params![flipped, first_id],
                    )
                    .unwrap();
                }),
            ),
            (
                "swapped derived rows",
                Box::new(move |c| {
                    c.execute(
                        "UPDATE cache_game_derived SET data = ?1 WHERE season = 1 AND game_id = ?2",
                        params![row_b, first_id],
                    )
                    .unwrap();
                    c.execute(
                        "UPDATE cache_game_derived SET data = ?1 WHERE season = 1 AND game_id = ?2",
                        params![row_a, second_id],
                    )
                    .unwrap();
                }),
            ),
            (
                "deleted derived row",
                Box::new(move |c| {
                    c.execute(
                        "DELETE FROM cache_game_derived WHERE season = 1 AND game_id = ?1",
                        params![first_id],
                    )
                    .unwrap();
                }),
            ),
            (
                "corrupted season checksum",
                Box::new(|c| {
                    c.execute(
                        "UPDATE cache_season_sum SET sum = zeroblob(32) WHERE season = 1",
                        [],
                    )
                    .unwrap();
                }),
            ),
            (
                "missing season checksum",
                Box::new(|c| {
                    c.execute("DELETE FROM cache_season_sum WHERE season = 1", [])
                        .unwrap();
                }),
            ),
            (
                "stray derived season row",
                Box::new(|c| {
                    c.execute(
                        "INSERT INTO cache_game_derived VALUES (99, 9900001, x'01')",
                        [],
                    )
                    .unwrap();
                }),
            ),
        ];

        for (label, tamper) in cases {
            {
                let raw = Connection::open(&path).unwrap();
                tamper(&raw);
            }
            let tampered_bytes = std::fs::read(&path).unwrap();
            let (ro, ro_league) = Save::open_read_only(&path).unwrap();
            assert!(
                !ro.verify().unwrap().faults.is_empty(),
                "{label}: verify did not report tampering"
            );
            assert_same_league(&league, &ro_league, &format!("{label} (read-only)"));
            ro.close().unwrap();
            assert_eq!(
                std::fs::read(&path).unwrap(),
                tampered_bytes,
                "{label}: read-only open wrote to the file"
            );

            let (repaired, rw_league) = Save::open(&path).unwrap();
            assert_same_league(&league, &rw_league, &format!("{label} (repaired)"));
            assert_eq!(
                repaired.verify().unwrap().faults,
                Vec::<String>::new(),
                "{label}"
            );
            assert_eq!(repaired.state_digest().unwrap(), expected_digest, "{label}");
            repaired.close().unwrap();
        }

        // Offseason clears finished season's derived rows; season 2 starts fresh.
        let (mut save, mut league) = Save::open(&path).unwrap();
        save.offseason(&mut league, &OffConfig::default()).unwrap();
        let remaining: i64 = save
            .conn()
            .query_row("SELECT COUNT(*) FROM cache_game_derived", [], |r| r.get(0))
            .unwrap();
        let remaining_sums: i64 = save
            .conn()
            .query_row("SELECT COUNT(*) FROM cache_season_sum", [], |r| r.get(0))
            .unwrap();
        assert_eq!((remaining, remaining_sums), (0, 0));
        assert_eq!(save.verify().unwrap().faults, Vec::<String>::new());

        assert!(save.advance_day(&mut league, threads).unwrap());
        save.close().unwrap();
        let (save, reopened_s2) = Save::open(&path).unwrap();
        assert_same_league(&league, &reopened_s2, "season 2 cache hit");
        assert_eq!(save.verify().unwrap().faults, Vec::<String>::new());
    }
}
