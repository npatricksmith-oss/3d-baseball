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
//! **Many seasons** (B3). Schedule, result, log, playoff and day rows are keyed by season, and
//! old seasons stay in the file. The offseason is one commit ([`Save::offseason`]): the
//! finished season's summary, each player's new attributes, the new players, who left, the
//! rosters and the next schedule. A season's "day 0" link in the chain is the digest of the
//! players it starts with.
//!
//! **Not here yet** (later parts of B2 and later steps): contracts, transactions, load
//! records, CPU GM state, belief tables and the `cache_*` tables (nothing of them exists);
//! the live-game checkpoint (§9.7: the game's `SaveState` is PLAN M6 work); migrations
//! (there is one schema version); the crash-injection test.

use crate::bootstrap::Person;
use crate::codec::{Dec, DecodeError};
use crate::farm::{FARM_GAME_ID_BASE, Farm, MoveError, farm_lineups, is_farm};
use crate::lineup::Lineup;
use crate::player::{Enc, PlayerId, TeamId};
use crate::offseason::{OffConfig, OffseasonReport, SeasonSummary};
use crate::schedule::{Schedule, ScheduleError, ScheduledGame, Series};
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
    /// The next season has no schedule.
    Schedule(ScheduleError),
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
            SaveError::Schedule(e) => write!(f, "no schedule for the next season: {e:?}"),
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
    champion INTEGER,
    next_player_id INTEGER NOT NULL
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
    identity BLOB NOT NULL,
    left_season INTEGER
);
CREATE TABLE player_blueprint (player_id INTEGER PRIMARY KEY REFERENCES player(id), blueprint BLOB NOT NULL);
CREATE TABLE player_attr (player_id INTEGER PRIMARY KEY REFERENCES player(id), attrs BLOB NOT NULL);
CREATE TABLE roster_slot (
    player_id INTEGER PRIMARY KEY REFERENCES player(id),
    team_id INTEGER REFERENCES team(id),
    level TEXT NOT NULL CHECK (level IN ('active', 'farm', 'pool')),
    ord INTEGER NOT NULL,
    return_day INTEGER
);
CREATE TABLE team_orders (team_id INTEGER PRIMARY KEY REFERENCES team(id), orders BLOB NOT NULL);
CREATE TABLE schedule_series (
    season INTEGER NOT NULL,
    id INTEGER NOT NULL,
    round INTEGER NOT NULL,
    home INTEGER NOT NULL REFERENCES team(id),
    away INTEGER NOT NULL REFERENCES team(id),
    games INTEGER NOT NULL,
    first_day INTEGER NOT NULL,
    PRIMARY KEY (season, id)
);
CREATE TABLE schedule_game (
    season INTEGER NOT NULL,
    game_id INTEGER NOT NULL,
    day INTEGER NOT NULL,
    home INTEGER NOT NULL REFERENCES team(id),
    away INTEGER NOT NULL REFERENCES team(id),
    series_id INTEGER NOT NULL,
    PRIMARY KEY (season, game_id),
    FOREIGN KEY (season, series_id) REFERENCES schedule_series(season, id)
);
CREATE TABLE schedule_info (season INTEGER NOT NULL, farm INTEGER NOT NULL, days INTEGER NOT NULL, rounds INTEGER NOT NULL, attempt INTEGER NOT NULL, PRIMARY KEY (season, farm));
CREATE TABLE playoff_series (
    season INTEGER NOT NULL,
    ord INTEGER NOT NULL,
    name TEXT NOT NULL,
    high INTEGER NOT NULL REFERENCES team(id),
    low INTEGER NOT NULL REFERENCES team(id),
    best_of INTEGER NOT NULL,
    wins_high INTEGER NOT NULL,
    wins_low INTEGER NOT NULL,
    games TEXT NOT NULL,
    PRIMARY KEY (season, ord)
);
CREATE TABLE game_result (
    season INTEGER NOT NULL,
    game_id INTEGER NOT NULL,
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
    log_bytes INTEGER NOT NULL,
    PRIMARY KEY (season, game_id)
);
CREATE TABLE game_log (
    season INTEGER NOT NULL,
    game_id INTEGER NOT NULL,
    log BLOB NOT NULL,
    PRIMARY KEY (season, game_id),
    FOREIGN KEY (season, game_id) REFERENCES game_result(season, game_id)
);
CREATE TABLE day_commit (season INTEGER NOT NULL, day INTEGER NOT NULL, digest BLOB NOT NULL, chain BLOB NOT NULL, PRIMARY KEY (season, day));
CREATE TABLE season_history (season INTEGER PRIMARY KEY, summary BLOB NOT NULL);
CREATE TABLE contract (
    player_id INTEGER PRIMARY KEY REFERENCES player(id),
    salary INTEGER NOT NULL,
    first_season INTEGER NOT NULL,
    years INTEGER NOT NULL,
    rookie INTEGER NOT NULL,
    clock_start_season INTEGER
) WITHOUT ROWID;
CREATE TABLE dead_money (team_id INTEGER NOT NULL REFERENCES team(id), season INTEGER NOT NULL, amount INTEGER NOT NULL, PRIMARY KEY (team_id, season)) WITHOUT ROWID;
CREATE TABLE pool_ask (player_id INTEGER PRIMARY KEY REFERENCES player(id), ask INTEGER NOT NULL) WITHOUT ROWID;
CREATE TABLE trade (season INTEGER NOT NULL, ord INTEGER NOT NULL, day INTEGER NOT NULL, team_a INTEGER NOT NULL, team_b INTEGER NOT NULL, a_gives TEXT NOT NULL, b_gives TEXT NOT NULL, cut TEXT NOT NULL, signed TEXT NOT NULL, PRIMARY KEY (season, ord)) WITHOUT ROWID;
CREATE TABLE gm_state (team_id INTEGER PRIMARY KEY REFERENCES team(id), personality INTEGER NOT NULL, mode INTEGER NOT NULL) WITHOUT ROWID;
-- League-spec section 8: each player's playing time before the present season, in thousandths of a full
-- season. A scouting report is derived from it; no report is stored.
CREATE TABLE exposure (player_id INTEGER PRIMARY KEY REFERENCES player(id), farm INTEGER NOT NULL, big INTEGER NOT NULL) WITHOUT ROWID;
";

/// The tables of the full-state digest, in hashing order (§9.8 item 1: every table but
/// `meta`, `schema_migrations` and `save_log`).
const DIGEST_TABLES: [&str; 22] =
    ["league_config", "league_state", "team", "player", "player_blueprint", "player_attr", "roster_slot", "team_orders", "schedule_series", "schedule_game", "schedule_info", "playoff_series", "game_result", "game_log", "day_commit", "season_history", "contract", "dead_money", "pool_ask", "gm_state", "trade", "exposure"];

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
fn day_digest(prev: &[u8; 32], season: i32, day: u16, games: &[GameRecord], playoffs: Option<&Playoffs>) -> ([u8; 32], [u8; 32]) {
    let mut e = Enc::new();
    e.i32(season);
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

/// The digest of the players a season starts with (the "day 0" link of the chain): the
/// season, the next free player id, and every player in the league in id order.
fn people_digest(prev: &[u8; 32], season: i32, next_player_id: PlayerId, people: &BTreeMap<PlayerId, Person>) -> ([u8; 32], [u8; 32]) {
    let mut e = Enc::new();
    e.i32(season);
    e.u32(next_player_id);
    e.u32(people.len() as u32);
    people.values().for_each(|p| p.encode(&mut e));
    let digest = *e.digest().as_bytes();
    let mut c = Enc::new();
    c.bytes(prev);
    c.bytes(&digest);
    (digest, *c.digest().as_bytes())
}

fn insert_person(tx: &rusqlite::Transaction, p: &Person) -> Result<(), SaveError> {
    let (mut id, mut bp, mut at) = (Enc::new(), Enc::new(), Enc::new());
    p.player.encode(&mut id);
    p.blueprint.encode(&mut bp);
    p.attrs.encode(&mut at);
    tx.execute("INSERT INTO player VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, NULL)", params![p.player.id, p.player.role as u8, p.player.given, p.player.family, p.player.class_season, p.player.draft_age, id.0])?;
    tx.execute("INSERT INTO player_blueprint VALUES (?1, ?2)", params![p.player.id, bp.0])?;
    tx.execute("INSERT INTO player_attr VALUES (?1, ?2)", params![p.player.id, at.0])?;
    Ok(())
}

/// Who is on which club, each club's orders, and the pool: replaces what is stored.
fn write_rosters(tx: &rusqlite::Transaction, league: &League) -> Result<(), SaveError> {
    tx.execute("DELETE FROM roster_slot", [])?;
    for (t, club) in league.clubs.iter().enumerate() {
        for (ord, id) in club.iter().enumerate() {
            let level = if league.active[t].contains(id) { "active" } else { "farm" };
            tx.execute("INSERT INTO roster_slot VALUES (?1, ?2, ?3, ?4, ?5)", params![id, t as i64, level, ord as i64, league.return_day.get(id)])?;
        }
        tx.execute("INSERT OR REPLACE INTO team_orders VALUES (?1, ?2)", params![t as i64, lineup_bytes(&league.lineups[t])])?;
    }
    for (ord, id) in league.free_agents.iter().enumerate() {
        tx.execute("INSERT INTO roster_slot VALUES (?1, NULL, 'pool', ?2, NULL)", params![id, ord as i64])?;
    }
    Ok(())
}

/// Contracts, dead money, the pool's asks and the general managers: replaces what is stored.
fn write_books(tx: &rusqlite::Transaction, league: &League) -> Result<(), SaveError> {
    tx.execute_batch("DELETE FROM contract; DELETE FROM dead_money; DELETE FROM pool_ask; DELETE FROM gm_state; DELETE FROM exposure;")?;
    for (id, e) in &league.exposure {
        tx.execute("INSERT INTO exposure VALUES (?1, ?2, ?3)", params![id, e.farm, e.big])?;
    }
    for (id, c) in &league.books.contracts {
        tx.execute("INSERT INTO contract VALUES (?1, ?2, ?3, ?4, ?5, ?6)", params![id, c.salary, c.first, c.years, c.rookie, c.clock_start])?;
    }
    for ((team, season), amount) in &league.books.dead {
        tx.execute("INSERT INTO dead_money VALUES (?1, ?2, ?3)", params![team, season, amount])?;
    }
    for (id, ask) in &league.books.asks {
        tx.execute("INSERT INTO pool_ask VALUES (?1, ?2)", params![id, ask])?;
    }
    for (t, g) in league.gms.iter().enumerate() {
        tx.execute("INSERT INTO gm_state VALUES (?1, ?2, ?3)", params![t as i64, g.personality as u8, g.mode as u8])?;
    }
    Ok(())
}

fn ids_text(ids: &[PlayerId]) -> String {
    ids.iter().map(|id| id.to_string()).collect::<Vec<_>>().join(",")
}

fn pairs_text(v: &[(TeamId, PlayerId)]) -> String {
    v.iter().map(|(t, id)| format!("{t}:{id}")).collect::<Vec<_>>().join(",")
}

fn ids_from(text: &str) -> Result<Vec<PlayerId>, SaveError> {
    text.split(',').filter(|x| !x.is_empty()).map(|x| x.parse().map_err(|_| SaveError::Damaged(format!("trade list {text}")))).collect()
}

fn pairs_from(text: &str) -> Result<Vec<(TeamId, PlayerId)>, SaveError> {
    text.split(',')
        .filter(|x| !x.is_empty())
        .map(|x| {
            let bad = || SaveError::Damaged(format!("trade list {text}"));
            let (t, id) = x.split_once(':').ok_or_else(bad)?;
            Ok((t.parse().map_err(|_| bad())?, id.parse().map_err(|_| bad())?))
        })
        .collect()
}

/// The trades made since the last commit: the new rosters, the books and one row a trade.
fn write_trades(tx: &rusqlite::Transaction, league: &mut League) -> Result<(), SaveError> {
    let new = std::mem::take(&mut league.day_trades);
    if new.is_empty() {
        return Ok(());
    }
    write_rosters(tx, league)?;
    write_books(tx, league)?;
    let first = league.trades.len() - new.len();
    for (i, t) in new.iter().enumerate() {
        tx.execute(
            "INSERT INTO trade VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![league.season, (first + i) as i64, t.day, t.offer.a, t.offer.b, ids_text(&t.offer.a_gives), ids_text(&t.offer.b_gives), pairs_text(&t.cut), pairs_text(&t.signed)],
        )?;
    }
    Ok(())
}

fn read_trades(conn: &Connection, season: i32) -> Result<Vec<crate::trade::TradeRecord>, SaveError> {
    let mut out = Vec::new();
    let mut q = conn.prepare("SELECT day, team_a, team_b, a_gives, b_gives, cut, signed FROM trade WHERE season = ?1 ORDER BY ord")?;
    let rows = q.query_map(params![season], |r| Ok((r.get::<_, u16>(0)?, r.get::<_, TeamId>(1)?, r.get::<_, TeamId>(2)?, r.get::<_, String>(3)?, r.get::<_, String>(4)?, r.get::<_, String>(5)?, r.get::<_, String>(6)?)))?;
    for row in rows {
        let (day, a, b, ag, bg, cut, signed) = row?;
        out.push(crate::trade::TradeRecord { day, offer: crate::trade::Offer { a, b, a_gives: ids_from(&ag)?, b_gives: ids_from(&bg)? }, cut: pairs_from(&cut)?, signed: pairs_from(&signed)? });
    }
    Ok(out)
}

fn read_books(conn: &Connection, teams: usize) -> Result<(crate::money::Books, Vec<crate::gm::Gm>), SaveError> {
    use crate::gm::{Gm, Mode, Personality};
    use crate::money::{Books, Contract};
    let mut books = Books::default();
    for row in conn.prepare("SELECT player_id, salary, first_season, years, rookie, clock_start_season FROM contract")?.query_map([], |r| Ok((r.get::<_, PlayerId>(0)?, Contract { salary: r.get(1)?, first: r.get(2)?, years: r.get(3)?, rookie: r.get(4)?, clock_start: r.get(5)? })))? {
        let (id, c) = row?;
        books.contracts.insert(id, c);
    }
    for row in conn.prepare("SELECT team_id, season, amount FROM dead_money")?.query_map([], |r| Ok(((r.get::<_, TeamId>(0)?, r.get::<_, i32>(1)?), r.get::<_, u32>(2)?)))? {
        let (k, v) = row?;
        books.dead.insert(k, v);
    }
    for row in conn.prepare("SELECT player_id, ask FROM pool_ask")?.query_map([], |r| Ok((r.get::<_, PlayerId>(0)?, r.get::<_, u32>(1)?)))? {
        let (k, v) = row?;
        books.asks.insert(k, v);
    }
    let mut gms = Vec::new();
    for row in conn.prepare("SELECT personality, mode FROM gm_state ORDER BY team_id")?.query_map([], |r| Ok((r.get::<_, u8>(0)?, r.get::<_, u8>(1)?)))? {
        let (p, m) = row?;
        let (Some(personality), Some(mode)) = (Personality::ALL.get(p as usize), Mode::ALL.get(m as usize)) else { return Err(SaveError::Damaged(format!("general manager {p}/{m}"))) };
        gms.push(Gm { personality: *personality, mode: *mode });
    }
    if gms.len() != teams {
        return Err(SaveError::Damaged(format!("{teams} clubs, {} general managers", gms.len())));
    }
    Ok((books, gms))
}

/// A season's schedule at one level. Farm series ids, like farm game ids, start at
/// `FARM_GAME_ID_BASE`.
fn write_schedule(tx: &rusqlite::Transaction, s: &Schedule, farm: bool) -> Result<(), SaveError> {
    let base = if farm { FARM_GAME_ID_BASE as i64 } else { 0 };
    tx.execute("INSERT INTO schedule_info VALUES (?1, ?2, ?3, ?4, ?5)", params![s.season, farm, s.days, s.rounds, s.attempt])?;
    for (i, x) in s.series.iter().enumerate() {
        tx.execute("INSERT INTO schedule_series VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)", params![s.season, base + i as i64, x.round, x.home, x.away, x.games, x.first_day])?;
    }
    for g in &s.games {
        tx.execute("INSERT INTO schedule_game VALUES (?1, ?2, ?3, ?4, ?5, ?6)", params![s.season, g.game_id, g.day, g.home, g.away, base + g.series as i64])?;
    }
    Ok(())
}

fn read_schedule(conn: &Connection, season: i32, teams: u16, farm: bool) -> Result<Schedule, SaveError> {
    let (lo, hi) = if farm { (FARM_GAME_ID_BASE, u32::MAX) } else { (0, FARM_GAME_ID_BASE - 1) };
    let (days, rounds, attempt): (u16, u16, u32) = conn.query_row("SELECT days, rounds, attempt FROM schedule_info WHERE season = ?1 AND farm = ?2", params![season, farm], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
    let series: Vec<Series> = conn
        .prepare("SELECT round, home, away, games, first_day FROM schedule_series WHERE season = ?1 AND id BETWEEN ?2 AND ?3 ORDER BY id")?
        .query_map(params![season, lo, hi], |r| Ok(Series { round: r.get(0)?, home: r.get(1)?, away: r.get(2)?, games: r.get(3)?, first_day: r.get(4)? }))?
        .collect::<Result<_, _>>()?;
    let games: Vec<ScheduledGame> = conn
        .prepare("SELECT game_id, day, home, away, series_id FROM schedule_game WHERE season = ?1 AND game_id BETWEEN ?2 AND ?3 ORDER BY game_id")?
        .query_map(params![season, lo, hi], |r| Ok(ScheduledGame { game_id: r.get(0)?, day: r.get(1)?, home: r.get(2)?, away: r.get(3)?, series: r.get::<_, u32>(4)? - if farm { FARM_GAME_ID_BASE } else { 0 } }))?
        .collect::<Result<_, _>>()?;
    Ok(Schedule { season, teams, days, rounds, attempt, series, games })
}

/// The players in the league (the ones who have not left).
fn load_people(conn: &Connection) -> Result<BTreeMap<PlayerId, Person>, SaveError> {
    let mut people = BTreeMap::new();
    let mut q = conn.prepare("SELECT p.id, p.identity, b.blueprint, a.attrs FROM player p JOIN player_blueprint b ON b.player_id = p.id JOIN player_attr a ON a.player_id = p.id WHERE p.left_season IS NULL ORDER BY p.id")?;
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
    Ok(people)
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
        for (k, v) in [("league_seed_low", (league.seeds.league_seed & 0xFFFF_FFFF) as i64), ("league_seed_high", (league.seeds.league_seed >> 32) as i64), ("clubs", league.teams.len() as i64), ("games", league.games_each as i64), ("fog", league.fog.on as i64)] {
            tx.execute("INSERT INTO league_config VALUES (?1, ?2)", params![k, v])?;
        }
        tx.execute("INSERT INTO league_state VALUES (1, ?1, 0, 0, 0, NULL, ?2)", params![league.season, league.next_player_id])?;
        for t in &league.teams {
            tx.execute("INSERT INTO team VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)", params![t.id, t.city, t.nickname, t.abbr, t.league, t.division, t.rival])?;
        }
        for p in league.people.values() {
            insert_person(&tx, p)?;
        }
        write_rosters(&tx, league)?;
        write_books(&tx, league)?;
        write_schedule(&tx, &league.schedule, false)?;
        write_schedule(&tx, &league.farm.schedule, true)?;
        // The first link of the chain: the players the league starts with.
        let (digest, chain) = people_digest(&[0; 32], league.season, league.next_player_id, &league.people);
        tx.execute("INSERT INTO day_commit VALUES (?1, 0, ?2, ?3)", params![league.season, &digest[..], &chain[..]])?;
        tx.commit()?;
        Ok(Save { conn, chain })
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
        let (season, day, stage, round_start, champion, next_player_id): (i32, u16, u8, u32, Option<TeamId>, PlayerId) =
            conn.query_row("SELECT season, day, playoff_stage, playoff_round_start, champion, next_player_id FROM league_state WHERE id = 1", [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)))?;
        let teams: Vec<Team> = conn
            .prepare("SELECT id, city, nickname, abbr, league, division, rival FROM team ORDER BY id")?
            .query_map([], |r| Ok(Team { id: r.get(0)?, city: r.get(1)?, nickname: r.get(2)?, abbr: r.get(3)?, league: r.get(4)?, division: r.get(5)?, rival: r.get(6)? }))?
            .collect::<Result<_, _>>()?;
        let n = teams.len();
        let people = load_people(&conn)?;
        let mut clubs = vec![Vec::new(); n];
        let mut active = vec![Vec::new(); n];
        let mut free_agents = Vec::new();
        let mut return_day = BTreeMap::new();
        {
            let mut q = conn.prepare("SELECT player_id, team_id, level, return_day FROM roster_slot ORDER BY team_id, ord")?;
            let rows = q.query_map([], |r| Ok((r.get::<_, PlayerId>(0)?, r.get::<_, Option<u32>>(1)?.map(|t| t as usize), r.get::<_, String>(2)?, r.get::<_, Option<u16>>(3)?)))?;
            for row in rows {
                let (id, team, level, back) = row?;
                if let Some(day) = back {
                    return_day.insert(id, day);
                }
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
        let schedule = read_schedule(&conn, season, n as u16, false)?;
        // The farm clubs' lineups follow from the rosters (they are automatic so far).
        let farm = Farm { schedule: read_schedule(&conn, season, n as u16, true)?, lineups: farm_lineups(&people, &clubs, &active, &crate::value::ValueModel::first()), turn: vec![0; n], games: Vec::new(), records: vec![ClubRecord::default(); n], stats: Stats::default() };
        let (books, gms) = read_books(&conn, n)?;
        let mut exposure = BTreeMap::new();
        {
            let mut q = conn.prepare("SELECT player_id, farm, big FROM exposure ORDER BY player_id")?;
            for row in q.query_map([], |r| Ok((r.get::<_, PlayerId>(0)?, crate::scout::Exposure { farm: r.get(1)?, big: r.get(2)? })))? {
                let (id, e) = row?;
                exposure.insert(id, e);
            }
        }
        let fog = crate::scout::FogConfig { on: config("fog")? != 0, ..Default::default() };
        let mut league = League {
            fog,
            exposure,
            books,
            money: crate::money::MoneyConfig::default(),
            debuts: Vec::new(),
            gm_cfg: crate::gm::GmConfig::default(),
            trade_cfg: crate::trade::TradeConfig::default(),
            trades: read_trades(&conn, season)?,
            day_trades: Vec::new(),
            gms,
            farm,
            return_day,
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
            next_player_id,
            games_each: config("games")? as u16,
            history: Vec::new(),
        };
        for row in conn.prepare("SELECT summary FROM season_history ORDER BY season")?.query_map([], |r| r.get::<_, Vec<u8>>(0))? {
            let bytes = row?;
            let mut d = Dec::new(&bytes);
            league.history.push(SeasonSummary::decode(&mut d)?);
            d.done()?;
        }
        // Derived state: replay the books from the results and the logs (D9).
        {
            let mut q = conn.prepare("SELECT r.game_id, r.day, r.home, r.away, r.runs_away, r.runs_home, r.innings, r.starter_away, r.starter_home, r.playoff, r.digest, r.log_bytes, l.log FROM game_result r JOIN game_log l ON l.season = r.season AND l.game_id = r.game_id WHERE r.season = ?1 ORDER BY r.game_id")?;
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
                let turn = if is_farm(g.game_id) { &mut league.farm.turn } else { &mut league.turn };
                turn[g.home as usize] += 1;
                turn[g.away as usize] += 1;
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
        let chain = match conn.query_row("SELECT chain FROM day_commit ORDER BY season DESC, day DESC LIMIT 1", [], |r| r.get::<_, Vec<u8>>(0)).optional()? {
            Some(c) => digest32(c)?,
            None => [0; 32],
        };
        Ok((Save { conn, chain }, league))
    }

    /// Play the league's next day and commit it: all of the day or none of it (§9.5).
    /// `false`: the season and the playoffs are over; nothing was written.
    pub fn advance_day(&mut self, league: &mut League, threads: usize) -> Result<bool, SaveError> {
        let before = (league.games.len(), league.farm.games.len());
        if !league.advance_day(threads) {
            return Ok(false);
        }
        self.commit_day(league, before)?;
        Ok(true)
    }

    /// Write the day the league has just played: its big-league games from index `first.0`
    /// on, then its farm games from index `first.1` on (id order).
    fn commit_day(&mut self, league: &mut League, first: (usize, usize)) -> Result<(), SaveError> {
        let logs = std::mem::take(&mut league.day_logs);
        let games: Vec<GameRecord> = league.games[first.0..].iter().chain(&league.farm.games[first.1..]).copied().collect();
        let games = &games[..];
        let (digest, chain) = day_digest(&self.chain, league.season, league.day, games, league.playoffs.as_ref());
        let tx = self.conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        for g in games {
            let log = &logs.iter().find(|(id, _)| *id == g.game_id).ok_or_else(|| SaveError::Damaged(format!("game {} has no log to save", g.game_id)))?.1;
            tx.execute(
                "INSERT INTO game_result VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
                params![league.season, g.game_id, g.day, g.home, g.away, g.runs[0], g.runs[1], g.innings, g.starters[0], g.starters[1], g.playoff, &g.digest[..], g.log_bytes],
            )?;
            tx.execute("INSERT INTO game_log VALUES (?1, ?2, ?3)", params![league.season, g.game_id, zstd::encode_all(&log[..], LOG_ZSTD_LEVEL)?])?;
        }
        if let Some(p) = &league.playoffs {
            for (ord, s) in p.series.iter().enumerate() {
                let ids = s.games.iter().map(|g| g.to_string()).collect::<Vec<_>>().join(",");
                tx.execute(
                    "INSERT INTO playoff_series VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9) ON CONFLICT (season, ord) DO UPDATE SET wins_high = excluded.wins_high, wins_low = excluded.wins_low, games = excluded.games",
                    params![league.season, ord as i64, s.name, s.high, s.low, s.best_of, s.wins[0], s.wins[1], ids],
                )?;
            }
        }
        // The week's trades were made before the day's games (league-spec §7.4 item 6).
        write_trades(&tx, league)?;
        // The rookies who made their debut today (league-spec §6.3 item 2).
        for id in std::mem::take(&mut league.debuts) {
            let c = league.books.contracts[&id];
            tx.execute("UPDATE contract SET first_season = ?2, years = ?3, clock_start_season = ?4 WHERE player_id = ?1", params![id, c.first, c.years, c.clock_start])?;
        }
        let p = league.playoffs.as_ref();
        tx.execute("UPDATE league_state SET day = ?1, playoff_stage = ?2, playoff_round_start = ?3, champion = ?4 WHERE id = 1", params![league.day, p.map_or(0, |p| p.stage), p.map_or(0, |p| p.round_start as i64), p.and_then(|p| p.champion)])?;
        tx.execute("INSERT INTO day_commit VALUES (?1, ?2, ?3, ?4)", params![league.season, league.day, &digest[..], &chain[..]])?;
        tx.commit()?;
        self.chain = chain;
        Ok(())
    }

    /// Run the offseason of a finished season and commit it: all of it or none (§9.5; the
    /// six steps are one commit until they are separate phases). The finished season's
    /// summary goes to `season_history`; its results and logs stay. A player who left keeps
    /// his rows (old results name him) and is marked with the season he left after.
    pub fn offseason(&mut self, league: &mut League, cfg: &OffConfig) -> Result<OffseasonReport, SaveError> {
        let finished = league.season;
        let rep = league.offseason(cfg).map_err(SaveError::Schedule)?;
        let (digest, chain) = people_digest(&self.chain, league.season, league.next_player_id, &league.people);
        let tx = self.conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut e = Enc::new();
        league.history.last().expect("the offseason kept the season").encode(&mut e);
        tx.execute("INSERT INTO season_history VALUES (?1, ?2)", params![finished, e.0])?;
        for id in rep.retired_unsigned.iter().chain(rep.retired_old.iter().map(|x| &x.1)) {
            tx.execute("UPDATE player SET left_season = ?1 WHERE id = ?2", params![finished, id])?;
        }
        let new: std::collections::BTreeSet<PlayerId> = rep.drafted.iter().map(|x| x.1).collect();
        for p in league.people.values() {
            if new.contains(&p.player.id) {
                insert_person(&tx, p)?;
            } else {
                let mut at = Enc::new();
                p.attrs.encode(&mut at);
                tx.execute("UPDATE player_attr SET attrs = ?2 WHERE player_id = ?1", params![p.player.id, at.0])?;
            }
        }
        write_rosters(&tx, league)?;
        write_books(&tx, league)?;
        write_schedule(&tx, &league.schedule, false)?;
        write_schedule(&tx, &league.farm.schedule, true)?;
        tx.execute("UPDATE league_state SET season = ?1, day = 0, playoff_stage = 0, playoff_round_start = 0, champion = NULL, next_player_id = ?2 WHERE id = 1", params![league.season, league.next_player_id])?;
        tx.execute("INSERT INTO day_commit VALUES (?1, 0, ?2, ?3)", params![league.season, &digest[..], &chain[..]])?;
        tx.execute("INSERT INTO save_log (at, what) VALUES (datetime('now'), ?1)", params![format!("offseason after season {finished}")])?;
        tx.commit()?;
        self.chain = chain;
        Ok(rep)
    }

    /// Move `up` from the farm into the active place of `down` and commit it
    /// ([`League::swap_levels`]). A refused move writes nothing.
    pub fn swap_levels(&mut self, league: &mut League, club: TeamId, up: PlayerId, down: PlayerId) -> Result<Result<(), MoveError>, SaveError> {
        if let Err(e) = league.swap_levels(club, up, down) {
            return Ok(Err(e));
        }
        let tx = self.conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        write_rosters(&tx, league)?;
        tx.execute("INSERT INTO save_log (at, what) VALUES (datetime('now'), ?1)", params![format!("season {} day {}: club {club} called up player {up} for player {down}", league.season, league.day)])?;
        tx.commit()?;
        Ok(Ok(()))
    }

    /// Make a trade and commit it ([`League::trade`]). A refused trade writes nothing.
    pub fn trade(&mut self, league: &mut League, offer: &crate::trade::Offer) -> Result<Result<crate::trade::TradeRecord, crate::trade::Reject>, SaveError> {
        let rec = match league.trade(offer) {
            Ok(rec) => rec,
            Err(e) => return Ok(Err(e)),
        };
        let tx = self.conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        write_trades(&tx, league)?;
        tx.execute("INSERT INTO save_log (at, what) VALUES (datetime('now'), ?1)", params![format!("season {} day {}: clubs {} and {} traded", league.season, league.day, offer.a, offer.b)])?;
        tx.commit()?;
        Ok(Ok(rec))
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
            let mut q = self.conn.prepare(&format!("SELECT * FROM {table} ORDER BY 1, 2"))?;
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
        let mut by_day: BTreeMap<(i32, u16), Vec<GameRecord>> = BTreeMap::new();
        {
            let mut q = self.conn.prepare("SELECT r.game_id, r.day, r.home, r.away, r.runs_away, r.runs_home, r.innings, r.starter_away, r.starter_home, r.playoff, r.digest, r.log_bytes, l.log, r.season FROM game_result r LEFT JOIN game_log l ON l.season = r.season AND l.game_id = r.game_id ORDER BY r.season, r.game_id")?;
            let rows = q.query_map([], |r| {
                Ok((GameRecord { game_id: r.get(0)?, day: r.get(1)?, home: r.get(2)?, away: r.get(3)?, runs: [r.get(4)?, r.get(5)?], innings: r.get(6)?, starters: [r.get(7)?, r.get(8)?], playoff: r.get(9)?, digest: [0; 32], log_bytes: r.get(11)? }, r.get::<_, Vec<u8>>(10)?, r.get::<_, Option<Vec<u8>>>(12)?, r.get::<_, i32>(13)?))
            })?;
            for row in rows {
                let (mut g, digest, stored, season) = row?;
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
                by_day.entry((season, g.day)).or_default().push(g);
            }
        }
        // The chain: recompute every day from the results. The playoff stage and the champion
        // of a past day are not stored by day, so the chain is checked on the game part: a
        // day's digest must be one of the stages the playoffs can be in. Day 0 of a season is
        // its players; the current season's can be made again from the player tables (a past
        // season's players have changed since).
        let (now, next_player_id): (i32, PlayerId) = self.conn.query_row("SELECT season, next_player_id FROM league_state WHERE id = 1", [], |r| Ok((r.get(0)?, r.get(1)?)))?;
        let commits: Vec<(i32, u16, Vec<u8>, Vec<u8>)> = self.conn.prepare("SELECT season, day, digest, chain FROM day_commit ORDER BY season, day")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<Result<_, _>>()?;
        let mut prev = [0u8; 32];
        for (season, day, digest, chain) in &commits {
            rep.days += (*day > 0) as u32;
            let mut c = Enc::new();
            c.bytes(&prev);
            c.bytes(digest);
            if c.digest().as_bytes()[..] != chain[..] {
                rep.faults.push(format!("season {season} day {day}: the digest chain is broken"));
            }
            prev = digest32(chain.clone())?;
            if *day == 0 {
                if *season == now {
                    match load_people(&self.conn) {
                        Ok(people) if people_digest(&[0; 32], now, next_player_id, &people).0[..] == digest[..] => {}
                        Ok(_) => rep.faults.push(format!("season {season}: the players are not the ones the season started with")),
                        Err(e) => rep.faults.push(format!("season {season}: the players cannot be read ({e})")),
                    }
                }
                continue;
            }
            let games = by_day.remove(&(*season, *day)).unwrap_or_default();
            let champions: Vec<Option<TeamId>> = games.iter().flat_map(|g| [Some(g.home), Some(g.away)]).chain([None]).collect();
            let fits = (0..=3u8).any(|stage| champions.iter().any(|ch| day_digest(&[0; 32], *season, *day, &games, Some(&Playoffs { stage, champion: *ch, ..Default::default() })).0[..] == digest[..]));
            if !fits {
                rep.faults.push(format!("season {season} day {day}: the results are not the ones the day's digest was made from"));
            }
        }
        if let Some(((season, day), _)) = by_day.iter().next() {
            rep.faults.push(format!("season {season} day {day} has results but no commit"));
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
                assert_eq!(l.farm, b_league.farm);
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
        assert_eq!(rep.games as usize, a.games.len() + a.farm.games.len());
        assert!(!a.farm.games.is_empty());
        assert_eq!(b_league.farm, a.farm);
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

    /// The B3 season test "with reload": a season, its offseason and the start of the next
    /// season are played from a file; the file is closed and opened; what was rebuilt is what
    /// was in memory, and it plays the same next day. Players who left keep their rows.
    #[test]
    fn a_save_holds_the_offseason_and_the_next_season() {
        let threads = 4;
        let path = temp("seasons");
        let mut league = League::new(9, 4, 6).unwrap();
        let mut save = Save::create(&path, &league).unwrap();
        assert_eq!(save.verify().unwrap().faults, Vec::<String>::new());
        while save.advance_day(&mut league, threads).unwrap() {}
        let first_games = league.games.len() + league.farm.games.len();
        let rep = save.offseason(&mut league, &OffConfig::default()).unwrap();
        assert_eq!(rep.drafted.len(), 20);
        assert!(save.advance_day(&mut league, threads).unwrap());
        save.close().unwrap();

        let (mut save, mut l) = Save::open(&path).unwrap();
        assert_eq!((l.season, l.day, l.next_player_id, l.games_each), (2, league.day, league.next_player_id, 6));
        assert_eq!(l.history, league.history);
        assert_eq!(l.history.len(), 1);
        assert_eq!(l.people, league.people);
        assert_eq!(l.clubs, league.clubs);
        assert_eq!(l.free_agents, league.free_agents);
        assert_eq!(l.lineups, league.lineups);
        assert_eq!(l.active, league.active);
        assert_eq!(l.schedule, league.schedule);
        assert_eq!(l.games, league.games);
        assert_eq!(l.stats, league.stats);
        assert_eq!(l.records, league.records);
        assert_eq!(l.turn, league.turn);
        // The next day from the file is the next day in memory.
        assert!(league.advance_day(threads));
        assert!(save.advance_day(&mut l, threads).unwrap());
        assert_eq!(l.digest(), league.digest());
        assert_eq!(l.stats, league.stats);

        let v = save.verify().unwrap();
        assert_eq!(v.faults, Vec::<String>::new());
        assert_eq!(v.games as usize, first_games + l.games.len() + l.farm.games.len());
        assert_eq!(l.farm, league.farm);
        let left: u32 = save.conn.query_row("SELECT COUNT(*) FROM player WHERE left_season = 1", [], |r| r.get(0)).unwrap();
        assert_eq!(left as usize, rep.retired_unsigned.len() + rep.retired_old.len());
        assert!(left > 0);
        let rows: u32 = save.conn.query_row("SELECT COUNT(*) FROM player", [], |r| r.get(0)).unwrap();
        assert_eq!(rows as usize, l.people.len() + left as usize);
        // A changed player is found.
        save.conn.execute("UPDATE player_attr SET attrs = (SELECT attrs FROM player_attr ORDER BY player_id LIMIT 1) WHERE player_id = (SELECT MAX(id) FROM player)", []).unwrap();
        let f = save.verify().unwrap().faults;
        assert!(f.iter().any(|x| x.contains("the players are not the ones")), "{f:?}");
    }

    /// A call-up is written when it is made: the file opens to the rosters, lineups and
    /// return days in memory.
    #[test]
    fn a_roster_move_is_saved() {
        let path = temp("move");
        let mut league = League::new(6, 2, 3).unwrap();
        let mut save = Save::create(&path, &league).unwrap();
        let farm = league.farm_players(1);
        let hitter = |id: &&PlayerId| !league.people[*id].player.role.is_pitcher();
        let (up, down) = (*farm.iter().find(hitter).unwrap(), *league.active[1].iter().find(hitter).unwrap());
        assert_eq!(save.swap_levels(&mut league, 1, up, down).unwrap(), Ok(()));
        assert_eq!(save.swap_levels(&mut league, 1, up, down).unwrap(), Err(MoveError::NotActive));
        save.close().unwrap();
        let (save, l) = Save::open(&path).unwrap();
        assert_eq!(l.active, league.active);
        assert_eq!(l.clubs, league.clubs);
        assert_eq!(l.lineups, league.lineups);
        assert_eq!(l.farm, league.farm);
        assert_eq!(l.return_day, league.return_day);
        assert_eq!(l.return_day.get(&down), Some(&11));
        assert_eq!(save.verify().unwrap().faults, Vec::<String>::new());
    }

    /// Trades are saved (league-spec §7.4): the CPU clubs' trades of the first week, made
    /// in the day runner, and a two-for-one trade made by hand with its cut and its
    /// signing. The file is closed and opened; what was rebuilt is what was in memory.
    #[test]
    fn trades_are_saved() {
        let path = temp("trade");
        let mut league = League::with_fog(7, 12, 12, crate::scout::FogConfig::off()).unwrap();
        let mut save = Save::create(&path, &league).unwrap();
        assert!(save.advance_day(&mut league, 4).unwrap());
        let cpu = league.trades.len();
        assert!(cpu > 0, "the CPU clubs made no trade in the first week");
        // Club 0 sends its two cheapest pitchers for club 1's cheapest.
        let cheap = |l: &League, t: usize, n: usize| {
            let mut v: Vec<PlayerId> = l.clubs[t].iter().copied().filter(|id| l.people[id].player.role.is_pitcher()).collect();
            v.sort_by_key(|id| (l.books.contracts[id].salary, *id));
            v.truncate(n);
            v
        };
        let offer = crate::trade::Offer { a: 0, b: 1, a_gives: cheap(&league, 0, 2), b_gives: cheap(&league, 1, 1) };
        let rec = save.trade(&mut league, &offer).unwrap().unwrap();
        assert_eq!((rec.cut.len(), rec.signed.len()), (1, 1));
        assert_eq!(league.trades.len(), cpu + 1);
        // A trade that is not legal writes nothing.
        let chain = save.state_digest().unwrap();
        assert!(save.trade(&mut league, &offer).unwrap().is_err());
        assert_eq!(save.state_digest().unwrap(), chain);
        save.close().unwrap();
        let (mut save, mut l) = Save::open(&path).unwrap();
        assert!(!l.fog.on);
        assert_eq!(l.trades, league.trades);
        assert_eq!(l.clubs, league.clubs);
        assert_eq!(l.active, league.active);
        assert_eq!(l.lineups, league.lineups);
        assert_eq!(l.free_agents, league.free_agents);
        assert_eq!(l.farm, league.farm);
        assert_eq!(l.digest(), league.digest());
        assert_eq!(save.verify().unwrap().faults, Vec::<String>::new());
        // The two leagues play the same next day.
        assert!(save.advance_day(&mut l, 4).unwrap());
        assert!(league.play_day(4));
        assert_eq!(l.digest(), league.digest());
    }

    /// The B7 test "reload changes nothing" (league-spec §8 item 5): after a close and an
    /// open every club's report on every player is the same, range and center. Nothing of a
    /// report is stored; the playing time it follows is.
    #[test]
    fn scouting_reports_are_the_same_after_a_reload() {
        use crate::attr::Attr;
        let path = temp("scout");
        let mut league = League::new(6, 2, 3).unwrap();
        let mut save = Save::create(&path, &league).unwrap();
        assert!(save.advance_day(&mut league, 4).unwrap());
        assert!(save.advance_day(&mut league, 4).unwrap());
        save.close().unwrap();
        let (_, l) = Save::open(&path).unwrap();
        assert!(l.fog.on && l.fog == league.fog);
        assert_eq!(l.exposure, league.exposure);
        assert!(!l.exposure.is_empty());
        let (a, b) = (league.lens(), l.lens());
        let mut ranges = 0;
        for id in league.people.keys() {
            for team in [0, 1, crate::scout::PUBLIC] {
                for attr in Attr::ALL {
                    assert_eq!(a.reading(team, *id, attr), b.reading(team, *id, attr));
                    assert_eq!(a.potential(team, *id, attr), b.potential(team, *id, attr));
                    ranges += (a.reading(team, *id, attr).half > 0.0) as u32;
                }
            }
        }
        assert!(ranges > 1000);
        // Two days of games have narrowed the range of a player who played.
        let before = crate::scout::Lens::new(&league.people, &league.clubs, league.exposure.clone(), league.seeds.stream(), league.fog, 1);
        assert!(league.people.keys().any(|id| a.reading(1, *id, Attr::Command).half < before.reading(1, *id, Attr::Command).half));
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
