# Review: a runner going partway on a ball in the air runs out to his hold

Reviewer: Opus 5.5, high effort, cloud thread. Branch `claude/project-thread-c5rcl8` at `34c0898`, from main `544df38`. Brief: `REVIEW-partway-run.md`. I wrote none of this change.

## Result

- **No P1.** The change is small and correct in code: the runner's legs now do what his own hold check already planned (full speed to the hold).
- **Doubled off: no rise** (question 1). 600 games, 0–1 out, launch 10°+: 13 runners doubled off on main, 11 on the branch. Liners caught by outfielders with a runner on first: 3 and 3. Held runners past their hold by more than 1 m at the catch: 20 and 15 (of about 2,050).
- **P2-1. Back-and-forth rocking doubled** (question 2). Run, stop, run while holding stays rare (1–6%, unchanged). But the hold moves about 0.8 m from look to look by read noise alone, and the runner now follows it at running speed. On outfield flies, runners from first who change direction two or more times while the ball is up: 21% → 45%. The median back-and-forth distance: 0.3 → 1.8 m.
- **P2-2. More held runners now turn second as a square corner at 4.7 m/s.** The hold now ends with the runner past the point where the curved path round second starts. Speed through second for held runners: median 7.25 → 4.80 m/s; share at the tight-turn speed 27% → 57%. This gives back part of the gain.
- **P2-3. The extra outs at home are real, not noise, but they are not a fault of this change** (question 3). On the same plays, 8 runners who stopped at third on main are out at home on the branch, 12–13 more score. The runner decides to go home at the look before third, when he runs normally. The send home with 0 out is too bold already on main; this change only gives it more close races.
- The new test is a fair old-against-new bound, but it is weak on the surge (P3-1). Two clips cited for the speed are of runners who did not hold (P3-2).
- **Question 5 (advice):** the first look's catch score is not a probability. It stays between 0.2 and 0.8 on most balls: flies it scores 0.50–0.80 are caught 89–95% of the time; 59% of doubles score above 0.2 at the first look. Calibrate the score before touching the 0.80 cut-off.
- Tests: 656 pass, 0 fail, 4 ignored (`cargo test --workspace --no-fail-fast`, debug, on `34c0898`).

## Findings

### P2-1. A holding runner now rocks back and forth at running speed

**What happens.** At each look (every 0.5 s) the runner works out his hold again from a new, independent noisy read. With nothing new about the ball, the hold still moves: median 0.8 m from one look to the next on outfield flies, 0.4 m on pop-ups (both identical on main and branch). The target moves from the old hold to the new over one look interval (`hold_goal`). With the 3.0 m/s cap the runner followed it slowly. Now he follows it with his full legs. When the new hold is behind him he brakes, goes back, then forward again at the next look.

Example, seed 0 play 69 (average fielders), one out, 43° fly to deep center, caught 6.2 s after contact. Hold targets at the looks: 46.6, 42.7, 45.1, 46.5, 45.1, 46.0, 44.8, 46.3, 46.1, 45.4, 46.4 m (base-path metres; second is at 54.9). Branch: the runner runs out at 7 m/s, slows to 3 m/s, then from 3.4 s goes back at up to 1.9 m/s, forward at up to 2.8 m/s, back at up to 1.9 m/s, and so on until the catch. Main: the same pattern at up to 1.2 m/s back.

**How often** (probe `partway_review`, 600 games, seeds 0–599, average fielders, 0–1 out, runner holding for 1 s or more while the ball is up):

| Runner, ball | n | Changes direction 2+ times, main → branch | Back-and-forth distance, median (p90), main → branch | Run–stop–run, main → branch |
|---|---:|---:|---:|---:|
| From first, liner 10–25° | 819 | 4% → 14% | 0.0 (0.9) → 0.0 (1.9) m | 1% → 1% |
| From first, fly 25–50° | 2,209 | 21% → 45% | 0.3 (2.4) → 1.8 (4.2) m | 3% → 3% |
| From first, pop-up 50°+ | 1,213 | 26% → 46% | 2.0 (3.6) → 2.4 (4.9) m | 5% → 4% |
| From second, fly 25–50° | 737 | 25% → 39% | 0.7 (3.2) → 1.6 (4.7) m | 6% → 6% |
| From second, pop-up 50°+ | 514 | 21% → 52% | 2.2 (3.4) → 2.7 (4.7) m | 1% → 1% |

"Changes direction" counts a move of more than 1 m/s one way after a move of more than 1 m/s the other way. "Back-and-forth distance" is the path he runs while holding minus his net move.

**Why it matters.** It does not change outcomes (doubled off is flat). It shows in the client. A real runner at his spot stands, or takes a step, while he watches the fly; he does not jog 1.5–2 m back and forth every half second. It is the same family as the 2026-11-30 review's P3-2 (surge and stop at each look), whose fix was the cap. The spec now says "the moving target already smooths that"; for forward stops that is true, for reversals it is not.

**Possible fixes (for the author):**
- A dead band: he moves his hold outward only when the new hold is past the old one by more than the look-to-look noise (about 1 m), and inward only when his present spot is no longer recoverable. The hold check stays the safety rule.
- Or the runner keeps a running read across looks (each look today is a fresh draw that forgets the last). This is closer to how a person watches a ball, but a bigger change.
- Either way, extend the test with a reversal count (below).

### P2-2. Held runners now pass the start of the curved path and turn second tight

**What happens.** The curved path round second starts 15.3 m before the bag (12.4 m off first). A runner takes it only if he is on the line before that point when he means to round second. On main the creeping runner was about 10 m off first when the hold ended (2.2 s after contact), so he went on before the swing start and rounded second on the path at 7.25 m/s. On the branch he is about 13 m off first when the hold ends (the hold ends at the same time), past the swing start. He runs the line and turns second tight at 4.73 m/s (`TIGHT_TURN_RADIUS_M` 3.2 m, unfitted; base-path review P1-1).

**Numbers** (`r1_double_trace`, 600 games, seed 0; only a runner on first, doubles, 0–1 out, launch 10°+, runner held at the first look):

| | Main | Branch |
|---|---:|---:|
| Runners | 131 | 139 |
| Hold ends, median | 2.23 s, 1.36 bases | 2.23 s, 1.47 bases |
| At second, median | 4.83 s | 4.22 s |
| Speed through second, median | 7.25 m/s | 4.80 m/s |
| Share through second at 5 m/s or less | 27% | 57% |
| Scored | 7% | 17% |

The branch's 4.22 s at second agrees with the one MLB clip of a held runner (Kwan, about 4.3 s). But the tight turn then costs him on the way to third. In the decide-before-bag review the same tight-turn rule cost about 4 points of "runner from first scores on a double".

**Question for the author.** Is a 90° turn at 4.7 m/s what a runner does when he leaves a spot 13 m off first? With 14 m left he has room for a smaller curve that his legs allow. This is outside the change itself, but the change moves most held runners into this case. At the least, say it in the note's "what is left" and the ledger's Open column.

### P2-3. Outs at home: real, but from the send-home decision, not from the hold

**Paired plays.** `r1_double_trace` (only a runner on first, doubles, all launch angles), 600 games on main and on the branch, plays matched by seed, play and the batted ball. 0–1 out, 299 pairs:

| Main → branch | Plays |
|---|---:|
| Stopped at third → stopped at third | 137 |
| Stopped at third → scored | 12 |
| Stopped at third → out at home | 8 |
| Scored → stopped at third | 2 |
| Out → scored | 1 |
| Scored → scored | 28 |

Out at home over sent home: 0 out 12% → 26%; 1 out 0% → 11%; 2 out 4% → 4%. (MLB 2024, all outs: 2.5 / (38.1 + 2.5) = 6%.) The same split appears in `partway_review` (8 new outs, 13 new runs).

**Is it a timing error after a hold?** No. I checked the code path and the eight new outs:
- From a hold the runner decides only for second (`runner_decide_with_contact`, `at_base` = 1), with `run_time_from(d, signed speed)`: the same law and speed his legs then run.
- The decision to go home comes at the look before third, 7.6–9.7 s after contact, 5–7 s after the hold ended. He is running then, and the time uses `run_time_rounding` with his path state, as on main.
- In the eight plays the catcher has the ball when the runner is 4.6–7.6 m from home; with the 0.55 s tag (Q86) he is out by about 0.1–0.4 s. These are close races. Five of the eight had turned second tight (P2-2).

**What it means.** The branch gives the runner more close races at third, and the send-home rule takes too many of them with none out. With none out and the batter on second, stopping at third is worth about 2.0 runs, scoring about 2.1 and an out at home about 0.7 (approximate run-expectancy values), so a send needs about a 90% chance; a 26% out rate on sends says the runner's belief of the relay and throw is too hopeful, or its spread too small. That is on main too (12% at 0 out). Not a reason to hold this change; worth a line in ledger §5 and a follow-up (sample: seed 89 play 89, average fielders, where he decides home at 7.6 s while the relay man takes the throw 0.2 s later).

### P3-1. The new test is fair, but it does not see reversals and does not check that he holds

`a_runner_holding_partway_on_a_fly_runs_out_without_stop_and_go`:
- "Past halfway 2 s after contact on a fly up more than 3 s" is an honest old-against-new bound. It rests on the coaching rule (a place, halfway) and on the fact that any runner who runs gets there; the 2 s is not sourced, but the fixture's fly is up longer and a creeping runner (10.4 m) fails. Not tautological.
- The surge check flags only a near-stop (under 0.5 m/s) between two moves over 2 m/s, using unsigned speeds from the track. It does not count changes of direction (P2-1). Add one: no move back of more than 1 m/s between two forward moves while he holds.
- It never checks that he is holding in the window it samples. If a change sent him on, the speeds would still pass. Assert that he is in his hold (for example through `runner_trace`, cause `Air`, or that he has not passed the hold) in that window.

### P3-2. The cited clips are of runners who did not hold

The spec, the code comment and the test comment cite "MLB 2024 clips: runners from first 9–12 m off the bag 0.6–1.0 s after contact" as evidence for how fast a holding runner moves. Per the note's own table, both of those runners "ran from contact"; only Kwan held, and only his time at second is known. The better basis for the change is the one the note gives in §1–3: the 3.0 m/s cap had no source for this use, and the runner's own hold check (`catch_hold_s`) already plans the approach at his full `vmax`, so the cap made his legs slower than his plan. Reword the spec sentence and the comment to say the two clips are runners who went at contact; keep Kwan's 4.3 s as the one check on a held runner (the branch gives 4.22 s, P2-2).

### P3-3. Stale text

- `live.rs` doc on `Runner::hold_from`: "a hold that creeps out as the ball carries is a smooth run" is still true in sense, but "creeps" now reads as the old cap. Small.
- agent-models §6.3: "the moving target already smooths that" needs "forward stops; it does not stop him rocking back and forth when the hold moves with read noise" or the P2-1 fix.
- Ledger row, Open column: add the tight turn at second (P2-2) and the send-home out rate (P2-3).
- No other mention of `HOLD_CREEP_MPS` remains outside dated records.

## Answers to the brief's questions

1. **Doubled off.** `catch_hold_s` runs `step_to_stop(s, v, target, r.vmax, r.tau)` from his signed speed now, through the catch and the call reaction, then `run_time_to_stop` back to the bag at `vmax`. So the check already assumed a fast approach; the legs now match it. One gap: the check aims straight at the new hold, while the legs follow `hold_goal`, which moves from the old hold over 0.5 s; when a look pulls the hold in, he can go a little past what the check assumed. In play this is rare: held runners past their hold by more than 1 m at the catch 20 → 15, by more than 2 m 8 → 5 (of about 2,050). Doubled off after a catch, 0–1 out, launch 10°+, 600 games: 13 → 11 (0.011 → 0.009 per team-game). By ball, runner on first: liners caught by infielders 4 → 3 (median 5.6 → 5.2 m off first at the catch), liners caught by outfielders 3 → 3 (median 14.0 → 15.4 m off first, p90 17.0 → 21.7 m), flies 1 → 1. No held runner was doubled off in either build; all outs were runners going on or tagging.
2. **Surge and stop.** Forward run–stop–run: rare and unchanged (1–6%). Back-and-forth: doubled (P2-1).
3. **Outs at home.** Real on paired plays, from the send-home decision at third, not from a belief error after a hold (P2-3).
4. **The test.** Fair bound; add a reversal check and a holding check (P3-1).
5. **The remaining gap (advice).** I logged the runner on first's catch score at every look (0–1 out, launch 10°+, 600 games, branch; balls caught or hits only):

   | First-look score | Liners 10–25°: n, caught | Flies 25–50°: n, caught |
   |---|---:|---:|
   | 0.00–0.20 | 333, 3% | 136, 14% |
   | 0.20–0.35 | 115, 15% | 13, 38% |
   | 0.35–0.50 | 174, 33% | 178, 49% |
   | 0.50–0.65 | 271, 55% | 514, 89% |
   | 0.65–0.80 | 239, 63% | 582, 95% |
   | 0.80–1.00 | 85, 67% | 20, 95% |

   The score is the mean of eight read-error paths (`catch_score`), not a probability. It is squeezed into 0.2–0.8: routine flies the fielder catches 95% of the time read 0.5–0.8, and only 20 of about 1,440 flies read 0.8 or more. Of 434 doubles and triples, 258 (59%) read above 0.2 at the first look (116 of them 0.45–0.60), and the first look at 0.2 or less comes at a median 1.25 s after contact. So the lever is the score's calibration, not the 0.80 cut-off alone: liners read 0.20–0.50 are caught 15–33% of the time; a runner who held only on reads that mean 20% or more would go on many of them. The 0.20/0.80 cut-offs were fitted on 2026-11-19 to Retrosheet tag-ups with this score, so a calibrated score needs them fitted again. The 0.5 s look interval (unsourced) sets how fast a hold can end after a good read; it is a second lever.
6. **Invariants.** Determinism: the change removes a `min`; no new random draws, no new collections, no new transcendental calls; the determinism tests pass. Isolation: no new reads of world state; `catch_hold_s` and `hold_goal` use the runner's own reads; the crate-graph test passes. No fudge factor: a parameter is removed, none added. Stale text: P3-3.

## Verification

- Branch at `34c0898` in a worktree; `bin/cloud-setup.sh` (Rust 1.99.1); `cargo test --workspace --no-fail-fast` (debug): 656 passed, 0 failed, 4 ignored.
- Probes in two more worktrees (main `544df38`, branch `34c0898`), built with `CARGO_TARGET_DIR=target/review-probes`. A read-only patch (`tick.py`) adds the hold target, `hold_s` and the tag-up flag to `runner_trace::Tick`; `score.py` logs each runner's catch score at each look. Neither changes a decision. Probes: `partway_review.rs` (per runner on base, 0–1 out, launch 10°+), `score_calib.rs` (catch score against outcome), `play_speed.rs` (one play's runner ticks), and the branch's `r1_double_trace.rs` on both builds. Analysis: `an.py`, `an2.py`. All in `/mnt/project-files/scripts/partway-run-review/`.
- All runs: 600 games, seeds 0–599, average fielders. I did not re-run the standard run or `runner_rates`; the numbers above are my own probes.

## Resolution

By the author, 2026-12-09 (branch `933a68b` and the docs commit after it).

- **P2-1 fixed.** `HOLD_BAND_M` = 1.0 m [E, unsourced: about the look-to-look spread of the hold from read noise]: a later look's hold within 1 m of the one he is going to leaves his target where it is (`set_catch_hold`). Reviewer's probe `partway_review`, 600 games: runner from first on flies, direction changes 2+ times 21% (main) → 45% (first build) → 25%; back-and-forth median 0.3 → 1.8 → 0.7 m; pop-ups 26 → 46 → 29%; runner from second on flies 25 → 39 → 27%. Doubled off after a catch (0–1 out, launch 10°+) 13 → 11 → 8. New test `tests/partway_hold.rs` (seed 0 play 69: ground given back between moves out 1.39 m; 2.24 m without the band, which fails at 1.5 m). The kept-target option (a running read across looks) is not built.
- **P2-2 (owner chose to fix it first): a late swing was built, measured and dropped** (note §7): the line and tight turn is as fast as the full path and faster than any late swing, because it is charged no extra length, so it costs these runners no time; the late swing lowered every extra-base rate by 1–3 points on 1,800 games. Earlier text of this item: in the note (§6), the ledger's Open column and spec. Held runners through second at a median 4.8 m/s (57% at the tight turn). A late join to the curve (a smaller swing that fits the ground left, within his legs' lateral grip) needs a per-runner swing radius in every path call site and in `run_time_rounding`; it touches every rounding runner, so it is a change of its own.
- **P2-3 recorded** (note §6, ledger Open): the send home with none out is too bold on main already (out on 12% of sends, MLB about 6%); this change gives it more close races. Follow-up sample: seed 89 play 89.
- **P3-1 fixed:** the in-module test now also checks he is within his hold in the sampled window; rocking is tested on the game play (above), since the fixture fly does not rock even without the band.
- **P3-2 fixed:** spec, code comment and test comment no longer cite the two runners who went at contact as a held runner's speed; the spec keeps Kwan's 4.3 s at second (sim held runner 4.22 s).
- **P3-3 fixed:** `hold_from` doc ("creeps" → "moves"), spec sentence on what the moving target smooths, ledger Open column.
- Re-measured after the fixes: `runner_rates` 1,800 games, runner from first scores on a double 30.4% (out 2.9%), by outs 17 / 21 / 45%; outs after a catch 0.030 per team-game (main 0.032). Tests and standard run: see the ledger row.
