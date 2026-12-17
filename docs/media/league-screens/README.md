# League screens in Unreal

From the repository root on Linux, run `client/league.sh` to open the Hub. Close any CLI session using the save first. The front office saves each day and each change to the open league. Add `-BbReadOnly` for a spectator session. A writer needs exclusive access. Launching the game without a league still plays the usual exhibition.

```bash
client/league.sh roster
client/league.sh standings -BbClub=3
BB_LEAGUE_FILE=/absolute/path/season.bbl client/league.sh schedule
client/run.sh -BbLeague=/absolute/path/season.bbl -BbScreen=leaders -BbClub=0
```

The first launch without a supplied file takes a few minutes. The script runs `sim-cli league new` with seed 4, ten clubs and 24 games per club, then `league advance` for one season and eight more days. It reuses `client/Saved/Leagues/b9-sample.bbl` thereafter. The sample has 336 games including the farm and playoffs. The Hub shows **season 2, day 9**, the next day to play. Day 8 is the last day saved.

## Managing a league

Use the arrows on **Hub** to browse to another team. Select **Make this my club**, then **Confirm switch**. The new club supplies your scouting reports and is the one you manage in Moves, Trades, Draft and Settings. Each team keeps its own lineup, trade settings and draft board. Switching saves your choice in the league file and leaves the day unchanged. **Cancel** or Esc leaves your choice alone. **My club** always takes you back to your team.

A league without a saved choice starts with Boston (club 0). Leave the app menu launcher on **Use the league’s saved club** to continue. Picking a team there or passing `-BbClub=N` sets and saves that club at launch. In a read-only session the flag applies just for that visit and the switch button is hidden.

- On **Hub**, **Play in 3D** saves the entire day, then plays the selected club’s game in the park with the actual starters, benches and pitcher workloads. Both teams play automatically. Use Space to pause, Enter to skip ahead and Q to return to the office. Leaving early keeps the result. Press **S** during the game or select **Save this play (S)** during a replay. Add a comment and choose **Save**. Keep the two files together in `saved-plays/` and run `client/run.sh -BbSavedPlay=saved-plays/<filename>.toml` to watch again. The recording includes both clubs, the active players, the park and the scoreboard. You can open it even if the league has moved on or is unavailable. Sim one day, seven days or through the championship. Longer runs can stop after the current day.
- **Moves** pairs an active player with a farm player. Confirming resets the lineups. A player sent down stays down for ten league days. Choose **vs right** or **vs left**, select two starting hitters and click **Swap slots** to change just that order. The opposing starter picks the order for the game. A reserve replaces a starter in both orders. Both tabs show the same pitching rotation. **Defense** exchanges two starting hitters’ positions, including DH, leaving both orders intact. The roster and player card show the vs-right slots.
- **Trades** has separate pages for each roster. Pick up to three players on each side. Shop a player for offers or ask what it would take. An offer still needs confirmation after the other club says yes. A completed trade resets both clubs’ lineups.
- **Draft** shows next year’s class, projected pick and scouting ranges. Pin up to 15 prospects in the order you want. Select again to unpin. **My board** shows the priority order. After the championship, confirm **Run offseason** to run all five rounds and start the next year. Each turn takes the first available pin, then the scouts choose once the list runs out. Renewals, free agency and roster cleanup run automatically. A prospect’s name can change if a namesake retires. Pins follow the player’s ID.
- **Settings** saves the club’s weekly trade and draft switches. Weekly trades start on automatic, as in the CLI. Choose Manual to keep the club out of CPU trades. Scouts only ignores pins. The fog setting affects CPU decisions across the league. The screen always uses scouting reports. **Save now** checkpoints the file. **Save a copy** makes a numbered sibling through SQLite backup and keeps the original open.

Launch directly with `client/league.sh moves`, `lineup`, `trades`, `draft` or `settings`. The linked pictures below show the first spectator release. The automatic capture also includes the new views.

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

The player shortcut opens the leadoff hitter. The box shortcut opens the latest completed big-league game. To recapture all views, run `client/league.sh hub -BbLeagueShots -RenderOffscreen -ForceRes -unattended -NoSound`. Unreal writes PNGs to `client/Saved/LeagueShots/` and exits.

For a navigation check on the sample, run `client/league.sh roster -BbLeagueCheck -RenderOffscreen -unattended -NoSound`. The development build clicks through paging, a farm player's card, a club change, column sorting, a team filter and the latest box score. Look for `BB_LEAGUE_CHECK passed` and exit status zero. A new league without finals opens the empty results list when asked for a box score.

## How the data reaches the screen

- The C++ UMG widget in `BbLeagueWidget.cpp` builds Slate controls and polls a worker. `BbLeagueSource.cpp` loads the same Rust library as exhibition play. It releases response bytes with `bb_blob_free` and closes the reader with `bb_league_close`.
- `bb_league_open` pins a read-only save transaction. Only `bb_league` reads SQLite and decompresses logs. The bridge in [league.rs](../../../sim/crates/bb_ffi/src/league.rs) returns a versioned UTF-8 JSON snapshot. `bb_league_box` scores a requested game from the same transaction. Reopen to refresh. SQLite may create WAL support files beside the save.
- Management uses `bb_league_manage` and `bb_league_command` in [office.rs](../../../sim/crates/bb_ffi/src/league/office.rs). Each successful command returns a new snapshot. `bb_league_take_game` transfers a playback handle to the director. The read-only entry point refuses every command. Club preferences and season-specific priorities use optional keys in the sealed league configuration. Older saves need no migration.
- To exercise the management buttons, use a **disposable** fresh six-club, 12-game league (seed 4) with `-BbOfficeCheck -BbShots=2 -RenderOffscreen -unattended -NoSound`. This development check changes the lineup, shops a player, pins a prospect, saves a copy, sims a day and plays the next one. Check for six passing steps and the game captures. Omit `-BbShots=2` to test the return to the Hub on day two as a seventh step.
- For a club and replay check, use a disposable copy of the same fresh league with `-BbClubCheck -BbReplayAt=0 -BbSaveAt=2 -BbShots=4 -RenderOffscreen -unattended -NoSound`. It browses, cancels, confirms a switch, captures the Hub and plays a game through a pitching change. Check the `BB_CLUB_CHECK` pitcher against the saved play when you reopen it.
- To watch a substitution on play N, use a disposable league with `-BbClubCheck -BbStagePlay=N -BbStagingLog` in a development build. Playback starts on play N−1. Check the `BB_SUBSTITUTION` lines for each player’s name, number and hands during the walk. A departing player has `exit=1`.
- The selected club is stored in the league file’s `meta` table under `my_club`. Browsing another club keeps the same scouts. Only scouting readings cross the bridge, including for saves made with fog disabled. Measured grades are exact under [§8](../../league-spec.md#8-scouting-fog-l10). Potential always has a range.

## What the stats screens show

Choose **Season**, **Farm** or **Playoffs** on Stats. Each uses its own league averages. The player tables can show everyone or only the players currently with the selected club. A traded player's line combines his clubs. Select a club in **Clubs** to open its roster.

| View | Columns |
| --- | --- |
| Batting | Games, plate appearances, at-bats, runs, hits, doubles, triples, home runs, RBI, walks, strikeouts, hit by pitch, sacrifice flies, AVG, OBP, SLG and OPS |
| Pitching | Games, wins, losses, innings, batters faced, hits, runs, home runs, walks, strikeouts, hit batters, pitches and runs allowed per nine innings (RA9) |
| Fielding | Games, balls in play and plays made |
| Adv. batting | Games, plate appearances, OPS+, wRC+, wOBA, ISO, BABIP, strikeout and walk percentages, wRAA, stolen-base runs (BsR), average exit speed in mph, hard-hit percentage and WAR |
| Adv. pitching | Games, innings, ERA, ERA+, FIP, WHIP, strikeouts, walks and home runs per nine innings, strikeout and walk percentages, opponents’ average and WAR |
| Clubs | Games, runs scored and allowed, home runs, OPS, OPS+, wRC+, ERA, ERA+, FIP, share of balls in play turned into outs (DER), hitters’ WAR, pitchers’ WAR and total WAR |

The advanced tables and Clubs start with the most wins above replacement (WAR) first. Club WAR counts each player's work for that club. Pitcher WAR uses runs allowed. OPS+, wRC+ and ERA+ put league average at 100 and higher is better. All clubs currently use the same park. See the [formulas and park adjustments](../../stats-engine-spec.md#3-rates-and-advanced-statistics).

When a pitcher records an out without allowing an earned run, ERA+ shows `inf` and ranks first. With no outs, a run allowed gives an RA9 of `inf`, while no runs gives a dash. Missing rates stay last in either sort direction.

**Leaders** shows the top five for AVG, home runs, RBI and OPS, for wins, strikeouts, RA9 and pitches thrown, or for speed, bat speed, arm speed and spin capacity. AVG and OPS require 3.1 plate appearances per club game and RA9 requires one inning per club game. For a player who changed teams, the club with the most games sets the threshold.

## Player card

- **Ratings** shows scouting grades, contract details and a basic and advanced line for the current season or farm team.
- **Seasons** shows batting or pitching by season and level, including WAR and OPS+ or ERA+. A player who changed clubs gets a row for each club and a combined row. Career totals are separate by level. WAR adds across seasons. Career OPS+ weights each season’s league averages by plate appearances and ERA+ weights league ERA by outs.
- **Splits** breaks down the current big-league regular season by home and away, opponent handedness, month, bases empty, runners on, scoring position, scoring position with two outs, bases loaded, and late and close. Each row with appearances shows batting counts and rates through OPS+ or pitching counts and rates including ERA+ and WHIP.

The [stats bridge](../../../sim/crates/bb_ffi/src/league_stats.rs) supplies advanced player and club lines in each snapshot. Opening Seasons or Splits calls `bb_league_player` once for both tabs on that card. A spectator reads finished seasons from the checked cache or rebuilds them in memory from game logs without writing to the save.
