//! What the season totals cannot answer, read from the stored logs on demand: a player's game
//! log, streaks, and the movement of each pitcher's pitches (stats-engine-spec §7). Nothing
//! here is stored.

use crate::player::{PlayerId, TeamId};
use crate::save::{Save, SaveError};
use crate::schedule::{game_season, is_farm};
use crate::statbook::Level;
use crate::statstore::GameRow;
use bb_schema::log::LogError;
use bb_stats::game::game_book;
use bb_stats::line::{BatLine, PitLine};
use bb_stats::streak::{Streak, hitting, on_base, scoreless};
use bb_stats::tracking::{PitchBook, PitchSum, pitches};
use std::collections::BTreeMap;

/// One game's lines, and its pitches if they were asked for.
#[derive(Clone, Debug, PartialEq)]
pub struct GameDay {
    pub row: GameRow,
    /// Player, club and line, for everyone who batted or pitched.
    pub batting: Vec<(PlayerId, TeamId, BatLine)>,
    pub pitching: Vec<(PlayerId, TeamId, PitLine)>,
    pub pitches: PitchBook,
}

/// A player's streaks in one season at one level.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Streaks {
    /// In games.
    pub hitting: Streak,
    pub on_base: Streak,
    /// In appearances.
    pub scoreless: Streak,
}

impl Streaks {
    pub fn bat(&mut self, day: u16, line: &BatLine) {
        self.hitting.game(day, hitting(line));
        self.on_base.game(day, on_base(line));
    }
    pub fn pitch(&mut self, day: u16, line: &PitLine) {
        self.scoreless.game(day, scoreless(line));
    }
}

/// What the logs of one season at one level say beyond its totals.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SeasonLogs {
    pub games: u32,
    pub streaks: BTreeMap<PlayerId, Streaks>,
    pub pitches: PitchBook,
}

fn read_game(row: GameRow, log: &[u8], tracked: bool) -> Result<GameDay, LogError> {
    let book = game_book(log)?;
    let mut day = GameDay {
        row,
        batting: Vec::new(),
        pitching: Vec::new(),
        pitches: PitchBook::new(),
    };
    if tracked {
        day.pitches = pitches(log)?;
    }
    for (side, team) in book.sides.iter().zip([row.away, row.home]) {
        day.batting.extend(
            side.batters
                .iter()
                .map(|b| (b.who.player_id, team, b.lines[0])),
        );
        day.pitching.extend(
            side.pitchers
                .iter()
                .map(|p| (p.who.player_id, team, p.lines[0])),
        );
    }
    Ok(day)
}

impl Save {
    /// Read the games of a season at one level in the order they were played (`clubs`: only
    /// games of these clubs), and hand each to `each`. `tracked`: with the pitches. The answer
    /// is the same on any number of threads.
    pub fn game_days(
        &self,
        season: i32,
        level: Level,
        clubs: Option<&[TeamId]>,
        tracked: bool,
        threads: usize,
        mut each: impl FnMut(GameDay),
    ) -> Result<(), SaveError> {
        let mut rows = self.game_rows(season, None)?;
        rows.retain(|g| {
            let of = if is_farm(g.game_id) {
                Level::Farm
            } else if g.playoff {
                Level::Post
            } else {
                Level::Big
            };
            of == level && clubs.is_none_or(|c| c.contains(&g.home) || c.contains(&g.away))
        });
        rows.sort_by_key(|g| (g.day, g.game_id));
        self.read_logs(
            &rows,
            threads,
            |g, log| read_game(g, log, tracked),
            &mut each,
        )
    }

    /// Unpack the logs of some games, read each with `read` on many threads, and hand the
    /// answers to `each` in the order of `rows`.
    pub(crate) fn read_logs<T: Send>(
        &self,
        rows: &[GameRow],
        threads: usize,
        read: impl Fn(GameRow, &[u8]) -> Result<T, LogError> + Sync,
        mut each: impl FnMut(T),
    ) -> Result<(), SaveError> {
        let one = |row: GameRow, stored: &[u8]| {
            let damaged =
                |why: String| SaveError::Damaged(format!("the log of game {}: {why}", row.game_id));
            let log = zstd::decode_all(stored).map_err(|e| damaged(e.to_string()))?;
            read(row, &log).map_err(|e| damaged(format!("{e:?}")))
        };
        // A few games for each thread at a time, so a season's logs are never all in memory.
        const EACH: usize = 8;
        for part in rows.chunks(threads.max(1) * EACH) {
            let stored: Vec<(GameRow, Vec<u8>)> = part
                .iter()
                .map(|g| Ok((*g, self.stored_log(game_season(g.game_id), g.game_id)?)))
                .collect::<Result<_, SaveError>>()?;
            let days = std::thread::scope(|scope| {
                let jobs: Vec<_> = stored
                    .chunks(EACH)
                    .map(|games| {
                        scope.spawn(|| {
                            games
                                .iter()
                                .map(|(g, log)| one(*g, log))
                                .collect::<Result<Vec<_>, _>>()
                        })
                    })
                    .collect();
                jobs.into_iter()
                    .map(|job| job.join().expect("a log reader panicked"))
                    .collect::<Result<Vec<_>, _>>()
            })?;
            days.into_iter().flatten().for_each(&mut each);
        }
        Ok(())
    }

    /// Everyone's streaks and pitches in one season at one level.
    pub fn season_logs(
        &self,
        season: i32,
        level: Level,
        threads: usize,
    ) -> Result<SeasonLogs, SaveError> {
        let mut out = SeasonLogs::default();
        self.game_days(season, level, None, true, threads, |g| {
            out.games += 1;
            for (id, _, line) in &g.batting {
                out.streaks.entry(*id).or_default().bat(g.row.day, line);
            }
            for (id, _, line) in &g.pitching {
                out.streaks.entry(*id).or_default().pitch(g.row.day, line);
            }
            for (key, sum) in &g.pitches {
                out.pitches
                    .entry(*key)
                    .or_insert_with(PitchSum::default)
                    .add(sum);
            }
        })?;
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A league of two clubs with one finished season, from the test files of the save.
    fn league(name: &str) -> (std::path::PathBuf, Save) {
        let dir =
            std::env::temp_dir().join(format!("bbl-gamelog-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let packed = include_bytes!("../tests/fixtures/scorer-v1.bbl.zst");
        let path = dir.join("league.bbl");
        std::fs::write(&path, zstd::decode_all(&packed[..]).unwrap()).unwrap();
        let (save, _) = Save::open(&path).unwrap();
        (dir, save)
    }

    #[test]
    fn the_games_of_a_season_add_up_to_its_totals() {
        let (dir, save) = league("totals");
        for level in [Level::Big, Level::Post] {
            let book = save.stat_book(1, level).unwrap().unwrap();
            let (mut games, mut days) = (0, Vec::new());
            let mut bat: BTreeMap<PlayerId, BatLine> = BTreeMap::new();
            let mut pit: BTreeMap<PlayerId, PitLine> = BTreeMap::new();
            let mut pitches: BTreeMap<PlayerId, PitchSum> = BTreeMap::new();
            save.game_days(1, level, None, true, 2, |g| {
                games += 1;
                days.push((g.row.day, g.row.game_id));
                g.batting
                    .iter()
                    .for_each(|(id, _, line)| bat.entry(*id).or_default().add(line));
                g.pitching
                    .iter()
                    .for_each(|(id, _, line)| pit.entry(*id).or_default().add(line));
                g.pitches
                    .iter()
                    .for_each(|(key, sum)| pitches.entry(key.0).or_default().add(sum));
            })
            .unwrap();
            assert!(games > 0 && games == book.games);
            assert!(days.is_sorted());
            assert!(!bat.is_empty() && !pit.is_empty());
            for (id, line) in &bat {
                assert_eq!(*line, book.player_bat(*id), "batter {id}");
            }
            for (id, line) in &pit {
                assert_eq!(*line, book.player_pit(*id), "pitcher {id}");
                let sum = pitches[id];
                assert_eq!(
                    (sum.n, sum.swings, sum.whiffs),
                    (line.pitches, line.swings, line.whiffs),
                    "pitcher {id}"
                );
                assert!(sum.tracked <= sum.n && sum.tracked > 0);
            }
            assert!(pitches.keys().all(|id| pit.contains_key(id)));
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_number_of_threads_and_clubs_asked_for_change_nothing_else() {
        let (dir, save) = league("threads");
        let one = save.season_logs(1, Level::Post, 1).unwrap();
        assert!(one.games > 0 && one == save.season_logs(1, Level::Post, 5).unwrap());
        // Nobody plays for a third club, and no farm league was played.
        for (level, clubs) in [(Level::Post, Some(&[9][..])), (Level::Farm, None)] {
            save.game_days(1, level, clubs, false, 1, |g| panic!("{:?}", g.row))
                .unwrap();
        }
        let mut games = 0;
        save.game_days(1, Level::Post, Some(&[0]), false, 1, |g| {
            games += 1;
            assert!(g.pitches.is_empty() && (g.row.home == 0 || g.row.away == 0));
        })
        .unwrap();
        assert_eq!(games, one.games);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
