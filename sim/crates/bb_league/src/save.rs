//! A league save: one SQLite file (league-spec §9, L21; build step B2, first part).
//!
//! **What this part does.** A league is written to a `.bbl` file when it is made. Each league
//! day, regular season or playoff, is played in memory and then written in one transaction
//! (§9.5): the day's results, every game's event log (compressed), the playoff state, the
//! league's position and the day's digest. A crash before the commit leaves the day before
//! intact, and the lost day plays again the same way. Opening a file checks it and resumes at
//! the last committed day (§9.6).
//!
//! **Truth is stored; what follows from truth is derived** (§9.1, D9). Stored: the seed and
//! sizes, clubs, every player's truth (the canonical bytes the digests hash), who is on which
//! club, each club's lineup and rotation, the schedule, the results and logs, the playoff
//! series. Rebuilt on open from the results and the logs: records, head-to-head wins, season
//! lines and each club's turn in its rotation.
//!
//! **The digest chain** (§9.8): `chain(day) = BLAKE3(chain(day before) ‖ day ‖ each game of
//! the day in id order: id, runs, game digest ‖ playoff stage ‖ champion)`. Two runs agree
//! until the first day that differs.
//!
//! **Not here yet** (later parts of B2 and later steps): contracts, transactions, load
//! records, CPU GM state, belief tables and the `cache_*` tables (nothing of them exists);
//! the live-game checkpoint (§9.7: the game's `SaveState` is PLAN M6 work); migrations
//! (there is one schema version); the crash-injection test.

use crate::bootstrap::Person;
use crate::codec::{Dec, DecodeError};
use crate::lineup::Lineup;
use crate::player::{Enc, PlayerId, TeamId};
use crate::schedule::{Schedule, ScheduledGame, Series};
use crate::season::{ClubRecord, GameRecord, League, Playoffs, PlayoffSeries, Stats};
use crate::stream::Seeds;
use crate::teams::Team;
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use std::collections::BTreeMap;
use std::path::Path;

/// "BBLG": marks a file as a league save (`PRAGMA application_id`).
pub const APPLICATION_ID: i32 = 0x4242_4C47;
/// The table layout's version (`PRAGMA user_version`, `meta.schema_version`).
pub const SCHEMA_VERSION: i32 = 1;
/// zstd level of a stored event log [E].
pub const LOG_ZSTD_LEVEL: i32 = 9;

#[derive(Debug)]
pub enum SaveError {
    Sqlite(rusqlite::Error),
    Io(std::io::Error),
    /// The file is not a league save.
    NotALeagueFile,
    /// The save was made by a newer build.
    NewerSchema { found: i32, supported: i32 },
    /// The save is older and there is no migration for it.
    NeedsMigration { found: i32 },
    /// The file is a league save but its contents do not hold together.
    Damaged(String),
    /// A league can be put in a new file only before its first game.
    NotAtTheStart,
}

impl From<rusqlite::Error> for SaveError {
    fn from(e: rusqlite::Error) -> Self {
        SaveError::Sqlite(e)
    }
}
impl From<std::io::Error> for SaveError {
    fn from(e: std::io::Error) -> Self {
        SaveError::Io(e)
    }
}
impl From<DecodeError> for SaveError {
    fn from(e: DecodeError) -> Self {
        SaveError::Damaged(e.0.to_string())
    }
}

impl core::fmt::Display for SaveError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            SaveError::Sqlite(e) => write!(f, "the save file could not be read or written: {e}"),
            SaveError::Io(e) => write!(f, "file error: {e}"),
            SaveError::NotALeagueFile => write!(f, "this file is not a league save"),
            SaveError::NewerSchema { found, supported } => write!(f, "this save is from a newer version (layout {found}; this build reads up to {supported})"),
            SaveError::NeedsMigration { found } => write!(f, "this save has the old layout {found} and must be migrated"),
            SaveError::Damaged(why) => write!(f, "this save is damaged: {why}"),
            SaveError::NotAtTheStart => write!(f, "a league can be put in a new file only before its first game"),
        }
    }
}

const SCHEMA: &str = "
CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL) WITHOUT ROWID;
CREATE TABLE schema_migrations (version INTEGER PRIMARY KEY, applied TEXT NOT NULL);
CREATE TABLE save_log (id INTEGER PRIMARY KEY AUTOINCREMENT, at TEXT NOT NULL, what TEXT NOT NULL);
CREATE TABLE league_config (key TEXT PRIMARY KEY, value INTEGER NOT NULL) WITHOUT ROWID;
CREATE TABLE league_state (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    season INTEGER NOT NULL,
    day INTEGER NOT NULL,
    playoff_stage INTEGER NOT NULL,
    playoff_round_start INTEGER NOT NULL,
    champion INTEGER
);
CREATE TABLE team (
    id INTEGER PRIMARY KEY,
    city TEXT NOT NULL,
    nickname TEXT NOT NULL,
    abbr TEXT NOT NULL UNIQUE,
    league INTEGER NOT NULL,
    division INTEGER NOT NULL,
    rival INTEGER NOT NULL REFERENCES team(id) DEFERRABLE INITIALLY DEFERRED
);
CREATE TABLE player (
    id INTEGER PRIMARY KEY,
    role INTEGER NOT NULL,
    given TEXT NOT NULL,
    family TEXT NOT NULL,
    class_season INTEGER NOT NULL,
    draft_age INTEGER NOT NULL,
    identity BLOB NOT NULL
);
CREATE TABLE player_blueprint (player_id INTEGER PRIMARY KEY REFERENCES player(id), blueprint BLOB NOT NULL);
CREATE TABLE player_attr (player_id INTEGER PRIMARY KEY REFERENCES player(id), attrs BLOB NOT NULL);
CREATE TABLE roster_slot (
    player_id INTEGER PRIMARY KEY REFERENCES player(id),
    team_id INTEGER REFERENCES team(id),
    level TEXT NOT NULL CHECK (level IN ('active', 'farm', 'pool')),
    ord INTEGER NOT NULL
);
CREATE TABLE team_orders (team_id INTEGER PRIMARY KEY REFERENCES team(id), orders BLOB NOT NULL);
CREATE TABLE schedule_series (
    id INTEGER PRIMARY KEY,
    season INTEGER NOT NULL,
    round INTEGER NOT NULL,
    home INTEGER NOT NULL REFERENCES team(id),
    away INTEGER NOT NULL REFERENCES team(id),
    games INTEGER NOT NULL,
    first_day INTEGER NOT NULL
);
CREATE TABLE schedule_game (
    game_id INTEGER PRIMARY KEY,
    season INTEGER NOT NULL,
    day INTEGER NOT NULL,
    home INTEGER NOT NULL REFERENCES team(id),
    away INTEGER NOT NULL REFERENCES team(id),
    series_id INTEGER NOT NULL REFERENCES schedule_series(id)
);
CREATE TABLE schedule_info (season INTEGER PRIMARY KEY, days INTEGER NOT NULL, rounds INTEGER NOT NULL, attempt INTEGER NOT NULL);
CREATE TABLE playoff_series (
    ord INTEGER PRIMARY KEY,
    season INTEGER NOT NULL,
    name TEXT NOT NULL,
    high INTEGER NOT NULL REFERENCES team(id),
    low INTEGER NOT NULL REFERENCES team(id),
    best_of INTEGER NOT NULL,
    wins_high INTEGER NOT NULL,
    wins_low INTEGER NOT NULL,
    games TEXT NOT NULL
);
CREATE TABLE game_result (
    game_id INTEGER PRIMARY KEY,
    season INTEGER NOT NULL,
    day INTEGER NOT NULL,
    home INTEGER NOT NULL REFERENCES team(id),
    away INTEGER NOT NULL REFERENCES team(id),
    runs_away INTEGER NOT NULL,
    runs_home INTEGER NOT NULL,
    innings INTEGER NOT NULL,
    starter_away INTEGER NOT NULL REFERENCES player(id),
    starter_home INTEGER NOT NULL REFERENCES player(id),
    playoff INTEGER NOT NULL,
    digest BLOB NOT NULL,
    log_bytes INTEGER NOT NULL
);
CREATE TABLE game_log (game_id INTEGER PRIMARY KEY REFERENCES game_result(game_id), log BLOB NOT NULL);
CREATE TABLE day_commit (day INTEGER PRIMARY KEY, season INTEGER NOT NULL, digest BLOB NOT NULL, chain BLOB NOT NULL);
";

/// The tables of the full-state digest, in hashing order (§9.8 item 1: every table but
/// `meta`, `schema_migrations` and `save_log`).
const DIGEST_TABLES: [&str; 15] =
    ["league_config", "league_state", "team", "player", "player_blueprint", "player_attr", "roster_slot", "team_orders", "schedule_series", "schedule_game", "schedule_info", "playoff_series", "game_result", "game_log", "day_commit"];

/// An open league save.
pub struct Save {
    conn: Connection,
    /// The digest chain at the last committed day (zeros before the first).
    chain: [u8; 32],
}

/// What `verify` found (§9.10 item 2).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct VerifyReport {
    pub games: u32,
    pub days: u32,
    pub log_bytes_raw: u64,
    pub log_bytes_stored: u64,
    /// Every fault found; empty when the save is good.
    pub faults: Vec<String>,
}

fn lineup_bytes(l: &Lineup) -> Vec<u8> {
    let mut e = Enc::new();
    l.field.iter().for_each(|id| e.u32(*id));
    e.u32(l.dh);
    l.order.iter().for_each(|id| e.u32(*id));
    e.u32(l.rotation.len() as u32);
    l.rotation.iter().for_each(|id| e.u32(*id));
    e.u32(l.numbers.len() as u32);
    for (id, n) in &l.numbers {
        e.u32(*id);
        e.u8(*n);
    }
    e.0
}

fn lineup_from(b: &[u8]) -> Result<Lineup, DecodeError> {
    let mut d = Dec::new(b);
    let mut field = [0; 8];
    for x in field.iter_mut() {
        *x = d.u32()?;
    }
    let dh = d.u32()?;
    let mut order = [0; 9];
    for x in order.iter_mut() {
        *x = d.u32()?;
    }
    let n = d.u32()?;
    let rotation = (0..n).map(|_| d.u32()).collect::<Result<Vec<_>, _>>()?;
    let n = d.u32()?;
    let mut numbers = BTreeMap::new();
    for _ in 0..n {
        let id = d.u32()?;
        numbers.insert(id, d.u8()?);
    }
    d.done()?;
    Ok(Lineup { field, dh, order, rotation, numbers })
}

fn digest32(b: Vec<u8>) -> Result<[u8; 32], SaveError> {
    b.try_into().map_err(|_| SaveError::Damaged("a digest is not 32 bytes".to_string()))
}

/// The digest of one day: its games in id order, then where the playoffs stand.
fn day_digest(prev: &[u8; 32], day: u16, games: &[GameRecord], playoffs: Option<&Playoffs>) -> ([u8; 32], [u8; 32]) {
    let mut e = Enc::new();
    e.u16(day);
    e.u32(games.len() as u32);
    for g in games {
        e.u32(g.game_id);
        e.u16(g.runs[0]);
        e.u16(g.runs[1]);
        e.bytes(&g.digest);
    }
    e.u8(playoffs.map_or(0, |p| p.stage));
    e.u16(playoffs.and_then(|p| p.champion).unwrap_or(TeamId::MAX));
    let digest = *e.digest().as_bytes();
    let mut c = Enc::new();
    c.bytes(prev);
    c.bytes(&digest);
    (digest, *c.digest().as_bytes())
}

impl Save {
    fn configure(conn: &Connection) -> Result<(), SaveError> {
        // §9.5: WAL, full sync, foreign keys, one writer.
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "FULL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        conn.pragma_update(None, "locking_mode", "EXCLUSIVE")?;
        Ok(())
    }

    /// Write a new league to a new file. The league must not have played a game.
    pub fn create(path: &Path, league: &League) -> Result<Save, SaveError> {
        if league.day != 0 || !league.games.is_empty() {
            return Err(SaveError::NotAtTheStart);
        }
        if path.exists() {
            return Err(SaveError::Io(std::io::Error::new(std::io::ErrorKind::AlreadyExists, "the save file already exists")));
        }
        let mut conn = Connection::open(path)?;
        conn.pragma_update(None, "application_id", APPLICATION_ID)?;
        conn.pragma_update(None, "user_version", SCHEMA_VERSION)?;
        Self::configure(&conn)?;
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute_batch(SCHEMA)?;
        tx.execute("INSERT INTO meta VALUES ('schema_version', ?1)", params![SCHEMA_VERSION.to_string()])?;
        tx.execute("INSERT INTO schema_migrations VALUES (?1, datetime('now'))", params![SCHEMA_VERSION])?;
        tx.execute("INSERT INTO save_log (at, what) VALUES (datetime('now'), 'created')", [])?;
        // `next_player_id` moves only in the offseason, which the save does not hold yet (B3).
        for (k, v) in [("league_seed_low", (league.seeds.league_seed & 0xFFFF_FFFF) as i64), ("league_seed_high", (league.seeds.league_seed >> 32) as i64), ("clubs", league.teams.len() as i64), ("games", league.games_each as i64), ("next_player_id", league.next_player_id as i64)] {
            tx.execute("INSERT INTO league_config VALUES (?1, ?2)", params![k, v])?;
        }
        tx.execute("INSERT INTO league_state VALUES (1, ?1, 0, 0, 0, NULL)", params![league.season])?;
        for t in &league.teams {
            tx.execute("INSERT INTO team VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)", params![t.id, t.city, t.nickname, t.abbr, t.league, t.division, t.rival])?;
        }
        for p in league.people.values() {
            let (mut id, mut bp, mut at) = (Enc::new(), Enc::new(), Enc::new());
            p.player.encode(&mut id);
            p.blueprint.encode(&mut bp);
            p.attrs.encode(&mut at);
            tx.execute("INSERT INTO player VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)", params![p.player.id, p.player.role as u8, p.player.given, p.player.family, p.player.class_season, p.player.draft_age, id.0])?;
            tx.execute("INSERT INTO player_blueprint VALUES (?1, ?2)", params![p.player.id, bp.0])?;
            tx.execute("INSERT INTO player_attr VALUES (?1, ?2)", params![p.player.id, at.0])?;
        }
        for (t, club) in league.clubs.iter().enumerate() {
            for (ord, id) in club.iter().enumerate() {
                let level = if league.active[t].contains(id) { "active" } else { "farm" };
                tx.execute("INSERT INTO roster_slot VALUES (?1, ?2, ?3, ?4)", params![id, t as i64, level, ord as i64])?;
            }
            tx.execute("INSERT INTO team_orders VALUES (?1, ?2)", params![t as i64, lineup_bytes(&league.lineups[t])])?;
        }
        for (ord, id) in league.free_agents.iter().enumerate() {
            tx.execute("INSERT INTO roster_slot VALUES (?1, NULL, 'pool', ?2)", params![id, ord as i64])?;
        }
        let s = &league.schedule;
        tx.execute("INSERT INTO schedule_info VALUES (?1, ?2, ?3, ?4)", params![s.season, s.days, s.rounds, s.attempt])?;
        for (i, x) in s.series.iter().enumerate() {
            tx.execute("INSERT INTO schedule_series VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)", params![i as i64, s.season, x.round, x.home, x.away, x.games, x.first_day])?;
        }
        for g in &s.games {
            tx.execute("INSERT INTO schedule_game VALUES (?1, ?2, ?3, ?4, ?5, ?6)", params![g.game_id, s.season, g.day, g.home, g.away, g.series])?;
        }
        tx.commit()?;
        Ok(Save { conn, chain: [0; 32] })
    }

    /// Open a save, check it, and rebuild the league at its last committed day (§9.6).
    pub fn open(path: &Path) -> Result<(Save, League), SaveError> {
        if !path.exists() {
            return Err(SaveError::Io(std::io::Error::new(std::io::ErrorKind::NotFound, "no such save file")));
        }
        let conn = Connection::open(path)?;
        let app: i32 = conn.query_row("PRAGMA application_id", [], |r| r.get(0)).map_err(|_| SaveError::NotALeagueFile)?;
        if app != APPLICATION_ID {
            return Err(SaveError::NotALeagueFile);
        }
        let version: i32 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if version > SCHEMA_VERSION {
            return Err(SaveError::NewerSchema { found: version, supported: SCHEMA_VERSION });
        }
        if version < SCHEMA_VERSION {
            return Err(SaveError::NeedsMigration { found: version });
        }
        Self::configure(&conn)?;
        let check: String = conn.query_row("PRAGMA quick_check", [], |r| r.get(0))?;
        if check != "ok" {
            return Err(SaveError::Damaged(check));
        }
        let config = |key: &str| -> Result<i64, SaveError> { Ok(conn.query_row("SELECT value FROM league_config WHERE key = ?1", params![key], |r| r.get(0))?) };
        let seeds = Seeds::new((config("league_seed_high")? as u64) << 32 | config("league_seed_low")? as u64);
        let (season, day, stage, round_start, champion): (i32, u16, u8, u32, Option<TeamId>) = conn.query_row("SELECT season, day, playoff_stage, playoff_round_start, champion FROM league_state WHERE id = 1", [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?;
        let teams: Vec<Team> = conn
            .prepare("SELECT id, city, nickname, abbr, league, division, rival FROM team ORDER BY id")?
            .query_map([], |r| Ok(Team { id: r.get(0)?, city: r.get(1)?, nickname: r.get(2)?, abbr: r.get(3)?, league: r.get(4)?, division: r.get(5)?, rival: r.get(6)? }))?
            .collect::<Result<_, _>>()?;
        let n = teams.len();
        let mut people = BTreeMap::new();
        {
            let mut q = conn.prepare("SELECT p.id, p.identity, b.blueprint, a.attrs FROM player p JOIN player_blueprint b ON b.player_id = p.id JOIN player_attr a ON a.player_id = p.id ORDER BY p.id")?;
            let rows = q.query_map([], |r| Ok((r.get::<_, PlayerId>(0)?, r.get::<_, Vec<u8>>(1)?, r.get::<_, Vec<u8>>(2)?, r.get::<_, Vec<u8>>(3)?)))?;
            for row in rows {
                let (id, identity, blueprint, attrs) = row?;
                let (mut di, mut db, mut da) = (Dec::new(&identity), Dec::new(&blueprint), Dec::new(&attrs));
                let person = Person { player: crate::player::Player::decode(&mut di)?, blueprint: crate::player::Blueprint::decode(&mut db)?, attrs: crate::attr::Attrs::decode(&mut da)? };
                di.done()?;
                db.done()?;
                da.done()?;
                if person.player.id != id {
                    return Err(SaveError::Damaged(format!("player row {id} holds player {}", person.player.id)));
                }
                people.insert(id, person);
            }
        }
        let mut clubs = vec![Vec::new(); n];
        let mut active = vec![Vec::new(); n];
        let mut free_agents = Vec::new();
        {
            let mut q = conn.prepare("SELECT player_id, team_id, level FROM roster_slot ORDER BY team_id, ord")?;
            let rows = q.query_map([], |r| Ok((r.get::<_, PlayerId>(0)?, r.get::<_, Option<u32>>(1)?.map(|t| t as usize), r.get::<_, String>(2)?)))?;
            for row in rows {
                let (id, team, level) = row?;
                match team {
                    Some(t) if t < n => {
                        clubs[t].push(id);
                        if level == "active" {
                            active[t].push(id);
                        }
                    }
                    Some(t) => return Err(SaveError::Damaged(format!("a roster slot names club {t}"))),
                    None => free_agents.push(id),
                }
            }
        }
        active.iter_mut().for_each(|a| a.sort_unstable());
        let lineups: Vec<Lineup> = conn.prepare("SELECT orders FROM team_orders ORDER BY team_id")?.query_map([], |r| r.get::<_, Vec<u8>>(0))?.map(|b| Ok::<_, SaveError>(lineup_from(&b?)?)).collect::<Result<_, _>>()?;
        if lineups.len() != n {
            return Err(SaveError::Damaged(format!("{} clubs, {} lineups", n, lineups.len())));
        }
        let (days, rounds, attempt): (u16, u16, u32) = conn.query_row("SELECT days, rounds, attempt FROM schedule_info WHERE season = ?1", params![season], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        let series: Vec<Series> = conn
            .prepare("SELECT round, home, away, games, first_day FROM schedule_series WHERE season = ?1 ORDER BY id")?
            .query_map(params![season], |r| Ok(Series { round: r.get(0)?, home: r.get(1)?, away: r.get(2)?, games: r.get(3)?, first_day: r.get(4)? }))?
            .collect::<Result<_, _>>()?;
        let games: Vec<ScheduledGame> = conn
            .prepare("SELECT game_id, day, home, away, series_id FROM schedule_game WHERE season = ?1 ORDER BY game_id")?
            .query_map(params![season], |r| Ok(ScheduledGame { game_id: r.get(0)?, day: r.get(1)?, home: r.get(2)?, away: r.get(3)?, series: r.get(4)? }))?
            .collect::<Result<_, _>>()?;
        let schedule = Schedule { season, teams: n as u16, days, rounds, attempt, series, games };
        let mut league = League {
            seeds,
            season,
            teams,
            people,
            clubs,
            free_agents,
            schedule,
            lineups,
            active,
            turn: vec![0; n],
            day: 0,
            games: Vec::new(),
            records: vec![ClubRecord::default(); n],
            wins: vec![vec![0; n]; n],
            stats: Stats::default(),
            post: Stats::default(),
            playoffs: None,
            day_logs: Vec::new(),
            next_player_id: config("next_player_id")? as PlayerId,
            games_each: config("games")? as u16,
            history: Vec::new(),
        };
        // Derived state: replay the books from the results and the logs (D9).
        {
            let mut q = conn.prepare("SELECT r.game_id, r.day, r.home, r.away, r.runs_away, r.runs_home, r.innings, r.starter_away, r.starter_home, r.playoff, r.digest, r.log_bytes, l.log FROM game_result r JOIN game_log l ON l.game_id = r.game_id WHERE r.season = ?1 ORDER BY r.game_id")?;
            let rows = q.query_map(params![season], |r| {
                Ok((GameRecord { game_id: r.get(0)?, day: r.get(1)?, home: r.get(2)?, away: r.get(3)?, runs: [r.get(4)?, r.get(5)?], innings: r.get(6)?, starters: [r.get(7)?, r.get(8)?], playoff: r.get(9)?, digest: [0; 32], log_bytes: r.get(11)? }, r.get::<_, Vec<u8>>(10)?, r.get::<_, Vec<u8>>(12)?))
            })?;
            for row in rows {
                let (mut g, digest, stored) = row?;
                g.digest = digest32(digest)?;
                let log = zstd::decode_all(&stored[..])?;
                if g.home as usize >= n || g.away as usize >= n {
                    return Err(SaveError::Damaged(format!("game {} names a club that is not in the league", g.game_id)));
                }
                league.merge(g, &log).map_err(|e| SaveError::Damaged(format!("the log of game {}: {e:?}", g.game_id)))?;
                league.turn[g.home as usize] += 1;
                league.turn[g.away as usize] += 1;
            }
        }
        league.day = day;
        let series: Vec<PlayoffSeries> = conn
            .prepare("SELECT name, high, low, best_of, wins_high, wins_low, games FROM playoff_series WHERE season = ?1 ORDER BY ord")?
            .query_map(params![season], |r| {
                let games: String = r.get(6)?;
                Ok(PlayoffSeries { name: r.get(0)?, high: r.get(1)?, low: r.get(2)?, best_of: r.get(3)?, wins: [r.get(4)?, r.get(5)?], games: games.split(',').filter(|x| !x.is_empty()).filter_map(|x| x.parse().ok()).collect() })
            })?
            .collect::<Result<_, _>>()?;
        if stage > 0 {
            league.playoffs = Some(Playoffs { field: league.playoff_field(), series, round_start: round_start as usize, stage, champion });
        }
        let chain = match conn.query_row("SELECT chain FROM day_commit ORDER BY day DESC LIMIT 1", [], |r| r.get::<_, Vec<u8>>(0)).optional()? {
            Some(c) => digest32(c)?,
            None => [0; 32],
        };
        Ok((Save { conn, chain }, league))
    }

    /// Play the league's next day and commit it: all of the day or none of it (§9.5).
    /// `false`: the season and the playoffs are over; nothing was written.
    pub fn advance_day(&mut self, league: &mut League, threads: usize) -> Result<bool, SaveError> {
        let before = league.games.len();
        if !league.advance_day(threads) {
            return Ok(false);
        }
        self.commit_day(league, before)?;
        Ok(true)
    }

    /// Write the day the league has just played (its games from index `first` on).
    fn commit_day(&mut self, league: &mut League, first: usize) -> Result<(), SaveError> {
        let logs = std::mem::take(&mut league.day_logs);
        let games = &league.games[first..];
        let (digest, chain) = day_digest(&self.chain, league.day, games, league.playoffs.as_ref());
        let tx = self.conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        for g in games {
            let log = &logs.iter().find(|(id, _)| *id == g.game_id).ok_or_else(|| SaveError::Damaged(format!("game {} has no log to save", g.game_id)))?.1;
            tx.execute(
                "INSERT INTO game_result VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
                params![g.game_id, league.season, g.day, g.home, g.away, g.runs[0], g.runs[1], g.innings, g.starters[0], g.starters[1], g.playoff, &g.digest[..], g.log_bytes],
            )?;
            tx.execute("INSERT INTO game_log VALUES (?1, ?2)", params![g.game_id, zstd::encode_all(&log[..], LOG_ZSTD_LEVEL)?])?;
        }
        if let Some(p) = &league.playoffs {
            for (ord, s) in p.series.iter().enumerate() {
                let ids = s.games.iter().map(|g| g.to_string()).collect::<Vec<_>>().join(",");
                tx.execute(
                    "INSERT INTO playoff_series VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9) ON CONFLICT (ord) DO UPDATE SET wins_high = excluded.wins_high, wins_low = excluded.wins_low, games = excluded.games",
                    params![ord as i64, league.season, s.name, s.high, s.low, s.best_of, s.wins[0], s.wins[1], ids],
                )?;
            }
        }
        let p = league.playoffs.as_ref();
        tx.execute("UPDATE league_state SET day = ?1, playoff_stage = ?2, playoff_round_start = ?3, champion = ?4 WHERE id = 1", params![league.day, p.map_or(0, |p| p.stage), p.map_or(0, |p| p.round_start as i64), p.and_then(|p| p.champion)])?;
        tx.execute("INSERT INTO day_commit VALUES (?1, ?2, ?3, ?4)", params![league.day, league.season, &digest[..], &chain[..]])?;
        tx.commit()?;
        self.chain = chain;
        Ok(())
    }

    /// The digest chain at the last committed day.
    pub fn chain(&self) -> [u8; 32] {
        self.chain
    }

    /// The full-state digest (§9.8 item 1): every table but `meta`, `schema_migrations` and
    /// `save_log`, in a fixed order, rows sorted by their keys. Stored logs are hashed as
    /// stored (compressed).
    pub fn state_digest(&self) -> Result<[u8; 32], SaveError> {
        use rusqlite::types::ValueRef;
        let mut e = Enc::new();
        for table in DIGEST_TABLES {
            e.str(table);
            let mut q = self.conn.prepare(&format!("SELECT * FROM {table} ORDER BY 1"))?;
            let columns = q.column_count();
            let mut rows = q.query([])?;
            while let Some(r) = rows.next()? {
                for c in 0..columns {
                    match r.get_ref(c)? {
                        ValueRef::Null => e.u8(0),
                        ValueRef::Integer(v) => {
                            e.u8(1);
                            e.u64(v as u64);
                        }
                        ValueRef::Real(v) => {
                            e.u8(2);
                            e.f64(v);
                        }
                        ValueRef::Text(t) => {
                            e.u8(3);
                            e.u32(t.len() as u32);
                            e.bytes(t);
                        }
                        ValueRef::Blob(b) => {
                            e.u8(4);
                            e.u32(b.len() as u32);
                            e.bytes(b);
                        }
                    }
                }
            }
        }
        Ok(*e.digest().as_bytes())
    }

    /// Check the whole save (§9.10 item 2): SQLite's own checks, every log against its
    /// stored digest, and the digest chain from the first day.
    pub fn verify(&self) -> Result<VerifyReport, SaveError> {
        let mut rep = VerifyReport::default();
        let check: String = self.conn.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
        if check != "ok" {
            rep.faults.push(format!("integrity check: {check}"));
        }
        let broken: i64 = self.conn.prepare("PRAGMA foreign_key_check")?.query_map([], |_| Ok(()))?.count() as i64;
        if broken > 0 {
            rep.faults.push(format!("{broken} rows point at rows that do not exist"));
        }
        let mut by_day: BTreeMap<u16, Vec<GameRecord>> = BTreeMap::new();
        {
            let mut q = self.conn.prepare("SELECT r.game_id, r.day, r.home, r.away, r.runs_away, r.runs_home, r.innings, r.starter_away, r.starter_home, r.playoff, r.digest, r.log_bytes, l.log FROM game_result r LEFT JOIN game_log l ON l.game_id = r.game_id ORDER BY r.game_id")?;
            let rows = q.query_map([], |r| {
                Ok((GameRecord { game_id: r.get(0)?, day: r.get(1)?, home: r.get(2)?, away: r.get(3)?, runs: [r.get(4)?, r.get(5)?], innings: r.get(6)?, starters: [r.get(7)?, r.get(8)?], playoff: r.get(9)?, digest: [0; 32], log_bytes: r.get(11)? }, r.get::<_, Vec<u8>>(10)?, r.get::<_, Option<Vec<u8>>>(12)?))
            })?;
            for row in rows {
                let (mut g, digest, stored) = row?;
                rep.games += 1;
                g.digest = digest32(digest)?;
                match stored {
                    None => rep.faults.push(format!("game {} has no log", g.game_id)),
                    Some(stored) => {
                        rep.log_bytes_stored += stored.len() as u64;
                        match zstd::decode_all(&stored[..]) {
                            Err(e) => rep.faults.push(format!("game {}: the log does not unpack ({e})", g.game_id)),
                            Ok(log) => {
                                rep.log_bytes_raw += log.len() as u64;
                                match bb_schema::log::read(&log) {
                                    Ok(v) if v.game_digest == g.digest => {}
                                    Ok(_) => rep.faults.push(format!("game {}: the log is not the game of the result", g.game_id)),
                                    Err(e) => rep.faults.push(format!("game {}: the log is damaged ({e:?})", g.game_id)),
                                }
                            }
                        }
                    }
                }
                by_day.entry(g.day).or_default().push(g);
            }
        }
        // The chain: recompute every day from the results. The playoff stage and the champion
        // of a past day are not stored by day, so the chain is checked on the game part: a
        // day's digest must be one of the stages the playoffs can be in.
        let commits: Vec<(u16, Vec<u8>, Vec<u8>)> = self.conn.prepare("SELECT day, digest, chain FROM day_commit ORDER BY day")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<Result<_, _>>()?;
        let mut prev = [0u8; 32];
        for (day, digest, chain) in &commits {
            rep.days += 1;
            let mut c = Enc::new();
            c.bytes(&prev);
            c.bytes(digest);
            if c.digest().as_bytes()[..] != chain[..] {
                rep.faults.push(format!("day {day}: the digest chain is broken"));
            }
            prev = digest32(chain.clone())?;
            let games = by_day.remove(day).unwrap_or_default();
            let champions: Vec<Option<TeamId>> = games.iter().flat_map(|g| [Some(g.home), Some(g.away)]).chain([None]).collect();
            let fits = (0..=3u8).any(|stage| champions.iter().any(|ch| day_digest(&[0; 32], *day, &games, Some(&Playoffs { stage, champion: *ch, ..Default::default() })).0[..] == digest[..]));
            if !fits {
                rep.faults.push(format!("day {day}: the results are not the ones the day's digest was made from"));
            }
        }
        if let Some((day, _)) = by_day.iter().next() {
            rep.faults.push(format!("day {day} has results but no commit"));
        }
        if prev != self.chain && !commits.is_empty() {
            rep.faults.push("the last chain digest is not the one in use".to_string());
        }
        Ok(rep)
    }

    /// Write a full copy of the save to a new file with SQLite's online backup (§9.4 items
    /// 5 and 6). Never copy an open save file by hand: the write-ahead log would be missed.
    pub fn copy_to(&self, path: &Path) -> Result<(), SaveError> {
        if path.exists() {
            return Err(SaveError::Io(std::io::Error::new(std::io::ErrorKind::AlreadyExists, "the copy's file already exists")));
        }
        let mut to = Connection::open(path)?;
        {
            let b = rusqlite::backup::Backup::new(&self.conn, &mut to)?;
            b.run_to_completion(256, std::time::Duration::ZERO, None)?;
        }
        to.execute("INSERT INTO save_log (at, what) VALUES (datetime('now'), 'copied from another save')", [])?;
        Ok(())
    }

    /// Record a manual save: a full checkpoint of the write-ahead log (§9.4 item 4).
    pub fn checkpoint(&self) -> Result<(), SaveError> {
        self.conn.execute("INSERT INTO save_log (at, what) VALUES (datetime('now'), 'manual save')", [])?;
        self.conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))?;
        Ok(())
    }

    /// Close the file. Dropping the save closes it too; this reports an error.
    pub fn close(self) -> Result<(), SaveError> {
        self.conn.close().map_err(|(_, e)| SaveError::Sqlite(e))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("bbl-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("league.bbl")
    }

    /// `save_reload_equivalence` (league-spec §9.8 item 2), the cut points that exist so far:
    /// a mid-season day barrier and a playoff game. League A plays straight through in
    /// memory. League B plays from a file that is closed and reopened at each cut. The books,
    /// the day digests and the full-state digest must match.
    #[test]
    fn save_reload_equivalence() {
        let threads = 4;
        let mut a = League::new(8, 4, 6).unwrap();
        a.play_out(threads);

        // B: closed and reopened after league day 3 and after the second playoff game day.
        let path = temp("b");
        let mut b_league = League::new(8, 4, 6).unwrap();
        let mut save = Save::create(&path, &b_league).unwrap();
        let mut playoff_days = 0;
        let mut reopened = 0;
        loop {
            let cut = (b_league.day == 3 && b_league.playoffs.is_none()) || (playoff_days == 2 && reopened == 1);
            if cut {
                save.close().unwrap();
                let (s, l) = Save::open(&path).unwrap();
                // What was rebuilt from the file is what was in memory.
                assert_eq!(l.games, b_league.games);
                assert_eq!(l.records, b_league.records);
                assert_eq!(l.wins, b_league.wins);
                assert_eq!(l.stats, b_league.stats);
                assert_eq!(l.post, b_league.post);
                assert_eq!(l.turn, b_league.turn);
                assert_eq!(l.playoffs, b_league.playoffs);
                assert_eq!(l.people, b_league.people);
                assert_eq!(l.lineups, b_league.lineups);
                assert_eq!(l.active, b_league.active);
                assert_eq!(l.clubs, b_league.clubs);
                assert_eq!(l.free_agents, b_league.free_agents);
                assert_eq!(l.schedule, b_league.schedule);
                assert_eq!(l.teams, b_league.teams);
                save = s;
                b_league = l;
                reopened += 1;
            }
            if !save.advance_day(&mut b_league, threads).unwrap() {
                break;
            }
            playoff_days += b_league.playoffs.is_some() as u32;
        }
        assert_eq!(reopened, 2);
        assert_eq!(b_league.digest(), a.digest());
        assert_eq!(b_league.playoffs, a.playoffs);
        assert!(a.playoffs.as_ref().unwrap().champion.is_some());

        // C: the same league played from a file with no cut. Same chain, same state digest.
        let path_c = temp("c");
        let mut c_league = League::new(8, 4, 6).unwrap();
        let mut c = Save::create(&path_c, &c_league).unwrap();
        while c.advance_day(&mut c_league, threads).unwrap() {}
        assert_eq!(c.chain(), save.chain());
        assert_ne!(c.chain(), [0; 32]);
        assert_eq!(c.state_digest().unwrap(), save.state_digest().unwrap());

        // The finished save verifies, and a second "next day" writes nothing.
        let rep = save.verify().unwrap();
        assert_eq!(rep.faults, Vec::<String>::new());
        assert_eq!(rep.games as usize, a.games.len());
        assert!(rep.log_bytes_stored < rep.log_bytes_raw);
        assert!(!save.advance_day(&mut b_league, threads).unwrap());

        // A copy made with the online backup is a complete save.
        let copy = path.with_file_name("copy.bbl");
        save.checkpoint().unwrap();
        save.copy_to(&copy).unwrap();
        let (s2, l2) = Save::open(&copy).unwrap();
        assert_eq!(l2.digest(), a.digest());
        assert_eq!(s2.state_digest().unwrap(), save.state_digest().unwrap());
        assert_eq!(s2.verify().unwrap().faults, Vec::<String>::new());
    }

    /// Damage is found: a changed result breaks the day's digest, a changed log breaks the
    /// log's own digest, and a file that is not a league is refused.
    #[test]
    fn verify_finds_damage() {
        let path = temp("damage");
        let mut league = League::new(3, 2, 3).unwrap();
        let mut save = Save::create(&path, &league).unwrap();
        save.advance_day(&mut league, 2).unwrap();
        save.advance_day(&mut league, 2).unwrap();
        assert_eq!(save.verify().unwrap().faults, Vec::<String>::new());
        save.conn.execute("UPDATE game_result SET runs_home = runs_home + 1 WHERE game_id = 1", []).unwrap();
        let f = save.verify().unwrap().faults;
        assert!(f.iter().any(|x| x.contains("day 1")), "{f:?}");
        save.conn.execute("UPDATE game_result SET runs_home = runs_home - 1 WHERE game_id = 1", []).unwrap();
        // Game 1 gets game 2's log.
        save.conn.execute("UPDATE game_log SET log = (SELECT log FROM game_log WHERE game_id = 2) WHERE game_id = 1", []).unwrap();
        let f = save.verify().unwrap().faults;
        assert!(f.iter().any(|x| x.contains("not the game of the result")), "{f:?}");
        drop(save);
        // Not a league file; a newer layout.
        let other = path.with_file_name("other.db");
        Connection::open(&other).unwrap().execute_batch("CREATE TABLE t (x);").unwrap();
        assert!(matches!(Save::open(&other), Err(SaveError::NotALeagueFile)));
        let newer = path.with_file_name("newer.bbl");
        let c = Connection::open(&newer).unwrap();
        c.pragma_update(None, "application_id", APPLICATION_ID).unwrap();
        c.pragma_update(None, "user_version", SCHEMA_VERSION + 1).unwrap();
        drop(c);
        assert!(matches!(Save::open(&newer), Err(SaveError::NewerSchema { .. })));
        assert!(matches!(Save::open(&path.with_file_name("missing.bbl")), Err(SaveError::Io(_))));
        // A league that has played cannot be put in a new file.
        assert!(matches!(Save::create(&path.with_file_name("late.bbl"), &league), Err(SaveError::NotAtTheStart)));
    }
}
