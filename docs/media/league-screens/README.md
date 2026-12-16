# League screens in Unreal

From the repository root on Linux, run `client/league.sh` to open the Hub. Close any CLI session using the save first. This is a **read-only** view. Play and Sim are disabled. Launching the game without a league still plays the usual exhibition.

```bash
client/league.sh roster
client/league.sh standings -BbClub=3
BB_LEAGUE_FILE=/absolute/path/season.bbl client/league.sh schedule
client/run.sh -BbLeague=/absolute/path/season.bbl -BbScreen=leaders -BbClub=0
```

The first launch without a supplied file takes a few minutes. The script runs `sim-cli league new` with seed 4, ten clubs and 24 games per club, then `league advance` for one season and eight more days. It reuses `client/Saved/Leagues/b9-sample.bbl` thereafter. The sample has 336 games including the farm and playoffs. The Hub shows **season 2, day 9**, the next day to play. Day 8 is the last day saved.

## Finding things

Use the tabs, club arrows and page buttons. Left and Right change clubs, Page Up and Page Down change pages, and Esc goes back from a detail view or home from a tab. Select a club in Standings to see its roster. Select a player for his card or a final score for its game log. In Stats, select a numeric heading to sort and select it again to reverse the order.

The links below are screenshots. Each filename without `.png` also works as the first argument to `client/league.sh`.

| Area | Screens |
| --- | --- |
| Club | [Hub](hub.png), [active lineup](roster.png), [farm](farm.png), [free agents](free-agents.png), [standings](standings.png) |
| Stats | [Batting](stats.png), [pitching](pitching.png), [fielding](fielding.png), [advanced batting](advanced-batting.png) (OPS+, wRC+, WAR), [advanced pitching](advanced-pitching.png) (ERA+, FIP, WAR), [clubs](club-stats.png) (team OPS+, ERA+, WAR) |
| Leaders | [Batting](leaders.png), [pitching](pitching-leaders.png), [measured grades](physical.png) |
| Details | [Player](player.png), [his seasons](player-seasons.png) and [splits](player-splits.png), [schedule](schedule.png), [box score](box.png), [contracts](contracts.png) |
| History | [Awards](history.png), [champions](champions.png), [records](records.png), [Hall of Fame](hall.png), [league news](news.png), [club news](club-news.png) |

The player shortcut opens the leadoff hitter. The box shortcut opens the latest completed big-league game. To recapture all 26 views, run `client/league.sh hub -BbLeagueShots -RenderOffscreen -ForceRes -unattended -NoSound`. Unreal writes PNGs to `client/Saved/LeagueShots/` and exits.

For a navigation check on the sample, run `client/league.sh roster -BbLeagueCheck -RenderOffscreen -unattended -NoSound`. The development build clicks through paging, a farm player's card, a club change, column sorting, a team filter and the latest box score. Look for `BB_LEAGUE_CHECK passed` and exit status zero. A new league without finals opens the empty results list when asked for a box score.

## How the data reaches the screen

- The C++ UMG widget in `BbLeagueWidget.cpp` builds Slate controls and polls a worker. `BbLeagueSource.cpp` loads the same Rust library as exhibition play. It releases response bytes with `bb_blob_free` and closes the reader with `bb_league_close`.
- `bb_league_open` pins a read-only save transaction. Only `bb_league` reads SQLite and decompresses logs. The bridge in [league.rs](../../../sim/crates/bb_ffi/src/league.rs) returns a versioned UTF-8 JSON snapshot. `bb_league_box` scores a requested game from the same transaction. Reopen to refresh. SQLite may create WAL support files beside the save.
- `-BbClub` sets the scouting club by zero-based ID, default 0 (Boston). Browsing another club keeps the same scouts. Only scouting readings cross the bridge, including for saves made with fog disabled. Measured grades are exact under [§8](../../league-spec.md#8-scouting-fog-l10). Potential always has a range.

## Adding statistics

PR #28 added the [statistics engine](../../stats-engine-spec.md) during B9. The spectator skips the cache repair step, which requires writes. The current stat book is rebuilt from logs, and awards and history come from the sealed rows. Extend `league.rs::stats` with numeric fields from the current book. Add columns or another table sharing the batting or pitching line in [BbLeagueStats.h](../../../client/Source/BaseballClient/BbLeagueStats.h). Register precision in `Decimals`. A split can use another line key. Update `FBbOffice::Leaders` for new ranking and qualification rules. OPS+, ERA+, WAR and splits are on the screens (see below). RA9 counts all runs. Rates on the leaderboards use the CLI thresholds of 3.1 plate appearances or one inning per team game.

## The advanced numbers (stats engine on the screens)

- **Stats tab:** *Adv. batting* (OPS+, wRC+, wOBA, ISO, BABIP, K%, BB%, wRAA, BsR, exit speed, hard-hit %, WAR), *Adv. pitching* (ERA, ERA+, FIP, WHIP, K/9, BB/9, HR/9, K%, BB%, opponents' average, WAR) and *Clubs* (one row per club: runs, OPS+, wRC+, ERA, ERA+, FIP, DER, hitters' WAR, pitchers' WAR and the total). Season, Farm and Playoffs work as before. A column where the lowest is best (ERA, FIP, WHIP) sorts low to high first. An ERA+ of "inf" is a pitcher with no earned run.
- **Player card:** the Ratings tab gains a "SEASON +" line. **Seasons** lists each season and the career (a season split across two clubs has a row for each and one for both). **Splits** lists this season home and away, against left and right, bases empty, men on, scoring position, with two out, late and close. The card reads these through `bb_league_player` (new in `bb_ffi.h`, same read-only handle) the first time a tab is opened.
- **Where the numbers come from:** `sim/crates/bb_ffi/src/league_stats.rs` takes them from the stats engine (`bb_league::statbook`), and `league.rs` merges them into each player's `season`, `farm` and `post` lines as `batAdv` and `pitAdv`, and into each club as `stats`. The client does no baseball arithmetic. The test `the_screens_show_the_stats_engines_numbers` checks them against the engine.
- **Read-only open:** `Save::open_read_only` now gives the league its finished seasons' statistics (from the cache when it checks, otherwise made again in memory) so a career page has every season. It still writes nothing (test `a_read_only_open_has_the_finished_seasons_and_writes_nothing`).
