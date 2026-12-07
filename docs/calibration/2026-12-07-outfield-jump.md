# Outfielders' jump: when he starts to run (2026-12-07)

Thread "Fix outfielders' slow start on fly balls", branch `claude/project-thread-kbvf7e` from main `9c41cec`, with main `3968f15` (reach and dive) taken in after the [Opus review](../reviews/2026-12-07-opus-outfield-jump-review.md). Lead from the reach-and-dive note (branch `claude/project-thread-ri54w4`, §3): the sim's outfielders covered less ground toward the ball in the first 3 s than MLB's.

## 1. Result

- The sim's outfielder started his run 0.35 s after contact. Statcast's Outfielder Jump split says MLB outfielders get going sooner. With a start 0.15 s after contact (`play::OF_REACTION_S`), the sim matches all four parts of the split and the in-play top speed (§3): 6.9 / 29.7 / 2.8 / 33.8 ft against MLB's 6.5 / 29.6 / 2.8 / 33.5 on the final build.
- The start is a fitted value. It carries the fielder's anticipation from the pitch, the swing and the sound, and is 0.05–0.1 s quicker than the one outfielder measurement, made off a ball launcher (§2).
- When the two windows meet at 1.5 s, a quicker push (acceleration time constant 0.85 or 0.76 s) or more top speed does not fit: the second 1.5 s gets too long. Read as 0–1.5 s and 1.6–3.0 s, as MLB's headings give them, a quicker push is not excluded (§3, review P2-1). Either way he got going too slowly: the jump needs about 2.4 ft more.
- The outfielders now read and go at their own 0.15 s; the staff's first assignment (every man's decision and the cover, relay and backup jobs) stays with the infielders' 0.25 s (review P1-1, §6).
- In 600 games on the merged build: runs 4.03 → 3.89 [4.03 → 3.69]; line-drive hits .656 → .644 [.642 → .616] (MLB about .68); fly-ball hits .096 → .085 [.094 → .079] (MLB about .13) (§5).
- Statcast's catch grid, outfielders' catches only, distance to where the ball comes down through 1.5 m (review P3-1): main was about 3 ft short at every hang time; the start fix is within about 0 ft on average (§4). No second cause in the outfielders' running was found.
- The air-ball hit rates were under MLB's before this change and the outfielders' running is not why. Leads: where the batted balls go (batting code, owned by the desktop session), and infielders catching shallow flies (8–9% of air balls past 45 m; §4).

## 2. Sources

- **MLB jump split.** Baseball Savant, Outfielder Jump leaderboard, 2022–2025, every outfielder (`min=1`); the page's own data, which holds each part in absolute feet (script `analysis/statcast/of_jump_league.py`, values in `analysis/statcast/data/of_jump_league.json`). Plays of 90% catch probability or less. Definitions (Sportradar's Statcast field definitions; FanGraphs, "Learning From Statcast's Outfield Jump Metrics"): reaction = ground covered in the first 1.5 s after the pitch's release, any direction; burst = ground covered from 1.5 to 3.0 s; route = ground covered less ground gained toward the ball in 3 s; jump = ground gained toward the ball in 3 s. Play-weighted league values:

  | Year | Plays | Reaction ft | Burst ft | Route ft | Jump ft | Best 1-s speed on the play, ft/s (outs / not) |
  |---|---|---|---|---|---|---|
  | 2022 | 7,115 | 6.4 | 29.3 | 2.6 | 33.2 | 23.7 (24.2 / 23.3) |
  | 2023 | 7,118 | 6.3 | 29.5 | 2.7 | 33.1 | 23.7 (24.2 / 23.3) |
  | 2024 | 7,202 | 6.6 | 29.8 | 2.8 | 33.6 | 23.8 (24.5 / 23.3) |
  | 2025 | 7,417 | 6.8 | 29.8 | 2.9 | 33.7 | 23.9 (24.4 / 23.5) |

  The speed column (`f_sprint_speed_all2star`) is not documented; it is read here as Statcast's sprint speed (best 1-s window) on those plays, and it splits by outs as that reading expects. Its use below is a cross-check only.
- **First move in play.** Catching-arm EMG onset 0.202 ± 0.046 s after contact, visible motion about 0.05 s later, for slow-pitch pitchers on balls hit back at them (Lyu, Smith & Smith 2025, Sports Eng. 28:42; already the source of the infield 0.25 s). Reaction falls as the threat rises, so this is a lower bound for a threatened fielder 15 m away, not a typical value for an outfielder 90 m away (review P2-2). (The first version of this note also cited "Breen 1967" for a pitcher's 0.18 s first move; that paper is a study of hitters and was not read, so it is withdrawn.)
- **First move off a launcher** (the one outfielder measurement). Oudejans, Michaels & Bakker 1997, J. Sports Sci. 15:587 (read): experienced outfielders' first foot movement 313–368 ms after a launcher's ball became visible in a gym, with no batter, no pitch and no sound of contact (Table 2). Their head turned the right way 503–562 ms after (Table 3). With the sim's speed law (0.11 s from the push to 5 cm of movement) that is a push at about 0.20–0.26 s. A game gives the fielder the pitch, the swing and the sound, which a launcher does not; the fitted 0.15 s is 0.05–0.1 s quicker and so carries that anticipation (the sim's own jump from the pitch and the swing, agent-models §5.10, is weak by its own derivation).

## 3. The sim against the split

Probe: `cargo run --release -p bb_game --example of_jump -- <first seed> <games>`, analysed by `analysis/statcast/of_jump.py` (nearest outfielder at the release; balls in cells MLB catches 90% or less, from the catch grid of the reach-and-dive note). 150 games each (seeds 0–74 and 1000–1074; about 800 balls, SE of the jump about 0.3 ft).

| Build | Reaction ft | Burst ft | Route ft | Jump ft | Best 1-s speed ft/s |
|---|---|---|---|---|---|
| MLB 2022–2025 | 6.5 | 29.6 | 2.8 | 33.5 | 23.8 |
| main (start 0.35 s, τ 1.0) | 5.1 | 28.7 | 2.7 | 31.1 | 23.9 |
| start 0.25 s | 5.7 | 28.9 | 2.8 | 31.8 | 23.9 |
| start 0.20 s | 6.1 | 29.1 | 2.7 | 32.5 | 23.9 |
| **start 0.15 s (built)** | **6.6** | **29.4** | **2.8** | **33.3** | **23.9** |
| start 0.35 s, τ 0.85 s | 5.7 | 30.5 | 2.6 | 33.6 | 24.5 |
| start 0.35 s, τ 0.76 s (runners' value) | 6.2 | 31.6 | 2.6 | 35.1 | 24.8 |

- **Which windows.** The probe splits the two windows at 1.5 s. MLB's announcement and FanGraphs give the burst as 1.6–3.0 s. On the review's seeds 3000–3199 (review P2-1): split at 1.5 s, main 5.1 / 28.5 and 0.15 s 6.7 / 29.5; split at 1.6 s, 6.4 / 27.2 and 8.1 / 28.1; with 1.5–1.6 s in neither, 5.1 / 27.2 and 6.7 / 28.1 (reaction / burst, ft; MLB 6.5 / 29.6). Under the last two readings main's gap is mostly in the burst, which a quicker push would close. The jump does not depend on the reading.
- The ratio of burst to reaction does not depend on top speed. A later start raises it; a quicker push lowers it only with a burst that is too long. MLB's ratio (4.6) needs the earlier start.
- Each 0.1 s of earlier start gains less than a pure sprint would (0.7 ft of jump, not 1.3): on about a quarter of these balls the first read sends him a little off line and he slows and turns before 1.5 s. Route stays at MLB's 2.8 ft.
- With his speed law (top speed 8.2 m/s, τ 1.0 s) his first 5 cm of movement comes about 0.11 s after the push starts, so a start of 0.15 s shows as a first move about 0.26 s after contact (median 0.27 s in games). The sim's start is a step to full push, so the parameter is earlier than the visible first move.
- **Final build** (merged main `3968f15`, review P1-1 fix; 150 games): 6.9 / 29.7 / 2.8 / 33.8 ft, best 1-s speed 24.1 ft/s.
- The first look at the ball also comes at 0.15 s, so his first read has seen the ball for less time. The route did not grow.

## 4. Catch rate by distance and time (Statcast catch grid)

Same probe and grid as the reach-and-dive note §3 (`catch_grid` example, `analysis/statcast/catch_grid.py`), 300 games, seeds 1000–1299. Distance at which half the balls are caught, sim minus MLB, ft:

| Time from the pitch to coming down, s | 3.0 | 3.2 | 3.4 | 3.6 | 3.8 | 4.0 | 4.2 | 4.4 | 4.6 | 4.8 | 5.0 | 5.2 | 5.4 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| main | −2.7 | −4.0 | −4.3 | −4.8 | +0.3 | +1.1 | −3.4 | +0.3 | +0.7 | +6.7 | +6.3 | +3.1 | +5.4 |
| start 0.15 s | −1.7 | −1.1 | −0.6 | −0.3 | −0.8 | +1.8 | +2.6 | +4.1 | +5.6 | +2.7 | +10.3 | +9.3 | +12.2 |

Ring around MLB's half-caught line, −10 to 0 ft: MLB .754, main .765, start 0.15 s .835; 0 to +10 ft: MLB .251, main .226, now .361.

**With the infielders' catches taken out.** Of these air balls past 45 m, infielders caught 8% (515 of 6,460 on main; mostly the shortstop and second baseman going out on shallow flies). Savant's grid is an outfielder measure and may leave them out (reach-and-dive note §3). Counting only balls an outfielder caught or nobody did:

| Time, s | 3.0 | 3.2 | 3.4 | 3.6 | 3.8 | 4.0 | 4.2 | 4.4 | 4.6 | 4.8 | 5.0 | 5.2 | 5.4 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| main | −2.7 | −4.0 | −4.5 | −4.8 | −0.5 | +0.7 | −3.4 | −0.2 | +0.3 | +3.5 | +1.3 | −0.5 | −1.1 |
| start 0.15 s | −1.7 | −1.1 | −0.9 | −0.3 | −1.1 | +1.2 | +1.8 | +2.4 | +3.0 | +1.8 | +5.4 | +6.2 | +2.1 |

**Reading.** The quick balls now match. On the long ones the sim's outfielders are 2–6 ft further out than MLB's. About 3 ft of that is expected from the grid itself: Statcast's distance is to where the catch is made on the best route, the sim's to where the ball lands, and for a high fly the two differ by about 3 ft (reach-and-dive note §3). On main the long balls matched, which with that offset means they were about 3 ft short too, as the jump says. The sim's in-play top speed matches MLB's (§3). So no second cause in the outfielders' running is shown. The fit windows hold 100–170 balls each and the 50% line moves 1–2 ft between neighbouring windows.

**At catch height (review P3-1).** On liners the landing point and the catch point differ by 5–13 ft, so the landing distance cannot settle the quick rows. The reviewer measured the distance from the nearest outfielder's spot to where the ball comes down through 1.5 m (200 games, seeds 3000–3199, outfielders' catches only, on `df99dad` before the merge and the P1 fix), sim minus MLB, ft:

| Time, s | 3.2 | 3.4 | 3.6 | 3.8 | 4.0 | 4.2 | 4.4 | 4.6 | 4.8 | 5.0 | 5.2 | 5.4 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| main start, 1.5 m | −3.5 | −3.6 | −2.8 | −4.2 | −1.0 | −4.8 | −1.3 | −1.6 | −2.0 | −1.4 | −4.2 | −3.0 |
| 0.15 s, 1.5 m | −0.1 | +3.8 | −0.1 | −3.6 | −2.0 | +1.9 | +0.7 | −0.9 | +1.4 | +0.5 | +0.8 | −1.1 |

Row means −2.8 (main) and +0.1 (0.15 s), with no allowance; rows move 1–3 ft between neighbours. This is the better reading of §4: main was short at every hang time, as the jump says, and the start fix closes it. The tables above are kept as first measured.

**The infielders on shallow flies.** Infielders catch balls far from every outfielder (more than 10 ft past MLB's line) 5–15% of the time in the sim against about 1% in MLB. If Savant's set includes such balls, the sim's infielders reach too far out on shallow flies. Not checked here.

## 5. Game-level numbers

Standard run (ledger), seed 0 [seed 1000]. First build: main `9c41cec` → branch `e645c8c`. Final build (review P1-1 fix, main `3968f15` with reach and dive taken in): `3968f15` → `be99db4`.

| Measure | main `3968f15` | final `be99db4` |
|---|---|---|
| Runs per team-game | 4.03 [4.03] | 3.89 [3.69] |
| K% | 19.3 [19.1] | 19.1 [19.2] |
| BB% | 11.9 [11.9] | 12.0 [12.1] |
| HR/PA | 2.33% [2.16%] | 2.28% [2.15%] |
| Reached on ball in play | 32.6% [32.8%] | 33.0% [31.8%] |
| Line drive hits (MLB about .68) | .656 [.642] | .644 [.616] |
| Fly ball hits (MLB about .13) | .096 [.094] | .085 [.079] |
| Ground ball hits (MLB about .24) | .288 [.296] | .292 [.288] |
| Rules warnings | none | none |

The two seed sets fall by 0.14 and 0.34 runs; the mean of the two (−0.24) is the figure to quote. The reviewer's trial of the same fix gave 3.88 [3.67].

**With main `55537eb` taken in** (the stretch-glove fix), `55537eb` → `612c96f`: runs 3.92 → 3.80 [4.01 → 3.70]; LD hit .653 → .638 [.646 → .618]; FB hit .090 → .082 [.089 → .078]; GB hit .285 → .286 [.296 → .287]; K% 19.2 [19.2]; BB% 11.9 [12.1]; no rules warnings. Jump split 7.0 / 29.8 / 2.8 / 33.9 ft.

First build:

| Measure | main | start 0.15 s |
|---|---|---|
| Runs per team-game | 4.03 [4.01] | 3.83 [3.85] |
| K% | 19.3 [19.1] | 19.5 [19.3] |
| BB% | 11.8 [11.8] | 11.7 [12.0] |
| HR/PA | 2.33% [2.15%] | 2.11% [2.25%] |
| Reached on ball in play | 32.6% [32.7%] | 32.3% [32.2%] |
| Line drive hits (MLB about .68) | .656 [.643] | .633 [.619] |
| Fly ball hits (MLB about .13) | .096 [.095] | .085 [.091] |
| Ground ball hits (MLB about .24) | .287 [.296] | .298 [.289] |
| Rules warnings | none | none |

HR/PA moves both ways by seed (noise; the outfielders do not reach over the wall more). Ground balls are within noise.

## 6. Tests the quicker start moved

Full suite on `e645c8c`: 11 failed, all from the quicker start; every other test passed. After the review P1-1 fix:

- **The staff's first assignment** (review P1-1). Every man's first read and decision, and the cover, relay and backup tables, came at the quickest reaction on the field, so with the outfielders at 0.15 s the infielders and the pitcher decided 0.1 s before they could see the ball. Now the outfielders read and, if they go for the ball, go at their own 0.15 s (`Sim::first_read_alone`), and the assignment stays with the infielders' 0.25 s (agent-models §5.7). With that, five of the eight frozen plays in `tests/throw_choices.rs` that had failed pass on the new start, seed 207 play 66 (the left fielder's pop-up) among them: it is caught.
- **Three frozen plays** (a runner from first past second at the throw, a relay man added for a ball past the outfielders, a throw past the double cut) lose their premise because the outfielder now reaches those balls sooner. They replay with the old start (`old_of_start`); what they check is the infielders' jobs. To be re-frozen from plays of the new games (review P3-4; §7).
- **A corner man out on the cutoff home keeps it** (seed 13 play 227): the staff now reads that ball (first down 77 m out, 9 m left of centre) a little to the left and sends the third baseman, not the first baseman. The test now takes either corner man; he keeps the job to the throw.
- **The set-up behind a fly, nobody on** (`live.rs`): he now drifts in under the ball and takes it at 1.8 m/s, not under 1.5 m/s. The bound is now the crow hop's 3 m/s (no set-up), the speed that defines one.
- **The batter-runner rounding first on a fly still in the air** (`live.rs`): the left fielder now takes the old fixture's fly (43 m/s, 27°, 22° toward left) at the wall; the fixture is now 44 m/s, 25°, 18°, off the wall 0.4 s after the batter reaches first.
- **The home run past a pole** (`tests/home_run_trot.rs`): with main `55537eb` (pole sample seed 573 play 252) taken in, that play is no longer one; seed 88 play 265 is one again. Full suite on `612c96f` with this re-pin: 646 pass.
- **Other uses of `reaction` not measured** (review P3-3): when a chaser sees a teammate has caught the ball (now 0.2 s sooner for outfielders), a receiver's first read of a throw, and the earliest lunge. Tag-ups, relays, backups and outfield assists were not measured; the standard run has no rules warnings.

## 7. Open

TASKS.md is at its size cap; these leads stay here.

- Re-freeze the three `old_of_start` plays in `tests/throw_choices.rs` from plays of the new games (review P3-4).

- The air-ball hit rates (fly balls .085–.091 against MLB's about .13, liners .62–.63 against .68). The outfielders' running fits Statcast now, so the gap lies elsewhere: where the balls go (spray and the mix of speed and launch, batting code) or the infielders on shallow flies (§4).
- Infielders start their push 0.25 s after contact, so their first visible move is about 0.33 s (τ 0.7 s), and an average outfielder now starts sooner than the table's grade-80 infielder (0.18 s). The infield 0.25 s reads Lyu's 0.25 s (EMG plus visible movement) as the push start, the outfield fit reads it as the visible movement (review P3-5). Not checked against a measurement here.
- The interim outfielder values were fitted together in 2026-11-11 (start 0.35 s, top speed 8.2 m/s, read error 3.5 m at 30 m) to line-drive and fly-ball hit rates. The top speed now has a check (in-play best 1-s speed matches); the read error does not.
