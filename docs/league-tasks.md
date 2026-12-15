# League build (owner priority)

[Task list](../TASKS.md) · Updated 2026-12-15

PR #26 merged B0–B8. See [league-spec §12.1](league-spec.md#121-build-state) for coverage and M6 dependencies.

- [?] Owner to confirm the build choices in league-spec §5.6 (40 start classes, selection by role) and §2.2 (rival rule, four series in a row).
- [ ] B0 gate: runs 3.37 a team game is under the 3.5 floor, as the average-player game is (3.30); not a league fault ([note](calibration/2026-12-14-league-b0-gate.md)).
- [ ] B1 left: parks (the game takes only the reference park), load hand-off and the 26-man game (M6).
- [ ] B2 left: live-game checkpoint (needs the game's `SaveState`), migrations, restore points, crash test, export commands.
- [ ] B3 left: O1 refit of Value weights and awards; six separate offseason phases; long tests with games (a full season is about 30 minutes here). Interim rules in §12.1: every rostered player grows as a full-time player; no money; one GM rule.
- [ ] B3 open: rostered players settle one year younger than at startup (the startup history keeps by Value now, clubs keep by worth). Use the clubs' rule in the startup history, or accept.
- [ ] B4 left: load and fatigue across days, bullpen roles (both M6), the CPU GM's daily call-up job, roster moves in the day digest. Built: farm schedule, farm games, real playing time for hitters, call-ups with the ten-day rule.
- [ ] B5 left: O1 refit of the Value weights; moves inside a season (cuts, pool signings, daily call-ups, deadline mode); Nathan's own re-sign and free-agent turns; `transaction` table; 50 seasons with games. Built: money rules, cap, dead money, rookie clock, asks by rank, startup contracts, CPU general managers (3 modes, 8 personalities), re-sign, five-round free agency with traits, cut-down under the cap, save tables.
- [?] B5 build rules for the owner to confirm (league-spec §12.1 B5): rank by Value above the role's level; the cap check keeps room for every free place at the least salary; each general manager keeps $1.5M free; one third of a league are Contenders and one third Rebuilders; personalities drawn with equal chance.
- [ ] B5 open: rostered players are about 1.5 years younger than at startup (same cause as the B3 open item).
- [ ] B6 left: the 10-season greedy-trader test and the 50-season all-CPU test with games; the mode pick at the deadline; the winter trade window; one offer a week to Nathan. Built: trade rules, worth, the other club's answer with a reason, "What would it take?", "Shop Player", weekly CPU trades, save. A greedy trader without games gains $0 (30 clubs) and $0.8M (12 clubs).
- [?] B6 build rules for the owner to confirm (league-spec §12.1 B6): displacement in place of the -40%; mode and liking at half strength in a trade; a club never loses more than 10% of the true worth it sends; a club's own cut is not a gain of a trade; uneven trades cut down or sign at once.
- [ ] B6 open: CPU clubs trade seldom (3 trades in 30 clubs before opening day, then none). More trades need looser rules, and then a greedy trader gains more.
- [ ] B7 left: the automatic lineup, the active 26 and the startup draft still read true values; difficulty as scouting quality. Built: reports (exact measured values, ranges, potential, fixed error by club), playing time, own draft boards, general managers read reports only (source-scan test), fog off as a league option, fog pricing in trades, save, `sim-cli league scout`.
- [?] B7 build rules for the owner to confirm (league-spec §12.1 B7): a club prices a player of its own at the high end of its range (the spec has only the low end for a player it buys); playing time of the players of a new league.
- [x] B7 trades between CPU clubs with the fog on (league-spec §12.1 B7 item 5): owner's choices of 2026-12-14, "Look for a better rule first" and then "Make CPU clubs trade more". Between two CPU clubs each club uses 0.15 of the fog care; offers from Nathan get full care as before.
- [x] Review of B0 to B4 (GitHub issues #8 and #11): corrected 2026-12-14, list in league-spec §12.1 "Review of B0 to B4". Second review by Astra and Neon to follow.
- [x] Build rules from the review, ruled by the owner 2026-12-14 (same list, items 4, 5 and 7): the gap at 18 is capped by the room above the physical limit (confirmed); a club that the pool cannot fill signs undrafted players of the class (confirmed); a club keeps its schedule slot for life (refused: the pattern came back every five seasons). Built in its place: fixed venue slots (parks reverse each year) and plan slots drawn again for each cycle of five seasons.
- [ ] B8 left: a transaction list on the history page, the `news` and `human_settings` tables, farm-league awards, draft-pick trades (L11). Built: season score from the logs, MVP, Pitcher, Rookie and nine Gold Gloves a league, career lines, record book, Hall of Fame, news, `sim-cli league history`.
- [?] B8 formulas for the owner to settle (league-spec §13 item 8, §12.1 B8): the linear weights, 20 runs a 600 plate appearances for a replacement hitter, a replacement pitcher a quarter worse than the league, 0.75 runs a fielding play, the rookie limit, the Hall of Fame bar of 500 runs.
- [x] B9 [read-only Unreal front office](media/league-screens/README.md), including scouting and physical leaders.
- [ ] B9 left: play, sim, roster moves, trades, draft, signings, settings. Run §7.6 long tests.
