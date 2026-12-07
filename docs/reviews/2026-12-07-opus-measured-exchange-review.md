# Review: infielders' exchange with time in hand from MLB video; the double-play feed hurries (2026-12-07)

Reviewer: Opus 5.5, high effort. I wrote none of this change.
Branch `claude/project-thread-8o3w1n`, head `23b9c72` (code `0513712`, tests `4ab36f9`, note and ledger `15b7dc7`), against main `c21d19e` (merged in at `cf29940`). Brief: `REVIEW-measured-exchange.md`.

## Result

The code does what the note says. All `bb_game` tests pass. My standard run gives the ledger's numbers to the last digit. But the change has one side effect that the author did not find, and it is the real cause of the changed saved play. I found one P1, four P2 and four P3.

- **P1-1. Short feeds to second are now flipped underhand, and this (not the hurried release) loses the owner's saved play 66.** `flip_throw` compares the flip with the overhand throw at its *set* time. That set time is now 0.93 s, not 0.65 s. So the flip wins out to the 12 m limit. In 150 games, feeds of 8–12.5 m that are flipped go from 54 of 96 (56%) to 84 of 91 (92%), and those balls reach the man at second 0.08 s later. In play 66 the shortstop is 10.1 m from second: on main he snaps a throw (ball there in 0.32 s, force by 0.29 s); on the branch he would flip it (0.60 s), so the force looks close (0.09 s) and he takes first. The owner's item 66 in `observations.md` is ticked and still says "throws to second". The rewritten test hides this, and its comment gives a wrong cause.
- **P2-1. The double-play feed hurries even when no double play is possible.** The rule fires when a force continuation *exists*, not when the second out is likely. In play 66 the chance of the second out is 1e-11, and the hurry rule would still rush the feed at twice the direction error. The value rule counts the second out only above the pivot gate; the hurry rule should use the same gate. The cited "price" (MLB two-out feeds go wrong more often) is two-out data with no double play on, and it goes the other way for third basemen. The new rule and `dp_feed_seen` have no test.
- **P2-2. The two sources do not agree; 0.93 s is at their low end.** Statcast's 1.2 s average for second basemen includes double-play pivots, which are quicker. So the MLB routine exchange on fielded grounders is *above* 1.2 s, not near 0.95 s. On the same mix of plays the sim's second baseman is at about 0.97 s (fielded 1.03 s, n 573; pivots 0.72 s, n 134). The video is five highlight clips. The value is defensible as a start, but it is "partly sourced, likely low", and the pitcher, catcher and first baseman get it with no measurement.
- **P2-3. The note's reason for the GB hit rise is not what the numbers show.** Batters reach base on balls in play only 0.3–0.6 points more often. Most of the GB "hit" rise (.276 → .289/.294) is plays that were fielder's choices (GB FC .069 → .060/.059): fewer lead runners are forced out. My feed probe: force at second made on double-play grounders 50.7% → 47.0%. P1-1 is one cause.
- **P2-4. The runners' view of the exchange is now split three ways.** Before the catch a runner believes 0.75 s (`TYPICAL_TRANSFER`). After the catch he believes the set exchange, 0.93 s plus turn. The fielder can let go at 0.57 s when he hurries. The gap between the runner's read and a hurried release grew from 0.08 s to 0.36 s. The spec still says the 0.75 s belief is "the cautious error"; for infielders it is now neither cautious nor the set value.

The P3 findings are the scorer's reference throw, stale doc comments (and the cover man's belief of a flip), the later end of a play, and test notes.

My recommendation: fix P1-1 first (compare the flip with the snap the fielder would really make: his hurried earliest when he would hurry, else his set time), then measure again. Play 66 may then come back without any test change. Gate the feed hurry on the second-out chance (P2-1). Fix the note's cause text (P2-3) and label the value honestly (P2-2). None of this needs the owner, except that he should hear that his ticked play 66 changed, if it still does after the fix.

## Findings

### P1-1. The flip now wins every short feed, because the overhand throw is timed at the new set time

`flip_throw` (`live.rs` ≈10641) decides whether a feed of up to `FLIP_MAX_M` (12 m) to a force base is an underhand flip. It compares:

- flip: `FLIP_S_50` (0.35 s) scaled by `transfer_quick`, plus footwork, plus the flight at `FLIP_MPS` (15 m/s);
- snap: `SetUp::routine(set_base, set_quick, …).set_s` plus the flight at his arm.

The change moved `set_base` for a fielded ball from 0.65 to 0.93 s, so `set_s` grew by 0.28 s. The flip side did not change. With a shortstop's arm (38.5 m/s) and no turn or footwork, the distance where the two are equal moves from about 7 m to about 14 m, past the 12 m limit. So nearly every feed within 12 m is a flip. But the feed with a double play on is not thrown at its set time any more: the same change makes it go at the hurried earliest (0.57 s). The flip is compared with a throw that the fielder would not make.

**Measured** (scratch probe, 150 games, seed set 0; double-play grounders, feed caught within 4 m of second; a flip = mean speed under 20 m/s):

| | Main `c21d19e` | Branch `23b9c72` |
|---|---|---|
| Feeds from 8–12.5 m | 96 | 91 |
| Of them flipped | 54 (56%) | 84 (92%) |
| Fielder's catch to the pivot man's catch, 8–12.5 m | 1.077 s | 1.156 s |
| All flips | 123 | 148 |
| Force at second made, of double-play grounders | 484 / 954 (50.7%) | 443 / 943 (47.0%) |
| Double plays, of double-play grounders | 30.6% | 30.1% |

**The saved play 66 (seed 51001).** Choice trace from the fixture, both builds (same catch, 2.645 s, shortstop 10.1 m from second, second baseman already at the bag):

| | Main | Branch |
|---|---|---|
| He chooses at | 3.279 s | 3.145 s |
| Option second: ball there / runner there | 3.644 / 3.887 (p 0.98) | 3.793 / 3.887 (p 0.78) |
| Throw time to second, 10 m | 0.32 s (overhand) | 0.60 s (a flip at 15 m/s) |
| Option first: ball there / runner there | 4.555 / 4.644 (p 0.77) | 4.485 / 4.644 (p 0.91) |
| Choice | force at second (call margin 0.29 s) | first (hurried, off balance, margin 0.28 s) |

So the force at second became close because the feed became a flip, not because "that force needs his hurried release, which costs arm" (the new test comment). The hurry costs at most about 0.03 s over 10 m.

**Why P1.** The owner saved this play because the fielder took first with "more than enough time" at second. Item 66 in `observations.md` is ticked `[x]` and says the shortstop "now … throws to second". On this branch he takes first again, the test that guarded it was rewritten to pass, and nothing tells the owner. A soft flip from 10–12 m is also not what a real fielder does when an overhand snap gets there 0.3 s sooner.

**Fix.** In `flip_throw`, time the snap as the fielder would throw it: from his hurried earliest when he would hurry (a feed with a likely second out, P2-1, or a close race), else from `set_s`. A simple form: use `earliest_s` when `dp_feed_seen`-style conditions hold. Then rerun the play-66 test in its old form (throw to second, margin above 0.25 s) and the feed probe. If 66 still goes to first after that, report it to the owner as a change to his ticked item. Also re-check `FLIP_MAX_M` = 12 m [E, unsourced]: coaching texts put a flip near the bag.

### P2-1. The feed hurries for a second out that cannot happen; no test

`holder_act` (≈10325): `let feed = best.is_some_and(|i| options[i].continuation.is_some());` then hurry if `feed && now > set + HURRY_GAIN_MIN_S`. A continuation exists whenever there are fewer than two out, the throw is a force beyond first and the batter visibly runs to first. Its chance does not count. In play 66 the second-out chance is 1.5e-11 on the branch (1.3e-7 on main): a slow pivot and a fast batter. A real infielder on such a ball takes the sure lead out with a good throw. Here he would rush it with twice his direction error and 10% less arm, for nothing.

The value rule already uses a gate: the continuation adds value only when its chance is above `PIVOT_MIN_P` or `RACE_MIN_P` (holder.rs ≈222). The hurry rule (and `dp_feed_seen`, which the cover man uses) should use the same gate, or a stated one. `dp_feed_seen` cannot see the chance as the holder does; a visible proxy would do (batter's distance from first, the pivot man's position).

The comment cites MLB two-out feed errors as "the quick feed's price" (note §7). Those feeds are two-out, with no double play, so they are not hurried for a second out. By fielder the table goes both ways: second baseman 2.8% vs 0.2% to first, shortstop 2.2% vs 0.9%, third baseman 0.6% vs 2.4%. With 177 second-baseman feeds, 2.8% is about 5 errors. It does not support a doubled direction error on every double-play feed. I did not measure feed errors on the branch.

No test covers the new hurry branch or `dp_feed_seen`. A unit test with two cases (second out likely: he lets go at his earliest; second out hopeless: he gets set) would check it against the rule, not the code.

### P2-2. The sources point higher than 0.93 s, and only infielders at short and third were timed

- **Statcast 2016.** I found the figure (MLB.com, 2016 Statcast team: Pedroia 1.02 s, lowest of 68 second basemen with 25 chances; MLB average 1.2 s "on those plays", ground balls *and* double-play pivots; [MLB.com](https://mlb.com/news/verlander-and-buxton-lead-2016-statcast-team-c209343802), page did not load, figures from the search summary). Pivots are quicker than fielded throws (video ~0.45 s, sim 0.72 s). So the MLB average on fielded grounders alone is higher than 1.2 s. The note says the video "agrees with" Statcast; it does not. The two differ by 0.25 s or more.
- **Like for like.** On the Statcast set (second baseman, batter out at first on his throw, fielded and pivots together), `dp_probe` gives fielded 1.032 s (n 573) and pivots 0.716 s (n 134): about 0.97 s mixed, against MLB 1.2 s.
- **Video.** Five highlight clips (one a hurried slow roller at 0.57 s), shortstops and third basemen only. Highlight clips favour notable plays.
- **Who gets it.** The value goes to the pitcher, catcher and first baseman too (`FielderAttrs::average`: every non-outfielder). None was measured. The first baseman's game exchange was already 1.36 s by `exchange_probe` (note §8), so the change matters less there, but the pitcher's and catcher's (bunts, comebackers) have no source.

0.93 s is a reasonable first step and better than the lab quickest. Please label it in the code and spec as "partly sourced; the two sources give 0.95 s (video, n 5) and above 1.2 s (Statcast 2016, fielded grounders), so this is likely low", and state that P, C and 1B use it unmeasured.

### P2-3. The GB hit rise is mostly fewer force outs, not more infield hits

My standard run (300 games, two seed sets) equals the ledger row. From the same reports:

| | Main seed 0 [1000] | Branch seed 0 [1000] |
|---|---|---|
| Runs / team-game | 3.83 [3.81] | 4.04 [4.06] |
| Reached on BIP | 32.7% [32.0%] | 33.0% [32.6%] |
| GB hit | .276 [.276] | .289 [.294] |
| GB FC | .069 [.069] | .060 [.059] |
| GB hit + FC | .345 [.345] | .349 [.353] |

GB "hit" and "FC" in `sim-cli` are the provisional ruling: an out on a lead runner makes the play an FC. So of the +.013 [+.018] rise in GB hit, about +.009 [+.010] are plays where the lead runner is no longer forced out, and only +.004 [+.008] are more batters on base. The note (§10) says "more ground balls become hits because the batter has the 0.25 s too". Please correct the cause in the note and the ledger row: fewer forced runners at second (66.7 → 63.8% in the author's 0–1-out count; 50.7 → 47.0% in my feed probe), partly from P1-1. Re-measure after the P1-1 fix.

### P2-4. The runners' beliefs of the exchange no longer fit each other

- Ball loose: `pickup_time_to` uses `TYPICAL_TRANSFER` = 0.75 s [E] for every fielder.
- Ball held: `release_time` uses the position's grade-50 `transfer` (now 0.93 s) and his turn and plant, at set (never hurried).
- World: a hurried fielder lets go at 0.57 s plus turn.

For an infielder the belief jumps 0.18 s or more at the catch with no new information about the fielder's speed, and the held-ball read is 0.36 s behind a hurried release (0.08 s before). The spec (agent-models §6.4, line 588) still calls the 0.75 s belief "the cautious error". It is now on the bold side for infielders who take their time. I do not ask for a change in this branch, because the author's probe shows the runner-on-second race got better. But please say in the spec that `TYPICAL_TRANSFER` is now below the infield set exchange, and add a TASKS line to source the runners' read (a runner knows that infielders rush on close plays).

### P3-1. The scorer's reference throw moved with the change

`game.rs` ≈474 and `live.rs` ≈8033: the reference fielder for the hit / fielder's choice ruling (rules-spec §10.2) is set with `avg.transfer`, now 0.93 s, never hurried. A failed play on a lead runner is now scored a hit more often. This fits "ordinary effort" better than before, and rules-spec §10.2 is still true. The note does not mention it. Add one line to the note.

### P3-2. Stale doc comments

- `feed_seen` (`live.rs` ≈10895): "as the holder would throw with time in hand (set, `SAFE_MARGIN_S`)". It now uses the earliest release for a double-play feed.
- `feed_seen` times every feed at the holder's arm. A flip (15 m/s) comes later. With P1-1 the cover man is early on nearly every short feed. Small, but say so or use `FLIP_MPS` when the flip is visible.
- `throwing.rs`: `RUSH_MIN_FRAC` doc line is longer than the file's other lines (cosmetic).

### P3-3. The play ends later

`settled()` waits for `ready_at`, which is now `up_at + transfer` (0.93 s) for an infielder. A play with the ball held in the infield and every runner standing ends 0.28 s later. Harmless as far as I can see; mention it in the note.

### P3-4. Tests

- `a_fielder_with_time_gets_set_before_he_throws` asserts the release at `INFIELD_SET_TRANSFER_50_S` itself. It checks that he waits for his set time, so it is not tautological, but the 0.93 s itself is checked nowhere against its source. Fine for an [E] value.
- `only_a_close_return_is_a_dive` moved the shortstop to (−35, 62) to keep the margin. Acceptable.
- The home-run pole test is pinned to seed 88 again. As before (hurried-release review P3-4), it will move with every game change.

## Brief questions

1. **Is the source good enough?** For a first step, yes, if labelled as P2-2 says. Both sources point to 0.95 s or more, so the risk is that it is too *low*. P, C and 1B are unmeasured. The game's 0.93–0.95 s middle on fielded grounders is like for like with the video (outs on throws to first). It is not like for like with Statcast (which mixes pivots); on Statcast's mix the sim is 0.97 s against 1.2 s.
2. **The feed rule.** Hurrying a double-play feed is what real infielders do. Hurrying it when the second out is hopeless is not (P2-1). `dp_feed_seen` reads only what everyone sees (outs, a force pending, the batter's visible run), but it uses the holder's `throw_choice` parameters to read the batter; that mirrors `force_continuation`. The main problem is elsewhere: the flip comparison (P1-1).
3. **What else moved.** The GB hit rise is mostly fewer force outs (P2-3). `TYPICAL_TRANSFER` and `release_time` no longer fit (P2-4). The scorer's reference moved (P3-1).
4. **Saved play 51001-66.** A regression that the test now hides. The cause is the flip (P1-1).
5. **Invariants.** Determinism tests pass. `set_quick` is world-side fielder state, and the isolation test (`set_quick` in the snapshot and mutators) covers it. `bb_agents` gains only a constant and a `SetUp::routine` constructor; no new dependency (`crate_graph` passes). No outcome roll. New [E] values are named. The feed-hurry rule has no test (P2-1).

## Verification

All on a cloud machine (4 CPUs), Rust 1.99.1 (`bin/cloud-setup.sh`), worktrees of the branch (`23b9c72`) and main (`c21d19e`).

- `cargo test -p bb_game` on the branch (`CARGO_TARGET_DIR=sim/target/review-probes`): all pass; library 358 passed, 4 ignored; every integration test file passes (`throw_choices` 40, `determinism` 6, `crate_graph` 2, `home_run_trot` 2, `throwing` 2, others). I did not run the other crates' tests; the branch changes only a constant and one constructor in `bb_agents`.
- Standard run, `sim-cli games --n 300`, seeds 0 and 1000, both builds (no Rerun): branch 4.04 [4.06], main 3.83 [3.81]; every line I compared equals the ledger row.
- `dp_probe 150 0` (branch): double plays 10.9% per opportunity; feed glove-to-release 0.574 s mean; pivot 0.740 s; second baseman's exchange on outs at first: fielded 1.032 s (n 573), pivots 0.716 s (n 134).
- Scratch probes, not committed (removed after use): a copy of the play-66 replay printing the choice trace and option times, on both builds; a feed probe (feeds caught near second, distance, mean speed, flips) on both builds, 150 games.
- Sources: the Statcast 2016 figure checked by web search (the MLB.com page itself returned HTTP 406). I did not re-time the video clips. I did not re-run the 600-game runner probe (`/tmp/cmp.py`), so the 5.7 → 1.0% and 0–1-out force figures are the author's.
- `python3 bin/check-docs.py`: no output (passes).

## Resolution

By the author thread, 2026-12-07 (no re-review: the fixes are small and test-covered).

- **P1-1 fixed.** `flip_throw` compares the flip with his quick set throw (`SetUp::new(set_quick, …)`), as before the change. Play 51001-66 throws to second again; its original test is restored unchanged and passes. `FLIP_MAX_M` left as is (deferred, unsourced as before).
- **P2-1 fixed.** The feed hurries only when the continuation's chance is above the pivot man's gate (`PIVOT_MIN_P` / `RACE_MIN_P`, the value rule's). New test `a_double_play_feed_hurries_only_for_a_second_out_worth_trying` (batter just out of the box: hurried; batter nearly at first: set). The "quick feed's price" comment removed. `dp_feed_seen` keeps the visible conditions only (the cover man cannot see the holder's chance); its doc says so. Test 23-109's "sure" screen now 0.24 s with p > 0.95 (the lead force at home is 0.245 s, p 0.98).
- **P2-2 done.** Code doc and spec label 0.93 s "partly sourced, likely low" and say P, C and 1B use it unmeasured.
- **P2-3 done.** Note §10 gives the cause (fewer force outs, fewer FCs); the ledger row is corrected.
- **P2-4 done.** Spec §6.4 says the 0.75 s runner belief now sits between the hurried and set exchange; TASKS line added.
- **P3-1, P3-3** mentioned in note §10. **P3-2**: `feed_seen` doc updated; the flip's slower ball in the cover man's belief deferred (small). **P3-4** noted.

