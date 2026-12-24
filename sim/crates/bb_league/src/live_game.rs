//! My club's league game while a person manages it (league-spec §9.7).
//!
//! The game is not stored. It follows from the league on that morning and from the orders its
//! manager gave, so the save keeps the orders, how many actions have been played and the digest
//! of the game's log up to there. To go on, the game is played again from its first pitch with
//! the same orders, and the digest shows that it is the same game. A build that plays a pitch
//! in another way is found out like this and never goes on silently.
//!
//! While a game waits, the save takes no other change ([`SaveError::GameInProgress`]): a trade
//! or a new lineup would make it another game. [`Save::advance_managed_day`] finishes the day
//! with it, and [`Save::drop_game`] forgets it.
//!
//! Each table is made when it is first needed, so an older save needs no migration, and a
//! forgotten game leaves no trace in the digests. `live_game` is outside the digests and the seals
//! (§9.8). `game_orders` keeps the orders of a finished game, which a replay needs; its log is
//! the truth.

use crate::player::TeamId;
use crate::save::{Save, SaveError, has_table};
use rusqlite::{
    Connection, OpenFlags, OptionalExtension, Transaction, TransactionBehavior, params,
};
use std::path::Path;

const LIVE_GAME: &str = "
CREATE TABLE IF NOT EXISTS live_game (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    season INTEGER NOT NULL,
    game_id INTEGER NOT NULL,
    club INTEGER NOT NULL REFERENCES team(id),
    orders TEXT NOT NULL,
    played INTEGER NOT NULL,
    digest BLOB NOT NULL,
    inning INTEGER NOT NULL,
    top INTEGER NOT NULL,
    runs_away INTEGER NOT NULL,
    runs_home INTEGER NOT NULL,
    over INTEGER NOT NULL,
    writer TEXT NOT NULL
);";

const GAME_ORDERS: &str = "
CREATE TABLE IF NOT EXISTS game_orders (
    season INTEGER NOT NULL,
    game_id INTEGER NOT NULL,
    club INTEGER NOT NULL REFERENCES team(id),
    orders TEXT NOT NULL,
    PRIMARY KEY (season, game_id),
    FOREIGN KEY (season, game_id) REFERENCES game_result(season, game_id)
) WITHOUT ROWID;";

/// A league game that has begun and is not in the books yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LiveGame {
    pub season: i32,
    pub game_id: u32,
    /// The club a person manages.
    pub club: TeamId,
    /// His orders so far, in the words of the program that takes them.
    pub orders: String,
    /// Pitches and throws to a base played so far.
    pub played: u32,
    /// The digest of the game's log up to there (`Game::digest`).
    pub digest: [u8; 32],
    /// Where the game stands, to tell him about it.
    pub inning: u8,
    pub top: bool,
    pub runs: [u16; 2],
    pub over: bool,
}

/// The game that waits in this save.
pub(crate) fn waiting(conn: &Connection) -> Result<Option<LiveGame>, SaveError> {
    if !has_table(conn, "live_game")? {
        return Ok(None);
    }
    // A build from before live games can have played the day. Its result counts.
    let row = conn
        .query_row(
            "SELECT season, game_id, club, orders, played, digest, inning, top, runs_away, runs_home, over
             FROM live_game l WHERE NOT EXISTS
                 (SELECT 1 FROM game_result r WHERE r.season = l.season AND r.game_id = l.game_id)",
            [],
            |r| {
                let digest: Vec<u8> = r.get(5)?;
                Ok((
                    LiveGame {
                        season: r.get(0)?,
                        game_id: r.get(1)?,
                        club: r.get(2)?,
                        orders: r.get(3)?,
                        played: r.get(4)?,
                        digest: [0; 32],
                        inning: r.get(6)?,
                        top: r.get(7)?,
                        runs: [r.get(8)?, r.get(9)?],
                        over: r.get(10)?,
                    },
                    digest,
                ))
            },
        )
        .optional()?;
    let Some((game, digest)) = row else {
        return Ok(None);
    };
    let digest = digest
        .try_into()
        .map_err(|_| SaveError::Damaged("the game in progress has no whole digest".into()))?;
    Ok(Some(LiveGame { digest, ..game }))
}

/// The waiting game is in the books now: keep its orders with its result.
pub(crate) fn file_orders(
    tx: &Transaction,
    game: &LiveGame,
    orders: &str,
) -> Result<(), SaveError> {
    tx.execute_batch(GAME_ORDERS)?;
    tx.execute(
        "INSERT INTO game_orders VALUES (?1, ?2, ?3, ?4)",
        params![game.season, game.game_id, game.club, orders],
    )?;
    Ok(())
}

/// Take the waiting game out of the save.
pub(crate) fn clear(tx: &Transaction) -> Result<(), SaveError> {
    if has_table(tx, "live_game")? {
        tx.execute("DELETE FROM live_game", [])?;
    }
    Ok(())
}

impl Save {
    /// The league game that has begun and waits for its manager.
    pub fn live_game(&self) -> Result<Option<LiveGame>, SaveError> {
        waiting(self.conn())
    }

    /// Begin a game, or go on with it, as `writer`. From here on only this writer can keep it,
    /// so that an old window cannot write over a newer one.
    pub fn begin_game(&self, game: &LiveGame, writer: &str) -> Result<(), SaveError> {
        let tx = Transaction::new_unchecked(self.conn(), TransactionBehavior::Immediate)?;
        tx.execute_batch(LIVE_GAME)?;
        // Another program can have played the day since this one read the league.
        let last: Vec<u8> = tx.query_row(
            "SELECT chain FROM day_commit ORDER BY season DESC, day DESC LIMIT 1",
            [],
            |r| r.get(0),
        )?;
        if last[..] != self.chain()[..] {
            return Err(SaveError::GameMoved);
        }
        if waiting(&tx)?.is_some_and(|w| (w.season, w.game_id) != (game.season, game.game_id)) {
            return Err(SaveError::GameInProgress);
        }
        tx.execute(
            "INSERT OR REPLACE INTO live_game VALUES (1, ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                game.season,
                game.game_id,
                game.club,
                game.orders,
                game.played,
                &game.digest[..],
                game.inning,
                game.top,
                game.runs[0],
                game.runs[1],
                game.over,
                writer
            ],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Keep the game as it stands now in the save at `path`. One small transaction after each
    /// pitch and each order. An open [`Save`] locks its file, and a game goes on for an hour, so
    /// this opens the file for the moment only: the Hub can read the league between two pitches.
    pub fn keep_game(path: &Path, game: &LiveGame, writer: &str) -> Result<(), SaveError> {
        let access = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let conn = Connection::open_with_flags(path, access)?;
        conn.pragma_update(None, "synchronous", "FULL")?;
        let kept = conn.execute(
            "UPDATE live_game SET orders = ?1, played = ?2, digest = ?3, inning = ?4, top = ?5,
                 runs_away = ?6, runs_home = ?7, over = ?8
             WHERE season = ?9 AND game_id = ?10 AND writer = ?11",
            params![
                game.orders,
                game.played,
                &game.digest[..],
                game.inning,
                game.top,
                game.runs[0],
                game.runs[1],
                game.over,
                game.season,
                game.game_id,
                writer
            ],
        )?;
        if kept == 1 {
            Ok(())
        } else {
            Err(SaveError::GameMoved)
        }
    }

    /// Forget the game that waits, with its orders. The day is as it was before it.
    pub fn drop_game(&self) -> Result<(), SaveError> {
        let tx = Transaction::new_unchecked(self.conn(), TransactionBehavior::Immediate)?;
        clear(&tx)?;
        tx.commit()?;
        Ok(())
    }

    /// The club a person managed in a finished game, and his orders. `None`: nobody did.
    pub fn orders_of(
        &self,
        season: i32,
        game_id: u32,
    ) -> Result<Option<(TeamId, String)>, SaveError> {
        if !has_table(self.conn(), "game_orders")? {
            return Ok(None);
        }
        Ok(self
            .conn()
            .query_row(
                "SELECT club, orders FROM game_orders WHERE season = ?1 AND game_id = ?2",
                params![season, game_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?)
    }
}
