# League build (owner priority)

**GitHub Issues is the source of truth for open items** ([`league` issues](https://github.com/npatricksmith-oss/3d-baseball/issues?q=is%3Aopen+label%3Aleague) · [M7 milestone](https://github.com/npatricksmith-oss/3d-baseball/milestones)).

[All open issues](https://github.com/npatricksmith-oss/3d-baseball/issues) · Updated 2026-12-20

PR #26 merged B0–B8. See [league-spec §12.1](league-spec.md#121-build-state) for coverage and M6 dependencies.

- [x] [#310](https://github.com/npatricksmith-oss/3d-baseball/issues/310) Build choices for the start of a league: accepted as built (owner, 2026-12-24).
- [x] [#311](https://github.com/npatricksmith-oss/3d-baseball/issues/311) League: B0 gate: runs 3.37 a team game is under the 3.5 floor, as the average-player game… (`league`, `sim`)
- [ ] [#312](https://github.com/npatricksmith-oss/3d-baseball/issues/312) League: B1 left: parks (the game takes only the reference park). (Load hand-off and the… (`league`, `sim`)
- [x] [#313](https://github.com/npatricksmith-oss/3d-baseball/issues/313) League: B2 left: live-game checkpoint (needs the game's SaveState), migrations, restore… (`league`, `sim`)
- [x] [#314](https://github.com/npatricksmith-oss/3d-baseball/issues/314) League: B3 left: O1 refit of Value weights and awards; six separate offseason phases; long… (`league`, `sim`)
- [x] [#315](https://github.com/npatricksmith-oss/3d-baseball/issues/315) League: B3 open: rostered players settle one year younger than at startup (the startup… (`league`, `sim`)
- [x] [#316](https://github.com/npatricksmith-oss/3d-baseball/issues/316) League: B4 left: the CPU GM's daily call-up job, roster moves in the day digest, bullpen… (`league`, `sim`)
- [x] [#317](https://github.com/npatricksmith-oss/3d-baseball/issues/317) League: B5 left: moves inside a season (cuts, pool… (`league`, `sim`)
- [x] [#318](https://github.com/npatricksmith-oss/3d-baseball/issues/318) Build choices for the computer clubs' money and rosters: accepted as built (owner, 2026-12-24).
- [x] [#319](https://github.com/npatricksmith-oss/3d-baseball/issues/319) League: B5 open: rostered players are about 1.5 years younger than at startup (same cause… (`league`, `sim`)
- [x] [#320](https://github.com/npatricksmith-oss/3d-baseball/issues/320) League: B6 left: the 10-season greedy-trader test and the 50-season all-CPU test with… (`league`, `sim`)
- [x] [#321](https://github.com/npatricksmith-oss/3d-baseball/issues/321) Build choices for the trades: accepted as built (owner, 2026-12-24).
- [x] [#322](https://github.com/npatricksmith-oss/3d-baseball/issues/322) League: B6 open: CPU clubs trade seldom (3 trades in 30 clubs before opening day, then none) (`league`, `sim`)
- [ ] [#323](https://github.com/npatricksmith-oss/3d-baseball/issues/323) League: B7 left: the automatic lineup, the active 26 and the startup draft still read true… (`league`, `sim`)
- [x] [#324](https://github.com/npatricksmith-oss/3d-baseball/issues/324) Build choices for the scouting doubt: accepted as built (owner, 2026-12-24).
- [x] B7 trades between CPU clubs with the fog on (league-spec §12.1 B7 item 5): owner's choices of 2026-12-14, "Look for a better rule first" and then "Make CPU clubs trade more". Between two CPU clubs each club uses 0.15 of the fog care; offers from Nathan get full care as before.
- [x] Review of B0 to B4 (GitHub issues #8 and #11): corrected 2026-12-14, list in league-spec §12.1 "Review of B0 to B4". Second review by Astra and Neon to follow.
- [x] Build rules from the review, ruled by the owner 2026-12-14 (same list, items 4, 5 and 7): the gap at 18 is capped by the room above the physical limit (confirmed); a club that the pool cannot fill signs undrafted players of the class (confirmed); a club keeps its schedule slot for life (refused: the pattern came back every five seasons). Built in its place: fixed venue slots (parks reverse each year) and plan slots drawn again for each cycle of five seasons.
- [x] [#325](https://github.com/npatricksmith-oss/3d-baseball/issues/325) League: B8 left: a transaction list on the history page, the news and human_settings… (`league`, `sim`)
- [x] [#326](https://github.com/npatricksmith-oss/3d-baseball/issues/326) Award and Hall of Fame rules: kept (owner, 2026-12-24), with the spare-player numbers of #330. The Hall of Fame limit is a guess to check after a long league (#327).
- [x] B9 [read-only Unreal front office](media/league-screens/README.md), including scouting and physical leaders.
- [x] B9 [Unreal management](media/league-screens/README.md) for 3D playback, sim, roster and lineup moves, trades, draft priorities, settings and saving.
- [x] B9 [advanced batting, pitching and club tables, player seasons and splits](media/league-screens/README.md#what-the-stats-screens-show) through `bb_ffi`.
- [x] B9 [scouting reports, draft board, scouting difficulty and assistant](threejs-launcher.md#scouting-reports-and-the-draft) in the Three.js League Hub (#291).
- [x] B9 [contracts, cap room, general managers, trades, free agents and your own off-season](threejs-launcher.md#contracts-trades-and-free-agents) in the Three.js League Hub (#292).
- [x] [#327](https://github.com/npatricksmith-oss/3d-baseball/issues/327) League: B9 left: the assistant's switches for the winter, division news and the §7.6 long tests (`league`, `sim`)

## Statistics engine (owner's ask, 2026-12-14)

Merged in PR #28. Spec, build state and what is left: [stats-engine-spec](stats-engine-spec.md) §11. Viewers: `sim-cli stats box | games | leaders | team | league | player | value`.

- [x] Built 2026-12-15: batting, pitching and fielding lines from the event logs with splits (home/away, month, vs left/right, bases empty, men on, scoring position, loaded, late and close); three levels (regular season, playoffs, farm); AVG/OBP/SLG/OPS, OPS+, ISO, BABIP, wOBA, wRAA, wRC+, ERA, FIP, ERA+, WHIP, range runs, WAR, with constants computed from the league itself; a cache in the save that `verify` checks against the logs (save layout version unchanged); queries and CLI viewers; the offseason's general managers read results through the fog when they price players.
- [x] Review fixes 2026-12-15 (Neon, Astra; spec §10.1): each club holds results against its own scouting view; opening a save checks every cached season (checksum) and rebuilds from logs otherwise; GIDP is the scorer's ruling; ERA+ and no-innings edges; OPS+ park factor; pitching splits have outs; walk-off halves left out whole; career rates season by season; `verify` names rows and finds orphans; viewer fixes.
- [ ] [#328](https://github.com/npatricksmith-oss/3d-baseball/issues/328) Stats: From those reviews, deferred (spec §11 items 2, 12, 13, 14): a retired player's age… (`league`, `sim`)
- [x] [#329](https://github.com/npatricksmith-oss/3d-baseball/issues/329) Stats: Owner: how much should results count in what clubs pay? (`league`, `sim`)
- [x] [#330](https://github.com/npatricksmith-oss/3d-baseball/issues/330) Awards and the Stats screen both use FanGraphs' numbers for position and spare player (owner, 2026-12-24).
- [x] [#331](https://github.com/npatricksmith-oss/3d-baseball/issues/331) Stats: putouts, assists, errors, fielding percentage and unearned runs (2026-12-25).
- [x] [#874](https://github.com/npatricksmith-oss/3d-baseball/issues/874) Stats: park factors, extra bases taken and outs on the bases, and a full season against MLB (2026-12-26, [note](calibration/2026-12-26-full-season.md)).
