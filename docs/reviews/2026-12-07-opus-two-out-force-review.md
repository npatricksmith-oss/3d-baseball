# Review: with two out, infielders take the force at second when it is clearly the easier out

Reviewer: Claude Opus 5.5, high effort, independent (wrote none of this change). 2026-12-07.
Branch `claude/project-thread-2mtnkd` head `0109c92`, against main `782a888`. Brief: [REVIEW-two-out-force.md](REVIEW-two-out-force.md).

## Summary

The change does what it says, and it is safe: it does not change runs, determinism or what a fielder can know, and the force throws it adds almost never fail. The main fault the owner asked about is fixed: shortstops now take the force at second about as often as MLB shortstops.

But the match with MLB is weaker than the note says:

- On 750 new games (seed sets 7, 8, 9), third basemen take second on 22% of the chances (MLB 2024: 36%), not 32%. The author's dump on his own set 0 gives 35%, on set 7 27%. A 250-game set is too small for this check.
- Second basemen near the bag take second 75–94% of the time (MLB 45–68%). These are nearly all carries, which the "sure carry wins" branch decides; the two fitted numbers do not touch them.
- Outside the measured case (runner on first only): with the bases loaded, the pitcher now throws home on 48% of comebackers (MLB 13%), and the third baseman steps on third on 45% (MLB 15%).
- The moment that fixes his choice is a one-tick window that the code misses on about 12% of throws.

No finding blocks a merge on safety. The P2 items are about how well the choice matches MLB and about one fragile piece of logic.

## Findings

### P2-1. The choice moment is a one-tick window, and 12% of throws miss it

`holder_act` saves `two_out_pick` (and writes the "decide" record) only on the tick when `since` is in `[earliest_s, earliest_s + DT − 1e-9)`. Two things make that tick go by unseen:

- `earliest_s` changes from tick to tick. It depends on the target base (the turn) and on the kind of set-up. In seed 7000028 play 89, the shortstop's set-up for second went from a routine throw (earliest 0.54 s) to the underhand flip (0.35 s) at `since` = 0.333 s. On the next tick `since` was already past the flip's window.
- `earliest_s` can be an exact number of ticks. The flip is 0.35 s = 21 ticks. Rounding puts `since` a hair under 0.35 on tick 21, so he returns, and on tick 22 (0.3667 s) he is past the window. Seen in seed 7000055 play 238: the second baseman's earliest was 0.3500 on every tick, and there was no decide record.

Measured (750 games, sets 7–9, runner on first only, two out): 124 of 1,027 infield throws had no decide record (second basemen 52, shortstops 51, first basemen 14, pitchers 6, third basemen 1). On those plays no choice is held, and the old tick-by-tick re-weighing applies. The note says this re-weighing cut third basemen from 32% to 11%. Today the missed plays are mostly flips near the bag, where the choice is second anyway, so the effect on the shares is small. But any later change to set-up times can make the window miss more often. The dump also falls back to the throw-time table on those plays (`unwrap_or(t)`), so the fit mixed two timing definitions on about 12% of its rows.

Fix: make the pick a latch, not a window. Set it on the first tick with `since >= su.earliest_s` while no choice has been made since the catch (a `decided` flag, or an `Option` cleared at the catch), and write the "decide" record there too. Add a test with a flip (earliest = 21 ticks).

### P2-2. The "sure carry" branch is not fitted, and it overshoots MLB where carries happen

`force_wins` takes any carry with at least `SAFE_MARGIN_S` (0.25 s) in hand over a throw to first, and keeps any sure carry to first over a throw elsewhere. `two_out_force_sure_s` and `two_out_force_sooner_s` do not apply to carries. Where a carry is possible, the share goes above MLB's:

| Fielder, case (750 new games) | Sim after | MLB 2024 | Sim before |
|---|---|---|---|
| Second baseman, runner on first, 0° from the line to centre field | 94% to second (n 17; 14 carries) | 45% (n 20) | – |
| Second baseman, runner on first, 5° | 75% (n 44; 22 carries) | 68% (n 31) | – |
| Third baseman, bases loaded, steps on third | 45% (29 of 64) | 15% (13 of 88) | 29% (18 of 62) |

With the old value rule, a carry won only on an exact tie. Now a 0.25 s carry beats a throw to first that had 1 s or more in hand. A real fielder near the bag steps on it, so the direction is right. But MLB second basemen at the bag still go to first about half the time, and MLB third basemen with the bases loaded step on third much less often than the sim's do. Either give carries the same "clearly easier" test, or state in the spec that the carry branch is unfitted and list these shares as a known gap.

Also, "weighted to MLB's spots, second basemen 14%" (note §4) is the sum of two errors that cancel: too many at 0–5° (above) and too few at 15–25° (sim 14 / 0 / 0%, MLB 31 / 14 / 6%). With my counts the weighted share is about 10%. The sim's curve by spot is a step; MLB's is a slope.

### P2-3. Out of sample: with the bases loaded, the pitcher throws home half the time

The rule covers every two-out force (third, home). I measured all two-out base states on 750 new games before and after, and compared them with MLB 2024 (same Statcast query, first out by description):

| Base state, fielder | Sim before | Sim after | MLB 2024 |
|---|---|---|---|
| Loaded, pitcher: out at home | 0 of 31 | 15 of 31 (48%) | 4 of 31 (13%) |
| Loaded, third baseman: 1st / 2nd / 3rd | 71 / 0 / 29% | 34 / 19 / 45% | 53 / 32 / 15% |
| Loaded, shortstop: to second | 4% | 52% | 47% |
| First and second, shortstop: to second | 3% | 66% | 54% |
| First and second, second baseman: to second | 6% | 29% | 14% |
| First and second, third baseman: 1st / 2nd / 3rd | 83 / 0 / 17% | 51 / 18 / 31% | 52 / 21 / 27% |
| First and third, third baseman: to second | 0% | 18% | 35% |

Most cases move toward MLB, which is good. The pitcher's throw home is the clear overshoot. He fields the ball facing home, and the turn to first makes the throw home "0.3 s sooner". MLB pitchers mostly take first anyway. All 15 throws home got the out, so runs do not change. This is the realism of the choice only.

There is no problem with a third baseman a step from third throwing to first. I checked every play where he was within 6 m of third and threw to first: the runner from second had already passed third (his throw margin to third was −0.9 to −2.2 s). That is the same before and after the change.

Suggest: limit the rule to the measured case (force at second), or measure the pitcher and loaded cases and say in the spec that they are not fitted.

### P2-4. The fit's precision is overstated: 250-game sets vary by about 8 points for third basemen

| Third baseman, runner on first, two out | Share to second |
|---|---|
| Author, 1,000 games, sets 0–3 | 32% |
| Author's dump, set 0 (250 games, my run) | 35% (n 113) |
| Author's dump, set 7 (250 games, my run) | 27% (n 102) |
| My probe, sets 7–9 (750 games) | 22% (n 293) |
| MLB 2024 | 36% (n 665) |

My probe and the author's dump give the same counts on set 7 for every fielder, so the counting is the same. The differences are between games. The parameters were fitted on about 1,000 games, where the third baseman's share has a sampling error of ±2–3 points. A grid search on two thresholds can then fit the noise. Shortstops (61–66% against 55–57%) and second basemen (35–36% against 15%) are stable across sets. Suggest: report the fit and the checks on at least 2,000 games, or with the spread between seed sets.

### P3-1. The note's MLB table does not reproduce; the shares do, except third basemen

With the query in the script header (2024 regular season, ground balls, two out, one month a call), I get 2,800 two-out infield grounders with a runner on first only. The note's table adds up to 4,355. My counts by fielder (to first / to second): pitcher 234 / 4, first baseman 373 / 4, second baseman 710 / 128, third baseman 425 / 240, shortstop 350 / 460. That gives 1.7 / 1.1 / 15.3 / 36.1 / 56.8%. These agree with the spec's 1 / 1 / 15 / 35 / 55, but not with the note's table for third basemen (690 / 324 = 32%). The fit script uses 35. Please correct the note's counts, and say which pull made them.

### P3-2. The comparison is not a strict order when there are two forces

`better` uses the pair test only between the batter's sure out at first and one force. Between two forces it uses the value rule. With runners on first and second: if the force at second passes the pair test, it replaces first; then the force at third can replace second on the larger margin, even when third alone would not have beaten first. The out is still a sure force, so no bad play results, but the spec's sentence "a force elsewhere is taken only when it is clearly the easier out" is not always true. The result also depends on the list order: if the batter were not listed first, a clearly easier force could lose. `game.rs` lists the batter first, so this cannot happen in games today. Suggest: either pick the best force first and then test it against first, or note the dependency on list order in a comment.

### P3-3. The new test does not exercise the held choice

`with_two_out_the_force_at_second_is_taken_only_when_clearly_easier` is a fair spec test. It checks the fixture's times against the spec's two numbers, then checks the base he throws to. It is not a restatement of the code. But the fixture sets `sim.t = 3.0` with `up_at = 1.0`, so the decide tick is never reached and `two_out_pick` is never set. There is no test of the held choice (the part that moved third basemen from 11% to 32%), of the carry branch, or of a table with two forces. Add one test where the choice made at the earliest release holds while the margins shrink during set-up, and drops when the picked out falls under the gate.

### P3-4. Small items

- `observations.md`: "third basemen 3 in 10, about as often as major-league fielders" overstates the match (see P2-4). Second basemen at 2–3 times the MLB rate are not mentioned.
- The `throw_choice_probe` example's action count now includes "decide" records. This affects the diagnostics only.
- `iso_flips` does not flip `two_out_pick`. Only the holder reads it, so nothing leaks today. Adding the flip would keep it that way.
- Spec sentence "the choice matches MLB by both (note §4)": true for shortstops and for third basemen by speed in shape. Not true for second basemen by spot (P2-2), and third basemen are low on new seeds (P2-4).
- The fitted thresholds depend on the infielders' start and exchange times. The infield start change (0.25 → 0.15 s, proposed) shifts every decide margin, so a refit will be due then. Say so next to the parameters.

## Answers to the brief's questions

1. **Comparator.** Not a strict order with two forces (P3-2). The result is safe in games because the batter is listed first. The `two_out_pick` override uses the same gate as the fold, so it cannot choose a filtered option. It holds only a choice that is still in the pair (the batter's sure out at first, or a force elsewhere). When first stops being sure, the value rule decides again. It does not leave a fielder waiting for ever: the wait for the cover man is inside the option's ball time, and the override lets go once p falls under the gate. Hurry still works, because the margins come from the held option. Forces at second after the change: median margin 0.53 s, 7 of 339 under 0.25 s. The window that sets the pick is fragile (P2-1).
2. **Like for like.** Counting the sim's plays the MLB way (only plays whose first out is the batter at first or the runner at second) changes no share by more than 2 points (sets 7–9: second basemen 35 → 33%, third basemen 22 → 23%, shortstops 66 → 65%). On new seeds the shares are P 0, 1B 6, 2B 35, 3B 22, SS 66% (MLB 2, 1, 15, 36, 57). The first basemen's 6% comes from balls the sim's first baseman fields 10–25° from the centre-field line, where MLB second basemen field them. In MLB's first-baseman zone (30–55°) the sim gives 0%, as MLB does. Statcast's `hc_x`/`hc_y` is where the ball was first fielded; the sim uses the holder's spot at the decide tick, a few tenths of a second later. The difference is small.
3. **Fitted numbers.** These are behaviour parameters of one decision, fitted to direct MLB data for that decision. They are not tuned to runs or another aggregate. I do not count them as a fudge factor under AGENTS.md, provided they stay tagged [E, fitted], and the spec says which shares were the targets and which were checks. Weak points: they hold only with the hurried earliest-release times (set-up times gave no fit, so the numbers also absorb the sim's set-up model); the fit is noisy (P2-4); the carry branch is unfitted (P2-2). The Gelfius quote: I could not find a copy of *Situation Baseball* (2012) or the quoted words online. Please give a page number or a URL. As quoted, it supports the form (first by default, the force only when easier), not the numbers. The note says so.
4. **Scope.** P2-3. The third baseman near third throwing to first is not a fault of this change, and the runner had passed third on those plays.
5. **Failures.** Runner on first, two out, new seeds: 355 tries at second (throw or carry), 17 without an out at second. Of those, 11 were carries toward second that the fielder gave up for a throw to first, and the batter was out. This was there before the change too: 12 of 47 carries on main. 4 throws ended with nobody out (as for drops by the receiver; MLB has a few such errors too). 1 throw was late at second and the batter was then out at first. 1 was odd (the batter out at second). So 5 of 355 tries (1.4%) cost the out. MLB 2024: 17 fielder's choices with nobody out among 2,800 plays, most with an error. Runs: the author's standard run gives 3.80 → 3.79 [3.70 → 3.69]; my standard run on `0109c92` gives the same: 3.79 [3.69].
6. **Tests and invariants.** Full suite on `0109c92`: 647 passed, 0 failed. Determinism: the pick is stored outside the trace flag, so tracing does not change the game. No hash maps and no new math. The pick holds only the fielder's own earlier choice (his memory). The new test is a fair spec test but does not test the held choice (P3-3).

## Verification

- Probe: `rv_two_out_probe` (reviewer's, not committed), on `0109c92` and on `782a888`. Seed sets 7, 8, 9, 250 games each (seed = set × 1,000,003 + i), every two-out play with a runner on first where an infielder made the first throw or carry. It records the base state, the fielder, his spot, the base he went to, the first out made and the decide-tick margins.
- The author's `two_out_choice_dump` on sets 0 and 7: on set 7 its counts equal my probe's for every fielder.
- Statcast 2024: seven monthly CSVs with the query in `two_out_choice_mlb.py`; I ran that script and my own counts by base state.
- A debug print, used once and then removed (the worktree is clean again), of `since` / `earliest_s` / `set_s` for two plays without a decide record (P2-1).
- Full test suite on `0109c92` (sources touched, `cargo test --workspace`, cloud, 4 CPUs): 647 passed, 0 failed, 4 ignored (the usual long ones). The new test and `throw_choices.rs` pass.
- Standard run on `0109c92` (`sim-cli games --n 300`, seeds 0 [1000], built without Rerun): runs 3.79 [3.69], K% 19.2 [19.2], BB% 11.9 [12.1], HR/PA 2.31% [2.17%], reached on BIP 34.1% [33.4%], GB hit .286. Equal to the author's ledger row. Runs do not move.

## Resolution

Author thread, 2026-12-07, on `d7ecba3` (note [2026-12-07-two-out-force.md](../calibration/2026-12-07-two-out-force.md) rewritten).

- **P2-1 fixed.** The choice is a latch (`two_out_decided`, cleared at each catch). It is set at the first tick with `since >= earliest_s`, or when he sets off carrying the ball, and the "decide" record is written there. Test `with_two_out_the_choice_made_holds_while_he_gets_set` (held choice kept while the margin shrinks; tick-by-tick weighing goes to first; dropped when the runner jumps 6 m nearer).
- **P2-2 fixed.** A carry takes the same test as a throw (0.5 s in hand, 0.3 s sooner). Second basemen at 0° now take second 82% (MLB 45%), at 5° 57% (68%). Still a step, not MLB's slope; recorded in the note §6. The weighted 2B figure is now reported with its coverage (68%) and its cancelling errors.
- **P2-3 fixed by scope.** The rule covers only the force at second. Bases loaded: pitcher home 1% (MLB 13, main 0), third baseman on third 27% (MLB 15, main 29). Recorded as unfitted in the note and the spec.
- **P2-4 fixed.** Measured on 2,000 games (eight sets of 250) with the spread by set: third baseman 29% (20–35; MLB 36), second baseman 30% (22–36; 15), shortstop 60% (52–65; 57).
- **P3-1 fixed.** The note's table now has the runner-on-first-only counts (same as the reviewer's); the first table did not take out plays with other runners on.
- **P3-2.** With the rule only on the force at second, the order is not strict only with two forces on; this, and the dependence on the batter being listed first, is now in the code comment.
- **P3-3 fixed** (the test above).
- **P3-4.** observations wording corrected (second basemen named); iso flip for the pick added; spec sentence corrected; the refit-on-start/exchange-change note is in the spec and note. The `throw_choice_probe` count of "decide" records: deferred (diagnostics only).
- **Gelfius quote.** Situation "2nd – 3", as shown in the book's preview on its AbeBooks listing (URL in the note), read 2026-12-07.
