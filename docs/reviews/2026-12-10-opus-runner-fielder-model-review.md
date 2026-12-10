# Review: the runner's model of a fielder in his catch read (2026-12-10)

Reviewer: Opus (Claude Opus 5.5), high effort, a separate cloud thread that wrote none of the change. Brief: `REVIEW-runner-fielder-model.md`. Branch `claude/project-thread-c5rcl8` at `3a2be96`, from main `621119c`. Read only; nothing committed.

**Result.** No P1. The fit is honest and the code applies it as fitted for outfielders at the first look. The full test suite passes (657 pass, 0 fail, 4 ignored). I reproduced all of the author's numbers. One real fault (P2-1): the 0.5 s start delay is applied to infielders too. The grid has no infielders and no flight shorter than about 2.6 s. On low liners that an infielder catches, the runner now reads the catch as less likely, breaks at his first look and is doubled off. This is the cause of the rise in doubled-off runners on liners (84 → 93 in 1,200 games on my count, 17 new against 5 gone on the same plays). A trial with the delay for outfielders only removes the rise (76) and gives the best first-look calibration of the three. Recommendation: apply the delay to outfielders only (trial patch below), then merge.

## Findings

### P2-1. The start delay holds back infielders on low liners: more runners doubled off

The delay `RUNNER_FIELDER_START_S` is fitted to Statcast's **outfield** catch grid, which starts at 3.0 s opportunity time (about 2.6 s from contact). The code applies it to all nine fielders. At the first look (0.25 s after contact) an infielder now gets no run until 0.5 s. On a liner that reaches him at 0.7–1.3 s, his run falls from 0.9–3.2 m to 0.25–1.9 m. In the sim, infielders start at 0.15 s (Kasai 1970), and in real baseball an infielder reacts to a liner quickly. The 0.5 s delay is an outfielder's effective delay: it includes the depth read on a fly ball, which an infielder on a liner does not have.

Evidence (1,200 games, seeds 0–1199, average fielders; every catch with 0–1 out and a runner on first or second; "IF" = glove within 45 m of home):

| | Main | Branch | Trial (delay for outfielders only) |
|---|---:|---:|---:|
| Runners out after a catch (from 1st or 2nd, 0–1 out) | 84 | 93 | 76 |
| From 1st, liner (LA < 25°), IF | 30 | 37 | 27 |
| From 2nd, liner, IF | 32 | 36 | 32 |
| From 1st/2nd, liner, OF | 16 | 16 | 13 |
| From 1st, fly ball, OF | 4 | 2 | 2 |

- Paired plays, main → branch: 17 new outs, 5 outs gone (sign test p ≈ 0.02). Branch → trial: 0 new, 19 gone.
- All 17 new outs are low liners (LA 5–16°, 0.7–1.7 s from contact to catch), caught at 21–47 m from home: infielders, or infielders playing deep. On every one, his first-look read on main was 0.20–0.32 (just above the 0.2 go cut-off). On the branch it is 0.07–0.19: he goes. His second look (0.75 s) is the same on both, but it is too late. Examples: seed 1162 play 126 (5°, 0.73 s, first look 0.25 → 0.08); seed 770 play 20 (8°, 0.88 s, 0.21 → 0.07).
- First-look read on caught liners at an infielder, from first: mean 0.50 → 0.34; reads below 0.2: 26 → 56. With the trial: 0.49, 24.
- The author's calibration probe keeps only LA 10° and more, so it does not see this class. With LA 0–10° kept (300 games, seed 1000, first look): balls that come down inside 45 m and are read 0.2–0.5 are caught 16% on main, **43%** on the branch, 19% with the trial. Balls read 0.2–0.5 that come down past 45 m: 27% → **69%** → 27%.

A real runner freezes on a line drive at an infielder. Breaking on it is not a mistake a real runner makes often. The change makes it more frequent.

**Fix:** apply the start delay to outfielders only (fielders 6–8), as fitted. Trial patch: `/mnt/project-files/scripts/runner-fielder-model-review/outfield_only_trial.patch` (one line; the route spread stays for all fielders, from the look). Trial result, 300 games seed 1000, first look, balls in the field (LA 10°+), Brier:

| | Liners | Fly balls | Pop-ups | All |
|---|---:|---:|---:|---:|
| Main | 0.156 | 0.079 | 0.028 | 0.099 |
| Branch | 0.146 | 0.083 | 0.033 | 0.098 |
| Trial | 0.146 | 0.081 | 0.028 | **0.096** |

The trial keeps all the liner gain (outfield liners carry it) and is better than the branch on fly balls and pop-ups (pop-ups to infielders no longer get the delay). If the author wants a delay for infielders, it needs its own source (Kasai 1970 gives their start; the grid does not). Then update the constant's doc (it already says "outfielder") and the spec line.

### P2-2. The fit has no flights shorter than 2.6 s; liners are an extrapolation

The grid starts at opportunity 3.0 s (contact to landing about 2.6 s). Most liners caught by outfielders come down in 1.5–2.6 s. So the gain on liners is outside the fitted range. Two checks say it is safe for outfielders: (a) by band, the per-band fits move the other way as the time falls (start 0.60 s at 3.0–3.6 s against 0.50 s later), so a shorter flight does not want a shorter delay; (b) in the sim, liners that come down in 1.5–2.6 s have a better first-look Brier: 0.091 → 0.077 (trial 0.081). Not a change to make; note the range in the note §3 and the constant's doc.

### P3-1. At later looks the model uses the sim fielder's real state with no delay

The fitted 0.5 s is an *effective* delay: the sim's outfielders start at 0.15 s and lose the rest on the route and the depth read. At the first look (0.25 s) the code gives the fitted delay (0.25 s left), plus the small speed the fielder already has (at most about 0.8 m more run than the fit, from `run_dist_from` with v0 ≈ 0.85 m/s). At the second look (0.75 s) and after, the wait is zero, and the fielder runs from his seen state at full typical speed. The part of the effective delay that is route loss is then dropped, and only the route spread from that look stays. This is not the fit. It does no harm that I can measure: later-look Brier 0.040 → 0.041, second look by ball type and hang time unchanged (calib3.py). Note it in the spec; no change.

### P3-2. Fit at the landing point, code at the best point on the path

The fit scores the fielder at the landing point. The code takes the best point on the path below the catching height (2.4 m). For a fielder who runs in, an earlier point is nearer to him. So the code is a little more generous than the fit (under 1 m). Statcast's distance may also be to the catch point, not the landing point. Small; a line in the note is enough.

### P3-3. Stale text

- `runner_catch_read`'s doc comment lists the glove, speed and curve doubts. It does not name the start delay or the route spread.
- `believed_field_intercept`'s comment and the spec ("Who gets there", §6.3) say the loose-ball read uses "his catch read's own test and doubts (glove, speed)". The catch read now also has the start delay and route spread; the loose-ball read does not. Either say that the loose-ball read leaves them out on purpose, or use them there too (a separate task: it changes when he believes a ball is fielded, so it changes games).
- `RUNNER_FIELDER_START_S`'s doc says "outfielder"; the code applies it to all fielders (P2-1).

### P3-4. No test pins the fitted model

No Rust test checks the new model. A non-tautological test: with a still fielder and the true flight, the runner's model at contact gives the half-caught distance of the Statcast grid within about 1.5 ft at 3.4, 4.0 and 4.8 s opportunity (MLB values from the grid are independent of the code). My check (`fitcheck.py`): MLB 45.2 / 55.7 / 65.8 / 76.1 / 86.7 ft at 3.2–5.2 s bands against the new model 46.3 / 56.2 / 66.4 / 76.6 / 87.0 ft (old model at a 0.25 s look: 52.4 / 62.5 / 72.8 / 83.1 / 93.5 ft).

## Answers to the questions

1. **Is the fit honest and applied as fitted?** Yes for outfielders at the first look. I ran the fit script: log-likelihood −241,285 → −64,013, start 0.52 s, route 0.85 m/s, both inside the search grid; per-band fits as the note says. The new model puts the half-caught distance within about 1 ft of MLB at 3.0–5.6 s (the old one 6–7 ft too far, at the real first look of 0.25 s). The 0.42 s pitch flight and the fielder at rest at contact are fair. The delay does not hold back an outfielder already running in a way that matters: at the first look he has run only 0.1 s, and the code adds his speed back after the wait (up to about 0.8 m more than the fit). From the second look the delay is zero (P3-1). **For infielders it is wrong** (P2-1).
2. **Doubled off on liners: real or noise?** Real, and it comes from infielders. Paired plays: 17 new outs, 5 gone. All new ones are low liners (5–16°) caught at 21–47 m that he read 0.20–0.32 on main and below 0.2 on the branch. On liners at an infielder his read is now too doubtful (0.2–0.5 read, 43% caught). On liners at an outfielder it is better (Brier 0.173 → 0.163 for balls coming down past 45 m) and outs do not rise (16 → 16).
3. **Fly balls a little shy?** Yes, and it is the long-flight misfit. Flies that hang 5 s or more are caught 99%; the first-look mean read falls 0.90 → 0.87, and reads of 0.5–0.8 rise from 44 to 78 (300 games). It costs nothing I can see: a runner on first holds partway instead of tagging (a tag from first gains little); a runner on second tags from 0.5/0.6, below these reads; and by the second look (0.75 s) the reads of 0.8+ are back (342 → 350), with 4+ s left to get back. The author's 1,800-game rates agree: tag from second and third, and the runner from first on doubles, do not move beyond noise. Doubled off from first on fly balls fell 4 → 2.
4. **Is it worth it?** Yes, with the P2-1 fix. The model now has a source, it matches MLB's catch distances, and with the delay for outfielders only it gives the best first-look calibration (all 0.099 → 0.096, liners 0.156 → 0.146) and fewer outs after a catch than main (84 → 76 in 1,200 games; noise about ±13). As built on the branch it buys the liner gain at the cost of more doubled-off runners on infield liners. Do not merge as is; merge with the fix.
5. **Invariants.** Determinism: no new random draws, no direct transcendental calls (`m::sqrt`, `run_dist*` use `m::exp`); the determinism tests pass. Isolation: the delay uses `public_contact_since()` (time since contact while no touch is public) and the fielders' seen position and speed, as before; no world path or private plan. No outcome rolls; no fudge factor (both terms fitted to an independent source). Stale text: P3-3.

## Verification

- `bin/cloud-setup.sh`; `cargo test --workspace --release --no-fail-fast` on `3a2be96`: 657 pass, 0 fail, 4 ignored (log `sim/target/codex-probes/test-full.txt` in my worktree). Note: I applied the author's read-only trace patch (`score_probe.patch`) to that worktree while the test build ran; it only records when tracing is on and does not change a game.
- `python3 -I analysis/statcast/runner_fielder_fit.py analysis/statcast/data/catch_rate_grid.json`: output equals the note.
- Probes on main `621119c`, branch `3a2be96` and the trial, each with `score_probe.patch`, in `CARGO_TARGET_DIR=…/review-probes`:
  - `score_probe 300 1000` + `calib2.py`: main and branch Brier equal the note's to three places (liners .156/.146, fly balls .079/.083, all .099/.098).
  - `rv_dbl 1200 0` + `dbl.py` (outs after a catch, paired plays, first-look read shift).
  - `score_probe0 300 1000` (LA filter at 0°) + `low.py`; `calib3.py` (by landing distance and hang time; first and second look).
  - `fitcheck.py` (half-caught distance by band, MLB vs old and new model).
- Scripts and the trial patch: `/mnt/project-files/scripts/runner-fielder-model-review/` (README.txt).

## Resolution

Fixed by the author 2026-12-10 (`65684ee`; note §6):
- P2-1: the start delay applies to outfielders only (`OUTFIELDER_FIRST`); route spread for all. Outs after a catch, 1,200 games: 80 (main 89, first build 99).
- P2-2: fit range named in the constant's doc.
- P3-1, P3-2: noted in the spec and note; no change.
- P3-3: doc comments and spec updated (catch read names the start and route; loose-ball read leaves them out on purpose).
- P3-4: test `a_runners_model_of_an_outfielder_matches_statcast_half_caught_distances` added (helper `runner_fielder_run`).
No re-review: the fix is the review's own one-line trial, test-covered; 658 tests pass, standard run 3.39 [3.46].
