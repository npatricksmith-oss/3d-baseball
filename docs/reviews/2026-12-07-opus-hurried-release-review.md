# Review: a hurried throw cannot cut the exchange (2026-12-07)

Reviewer: Opus 5.5, high effort. I wrote none of this change.
Branch `claude/project-thread-e9th0j`, head `863cf36`, against main `303edfe` (code `8dd98f9`; note, spec, ledger, TASKS `e742409`; test fixture `9b9e263`; ledger `863cf36`). Brief: `REVIEW-hurried-release.md`.

## Result

The code does what the note says, the tests pass, and the games are deterministic. But the main claim of the change is not what its source says. I found one P1 and four P2.

- **P1-1. The source does not support `RUSH_MIN_FRAC` = 1.** Kita, Yamamoto & Maeda 2014 told the infielders to use their usual footwork. Their Table 1 splits the 0.640 s into a hop (0.075 s) and a stride (0.197 s) inside it. So 0.64 s is the quickest throw *with* the step and the stride. It is not a floor for a throw that skips them. The sim's `Transfer` already holds this normal footwork. With the value 1, a hurried throw can never skip any of it. The Statcast cases (Báez in the hole, catchers to second) are long throws that need the step, so they do not set a floor either. Read by phases, the same table gives about 0.37 s for a throw with no hop and no stride (0.58 of 0.64), which is near the old 0.6. The value 1 can stay as a choice, but it must not be called sourced.
- **P2-1. The same release now costs more.** `hurry` is 1 at the new earliest release, so a throw that skips only the plant now pays the full "no stride" loss (10% speed, twice the direction error), although the new reading says the stride is kept. The one sourced check (Báez) got worse: it kept 91–96% of his arm before (measured 92%), and keeps 86–90% now. The tolerance went from 0.05 to 0.06 to let it pass. The test comment gives the old range as 88–91%; I measured 91.4–95.9%.
- **P2-2. The note does not report the largest changes, and one moves away from MLB.** Over 600 games: outs on runners fall 2,845 → 2,721 (−4.4%), mostly forced runners at second (−81), not the runners put out ahead at third (the note's −29). A forced runner from first on an infield ground ball is now put out 40.9% of the time, against 43.0% before and 49.6% in MLB 2024. Third basemen's releases under 0.45 s fall 120 → 2. Infield throws that get away fall 132 → 96. With the bases empty, the batter is safe on more infield ground balls (794 → 840, both sets). The runs increase (+0.07) fits the fewer outs on runners as a whole.
- **P2-3. The next step in the note points the wrong way.** In MLB 2024 a runner on second goes on a ground ball to the first baseman (note's table: 64% take third with the batter out, 1% stay). So his going is right. The trace I checked (seed 79, play 325) shows a race lost by about 0.4–0.6 s, not a close one. A delay before he goes would add holds, and the rejected trial already showed that holds then rise far above MLB. The cause to look for is in the race: his break, his acceleration, or the first baseman's throw.
- **P2-4. Ledger: the GB hit figure for seed 1000 is wrong.** It reads "[.275]" as if unchanged. I measured .269 → .275 on seed 1000 (and .276 → .277 on seed 0, as the ledger says). The change raises ground-ball hits on both sets, away from MLB's .24.

The P3 findings are wording and test coverage.

The change is already on `main` (`863cf36`, a fast-forward of this branch). My recommendation: fix the source claim on `main` before the next change builds on it. Either (a) keep 1, label it [E, unsourced] with the real reason (an average first baseman cannot make a 36 m throw across the diamond without a step), and give the owner the trade (force outs at second move away from MLB), or (b) set a floor that the phases of Kita's table support, such as 0.88 (the hop skipped, the stride kept: 0.565 s, near Statcast's quickest single plays of 0.57–0.62 s), and measure again. Fix P2-1 with either choice.

## Findings

### P1-1. Kita 2014 measures throws with the usual footwork, so it gives no floor for a throw that skips it

**What the paper says** (I read the PDF from J-STAGE, `ijshs/12/0/12_201316`). §2.2: "All participants were instructed to throw using the general footwork (Edwards, 1966; Stockton, 1984) of baseball infielders." The ball was rolled from 5 m so that each player "could take one step forward to catch". The throw went to a net 20 m away. §2.1: the quickest of five tries was kept. Ball speed was 28.0 ± 2.4 m/s, so these were not full-effort throws.

Table 1 (n = 14), the phases of that 0.640 ± 0.068 s:

| Phase | From → to | Time, s |
|---|---|---|
| Foot off | catch → back foot lifts | 0.222 ± 0.043 |
| Hop | back foot lifts → back foot lands | 0.075 ± 0.015 |
| Stride | back foot lands → front foot lands | 0.197 ± 0.032 |
| Acceleration | front foot lands → release | 0.146 ± 0.034 |
| Release time | catch → release | 0.640 ± 0.068 |

So the 0.64 s includes a hop and a stride (0.27 s together). The paper is about how to make *this* footwork quicker. It did not measure a throw without it.

**What the change claims.** `throwing.rs` doc, agent-models §5.5 and note §2 say a hurried throw "skips only the footwork (the plant), never the exchange itself", and note §3 calls 1 "the plain statement of the source". In the sim, `Transfer` is the catch-to-release of a set throw straight ahead (agent-models §5.5), which includes this normal step and stride. `footwork_s` is only the extra plant for motion off the line. So `RUSH_MIN_FRAC` = 1 says that no hurried throw can skip the normal hop or stride. Kita does not say that.

**The Statcast cases** have the same limit. Báez's 0.60 s backhand was from deep in the hole, a long throw that needs a plant. Catchers' steal throws (0.57–0.73 s) are 38 m throws to second with a jump pivot. These show what the best players do when the throw is long. They do not show that a shorter, arm-only throw is impossible.

**What the table does support, by phases.** This is my inference, not a measurement:

- Skip the hop, keep the stride: 0.640 − 0.075 = 0.565 s (0.88 of 0.64). This is the same size as Statcast's quickest single plays (0.57–0.62 s).
- Skip the hop and the stride (arm only, feet set): 0.640 − 0.075 − 0.197 = 0.368 s (0.58 of 0.64). This is near the old 0.6 × 0.65 = 0.39 s. But the arm must still be taken back, and part of that happens during the hop and stride, so the true arm-only time may be longer.

For the speed of a throw with no stride, one source I found: Hager 2011 (University of Delaware thesis, 26 college men, Table 3): a throw from one knee kept 51.2 of 59.2 mph, 86% of the standing throw. The sim's on-balance fully hurried throw keeps 90%. I did not find a measured time for an arm-only infield throw, or a Statcast exchange for a bare-hand play by a third baseman.

**Why it matters.** The project rule is that a value is sourced or says it is unsourced. Later sessions will read "sourced" and not reopen it. The change alters every hurried throw in the game (P2-2), not only the first baseman's.

**Fix.** Choose one, and say which in the note, the spec and the doc comment:
- (a) Keep 1 and mark it [E, unsourced; Kita 2014 gives the set throw, not a floor]. Give the real reason: a 36 m throw across the diamond needs a step. Put the trade to the owner (P2-2).
- (b) Set the floor from the phases, for example 0.88 (hop skipped, stride kept), and measure again. This is still an inference, and must say so.

### P2-1. The hurry scale changed with the floor, so the same release costs more speed and accuracy

`SetUp::hurry` is 1 at `earliest_s` and 0 at `set_s`. When `earliest_s` moved from 0.6 × (Transfer + turn) to 1 × (Transfer + turn), the same release time got a larger hurry. Example: a shortstop moving away at 5 m/s, Transfer 0.65 s, plant about 0.38 s, set at 1.03 s. He lets go at 0.65 s, skipping only the plant:

| | Hurry at 0.65 s | Speed lost (off-balance weight 1) | Direction σ |
|---|---|---|---|
| Before | (1.03 − 0.65)/(1.03 − 0.39) = 0.59 | 0.59 × 0.18 = 11% | × 2.2 |
| After | 1.0 | 18% | × 3.0 |

`RUSH_SPEED_LOSS` (10%) is documented as the loss with "no stride behind the ball". Under the new reading he keeps the normal stride inside his exchange and skips only the plant, yet he pays the full no-stride loss. So the change counts the stride as both kept and lost.

**The sourced check got worse.** I printed the values of `the_hurry_rule_matches_a_measured_backhand_exchange` (measured: 81.0 of 88.3 mph, 0.917):

| Moving away at | Kept, `RUSH_MIN_FRAC` 0.6 | Kept, 1 |
|---|---|---|
| 4.0 m/s | 0.959 | 0.904 |
| 4.5 m/s | 0.934 | 0.881 |
| 5.0 m/s | 0.914 | 0.864 |

The old rule was within 0.042 of the play at all three speeds. The new rule misses by up to 0.054, so the tolerance was raised to 0.06. The test exists to catch a change that moves the model away from the one measured play. Widening it hides that. The test comment says the old rule gave "88–91%"; it gave 91–96%.

**Fix.** Make the speed and direction cost follow what is skipped. One way: charge `RUSH_SPEED_LOSS` and `K_RUSH` only for the part of the normal exchange that is skipped (none with the value 1), and keep the off-balance terms for the plant. Then restore the 0.05 tolerance and see if the Báez check passes. If it does not, say so in the note and leave the tolerance at 0.05 with the test marked as a known gap, or as the owner chooses.

### P2-2. Which plays changed, and the force at second moves away from MLB

I ran my own probe (`rv_diff_probe`, a scratch example, not committed) on main `303edfe` and on the branch, seeds `0..300` and `1000003..1000303`, average fielders, as `caught_probe`. And `caught_probe` itself on the same seeds as the author (`set` 0 and 1000), compared with MLB 2024 from `analysis/retrosheet/runners_on_bip.py` on the 30 Chadwick 2024 files (2,429 games).

| Measure, 600 games | Main | Branch | Both sets same sign? |
|---|---|---|---|
| Outs on runners (not the batter, no appeals) | 2,845 | 2,721 | yes (−92, −32) |
| — forced at second, infield ground ball | 2,163 | 2,082 | yes (−57, −24) |
| — at third or home, all | 553 | 512 | yes |
| Batter out at first on an infield ground ball | 10,383 | 10,469 | yes |
| Infield ground balls with 2+ outs on the play | 1,236 | 1,224 | no (−26, +14) |
| Batter safe on an infield ground ball, bases empty | 794 of 7,189 (11.0%) | 840 of 7,141 (11.8%) | yes (+28, +18) |
| Infielders' throws that land before anyone catches them | 132 | 96 | yes |
| Releases under 0.45 s after the catch, third baseman | 120 | 2 | yes |
| — shortstop | 237 | 146 | yes |
| — first baseman | 51 | 16 | yes |
| Releases under 0.55 s, outfielders | 121 | 0 | yes |
| Runs | 4,547 | 4,716 | yes (+45, +124) |

Runner results against MLB (`runners_on_bip_report.py`, sim 600 games):

| Situation | MLB 2024 | Main | Branch |
|---|---|---|---|
| Runner on first, forced, infield ground ball: forced out | 49.6% | 43.0% | 40.9% |
| — advances | 24.8% | 19.2% | 22.1% |
| Runner on second, first open, 0–1 out, infield ground ball: out ahead | 3.2% | 7.2% | 4.0% |
| — holds | 33.0% | 48.9% | 51.8% |
| Runner on second, same, ball to the first baseman: out ahead / holds | 0% / 7% | 12% / 8% | 7% / 7% |
| — ball to the shortstop: holds | 44% | 67% | 72% |
| — ball to the pitcher: holds | 35% | 74% | 80% |

(The by-fielder rows count all runs, not only third base empty, so they differ from the note's table.)

What this says:

- The biggest change is fewer forced runners put out at second (−81) and fewer outs on runners in all (−124). The note names only the runners put out ahead at third (174 → 145). The rise in runs (+0.07 per team-game on my first set, as in the ledger; +0.21 on my second, which is noisy) is of the size that 124 fewer outs on runners would give, and most of those are force plays, not plays at third.
- The forced-out rate moves away from MLB (43.0 → 40.9%, MLB 49.6%). With about 5,000 chances, that is about three standard errors. Third basemen and shortstops lost the quick on-balance throw to second they used before (third basemen's releases under 0.45 s: 120 → 2).
- Runners on second hold more often (48.9 → 51.8%), away from MLB (33%), mostly on balls to the shortstop and the pitcher.
- Toward MLB: runners put out ahead fall to 4.0% (MLB 3.2%), double plays fall a little (note: 11.4 → 11.1%, MLB 9.8%; in my count the change is inside the noise), and fewer infield throws get away.
- Infield hits rise a little with the bases empty (11.0 → 11.8%), which raises GB hit (P2-4), away from MLB.

**Fix.** Add these figures to the note and the ledger row, and name the force-out rate in the owner's trade under P1-1 option (a).

### P2-3. The remaining outs at third: the runner is right to go; the race is the gap

MLB 2024 (the note's own table, third base empty): on a ground ball to the first baseman with a runner on second, first open, 0–1 out, the batter is out and the runner takes third on 64%, the runner stays on 1%, and he is put out at third on 0.3%. My count over all such plays gives 93% advance and 7% hold. So the right action is to go, and in MLB he is almost never put out.

I traced seed 79, play 325 on the branch (`cutoff_trace 79 325`; contact at 0.41 s game time):

| Event | Game time, s |
|---|---|
| Runner at contact: 5.7 m off second, 3.0 m/s toward third | 0.41 |
| Runner still at shuffle speed (cause `Read`) | 0.81 |
| Runner running (cause `Run`), 4.1 m/s | 1.01 |
| First baseman takes the ball at (15.7, 29.1) | 1.25 |
| He lets go to third (0.62 s after the catch) | 1.86 |
| Third baseman has it at the bag (flight 1.37 s, 36.4 m) | 3.23 |
| Runner then: about 4.6 m from third at 8.0 m/s; he turns back at 3.40 | 3.23 |
| Tag | 3.65 |

He is about 0.6 s short when the third baseman has the ball (0.4 s at the tag). His run from contact to third would take about 3.4 s from a 5.7 m lead. He is still at shuffle speed 0.4 s after contact, and takes about 1.5 s to go from 3 to 7.5 m/s.

The note's proposed next step is a delay before the runner goes (Roberts). But going is right here. A runner who waits, or who reads the ball as fielded, will hold more. The rejected trial in note §3 shows this: when the runner allowed for the throw, holds on balls to the first baseman went 4 → 23% (MLB 1%). So a later or more careful runner moves the stays away from MLB while it fixes the outs.

The simpler cause to check first is the race itself: (1) when the runner breaks from his shuffle on a ground ball (the trace suggests about 0.45 s after contact), (2) how fast he gets to full speed from a shuffle, and (3) whether the first baseman's throw across the diamond is quicker than MLB's (his release here is 0.62 s after the catch, less than his 0.65 s `Transfer`, so his turn to third took time off). A measured time from contact to third for a runner from second on a ground ball to the right side (video, as in note 2026-12-02-of-throw-video) would decide it.

I did not see the note's "believed intercept (45, 66)": `cutoff_trace` prints no look records for this play. I did not check that claim.

### P2-4. Ledger: GB hit on seed 1000 is wrong

The ledger row gives "GB hit .276 → .277 [.275]". My standard runs (`sim-cli games --n 300`, built without Rerun as docs/cloud.md says) on main `303edfe` and on the branch:

| | Seed 0 | Seed 1000 |
|---|---|---|
| Main | .276 | .269 |
| Branch | .277 | .275 |

All other figures in the row match mine to the last digit (runs 3.76 → 3.83 [3.71 → 3.79], PA, pitches, K%, BB%, HR/PA, reached on BIP). GB fielder's choice also falls on both sets (0.077 → 0.067, 0.076 → 0.067), which the row does not give. **Fix:** ".276 → .277 [.269 → .275]", and add the fielder's-choice line.

### P3-1. Stale test comments in `live.rs`

- `quickest_home_with_tag` (about line 19672): "a man on the bag rushing his set exchange, `RUSH_MIN_FRAC` of it". With 1 there is no rush.
- The runner-held-on-second test (about line 19782): "which he can rush to `RUSH_MIN_FRAC` of", and "Quickest when he rushes it, latest when he is set". Now quickest equals latest, so `assert!(quickest <= latest)` checks nothing.
- `QUICK_RETURN_S` is still described as "that man's quickest, a hurried release". It is now his set exchange.

### P3-2. On-balance throws can no longer be hurried, but the spec still gives the on-balance rush terms

With the value 1, an on-balance throw has `earliest_s == set_s`, so `hurry` is always 0 and `K_RUSH` and `RUSH_SPEED_LOSS` apply only to off-balance throws. agent-models §5.5 still lists the speed and σ formulas as if they applied to both. The test `hurry_runs_from_the_earliest_release_to_set` keeps `b.sigma_mult(1.0) == 2` for an on-balance set-up, a value no game can reach now. Say so in the spec, or drop the unreachable asserts.

### P3-3. No live test that an on-balance fielder short of time waits for his exchange

The old live test `a_fielder_short_of_time_hurries_his_throw` checked the on-balance man. The rewrite moved it to a man moving away. The on-balance branch of `an_off_balance_hurried_throw_is_slower_and_wilder` checks only `after < 0.65 + DT`, an upper bound. A test that an on-balance shortstop with only 0.1 s in hand still lets go no sooner than 0.65 s would pin the new rule in a game play.

### P3-4. The home-run fixture is pinned to a seed number

`home_run_trot` now names seed 535, play 83 (it was 147). Any change to the games moves it again. A search for the first such home run at run time (seeds from 100 up, with a cap) would not need an edit each time. Not urgent.

## Brief questions

1. **Is the source reading right?** No (P1-1). Kita 2014 is the quickest throw with the usual hop and stride. It gives no floor for a throw that skips them. By its phases, a no-hop throw is about 0.57 s and a no-step throw about 0.37 s or more. On `Transfer` and game exchanges: Kita's 0.64 s is a best effort on an easy roller, and the sim's grade-50 `Transfer` of 0.65 s equals it, so the sim's set exchange is the best-effort time. The game exchanges in note §5 (Statcast second basemen about 1.2 s, not read) are a separate gap, and I agree with keeping them out of this change.
2. **What else moved.** See P2-2. The largest moves are forced runners at second (−81 per 600 games; forced-out rate 43.0 → 40.9%, MLB 49.6%), all outs on runners (−124), third basemen's quick releases (120 → 2) and infield throws that get away (132 → 96). Outfield assists and runners out at home change little. Runs +0.07 per team-game fit the 124 fewer outs on runners as a whole; the note's 29 fewer runners put out ahead is the smaller part.
3. **The tests.** The rewritten hurry tests still test the set-up rule and the live choice. Moving them to a man moving away is right, since on balance there is now no early release. They are arithmetic of the spec, as before, not tautologies of new code. But the Báez widening is not honest: the one sourced check moved away from the measured play (P2-1), and its comment gives wrong old values. Missing: an on-balance live test (P3-3).
4. **The remaining 8%.** See P2-3. Going is right for this runner in MLB. The gap is in the race (his break and acceleration, or the throw), not his read. A sourced delay would move the stays away from MLB, as the rejected trial shows.
5. **Invariants.** Kept. The change is one constant and test edits. No new randomness, no new stream, no change to draw order. `RUSH_MIN_FRAC` is in `bb_agents::throwing` (no `bb_world` dependency added). Runners use it only through `QUICK_RETURN_S`, a constant of league knowledge. `exchange_probe` uses a `BTreeMap`. The standard runs give the same numbers as the author's, to the last digit, so the games are the same on this machine.

## Verification

- Kita, Yamamoto & Maeda 2014: read the PDF from J-STAGE (`ijshs/12/0/12_201316/_pdf`): §2.1, §2.2, §2.3 and Table 1, quoted above. Hager 2011: the University of Delaware thesis, Table 3 and p. 20.
- Standard run, `sim-cli games --n 300 --seed 0` and `--seed 1000`, built with `--no-default-features`, on main `303edfe` and branch `863cf36` (4 CPUs, Rust 1.99.1): numbers in P2-4.
- `caught_probe 300 0` and `300 1000` on both commits; `runners_on_bip_report.py` and `runners_on_bip_by_fielder.py` against MLB 2024 counted from the 30 Chadwick 2024 event files with `runners_on_bip.py` (2,429 games).
- A scratch probe of outs by kind and base, releases by position, and throws that land uncaught, both commits, sets 0 and 1 (600 games). It is not in the repository.
- `cutoff_trace 79 325` on the branch.
- The Báez test, with its assert changed to a print, at `RUSH_MIN_FRAC` 1 and 0.6 (scratch worktree, reverted).
- Tests on `863cf36`: `bb_agents` throwing (14 pass), the `bb_game` hurry and quick-return tests (18 pass), `home_run_trot` (2 pass). Full `cargo test --workspace` on `863cf36` (with my scratch example also in the tree): 642 passed, 0 failed, 4 ignored, as the brief says.

## Resolution

Author's fixes (2026-12-07). The change was already on main (`863cf36`, owner "merge what's been done. Test after"); the fixes are on main.

- **P1-1 fixed.** The owner chose (2026-12-07 05:43 UTC) the floor the phases of Kita's Table 1 give: `RUSH_MIN_FRAC` = 0.88, the hop skipped and the stride kept (0.572 s), labelled [E, inferred] in the doc comment, agent-models §5.5 and the note §6, not "sourced". Measured: the same games as 1 within the sets' spread (note §6).
- **P2-1 partly fixed.** With 0.88 the on-balance hurry exists again (it does not pay on the 33 m throw to first; the hurry tests use a man moving away), and the Báez check passes at its old tolerance 0.05 (kept 0.931 / 0.904 / 0.884 at 4 / 4.5 / 5 m/s; measured 0.917). Its comment gives the right old range (91–96%). Charging the rush loss only for what is skipped is deferred: the speed and direction losses are unsourced, and a source is needed first.
- **P2-2 fixed.** The review's figures are in the note §1 and §6 and in the ledger rows, with the force-out rate at second (43.0 → 41.0%, MLB 49.6%) named as away from MLB. The gap was there before (43.0%): put in TASKS as its own item.
- **P2-3 fixed.** The note §5 and TASKS now name the race (the runner's break from his shuffle and his speed-up, the throw across) as the next step, not a delay.
- **P2-4 fixed.** Ledger GB hit seed 1000 is .269 → .275 (and .276 with 0.88), with the fielder's-choice line.
- **P3-1 fixed.** The comments are right again with 0.88 (there is a rush); `QUICK_RETURN_S` is 0.40 s.
- **P3-2 fixed** by the value: with 0.88 the on-balance rush terms are reachable again.
- **P3-3 fixed.** New test `a_fielder_on_balance_short_of_time_waits_for_his_exchange`: the on-balance shortstop with 0.1 s in hand lets go no sooner than 0.572 s, and here at his set 0.65 s, since the rush would not get the ball there sooner.
- **P3-4 deferred** (TASKS not changed; the fixture is cheap to move).

No re-review: the value is the review's option (b), and the fix is a constant and the tests' arithmetic, with the tests run (full suite on `10c78ec`: 640 passed, 2 failed, the two rewritten hurry tests; fixed and re-run, they pass).

