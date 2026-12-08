# Review: outfielders start at MLB's league-average spots (short doubles) (Opus, high effort)

Branch `claude/project-thread-g6pnrh` at `fcf9b14`, against main `4df987f`. Brief: `REVIEW-short-doubles.md`. The reviewer wrote none of the change. Nothing in the repository was edited or committed. All trials ran in scratch worktrees (`/home/user/base` at `4df987f`, `/home/user/scratch` at `fcf9b14`), and all MLB data was fetched again from Baseball Savant on 2026-12-08.

## Summary

The change is correct and sourced. Keep it.

- The six outfield spots are exactly Savant's 2024 numbers (fetched again: same to 0.1 ft and 0.1°). The sign, the feet-to-metres conversion and the batter sides are right.
- On a seed set the author did not use (games 2000–2599), the change does what the note says at the foul lines: line liners landing 50–65 m give extra bases .03 → .25 (note: .06 → .23), and doubles at the wall fall from 50% to 34% of doubles.
- The full test suite passes (648 passed, 0 failed, 4 ignored). No invariant is broken.

No P1. Three P2 findings change what the note and the ledger say, and one of them is a cost the owner must know before the merge:

1. **The MLB side of the comparison drops the corner doubles.** The scripts remove every MLB ball fielded more than 46° from centre. These are fair balls that rolled into the corner, and 92% of them are doubles or triples. With them counted, MLB makes **.070 doubles per ball in play, not .059**, and line liners at 50–95 m give extra bases at about .35, not .25–.31. The corner result is then better than the note says (no overshoot at 65–80 m). But the claim "the doubles total is right" is wrong: the sim makes .059, about 15% short.
2. **The gaps are now covered too well.** Deep balls (95–125 m) into the gaps now fall for hits .17 of the time (MLB .24; before the change .29). This is where the line-drive and fly-ball hits, and the runs, are lost. It agrees with the known excess of deep catches (the in-and-back note). The ledger says the run drop is "not explained"; it can name this.
3. **First to home on a double falls far below MLB.** New seeds: 42.4% → 25.8% (MLB 38–39%); with two out 63% → 39% (MLB 52%). The fault is old (the runner holds at third on doubles fielded 80–105 m), but the change moves many more doubles into that band. A rate that matched MLB after two merged fixes would be 13 points under it after this merge.

## Findings

### P2-1. The MLB filter at 46° removes the corner doubles; corrected numbers

`analysis/statcast/doubles_by_direction.py` and `liner_xbh_by_carry.py` skip every MLB row with `abs(angle) > 46` (angle from `hc_x`, `hc_y`). For MLB that angle is where the ball was **fielded**. A fair liner or grounder down the line often rolls into the corner and is picked up in foul ground. The sim side uses the **landing** point, which is always fair, so the sim keeps all of those balls and MLB loses them.

How large (MLB 2024, 124,207 balls in play):

| Line liners (10–25°, ≥30° from centre), carry | All fair balls: n, XBH | Filter at 46°: n, XBH | Balls removed: n, XBH |
|---|---|---|---|
| 30–50 m | 1136, .139 | 929, .059 | 207, .498 |
| 50–65 m | 1987, .352 | 1683, .250 | 304, .918 |
| 65–80 m | 2035, .346 | 1809, .274 | 226, .929 |
| 80–95 m | 1916, .364 | 1756, .310 | 160, .956 |
| 95–110 m | 1106, .442 | 1071, .426 | 35, .943 |

17% of all MLB doubles are fielded past 46°. Ground balls down the line: doubles per ball .063, not .043.

My correction keeps an MLB ball fielded past 46° when it is a hit and was fielded 30 m or more from home (so that foul-ground catches and plays in front of the plate stay out), and puts it in the line band. With the filter at 46° my script gives the note's MLB numbers exactly (.059, .25, .27, .31, .043, .263), so the only difference is the filter.

Corrected, on new seeds 2000–2599 (600 games, before → after; MLB corrected):

| Line liners, XBH per ball | MLB | before | after |
|---|---|---|---|
| 30–50 m | .15 | .02 | .14 |
| 50–65 m | .35 | .03 | .25 |
| 65–80 m | .35 | .21 | .41 |
| 80–95 m | .36 | .28 | .49 |
| 95–110 m | .44 | .21 | .34 |

| Doubles per ball in play | MLB | before | after |
|---|---|---|---|
| All | **.070** | .056 | .059 |
| Ground balls, line | .063 | .017 | .058 |
| Liners, line | .327 | .168 | .356 |
| Liners, mid (15–30°) | .151 | .237 | .132 |
| Liners, centre | .128 | .196 | .161 |

Share of doubles within 30° of a line: MLB .58, before .24, after .51.

So: at the lines the change now matches MLB well, better than the note says. The sim still has too few doubles overall (.059 against .070). The note's "doubles per BIP unchanged (.056 → .057, MLB .059)" and "the doubles total is right" should be corrected, and the two scripts fixed. (The doubles-by-depth table in note §3 comes from `mlb_doubles_by_depth.py`, which has no filter; it is right.)

Note the hit rate of line liners at 80–95 m: MLB .49, after .63 (before .46). These fall in near the corner man's depth. On the first-base side it is .67 against MLB .45. The sim's spray differs from MLB's (too many balls to the opposite field), and MLB's spots fit MLB's spray, so this is not a reason to move the spots. It is worth one line in the note.

### P2-2. Deep balls into the gaps are now caught too often; this is where the runs go

Air balls (10–50°), hit per ball, home runs left out, new seeds:

| Band | MLB | before | after |
|---|---|---|---|
| Line (≥30°) | .490 | .362 | .421 |
| Mid (15–30°) | .366 | .391 | **.318** |
| Centre (<15°) | .326 | .324 | .305 |

The same, for balls landing 95–125 m (MLB: carry):

| Band | MLB | before | after |
|---|---|---|---|
| Line | .296 | .119 | .184 |
| Mid | .238 | .287 | **.174** |
| Centre | .138 | .153 | .136 |

Mid liners 95–110 m give extra bases .22 (MLB .30, before .42); 110–125 m .57 (MLB .81, before .79). Mid flies 110–125 m fall in .16 of the time (MLB .30, before .28). Each of these differences is about four standard errors or more.

Before the change the gaps were a little too open and the lines far too closed; the two errors offset. Now the lines are close and the gaps are too closed. All three outfielders stand nearer the gaps, which is MLB's choice for MLB's hitters, so the spots are not the fault. The fault is the one the in-and-back note found: sim outfielders catch too many deep balls (going straight back +9 points over MLB, deep +14). This change exposes it.

Effect on the game: line-drive hit .629 → .618 and .630 → .623 on the two new seed sets (MLB .628; the note gives .651 → .629 and .632 → .621). Runs on four seed sets of 300 games: 4.01 → 3.75, 3.85 → 3.86 (author), 3.85 → 3.84, 3.97 → 3.80 (new). The mean change is about −0.11 runs a game, away from MLB's 4.4.

Proposed: the ledger's "Open" column and note §4 name this cause in place of "not explained beyond the LD hit drop", and the deep-catch lead goes up in TASKS.md.

### P2-3. First to home on a double: from about MLB to 13 points under

`runner_rates`, 600 games from seed 2000 (not the author's seeds):

| | before | after | MLB 2024 |
|---|---|---|---|
| First to home on a double | 42.4% | 25.8% | 38.1% (Retrosheet 39.1%) |
| by outs 0 / 1 / 2 | 19 / 29 / 63% | 15 / 13 / 39% | 28.6 / 32.0 / 52.3% |
| First to third on a single | 22.5% | 24.3% | 31.7% |
| Batter out stretching, per team-game | 0.115 | 0.083 | 0.058 |

The author's seeds gave the same direction (36.9 → 26.2%). `double_race_probe` on the new seeds shows where the runner is lost:

| Doubles fielded | share before → after | runner scores, before → after (0–1 out) |
|---|---|---|
| 80–95 m | 5% → 13% | 0 → 0 |
| 95–105 m | 16% → 31% | .14 → .09 |
| 105–115 m | 24% → 17% | .19 → .16 |
| 115 m and deeper | 54% → 36% | .35 → .28 |

On doubles fielded 80–105 m the outfielder has the ball at about 5.2 s and lets it go at 6.2 s; the relay man has it at 8.1–8.4 s. The runner who stops at third gets there at 7.3 s, about a second before the relay man has the ball. MLB runners score 27–31% from these depths (note §5); the sim's score 0–9%. So the agreement in note §5 holds: this is an old fault in the race home (pickup, relay, or the runner's or coach's choice), and the change only moves doubles into the band where it shows.

But it is a real cost. First to home on a double was brought to MLB's rate by two merged changes this week (held runner reads the drop, Q120). After this merge it is 12–13 points under MLB on both seed sets, and the two-out rate 13 points under. The owner should know this before the merge, in plain words, with the choice: merge now and fix the race home next, or hold the merge until the race-home fix is ready. I lean to merging now, because the spots are measured and the fault they show is old, but that is the owner's call.

### P3-1. Where the constants come from

The doc comment on `SAVANT_OUTFIELD_RHB` and agent-models §5.9 say the values are PA-weighted means of the per-batter data (`type=player_at_bat`, all base states, any shading). They are, in fact, the league query `type=player&firstBase=0&shift=0` (bases empty, not shaded; n 53,775 right-handed and 19,287 left-handed, as `league_by_hand_position_data` in the JSON says). The per-batter data gives nearly the same spots (within 1.5 ft and 0.4°), so the game is not affected. Correct the text.

Also, for the record (fetched 2026-12-08): with runners in scoring position (`firstBase=27`) MLB outfielders stand 2–3 ft shallower; with a runner on first only, the same as bases empty; against shaded left-handed batters (`shift=1`) 1–2 ft deeper. One table for all states is a fair simplification. The note says this already.

### P3-2. The frozen-play replays: honest, but the comment overstates

Replaying every frozen play from the old spots is honest. I ran the 40 frozen plays with the new spots (scratch copy, `of_home: None`): the same 8 fail. I traced three:

- **Seed 23 play 94** (throw past the double cut): with the new spots the second baseman covers first, and the first baseman is the only cutoff man, with no relay man in front of him. When the throw goes to second, first is already covered, so the first baseman has no job. That is right. The premise changed; the test only checked part of its premise.
- **Seed 11 play 203** (no corner man on the cutoff while the ball is up): the first baseman now joins the double cut 0.05 s before the ball lands (before: 0.01 s after). A one-tick timing shift, not a new fault.
- **Seed 207 play 66** (the left fielder's pop-up): the left fielder starts 1.9 m from his old spot, gets to the same point at the same moment (5.97 s), and the ball goes off his glove (a muff draw) in place of a catch. Not a set-up fault.

So I found no fault hidden by the old spots. But the comment on `old_of_spots` says "What they check is the infielders' jobs and throws": three of the replayed plays (155-23, 207-66, 264-109) check the outfielders' set-up and catch. Say so. Separately, on 207-66 with the new spots the left fielder needs 3.2 s after the muff to pick up a ball that lies within about 6 m of him; that may be worth a look later (not this change).

### P3-3. A re-aimed lab test's comment

`until_someone_is_sure_everyone_who_can_catch_it_goes`: the comment says that at 28 m the centre fielder, "now going more straight back, is sure at once". The main reason the old ball no longer works is that the centre fielder now stands 2.9 m toward right field: the old landing point is 25.4 m from his new spot, not 28 m. The new landing (30 and 31.5 m from the two men) keeps the premise, and the test still tests what its name says. Only the explanation needs a fix. The other two re-aimed tests (the pop-up and the centre-field fly; the two liners at the left fielder) keep their premises and their asserts.

## Answers to the brief's questions

1. **Spots.** Re-fetched from Savant (`/visuals/position_data?type=player&firstBase=0&shift=0&batSide=R|L&season=2024&attempts=1`, PA-weighted Cartesian means of `avg_norm_start_pos_x/y`): RHB LF 302.7 / −26.2°, CF 322.5 / +1.7°, RF 291.2 / +28.1°; LHB 290.2 / −28.8°, 320.9 / −2.1°, 300.8 / +25.8°. Same as the constants. Sign: `pos_id 7` (left fielder) has negative x, so +x is toward first base, as in the sim; and the per-batter shade correlates positively with each batter's fly direction measured from `hc_x`, whose sign is known. Sides: the pull-side corner man is the deep one (RHB LF 302.7, LHB RF 300.8), and the two sides mirror each other within 2 ft and 0.5°. Conversion: my polar-to-metres numbers match the test's to 0.1 mm. Moment: Statcast's start position is at the pitch's release. The sim's outfielders stand at that spot until they start, 0.15 s after contact; that start was fitted to Statcast's jump, which also counts from the release. So the spots and the start agree.
2. **Fair comparison.** The direction definitions are fine except for the 46° filter (P2-1), which biased MLB's line-band numbers down. Fielded point against landing point is acceptable: liners hit 50–65 m are fielded at a median 80 m in MLB (my check: 79.7 m), and MLB caught liners have their hit point at the carry (median 0.2 m past). The new-seed table reproduces the note's direction.
3. **Costs.** The overshoot at 65–95 m mostly goes away with the corrected MLB numbers (P2-1). Gap coverage is now too good (P2-2), and it explains the run and line-drive drop. First to home on a double is the main cost (P2-3).
4. **Tests.** P3-2 and P3-3.
5. **Invariants.** `of_home` is `None` in `game.rs`, `examples/bip_sweep.rs`, `examples/grounder.rs` and the `live.rs` test fixture; `Some` only in `tests/throw_choices.rs`. The display of the fielders before the pitch (`game.rs`, `viz.standing`) uses the same `home_positions_for`, so picture and play agree. No agent code changed, no new random draw, no outcome roll.

## Verification

- `cargo test --workspace` on `fcf9b14` (`CARGO_TARGET_DIR=sim/target/review-probes`): 648 passed, 0 failed, 4 ignored.
- `tests/throw_choices.rs` with `of_home: None` (scratch): 32 passed, 8 failed (the same 8 the author names); three traced with `job_trace` and `read_trace` (P3-2).
- Standard run, 300 games each, `sim-cli` without Rerun, `4df987f` → `fcf9b14`: seed 2000 runs 3.85 → 3.84, K 19.3 → 19.0, BB 11.7 → 12.0, HR/PA 2.20 → 2.09%, GB/LD/FB hit .280/.629/.082 → .292/.618/.078; seed 3000 runs 3.97 → 3.80, K 19.5 → 19.7, BB 12.0 → 12.0, HR/PA 2.44 → 2.39%, GB/LD/FB .296/.630/.089 → .283/.623/.082.
- `bip_double_probe`, `runner_rates`, `double_race_probe`: 600 games from seed 2000, before and after (`batter_race_probe` and `double_race_probe` copied into the `4df987f` worktree to run there).
- MLB: Savant `statcast_search/csv`, 2024 regular season, balls in play, weekly windows (124,207 rows, no duplicates); Savant positioning endpoint as in answer 1. Review scripts (not committed): `/tmp/revscripts/ana.py`, `ana2.py`, `mlbchk.py`; with `AUTHOR=1`, `ana.py` uses the author's 46° filter and reproduces the note's MLB numbers.

## Resolution

2026-12-08, author thread. Owner chose to merge now and fix the runner from first next (P2-3).

- P2-1 fixed: both scripts keep MLB hits fielded past 46° and 30 m or more out, in the line band. Note §2-3 tables and text corrected (MLB doubles per BIP .070; line liners .35; "doubles total is right" withdrawn; the 80-95 m hit-rate line added).
- P2-2 accepted: note §4 and the ledger name the deep-gap catches as where the runs go; the deep-catch excess is the open lead (outfield in-and-back note).
- P2-3 accepted, owner informed: merged now; next task is the runner from first on doubles (race home, early pickup).
- P3-1 fixed: source text in `play.rs` and agent-models §5.9 now names the league query.
- P3-2 fixed: `old_of_spots` comment names the three outfield plays and the review's trace. The 3.2 s pickup after the muff on seed 207 play 66 is not looked at here.
- P3-3 fixed: comment on the re-aimed gap-fly test.
