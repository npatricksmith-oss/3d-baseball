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
//! the day in id order: every field of its result row ‖ playoff stage ‖ champion)`. Two runs
//! agree until the first day that differs, and a result row changed in any field breaks its
//! day's link.
//!
//! **The seal.** Every commit also stores one digest for each table that is not a result, a
//! log or a chain link (the `seal` table; a finished season's schedule, playoff series and
//! trades are sealed once, together). [`Save::verify`] makes the digests again: a table
//! changed outside the game is named.
//!
//! **A failed write can be done again.** Every write ([`Save::advance_day`],
//! [`Save::offseason`], [`Save::swap_levels`], [`Save::trade`]) is done on a copy of the
//! league, and the caller's league becomes the copy only after the commit. When a write
//! fails, the file and the league in memory are both as they were, and the same call can be
//! made again.
//!
//! **Many seasons** (B3). Schedule, result, log, playoff and day rows are keyed by season, and
//! old seasons stay in the file. The offseason is one commit ([`Save::offseason`]): the
//! finished season's summary, each player's new attributes, the new players, who left, the
//! rosters and the next schedule. A season's "day 0" link in the chain is the digest of the
//! players it starts with.
//!
//! **Not here yet** (later parts of B2 and later steps): transactions, load records, belief
//! tables and the `cache_*` tables (nothing of them exists). A game that a person manages is in
//! [`crate::live_game`], the way back in [`crate::restore`], and the test that kills the process
//! in a write in `tests/crash.rs`.

use crate::attr::Attr;
use crate::bootstrap::Person;
use crate::chronicle::{History, HistoryError};
use crate::codec::{Dec, DecodeError};
use crate::develop::Growth;
use crate::farm::{Farm, MoveError};
use crate::ledger::{Entry, Kind};
use crate::lineup::Lineup;
use crate::live_game::LiveGame;
use crate::moves::Move;
use crate::offseason::{OffConfig, OffError, OffseasonReport, SeasonSummary, WinterPlan};
use crate::picks::Pick;
use crate::player::{Enc, PlayerId, TeamId};
use crate::runner::{all_threads, par_map};
use crate::schedule::{Schedule, ScheduledGame, Series, game_season, is_farm, is_playoff};
use crate::season::{ClubRecord, DayError, ExtractedGame, GameRecord, League, Playoffs, PlayoffSeries, Stats, extract_game};
use crate::signing::{SignError, Signing};
use crate::skipper::{Change, Skipper, Skippers, Wanted};
use crate::stream::Seeds;
use crate::teams::Team;
use crate::trade::{Answer, OfferToMe};
use bb_game::spec::PenRole;
use bb_game::style::Style;
use rusqlite::{Connection, OpenFlags, OptionalExtension, TransactionBehavior, params};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// "BBLG": marks a file as a league save (`PRAGMA application_id`).
pub const APPLICATION_ID: i32 = 0x4242_4C47;
/// The table layout's version (`PRAGMA user_version`, `meta.schema_version`).
pub const SCHEMA_VERSION: i32 = 2;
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
    /// The save needs migration before this operation can complete.
    NeedsMigration { found: i32 },
    /// The file is a league save but its contents do not hold together.
    Damaged(String),
    /// A league can be put in a new file only before its first game.
    NotAtTheStart,
    /// The offseason was refused; nothing was written.
    Offseason(OffError),
    /// The day could not be played; nothing was written.
    Day(DayError),
    /// The history before Season 1 cannot be read, or does not fit this league.
    History(HistoryError),
    /// The league has a history already, and it is written only once.
    HasHistory,
    /// A game that a person manages has begun. The league waits for its end.
    GameInProgress,
    /// The game goes on in another window, or its day has been played.
    GameMoved,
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
            SaveError::NeedsMigration { found } => write!(f, "this save needs migration from layout {found}"),
            SaveError::Damaged(why) => write!(f, "this save is damaged: {why}"),
            SaveError::NotAtTheStart => write!(f, "a league can be put in a new file only before its first game"),
            SaveError::Offseason(e) => write!(f, "the offseason was refused and nothing was written: {e:?}"),
            SaveError::Day(e) => write!(f, "the day could not be played and nothing was written: {e:?}"),
            SaveError::History(e) => write!(f, "{e}"),
            SaveError::HasHistory => write!(f, "this league has a history already"),
            SaveError::GameInProgress => write!(f, "finish the game in progress first"),
            SaveError::GameMoved => write!(
                f,
                "this game goes on in another window, or its day has been played"
            ),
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
CREATE TABLE team_orders (team_id INTEGER PRIMARY KEY REFERENCES team(id), orders BLOB NOT NULL, farm_orders BLOB NOT NULL);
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
-- One digest for each sealed table (its name), and one for each finished season's schedule, playoff
-- series and trades ('season N'). Written by every commit; checked by verify.
CREATE TABLE seal (part TEXT PRIMARY KEY, digest BLOB NOT NULL) WITHOUT ROWID;
-- B8: the history pages (league-spec §2.4 item 3). A finished big-league season of a player
-- (`line`: his batting, pitching and fielding numbers), the awards, the Hall of Fame.
CREATE TABLE career_line (player_id INTEGER NOT NULL REFERENCES player(id), season INTEGER NOT NULL, team INTEGER NOT NULL, line BLOB NOT NULL, score INTEGER NOT NULL, PRIMARY KEY (player_id, season)) WITHOUT ROWID;
CREATE TABLE award (season INTEGER NOT NULL, league INTEGER NOT NULL, kind INTEGER NOT NULL, role INTEGER NOT NULL, player_id INTEGER NOT NULL REFERENCES player(id), team INTEGER NOT NULL, score INTEGER NOT NULL, PRIMARY KEY (season, league, kind, role)) WITHOUT ROWID;
CREATE TABLE hall_of_fame (player_id INTEGER PRIMARY KEY REFERENCES player(id), inducted INTEGER NOT NULL, seasons INTEGER NOT NULL, score INTEGER NOT NULL) WITHOUT ROWID;
";

/// Every winter's development report (league-spec §5.2), one row for each finished season. The
/// first offseason makes the table, so an older save needs no migration: it has no report of the
/// winters before. Its seal is the row `development`, once the table exists.
const DEVELOPMENT: &str = "development";
const DEVELOPMENT_TABLE: &str =
    "CREATE TABLE IF NOT EXISTS development (season INTEGER PRIMARY KEY, report BLOB NOT NULL);";

/// The hundred years before Season 1 (docs/league-history.md): the `history` as it was made,
/// which any league can use, and the `cast`, the players of this league who are in it. A league
/// made without a history has no such table, so an older save needs no migration. Written once.
const CHRONICLE: &str = "chronicle";
const CHRONICLE_TABLE: &str =
    "CREATE TABLE chronicle (part TEXT PRIMARY KEY, body BLOB NOT NULL) WITHOUT ROWID;";

/// Every call-up, one row each (league-spec §3.1 item 3), numbered from 0 in each season. The
/// first one makes the table, so an older save needs no migration: it has none of the call-ups
/// before. Its seal is the row `roster_move`, once the table exists. A day's digest holds the
/// day's moves too.
const ROSTER_MOVE: &str = "roster_move";
const ROSTER_MOVE_TABLE: &str = "CREATE TABLE IF NOT EXISTS roster_move (season INTEGER NOT NULL, ord INTEGER NOT NULL, day INTEGER NOT NULL, team_id INTEGER NOT NULL REFERENCES team(id), up INTEGER NOT NULL REFERENCES player(id), down INTEGER NOT NULL REFERENCES player(id), PRIMARY KEY (season, ord)) WITHOUT ROWID;";

/// Every signing, release, renewal and draft pick, one row each ([`crate::ledger`]), numbered
/// from 0 in each season; the winter before a season is its day 0. The first one makes the
/// table, as for `roster_move`: an older save has none of the moves before. A day's digest
/// holds the day's rows too.
const LEDGER: &str = "ledger";
const LEDGER_TABLE: &str = "CREATE TABLE IF NOT EXISTS ledger (season INTEGER NOT NULL, ord INTEGER NOT NULL, day INTEGER NOT NULL, team_id INTEGER NOT NULL REFERENCES team(id), player_id INTEGER NOT NULL REFERENCES player(id), kind INTEGER NOT NULL, money INTEGER NOT NULL, years INTEGER NOT NULL, PRIMARY KEY (season, ord)) WITHOUT ROWID;";
/// The trades that other clubs offered to the owner's club ([`crate::trade::OfferToMe`]),
/// numbered from 0 in each season. The first one makes the table, as for `roster_move`.
const TRADE_OFFER: &str = "trade_offer";
const TRADE_OFFER_TABLE: &str = "CREATE TABLE IF NOT EXISTS trade_offer (season INTEGER NOT NULL, ord INTEGER NOT NULL, day INTEGER NOT NULL, team_a INTEGER NOT NULL REFERENCES team(id), team_b INTEGER NOT NULL REFERENCES team(id), a_gives TEXT NOT NULL, b_gives TEXT NOT NULL, answer INTEGER NOT NULL, PRIMARY KEY (season, ord)) WITHOUT ROWID;";
/// Every manager the league has had ([`crate::skipper`]), numbered from 0, and every change of
/// one. A save from before them has neither table until its next winter or change of manager:
/// its clubs' managers are made from the league's seed, with the seasons played so far.
const SKIPPER: &str = "skipper";
const SKIPPER_CHANGE: &str = "skipper_change";
const SKIPPER_TABLES: &str = "CREATE TABLE IF NOT EXISTS skipper (id INTEGER PRIMARY KEY, given TEXT NOT NULL, family TEXT NOT NULL, born INTEGER NOT NULL, style INTEGER NOT NULL, team_id INTEGER UNIQUE REFERENCES team(id), since INTEGER NOT NULL, wins INTEGER NOT NULL, losses INTEGER NOT NULL, retired INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS skipper_change (ord INTEGER PRIMARY KEY, season INTEGER NOT NULL, team_id INTEGER NOT NULL REFERENCES team(id), wins INTEGER NOT NULL, losses INTEGER NOT NULL, old INTEGER NOT NULL REFERENCES skipper(id), new INTEGER NOT NULL REFERENCES skipper(id), chosen INTEGER NOT NULL);";
/// The lists that a save has once they have a row. Each is sealed whole.
const LATER_LISTS: [&str; 5] = [ROSTER_MOVE, LEDGER, TRADE_OFFER, SKIPPER, SKIPPER_CHANGE];

/// Marks a save whose clubs wear the numbers of [`crate::shirts`] ([`Save::give_real_numbers`]).
const REAL_NUMBERS: &str = "INSERT INTO meta VALUES ('real_numbers', '1')";

/// Farm series ids in a save start here (a season has far fewer big-league series).
const FARM_SERIES_ID_BASE: u32 = 100_000;

/// The sealed tables: every row of each is in the table's digest.
const SEALED_WHOLE: [&str; 17] = ["league_config", "league_state", "team", "player", "player_blueprint", "player_attr", "roster_slot", "team_orders", "season_history", "contract", "dead_money", "pool_ask", "gm_state", "exposure", "career_line", "award", "hall_of_fame"];
/// The sealed tables whose rows belong to a season (`season` is their first column). The
/// current season's rows are sealed table by table; a finished season's rows are sealed
/// together, once, when its offseason is committed.
const SEALED_BY_SEASON: [&str; 5] = ["schedule_series", "schedule_game", "schedule_info", "playoff_series", "trade"];


/// The tables of the full-state digest, in hashing order (§9.8 item 1: every table but
/// `meta`, `schema_migrations` and `save_log`).
const DIGEST_TABLES: [&str; 26] =
    ["league_config", "league_state", "team", "player", "player_blueprint", "player_attr", "roster_slot", "team_orders", "schedule_series", "schedule_game", "schedule_info", "playoff_series", "game_result", "game_log", "day_commit", "season_history", "contract", "dead_money", "pool_ask", "gm_state", "trade", "exposure", "career_line", "award", "hall_of_fame", "seal"];

/// An open league save.
pub struct Save {
    conn: Connection,
    /// The digest chain at the last committed day (zeros before the first).
    chain: [u8; 32],
    /// Why the last restore point could not be written ([`crate::restore`]).
    pub(crate) restore_fault: Option<String>,
}

/// What `verify` found (§9.10 item 2).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct VerifyReport {
    pub schema_version: i32,
    pub games: u32,
    pub days: u32,
    pub log_bytes_raw: u64,
    pub log_bytes_stored: u64,
    /// Every fault found; empty when the save is good.
    pub faults: Vec<String>,
}

/// The roles a manager can give a reliever, by their code in the save.
const SET_ROLES: [PenRole; 4] = [
    PenRole::Closer,
    PenRole::Setup,
    PenRole::Middle,
    PenRole::Long,
];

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
    // v2 keeps the v1 bytes (and seal) when the two orders agree.
    if l.vs_left != l.order || !l.roles.is_empty() {
        l.vs_left.iter().for_each(|id| e.u32(*id));
    }
    // Bullpen roles follow only when the manager has set them (2026-12-24).
    if !l.roles.is_empty() {
        e.u32(l.roles.len() as u32);
        for (id, role) in &l.roles {
            e.u32(*id);
            e.u8(*role as u8);
        }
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
    let mut vs_left = order;
    if d.done().is_err() {
        for id in &mut vs_left {
            *id = d.u32()?;
        }
    }
    let mut roles = BTreeMap::new();
    if d.done().is_err() {
        for _ in 0..d.u32()? {
            let id = d.u32()?;
            let role = SET_ROLES.get(d.u8()? as usize);
            roles.insert(id, *role.ok_or(DecodeError("a bullpen role code"))?);
        }
        d.done()?;
    }
    Ok(Lineup {
        field,
        dh,
        order,
        vs_left,
        rotation,
        roles,
        numbers,
    })
}

fn digest32(b: Vec<u8>) -> Result<[u8; 32], SaveError> {
    b.try_into().map_err(|_| SaveError::Damaged("a digest is not 32 bytes".to_string()))
}

/// The digest of one day: its games in id order, every field of each result (the league is
/// rebuilt from all of them), then where the playoffs stand, then the roster moves and the
/// ledger's entries that count from this day (`moves`, `ledger`: the season's). A day without
/// them has no word on them, as in a save from before they were kept.
fn day_digest(
    prev: &[u8; 32],
    season: i32,
    day: u16,
    games: &[GameRecord],
    playoffs: Option<&Playoffs>,
    moves: &[Move],
    ledger: &[Entry],
) -> ([u8; 32], [u8; 32]) {
    let mut e = Enc::new();
    e.i32(season);
    e.u16(day);
    e.u32(games.len() as u32);
    for g in games {
        e.u32(g.game_id);
        e.u16(g.day);
        e.u16(g.home);
        e.u16(g.away);
        e.u16(g.runs[0]);
        e.u16(g.runs[1]);
        e.u8(g.innings);
        e.u32(g.starters[0]);
        e.u32(g.starters[1]);
        e.u8(g.playoff as u8);
        e.bytes(&g.digest);
        e.u32(g.log_bytes);
    }
    e.u8(playoffs.map_or(0, |p| p.stage));
    e.u16(playoffs.and_then(|p| p.champion).unwrap_or(TeamId::MAX));
    moves
        .iter()
        .filter(|m| m.day == day)
        .for_each(|m| m.encode(&mut e));
    let of_day = || ledger.iter().filter(|x| x.day == day);
    if of_day().next().is_some() {
        e.str(LEDGER);
        of_day().for_each(|x| x.encode(&mut e));
    }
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

fn career_bytes(l: &crate::honors::SeasonLine) -> Vec<u8> {
    let mut e = Enc::new();
    crate::honors::bat_fields(&l.bat).into_iter().chain(crate::honors::pit_fields(&l.pit)).chain([l.field.g, l.field.chances, l.field.plays]).for_each(|v| e.u32(v));
    e.0
}

/// Use the same rebuilt big-league regular-season totals as the player pages, across
/// all clubs. Keep the original team, batting, fielding and historical awards.
fn rescore_career_pitching(tx: Option<&rusqlite::Transaction>, league: &mut League) -> Result<(), SaveError> {
    use crate::season::PitchStat;
    use crate::statbook::Level;
    for (&id, lines) in &mut league.career {
        for line in lines {
            let past = league.book.past_season(line.season).ok_or_else(|| SaveError::Damaged(format!("no history for season {}", line.season)))?;
            let p = past.books[Level::Big as usize].player_pit(id);
            let pit = PitchStat { g: p.g, w: p.w, l: p.l, outs: p.outs, bf: p.bf, h: p.h, runs: p.r, bb: p.bb, k: p.k, hr: p.hr, hbp: p.hbp, pitches: p.pitches };
            if pit != line.pit {
                // Reassigning a run leaves the league rate and outs unchanged. Each
                // run charged costs ten points of a season's score (tenths of a run), in the
                // score those seasons were given and in honors::scores.
                line.score += 10 * (line.pit.runs as i32 - pit.runs as i32);
                line.pit = pit;
                if let Some(tx) = tx {
                    tx.execute("UPDATE career_line SET line = ?1, score = ?2 WHERE player_id = ?3 AND season = ?4", params![career_bytes(line), line.score, id, line.season])?;
                }
            }
        }
    }
    Ok(())
}

/// The history rows that the offseason after season `finished` made: that season's career
/// lines and awards, and the new members of the Hall of Fame.
fn write_honors(tx: &rusqlite::Transaction, league: &League, finished: i32) -> Result<(), SaveError> {
    for (id, lines) in &league.career {
        for l in lines.iter().filter(|l| l.season == finished) {
            tx.execute("INSERT INTO career_line VALUES (?1, ?2, ?3, ?4, ?5)", params![id, l.season, l.team, career_bytes(l), l.score])?;
        }
    }
    for a in league.awards.iter().filter(|a| a.season == finished) {
        tx.execute("INSERT INTO award VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)", params![a.season, a.league, a.kind as u8, a.role as u8, a.player, a.team, a.score])?;
    }
    for h in league.hall.iter().filter(|h| h.inducted == finished) {
        tx.execute("INSERT INTO hall_of_fame VALUES (?1, ?2, ?3, ?4)", params![h.player, h.inducted, h.seasons, h.score])?;
    }
    Ok(())
}

/// The history pages as stored: career lines, awards, the Hall of Fame, and the names of
/// the players who left (from their `player` rows, which are never deleted).
fn read_honors(conn: &Connection, league: &mut League) -> Result<(), SaveError> {
    use crate::honors::{Alumnus, Award, AwardKind, HallMember, SeasonLine, bat_from, pit_from};
    let role = |code: u8, what: &str| crate::role::Role::ALL.get(code as usize).copied().ok_or_else(|| SaveError::Damaged(format!("{what} has role code {code}")));
    let mut q = conn.prepare("SELECT player_id, season, team, line, score FROM career_line ORDER BY player_id, season")?;
    for row in q.query_map([], |r| Ok((r.get::<_, PlayerId>(0)?, r.get::<_, i32>(1)?, r.get::<_, TeamId>(2)?, r.get::<_, Vec<u8>>(3)?, r.get::<_, i32>(4)?)))? {
        let (id, season, team, bytes, score) = row?;
        let mut d = Dec::new(&bytes);
        let v: Vec<u32> = (0..28).map(|_| d.u32()).collect::<Result<_, _>>()?;
        d.done()?;
        let field = crate::season::FieldStat { g: v[25], chances: v[26], plays: v[27] };
        league.career.entry(id).or_default().push(SeasonLine { season, team, bat: bat_from(&v[..13]), pit: pit_from(&v[13..25]), field, score });
    }
    let mut q = conn.prepare("SELECT season, league, kind, role, player_id, team, score FROM award ORDER BY season, league, kind, role")?;
    for row in q.query_map([], |r| Ok((r.get::<_, i32>(0)?, r.get::<_, u8>(1)?, r.get::<_, u8>(2)?, r.get::<_, u8>(3)?, r.get::<_, PlayerId>(4)?, r.get::<_, TeamId>(5)?, r.get::<_, i32>(6)?)))? {
        let (season, lg, kind, r, player, team, score) = row?;
        let kind = AwardKind::from_code(kind).ok_or_else(|| SaveError::Damaged(format!("an award of season {season} has kind code {kind}")))?;
        league.awards.push(Award { season, league: lg, kind, role: role(r, "an award")?, player, team, score });
    }
    let mut q = conn.prepare("SELECT player_id, inducted, seasons, score FROM hall_of_fame ORDER BY inducted, player_id")?;
    for row in q.query_map([], |r| Ok(HallMember { player: r.get(0)?, inducted: r.get(1)?, seasons: r.get(2)?, score: r.get(3)? }))? {
        league.hall.push(row?);
    }
    let mut q = conn.prepare("SELECT id, role, given, family, class_season, draft_age, left_season FROM player WHERE left_season IS NOT NULL ORDER BY id")?;
    for row in q.query_map([], |r| {
        Ok((
            r.get::<_, PlayerId>(0)?,
            r.get::<_, u8>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, String>(3)?,
            r.get::<_, i32>(4)?,
            r.get::<_, u8>(5)?,
            r.get::<_, i32>(6)?,
        ))
    })? {
        let (id, r, given, family, class_season, draft_age, last_season) = row?;
        league.alumni.insert(
            id,
            Alumnus {
                name: format!("{given} {family}"),
                role: role(r, "a player")?,
                last_season,
                birth_year: Some(class_season - draft_age as i32),
            },
        );
    }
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
        tx.execute("INSERT OR REPLACE INTO team_orders VALUES (?1, ?2, ?3)", params![t as i64, lineup_bytes(&league.lineups[t]), lineup_bytes(&league.farm.lineups[t])])?;
    }
    for (ord, id) in league.free_agents.iter().enumerate() {
        // For a pool player `return_day` holds the league day he entered the pool in this
        // season, after opening day (`League::pool_since`); NULL: unsigned the whole season.
        tx.execute("INSERT INTO roster_slot VALUES (?1, NULL, 'pool', ?2, ?3)", params![id, ord as i64, league.pool_since.get(id)])?;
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

/// A club's own winter ([`WinterPlan`]) as keys of the sealed settings, which hold whole
/// numbers: the finished season, how many steps are chosen, and one key for each player of a
/// step (step 0 the players it keeps, then the rounds of free agency) with his salary and
/// seasons. The last cuts have a key of their own, and one for each player.
fn write_winter(
    tx: &rusqlite::Transaction,
    club: TeamId,
    season: i32,
    plan: &WinterPlan,
) -> Result<(), SaveError> {
    let key = format!("winter_{club}");
    tx.execute(
        "DELETE FROM league_config WHERE key GLOB ?1",
        [format!("{key}_*")],
    )?;
    let put = |name: String, value: i64| {
        tx.execute(
            "INSERT INTO league_config VALUES (?1, ?2)",
            params![format!("{key}_{name}"), value],
        )
    };
    put("season".into(), season.into())?;
    let steps = plan.begun() as usize + plan.offers.len();
    put("steps".into(), steps as i64)?;
    if plan.assistant_kept {
        put("assistant".into(), 1)?;
    }
    for (id, years) in plan.keep.iter().flatten() {
        put(format!("0_{id}"), i64::from(*years))?;
    }
    for (round, offers) in plan.offers.iter().enumerate() {
        for (id, (salary, years)) in offers {
            let terms = i64::from(*salary) << 8 | i64::from(*years);
            put(format!("{}_{id}", round + 1), terms)?;
        }
    }
    if let Some(cuts) = &plan.cuts {
        put("cuts".into(), cuts.len() as i64)?;
        for id in cuts {
            put(format!("cut_{id}"), 1)?;
        }
    }
    Ok(())
}

/// The choices of [`write_winter`], if they are for the winter after `season`.
fn read_winter(
    conn: &Connection,
    club: TeamId,
    season: i32,
) -> Result<Option<WinterPlan>, SaveError> {
    let key = format!("winter_{club}_");
    let mut q = conn.prepare("SELECT key, value FROM league_config WHERE key GLOB ?1")?;
    let rows = q.query_map([format!("{key}*")], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
    })?;
    let rows: BTreeMap<String, i64> = rows.collect::<Result<_, _>>()?;
    let get = |name: &str| rows.get(&format!("{key}{name}")).copied();
    let steps = match (get("season"), get("steps")) {
        (Some(s), Some(steps)) if s == i64::from(season) && steps > 0 => steps as usize,
        _ => return Ok(None),
    };
    let mut keep = BTreeMap::new();
    let mut offers = vec![BTreeMap::new(); steps.min(64) - 1];
    let mut cuts = get("cuts").map(|_| BTreeSet::new());
    for (name, value) in &rows {
        let Some((step, id)) = name[key.len()..].split_once('_') else {
            continue;
        };
        let bad = || SaveError::Damaged(format!("winter choice {name}"));
        let id: PlayerId = id.parse().map_err(|_| bad())?;
        if step == "cut" {
            cuts.as_mut().ok_or_else(bad)?.insert(id);
            continue;
        }
        let step: usize = step.parse().map_err(|_| bad())?;
        let years = (value & 0xff) as u8;
        if step == 0 {
            keep.insert(id, years);
        } else {
            let round = offers.get_mut(step - 1).ok_or_else(bad)?;
            round.insert(id, ((value >> 8) as u32, years));
        }
    }
    let assistant_kept = get("assistant").is_some();
    if assistant_kept && !keep.is_empty() {
        return Err(SaveError::Damaged("winter choice of the assistant".into()));
    }
    Ok(Some(WinterPlan {
        keep: (!assistant_kept).then_some(keep),
        assistant_kept,
        offers,
        cuts,
    }))
}

/// One side of a trade: its players, then its draft picks (`p` and [`Pick::code`]). A trade of
/// players only is written as it was before clubs could trade picks.
fn goods_text(ids: &[PlayerId], picks: &[Pick]) -> String {
    let picks = picks.iter().map(|p| format!("p{}", p.code()));
    let ids = ids.iter().map(|id| id.to_string());
    ids.chain(picks).collect::<Vec<_>>().join(",")
}

fn pairs_text(v: &[(TeamId, PlayerId)]) -> String {
    v.iter().map(|(t, id)| format!("{t}:{id}")).collect::<Vec<_>>().join(",")
}

fn goods_from(text: &str) -> Result<(Vec<PlayerId>, Vec<Pick>), SaveError> {
    let bad = || SaveError::Damaged(format!("trade list {text}"));
    let (mut ids, mut picks) = (Vec::new(), Vec::new());
    for x in text.split(',').filter(|x| !x.is_empty()) {
        match x.strip_prefix('p') {
            Some(code) => picks.push(Pick::from_code(code).ok_or_else(bad)?),
            None => ids.push(x.parse().map_err(|_| bad())?),
        }
    }
    Ok((ids, picks))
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
        insert_trade(tx, league.season, first + i, t)?;
    }
    Ok(())
}

/// The call-ups since the last commit, with the rosters after them.
fn write_moves(tx: &rusqlite::Transaction, league: &League) -> Result<(), SaveError> {
    let stored = read_moves(tx, league.season)?.len();
    if league.moves.len() <= stored {
        return Ok(());
    }
    write_rosters(tx, league)?;
    tx.execute_batch(ROSTER_MOVE_TABLE)?;
    for (ord, m) in league.moves.iter().enumerate().skip(stored) {
        tx.execute(
            "INSERT INTO roster_move VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![league.season, ord as i64, m.day, m.club, m.up, m.down],
        )?;
    }
    Ok(())
}

fn read_moves(conn: &Connection, season: i32) -> Result<Vec<Move>, SaveError> {
    if !has_table(conn, ROSTER_MOVE)? {
        return Ok(Vec::new());
    }
    let sql = "SELECT day, team_id, up, down FROM roster_move WHERE season = ?1 ORDER BY ord";
    let mut q = conn.prepare(sql)?;
    let rows = q.query_map([season], |r| {
        Ok(Move {
            day: r.get(0)?,
            club: r.get(1)?,
            up: r.get(2)?,
            down: r.get(3)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// The ledger's entries since the last commit, with the rosters and the books after them.
fn write_ledger(tx: &rusqlite::Transaction, league: &League) -> Result<(), SaveError> {
    let stored = read_ledger(tx, league.season)?.len();
    if league.ledger.len() <= stored {
        return Ok(());
    }
    write_rosters(tx, league)?;
    write_books(tx, league)?;
    tx.execute_batch(LEDGER_TABLE)?;
    let mut add = tx.prepare("INSERT INTO ledger VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)")?;
    for (ord, x) in league.ledger.iter().enumerate().skip(stored) {
        add.execute(params![
            league.season,
            ord as i64,
            x.day,
            x.club,
            x.player,
            x.kind as u8,
            x.money,
            x.years
        ])?;
    }
    Ok(())
}

/// The managers and their changes: replaces what is stored.
fn write_skippers(tx: &rusqlite::Transaction, all: &Skippers) -> Result<(), SaveError> {
    tx.execute_batch(SKIPPER_TABLES)?;
    tx.execute_batch("DELETE FROM skipper_change; DELETE FROM skipper;")?;
    let sql = "INSERT INTO skipper VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)";
    let mut add = tx.prepare(sql)?;
    for (id, m) in all.men.iter().enumerate() {
        let style = m.style as u8;
        add.execute(params![
            id as u32, m.given, m.family, m.born, style, m.club, m.since, m.wins, m.losses,
            m.retired
        ])?;
    }
    let sql = "INSERT INTO skipper_change VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)";
    let mut add = tx.prepare(sql)?;
    for (ord, c) in all.changes.iter().enumerate() {
        add.execute(params![
            ord as u32, c.season, c.club, c.wins, c.losses, c.old, c.new, c.chosen
        ])?;
    }
    Ok(())
}

/// The managers of a league of `clubs` clubs; `None` in a save from before them.
fn read_skippers(conn: &Connection, clubs: usize) -> Result<Option<Skippers>, SaveError> {
    if !has_table(conn, SKIPPER)? {
        return Ok(None);
    }
    let sql = "SELECT given, family, born, style, team_id, since, wins, losses, retired, id FROM skipper ORDER BY id";
    let mut q = conn.prepare(sql)?;
    let mut rows = q.query([])?;
    let mut all = Skippers::default();
    while let Some(r) = rows.next()? {
        let (given, family): (String, String) = (r.get(0)?, r.get(1)?);
        let (style, id): (u8, u32) = (r.get(3)?, r.get(9)?);
        if id as usize != all.men.len() {
            return Err(SaveError::Damaged(format!("manager {id} is out of order")));
        }
        all.men.push(Skipper {
            given: crate::codec::intern(&given)?,
            family: crate::codec::intern(&family)?,
            born: r.get(2)?,
            style: *Style::ALL
                .get(usize::from(style))
                .ok_or_else(|| SaveError::Damaged(format!("manager style {style}")))?,
            club: r.get(4)?,
            since: r.get(5)?,
            wins: r.get(6)?,
            losses: r.get(7)?,
            retired: r.get(8)?,
        });
    }
    if let Some(club) = (0..clubs as TeamId).find(|c| all.of(*c).is_none()) {
        return Err(SaveError::Damaged(format!("club {club} has no manager")));
    }
    let sql =
        "SELECT season, team_id, wins, losses, old, new, chosen FROM skipper_change ORDER BY ord";
    let mut q = conn.prepare(sql)?;
    let changes = q.query_map([], |r| {
        Ok(Change {
            season: r.get(0)?,
            club: r.get(1)?,
            wins: r.get(2)?,
            losses: r.get(3)?,
            old: r.get(4)?,
            new: r.get(5)?,
            chosen: r.get(6)?,
        })
    })?;
    all.changes = changes.collect::<Result<_, _>>()?;
    Ok(Some(all))
}

fn read_ledger(conn: &Connection, season: i32) -> Result<Vec<Entry>, SaveError> {
    if !has_table(conn, LEDGER)? {
        return Ok(Vec::new());
    }
    let sql = "SELECT day, team_id, player_id, kind, money, years FROM ledger WHERE season = ?1 ORDER BY ord";
    let mut q = conn.prepare(sql)?;
    let rows = q.query_map([season], |r| {
        let kind: u8 = r.get(3)?;
        let kind = Kind::ALL.get(kind as usize).copied();
        let entry = |kind| {
            Ok(Entry {
                day: r.get(0)?,
                club: r.get(1)?,
                player: r.get(2)?,
                kind,
                money: r.get(4)?,
                years: r.get(5)?,
            })
        };
        kind.map(entry).transpose()
    })?;
    let bad = || SaveError::Damaged(format!("season {season}: an unknown kind in the ledger"));
    rows.map(|x| x?.ok_or_else(bad)).collect()
}

/// One trade's row. A row of the same season and number is replaced: a league that traded
/// before it was saved has written its trades at creation, and its day commit lists them again.
fn insert_trade(tx: &rusqlite::Transaction, season: i32, ord: usize, t: &crate::trade::TradeRecord) -> Result<(), SaveError> {
    tx.execute(
        "INSERT OR REPLACE INTO trade VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            season,
            ord as i64,
            t.day,
            t.offer.a,
            t.offer.b,
            goods_text(&t.offer.a_gives, &t.offer.a_picks),
            goods_text(&t.offer.b_gives, &t.offer.b_picks),
            pairs_text(&t.cut),
            pairs_text(&t.signed)
        ],
    )?;
    Ok(())
}

/// This season's offers to the owner's club, with his answers.
fn write_offers(tx: &rusqlite::Transaction, league: &League) -> Result<(), SaveError> {
    if league.offers.is_empty() {
        return Ok(());
    }
    tx.execute_batch(TRADE_OFFER_TABLE)?;
    for (ord, x) in league.offers.iter().enumerate() {
        let o = &x.offer;
        tx.execute(
            "INSERT OR REPLACE INTO trade_offer VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                league.season,
                ord as i64,
                x.day,
                o.a,
                o.b,
                goods_text(&o.a_gives, &o.a_picks),
                goods_text(&o.b_gives, &o.b_picks),
                x.answer as u8
            ],
        )?;
    }
    Ok(())
}

fn read_offers(conn: &Connection, season: i32) -> Result<Vec<OfferToMe>, SaveError> {
    if !has_table(conn, TRADE_OFFER)? {
        return Ok(Vec::new());
    }
    let sql = "SELECT day, team_a, team_b, a_gives, b_gives, answer FROM trade_offer WHERE season = ?1 ORDER BY ord";
    let mut q = conn.prepare(sql)?;
    let mut rows = q.query([season])?;
    let mut out = Vec::new();
    while let Some(r) = rows.next()? {
        let answer = match r.get::<_, u8>(5)? {
            0 => Answer::None,
            1 => Answer::Yes,
            2 => Answer::No,
            x => return Err(SaveError::Damaged(format!("answer {x} to a trade offer"))),
        };
        let (a_gives, a_picks) = goods_from(&r.get::<_, String>(3)?)?;
        let (b_gives, b_picks) = goods_from(&r.get::<_, String>(4)?)?;
        out.push(OfferToMe {
            day: r.get(0)?,
            offer: crate::trade::Offer {
                a: r.get(1)?,
                b: r.get(2)?,
                a_gives,
                b_gives,
                a_picks,
                b_picks,
            },
            answer,
        });
    }
    Ok(out)
}

fn read_trades(conn: &Connection, season: i32) -> Result<Vec<crate::trade::TradeRecord>, SaveError> {
    let mut out = Vec::new();
    let mut q = conn.prepare("SELECT day, team_a, team_b, a_gives, b_gives, cut, signed FROM trade WHERE season = ?1 ORDER BY ord")?;
    let rows = q.query_map(params![season], |r| Ok((r.get::<_, u16>(0)?, r.get::<_, TeamId>(1)?, r.get::<_, TeamId>(2)?, r.get::<_, String>(3)?, r.get::<_, String>(4)?, r.get::<_, String>(5)?, r.get::<_, String>(6)?)))?;
    for row in rows {
        let (day, a, b, ag, bg, cut, signed) = row?;
        let ((a_gives, a_picks), (b_gives, b_picks)) = (goods_from(&ag)?, goods_from(&bg)?);
        out.push(crate::trade::TradeRecord {
            day,
            offer: crate::trade::Offer {
                a,
                b,
                a_gives,
                b_gives,
                a_picks,
                b_picks,
            },
            cut: pairs_from(&cut)?,
            signed: pairs_from(&signed)?,
        });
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

/// A season's schedule at one level. Farm series ids start at `FARM_SERIES_ID_BASE`; a farm
/// game is known by its id (league-spec §4.5).
fn write_schedule(tx: &rusqlite::Transaction, s: &Schedule, farm: bool) -> Result<(), SaveError> {
    let base = if farm { FARM_SERIES_ID_BASE as i64 } else { 0 };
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
    let (lo, hi) = if farm { (FARM_SERIES_ID_BASE, u32::MAX) } else { (0, FARM_SERIES_ID_BASE - 1) };
    let (days, rounds, attempt): (u16, u16, u32) = conn.query_row("SELECT days, rounds, attempt FROM schedule_info WHERE season = ?1 AND farm = ?2", params![season, farm], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
    let series: Vec<Series> = conn
        .prepare("SELECT round, home, away, games, first_day FROM schedule_series WHERE season = ?1 AND id BETWEEN ?2 AND ?3 ORDER BY id")?
        .query_map(params![season, lo, hi], |r| Ok(Series { round: r.get(0)?, home: r.get(1)?, away: r.get(2)?, games: r.get(3)?, first_day: r.get(4)? }))?
        .collect::<Result<_, _>>()?;
    let games: Vec<ScheduledGame> = conn
        .prepare("SELECT game_id, day, home, away, series_id FROM schedule_game WHERE season = ?1 AND series_id BETWEEN ?2 AND ?3 ORDER BY game_id")?
        .query_map(params![season, lo, hi], |r| Ok(ScheduledGame { game_id: r.get(0)?, day: r.get(1)?, home: r.get(2)?, away: r.get(3)?, series: r.get::<_, u32>(4)? - lo }))?
        .collect::<Result<_, _>>()?;
    if let Some(g) = games.iter().find(|g| is_farm(g.game_id) != farm) {
        return Err(SaveError::Damaged(format!("scheduled game {} is at the wrong level", g.game_id)));
    }
    Ok(Schedule { season, teams, days, rounds, attempt, series, games })
}

/// A season's playoff series in the order they were made: each with its place and, apart, its
/// game list (`None`: the stored list cannot be read).
type SeriesRow = (u32, PlayoffSeries, Option<Vec<u32>>);

fn read_series(conn: &Connection, season: i32) -> Result<Vec<SeriesRow>, SaveError> {
    let mut out = Vec::new();
    let mut q = conn.prepare("SELECT ord, name, high, low, best_of, wins_high, wins_low, games FROM playoff_series WHERE season = ?1 ORDER BY ord")?;
    let rows = q.query_map(params![season], |r| Ok((r.get::<_, u32>(0)?, PlayoffSeries { name: r.get(1)?, high: r.get(2)?, low: r.get(3)?, best_of: r.get(4)?, wins: [r.get(5)?, r.get(6)?], games: Vec::new() }, r.get::<_, String>(7)?)))?;
    for row in rows {
        let (ord, s, text) = row?;
        let games: Option<Vec<u32>> = text.split(',').filter(|x| !x.is_empty()).map(|x| x.parse().ok()).collect();
        out.push((ord, s, games));
    }
    Ok(out)
}

/// The players in the league (the ones who have not left).
fn load_people(conn: &Connection) -> Result<BTreeMap<PlayerId, Person>, SaveError> {
    let mut people = BTreeMap::new();
    // A player with a missing row is reported by his id: he is never left out without a word
    // (a roster or a lineup can still name him).
    let mut q = conn.prepare("SELECT p.id, p.identity, b.blueprint, a.attrs FROM player p LEFT JOIN player_blueprint b ON b.player_id = p.id LEFT JOIN player_attr a ON a.player_id = p.id WHERE p.left_season IS NULL ORDER BY p.id")?;
    let rows = q.query_map([], |r| Ok((r.get::<_, PlayerId>(0)?, r.get::<_, Vec<u8>>(1)?, r.get::<_, Option<Vec<u8>>>(2)?, r.get::<_, Option<Vec<u8>>>(3)?)))?;
    for row in rows {
        let (id, identity, blueprint, attrs) = row?;
        let blueprint = blueprint.ok_or_else(|| SaveError::Damaged(format!("player {id} has no blueprint row")))?;
        let attrs = attrs.ok_or_else(|| SaveError::Damaged(format!("player {id} has no attributes row")))?;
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

/// Add the rows a query gives to a digest: every column of every row, in the query's order.
fn hash_rows(e: &mut Enc, conn: &Connection, sql: &str, season: Option<i32>) -> Result<(), SaveError> {
    use rusqlite::types::ValueRef;
    let mut q = conn.prepare(sql)?;
    let columns = q.column_count();
    let mut rows = match season {
        Some(s) => q.query(params![s])?,
        None => q.query([])?,
    };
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
    Ok(())
}

/// The digest of one part of the seal: a whole table (its name), the rows of `season` of a
/// season table (its name, with the season), or a finished season's rows of all the season
/// tables together (`season N`).
fn part_digest(conn: &Connection, part: &str, season: i32) -> Result<[u8; 32], SaveError> {
    let mut e = Enc::new();
    e.str(part);
    if SEALED_WHOLE.contains(&part)
        || [DEVELOPMENT, CHRONICLE].contains(&part)
        || LATER_LISTS.contains(&part)
    {
        hash_rows(&mut e, conn, &format!("SELECT * FROM {part} ORDER BY 1, 2"), None)?;
    } else if SEALED_BY_SEASON.contains(&part) {
        e.i32(season);
        hash_rows(&mut e, conn, &format!("SELECT * FROM {part} WHERE season = ?1 ORDER BY 1, 2"), Some(season))?;
    } else {
        for table in SEALED_BY_SEASON {
            e.str(table);
            hash_rows(&mut e, conn, &format!("SELECT * FROM {table} WHERE season = ?1 ORDER BY 1, 2"), Some(season))?;
        }
    }
    Ok(*e.digest().as_bytes())
}

fn season_part(season: i32) -> String {
    format!("season {season}")
}

pub(crate) fn has_table(conn: &Connection, name: &str) -> Result<bool, SaveError> {
    Ok(conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1)",
        [name],
        |r| r.get(0),
    )?)
}

fn read_my_club(conn: &Connection) -> Result<Option<TeamId>, SaveError> {
    let sql = "SELECT value FROM meta WHERE key = 'my_club'";
    let value: Option<String> = conn.query_row(sql, [], |r| r.get(0)).optional()?;
    let club = value.map(|s| s.parse()).transpose();
    club.map_err(|_| SaveError::Damaged("invalid my_club".into()))
}

/// The `league_config` key of [`crate::develop::DevConfig::club_spread`], as the bits of its
/// `f64`. A save from before 2026-12-28 does not have it: its clubs all teach alike.
const CLUB_SPREAD: &str = "dev_club_spread";

/// A yes or no of a club's front office that an older save does not have (no).
fn own_switch(conn: &Connection, key: &str) -> Result<bool, SaveError> {
    let sql = "SELECT value FROM league_config WHERE key = ?1";
    let value = conn.query_row(sql, [key], |r| r.get(0)).optional()?;
    Ok(value.unwrap_or(false))
}

fn has_development(conn: &Connection) -> Result<bool, SaveError> {
    has_table(conn, DEVELOPMENT)
}

/// Put a history into a league that has none, with this league's players in it.
fn write_chronicle(
    tx: &rusqlite::Transaction,
    league: &League,
    history: &History,
) -> Result<(), SaveError> {
    let cast = history.cast(league).map_err(SaveError::History)?;
    let cast = serde_json::to_vec(&cast).map_err(|e| SaveError::Damaged(e.to_string()))?;
    tx.execute_batch(CHRONICLE_TABLE)?;
    let mut put = tx.prepare("INSERT INTO chronicle VALUES (?1, ?2)")?;
    put.execute(params!["history", history.encode()])?;
    put.execute(params![
        "cast",
        zstd::encode_all(&cast[..], LOG_ZSTD_LEVEL)?
    ])?;
    tx.execute(
        "INSERT INTO seal VALUES (?1, ?2)",
        params![CHRONICLE, &part_digest(tx, CHRONICLE, league.season)?[..]],
    )?;
    Ok(())
}

/// Keep the report of the winter after season `finished`.
fn write_development(
    tx: &rusqlite::Transaction,
    league: &League,
    finished: i32,
) -> Result<(), SaveError> {
    let mut e = Enc::new();
    e.u32(league.development.len() as u32);
    for (id, g) in &league.development {
        e.u32(*id);
        e.u16(g.team.unwrap_or(crate::scout::PUBLIC));
        e.u16(g.share);
        e.u8(g.changes.len() as u8);
        for (attr, points) in &g.changes {
            e.u8(attr.index() as u8);
            e.u16(*points as u16);
        }
    }
    tx.execute_batch(DEVELOPMENT_TABLE)?;
    tx.execute(
        "INSERT INTO development VALUES (?1, ?2)",
        params![finished, zstd::encode_all(&e.0[..], LOG_ZSTD_LEVEL)?],
    )?;
    Ok(())
}

/// The report of the winter after season `finished`; empty when the save has none.
fn read_development(
    conn: &Connection,
    finished: i32,
) -> Result<BTreeMap<PlayerId, Growth>, SaveError> {
    let mut out = BTreeMap::new();
    if !has_development(conn)? {
        return Ok(out);
    }
    let stored: Option<Vec<u8>> = conn
        .query_row(
            "SELECT report FROM development WHERE season = ?1",
            [finished],
            |r| r.get(0),
        )
        .optional()?;
    let Some(stored) = stored else { return Ok(out) };
    let bytes = zstd::decode_all(&stored[..])?;
    let mut d = Dec::new(&bytes);
    for _ in 0..d.u32()? {
        let id = d.u32()?;
        let team = Some(d.u16()?).filter(|t| *t != crate::scout::PUBLIC);
        let share = d.u16()?;
        let mut changes = Vec::new();
        for _ in 0..d.u8()? {
            let code = d.u8()?;
            let attr = *Attr::ALL.get(code as usize).ok_or_else(|| {
                SaveError::Damaged(format!("a development report has attribute code {code}"))
            })?;
            changes.push((attr, d.u16()? as i16));
        }
        out.insert(
            id,
            Growth {
                team,
                share,
                changes,
            },
        );
    }
    d.done()?;
    Ok(out)
}

/// Before a commit changes anything: every sealed table is as the last commit sealed it. A
/// commit seals the tables as they stand, so one that did not look would bless a table
/// changed outside the program (review finding 11).
fn check_seals(tx: &rusqlite::Transaction) -> Result<(), SaveError> {
    // Every change of the league comes through here, and a waiting game allows none.
    if crate::live_game::waiting(tx)?.is_some() {
        return Err(SaveError::GameInProgress);
    }
    let season: i32 = tx.query_row("SELECT season FROM league_state WHERE id = 1", [], |r| r.get(0))?;
    let sealed: BTreeMap<String, Vec<u8>> = tx.prepare("SELECT part, digest FROM seal")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
    let finished: Vec<i32> = tx.prepare("SELECT DISTINCT season FROM schedule_info UNION SELECT DISTINCT season FROM day_commit ORDER BY 1")?.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?;
    let parts = SEALED_WHOLE.iter().chain(&SEALED_BY_SEASON).map(|p| (p.to_string(), season)).chain(finished.into_iter().filter(|s| *s < season).map(|s| (season_part(s), s)));
    let parts = parts.chain(has_development(tx)?.then(|| (DEVELOPMENT.to_string(), season)));
    let parts = parts.chain(has_table(tx, CHRONICLE)?.then(|| (CHRONICLE.to_string(), season)));
    let mut later = Vec::new();
    for part in LATER_LISTS {
        later.extend(has_table(tx, part)?.then(|| (part.to_string(), season)));
    }
    let parts = parts.chain(later);
    for (part, of) in parts {
        match sealed.get(&part) {
            Some(d) if d[..] == part_digest(tx, &part, of)?[..] => {}
            Some(_) => return Err(SaveError::Damaged(format!("{part} is not as the last commit sealed it; nothing was written (run verify)"))),
            None => return Err(SaveError::Damaged(format!("{part} has no seal; nothing was written (run verify)"))),
        }
    }
    Ok(())
}

/// Seal the tables as they stand in this transaction: `season` is the league's season.
fn seal(tx: &rusqlite::Transaction, season: i32) -> Result<(), SaveError> {
    let mut later = Vec::new();
    for part in &LATER_LISTS {
        later.extend(has_table(tx, part)?.then_some(part));
    }
    for part in SEALED_WHOLE.iter().chain(&SEALED_BY_SEASON).chain(later) {
        tx.execute("INSERT OR REPLACE INTO seal VALUES (?1, ?2)", params![part, &part_digest(tx, part, season)?[..]])?;
    }
    Ok(())
}

/// Read one lineup blob of a club and check that every player it names is one of `among`.
fn club_lineup(bytes: &[u8], club: usize, among: &[PlayerId], what: &str) -> Result<Lineup, SaveError> {
    let l = lineup_from(bytes)?;
    if let Some(id) = l
        .field
        .iter()
        .chain([&l.dh])
        .chain(&l.order)
        .chain(&l.vs_left)
        .chain(&l.rotation)
        .chain(l.roles.keys())
        .find(|id| !among.contains(id))
    {
        return Err(SaveError::Damaged(format!("club {club}'s {what} names player {id}, who is not one of its players at that level")));
    }
    let mut nine = l.field.to_vec();
    nine.push(l.dh);
    nine.sort_unstable();
    if nine.windows(2).any(|pair| pair[0] == pair[1]) || [l.order, l.vs_left].into_iter().any(|mut order| {
        order.sort_unstable();
        order != nine.as_slice()
    }) {
        return Err(SaveError::Damaged(format!("club {club}'s {what} must bat its eight fielders and DH once each")));
    }
    if l.rotation.is_empty() {
        return Err(SaveError::Damaged(format!("club {club}'s {what} has no starting pitcher")));
    }
    Ok(l)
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
        Self::create_with(path, league, None)
    }

    /// [`Save::create`], with the hundred years before Season 1.
    pub fn create_with(
        path: &Path,
        league: &League,
        history: Option<&History>,
    ) -> Result<Save, SaveError> {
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
        tx.execute(REAL_NUMBERS, [])?;
        tx.execute("INSERT INTO save_log (at, what) VALUES (datetime('now'), 'created')", [])?;
        for (k, v) in [("league_seed_low", (league.seeds.league_seed & 0xFFFF_FFFF) as i64), ("league_seed_high", (league.seeds.league_seed >> 32) as i64), ("clubs", league.teams.len() as i64), ("games", league.games_each as i64), ("fog", league.fog.on as i64)] {
            tx.execute("INSERT INTO league_config VALUES (?1, ?2)", params![k, v])?;
        }
        // The fog's other numbers, as the bits of each `f64`.
        for (k, v) in league.fog.numbers() {
            tx.execute("INSERT INTO league_config VALUES (?1, ?2)", params![k, v.to_bits() as i64])?;
        }
        tx.execute(
            "INSERT INTO league_config VALUES (?1, ?2)",
            params![CLUB_SPREAD, league.dev.club_spread.to_bits() as i64],
        )?;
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
        // Trades made before the save was made (the books and rosters above already show them).
        for (ord, t) in league.trades.iter().enumerate() {
            insert_trade(&tx, league.season, ord, t)?;
        }
        write_moves(&tx, league)?;
        write_ledger(&tx, league)?;
        write_offers(&tx, league)?;
        write_skippers(&tx, &league.skippers)?;
        // The first link of the chain: the players the league starts with.
        let (digest, chain) = people_digest(&[0; 32], league.season, league.next_player_id, &league.people);
        tx.execute("INSERT INTO day_commit VALUES (?1, 0, ?2, ?3)", params![league.season, &digest[..], &chain[..]])?;
        seal(&tx, league.season)?;
        if let Some(h) = history {
            write_chronicle(&tx, league, h)?;
        }
        tx.commit()?;
        Ok(Save {
            conn,
            chain,
            restore_fault: None,
        })
    }

    /// Give a history to a league that was made without one.
    pub fn add_history(&mut self, league: &League, history: &History) -> Result<(), SaveError> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        check_seals(&tx)?;
        if has_table(&tx, CHRONICLE)? {
            return Err(SaveError::HasHistory);
        }
        write_chronicle(&tx, league, history)?;
        tx.execute(
            "INSERT INTO save_log (at, what) VALUES (datetime('now'), 'history added')",
            [],
        )?;
        tx.commit()?;
        Ok(())
    }

    fn chronicle_part(&self, part: &str) -> Result<Option<Vec<u8>>, SaveError> {
        if !has_table(&self.conn, CHRONICLE)? {
            return Ok(None);
        }
        Ok(self
            .conn
            .query_row("SELECT body FROM chronicle WHERE part = ?1", [part], |r| {
                r.get(0)
            })
            .optional()?)
    }

    pub fn has_history(&self) -> Result<bool, SaveError> {
        has_table(&self.conn, CHRONICLE)
    }

    /// The hundred years before Season 1, with this league's players in it.
    pub fn history(&self) -> Result<Option<History>, SaveError> {
        let (Some(history), Some(cast)) = (
            self.chronicle_part("history")?,
            self.chronicle_part("cast")?,
        ) else {
            return Ok(None);
        };
        let cast = serde_json::from_slice(&zstd::decode_all(&cast[..])?)
            .map_err(|e| SaveError::Damaged(format!("the history's players: {e}")))?;
        let history = History::decode(&history).map_err(SaveError::History)?;
        Ok(Some(history.with(&cast).map_err(SaveError::History)?))
    }

    /// The history as it was made, for other leagues: the bytes [`History::decode`] reads.
    pub fn history_file(&self) -> Result<Option<Vec<u8>>, SaveError> {
        self.chronicle_part("history")
    }

    /// Open a save, check it, and rebuild the league at its last committed day (§9.6).
    pub fn open(path: &Path) -> Result<(Save, League), SaveError> {
        Self::load(path, false)
    }

    /// Pin a single committed view for a spectator, including later box-score reads.
    /// Drop the save to end the read transaction. Never change the file's journal mode.
    /// The current stat book comes from the logs; the finished seasons' books are read from the
    /// cache (or made again in memory) without writing.
    pub fn open_read_only(path: &Path) -> Result<(Save, League), SaveError> {
        Self::load(path, true)
    }

    /// The trades of a season, in order.
    pub fn trades(&self, season: i32) -> Result<Vec<crate::trade::TradeRecord>, SaveError> {
        read_trades(&self.conn, season)
    }

    /// The call-ups of a season, in order. A save keeps them since 2026-12-25.
    pub fn moves(&self, season: i32) -> Result<Vec<Move>, SaveError> {
        read_moves(&self.conn, season)
    }

    /// The signings, releases, renewals and draft picks of a season and of the winter before
    /// it, in order.
    pub fn ledger(&self, season: i32) -> Result<Vec<Entry>, SaveError> {
        read_ledger(&self.conn, season)
    }

    /// The playoff series of a season so far, in the order they were made.
    pub fn playoff_series(&self, season: i32) -> Result<Vec<PlayoffSeries>, SaveError> {
        let whole = |(ord, series, games): SeriesRow| {
            let damaged = || SaveError::Damaged(format!("the games of playoff series {ord}"));
            let games = games.ok_or_else(damaged)?;
            Ok(PlayoffSeries { games, ..series })
        };
        read_series(&self.conn, season)?
            .into_iter()
            .map(whole)
            .collect()
    }

    /// Decode one game on demand, keeping SQLite and compression private to this crate.
    pub fn box_score(&self, game_id: u32) -> Result<bb_stats::BoxScore, SaveError> {
        let bytes: Vec<u8> = self.conn.query_row("SELECT log FROM game_log WHERE season = ?1 AND game_id = ?2",
            params![game_season(game_id), game_id], |r| r.get(0))?;
        let log = zstd::decode_all(&bytes[..])?;
        bb_stats::box_score(&log).map_err(|e| SaveError::Damaged(format!("the log of game {game_id}: {e:?}")))
    }

    fn load(path: &Path, read_only: bool) -> Result<(Save, League), SaveError> {
        if !path.exists() {
            return Err(SaveError::Io(std::io::Error::new(std::io::ErrorKind::NotFound, "no such save file")));
        }
        let access = if read_only { OpenFlags::SQLITE_OPEN_READ_ONLY } else { OpenFlags::SQLITE_OPEN_READ_WRITE };
        let conn = Connection::open_with_flags(path, access | OpenFlags::SQLITE_OPEN_NO_MUTEX)?;
        if read_only {
            conn.execute_batch("BEGIN DEFERRED")?;
        }
        let app: i32 = conn
            .query_row("PRAGMA application_id", [], |r| r.get(0))
            .map_err(|e| match e.sqlite_error_code() {
                // Another program has it open. That says nothing about the file.
                Some(rusqlite::ErrorCode::DatabaseBusy) => e.into(),
                _ => SaveError::NotALeagueFile,
            })?;
        if app != APPLICATION_ID {
            return Err(SaveError::NotALeagueFile);
        }
        let version: i32 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if version > SCHEMA_VERSION {
            return Err(SaveError::NewerSchema { found: version, supported: SCHEMA_VERSION });
        }
        if version < 1 {
            return Err(SaveError::NeedsMigration { found: version });
        }
        if !read_only {
            Self::configure(&conn)?;
        }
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
        let mut pool_since = BTreeMap::new();
        {
            let mut q = conn.prepare("SELECT player_id, team_id, level, return_day FROM roster_slot ORDER BY team_id, ord")?;
            let rows = q.query_map([], |r| Ok((r.get::<_, PlayerId>(0)?, r.get::<_, Option<u32>>(1)?.map(|t| t as usize), r.get::<_, String>(2)?, r.get::<_, Option<u16>>(3)?)))?;
            for row in rows {
                let (id, team, level, back) = row?;
                if let Some(day) = back {
                    if team.is_some() { return_day.insert(id, day) } else { pool_since.insert(id, day) };
                }
                if !people.contains_key(&id) {
                    return Err(SaveError::Damaged(format!("a roster slot names player {id}, who is not one of the league's players")));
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
        // Each club's lineup at both levels, as stored: the orders are state (a club can set
        // them), so they are never made again from the rosters.
        let (mut lineups, mut farm_sides) = (Vec::with_capacity(n), Vec::with_capacity(n));
        {
            let mut q = conn.prepare("SELECT team_id, orders, farm_orders FROM team_orders ORDER BY team_id")?;
            for row in q.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, Vec<u8>>(1)?, r.get::<_, Vec<u8>>(2)?)))? {
                let (t, big, small) = row?;
                let c = lineups.len();
                if t != c as i64 || c >= n {
                    return Err(SaveError::Damaged(format!("the lineups are not one for each of the {n} clubs")));
                }
                let farm_players: Vec<PlayerId> = clubs[c].iter().copied().filter(|id| !active[c].contains(id)).collect();
                lineups.push(club_lineup(&big, c, &active[c], "lineup")?);
                farm_sides.push(club_lineup(&small, c, &farm_players, "farm lineup")?);
            }
        }
        if lineups.len() != n {
            return Err(SaveError::Damaged(format!("{} clubs, {} lineups", n, lineups.len())));
        }
        let schedule = read_schedule(&conn, season, n as u16, false)?;
        let farm = Farm { schedule: read_schedule(&conn, season, n as u16, true)?, lineups: farm_sides, turn: vec![0; n], games: Vec::new(), records: vec![ClubRecord::default(); n], stats: Stats::default() };
        let (books, gms) = read_books(&conn, n)?;
        let mut exposure = BTreeMap::new();
        {
            let mut q = conn.prepare("SELECT player_id, farm, big FROM exposure ORDER BY player_id")?;
            for row in q.query_map([], |r| Ok((r.get::<_, PlayerId>(0)?, crate::scout::Exposure { farm: r.get(1)?, big: r.get(2)? })))? {
                let (id, e) = row?;
                exposure.insert(id, e);
            }
        }
        let fog_number = |key: &str| conn.query_row("SELECT value FROM league_config WHERE key = ?1", params![key], |r| r.get::<_, i64>(0)).ok().map(|bits| f64::from_bits(bits as u64));
        let fog = crate::scout::FogConfig::from_numbers(config("fog")? != 0, &fog_number);
        let mut offices = BTreeMap::new();
        // Older saves have no managers stored either: they are drawn from the league's seed.
        let mut managers = crate::gm::managers(seeds.stream(), n as u16);
        for club in 0..n as TeamId {
            let sql = "SELECT value FROM league_config WHERE key = ?1";
            let chosen: Option<u8> = conn
                .query_row(sql, [format!("manager_{club}")], |r| r.get(0))
                .optional()?;
            if let Some(style) = chosen {
                managers[club as usize] = *Style::ALL
                    .get(usize::from(style))
                    .ok_or_else(|| SaveError::Damaged(format!("manager {style}")))?;
            }
            let key = format!("office_{club}");
            let flags: Option<u32> = conn.query_row("SELECT value FROM league_config WHERE key = ?1", [&key], |r| r.get(0)).optional()?;
            if let Some(flags) = flags {
                let mut priority = Vec::new();
                if config(&format!("{key}_season"))? == i64::from(season) {
                    for i in 0..(flags >> 2).min(15) {
                        priority.push(config(&format!("{key}_{i}"))? as PlayerId);
                    }
                }
                offices.insert(
                    club,
                    crate::offseason::Office {
                        priority,
                        manual_trades: flags & 1 != 0,
                        auto_draft: flags & 2 != 0,
                        auto_moves: own_switch(&conn, &format!("{key}_moves"))?,
                        no_offers: own_switch(&conn, &format!("{key}_no_offers"))?,
                        auto_contracts: own_switch(&conn, &format!("{key}_contracts"))?,
                        auto_signings: own_switch(&conn, &format!("{key}_signings"))?,
                        auto_cuts: own_switch(&conn, &format!("{key}_cuts"))?,
                        ..Default::default()
                    },
                );
            }
            if let Some(winter) = read_winter(&conn, club, season)? {
                offices.entry(club).or_default().winter = winter;
            }
        }
        let skippers = read_skippers(&conn, n)?;
        for m in skippers.iter().flat_map(|all| &all.men) {
            if let Some(style) = m.club.and_then(|c| managers.get_mut(c as usize)) {
                *style = m.style;
            }
        }
        let mut league = League {
            skippers: Skippers::default(),
            offices,
            fog,
            exposure,
            books,
            money: crate::money::MoneyConfig::default(),
            debuts: Vec::new(),
            gm_cfg: crate::gm::GmConfig::default(),
            trade_cfg: crate::trade::TradeConfig::default(),
            trades: read_trades(&conn, season)?,
            day_trades: Vec::new(),
            moves: read_moves(&conn, season)?,
            ledger: read_ledger(&conn, season)?,
            offers: read_offers(&conn, season)?,
            my_club: read_my_club(&conn)?,
            gms,
            managers,
            days_off: true,
            dev: crate::develop::DevConfig {
                club_spread: fog_number(CLUB_SPREAD).unwrap_or(0.0),
                ..Default::default()
            },
            farm,
            return_day,
            pool_since,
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
            book: Default::default(),
            playoffs: None,
            day_logs: Vec::new(),
            next_player_id,
            games_each: config("games")? as u16,
            history: Vec::new(),
            career: BTreeMap::new(),
            development: read_development(&conn, season - 1)?,
            awards: Vec::new(),
            hall: Vec::new(),
            alumni: BTreeMap::new(),
            honor_cfg: crate::honors::HonorConfig::default(),
            arms: BTreeMap::new(),
        };
        read_honors(&conn, &mut league)?;
        for row in conn.prepare("SELECT summary FROM season_history ORDER BY season")?.query_map([], |r| r.get::<_, Vec<u8>>(0))? {
            let bytes = row?;
            let mut d = Dec::new(&bytes);
            league.history.push(SeasonSummary::decode(&mut d)?);
            d.done()?;
        }
        league.skippers = skippers.unwrap_or_else(|| {
            Skippers::so_far(seeds.stream(), &league.managers, season, &league.history)
        });
        // Derived state for the current season (D9): check the results and load from the
        // checksummed cache tables when every cache check passes; otherwise decompress and
        // replay the season's logs in parallel.
        let mut current_cache_clean = false;
        let mut rebuilt_derived: Option<Vec<(u32, Vec<u8>)>> = None;
        {
            let mut results: Vec<GameRecord> = Vec::new();
            {
                let mut q = conn.prepare(
                    "SELECT game_id, day, home, away, runs_away, runs_home, innings, starter_away, starter_home, playoff, digest, log_bytes \
                     FROM game_result WHERE season = ?1 ORDER BY game_id",
                )?;
                let rows = q.query_map(params![season], |r| {
                    Ok((
                        GameRecord {
                            weather: None,
                            game_id: r.get(0)?,
                            day: r.get(1)?,
                            home: r.get(2)?,
                            away: r.get(3)?,
                            runs: [r.get(4)?, r.get(5)?],
                            innings: r.get(6)?,
                            starters: [r.get(7)?, r.get(8)?],
                            playoff: r.get(9)?,
                            digest: [0; 32],
                            log_bytes: r.get(11)?,
                        },
                        r.get::<_, Vec<u8>>(10)?,
                    ))
                })?;
                for row in rows {
                    let (mut g, digest) = row?;
                    g.digest = digest32(digest)?;
                    if g.home as usize >= n || g.away as usize >= n || g.home == g.away {
                        return Err(SaveError::Damaged(format!(
                            "game {} names a club that is not in the league",
                            g.game_id
                        )));
                    }
                    if g.runs[0] == g.runs[1] {
                        return Err(SaveError::Damaged(format!(
                            "game {} has no winner",
                            g.game_id
                        )));
                    }
                    results.push(g);
                }
            }
            // Every result of the season must have its log row (checked via the covering primary
            // key index without reading the compressed blobs).
            if let Some(missing) = conn
                .query_row(
                    "SELECT r.game_id FROM game_result r \
                     LEFT JOIN game_log l ON l.season = r.season AND l.game_id = r.game_id \
                     WHERE r.season = ?1 AND l.game_id IS NULL ORDER BY r.game_id LIMIT 1",
                    params![season],
                    |r| r.get::<_, u32>(0),
                )
                .optional()?
            {
                return Err(SaveError::Damaged(format!("game {missing} has no log")));
            }
            if !results.is_empty() {
                let cached = if version >= 2 {
                    crate::statstore::load_current_checked(&conn, season, &results)?
                } else {
                    None
                };
                if let Some((books, derived)) = cached {
                    league.apply_cached_season(
                        books,
                        results.into_iter().zip(derived).collect(),
                    );
                    current_cache_clean = true;
                } else {
                    // Cache miss, stale scorer, or v1 save: replay from logs in parallel chunks.
                    const CHUNK: usize = 128;
                    let mut q = conn.prepare(
                        "SELECT game_id, log FROM game_log WHERE season = ?1 ORDER BY game_id",
                    )?;
                    let mut log_rows = q.query_map(params![season], |r| {
                        Ok((r.get::<_, u32>(0)?, r.get::<_, Vec<u8>>(1)?))
                    })?;
                    let mut derived_out = (!read_only).then(|| Vec::with_capacity(results.len()));
                    let mut chunk: Vec<(GameRecord, Vec<u8>)> = Vec::with_capacity(CHUNK);
                    let mut idx = 0usize;
                    while idx < results.len() {
                        chunk.clear();
                        for g in &results[idx..(idx + CHUNK).min(results.len())] {
                            let (log_id, stored) = log_rows
                                .next()
                                .transpose()?
                                .filter(|(id, _)| *id == g.game_id)
                                .ok_or_else(|| {
                                    SaveError::Damaged(format!("game {} has no log", g.game_id))
                                })?;
                            let _ = log_id;
                            chunk.push((*g, stored));
                        }
                        idx += chunk.len();
                        let threads = if chunk.len() >= 8 { all_threads() } else { 1 };
                        let people = &league.people;
                        let parsed: Vec<Result<ExtractedGame, SaveError>> =
                            par_map(&chunk, threads, |(g, stored)| {
                                let log = zstd::decode_all(&stored[..]).map_err(|e| {
                                    SaveError::Damaged(format!(
                                        "the log of game {} does not unpack ({e})",
                                        g.game_id
                                    ))
                                })?;
                                extract_game(*g, &log, |id| {
                                    people.get(&id).map_or(0.0, |p| p.attrs.get(Attr::ArmSpeed))
                                })
                                .map_err(|e| {
                                    SaveError::Damaged(format!(
                                        "the log of game {}: {e:?}",
                                        g.game_id
                                    ))
                                })
                            });
                        for ex in parsed {
                            let ex = ex?;
                            let gid = ex.record.game_id;
                            let (home, away) = (ex.record.home as usize, ex.record.away as usize);
                            if let Some(out) = derived_out.as_mut() {
                                out.push((gid, ex.derived.encode()));
                            }
                            league.merge_extracted(ex);
                            let turn = if is_farm(gid) {
                                &mut league.farm.turn
                            } else {
                                &mut league.turn
                            };
                            turn[home] += 1;
                            turn[away] += 1;
                        }
                    }
                    rebuilt_derived = derived_out;
                }
            }
        }
        league.day = day;
        let series = read_series(&conn, season)?.into_iter().map(|(ord, s, games)| Ok(PlayoffSeries { games: games.ok_or_else(|| SaveError::Damaged(format!("the game list of playoff series {ord} cannot be read")))?, ..s })).collect::<Result<Vec<PlayoffSeries>, SaveError>>()?;
        if stage > 0 {
            league.playoffs = Some(Playoffs { field: league.playoff_field(), series, round_start: round_start as usize, stage, champion });
        }
        let chain = match conn.query_row("SELECT chain FROM day_commit ORDER BY season DESC, day DESC LIMIT 1", [], |r| r.get::<_, Vec<u8>>(0)).optional()? {
            Some(c) => digest32(c)?,
            None => [0; 32],
        };
        let mut save = Save {
            conn,
            chain,
            restore_fault: None,
        };
        if read_only {
            crate::statstore::attach_read_only(&save.conn, &mut league)?;
            if version == 1 {
                rescore_career_pitching(None, &mut league)?;
            }
        } else if version == 1 {
            // §9.9. The old order already means both. Rebuild the books and career
            // records together so a failed rescore leaves the save at version 1.
            // Keep the original (including any WAL pages) before allowing v2 writes.
            let mut backup = path.with_extension("pre-v2.bbl");
            let mut n = 1;
            while backup.exists() {
                backup = path.with_extension(format!("pre-v2-{n}.bbl"));
                n += 1;
            }
            save.copy_to(&backup)?;
            let tx = save.conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
            let report = Self::verify_history(&tx, save.chain)?;
            if !report.faults.is_empty() {
                return Err(SaveError::Damaged(report.faults.join(", ")));
            }
            crate::statstore::attach(&tx, &mut league, false, rebuilt_derived.as_deref())?;
            rescore_career_pitching(Some(&tx), &mut league)?;
            seal(&tx, season)?;
            tx.pragma_update(None, "user_version", 2)?;
            tx.execute("UPDATE meta SET value = '2' WHERE key = 'schema_version'", [])?;
            tx.execute("INSERT INTO schema_migrations VALUES (2, datetime('now'))", [])?;
            tx.commit()?;
        } else {
            let tx = save.conn.transaction()?;
            crate::statstore::attach(
                &tx,
                &mut league,
                current_cache_clean,
                rebuilt_derived.as_deref(),
            )?;
            tx.commit()?;
        }
        if !read_only {
            save.keep_missed_point(&league);
        }
        Ok((save, league))
    }

    /// Play the league's next day and commit it: all of the day or none of it (§9.5).
    /// `false`: the season and the playoffs are over; nothing was written.
    ///
    /// The day is played and written on a copy of the league; `league` becomes the copy only
    /// after the commit. An error leaves the file and `league` as they were, so the same call
    /// can be made again and gives the same day.
    pub fn advance_day(&mut self, league: &mut League, threads: usize) -> Result<bool, SaveError> {
        // Say so before the day's games are played, not after.
        if self.live_game()?.is_some() {
            return Err(SaveError::GameInProgress);
        }
        self.advance(league, None, |next| next.advance_day(threads))
    }

    /// Finish the day of the game that waits ([`Save::live_game`]): `play` plays that game again
    /// with its manager's `orders`, which are kept with the result, the day's other games are played, and all of it is committed
    /// as in [`Save::advance_day`]. An error leaves the game waiting. `false`: no game waits.
    pub fn advance_managed_day(
        &mut self,
        league: &mut League,
        threads: usize,
        orders: String,
        play: &(dyn Fn(&mut bb_game::game::Game) -> bool + Sync),
    ) -> Result<bool, SaveError> {
        let Some(live) = self.live_game()? else {
            return Ok(false);
        };
        let managed = crate::season::Managed {
            game_id: live.game_id,
            play,
        };
        self.advance(league, Some((&live, &orders)), |next| {
            next.advance_managed_day(threads, managed)
        })
    }

    fn advance(
        &mut self,
        league: &mut League,
        live: Option<(&LiveGame, &str)>,
        day: impl FnOnce(&mut League) -> Result<bool, DayError>,
    ) -> Result<bool, SaveError> {
        self.restore_fault = None;
        self.keep_restore_point(league);
        // Not with a game waiting: the men in it keep the numbers it began with.
        self.give_real_numbers(league)?;
        let mut next = league.clone();
        next.my_club = self.my_club()?;
        if !day(&mut next).map_err(SaveError::Day)? {
            return Ok(false);
        }
        self.commit_day(&mut next, league, live)?;
        *league = next;
        self.keep_restore_point(league);
        Ok(true)
    }

    /// Write the day the league has just played: its big-league games since `before`, the
    /// league before that day, then its farm games (id order).
    /// `live` is the game among them that a person managed.
    fn commit_day(
        &mut self,
        league: &mut League,
        before: &League,
        live: Option<(&LiveGame, &str)>,
    ) -> Result<(), SaveError> {
        let first = (before.games.len(), before.farm.games.len());
        let logs = std::mem::take(&mut league.day_logs);
        let games: Vec<GameRecord> = league.games[first.0..].iter().chain(&league.farm.games[first.1..]).copied().collect();
        let games = &games[..];
        let (digest, chain) = day_digest(
            &self.chain,
            league.season,
            league.day,
            games,
            league.playoffs.as_ref(),
            &league.moves,
            &league.ledger,
        );
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if let Some((live, _)) = live {
            if crate::live_game::waiting(&tx)?.as_ref() != Some(live) {
                return Err(SaveError::GameMoved);
            }
            crate::live_game::clear(&tx)?;
        }
        check_seals(&tx)?;
        for g in games {
            let log = &logs.iter().find(|(id, _)| *id == g.game_id).ok_or_else(|| SaveError::Damaged(format!("game {} has no log to save", g.game_id)))?.1;
            tx.execute(
                "INSERT INTO game_result VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
                params![league.season, g.game_id, g.day, g.home, g.away, g.runs[0], g.runs[1], g.innings, g.starters[0], g.starters[1], g.playoff, &g.digest[..], g.log_bytes],
            )?;
            tx.execute("INSERT INTO game_log VALUES (?1, ?2, ?3)", params![league.season, g.game_id, zstd::encode_all(&log[..], LOG_ZSTD_LEVEL)?])?;
        }
        if let Some((live, orders)) = live {
            crate::live_game::file_orders(&tx, live, orders)?;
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
        let traded: std::collections::BTreeSet<TeamId> = league
            .day_trades
            .iter()
            .filter(|_| league.season_over())
            .flat_map(|t| [t.offer.a, t.offer.b])
            .collect();
        write_trades(&tx, league)?;
        write_moves(&tx, league)?;
        write_ledger(&tx, league)?;
        write_offers(&tx, league)?;
        // The trades after the last playoff game: its two sides are kept to build it again.
        for club in traded {
            Self::keep_played(&tx, before, league.day, club)?;
        }
        // On one day of the season the general managers pick their modes again (§7.3 item 1).
        for (t, gm) in league.gms.iter().enumerate() {
            tx.execute(
                "UPDATE gm_state SET mode = ?2 WHERE team_id = ?1 AND mode <> ?2",
                params![t as i64, gm.mode as u8],
            )?;
        }
        // The rookies who made their debut today (league-spec §6.3 item 2).
        for id in std::mem::take(&mut league.debuts) {
            let c = league.books.contracts[&id];
            tx.execute("UPDATE contract SET first_season = ?2, years = ?3, clock_start_season = ?4 WHERE player_id = ?1", params![id, c.first, c.years, c.clock_start])?;
        }
        let p = league.playoffs.as_ref();
        tx.execute("UPDATE league_state SET day = ?1, playoff_stage = ?2, playoff_round_start = ?3, champion = ?4 WHERE id = 1", params![league.day, p.map_or(0, |p| p.stage), p.map_or(0, |p| p.round_start as i64), p.and_then(|p| p.champion)])?;
        tx.execute("INSERT INTO day_commit VALUES (?1, ?2, ?3, ?4)", params![league.season, league.day, &digest[..], &chain[..]])?;
        crate::statstore::write_dirty(&tx, league)?;
        // The clubs' managers ran this day ([`Save::restore_played`]).
        tx.execute("INSERT OR REPLACE INTO meta VALUES ('managed', '1')", [])?;
        // The computer clubs rested regulars, and the owner's club did not ([`crate::rest`]).
        let owner = league.my_club.map_or("-".into(), |c| c.to_string());
        tx.execute(
            "INSERT OR REPLACE INTO meta VALUES ('days_off', ?1)",
            [format!("{} {} {owner}", league.season, league.day)],
        )?;
        crate::statstore::write_derived_day(&tx, league, games, &logs)?;
        seal(&tx, league.season)?;
        tx.commit()?;
        self.chain = chain;
        Ok(())
    }

    /// Run the offseason of a finished season and commit it: all of it or none (§9.5; the
    /// six steps are one commit until they are separate phases). The finished season's
    /// summary goes to `season_history`; its results and logs stay. A player who left keeps
    /// his rows (old results name him) and is marked with the season he left after. An error
    /// leaves the file and `league` as they were.
    pub fn offseason(&mut self, league: &mut League, cfg: &OffConfig) -> Result<OffseasonReport, SaveError> {
        self.restore_fault = None;
        self.keep_restore_point(league);
        self.give_real_numbers(league)?;
        let mut next = league.clone();
        let rep = self.commit_offseason(&mut next, cfg)?;
        *league = next;
        self.keep_restore_point(league);
        Ok(rep)
    }

    fn commit_offseason(&mut self, league: &mut League, cfg: &OffConfig) -> Result<OffseasonReport, SaveError> {
        let finished = league.season;
        let rep = league.offseason(cfg).map_err(SaveError::Offseason)?;
        let (digest, chain) = people_digest(&self.chain, league.season, league.next_player_id, &league.people);
        let tx = self.conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        check_seals(&tx)?;
        let mut e = Enc::new();
        league.history.last().expect("the offseason kept the season").encode(&mut e);
        tx.execute("INSERT INTO season_history VALUES (?1, ?2)", params![finished, e.0])?;
        for id in rep.retired_unsigned.iter().chain(rep.retired_old.iter().map(|x| &x.1)) {
            tx.execute("UPDATE player SET left_season = ?1 WHERE id = ?2", params![finished, id])?;
        }
        let new: std::collections::BTreeSet<PlayerId> = rep.drafted.iter().chain(&rep.undrafted).map(|x| x.1).collect();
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
        write_ledger(&tx, league)?;
        write_skippers(&tx, &league.skippers)?;
        write_schedule(&tx, &league.schedule, false)?;
        write_schedule(&tx, &league.farm.schedule, true)?;
        tx.execute("DELETE FROM league_config WHERE key GLOB 'winter_*'", [])?;
        write_honors(&tx, league, finished)?;
        write_development(&tx, league, finished)?;
        tx.execute(
            "INSERT OR REPLACE INTO seal VALUES (?1, ?2)",
            params![DEVELOPMENT, &part_digest(&tx, DEVELOPMENT, finished)?[..]],
        )?;
        tx.execute("UPDATE league_state SET season = ?1, day = 0, playoff_stage = 0, playoff_round_start = 0, champion = NULL, next_player_id = ?2 WHERE id = 1", params![league.season, league.next_player_id])?;
        tx.execute("INSERT INTO day_commit VALUES (?1, 0, ?2, ?3)", params![league.season, &digest[..], &chain[..]])?;
        tx.execute("INSERT INTO save_log (at, what) VALUES (datetime('now'), ?1)", params![format!("offseason after season {finished}")])?;
        // The finished season's schedule, playoff series and trades are sealed for good.
        tx.execute("INSERT INTO seal VALUES (?1, ?2)", params![season_part(finished), &part_digest(&tx, &season_part(finished), finished)?[..]])?;
        crate::statstore::clear_derived_before(&tx, league.season)?;
        seal(&tx, league.season)?;
        tx.commit()?;
        self.chain = chain;
        Ok(rep)
    }

    /// The report of the winter after season `finished` (league-spec §5.2 item 3); empty when
    /// the save has none.
    pub fn development(&self, finished: i32) -> Result<BTreeMap<PlayerId, Growth>, SaveError> {
        read_development(&self.conn, finished)
    }

    /// Set how well every club's scouts see (`fog`) and what one club's front office does.
    /// Preferences are optional keys in the sealed configuration. A new season ignores the
    /// previous class without affecting either switch.
    pub fn set_office(&mut self, l: &mut League, club: TeamId, plan: crate::offseason::Office, fog: crate::scout::FogConfig) -> Result<(), SaveError> {
        if club as usize >= l.clubs.len() || plan.priority.len() > 15 {
            return Err(SaveError::Damaged("Invalid draft board or club".into()));
        }
        // The winter so far followed from these orders ([`League::winter`]).
        let winter = l
            .offices
            .get(&club)
            .map(|o| o.winter.clone())
            .unwrap_or_default();
        if winter.begun() || plan.winter != winter {
            return Err(SaveError::Damaged("The winter has begun".into()));
        }
        let tx = self.conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        check_seals(&tx)?;
        let key = format!("office_{club}");
        let flags = plan.manual_trades as u32 | (plan.auto_draft as u32) << 1 | (plan.priority.len() as u32) << 2;
        let sql = "INSERT INTO league_config VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value";
        tx.execute(sql, params![key, flags])?;
        tx.execute(sql, params![format!("{key}_season"), l.season])?;
        for (i, id) in plan.priority.iter().enumerate() {
            tx.execute(sql, params![format!("{key}_{i}"), id])?;
        }
        tx.execute(sql, params![format!("{key}_moves"), plan.auto_moves])?;
        tx.execute(sql, params![format!("{key}_no_offers"), plan.no_offers])?;
        for (job, on) in [
            ("contracts", plan.auto_contracts),
            ("signings", plan.auto_signings),
            ("cuts", plan.auto_cuts),
        ] {
            tx.execute(sql, params![format!("{key}_{job}"), on])?;
        }
        tx.execute(sql, params!["fog", fog.on])?;
        for (key, value) in fog.numbers() {
            tx.execute(sql, params![key, value.to_bits() as i64])?;
        }
        seal(&tx, l.season)?;
        tx.commit()?;
        l.offices.insert(club, plan);
        l.fog = fog;
        Ok(())
    }

    /// Give one club the manager that its owner wants and commit it. Its manager stays when he is
    /// already of the style asked for.
    pub fn hire_manager(
        &mut self,
        l: &mut League,
        club: TeamId,
        wanted: Wanted,
    ) -> Result<(), SaveError> {
        let Some(&old) = l.managers.get(club as usize) else {
            return Err(SaveError::Damaged("Invalid club".into()));
        };
        if wanted == Wanted::Style(old) {
            return Ok(());
        }
        let mut next = l.clone();
        if !next.hire_manager(club, wanted) {
            return Err(SaveError::Damaged("That manager is not free".into()));
        }
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        check_seals(&tx)?;
        // The style that played the last day stays, to build that day's game again
        // ([`Save::restore_played`]). A second change on the same day keeps the first.
        let day = format!("{} {} ", l.season, l.day);
        tx.execute(
            "INSERT INTO meta VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value
             WHERE substr(value, 1, length(?3)) <> ?3",
            params![
                format!("played_by_{club}"),
                format!("{day}{}", old as u8),
                day
            ],
        )?;
        write_skippers(&tx, &next.skippers)?;
        seal(&tx, l.season)?;
        tx.commit()?;
        *l = next;
        Ok(())
    }

    /// Keep one club's own choices of the coming winter ([`WinterPlan`]), if the rules allow
    /// all of them and none of the earlier ones changed. Returns the choices that the rules do
    /// not allow; with any of those nothing is written.
    pub fn set_winter(
        &mut self,
        l: &mut League,
        club: TeamId,
        plan: WinterPlan,
        cfg: &OffConfig,
    ) -> Result<Vec<PlayerId>, SaveError> {
        let mut office = l.offices.get(&club).cloned().unwrap_or_default();
        let old = std::mem::replace(&mut office.winter, plan);
        let plan = &office.winter;
        // The rounds of offers that he makes himself. The jobs of his assistant have no choices.
        let rounds = if office.auto_signings {
            0
        } else {
            l.money.fa_rounds as usize
        };
        if club as usize >= l.clubs.len()
            || plan.keep.is_some() == office.auto_contracts
            || plan.assistant_kept != office.auto_contracts
            || old.begun() && old.keep != plan.keep
            || !plan.offers.starts_with(&old.offers)
            || plan.offers.len() > rounds
            || old.cuts.is_some()
            || plan.cuts.is_some() && (plan.offers.len() < rounds || office.auto_cuts)
        {
            return Err(SaveError::Damaged("Invalid winter choices".into()));
        }
        let mut next = l.clone();
        next.offices.insert(club, office);
        let (_, rep) = next.winter(club, cfg).map_err(SaveError::Offseason)?;
        let refused = rep.refused.iter().filter(|(t, _)| *t == club);
        let refused: Vec<PlayerId> = refused.map(|(_, id)| *id).collect();
        if !refused.is_empty() {
            return Ok(refused);
        }
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        check_seals(&tx)?;
        write_winter(&tx, club, l.season, &next.offices[&club].winter)?;
        seal(&tx, l.season)?;
        tx.commit()?;
        *l = next;
        Ok(refused)
    }

    /// Sign a free agent during the season and cut a player in his place, and commit it
    /// ([`League::sign_free_agent`]). A refused signing writes nothing. An error leaves the
    /// file and `league` as they were.
    pub fn sign_free_agent(
        &mut self,
        league: &mut League,
        club: TeamId,
        id: PlayerId,
        cut: PlayerId,
    ) -> Result<Result<Signing, SignError>, SaveError> {
        let mut next = league.clone();
        let signing = match next.sign_free_agent(club, id, cut) {
            Ok(signing) => signing,
            Err(e) => return Ok(Err(e)),
        };
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        check_seals(&tx)?;
        Self::keep_played(&tx, league, league.day, club)?;
        write_ledger(&tx, &next)?;
        let what = format!(
            "season {} day {}: club {club} signed free agent {id} and cut player {cut}",
            next.season, next.day
        );
        tx.execute(
            "INSERT INTO save_log (at, what) VALUES (datetime('now'), ?1)",
            params![what],
        )?;
        seal(&tx, next.season)?;
        tx.commit()?;
        *league = next;
        Ok(Ok(signing))
    }

    /// Swap batting slots, field positions (including DH), two pitchers,
    /// or a starter with a reserve. Only a swap within the nine depends on the opposing hand.
    pub fn edit_lineup(&mut self, l: &mut League, club: TeamId, a: PlayerId, b: PlayerId, field: bool, hand: bb_observe::Hand) -> Result<bool, SaveError> {
        let t = club as usize;
        if l.season_over() || a == b || !l.active.get(t).is_some_and(|ids| ids.contains(&a) && ids.contains(&b)) {
            return Ok(false);
        }
        let mut line = l.lineups[t].clone();
        let swap = |id: &mut PlayerId| {
            if *id == a { *id = b; } else if *id == b { *id = a; }
        };
        let pitcher = |id| l.people[&id].player.role.is_pitcher();
        let both = line.order.contains(&a) && line.order.contains(&b);
        if pitcher(a) && pitcher(b) && !field {
            line.swap_pitchers(a, b);
        } else if !pitcher(a) && !pitcher(b) && (!field || both) {
            // A reserve inherits the departed hitter's place in each order.
            // A swap within the nine changes only the selected batting order.
            if !field {
                if !both || hand == bb_observe::Hand::Right { line.order.iter_mut().for_each(swap); }
                if !both || hand == bb_observe::Hand::Left { line.vs_left.iter_mut().for_each(swap); }
            }
            if field || !both {
                line.field.iter_mut().for_each(swap);
                swap(&mut line.dh);
            }
        }
        self.commit_lineup(l, club, line)
    }

    /// Set the whole standing lineup in one write: the fielders at positions 2-9, the designated
    /// hitter, and the batting order against each throwing hand. The rotation and the uniform
    /// numbers stay as they are. `Ok(false)`: not nine different active hitters who are the
    /// same in every list, or nothing changed. A refused lineup writes nothing.
    pub fn set_lineup(
        &mut self,
        l: &mut League,
        club: TeamId,
        field: [PlayerId; 8],
        dh: PlayerId,
        order: [PlayerId; 9],
        vs_left: [PlayerId; 9],
    ) -> Result<bool, SaveError> {
        let Some(active) = l.active.get(club as usize).filter(|_| !l.season_over()) else {
            return Ok(false);
        };
        let nine: BTreeSet<PlayerId> = field.iter().copied().chain([dh]).collect();
        let hitter = |id: &PlayerId| active.contains(id) && !l.people[id].player.role.is_pitcher();
        if nine.len() != 9
            || !nine.iter().all(hitter)
            || [order, vs_left]
                .iter()
                .any(|ids| ids.iter().copied().collect::<BTreeSet<_>>() != nine)
        {
            return Ok(false);
        }
        let line = crate::lineup::Lineup {
            field,
            dh,
            order,
            vs_left,
            ..l.lineups[club as usize].clone()
        };
        self.commit_lineup(l, club, line)
    }

    /// Set the rotation, in order, and the role of every other pitcher on the active roster, in
    /// one write. `Ok(false)`: the two do not hold each active pitcher once, there is not
    /// exactly one closer, or nothing changed. A refused staff writes nothing.
    pub fn set_pitching(
        &mut self,
        l: &mut League,
        club: TeamId,
        rotation: [PlayerId; crate::lineup::ROTATION],
        roles: BTreeMap<PlayerId, PenRole>,
    ) -> Result<bool, SaveError> {
        let Some(active) = l.active.get(club as usize).filter(|_| !l.season_over()) else {
            return Ok(false);
        };
        let pitches = |id: &&PlayerId| l.people[id].player.role.is_pitcher();
        let staff: BTreeSet<PlayerId> = active.iter().filter(pitches).copied().collect();
        let named = rotation.iter().chain(roles.keys()).copied();
        let closers = roles.values().filter(|r| **r == PenRole::Closer).count();
        if rotation.len() + roles.len() != staff.len()
            || named.collect::<BTreeSet<_>>() != staff
            || closers != 1
            || roles.values().any(|r| !SET_ROLES.contains(r))
        {
            return Ok(false);
        }
        let line = Lineup {
            rotation: rotation.to_vec(),
            roles,
            ..l.lineups[club as usize].clone()
        };
        self.commit_lineup(l, club, line)
    }

    /// Give a club its automatic orders again ([`League::automatic_orders`]) and commit them.
    /// `Ok(false)`: the season is over, or nothing changed.
    pub fn set_automatic(&mut self, l: &mut League, club: TeamId) -> Result<bool, SaveError> {
        let mut next = l.clone();
        if l.season_over() || !next.automatic_orders(club) {
            return Ok(false);
        }
        self.commit_lineup(l, club, next.lineups.swap_remove(club as usize))
    }

    /// Before a club's orders or active roster change: keep the ones it has, unless they are
    /// kept already since the last day played. [`Save::restore_played`] needs the ones that
    /// played to build that day's game again. Like `my_club` this only serves the viewer, so it
    /// is outside the seals.
    fn keep_played(
        tx: &rusqlite::Transaction,
        l: &League,
        day: u16,
        club: TeamId,
    ) -> Result<(), SaveError> {
        let key = format!("played_{club}");
        let mut e = Enc::new();
        e.i32(l.season);
        e.u16(day);
        let kept: Option<Vec<u8>> = tx
            .query_row("SELECT value FROM meta WHERE key = ?1", [&key], |r| {
                r.get(0)
            })
            .optional()?;
        if kept.is_some_and(|kept| kept.starts_with(&e.0)) {
            return Ok(());
        }
        let active = &l.active[club as usize];
        e.u32(active.len() as u32);
        active.iter().for_each(|id| e.u32(*id));
        e.bytes(&lineup_bytes(&l.lineups[club as usize]));
        tx.execute(
            "INSERT OR REPLACE INTO meta VALUES (?1, ?2)",
            params![key, e.0],
        )?;
        Ok(())
    }

    /// Put back, in `l` only, the orders, active rosters and managers that played the last day,
    /// for the clubs that have changed them since, and the club that was the owner's. [`League::replay_today`] then builds the same
    /// game.
    pub fn restore_played(&self, l: &mut League) -> Result<(), SaveError> {
        let managed = "SELECT EXISTS (SELECT 1 FROM meta WHERE key = 'managed')";
        if !self.conn.query_row(managed, [], |r| r.get::<_, bool>(0))? {
            // The last day is from before the clubs had managers.
            l.managers.clear();
        }
        let days_off = "SELECT value FROM meta WHERE key = 'days_off'";
        let days_off: Option<String> =
            self.conn.query_row(days_off, [], |r| r.get(0)).optional()?;
        let owner = days_off
            .as_deref()
            .and_then(|v| v.strip_prefix(&format!("{} {} ", l.season, l.day)));
        match owner {
            Some(owner) => l.my_club = owner.parse().ok(),
            // The last day is from before the clubs gave days off.
            None => l.days_off = false,
        }
        for c in 0..l.clubs.len() {
            let by: Option<String> = self
                .conn
                .query_row(
                    "SELECT value FROM meta WHERE key = ?1",
                    [format!("played_by_{c}")],
                    |r| r.get(0),
                )
                .optional()?;
            let style = by.as_deref().and_then(|by| {
                let style = by.strip_prefix(&format!("{} {} ", l.season, l.day))?;
                Style::ALL.get(style.parse::<usize>().ok()?)
            });
            if let (Some(style), Some(manager)) = (style, l.managers.get_mut(c)) {
                *manager = *style;
            }
            let kept: Option<Vec<u8>> = self
                .conn
                .query_row(
                    "SELECT value FROM meta WHERE key = ?1",
                    [format!("played_{c}")],
                    |r| r.get(0),
                )
                .optional()?;
            let Some(kept) = kept else { continue };
            let mut d = Dec::new(&kept);
            if (d.i32()?, d.u16()?) != (l.season, l.day) {
                continue;
            }
            let active = (0..d.u32()?)
                .map(|_| d.u32())
                .collect::<Result<Vec<_>, _>>()?;
            // The season, the day and the count come before the ids.
            let line = club_lineup(&kept[10 + 4 * active.len()..], c, &active, "last lineup")?;
            l.active[c] = active;
            l.lineups[c] = line;
        }
        Ok(())
    }

    /// Give every club of a league from before 2026-12-27 real-looking shirt numbers
    /// ([`crate::shirts`]), once, in a commit of its own. It is done before the league's next
    /// game; the last day played can still be shown again with the old ones. Nothing changes
    /// while a managed game waits, because its log names the numbers it began with.
    pub fn give_real_numbers(&mut self, l: &mut League) -> Result<(), SaveError> {
        let done = "SELECT EXISTS (SELECT 1 FROM meta WHERE key = 'real_numbers')";
        if self.conn.query_row(done, [], |r| r.get(0))? || self.live_game()?.is_some() {
            return Ok(());
        }
        let mut lineups = [l.lineups.clone(), l.farm.lineups.clone()];
        for line in lineups.iter_mut().flatten() {
            let asks = line.numbers.iter().map(|(id, old)| {
                let man = l.people.get(id);
                (*id, man.map_or(*old, |p| p.player.wants_number()))
            });
            line.numbers = crate::lineup::numbers(asks);
        }
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        check_seals(&tx)?;
        for (t, (big, small)) in lineups[0].iter().zip(&lineups[1]).enumerate() {
            Self::keep_played(&tx, l, l.day, t as TeamId)?;
            tx.execute(
                "UPDATE team_orders SET orders = ?1, farm_orders = ?2 WHERE team_id = ?3",
                params![lineup_bytes(big), lineup_bytes(small), t as i64],
            )?;
        }
        tx.execute(REAL_NUMBERS, [])?;
        seal(&tx, l.season)?;
        tx.commit()?;
        [l.lineups, l.farm.lineups] = lineups;
        Ok(())
    }

    /// Write a club's new standing lineup, if it differs from the old one.
    fn commit_lineup(
        &mut self,
        l: &mut League,
        club: TeamId,
        line: crate::lineup::Lineup,
    ) -> Result<bool, SaveError> {
        let t = club as usize;
        if line == l.lineups[t] {
            return Ok(false);
        }
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        check_seals(&tx)?;
        Self::keep_played(&tx, l, l.day, club)?;
        tx.execute(
            "UPDATE team_orders SET orders = ?1 WHERE team_id = ?2",
            params![lineup_bytes(&line), club],
        )?;
        seal(&tx, l.season)?;
        tx.commit()?;
        l.lineups[t] = line;
        Ok(true)
    }

    /// Move `up` from the farm into the active place of `down` and commit it
    /// ([`League::swap_levels`]). A refused move writes nothing.
    /// An error leaves the file and `league` as they were.
    pub fn swap_levels(&mut self, league: &mut League, club: TeamId, up: PlayerId, down: PlayerId) -> Result<Result<(), MoveError>, SaveError> {
        self.move_players(league, club, up, down, League::swap_levels)
    }

    /// The same move for a manager who sets his own orders: they stay ([`League::call_up`]).
    pub fn call_up(
        &mut self,
        league: &mut League,
        club: TeamId,
        up: PlayerId,
        down: PlayerId,
    ) -> Result<Result<(), MoveError>, SaveError> {
        self.move_players(league, club, up, down, League::call_up)
    }

    fn move_players(
        &mut self,
        league: &mut League,
        club: TeamId,
        up: PlayerId,
        down: PlayerId,
        make: fn(&mut League, TeamId, PlayerId, PlayerId) -> Result<(), MoveError>,
    ) -> Result<Result<(), MoveError>, SaveError> {
        let mut next = league.clone();
        if let Err(e) = make(&mut next, club, up, down) {
            return Ok(Err(e));
        }
        let tx = self.conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        check_seals(&tx)?;
        Self::keep_played(&tx, league, league.day, club)?;
        write_moves(&tx, &next)?;
        tx.execute("INSERT INTO save_log (at, what) VALUES (datetime('now'), ?1)", params![format!("season {} day {}: club {club} called up player {up} for player {down}", next.season, next.day)])?;
        seal(&tx, next.season)?;
        tx.commit()?;
        *league = next;
        Ok(Ok(()))
    }

    /// Make a trade offered by hand and commit it ([`League::trade`]). The offering club is
    /// `offer.a`; the trade is made only if the general manager of `offer.b` answers Yes with
    /// full care (§7.4 item 3), as for any offer from outside the CPU clubs' weekly job. A
    /// refused trade writes nothing. An error leaves the file and `league` as they were.
    pub fn trade(&mut self, league: &mut League, offer: &crate::trade::Offer) -> Result<Result<crate::trade::TradeRecord, crate::trade::Reject>, SaveError> {
        use crate::trade::{Reject, Verdict};
        if !league.trade_window_open() {
            return Ok(Err(Reject::OutsideWindow));
        }
        match league.floor().answer(offer.b, offer) {
            Verdict::Yes => {}
            Verdict::Close(r) | Verdict::No(r) => return Ok(Err(r)),
        }
        let mut next = league.clone();
        let rec = match next.trade(offer) {
            Ok(rec) => rec,
            Err(e) => return Ok(Err(e)),
        };
        let tx = self.conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        check_seals(&tx)?;
        Self::keep_played(&tx, league, league.day, offer.a)?;
        Self::keep_played(&tx, league, league.day, offer.b)?;
        write_trades(&tx, &mut next)?;
        tx.execute("INSERT INTO save_log (at, what) VALUES (datetime('now'), ?1)", params![format!("season {} day {}: clubs {} and {} traded", next.season, next.day, offer.a, offer.b)])?;
        seal(&tx, next.season)?;
        tx.commit()?;
        *league = next;
        Ok(Ok(rec))
    }

    /// Answer the open trade offer of another club ([`League::answer_offer`]) and commit it.
    /// `None`: there is none. A trade that the rules refuse writes nothing.
    pub fn answer_offer(
        &mut self,
        league: &mut League,
        yes: bool,
    ) -> Result<Option<Result<(), crate::trade::Reject>>, SaveError> {
        let mut next = league.clone();
        match next.answer_offer(yes) {
            Some(Ok(())) => {}
            refused => return Ok(refused),
        }
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        check_seals(&tx)?;
        let offer = &next.offers.last().expect("the answered offer").offer;
        let (a, b) = (offer.a, offer.b);
        if yes {
            Self::keep_played(&tx, league, league.day, a)?;
            Self::keep_played(&tx, league, league.day, b)?;
            write_trades(&tx, &mut next)?;
        }
        write_offers(&tx, &next)?;
        let said = if yes { "took" } else { "refused" };
        let what = format!(
            "season {} day {}: club {b} {said} the trade that club {a} offered",
            next.season, next.day
        );
        tx.execute(
            "INSERT INTO save_log (at, what) VALUES (datetime('now'), ?1)",
            params![what],
        )?;
        seal(&tx, next.season)?;
        tx.commit()?;
        *league = next;
        Ok(Some(Ok(())))
    }

    /// The club that a person runs. No digest holds it, but it is one of his choices: the
    /// computer makes the call-ups of every other club ([`crate::moves`]). Older
    /// saves have no entry. SQLite backups carry it with the league.
    pub fn my_club(&self) -> Result<Option<TeamId>, SaveError> {
        read_my_club(&self.conn)
    }

    pub fn set_my_club(&mut self, club: TeamId) -> Result<(), SaveError> {
        if self.live_game()?.is_some_and(|g| g.club != club) {
            return Err(SaveError::GameInProgress);
        }
        self.conn.execute("INSERT OR REPLACE INTO meta VALUES ('my_club', ?1)", [club.to_string()])?;
        Ok(())
    }

    /// The save's connection, for this crate's own readers (`statstore`).
    pub(crate) fn conn(&self) -> &Connection {
        &self.conn
    }

    /// The digest chain at the last committed day.
    pub fn chain(&self) -> [u8; 32] {
        self.chain
    }

    /// The full-state digest (§9.8 item 1): every table but `meta`, `schema_migrations` and
    /// `save_log`, in a fixed order, rows sorted by their keys. Stored logs are hashed as
    /// stored (compressed).
    pub fn state_digest(&self) -> Result<[u8; 32], SaveError> {
        let mut e = Enc::new();
        for table in DIGEST_TABLES {
            e.str(table);
            hash_rows(&mut e, &self.conn, &format!("SELECT * FROM {table} ORDER BY 1, 2"), None)?;
        }
        if has_development(&self.conn)? {
            e.str(DEVELOPMENT);
            hash_rows(
                &mut e,
                &self.conn,
                "SELECT * FROM development ORDER BY 1",
                None,
            )?;
        }
        if has_table(&self.conn, CHRONICLE)? {
            e.str(CHRONICLE);
            hash_rows(
                &mut e,
                &self.conn,
                "SELECT * FROM chronicle ORDER BY 1",
                None,
            )?;
        }
        for table in LATER_LISTS {
            if has_table(&self.conn, table)? {
                e.str(table);
                let sql = format!("SELECT * FROM {table} ORDER BY 1, 2");
                hash_rows(&mut e, &self.conn, &sql, None)?;
            }
        }
        if has_table(&self.conn, "game_orders")? {
            e.str("game_orders");
            hash_rows(
                &mut e,
                &self.conn,
                "SELECT * FROM game_orders ORDER BY 1, 2",
                None,
            )?;
        }
        Ok(*e.digest().as_bytes())
    }

    /// Check the whole save (§9.10 item 2). Every fault is named; a good save has none.
    ///
    /// - SQLite's own checks.
    /// - **The tables against their seals**: every sealed table and every finished season.
    /// - **Each result against its log**: the log's digest, length, game id and seed, and the
    ///   score, the innings and the starting pitchers the log gives.
    /// - **Each result against the schedule**: its day and its two clubs; a playoff game
    ///   against its series (the clubs, the host of that game of the series).
    /// - **The digest chain** from the first day, every field of every result in it.
    /// - **Where the league stands against what is committed**: the season, the day (a
    ///   regular-season day has a commit even when nobody plays; a playoff off day has
    ///   none), the playoff stage, each series' wins and the champion.
    /// - **The players and the rosters**: a player's columns against his stored identity,
    ///   everyone on one club or in the pool, each club's lineups made of its own players.
    pub fn verify(&self) -> Result<VerifyReport, SaveError> {
        let mut rep = Self::verify_history(&self.conn, self.chain)?;
        crate::statstore::verify(&self.conn, rep.schema_version, &mut rep.faults)?;
        Ok(rep)
    }

    // Migration may replace disposable caches, but only from intact committed games.
    fn verify_history(conn: &Connection, expected_chain: [u8; 32]) -> Result<VerifyReport, SaveError> {
        let schema_version = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        let mut rep = VerifyReport { schema_version, ..VerifyReport::default() };
        let check: String = conn.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
        if check != "ok" {
            rep.faults.push(format!("integrity check: {check}"));
        }
        let broken: i64 = conn.prepare("PRAGMA foreign_key_check")?.query_map([], |_| Ok(()))?.count() as i64;
        if broken > 0 {
            rep.faults.push(format!("{broken} rows point at rows that do not exist"));
        }
        let (now, day_now, stage_now, round_start_now, champion_now, next_player_id): (i32, u16, u8, u32, Option<TeamId>, PlayerId) =
            conn.query_row("SELECT season, day, playoff_stage, playoff_round_start, champion, next_player_id FROM league_state WHERE id = 1", [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)))?;

        // The seals.
        let sealed: BTreeMap<String, Vec<u8>> = conn.prepare("SELECT part, digest FROM seal")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
        let seasons: Vec<i32> = conn.prepare("SELECT DISTINCT season FROM schedule_info UNION SELECT DISTINCT season FROM day_commit ORDER BY 1")?.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?;
        let mut parts: Vec<(String, String)> = SEALED_WHOLE.iter().map(|t| (t.to_string(), format!("the table {t}"))).collect();
        parts.extend(SEALED_BY_SEASON.iter().map(|t| (t.to_string(), format!("the table {t} of season {now}"))));
        parts.extend(seasons.iter().filter(|s| **s < now).map(|s| (season_part(*s), format!("the schedule, the playoff series or the trades of season {s}"))));
        if has_development(conn)? {
            parts.push((
                DEVELOPMENT.to_string(),
                "the development reports".to_string(),
            ));
        }
        if has_table(conn, CHRONICLE)? {
            parts.push((
                CHRONICLE.to_string(),
                "the league's history before Season 1".to_string(),
            ));
        }
        if has_table(conn, ROSTER_MOVE)? {
            parts.push((ROSTER_MOVE.to_string(), "the call-ups".to_string()));
        }
        if has_table(conn, TRADE_OFFER)? {
            let what = "the trade offers to the owner's club";
            parts.push((TRADE_OFFER.to_string(), what.to_string()));
        }
        if has_table(conn, LEDGER)? {
            let what = "the list of signings and releases";
            parts.push((LEDGER.to_string(), what.to_string()));
        }
        if has_table(conn, SKIPPER)? {
            parts.push((SKIPPER.to_string(), "the managers".to_string()));
            let what = "the changes of managers";
            parts.push((SKIPPER_CHANGE.to_string(), what.to_string()));
        }
        for (part, what) in &parts {
            let season = part.strip_prefix("season ").and_then(|s| s.parse().ok()).unwrap_or(now);
            match sealed.get(part) {
                None => rep.faults.push(format!("{what} has no seal")),
                Some(d) if d[..] != part_digest(conn, part, season)?[..] => rep.faults.push(format!("{what} is not as the last commit sealed it")),
                Some(_) => {}
            }
        }
        for table in SEALED_BY_SEASON {
            let later: i64 = conn.query_row(&format!("SELECT COUNT(*) FROM {table} WHERE season > ?1"), params![now], |r| r.get(0))?;
            if later > 0 {
                rep.faults.push(format!("the table {table} has {later} rows of a season after season {now}"));
            }
        }

        // The league's sizes and its clubs.
        let config: BTreeMap<String, i64> = conn.prepare("SELECT key, value FROM league_config")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
        for key in ["league_seed_low", "league_seed_high", "clubs", "games", "fog"] {
            if !config.contains_key(key) {
                rep.faults.push(format!("the league's settings have no '{key}'"));
            }
        }
        let seeds = match (config.get("league_seed_high"), config.get("league_seed_low")) {
            (Some(hi), Some(lo)) => Some(Seeds::new((*hi as u64) << 32 | *lo as u64)),
            _ => None,
        };
        let teams: Vec<(i64, i64)> = conn.prepare("SELECT id, rival FROM team ORDER BY id")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
        let n = teams.len();
        if config.get("clubs").is_some_and(|c| *c != n as i64) {
            rep.faults.push(format!("the league's settings give {} clubs, the team table has {n}", config["clubs"]));
        }
        if teams.iter().enumerate().any(|(i, (id, rival))| *id != i as i64 || *rival < 0 || *rival >= n as i64) {
            rep.faults.push("the clubs are not numbered from 0 with rivals among them".to_string());
        }

        // The players: the columns against the stored identity; who is in the league.
        let mut living: std::collections::BTreeSet<PlayerId> = Default::default();
        {
            let mut q = conn.prepare("SELECT id, role, given, family, class_season, draft_age, identity, left_season FROM player ORDER BY id")?;
            let rows = q.query_map([], |r| Ok((r.get::<_, PlayerId>(0)?, r.get::<_, u8>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?, r.get::<_, i32>(4)?, r.get::<_, u8>(5)?, r.get::<_, Vec<u8>>(6)?, r.get::<_, Option<i32>>(7)?)))?;
            for row in rows {
                let (id, role, given, family, class_season, draft_age, identity, left) = row?;
                if left.is_none() {
                    living.insert(id);
                }
                let mut d = Dec::new(&identity);
                match crate::player::Player::decode(&mut d) {
                    Ok(p) if (p.id, p.role as u8, p.given.to_string(), p.family.to_string(), p.class_season, p.draft_age) == (id, role, given, family, class_season, draft_age) => {}
                    Ok(_) => rep.faults.push(format!("player {id}: his columns are not those of his stored identity")),
                    Err(e) => rep.faults.push(format!("player {id}: his identity cannot be read ({})", e.0)),
                }
                if id >= next_player_id {
                    rep.faults.push(format!("player {id} has an id at or above the next free id {next_player_id}"));
                }
            }
        }

        // The rosters and the lineups.
        let mut on: Vec<(Vec<PlayerId>, Vec<PlayerId>)> = vec![Default::default(); n];
        let mut placed: std::collections::BTreeSet<PlayerId> = Default::default();
        let mut pool: Vec<PlayerId> = Vec::new();
        {
            let mut q = conn.prepare("SELECT player_id, team_id, level FROM roster_slot ORDER BY player_id")?;
            for row in q.query_map([], |r| Ok((r.get::<_, PlayerId>(0)?, r.get::<_, Option<i64>>(1)?, r.get::<_, String>(2)?)))? {
                let (id, team, level) = row?;
                placed.insert(id);
                if !living.contains(&id) {
                    rep.faults.push(format!("a roster slot names player {id}, who is not one of the league's players"));
                }
                match team {
                    Some(t) if (t as usize) < n && t >= 0 && level != "pool" => {
                        let club = &mut on[t as usize];
                        if level == "active" { club.0.push(id) } else { club.1.push(id) }
                    }
                    None if level == "pool" => pool.push(id),
                    _ => rep.faults.push(format!("player {id}: the roster slot's club and level do not fit")),
                }
            }
        }
        if let Some(id) = living.iter().find(|id| !placed.contains(id)) {
            rep.faults.push(format!("player {id} is on no club and not in the pool ({} such players)", living.iter().filter(|id| !placed.contains(id)).count()));
        }
        // The books against the rosters, from the tables alone (not from the seal): every
        // player of a club has a contract, nobody else has one, the pool has asks, and each club's
        // payroll with its dead money is under the cap in every season it has contracts.
        match read_books(conn, n) {
            Err(e) => rep.faults.push(format!("the books cannot be read: {e}")),
            Ok((books, _)) => {
                let cap = crate::money::MoneyConfig::default().cap;
                let on_club: std::collections::BTreeSet<PlayerId> = on.iter().flat_map(|(a, f)| a.iter().chain(f)).copied().collect();
                if let Some(id) = on_club.iter().find(|id| !books.contracts.contains_key(id)) {
                    rep.faults.push(format!("player {id} is on a club and has no contract"));
                }
                if let Some(id) = books.contracts.keys().find(|id| !on_club.contains(id)) {
                    rep.faults.push(format!("player {id} has a contract and is on no club"));
                }
                if let Some(id) = pool.iter().find(|id| books.contracts.contains_key(id)) {
                    rep.faults.push(format!("player {id} is in the pool and has a contract"));
                }
                let last = books.contracts.values().map(|c| c.last()).max().unwrap_or(now).max(now);
                for (t, (active, farm)) in on.iter().enumerate() {
                    let club: Vec<PlayerId> = active.iter().chain(farm).copied().collect();
                    // A trade after the last game counts from the next season on.
                    for season in now + i32::from(champion_now.is_some())..=last {
                        let pay = books.payroll(t as TeamId, &club, season);
                        if pay > cap {
                            rep.faults.push(format!("club {t}'s payroll in season {season} is {}, over the cap of {}", crate::money::show(pay), crate::money::show(cap)));
                            break;
                        }
                    }
                }
            }
        }
        for (t, (active, _)) in on.iter().enumerate() {
            if active.len() != crate::lineup::ACTIVE {
                rep.faults.push(format!("club {t} has {} players on its active roster, not {}", active.len(), crate::lineup::ACTIVE));
            }
        }
        {
            let mut q = conn.prepare("SELECT team_id, orders, farm_orders FROM team_orders ORDER BY team_id")?;
            let mut count = 0;
            for row in q.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, Vec<u8>>(1)?, r.get::<_, Vec<u8>>(2)?)))? {
                let (t, big, small) = row?;
                count += 1;
                let Some((active, farm)) = on.get(t as usize) else {
                    rep.faults.push(format!("a lineup is for club {t}, which is not in the league"));
                    continue;
                };
                for (bytes, among, what) in [(&big, active, "lineup"), (&small, farm, "farm lineup")] {
                    if let Err(e) = club_lineup(bytes, t as usize, among, what) {
                        rep.faults.push(e.to_string());
                    }
                }
            }
            if count != n {
                rep.faults.push(format!("{n} clubs, {count} lineups"));
            }
        }

        // The schedules and the playoff series of every season.
        let schedule: BTreeMap<(i32, u32), (u16, TeamId, TeamId)> = conn.prepare("SELECT season, game_id, day, home, away FROM schedule_game")?.query_map([], |r| Ok(((r.get(0)?, r.get(1)?), (r.get(2)?, r.get(3)?, r.get(4)?))))?.collect::<Result<_, _>>()?;
        let season_days: BTreeMap<i32, u16> = conn.prepare("SELECT season, days FROM schedule_info WHERE farm = 0")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
        let mut series: BTreeMap<i32, Vec<SeriesRow>> = BTreeMap::new();
        for s in &seasons {
            series.insert(*s, read_series(conn, *s)?);
        }
        // Where each playoff game is in its series: (season, game) to (series, game number).
        let mut in_series: BTreeMap<(i32, u32), (usize, u8)> = BTreeMap::new();
        for (s, list) in &series {
            for (i, (ord, _, games)) in list.iter().enumerate() {
                match games {
                    None => rep.faults.push(format!("season {s}: the game list of playoff series {ord} cannot be read")),
                    Some(games) => {
                        for (k, id) in games.iter().enumerate() {
                            if in_series.insert((*s, *id), (i, k as u8)).is_some() {
                                rep.faults.push(format!("season {s}: playoff game {id} is in two series"));
                            }
                        }
                    }
                }
            }
        }

        // The results: each against its log, the schedule and its series.
        let mut by_day: BTreeMap<(i32, u16), Vec<GameRecord>> = BTreeMap::new();
        let mut results: BTreeMap<(i32, u32), GameRecord> = BTreeMap::new();
        {
            let mut q = conn.prepare("SELECT r.game_id, r.day, r.home, r.away, r.runs_away, r.runs_home, r.innings, r.starter_away, r.starter_home, r.playoff, r.digest, r.log_bytes, l.log, r.season FROM game_result r LEFT JOIN game_log l ON l.season = r.season AND l.game_id = r.game_id ORDER BY r.season, r.game_id")?;
            let rows = q.query_map([], |r| {
                Ok((GameRecord { weather: None, game_id: r.get(0)?, day: r.get(1)?, home: r.get(2)?, away: r.get(3)?, runs: [r.get(4)?, r.get(5)?], innings: r.get(6)?, starters: [r.get(7)?, r.get(8)?], playoff: r.get(9)?, digest: [0; 32], log_bytes: r.get(11)? }, r.get::<_, Vec<u8>>(10)?, r.get::<_, Option<Vec<u8>>>(12)?, r.get::<_, i32>(13)?))
            })?;
            for row in rows {
                let (mut g, digest, stored, season) = row?;
                rep.games += 1;
                g.digest = digest32(digest)?;
                let id = g.game_id;
                if game_season(id) != season {
                    rep.faults.push(format!("game {id} is stored in season {season}"));
                }
                if is_playoff(id) != g.playoff {
                    rep.faults.push(format!("game {id}: the playoff mark does not fit the game's id"));
                }
                if g.runs[0] == g.runs[1] {
                    rep.faults.push(format!("game {id} has no winner ({} to {})", g.runs[0], g.runs[1]));
                }
                if g.playoff {
                    match in_series.get(&(season, id)).and_then(|(i, k)| series[&season].get(*i).map(|x| (&x.1, *k))) {
                        None => rep.faults.push(format!("playoff game {id} is in no series")),
                        Some((s, k)) => {
                            let (home, away) = if PlayoffSeries::high_hosts(k) { (s.high, s.low) } else { (s.low, s.high) };
                            if (g.home, g.away) != (home, away) {
                                rep.faults.push(format!("playoff game {id}: club {} at club {}, but game {} of its series is club {away} at club {home}", g.away, g.home, k + 1));
                            }
                        }
                    }
                } else {
                    match schedule.get(&(season, id)) {
                        None => rep.faults.push(format!("game {id} is not on the schedule")),
                        Some((day, home, away)) => {
                            if *day != g.day {
                                rep.faults.push(format!("game {id}: played on day {}, the schedule has day {day}", g.day));
                            }
                            if (*home, *away) != (g.home, g.away) {
                                rep.faults.push(format!("game {id}: club {} at club {}, the schedule has club {away} at club {home}", g.away, g.home));
                            }
                        }
                    }
                }
                match stored {
                    None => rep.faults.push(format!("game {id} has no log")),
                    Some(stored) => {
                        rep.log_bytes_stored += stored.len() as u64;
                        match zstd::decode_all(&stored[..]) {
                            Err(e) => rep.faults.push(format!("game {id}: the log does not unpack ({e})")),
                            Ok(log) => {
                                rep.log_bytes_raw += log.len() as u64;
                                if log.len() as u64 != g.log_bytes as u64 {
                                    rep.faults.push(format!("game {id}: the log has {} bytes, the result says {}", log.len(), g.log_bytes));
                                }
                                match bb_schema::log::read(&log) {
                                    Err(e) => rep.faults.push(format!("game {id}: the log is damaged ({e:?})")),
                                    Ok(v) if v.game_digest != g.digest => rep.faults.push(format!("game {id}: the log is not the game of the result")),
                                    Ok(v) => {
                                        if v.header.game_id() != id {
                                            rep.faults.push(format!("game {id}: its log is the log of game {}", v.header.game_id()));
                                        }
                                        if seeds.as_ref().is_some_and(|s| s.game(season as u32, id) != v.header.game_seed()) {
                                            rep.faults.push(format!("game {id}: the log's seed is not this game's seed"));
                                        }
                                        match bb_stats::box_score(&log) {
                                            Err(e) => rep.faults.push(format!("game {id}: the log has no box score ({e:?})")),
                                            Ok(b) => {
                                                if [b.teams[0].runs, b.teams[1].runs] != [g.runs[0] as u32, g.runs[1] as u32] {
                                                    rep.faults.push(format!("game {id}: the result is {} to {}, the log has {} to {}", g.runs[0], g.runs[1], b.teams[0].runs, b.teams[1].runs));
                                                }
                                                if b.innings != g.innings as u32 {
                                                    rep.faults.push(format!("game {id}: the result has {} innings, the log has {}", g.innings, b.innings));
                                                }
                                                for (side, name) in ["away", "home"].iter().enumerate() {
                                                    let pitched = b.pitching[side].first().map_or(0, |p| p.player_id);
                                                    if pitched != g.starters[side] {
                                                        rep.faults.push(format!("game {id}: the {name} starter is player {}, the log has player {pitched}", g.starters[side]));
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                results.insert((season, id), g);
                by_day.entry((season, g.day)).or_default().push(g);
            }
        }
        // Every game of a played day has a result, and no game of a day to come has one.
        let mut missing: BTreeMap<i32, (u32, u32)> = BTreeMap::new();
        for ((season, id), (day, _, _)) in &schedule {
            let due = *season < now || (*season == now && *day <= day_now);
            match (due, results.contains_key(&(*season, *id))) {
                (true, false) => {
                    let m = missing.entry(*season).or_insert((0, *id));
                    m.0 += 1;
                }
                (false, true) => rep.faults.push(format!("game {id} has a result, but day {day} of season {season} is not played")),
                _ => {}
            }
        }
        for (season, (count, first)) in missing {
            rep.faults.push(format!("season {season}: {count} games of played days have no result (the first is game {first})"));
        }

        // The playoff series: the wins are the results'.
        for (s, list) in &series {
            for (ord, row, games) in list {
                let Some(games) = games else { continue };
                let mut wins = [0u8; 2];
                for id in games {
                    match results.get(&(*s, *id)) {
                        None => rep.faults.push(format!("season {s} playoff series {ord}: game {id} has no result")),
                        Some(g) => {
                            let winner = if g.runs[1] > g.runs[0] { g.home } else { g.away };
                            wins[(winner != row.high) as usize] += 1;
                        }
                    }
                }
                let need = row.best_of / 2 + 1;
                if wins != row.wins || wins[0] > need || wins[1] > need || !matches!(row.best_of, 5 | 7) {
                    rep.faults.push(format!("season {s} playoff series {ord}: {} to {} stored, the results give {} to {} (best of {})", row.wins[0], row.wins[1], wins[0], wins[1], row.best_of));
                }
            }
        }
        // Where the playoffs stand, from the series: the stage, the round and the champion.
        let stage_of = |s: &PlayoffSeries| if s.best_of == 5 { 1u8 } else if s.name == "Championship" { 3 } else { 2 };
        let standing = |list: &[SeriesRow]| -> (u8, usize, Option<TeamId>) {
            let Some((_, last, _)) = list.last() else { return (0, 0, None) };
            let stage = stage_of(last);
            let start = list.iter().position(|x| stage_of(&x.1) == stage).unwrap_or(0);
            let round = &list[start..];
            let last_round = stage == 3 || (stage == 2 && round.len() == 1);
            let champion = if last_round && round.iter().all(|x| x.1.over()) { round[0].1.winner() } else { None };
            (stage, start, champion)
        };
        let empty = Vec::new();
        let (stage, start, champion) = standing(series.get(&now).unwrap_or(&empty));
        if stage != stage_now || (stage > 0 && start != round_start_now as usize) {
            rep.faults.push(format!("the league is at playoff stage {stage_now} (round from series {round_start_now}), the series give stage {stage} (round from series {start})"));
        }
        if champion != champion_now {
            rep.faults.push(format!("the champion is {champion_now:?}, the series give {champion:?}"));
        }
        let past_champions: BTreeMap<i32, Option<TeamId>> = {
            let mut out = BTreeMap::new();
            for row in conn.prepare("SELECT season, summary FROM season_history")?.query_map([], |r| Ok((r.get::<_, i32>(0)?, r.get::<_, Vec<u8>>(1)?)))? {
                let (s, bytes) = row?;
                match SeasonSummary::decode(&mut Dec::new(&bytes)) {
                    Ok(sum) => {
                        if sum.champion != standing(series.get(&s).unwrap_or(&empty)).2 {
                            rep.faults.push(format!("season {s}: the history has champion {:?}, the series give {:?}", sum.champion, standing(series.get(&s).unwrap_or(&empty)).2));
                        }
                        out.insert(s, sum.champion);
                    }
                    Err(e) => rep.faults.push(format!("season {s}: its summary cannot be read ({})", e.0)),
                }
            }
            out
        };
        for s in seasons.iter().filter(|s| **s < now && !past_champions.contains_key(s)) {
            rep.faults.push(format!("season {s} is finished but has no summary"));
        }

        // The chain: every link, and every day's results against its digest. Day 0 of a
        // season is its players; the current season's can be made again from the player
        // tables (a past season's players have changed since). The playoff stage of a past
        // day is not stored by day, so a past day's digest must be one of the stages the
        // playoffs can be in; the last day of a season must be where the league stands (the
        // current season) or stood (a finished one: its champion).
        let commits: Vec<(i32, u16, Vec<u8>, Vec<u8>)> = conn.prepare("SELECT season, day, digest, chain FROM day_commit ORDER BY season, day")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<Result<_, _>>()?;
        let last_day: BTreeMap<i32, u16> = commits.iter().map(|c| (c.0, c.1)).collect();
        let mut moves: BTreeMap<i32, (Vec<Move>, Vec<Entry>)> = BTreeMap::new();
        for s in &seasons {
            moves.insert(*s, (read_moves(conn, *s)?, read_ledger(conn, *s)?));
        }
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
                    match load_people(conn) {
                        Ok(people) if people_digest(&[0; 32], now, next_player_id, &people).0[..] == digest[..] => {}
                        Ok(_) => rep.faults.push(format!("season {season}: the players are not the ones the season started with")),
                        Err(e) => rep.faults.push(format!("season {season}: the players cannot be read ({e})")),
                    }
                }
                continue;
            }
            let games = by_day.remove(&(*season, *day)).unwrap_or_default();
            let made_from = |stage: u8, champion: Option<TeamId>| {
                day_digest(
                    &[0; 32],
                    *season,
                    *day,
                    &games,
                    Some(&Playoffs {
                        stage,
                        champion,
                        ..Default::default()
                    }),
                    &moves[season].0,
                    &moves[season].1,
                )
                .0[..]
                    == digest[..]
            };
            let last = last_day.get(season) == Some(day);
            let fits = if last && *season == now {
                made_from(stage_now, champion_now)
            } else if last && past_champions.contains_key(season) {
                (0..=3u8).any(|stage| made_from(stage, past_champions[season]))
            } else {
                let clubs: Vec<Option<TeamId>> = games.iter().flat_map(|g| [Some(g.home), Some(g.away)]).chain([None]).collect();
                (0..=3u8).any(|stage| clubs.iter().any(|ch| made_from(stage, *ch)))
            };
            if !fits {
                rep.faults.push(format!("season {season} day {day}: the results are not the ones the day's digest was made from"));
            }
        }
        if let Some(((season, day), _)) = by_day.iter().next() {
            rep.faults.push(format!("season {season} day {day} has results but no commit"));
        }
        if prev != expected_chain {
            rep.faults.push("the last chain digest is not the one in use".to_string());
        }
        // The committed history against where the league stands: every season has its first
        // link; the league is in the last committed season, on its last committed day; every
        // regular-season day up to there has a commit.
        if commits.is_empty() {
            rep.faults.push("the save has no committed day".to_string());
        }
        for s in &seasons {
            if !commits.iter().any(|c| c.0 == *s && c.1 == 0) {
                rep.faults.push(format!("season {s} has no first link in the chain (its day 0)"));
            }
            let Some(days) = season_days.get(s) else {
                rep.faults.push(format!("season {s} has no schedule"));
                continue;
            };
            let last = last_day.get(s).copied().unwrap_or(0);
            if let Some(d) = (1..=last.min(*days)).find(|d| !commits.iter().any(|c| c.0 == *s && c.1 == *d)) {
                rep.faults.push(format!("season {s} day {d} has no commit, but a later day has one"));
            }
            if *s < now && last < *days {
                rep.faults.push(format!("season {s} is finished, but its last committed day is {last} of {days}"));
            }
        }
        match commits.last() {
            Some((season, day, _, _)) if (*season, *day) != (now, day_now) => rep.faults.push(format!("the league is at season {now} day {day_now}, the last committed day is season {season} day {day}")),
            _ => {}
        }
        if stage_now == 0 && season_days.get(&now).is_some_and(|days| day_now > *days) {
            rep.faults.push(format!("the league is on day {day_now}, after the regular season, with no playoffs"));
        }
        Ok(rep)
    }

    /// Write a full copy of the save to a new file with SQLite's online backup (§9.4 items
    /// 5 and 6). Never copy an open save file by hand: the write-ahead log would be missed.
    pub fn copy_to(&self, path: &Path) -> Result<(), SaveError> {
        // Made in one step that fails if the file is there, so that two copies made at the same
        // moment can never write to one file (#676). SQLite takes an empty file as a new one.
        std::fs::File::create_new(path)?;
        let copied = self.copy_into(path);
        if copied.is_err() {
            // The reason of the first fault is the one to tell.
            let _ = std::fs::remove_file(path);
        }
        copied
    }

    fn copy_into(&self, path: &Path) -> Result<(), SaveError> {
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
    use crate::offseason::WinterStep;

    fn temp(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("bbl-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("league.bbl")
    }

    // Written by main (6795ad05) with League::new(17, 4, 6), manual trades,
    // both levels' orders reversed, then Save::create, advance_day and close.
    // Changing user_version on a new save would keep the new cache checksums.
    fn version_one_save(name: &str) -> std::path::PathBuf {
        let path = temp(name);
        let bytes = include_bytes!("../tests/fixtures/league-v1.bbl.zst");
        std::fs::write(&path, zstd::decode_all(&bytes[..]).unwrap()).unwrap();
        path
    }

    #[test]
    fn version_one_verifies_read_only_and_detects_a_bad_checksum() {
        let path = version_one_save("verify-v1");
        let original = std::fs::read(&path).unwrap();
        {
            let (reader, _) = Save::open_read_only(&path).unwrap();
            // The original books omit a chase on a swing with no plate crossing.
            // Only a clean history AND cache can return NeedsMigration.
            assert!(matches!(
                reader.verify(),
                Err(SaveError::NeedsMigration { found: 1 })
            ));
        }
        assert_eq!(std::fs::read(&path).unwrap(), original);
        assert!(!path.with_extension("pre-v2.bbl").exists());

        Connection::open(&path)
            .unwrap()
            .execute(
                "UPDATE cache_stat_sum SET sum = zeroblob(32) WHERE level = 0",
                [],
            )
            .unwrap();
        let damaged = std::fs::read(&path).unwrap();
        let (reader, _) = Save::open_read_only(&path).unwrap();
        let report = reader.verify().unwrap();
        assert_eq!(report.games, 4);
        let faults = report.faults;
        assert!(
            faults.len() == 1 && faults[0].contains("checksum"),
            "{faults:?}"
        );
        drop(reader);
        assert!(std::fs::read(&path).unwrap() == damaged);
        assert!(!path.with_extension("pre-v2.bbl").exists());
    }

    fn force_third_save(name: &str) -> std::path::PathBuf {
        let path = temp(name);
        let bytes = include_bytes!("../tests/fixtures/league-v1-force-third.bbl.zst");
        std::fs::write(&path, zstd::decode_all(&bytes[..]).unwrap()).unwrap();
        path
    }

    #[test]
    fn version_one_missing_result_and_log_cannot_erase_a_win() {
        let path = force_third_save("missing-pair");
        let db = Connection::open(&path).unwrap();
        let winner = |db: &Connection| db.query_row("SELECT line FROM career_line WHERE player_id = 612 AND season = 1", [], |r| r.get::<_, Vec<u8>>(0)).unwrap();
        let before = winner(&db);
        for table in ["game_log", "game_result"] {
            assert_eq!(db.execute(&format!("DELETE FROM {table} WHERE season = 1 AND game_id = 100001"), []).unwrap(), 1);
        }
        drop(db);
        let error = Save::open(&path).err().expect("missing game must block migration");
        assert!(matches!(&error, SaveError::Damaged(msg) if msg.contains("100001")), "{error}");
        let db = Connection::open(&path).unwrap();
        assert_eq!(db.query_row("PRAGMA user_version", [], |r| r.get::<_, i32>(0)).unwrap(), 1);
        assert_eq!(winner(&db), before);
    }

    #[test]
    fn version_one_migration_rescores_finished_pitching_records() {
        // Written and verified on 6795ad05 with League::new(1, 2, 1) and an offseason.
        // Each one-inning log uses the force-at-third play from bb_stats/tests/run_charge.rs:
        // starter walks A, reliever walks B, A is forced at third and B scores on a double.
        // Two strikeouts end the top half and three end the bottom. Only the regular-season
        // game counts toward the record, even though the same play occurs in the playoffs.
        let path = force_third_save("force-third-v1");
        let (starter, reliever) = (537, 548);
        let record_holder = |l: &League| l.records().into_iter().find(|r| r.title.starts_with("runs allowed per nine")).unwrap().name;
        let original = std::fs::read(&path).unwrap();
        let (reader, spectator) = Save::open_read_only(&path).unwrap();
        let old_score = |id| reader.conn.query_row("SELECT score FROM career_line WHERE season = 1 AND player_id = ?1", [id], |r| r.get::<_, i32>(0)).unwrap();
        let scores = [old_score(starter), old_score(reliever)];
        assert_eq!(record_holder(&spectator), spectator.name_of(reliever));
        for (id, runs) in [(starter, 1), (reliever, 0)] {
            let line = spectator.career[&id][0];
            let page = spectator.stat_player(id);
            let row = page.rows.iter().find(|r| r.season == 1 && r.level == crate::statbook::Level::Big).unwrap();
            assert_eq!((row.pit.r, row.pit.l), (runs, runs));
            assert_eq!((line.pit.runs, line.pit.l), (row.pit.r, row.pit.l));
        }
        let chain = reader.chain();
        drop(reader);
        assert_eq!(std::fs::read(&path).unwrap(), original);

        let (save, migrated) = Save::open(&path).unwrap();
        assert_eq!(save.chain(), chain);
        assert!(save.verify().unwrap().faults.is_empty());
        save.close().unwrap();
        let (reader, reopened) = Save::open_read_only(&path).unwrap();
        assert!(reader.verify().unwrap().faults.is_empty());
        assert_eq!(migrated.career, reopened.career);
        assert_eq!(spectator.career, reopened.career);
        assert_eq!(reopened.career[&starter][0].score, scores[0] - 10);
        assert_eq!(reopened.career[&reliever][0].score, scores[1] + 10);
        assert_eq!(record_holder(&reopened), reopened.name_of(reliever));
    }

    #[test]
    fn version_one_keeps_the_saved_order_and_digests() {
        let path = version_one_save("single-order");
        let backup = path.with_extension("pre-v2.bbl");
        let (reader, league) = Save::open_read_only(&path).unwrap();
        assert_eq!(league.lineups[0].order, [1362, 1004, 1285, 1223, 1055, 1276, 1130, 1263, 1221]);
        for line in league.lineups.iter().chain(&league.farm.lineups) {
            assert_eq!(line.order, line.vs_left);
            assert_eq!(lineup_bytes(line).len(), 4 * (20 + line.rotation.len()) + 5 * line.numbers.len());
        }
        let before = (reader.state_digest().unwrap(), reader.chain(), league.digest());
        drop(reader);
        assert!(!backup.exists());
        let (mut db, mut restored) = Save::open(&path).unwrap();
        assert_eq!(restored.lineups, league.lineups);
        assert_eq!(restored.farm.lineups, league.farm.lineups);
        assert_eq!((db.state_digest().unwrap(), db.chain(), restored.digest()), before);
        assert!(db.verify().unwrap().faults.is_empty());
        assert_eq!(db.conn.query_row("PRAGMA user_version", [], |r| r.get::<_, i32>(0)).unwrap(), 2);
        assert_eq!(db.conn.query_row("SELECT count(*) FROM schema_migrations", [], |r| r.get::<_, i32>(0)).unwrap(), 2);
        assert_eq!(Save::open_read_only(&backup).unwrap().0.state_digest().unwrap(), before.0);
        let [a, b, ..] = restored.lineups[0].order;
        assert!(db.edit_lineup(&mut restored, 0, a, b, false, bb_observe::Hand::Left).unwrap());
        db.close().unwrap();
        let (db, l) = Save::open(&path).unwrap();
        assert_eq!(l.lineups[0].order[0], a);
        assert_eq!(l.lineups[0].vs_left[0], b);
        assert_eq!(l.lineups, restored.lineups);
        assert!(db.verify().unwrap().faults.is_empty());
    }

    /// `save_reload_equivalence` (league-spec §9.8 item 2), the cut points that exist so far:
    /// a mid-season day barrier and a playoff game. League A plays straight through in
    /// memory. League B plays from a file that is closed and reopened at each cut. The books,
    /// the day digests and the full-state digest must match.
    #[test]
    fn save_reload_equivalence() {
        let threads = 4;
        let mut a = League::new(8, 4, 6).unwrap();
        a.play_out(threads).unwrap();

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
        // The winter's moves are the start of the new season's list, each with its terms.
        assert_eq!(league.ledger, rep.ledger);
        assert!(league.ledger.iter().all(|x| x.day == 0));
        for (kind, n) in [
            (Kind::Kept, rep.resigned.len()),
            (Kind::LetGo, rep.released.len()),
            (Kind::Drafted, rep.drafted.len()),
            (Kind::Released, rep.cut.len()),
            (
                Kind::Signed,
                rep.fa_signed.len() + rep.signed.len() + rep.undrafted.len(),
            ),
        ] {
            let of = |x: &&Entry| x.kind == kind;
            assert_eq!(league.ledger.iter().filter(of).count(), n, "{kind:?}");
        }
        let released = league.ledger.iter().filter(|x| x.kind == Kind::Released);
        assert_eq!(released.map(|x| x.money).sum::<u32>(), rep.dead_money);
        for club in 0..4 {
            for id in &league.clubs[club as usize] {
                // The last word on a player who is on a club is a contract with that club.
                let last = league.ledger.iter().rev().find(|x| x.player == *id);
                let k = league.books.contracts[id];
                assert!(
                    last.is_none_or(|x| {
                        (x.club, x.money, x.years) == (club, k.salary, k.years)
                    })
                );
            }
        }
        assert!(save.advance_day(&mut league, threads).unwrap());
        save.close().unwrap();

        let (mut save, mut l) = Save::open(&path).unwrap();
        assert_eq!((l.season, l.day, l.next_player_id, l.games_each), (2, league.day, league.next_player_id, 6));
        assert_eq!(l.history, league.history);
        assert_eq!(l.history.len(), 1);
        assert_eq!(l.ledger, league.ledger);
        assert_eq!(save.ledger(2).unwrap(), league.ledger);
        // B8: the history pages come back as they were.
        assert_eq!((&l.career, &l.awards, &l.hall, &l.alumni), (&league.career, &league.awards, &league.hall, &league.alumni));
        assert!(!l.awards.is_empty() && !l.career.is_empty() && !l.alumni.is_empty());
        // The winter's development report does too, and its seal guards it.
        assert_eq!(l.development, league.development);
        assert!(l.development.values().any(|g| !g.changes.is_empty()));
        save.conn
            .execute_batch("BEGIN; UPDATE development SET report = x'00'")
            .unwrap();
        assert!(
            save.verify()
                .unwrap()
                .faults
                .iter()
                .any(|f| f.contains("development reports"))
        );
        save.conn
            .execute_batch("ROLLBACK; BEGIN; DROP TABLE development")
            .unwrap();
        // A save from before the reports has no table: it is whole and simply has no report.
        assert_eq!(save.verify().unwrap().faults, Vec::<String>::new());
        assert!(read_development(&save.conn, 1).unwrap().is_empty());
        save.conn.execute_batch("ROLLBACK").unwrap();
        for (&id, a) in &l.alumni {
            let (class_season, draft_age): (i32, u8) = save
                .conn
                .query_row(
                    "SELECT class_season, draft_age FROM player WHERE id = ?1",
                    params![id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .unwrap();
            assert_eq!(a.birth_year, Some(class_season - draft_age as i32));
            assert_eq!(a.age(1), Some(draft_age as i32 + (1 - class_season)));
        }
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
        assert!(league.advance_day(threads).unwrap());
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
        // A changed award is found.
        save.conn.execute("UPDATE award SET score = score + 1 WHERE season = 1 AND league = 0 AND kind = 0", []).unwrap();
        let f = save.verify().unwrap().faults;
        assert!(f.iter().any(|x| x.contains("the table award")), "{f:?}");
        save.conn.execute("UPDATE award SET score = score - 1 WHERE season = 1 AND league = 0 AND kind = 0", []).unwrap();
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

    /// GitHub issue 316: the day's digest holds the day's call-ups, a person's and the computer
    /// clubs' alike. They come back when the file is opened, and a changed one is found. A
    /// save from before the call-ups were kept has no table of them and stays whole.
    #[test]
    fn a_day_holds_its_call_ups() {
        let path = temp("day-moves");
        let mut league = League::new(6, 4, 6).unwrap();
        // Every club looks for a better man, however small the difference.
        league.gm_cfg.call_up_gain = 0.01;
        let mut save = Save::create(&path, &league).unwrap();
        assert!(!has_table(&save.conn, ROSTER_MOVE).unwrap());
        assert_eq!(save.verify().unwrap().faults, Vec::<String>::new());
        save.set_my_club(1).unwrap();
        let hitter = |id: &&PlayerId| !league.people[*id].player.role.is_pitcher();
        let farm = league.farm_players(1);
        let up = *farm.iter().find(hitter).unwrap();
        let down = *league.active[1].iter().find(hitter).unwrap();
        assert_eq!(save.call_up(&mut league, 1, up, down).unwrap(), Ok(()));
        let mine = Move {
            day: 1,
            club: 1,
            up,
            down,
        };
        assert_eq!(league.moves, [mine]);
        break_writes(&save, "day_commit");
        assert!(save.advance_day(&mut league, 4).is_err());
        assert_eq!(league.moves, [mine]);
        assert_eq!(save.moves(1).unwrap(), [mine]);
        mend_writes(&save);
        assert!(save.advance_day(&mut league, 4).unwrap());
        assert_eq!(league.moves[0], mine);
        assert!(league.moves.len() > 1, "no computer club made a move");
        assert!(league.moves[1..].iter().all(|m| m.club != 1 && m.day == 1));
        save.close().unwrap();

        let (save, l) = Save::open(&path).unwrap();
        assert_eq!((&l.moves, l.digest()), (&league.moves, league.digest()));
        assert_eq!(save.moves(1).unwrap(), league.moves);
        let table = crate::export::csv(&save, &l, 1, crate::export::Table::Transactions).unwrap();
        let count = |what: &str| table.matches(what).count();
        let n = l.moves.len();
        assert_eq!((count(",called up,"), count(",sent down,")), (n, n));
        assert_eq!(save.verify().unwrap().faults, Vec::<String>::new());
        let f = faults_after(
            &save,
            "UPDATE roster_move SET day = 2 WHERE ord = 0;",
            "UPDATE roster_move SET day = 1 WHERE ord = 0;",
        );
        let has = |want: &str| f.iter().any(|x| x.contains(want));
        assert!(
            has("season 1 day 1: the results are not the ones the day's digest was made from"),
            "{f:?}"
        );
        assert!(has("the call-ups"), "{f:?}");
        assert_eq!(save.verify().unwrap().faults, Vec::<String>::new());
    }

    /// GitHub issue 317: a day holds its signings and releases, a person's and the computer
    /// clubs' alike, and the plans that the general managers pick during the season. They come
    /// back when the file is opened, and a changed one is found. A save from before the list
    /// has no table of it and stays whole.
    #[test]
    fn a_day_holds_its_signings_and_plans() {
        let path = temp("day-signings");
        let mut league = League::new(6, 4, 12).unwrap();
        // Every club looks for a better man, however small the difference.
        league.gm_cfg.sign_gain = 0.01;
        league.gm_cfg.plan_share = 0.01;
        let plan_day = league.plan_day().unwrap();
        let mut save = Save::create(&path, &league).unwrap();
        assert!(!has_table(&save.conn, LEDGER).unwrap());
        assert_eq!(save.verify().unwrap().faults, Vec::<String>::new());
        save.set_my_club(1).unwrap();
        // By hand: for any man of the pool, any player whose place he can take.
        let mut mine = None;
        for id in league.free_agents.clone() {
            for cut in league.clubs[1].clone() {
                let signed = save.sign_free_agent(&mut league, 1, id, cut).unwrap();
                mine = mine.or(signed.ok().map(|x| (id, cut, x)));
                if mine.is_some() {
                    break;
                }
            }
            if mine.is_some() {
                break;
            }
        }
        let (id, cut, terms) = mine.expect("nobody can be signed");
        let entries = [
            Entry {
                day: 1,
                club: 1,
                player: id,
                kind: Kind::Signed,
                money: terms.salary,
                years: 1,
            },
            Entry::leaves(1, 1, cut, Kind::Released, terms.dead_money),
        ];
        assert_eq!(league.ledger, entries);
        break_writes(&save, "day_commit");
        assert!(save.advance_day(&mut league, 4).is_err());
        assert_eq!(save.ledger(1).unwrap(), entries);
        mend_writes(&save);
        let before: Vec<crate::gm::Gm> = league.gms.clone();
        while league.day <= plan_day {
            assert!(save.advance_day(&mut league, 4).unwrap());
        }
        assert_ne!(league.gms, before, "no club changed its plan");
        assert!(league.ledger.len() > 2, "no computer club signed a man");
        assert!(league.ledger[2..].iter().all(|x| x.club != 1));
        save.close().unwrap();

        let (save, l) = Save::open(&path).unwrap();
        assert_eq!(
            (&l.ledger, &l.gms, l.digest()),
            (&league.ledger, &league.gms, league.digest())
        );
        assert_eq!((&l.books, &l.clubs), (&league.books, &league.clubs));
        assert_eq!(l.free_agents, league.free_agents);
        let table = crate::export::csv(&save, &l, 1, crate::export::Table::Transactions).unwrap();
        let count = |what: &str| table.matches(what).count();
        let traded: usize = l.trades.iter().map(|t| t.signed.len()).sum();
        assert_eq!(count(",signed,"), l.ledger.len() / 2 + traded);
        assert_eq!(save.verify().unwrap().faults, Vec::<String>::new());
        let f = faults_after(
            &save,
            "UPDATE ledger SET money = money + 10 WHERE ord = 0;",
            "UPDATE ledger SET money = money - 10 WHERE ord = 0;",
        );
        let has = |want: &str| f.iter().any(|x| x.contains(want));
        assert!(
            has("season 1 day 1: the results are not the ones the day's digest was made from"),
            "{f:?}"
        );
        assert!(has("the list of signings and releases"), "{f:?}");
        assert_eq!(save.verify().unwrap().faults, Vec::<String>::new());
    }

    /// The assistant makes the owner's call-ups only when he has the job, and the switch is in
    /// the file.
    #[test]
    fn the_assistants_call_ups_are_a_saved_choice() {
        let path = temp("auto-moves");
        let league = League::new(6, 2, 6).unwrap();
        let mut save = Save::create(&path, &league).unwrap();
        save.set_my_club(0).unwrap();
        save.close().unwrap();
        let (mut save, mut l) = Save::open(&path).unwrap();
        assert_eq!(l.my_club, Some(0));
        assert!(l.offices.get(&0).is_none_or(|o| !o.auto_moves));
        let plan = crate::offseason::Office {
            auto_moves: true,
            ..Default::default()
        };
        let fog = l.fog;
        save.set_office(&mut l, 0, plan, fog).unwrap();
        save.close().unwrap();
        let (save, l) = Save::open(&path).unwrap();
        assert!(l.offices[&0].auto_moves);
        assert_eq!(save.verify().unwrap().faults, Vec::<String>::new());
    }

    /// GitHub issue 11, test 4: a call-up in the season, with the file closed and opened on
    /// the way. The player sent down may not come back for ten league days, and the file
    /// keeps that day: he is refused through day 9 and comes back for day 11.
    #[test]
    fn a_player_sent_down_comes_back_after_ten_days_through_a_reload() {
        let path = temp("recall");
        let mut league = League::new(6, 2, 12).unwrap();
        let mut save = Save::create(&path, &league).unwrap();
        // The owner's club: a computer club makes its own moves between these.
        save.set_my_club(0).unwrap();
        for _ in 0..2 {
            assert!(save.advance_day(&mut league, 4).unwrap());
        }
        let hitter = |l: &League, id: &PlayerId| !l.people[id].player.role.is_pitcher();
        let up = *league.farm_players(0).iter().find(|id| hitter(&league, id)).unwrap();
        let down = *league.active[0].iter().find(|id| hitter(&league, id) && !league.lineups[0].order.contains(id)).unwrap();
        // Sent down before day 3: he may come back for day 13.
        assert_eq!(save.swap_levels(&mut league, 0, up, down).unwrap(), Ok(()));
        assert_eq!(league.return_day.get(&down), Some(&13));
        save.close().unwrap();
        let (mut save, mut l) = Save::open(&path).unwrap();
        assert_eq!((l.day, l.return_day.clone(), &l.active, &l.lineups, &l.farm.lineups), (2, league.return_day.clone(), &league.active, &league.lineups, &league.farm.lineups));
        let other = *l.active[0].iter().find(|id| hitter(&l, id) && **id != up && !l.lineups[0].order.contains(id)).unwrap();
        while l.day < 11 {
            assert_eq!(save.swap_levels(&mut l, 0, down, other).unwrap(), Err(MoveError::TooSoon { day: 13 }), "day {}", l.day);
            assert!(save.advance_day(&mut l, 4).unwrap());
        }
        save.close().unwrap();
        let (mut save, mut l) = Save::open(&path).unwrap();
        assert_eq!(save.swap_levels(&mut l, 0, down, other).unwrap(), Err(MoveError::TooSoon { day: 13 }));
        assert!(save.advance_day(&mut l, 4).unwrap());
        // Day 12 is played: the next day is day 13, and he may come back.
        assert_eq!(l.day, 12);
        assert_eq!(save.swap_levels(&mut l, 0, down, other).unwrap(), Ok(()));
        assert!(l.active[0].contains(&down) && !l.active[0].contains(&other));
        assert_eq!((l.return_day.get(&down), l.return_day.get(&other)), (None, Some(&23)));
        assert_eq!(save.verify().unwrap().faults, Vec::<String>::new());
    }

    /// Make every insert into `table` fail, as a full disk or a lost file would.
    fn break_writes(save: &Save, table: &str) {
        save.conn.execute_batch(&format!("CREATE TEMP TRIGGER injected_failure BEFORE INSERT ON main.{table} BEGIN SELECT RAISE(ABORT, 'injected failure'); END;")).unwrap();
    }

    fn mend_writes(save: &Save) {
        save.conn.execute_batch("DROP TRIGGER injected_failure;").unwrap();
    }

    /// GitHub issues 8 (item 1) and 11 (item 4): a write that fails changes nothing, in the
    /// file or in the league in memory, and the same call made again gives what a run with
    /// no failure gives. A failure is injected at each kind of write: a day (at its first
    /// result and at its commit row), a call-up, a trade and the offseason.
    #[test]
    fn a_failed_write_can_be_done_again() {
        let threads = 2;
        let path = temp("retry");
        // A trade of one man for one that club 1 accepts. Not every league has one, so the test
        // looks for a league that does.
        let swap = |league: &League| {
            let give = |i: PlayerId, k: PlayerId| crate::trade::Offer {
                a: 0,
                b: 1,
                a_gives: vec![i],
                b_gives: vec![k],
                ..Default::default()
            };
            let floor = league.floor();
            league.clubs[0]
                .iter()
                .flat_map(|i| league.clubs[1].iter().map(move |k| give(*i, *k)))
                .find(|o| {
                    floor.answer(1, o) == crate::trade::Verdict::Yes
                        && league.clone().trade(o).is_ok()
                })
        };
        let mut league = (1..=40)
            .map(|seed| League::with_fog(seed, 2, 3, crate::scout::FogConfig::off()).unwrap())
            .find(|l| swap(l).is_some())
            .expect("a league with a one-for-one trade that club 1 accepts");
        let mut save = Save::create(&path, &league).unwrap();
        // The same league in a second file, where no write fails.
        let clean_path = path.with_file_name("clean.bbl");
        save.copy_to(&clean_path).unwrap();
        let (mut clean_save, mut clean) = Save::open(&clean_path).unwrap();
        let same = |save: &Save, league: &League, clean_save: &Save, clean: &League| {
            assert_eq!(league.digest(), clean.digest());
            assert_eq!((league.season, league.day, &league.active, &league.clubs, &league.lineups, &league.farm.lineups, &league.return_day), (clean.season, clean.day, &clean.active, &clean.clubs, &clean.lineups, &clean.farm.lineups, &clean.return_day));
            assert_eq!(save.chain(), clean_save.chain());
            assert_eq!(save.state_digest().unwrap(), clean_save.state_digest().unwrap());
        };
        let unchanged = |save: &Save, league: &League, before: &(blake3::Hash, [u8; 32], [u8; 32], League)| {
            assert_eq!((league.digest(), save.chain(), save.state_digest().unwrap()), (before.0, before.1, before.2));
            assert_eq!((league.season, league.day, &league.active, &league.clubs, &league.turn, &league.return_day, &league.people), (before.3.season, before.3.day, &before.3.active, &before.3.clubs, &before.3.turn, &before.3.return_day, &before.3.people));
        };
        let snap = |save: &Save, league: &League| (league.digest(), save.chain(), save.state_digest().unwrap(), league.clone());

        // A day: the first result cannot be written. The reviewer's case: the second call
        // must write day 1, not day 2.
        for table in ["game_result", "day_commit"] {
            let before = snap(&save, &league);
            break_writes(&save, table);
            assert!(matches!(save.advance_day(&mut league, threads), Err(SaveError::Sqlite(_))), "{table}");
            unchanged(&save, &league, &before);
            mend_writes(&save);
            assert!(save.advance_day(&mut league, threads).unwrap());
            assert!(clean_save.advance_day(&mut clean, threads).unwrap());
            assert_eq!(league.day, before.3.day + 1);
            same(&save, &league, &clean_save, &clean);
        }
        assert_eq!((league.day, league.games.len()), (2, 2));

        // A call-up: the save's log line cannot be written.
        let hitter = |id: &&PlayerId| !league.people[*id].player.role.is_pitcher();
        let (farm, active) = (league.farm_players(1), &league.active[1]);
        // The first two hitters whose exchange the rules allow (a club's only catcher must stay).
        let (up, down) = farm
            .iter()
            .filter(hitter)
            .flat_map(|u| active.iter().filter(hitter).map(move |d| (*u, *d)))
            .find(|(u, d)| league.clone().swap_levels(1, *u, *d).is_ok())
            .expect("a hitter to call up");
        let before = snap(&save, &league);
        break_writes(&save, "save_log");
        assert!(matches!(save.swap_levels(&mut league, 1, up, down), Err(SaveError::Sqlite(_))));
        unchanged(&save, &league, &before);
        // The reviewer's case: the second call must not answer "not active".
        mend_writes(&save);
        assert_eq!(save.swap_levels(&mut league, 1, up, down).unwrap(), Ok(()));
        assert_eq!(clean_save.swap_levels(&mut clean, 1, up, down).unwrap(), Ok(()));
        same(&save, &league, &clean_save, &clean);

        // A trade: its row cannot be written.
        let offer = swap(&league).expect("a one-for-one trade that club 1 accepts");
        let before = snap(&save, &league);
        break_writes(&save, "trade");
        assert!(matches!(save.trade(&mut league, &offer), Err(SaveError::Sqlite(_))));
        unchanged(&save, &league, &before);
        mend_writes(&save);
        assert!(save.trade(&mut league, &offer).unwrap().is_ok());
        assert!(clean_save.trade(&mut clean, &offer).unwrap().is_ok());
        same(&save, &league, &clean_save, &clean);

        // The offseason: the finished season's summary cannot be written.
        while save.advance_day(&mut league, threads).unwrap() {}
        while clean_save.advance_day(&mut clean, threads).unwrap() {}
        same(&save, &league, &clean_save, &clean);
        let before = snap(&save, &league);
        break_writes(&save, "season_history");
        assert!(matches!(save.offseason(&mut league, &OffConfig::default()), Err(SaveError::Sqlite(_))));
        unchanged(&save, &league, &before);
        assert!(league.season_over() && league.history.is_empty());
        mend_writes(&save);
        let rep = save.offseason(&mut league, &OffConfig::default()).unwrap();
        assert_eq!(clean_save.offseason(&mut clean, &OffConfig::default()).unwrap(), rep);
        assert_eq!((league.season, league.day), (2, 0));
        same(&save, &league, &clean_save, &clean);
        assert_eq!(save.verify().unwrap().faults, Vec::<String>::new());
        // The file opens to the league in memory.
        save.close().unwrap();
        let (_, l) = Save::open(&path).unwrap();
        assert_eq!((l.digest(), &l.people, &l.clubs, &l.farm.lineups), (league.digest(), &league.people, &league.clubs, &league.farm.lineups));
    }

    /// The faults `verify` finds after `change`, which is then undone with `undo`.
    fn faults_after(save: &Save, change: &str, undo: &str) -> Vec<String> {
        save.conn.execute_batch(change).unwrap();
        let f = save.verify().unwrap().faults;
        save.conn.execute_batch(undo).unwrap();
        assert_eq!(save.verify().unwrap().faults, Vec::<String>::new(), "the change was not undone: {change}");
        f
    }

    /// GitHub issues 8 (item 2) and 11 (item 3): a result row changed in any one field is
    /// found, and the fault names the game and the field. Every field is in the day's digest
    /// and is checked against the schedule or the log.
    #[test]
    fn verify_names_each_changed_field_of_a_result() {
        let path = temp("fields");
        let mut league = League::new(1, 2, 3).unwrap();
        let mut save = Save::create(&path, &league).unwrap();
        assert!(save.advance_day(&mut league, 2).unwrap());
        assert_eq!(save.verify().unwrap().faults, Vec::<String>::new());
        let g = league.games[0];
        assert_eq!((g.game_id, league.games.len()), (100_001, 1));
        save.conn.execute_batch("PRAGMA foreign_keys = OFF;").unwrap();
        let day_fault = "season 1 day 1: the results are not the ones the day's digest was made from";
        let cases: [(&str, &str, &str); 9] = [
            ("home = away, away = home", "home = away, away = home", "game 100001: club"),
            ("starter_away = starter_home, starter_home = starter_away", "starter_away = starter_home, starter_home = starter_away", "game 100001: the away starter is player"),
            ("innings = 3", "innings = (SELECT innings FROM keep)", "game 100001: the result has 3 innings"),
            ("runs_home = runs_home + 1", "runs_home = runs_home - 1", "game 100001: the result is"),
            ("runs_away = runs_away + 1", "runs_away = runs_away - 1", "game 100001: the result is"),
            ("playoff = 1", "playoff = 0", "game 100001: the playoff mark does not fit"),
            ("log_bytes = log_bytes + 1", "log_bytes = log_bytes - 1", "game 100001: the log has"),
            ("day = 2", "day = 1", "game 100001: played on day 2, the schedule has day 1"),
            ("digest = zeroblob(32)", "digest = (SELECT digest FROM keep)", "game 100001: the log is not the game of the result"),
        ];
        // The same matchup can go to extras as playing conditions change.
        assert!(g.innings >= 9);
        save.conn.execute_batch("CREATE TEMP TABLE keep AS SELECT digest, innings FROM game_result WHERE game_id = 100001;").unwrap();
        for (change, undo, want) in cases {
            let f = faults_after(&save, &format!("UPDATE game_result SET {change} WHERE game_id = 100001;"), &format!("UPDATE game_result SET {undo} WHERE game_id = 100001;"));
            assert!(f.iter().any(|x| x.starts_with(want)), "{change}: {f:?}");
            assert!(f.iter().any(|x| x == day_fault), "{change} is not in the day's digest: {f:?}");
        }
        // The reviewer's case: the two clubs and their starters changed about, the innings
        // made three. The win would go to the other club.
        let f = faults_after(
            &save,
            "UPDATE game_result SET home = away, away = home, starter_away = starter_home, starter_home = starter_away, innings = 3 WHERE game_id = 100001;",
            "UPDATE game_result SET home = away, away = home, starter_away = starter_home, starter_home = starter_away, innings = (SELECT innings FROM keep) WHERE game_id = 100001;",
        );
        assert!(f.len() >= 4, "{f:?}");
        // A game that is not on the schedule, and a scheduled game with no result.
        let f = faults_after(&save, "UPDATE game_result SET game_id = 100009 WHERE game_id = 100001; UPDATE game_log SET game_id = 100009 WHERE game_id = 100001;", "UPDATE game_result SET game_id = 100001 WHERE game_id = 100009; UPDATE game_log SET game_id = 100001 WHERE game_id = 100009;");
        assert!(f.iter().any(|x| x == "game 100009 is not on the schedule") && f.iter().any(|x| x.contains("1 games of played days have no result (the first is game 100001)")) && f.iter().any(|x| x.contains("its log is the log of game 100001")), "{f:?}");
        // The log of another game of the same clubs.
        assert!(save.advance_day(&mut league, 2).unwrap());
        let f = faults_after(&save, "CREATE TEMP TABLE keep_log AS SELECT log FROM game_log WHERE game_id = 100001; UPDATE game_log SET log = (SELECT log FROM game_log WHERE game_id = 100002) WHERE game_id = 100001;", "UPDATE game_log SET log = (SELECT log FROM keep_log) WHERE game_id = 100001;");
        assert!(f.iter().any(|x| x == "game 100001: the log is not the game of the result"), "{f:?}");
    }

    /// GitHub issues 8 (item 2) and 11 (item 3): where the league stands is checked against
    /// what is committed, a missing chain link is found, and a sealed table changed outside
    /// the game is named.
    #[test]
    fn verify_checks_the_state_and_every_sealed_table() {
        let path = temp("state");
        let league = League::new(1, 2, 3).unwrap();
        let save = Save::create(&path, &league).unwrap();
        assert_eq!(save.verify().unwrap().faults, Vec::<String>::new());
        save.conn.execute_batch("PRAGMA foreign_keys = OFF;").unwrap();
        let has = |f: &[String], want: &str| f.iter().any(|x| x.contains(want));
        // The reviewer's case: day 1 in a file with no committed day.
        let f = faults_after(&save, "UPDATE league_state SET day = 1;", "UPDATE league_state SET day = 0;");
        assert!(has(&f, "the league is at season 1 day 1, the last committed day is season 1 day 0") && has(&f, "the table league_state is not as the last commit sealed it"), "{f:?}");
        // The reviewer's case: no chain link at all, and a changed player.
        save.conn.execute_batch("CREATE TEMP TABLE keep_commit AS SELECT * FROM day_commit; CREATE TEMP TABLE keep_attr AS SELECT * FROM player_attr;").unwrap();
        let f = faults_after(
            &save,
            "DELETE FROM day_commit; UPDATE player_attr SET attrs = (SELECT attrs FROM player_attr ORDER BY player_id LIMIT 1) WHERE player_id = (SELECT MAX(id) FROM player);",
            "INSERT INTO day_commit SELECT * FROM keep_commit; DELETE FROM player_attr; INSERT INTO player_attr SELECT * FROM keep_attr;",
        );
        assert!(has(&f, "the save has no committed day") && has(&f, "season 1 has no first link in the chain") && has(&f, "the last chain digest is not the one in use") && has(&f, "the table player_attr is not as the last commit sealed it"), "{f:?}");
        // Each sealed table, changed in one row.
        let changes: [(&str, &str, &str, &str); 12] = [
            ("roster_slot", "UPDATE roster_slot SET level = 'farm' WHERE player_id = (SELECT MIN(player_id) FROM roster_slot WHERE level = 'active');", "", "has 25 players on its active roster"),
            ("team_orders", "UPDATE team_orders SET orders = (SELECT orders FROM team_orders WHERE team_id = 1) WHERE team_id = 0;", "", "club 0's lineup names player"),
            ("team_orders", "UPDATE team_orders SET farm_orders = orders WHERE team_id = 0;", "", "club 0's farm lineup names player"),
            ("schedule_game", "UPDATE schedule_game SET day = day + 1 WHERE game_id = 100003;", "", ""),
            ("schedule_series", "UPDATE schedule_series SET games = 4 WHERE id = 0;", "", ""),
            ("schedule_info", "UPDATE schedule_info SET days = days + 1 WHERE farm = 0;", "", ""),
            ("team", "UPDATE team SET city = 'Elsewhere' WHERE id = 0;", "", ""),
            ("league_config", "UPDATE league_config SET value = 99 WHERE key = 'clubs';", "", "the league's settings give 99 clubs, the team table has 2"),
            ("player", "UPDATE player SET family = 'Changed' WHERE id = (SELECT MIN(id) FROM player);", "", "his columns are not those of his stored identity"),
            ("contract", "UPDATE contract SET salary = salary + 1 WHERE player_id = (SELECT MIN(player_id) FROM contract);", "", ""),
            ("gm_state", "UPDATE gm_state SET mode = (mode + 1) % 3 WHERE team_id = 0;", "", ""),
            ("exposure", "UPDATE exposure SET big = big + 1 WHERE player_id = (SELECT MIN(player_id) FROM exposure);", "", ""),
        ];
        for (table, change, _, also) in changes {
            save.conn.execute_batch(&format!("CREATE TEMP TABLE keep_x AS SELECT * FROM {table};")).unwrap();
            let f = faults_after(&save, change, &format!("DELETE FROM {table}; INSERT INTO {table} SELECT * FROM keep_x; DROP TABLE keep_x;"));
            assert!(has(&f, &format!("the table {table}")) && has(&f, "is not as the last commit sealed it"), "{table}: {f:?}");
            assert!(also.is_empty() || has(&f, also), "{table}: {f:?}");
        }
        // A seal taken away is a fault too.
        save.conn.execute_batch("CREATE TEMP TABLE keep_seal AS SELECT * FROM seal;").unwrap();
        let f = faults_after(&save, "DELETE FROM seal WHERE part = 'team';", "DELETE FROM seal; INSERT INTO seal SELECT * FROM keep_seal;");
        assert!(has(&f, "the table team has no seal"), "{f:?}");
    }

    /// GitHub issues 8 (items 2 and 4) and 11 (items 3 and 7): the playoff state is checked
    /// against the series and the results; a game list that cannot be read, a player with no
    /// attributes row and a result with no log are reported by name when the file is opened,
    /// before anything is rebuilt; and no call-up is made after the season.
    #[test]
    fn the_playoffs_and_missing_rows_are_checked() {
        let path = temp("playoffs");
        let mut league = League::new(1, 2, 3).unwrap();
        // A farm rotation set by hand: the orders are state, and the file keeps them.
        league.farm.lineups[1].rotation.rotate_left(2);
        let mut save = Save::create(&path, &league).unwrap();
        while save.advance_day(&mut league, 2).unwrap() {}
        let champion = league.playoffs.as_ref().unwrap().champion.unwrap();
        assert_eq!(save.verify().unwrap().faults, Vec::<String>::new());
        // The season is over: the rosters are the offseason's.
        let (up, down) = (league.farm_players(0)[0], league.active[0][0]);
        assert_eq!(save.swap_levels(&mut league, 0, up, down).unwrap(), Err(MoveError::SeasonOver));
        save.conn.execute_batch("PRAGMA foreign_keys = OFF;").unwrap();
        let has = |f: &[String], want: &str| f.iter().any(|x| x.contains(want));
        let f = faults_after(&save, "UPDATE playoff_series SET wins_high = wins_high + 1;", "UPDATE playoff_series SET wins_high = wins_high - 1;");
        assert!(has(&f, "season 1 playoff series 0:") && has(&f, "the results give") && has(&f, "the table playoff_series of season 1 is not as the last commit sealed it"), "{f:?}");
        let f = faults_after(&save, &format!("UPDATE league_state SET champion = {};", 1 - champion), &format!("UPDATE league_state SET champion = {champion};"));
        assert!(has(&f, "the champion is") && has(&f, "the results are not the ones the day's digest was made from"), "{f:?}");
        let f = faults_after(&save, "UPDATE league_state SET playoff_stage = 3;", "UPDATE league_state SET playoff_stage = 2;");
        assert!(has(&f, "the league is at playoff stage 3"), "{f:?}");
        // A playoff game moved to the other park.
        let id: u32 = save.conn.query_row("SELECT MIN(game_id) FROM game_result WHERE playoff = 1", [], |r| r.get(0)).unwrap();
        assert_eq!(id, 110_000);
        let f = faults_after(&save, "UPDATE game_result SET home = away, away = home WHERE game_id = 110000;", "UPDATE game_result SET home = away, away = home WHERE game_id = 110000;");
        assert!(has(&f, "playoff game 110000: club") && has(&f, "but game 1 of its series is"), "{f:?}");
        // A game list that cannot be read: a fault for verify, and the file does not open.
        save.conn.execute_batch("CREATE TEMP TABLE keep_games AS SELECT games FROM playoff_series;").unwrap();
        let f = faults_after(&save, "UPDATE playoff_series SET games = games || ',x7';", "UPDATE playoff_series SET games = (SELECT games FROM keep_games);");
        assert!(has(&f, "season 1: the game list of playoff series 0 cannot be read"), "{f:?}");
        save.close().unwrap();

        // Each kind of damage on its own copy of the file: opening names what is missing.
        let (save, l) = Save::open(&path).unwrap();
        assert_eq!(l.farm.lineups, league.farm.lineups);
        assert_ne!(l.farm.lineups[1].rotation, crate::farm::farm_lineups(&l.people, &l.clubs, &l.active, &crate::value::ValueModel::first()).unwrap()[1].rotation);
        let farm_player = l.farm.lineups[0].order[0];
        let damaged = |name: &str, change: &str| -> String {
            let copy = path.with_file_name(name);
            save.copy_to(&copy).unwrap();
            let raw = Connection::open(&copy).unwrap();
            raw.execute_batch(change).unwrap();
            drop(raw);
            match Save::open(&copy) {
                Err(SaveError::Damaged(why)) => why,
                Err(e) => panic!("{name}: {e}"),
                Ok(_) => panic!("{name}: the damaged file opened"),
            }
        };
        assert_eq!(damaged("no-attr.bbl", &format!("DELETE FROM player_attr WHERE player_id = {farm_player};")), format!("player {farm_player} has no attributes row"));
        assert_eq!(damaged("no-blueprint.bbl", &format!("DELETE FROM player_blueprint WHERE player_id = {farm_player};")), format!("player {farm_player} has no blueprint row"));
        assert_eq!(damaged("no-log.bbl", "DELETE FROM game_log WHERE game_id = 100002;"), "game 100002 has no log");
        assert_eq!(damaged("games.bbl", "UPDATE playoff_series SET games = 'x';"), "the game list of playoff series 0 cannot be read");
        assert_eq!(damaged("tie.bbl", "UPDATE game_result SET runs_home = runs_away WHERE game_id = 100001;"), "game 100001 has no winner");
        assert!(damaged("slot.bbl", &format!("PRAGMA foreign_keys = OFF; UPDATE player SET left_season = 1 WHERE id = {farm_player};")).contains(&format!("names player {farm_player}")));
        // A file that is not there is not made.
        let missing = path.with_file_name("missing.bbl");
        assert!(Save::open(&missing).is_err() && !missing.exists());
    }

    /// Trades are saved (league-spec §7.4): the CPU clubs' trades of the first week, made
    /// in the day runner, and a two-for-one trade made by hand with its cut and its
    /// signing. The file is closed and opened; what was rebuilt is what was in memory.
    #[test]
    fn traded_picks_are_saved() {
        use crate::trade::Offer;
        let pick = |round, club| Pick { round, club };
        for (ids, picks, text) in [
            (vec![12, 45], vec![], "12,45"),
            (vec![12], vec![pick(0, 3)], "12,p3-0"),
            (vec![], vec![pick(4, 29), pick(1, 0)], "p29-4,p0-1"),
            (vec![], vec![], ""),
        ] {
            assert_eq!(goods_text(&ids, &picks), text);
            assert_eq!(goods_from(text).unwrap(), (ids, picks));
        }
        for bad in ["p", "p3", "p3-", "px-1", "12;p3-0", "3-0"] {
            assert!(
                matches!(goods_from(bad), Err(SaveError::Damaged(_))),
                "{bad}"
            );
        }

        let path = temp("picks");
        let mut league = League::with_fog(5, 4, 6, crate::scout::FogConfig::off()).unwrap();
        let mut save = Save::create(&path, &league).unwrap();
        // The other club gives a man of little worth for a first-round pick.
        let offer = {
            let floor = league.floor();
            let men = league.clubs[1].iter().map(|id| Offer {
                a: 0,
                b: 1,
                a_picks: vec![pick(0, 0)],
                b_gives: vec![*id],
                ..Offer::default()
            });
            men.into_iter()
                .find(|o| {
                    floor.answer(1, o) == crate::trade::Verdict::Yes
                        && league.clone().trade(o).is_ok()
                })
                .expect("nobody of club 1 is for sale for a pick")
        };
        save.trade(&mut league, &offer).unwrap().unwrap();
        save.close().unwrap();
        let (save, back) = Save::open(&path).unwrap();
        assert_eq!(
            (back.trades.last().unwrap(), back.digest()),
            (league.trades.last().unwrap(), league.digest())
        );
        assert_eq!(back.moved_picks(), BTreeMap::from([(pick(0, 0), 1)]));
        assert_eq!((back.picks_of(0).len(), back.picks_of(1).len()), (4, 6));
        assert_eq!(save.verify().unwrap().faults, Vec::<String>::new());
        let table =
            crate::export::csv(&save, &back, 1, crate::export::Table::Transactions).unwrap();
        let (a, b) = (&back.teams[0].abbr, &back.teams[1].abbr);
        let row = format!("1,0,trade,,{a} 1st-round pick,{a},{b}");
        assert!(table.lines().any(|l| l == row), "{table}");
    }

    #[test]
    fn trades_are_saved() {
        let path = temp("trade");
        let mut league = crate::trade::tests::trading_league();
        let mut save = Save::create(&path, &league).unwrap();
        assert!(save.advance_day(&mut league, 4).unwrap());
        let cpu = league.trades.len();
        assert!(cpu > 0, "the CPU clubs made no trade in the first week");
        // One club sends two pitchers for one, so the other must cut a man. That club must say
        // yes to an offer by hand. The cheapest pitchers come first.
        let pitchers: Vec<Vec<PlayerId>> = league
            .clubs
            .iter()
            .map(|club| {
                let pitcher = |id: &PlayerId| league.people[id].player.role.is_pitcher();
                let mut v: Vec<PlayerId> = club.iter().copied().filter(pitcher).collect();
                v.sort_by_key(|id| (league.books.contracts[id].salary, *id));
                v
            })
            .collect();
        let offer = {
            let (n, floor) = (pitchers.len(), league.floor());
            (0..n)
                .flat_map(|a| (0..n).filter(move |b| *b != a).map(move |b| (a, b)))
                .flat_map(|(a, b)| {
                    let (mine, theirs) = (&pitchers[a], &pitchers[b]);
                    let pairs = (1..mine.len()).flat_map(|i| (0..i).map(move |k| (i, k)));
                    pairs.flat_map(move |(i, k)| {
                        theirs.iter().map(move |one| crate::trade::Offer {
                            a: a as TeamId,
                            b: b as TeamId,
                            a_gives: vec![mine[i], mine[k]],
                            b_gives: vec![*one],
                            ..crate::trade::Offer::default()
                        })
                    })
                })
                .find(|o| floor.answer(o.b, o) == crate::trade::Verdict::Yes)
                .expect("no club takes two pitchers for one")
        };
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
        assert!(!league.pool_since.is_empty(), "a cut in midseason is listed");
        assert_eq!(l.pool_since, league.pool_since);
        assert_eq!(l.free_agents, league.free_agents);
        assert_eq!(l.farm, league.farm);
        assert_eq!(l.digest(), league.digest());
        assert_eq!(save.verify().unwrap().faults, Vec::<String>::new());
        // The two leagues play the same next day.
        assert!(save.advance_day(&mut l, 4).unwrap());
        assert!(league.play_day(4).unwrap());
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
        save.conn.execute("UPDATE game_result SET runs_home = runs_home + 1 WHERE game_id = 100001", []).unwrap();
        let f = save.verify().unwrap().faults;
        assert!(f.iter().any(|x| x.contains("day 1")), "{f:?}");
        save.conn.execute("UPDATE game_result SET runs_home = runs_home - 1 WHERE game_id = 100001", []).unwrap();
        // Game 1 gets game 2's log.
        save.conn.execute("UPDATE game_log SET log = (SELECT log FROM game_log WHERE game_id = 100002) WHERE game_id = 100001", []).unwrap();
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

    /// The hundred years before Season 1 stay in the save, are sealed, and serve other leagues.
    #[test]
    fn a_history_is_kept_checked_and_used_again() {
        let path = temp("history");
        let league = League::new(9, 30, 162).unwrap();
        let history = History::generate(9);
        let save = Save::create_with(&path, &league, Some(&history)).unwrap();
        save.close().unwrap();
        let (mut save, reopened) = Save::open(&path).unwrap();
        assert_eq!(reopened.digest(), league.digest()); // It changes nothing in the league.
        assert!(save.verify().unwrap().faults.is_empty());
        let told = save.history().unwrap().unwrap();
        assert_eq!(
            told,
            history
                .clone()
                .with(&history.cast(&league).unwrap())
                .unwrap()
        );
        assert!(matches!(
            save.add_history(&league, &history),
            Err(SaveError::HasHistory)
        ));
        // What it hands on has none of this league's players.
        let bytes = save.history_file().unwrap().unwrap();
        assert_eq!(History::decode(&bytes).unwrap(), history);

        let second = path.with_file_name("second.bbl");
        let other = League::new(10, 30, 162).unwrap();
        let mut without = Save::create(&second, &other).unwrap();
        assert!(!without.has_history().unwrap() && without.history().unwrap().is_none());
        without
            .add_history(&other, &History::decode(&bytes).unwrap())
            .unwrap();
        assert!(without.verify().unwrap().faults.is_empty());
        let again = without.history().unwrap().unwrap();
        assert_eq!(again.seasons, told.seasons);
        assert_ne!(again.people, told.people);

        for change in [
            "UPDATE chronicle SET body = x'00' WHERE part = 'cast'",
            "DELETE FROM chronicle WHERE part = 'history'",
        ] {
            let copy = path.with_file_name("changed.bbl");
            let _ = std::fs::remove_file(&copy);
            save.conn
                .execute("VACUUM INTO ?1", [copy.to_str().unwrap()])
                .unwrap();
            let c = Connection::open(&copy).unwrap();
            c.execute_batch(change).unwrap();
            drop(c);
            let found = match Save::open(&copy) {
                Err(_) => true,
                Ok((s, _)) => !s.verify().unwrap().faults.is_empty(),
            };
            assert!(found, "{change}");
        }
    }

    /// A trade made by hand needs a yes from the other club (review finding 3).
    #[test]
    fn a_trade_by_hand_needs_the_other_clubs_yes() {
        use crate::trade::{Offer, Reject, Verdict};
        let path = temp("hand_trade");
        let mut league = League::new(3, 4, 12).unwrap();
        let mut save = Save::create(&path, &league).unwrap();
        let (o, reject) = league.clubs[2]
            .iter()
            .flat_map(|&a_id| {
                league.clubs[3].iter().map(move |&b_id| Offer {
                    a: 2,
                    b: 3,
                    a_gives: vec![a_id],
                    b_gives: vec![b_id],
                    ..Offer::default()
                })
            })
            .filter_map(|o| match league.floor().answer(3, &o) {
                Verdict::No(r) if league.floor().legal(&o).is_ok() => Some((o, r)),
                _ => None,
            })
            .min_by_key(|(_, r)| if *r == Reject::BadContract { 0 } else { 1 })
            .expect("expected a legal offer rejected by club 3");
        let chain = save.state_digest().unwrap();
        assert_eq!(save.trade(&mut league, &o).unwrap(), Err(reject));
        assert!(league.trades.is_empty());
        assert_eq!(save.state_digest().unwrap(), chain);
        save.close().unwrap();
        std::fs::remove_file(&path).ok();
    }

    /// All of the fog's numbers are in the save, so a reloaded league decides as the
    /// original did (review finding 7).
    #[test]
    fn the_fog_numbers_survive_a_reload() {
        let path = temp("fog_numbers");
        let fog = crate::scout::FogConfig { own: 0.2, big: 5.5, ..Default::default() };
        let league = League::with_fog(5, 4, 12, fog).unwrap();
        let save = Save::create(&path, &league).unwrap();
        save.close().unwrap();
        let (save, mut l) = Save::open(&path).unwrap();
        assert_eq!(l.fog, fog);
        assert_eq!(l.digest(), league.digest());
        assert_eq!(save.verify().unwrap().faults, Vec::<String>::new());
        let mut original = league.clone();
        assert_eq!(l.cpu_trades(), original.cpu_trades());
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn difficulty_presets_survive_reload_and_old_saves_default_to_normal() {
        use crate::scout::{Difficulty, FogConfig};
        for diff in Difficulty::ALL {
            let path = temp(&format!("difficulty_{}", diff as u8));
            let league = League::with_fog(5, 4, 12, diff.fog()).unwrap();
            let save = Save::create(&path, &league).unwrap();
            save.close().unwrap();
            let (save, reloaded) = Save::open(&path).unwrap();
            assert_eq!(reloaded.fog, diff.fog());
            assert_eq!(reloaded.digest(), league.digest());
            assert_eq!(save.verify().unwrap().faults, Vec::<String>::new());
            save.close().unwrap();
            std::fs::remove_file(&path).ok();
        }
        // Simulate an older save written before `fog_*` keys existed in `league_config`.
        let path = temp("difficulty_legacy_fog");
        let league = League::with_fog(5, 4, 12, Difficulty::Hard.fog()).unwrap();
        let save = Save::create(&path, &league).unwrap();
        save.conn
            .execute_batch("DELETE FROM league_config WHERE key LIKE 'fog_%';")
            .unwrap();
        let tx = save.conn.unchecked_transaction().unwrap();
        seal(&tx, league.season).unwrap();
        tx.commit().unwrap();
        save.close().unwrap();
        let (save, reloaded) = Save::open(&path).unwrap();
        assert_eq!(reloaded.fog, FogConfig::default());
        assert_eq!(save.verify().unwrap().faults, Vec::<String>::new());
        save.close().unwrap();
        std::fs::remove_file(&path).ok();
    }

    /// A new league keeps how far its clubs differ in teaching. One from before that (#966) has
    /// clubs that all teach alike, and so has a league with the number set to 0.
    #[test]
    fn only_a_new_league_has_clubs_that_teach_better_than_others() {
        let path = temp("teaching");
        let league = League::new(5, 4, 12).unwrap();
        assert!(league.teaching().iter().any(|level| *level != 0));
        let mut save = Save::create(&path, &league).unwrap();
        let owned = league.teaching().iter().position(|x| *x != 0).unwrap() as TeamId;
        save.set_my_club(owned).unwrap();
        save.close().unwrap();
        let (save, l) = Save::open(&path).unwrap();
        assert_eq!((l.dev, l.digest()), (league.dev, league.digest()));
        assert_eq!(l.teaching()[usize::from(owned)], 0);
        assert!(l.teaching().iter().any(|level| *level != 0));

        let old = format!("DELETE FROM league_config WHERE key = '{CLUB_SPREAD}';");
        save.conn.execute_batch(&old).unwrap();
        let tx = save.conn.unchecked_transaction().unwrap();
        seal(&tx, league.season).unwrap();
        tx.commit().unwrap();
        save.close().unwrap();
        let (save, l) = Save::open(&path).unwrap();
        assert_eq!(l.dev.club_spread, 0.0);
        assert_eq!(l.teaching(), [0; 4]);
        assert_eq!(save.verify().unwrap().faults, Vec::<String>::new());
        save.close().unwrap();
        std::fs::remove_file(&path).ok();
    }

    /// Trades made before a league is saved are in the save (review finding 10).
    #[test]
    fn a_trade_before_the_save_is_kept() {
        let path = temp("preseason_trade");
        let (league, made) = (1..=30u64)
            .find_map(|seed| {
                let mut l = League::new(seed, 4, 12).unwrap();
                let made = l.cpu_trades();
                (!made.is_empty()).then_some((l, made))
            })
            .expect("expected a seed with at least one preseason CPU trade");
        let save = Save::create(&path, &league).unwrap();
        assert_eq!(save.verify().unwrap().faults, Vec::<String>::new());
        save.close().unwrap();
        let (mut save, l) = Save::open(&path).unwrap();
        assert_eq!(l.trades, made);
        assert_eq!(l.trades, league.trades);
        // Playing on writes the day's own trades after them, and the file still verifies.
        let mut l = l;
        assert!(save.advance_day(&mut l, 2).unwrap());
        assert_eq!(save.verify().unwrap().faults, Vec::<String>::new());
        save.close().unwrap();
        let (_, again) = Save::open(&path).unwrap();
        assert_eq!(again.trades, l.trades);
        assert!(again.trades.starts_with(&made));
        // A league saved at the start and played on writes the same trades.
        let mut kept = league.clone();
        let path2 = temp("preseason_trade_b");
        let mut save2 = Save::create(&path2, &kept).unwrap();
        assert!(save2.advance_day(&mut kept, 2).unwrap());
        save2.close().unwrap();
        let (_, back) = Save::open(&path2).unwrap();
        assert_eq!(back.trades, kept.trades);
        assert!(back.trades.starts_with(&made));
    }

    /// A table changed outside the program is not blessed by the next commit: a day, a trade
    /// or a roster move refuses to write over it, and verify checks the books from the tables
    /// (review finding 11).
    #[test]
    fn a_commit_does_not_seal_a_damaged_table() {
        let path = temp("damaged_seal");
        let mut league = League::new(3, 4, 12).unwrap();
        let p0 = league.clubs[0][0];
        let p1 = league.clubs[0][1];
        let old_salary = league.books.contracts[&p0].salary;
        let farm_p = league
            .farm_players(0)
            .into_iter()
            .find(|id| league.people[id].player.role.is_pitcher())
            .unwrap();
        let active_p = *league.active[0]
            .iter()
            .find(|id| league.people[id].player.role.is_pitcher())
            .unwrap();
        let mut save = Save::create(&path, &league).unwrap();
        assert_eq!(save.verify().unwrap().faults, Vec::<String>::new());
        let over_cap = league.money.cap + 100;
        save.conn
            .execute(
                &format!("UPDATE contract SET salary = {over_cap} WHERE player_id = {p0}"),
                [],
            )
            .unwrap();
        let f = save.verify().unwrap().faults;
        assert!(f.iter().any(|x| x.contains("the table contract is not as the last commit sealed it")), "{f:?}");
        // The books are checked on their own: the payroll is over the cap, whatever the seal says.
        assert!(f.iter().any(|x| x.contains("payroll") && x.contains("over the cap")), "{f:?}");
        let chain = save.state_digest().unwrap();
        let before = league.clone();
        assert!(matches!(save.advance_day(&mut league, 2), Err(SaveError::Damaged(_))));
        assert_eq!(league.day, before.day);
        assert_eq!(save.state_digest().unwrap(), chain);
        assert!(matches!(
            save.swap_levels(&mut league, 0, farm_p, active_p),
            Err(SaveError::Damaged(_))
        ));
        let f = save.verify().unwrap().faults;
        assert!(f.iter().any(|x| x.contains("the table contract is not as the last commit sealed it")), "still found: {f:?}");
        // A contract of a player on no club, and a club player with none, are faults.
        save.conn
            .execute(
                &format!("UPDATE contract SET salary = {old_salary} WHERE player_id = {p0}"),
                [],
            )
            .unwrap();
        save.conn
            .execute(&format!("DELETE FROM contract WHERE player_id = {p1}"), [])
            .unwrap();
        let f = save.verify().unwrap().faults;
        assert!(
            f.iter()
                .any(|x| x.contains(&format!("player {p1} is on a club and has no contract"))),
            "{f:?}"
        );
        std::fs::remove_file(&path).ok();
    }

    /// The owner's winter is made in steps, with the file closed and opened between them, and
    /// starts the season that the last step showed.
    #[test]
    fn the_winters_choices_are_saved_and_final() {
        let cfg = OffConfig::default();
        let path = temp("winter");
        let mut league = League::new(23, 2, 1).unwrap();
        let mut save = Save::create(&path, &league).unwrap();
        let none = WinterPlan {
            keep: Some(BTreeMap::new()),
            ..WinterPlan::default()
        };
        assert!(save.set_winter(&mut league, 1, none.clone(), &cfg).is_err());
        while save.advance_day(&mut league, 4).unwrap() {}
        assert!(
            save.set_winter(&mut league, 1, WinterPlan::default(), &cfg)
                .is_err()
        );

        let awaiting = |l: &League| l.winter(1, &cfg).unwrap().1.awaiting.unwrap();
        let cheapest =
            |asks: &[(PlayerId, u32, u8)]| *asks.iter().min_by_key(|a| (a.1, a.0)).unwrap();
        let (kept, _, years) = cheapest(&awaiting(&league).asks);
        // What the rules refuse is not written.
        let chain = save.state_digest().unwrap();
        let wrong = WinterPlan {
            keep: Some(BTreeMap::from([(kept, years + 1)])),
            ..WinterPlan::default()
        };
        assert_eq!(
            save.set_winter(&mut league, 1, wrong, &cfg).unwrap(),
            [kept]
        );
        assert_eq!(save.state_digest().unwrap(), chain);
        // The four cheapest players stay, so the club has nearly all of its places filled.
        let mut asks = awaiting(&league).asks;
        asks.sort_by_key(|a| (a.1, a.0));
        let mut plan = WinterPlan {
            keep: Some(asks.iter().take(4).map(|a| (a.0, a.2)).collect()),
            ..WinterPlan::default()
        };
        assert!(
            save.set_winter(&mut league, 1, plan.clone(), &cfg)
                .unwrap()
                .is_empty()
        );
        save.close().unwrap();

        let (mut save, mut league) = Save::open(&path).unwrap();
        assert_eq!(league.offices[&1].winter, plan);
        assert_eq!(save.verify().unwrap().faults, Vec::<String>::new());
        // A step that is over stays as it is, and so does the draft that followed it.
        assert!(save.set_winter(&mut league, 1, none, &cfg).is_err());
        let (orders, fog) = (league.offices[&1].clone(), league.fog);
        assert!(save.set_office(&mut league, 1, orders, fog).is_err());
        let (wanted, salary, _) = cheapest(&awaiting(&league).asks);
        plan.offers.push(BTreeMap::from([(wanted, (salary, 1))]));
        plan.offers
            .resize(league.money.fa_rounds as usize, BTreeMap::new());
        // The last cuts come after the last round.
        let mut early = plan.clone();
        early.offers.pop();
        early.cuts = Some(BTreeSet::new());
        assert!(save.set_winter(&mut league, 1, early, &cfg).is_err());
        assert!(
            save.set_winter(&mut league, 1, plan.clone(), &cfg)
                .unwrap()
                .is_empty()
        );
        save.close().unwrap();

        let (mut save, mut league) = Save::open(&path).unwrap();
        assert_eq!(league.offices[&1].winter, plan);
        let (before, rep) = league.winter(1, &cfg).unwrap();
        assert_eq!(rep.awaiting.unwrap().step, WinterStep::Cuts);
        // The last ones on the list go, of the kind that the club has more of.
        let club = &before.clubs[1];
        let kind = |pitcher: bool| {
            let of_kind = |id: &&PlayerId| before.people[id].player.role.is_pitcher() == pitcher;
            club.iter().filter(of_kind).copied().collect::<Vec<_>>()
        };
        let (pitchers, hitters) = (kind(true), kind(false));
        let more = if pitchers.len() > hitters.len() {
            pitchers
        } else {
            hitters
        };
        let over = club.len().saturating_sub(cfg.club_size).max(1);
        let cuts: BTreeSet<PlayerId> = more.into_iter().rev().take(over).collect();
        plan.cuts = Some(cuts.clone());
        let refused = save.set_winter(&mut league, 1, plan.clone(), &cfg);
        assert!(refused.unwrap().is_empty());
        save.close().unwrap();

        let (mut save, mut league) = Save::open(&path).unwrap();
        assert_eq!(league.offices[&1].winter, plan);
        assert_eq!(save.verify().unwrap().faults, Vec::<String>::new());
        plan.cuts = Some(BTreeSet::new());
        assert!(save.set_winter(&mut league, 1, plan, &cfg).is_err());
        let (shown, rep) = league.winter(1, &cfg).unwrap();
        assert!(cuts.iter().all(|id| rep.cut.contains(&(1, *id))));
        assert!(rep.awaiting.is_none());
        save.offseason(&mut league, &cfg).unwrap();
        save.close().unwrap();
        let (save, league) = Save::open(&path).unwrap();
        assert_eq!(
            (league.season, &league.clubs, &league.books),
            (2, &shown.clubs, &shown.books)
        );
        assert!(
            league
                .offices
                .get(&1)
                .is_none_or(|o| o.winter == WinterPlan::default())
        );
        assert_eq!(save.verify().unwrap().faults, Vec::<String>::new());
    }

    /// The switches of the winter's jobs stay in the save, and so does a step that the assistant
    /// did. The owner cannot make a choice of a job that he gave away.
    #[test]
    fn the_assistants_winter_is_a_saved_choice() {
        let cfg = OffConfig::default();
        let path = temp("assistant_winter");
        let mut league = League::new(23, 2, 1).unwrap();
        let mut save = Save::create(&path, &league).unwrap();
        while save.advance_day(&mut league, 4).unwrap() {}
        let orders = crate::offseason::Office {
            auto_contracts: true,
            auto_signings: true,
            ..Default::default()
        };
        let fog = league.fog;
        save.set_office(&mut league, 1, orders.clone(), fog)
            .unwrap();
        let mine = WinterPlan {
            keep: Some(BTreeMap::new()),
            ..WinterPlan::default()
        };
        assert!(save.set_winter(&mut league, 1, mine, &cfg).is_err());
        let mut plan = WinterPlan {
            assistant_kept: true,
            ..WinterPlan::default()
        };
        assert!(league.trade_window_open());
        let refused = save.set_winter(&mut league, 1, plan.clone(), &cfg);
        assert!(refused.unwrap().is_empty());
        save.close().unwrap();

        let (mut save, mut league) = Save::open(&path).unwrap();
        assert_eq!(league.offices[&1].winter, plan);
        assert!(!league.trade_window_open());
        assert_eq!(save.verify().unwrap().faults, Vec::<String>::new());
        let now = |l: &League| l.winter(1, &cfg).unwrap().1.awaiting.map(|a| a.step);
        assert_eq!(now(&league), Some(WinterStep::Cuts));
        assert!(save.set_office(&mut league, 1, orders, fog).is_err());
        let mut offers = plan.clone();
        offers.offers.push(BTreeMap::new());
        assert!(save.set_winter(&mut league, 1, offers, &cfg).is_err());
        plan.cuts = Some(BTreeSet::new());
        let refused = save.set_winter(&mut league, 1, plan, &cfg);
        assert!(refused.unwrap().is_empty());
        assert_eq!(now(&league), None);
        save.offseason(&mut league, &cfg).unwrap();
        save.close().unwrap();
        // The switches stay for the next winter, and the choices of this one are gone.
        let (save, league) = Save::open(&path).unwrap();
        let office = &league.offices[&1];
        assert!(office.auto_contracts && office.auto_signings && !office.auto_cuts);
        assert_eq!(office.winter, WinterPlan::default());
        assert_eq!(save.verify().unwrap().faults, Vec::<String>::new());
    }

    /// Each club has the manager its league drew. A new one stays with the club, and the last
    /// day's game can still be built again with the one who managed it.
    #[test]
    fn a_new_manager_is_saved_and_the_last_game_keeps_the_old_one() {
        let path = temp("manager");
        let mut league = League::new(6, 2, 3).unwrap();
        let drawn = crate::gm::managers(league.seeds.stream(), 2);
        assert_eq!(league.managers, drawn);
        assert_ne!(
            crate::gm::managers(1, 30),
            crate::gm::managers(2, 30),
            "leagues differ"
        );
        let mut save = Save::create(&path, &league).unwrap();
        assert!(save.advance_day(&mut league, 4).unwrap());
        assert!(
            save.hire_manager(&mut league, 2, Wanted::Style(Style::Balanced))
                .is_err()
        );
        let [first, second] = [1, 2].map(|k| Style::ALL[(drawn[0] as usize + k) % 7]);
        save.hire_manager(&mut league, 0, Wanted::Style(first))
            .unwrap();
        save.hire_manager(&mut league, 0, Wanted::Style(second))
            .unwrap();
        save.close().unwrap();

        let (mut save, mut l) = Save::open(&path).unwrap();
        assert_eq!(l.managers, [second, drawn[1]]);
        assert_eq!(l.digest(), league.digest());
        let mut played = l.clone();
        save.restore_played(&mut played).unwrap();
        assert_eq!(played.managers, drawn);
        // After another day the new manager is the one who managed the last game.
        assert!(save.advance_day(&mut l, 4).unwrap());
        let mut played = l.clone();
        save.restore_played(&mut played).unwrap();
        assert_eq!(played.managers, l.managers);
        assert_eq!(save.verify().unwrap().faults, Vec::<String>::new());
    }

    /// The managers and their records are saved with every winter, and a save from before they
    /// had names gets the same men each time it is opened, with the seasons so far.
    #[test]
    fn the_managers_records_are_saved_and_an_older_save_gets_them() {
        let path = temp("skippers");
        let mut league = League::new(6, 2, 3).unwrap();
        let mut save = Save::create(&path, &league).unwrap();
        while !league.season_over() {
            assert!(save.advance_day(&mut league, 4).unwrap());
        }
        let records: Vec<_> = league.records.iter().map(|r| [r.w, r.l]).collect();
        save.offseason(&mut league, &OffConfig::default()).unwrap();
        save.close().unwrap();
        let (save, l) = Save::open(&path).unwrap();
        assert_eq!(l.skippers, league.skippers);
        assert_eq!(l.digest(), league.digest());
        assert_eq!(save.verify().unwrap().faults, Vec::<String>::new());

        let older = "DROP TABLE skipper_change; DROP TABLE skipper; DELETE FROM seal WHERE part GLOB 'skipper*'";
        save.conn.execute_batch(older).unwrap();
        save.close().unwrap();
        let (mut save, mut l) = Save::open(&path).unwrap();
        assert!(l.skippers.changes.is_empty());
        for (club, record) in records.iter().enumerate() {
            let id = l.skippers.of(club as TeamId).unwrap();
            let man = &l.skippers.men[id as usize];
            assert_eq!((l.manager_record(id), man.since), (*record, l.season - 1));
            assert_eq!(man.style, l.managers[club]);
        }
        let first = l.skippers.clone();
        assert_eq!(save.verify().unwrap().faults, Vec::<String>::new());
        let other = Style::ALL.into_iter().find(|s| *s != l.managers[0]);
        save.hire_manager(&mut l, 0, Wanted::Style(other.unwrap()))
            .unwrap();
        assert!(save.hire_manager(&mut l, 0, Wanted::Man(1)).is_err());
        save.hire_manager(&mut l, 0, Wanted::Man(0)).unwrap();
        save.close().unwrap();
        let (save, again) = Save::open(&path).unwrap();
        assert_eq!(again.skippers, l.skippers);
        assert_eq!(again.skippers.men[0].name(), first.men[0].name());
        assert_eq!(again.manager_record(0), l.manager_record(0));
        assert_eq!(again.skippers.changes.len(), 2);
        assert_eq!(save.verify().unwrap().faults, Vec::<String>::new());
    }

    /// A save from before the managers: its last game is built again with the common calls,
    /// also after a change of manager, and the next day has the managers.
    #[test]
    fn a_day_from_before_the_managers_is_built_again_without_them() {
        let path = temp("before_managers");
        let mut league = League::new(6, 2, 3).unwrap();
        let drawn = std::mem::take(&mut league.managers);
        let mut save = Save::create(&path, &league).unwrap();
        assert!(save.advance_day(&mut league, 4).unwrap());
        save.conn
            .execute("DELETE FROM meta WHERE key = 'managed'", [])
            .unwrap();
        save.close().unwrap();

        let (mut save, mut l) = Save::open(&path).unwrap();
        assert_eq!(l.managers, drawn);
        let other = Style::ALL[(drawn[0] as usize + 1) % 7];
        save.hire_manager(&mut l, 0, Wanted::Style(other)).unwrap();
        let mut played = l.clone();
        save.restore_played(&mut played).unwrap();
        let mut game = played.replay_today(0).unwrap();
        while game.step_action().is_some() {}
        assert_eq!(game.finish().digest, l.games[0].digest);

        assert!(save.advance_day(&mut l, 4).unwrap());
        let mut played = l.clone();
        save.restore_played(&mut played).unwrap();
        assert_eq!(played.managers, [other, drawn[1]]);
    }

    /// A club that rested a regular on the last day plays the same game again, also when the owner
    /// has taken another club since. A save from before the days off is built again without them.
    #[test]
    fn a_day_with_days_off_is_built_again() {
        for old in [false, true] {
            let path = temp(if old { "before_days_off" } else { "days_off" });
            let mut league = League::new(6, 2, 20).unwrap();
            let mut save = Save::create(&path, &league).unwrap();
            // The next day on which a club rests somebody.
            let rested = |l: &League| {
                let day = l.day + 1;
                (0..2).any(|c| l.orders_today(c, day).order != l.lineups[c as usize].order)
            };
            while !rested(&league) {
                assert!(save.advance_day(&mut league, 4).unwrap());
            }
            league.days_off = !old;
            assert!(save.advance_day(&mut league, 4).unwrap());
            if old {
                save.conn
                    .execute("DELETE FROM meta WHERE key = 'days_off'", [])
                    .unwrap();
            }
            save.set_my_club(0).unwrap();
            save.close().unwrap();

            let (save, mut l) = Save::open(&path).unwrap();
            assert_eq!((l.my_club, l.days_off), (Some(0), true));
            save.restore_played(&mut l).unwrap();
            assert_eq!((l.my_club.is_none(), l.days_off), (!old, !old));
            let mut game = l.replay_today(0).unwrap();
            while game.step_action().is_some() {}
            let last = l.games.last().unwrap();
            assert_eq!(game.finish().digest, last.digest, "old {old}");
            std::fs::remove_file(&path).ok();
        }
    }

    /// A league from before real-looking shirt numbers gets them once, before its next game. The
    /// last day still shows the old ones, and a managed game that waits keeps them.
    #[test]
    fn an_older_league_gets_real_numbers_before_its_next_game() {
        let path = temp("shirts");
        let mut league = League::new(6, 2, 6).unwrap();
        let mut save = Save::create(&path, &league).unwrap();
        // The clubs sign men on the first day, which makes their orders again.
        assert!(save.advance_day(&mut league, 4).unwrap());
        for club in 0..2 {
            // The numbers were the bare draws.
            let mut line = league.lineups[club].clone();
            let draws = line
                .numbers
                .keys()
                .map(|id| (*id, league.people[id].player.number_draw));
            line.numbers = crate::lineup::numbers(draws);
            save.commit_lineup(&mut league, club as TeamId, line)
                .unwrap();
        }
        let old = league.lineups.clone();
        assert!(save.advance_day(&mut league, 4).unwrap());
        assert_eq!(league.lineups, old);
        let unmark = "DELETE FROM meta WHERE key = 'real_numbers'";
        assert_eq!(save.conn.execute(unmark, []).unwrap(), 1);

        let waiting = LiveGame {
            season: league.season,
            game_id: 0,
            club: 0,
            orders: "[]".into(),
            played: 0,
            digest: [0; 32],
            inning: 1,
            top: true,
            runs: [0; 2],
            over: false,
        };
        save.begin_game(&waiting, "a window").unwrap();
        save.give_real_numbers(&mut league).unwrap();
        assert_eq!(league.lineups, old);
        save.drop_game().unwrap();

        save.give_real_numbers(&mut league).unwrap();
        for (line, before) in league.lineups.iter().zip(&old) {
            assert_ne!(line.numbers, before.numbers);
            let asks = line
                .numbers
                .keys()
                .map(|id| (*id, league.people[id].player.wants_number()));
            assert_eq!(line.numbers, crate::lineup::numbers(asks));
            // Only the numbers are new.
            let numbers = before.numbers.clone();
            assert_eq!(
                &Lineup {
                    numbers,
                    ..line.clone()
                },
                before
            );
        }
        assert_eq!(save.verify().unwrap().faults, Vec::<String>::new());
        save.close().unwrap();

        let (mut save, mut again) = Save::open(&path).unwrap();
        assert_eq!(again.lineups, league.lineups);
        assert_eq!(again.farm.lineups, league.farm.lineups);
        let mut shown = again.clone();
        save.restore_played(&mut shown).unwrap();
        assert_eq!(shown.lineups, old);
        let mut game = shown.replay_today(0).unwrap();
        while game.step_action().is_some() {}
        assert_eq!(game.finish().digest, shown.games.last().unwrap().digest);
        // Once: every man still on the club keeps his number from here on.
        assert!(save.advance_day(&mut again, 4).unwrap());
        for (line, before) in again.lineups.iter().zip(&league.lineups) {
            let stayed = |id: &&PlayerId| before.numbers.contains_key(*id);
            assert!(line.numbers.keys().filter(stayed).count() > 20);
            for id in line.numbers.keys().filter(stayed) {
                assert_eq!(line.numbers[id], before.numbers[id]);
            }
        }
        assert_eq!(save.verify().unwrap().faults, Vec::<String>::new());
        std::fs::remove_file(&path).ok();
    }

    /// A free agent takes the place of the player who is cut. The money follows the rules, the
    /// manager's orders stay, and the file holds all of it.
    #[test]
    fn a_signing_in_the_season_is_saved() {
        let path = temp("signing");
        let mut league = League::new(6, 2, 3).unwrap();
        let mut save = Save::create(&path, &league).unwrap();
        assert!(save.advance_day(&mut league, 4).unwrap());
        let pitcher = |l: &League, id: &PlayerId| l.people[id].player.role.is_pitcher();
        let least = league.money.min_salary;
        let ask = |l: &League, id: &PlayerId| l.books.asks.get(id).copied().unwrap_or(least);
        let id = *league
            .free_agents
            .iter()
            .min_by_key(|id| (ask(&league, id), **id))
            .unwrap();
        let salary = ask(&league, &id);
        let kind = pitcher(&league, &id);
        // A reserve of the same kind, whose place is on the active roster.
        let line = league.lineups[0].clone();
        let busy = [&line.order[..], &line.vs_left, &line.rotation].concat();
        let cut = *league.active[0]
            .iter()
            .find(|x| pitcher(&league, x) == kind && !busy.contains(x))
            .unwrap();
        let owed = league.books.contracts[&cut];
        let (payroll, chain) = (
            league.books.payroll(0, &league.clubs[0], 1),
            save.state_digest().unwrap(),
        );
        // (Computer clubs can have released a man already on opening day.)
        let old_dead = league.books.dead.get(&(0, 1)).copied().unwrap_or(0);
        for (id, cut, why) in [
            (cut, cut, SignError::NotFree),
            (id, league.clubs[1][0], SignError::NotOnClub),
        ] {
            assert_eq!(
                save.sign_free_agent(&mut league, 0, id, cut).unwrap(),
                Err(why)
            );
        }
        // Over the cap by one step.
        let mut poor = league.clone();
        poor.money.cap = payroll - owed.salary + owed.salary / 2 + salary - 1;
        assert!(
            matches!(poor.sign_free_agent(0, id, cut), Err(SignError::Cap { over }) if over > 0)
        );
        assert_eq!(save.state_digest().unwrap(), chain);

        let signing = save
            .sign_free_agent(&mut league, 0, id, cut)
            .unwrap()
            .unwrap();
        assert!(signing.active && signing.salary == salary && signing.dead_money > 0);
        assert!(league.active[0].contains(&id) && league.clubs[0].len() == 46);
        assert!(!league.clubs[0].contains(&cut) && league.free_agents.contains(&cut));
        assert_eq!(league.books.contracts[&id].last(), 1);
        assert_eq!(
            league.books.payroll(0, &league.clubs[0], 1),
            payroll - owed.salary + league.books.dead[&(0, 1)] - old_dead + salary
        );
        assert_eq!(
            (&league.lineups[0].order, &league.lineups[0].vs_left),
            (&line.order, &line.vs_left)
        );
        save.close().unwrap();

        let (mut save, mut l) = Save::open(&path).unwrap();
        assert_eq!(
            (&l.clubs, &l.active, &l.books),
            (&league.clubs, &league.active, &league.books)
        );
        assert_eq!(
            (&l.free_agents, &l.lineups, &l.farm),
            (&league.free_agents, &league.lineups, &league.farm)
        );
        // The club that played the last day can still be put back for its replay.
        let mut played = l.clone();
        save.restore_played(&mut played).unwrap();
        assert!(played.active[0].contains(&cut) && played.lineups[0] == line);
        while save.advance_day(&mut l, 4).unwrap() {}
        assert_eq!(
            save.sign_free_agent(&mut l, 0, cut, id).unwrap(),
            Err(SignError::SeasonOver)
        );
        assert_eq!(save.verify().unwrap().faults, Vec::<String>::new());
    }

    /// The offer of another club, the owner's answer to it, and a trade after the last playoff
    /// game are in the file. That game can still be built again with the men who played it.
    #[test]
    fn offers_and_trades_after_the_season_are_saved() {
        use crate::trade::{Answer, Offer};
        let path = temp("offers");
        let mut league = crate::trade::tests::offered_league();
        league.regular_morning();
        let x = league.open_offer().expect("an offer").clone();
        let mut save = Save::create(&path, &league).unwrap();
        save.set_my_club(0).unwrap();
        save.close().unwrap();
        for yes in [false, true] {
            let copy = temp(if yes { "offer_yes" } else { "offer_no" });
            std::fs::copy(&path, &copy).unwrap();
            let (mut save, mut l) = Save::open(&copy).unwrap();
            assert_eq!((&l.offers, l.digest()), (&league.offers, league.digest()));
            assert_eq!(save.answer_offer(&mut l, yes).unwrap(), Some(Ok(())));
            assert_eq!(save.answer_offer(&mut l, yes).unwrap(), None);
            save.close().unwrap();
            let (save, back) = Save::open(&copy).unwrap();
            let answer = if yes { Answer::Yes } else { Answer::No };
            assert_eq!(back.offers[0].answer, answer);
            assert_eq!(back.clubs[0].contains(&x.offer.a_gives[0]), yes);
            assert_eq!(back.digest(), l.digest());
            assert_eq!(save.verify().unwrap().faults, Vec::<String>::new());
            save.close().unwrap();
            std::fs::remove_file(&copy).ok();
        }
        std::fs::remove_file(&path).ok();

        let path = temp("late_trade");
        let mut league = League::new(6, 2, 1).unwrap();
        let mut save = Save::create(&path, &league).unwrap();
        while save.advance_day(&mut league, 4).unwrap() {}
        assert!(league.trade_window_open());
        // A man who can have played changes sides.
        let o = {
            let floor = league.floor();
            (league.active[0].iter())
                .flat_map(|a| league.clubs[1].iter().map(move |b| (*a, *b)))
                .map(|(a, b)| Offer {
                    a: 0,
                    b: 1,
                    a_gives: vec![a],
                    b_gives: vec![b],
                    ..Offer::default()
                })
                .find(|o| {
                    floor.answer(1, o) == crate::trade::Verdict::Yes
                        && league.clone().trade(o).is_ok()
                })
                .expect("a trade that club 1 takes")
        };
        save.trade(&mut league, &o).unwrap().unwrap();
        save.close().unwrap();
        let (mut save, mut l) = Save::open(&path).unwrap();
        assert!(l.clubs[1].contains(&o.a_gives[0]));
        assert!(l.made_after_season(l.trades.last().unwrap()));
        assert_eq!(save.verify().unwrap().faults, Vec::<String>::new());
        let mut played = l.clone();
        save.restore_played(&mut played).unwrap();
        let mut game = played.replay_today(0).unwrap();
        while game.step_action().is_some() {}
        assert_eq!(game.finish().digest, l.games[l.games.len() - 1].digest);
        save.offseason(&mut l, &OffConfig::default()).unwrap();
        assert!(l.offers.is_empty() && l.trades.is_empty());
        assert_eq!(save.verify().unwrap().faults, Vec::<String>::new());
        save.close().unwrap();
        std::fs::remove_file(&path).ok();
    }
}
