# Outfielders' jump: when he starts to run (2026-12-07)

Thread "Fix outfielders' slow start on fly balls", branch `claude/project-thread-kbvf7e` from main `9c41cec`. Lead from the reach-and-dive note (branch `claude/project-thread-ri54w4`, §3): the sim's outfielders covered less ground toward the ball in the first 3 s than MLB's.

## 1. Result

- The sim's outfielder started his run 0.35 s after contact. Statcast's Outfielder Jump split says MLB outfielders get going about 0.2 s sooner. With a start 0.15 s after contact (`play::OF_REACTION_S`), the sim matches all four parts of the split and the in-play top speed (§3).
- A quicker push (acceleration time constant 0.85 or 0.76 s instead of 1.0) or more top speed does not fit: it makes the second 1.5 s too long while the first 1.5 s stays short (§3).
- In 600 games: runs 4.03 → 3.83 [4.01 → 3.85]; line-drive hits .656 → .633 [.643 → .619] (MLB about .68); fly-ball hits .096 → .085 [.095 → .091] (MLB about .13) (§5). The air-ball hit rates were already under MLB's and move further away.
- On Statcast's catch grid, with the catches by infielders taken out, the sim's outfielders now catch half the balls within 1–2 ft of MLB's distance on quick balls (3.0–3.8 s; main was 3–5 ft short) and 2–6 ft further out on long ones (4.4–5.2 s; main within 1 ft). About 3 ft of that is the grid's own distance: MLB's is to where the catch is made, the sim's to where the ball lands (§4). So the outfielders' running now fits; no second cause in their running was found.
- The air-ball hit rates were under MLB's before this change and the outfielders' running is not why. Leads: where the batted balls go (batting code, owned by the desktop session), and infielders catching shallow flies (8% of air balls past 45 m; §4).

## 2. Sources

- **MLB jump split.** Baseball Savant, Outfielder Jump leaderboard, 2022–2025, every outfielder (`min=1`); the page's own data, which holds each part in absolute feet (script `analysis/statcast/of_jump_league.py`, values in `analysis/statcast/data/of_jump_league.json`). Plays of 90% catch probability or less. Definitions (Sportradar's Statcast field definitions; FanGraphs, "Learning From Statcast's Outfield Jump Metrics"): reaction = ground covered in the first 1.5 s after the pitch's release, any direction; burst = ground covered from 1.5 to 3.0 s; route = ground covered less ground gained toward the ball in 3 s; jump = ground gained toward the ball in 3 s. Play-weighted league values:

  | Year | Plays | Reaction ft | Burst ft | Route ft | Jump ft | Best 1-s speed on the play, ft/s (outs / not) |
  |---|---|---|---|---|---|---|
  | 2022 | 7,115 | 6.4 | 29.3 | 2.6 | 33.2 | 23.7 (24.2 / 23.3) |
  | 2023 | 7,118 | 6.3 | 29.5 | 2.7 | 33.1 | 23.7 (24.2 / 23.3) |
  | 2024 | 7,202 | 6.6 | 29.8 | 2.8 | 33.6 | 23.8 (24.5 / 23.3) |
  | 2025 | 7,417 | 6.8 | 29.8 | 2.9 | 33.7 | 23.9 (24.4 / 23.5) |

  The speed column (`f_sprint_speed_all2star`) is not documented; it is read here as Statcast's sprint speed (best 1-s window) on those plays, and it splits by outs as that reading expects. Its use below is a cross-check only.
- **First move in play.** A pitcher's first move 0.18 s after contact (Breen 1967, field study, as cited by Russell, Penn State); catching-arm EMG onset 0.202 ± 0.046 s after contact in play, visible motion about 0.05 s later (Lyu, Smith & Smith 2025, Sports Eng., slow-pitch pitchers; already the source of the infield 0.25 s).
- **First move in a lab** (does not fit the game; reported for completeness). Oudejans, Michaels & Bakker 1997, J. Sports Sci. 15:587 (read): experienced outfielders' first foot movement 313–368 ms after a launcher's ball became visible in a gym, with no batter, no pitch and no sound of contact (Table 2). Their head turned the right way 503–562 ms after (Table 3). A game gives the fielder the pitch, the swing and the sound, which a launcher does not.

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

- The ratio of burst to reaction does not depend on top speed. A later start raises it; a quicker push lowers it only with a burst that is too long. MLB's ratio (4.6) needs the earlier start.
- Each 0.1 s of earlier start gains less than a pure sprint would (0.7 ft of jump, not 1.3): on about a quarter of these balls the first read sends him a little off line and he slows and turns before 1.5 s. Route stays at MLB's 2.8 ft.
- With his speed law (top speed 8.2 m/s, τ 1.0 s) his first 5 cm of movement comes about 0.11 s after the push starts, so a start of 0.15 s shows as a first move about 0.26 s after contact, as the in-play sources in §2. The sim's start is a step to full push, so the parameter is earlier than the visible first move.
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

**The infielders on shallow flies.** Infielders catch balls far from every outfielder (more than 10 ft past MLB's line) 5–15% of the time in the sim against about 1% in MLB. If Savant's set includes such balls, the sim's infielders reach too far out on shallow flies. Not checked here.

## 5. Game-level numbers

Standard run (ledger), main `9c41cec` → branch `e645c8c`, seed 0 [seed 1000]:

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

Full suite on `e645c8c`: 11 failed, all from the quicker start; every other test passed.

- **Eight frozen plays in `tests/throw_choices.rs`** test the infielders' jobs while an outfielder goes for the ball (relay and cutoff men, covers). With the quicker start the outfielder reaches those balls sooner, so five no longer meet their premise (a deep ball both relay men are out on, a runner past second at the throw, the pitcher covering third) and two take a different arrangement. All eight pass with the old start, so they now replay with it (`old_of_start`; the infielders' jobs are what they check). Under the new start those situations still arise in games; the standard run has no rules warnings.
- **Seed 207 play 66, the left fielder's pop-up** (same file, also on the old start). With the quicker start he gets in early, stops about 1 m short of where it comes down (the margin of his doubt) and the ball meets his glove at full reach: a muff. On the old start he caught it. One play; the catch grid does not show a loss of catches. For the review.
- **The set-up behind a fly, nobody on** (`live.rs`): he now drifts in under the ball and takes it at 1.8 m/s, not under 1.5 m/s. The bound is now the crow hop's 3 m/s (no set-up), the speed that defines one.
- **The batter-runner rounding first on a fly still in the air** (`live.rs`): the left fielder now takes the old fixture's fly (43 m/s, 27°, 22° toward left) at the wall; the fixture is now 44 m/s, 25°, 18°, off the wall 0.4 s after the batter reaches first.
- **The home run past a pole** (`tests/home_run_trot.rs`): the games changed; seed 573 play 252 (`examples/pole_hr_scan`).

## 7. Open

- The air-ball hit rates (fly balls .085–.091 against MLB's about .13, liners .62–.63 against .68). The outfielders' running fits Statcast now, so the gap lies elsewhere: where the balls go (spray and the mix of speed and launch, batting code) or the infielders on shallow flies (§4).
- Infielders start their push 0.25 s after contact, so their first visible move is about 0.33 s (τ 0.7 s). Not checked against a measurement here.
- The interim outfielder values were fitted together in 2026-11-11 (start 0.35 s, top speed 8.2 m/s, read error 3.5 m at 30 m) to line-drive and fly-ball hit rates. The top speed now has a check (in-play best 1-s speed matches); the read error does not.
