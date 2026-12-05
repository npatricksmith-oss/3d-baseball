# Hard liners at an outfielder (2026-12-05)

Branch `claude/project-thread-f88zjj`, from main `7137e3e`. Task (owner, "Do A", from the [two-out wall doubles note](2026-12-04-two-out-wall-doubles.md) §6): hard-hit line drives that come down right at an outfielder were caught 75% of the time (MLB about 99%). Find the physical cause with a source before changing the game.

Data: Statcast 2024, the same 22 game days as the two-out note (`type=details`, one day per request). Sim: 600 games (game seeds 0–299 and 1000–1299), probe `examples/hard_liner_at_of.rs` (one line per ball: the nearest outfielder's read error, how close his body came to the ball and the ball's height there). MLB split: `analysis/statcast/of_catch_near_fielder_ev.py`. Cells as in the two-out note: fair balls launched 15–35° at 85–105 mph, coming down 60–125 m out in the park, within 15 m of the nearest outfielder's fixed starting spot (290/320/290 ft at −30/0/30°); "level" is within 3 m of his depth, "behind" deeper, "front" shallower; "side < 6" is within 6 m to his side.

## 1. The size of the gap, with more balls

The 75% came from about 20 balls. With 600 games and the speed split:

| Lands near his spot | Sim, main `7137e3e` | MLB 2024 |
|---|---:|---:|
| Level, side < 6, 85–95 mph | 91% (47) | 100% (46) |
| Level, side < 6, 95–105 mph | 84% (31) | 97% (29) |
| Behind, side < 6, 85–95 | 97% (141) | 99% (101) |
| Behind, side < 6, 95–105 | 90% (126) | 95% (113) |
| **Level and behind, side < 6, all** | **92.8% (348)** | **97.2% (289)** |
| Level and behind, side 6–15 m | 84.3% (362) | 94.4% (342) |
| In front, all | 58.8% (199) | 58.4% (197) |

MLB's rows leave out balls scored as errors (the script drops `field_error`). Among the 290 MLB balls level or behind and within 6 m to his side there is 1 error. The sim scores no fielding errors: a muffed ball is a hit.

Balls in front of him (he must run in) match MLB. The gap is on balls he can reach on his feet.

## 2. What the fielder did on the 25 misses (level and behind, side < 6)

| What happened | Misses |
|---|---:|
| Ball within his reach at a height he can take (glove failed) | 10 |
| Ball passed over his reach (above 2.4 m) | 3 |
| Ball passed 1–2.5 m from him, chest to head high | 6 |
| Ball passed 1–2.5 m from him, low | 4 |
| Never near him | 2 |

His read is good late: at 0.5 s before the ball lands, his landing error is mostly under 1 m. But in 16 of the 25 misses the ball passed him 1.8–2.4 m up, 0.12–0.21 s before it landed, with him 2–7 m in front of the landing point and still moving in at 3–6 m/s. The catches look the same: of the 154 catches where the probe's trace has the ball within 2.4 m up near him before the catch (in the other catches the catch came first, so the probe recorded no height), **116 were taken 2.0–2.4 m up**, at the top of his reach. The review (2026-12-05) counted every catch in the cell on seeds 2000–2299: 124 of 162 at 2.0 m or more before, 6 of 181 after.

## 3. Cause: he planned the take at the top of his reach

`scan_from` (agent-models §5.2) took the earliest point on his predicted path that he can reach standing and that is no higher than his ceiling (`CATCH_MAX_Z` = 2.4 m). On a liner coming at him that is the point where it first comes down to 2.4 m: so he runs in to meet it there. A ball read a little high or long, or a step short, goes over his glove; one read a little wide passes him at full stretch.

Real fielders do not do this. McLeod & Dienes (1996, J. Exp. Psychol. Hum. Percept. Perform. 22(3):531–543) filmed skilled fielders running to catch balls lofted from a bowling machine: they "run through the place where the ball drops to catch height at the precise moment that the ball arrives there" (abstract). The value of catch height is not measured there; it comes from their footnote 7, which cites a cricket coaching book (Richards & Murphy 1988, p. 127): fielders "prefer to catch a ball that has been hit high in the air just in front of their eyes", and "stretch their arms out to catch the ball as a last moment adjustment only if they have failed to get to the right place". Using that preference for line drives is our step; no source measures where outfielders take liners. The gaze strategy that the read model already follows (Chapman 1968; agent-models §5.1) brings the fielder to where the ball comes down to his eyes.

## 4. Fix (`66fb927`)

On its first flight a fielder plans the take where the ball has come down to his eye height (`PLAN_CATCH_Z` = `EYE_H` = 1.7 m, an existing parameter). Only if he cannot meet it there before it first comes down does he plan the earliest take overhead, as before. Capture is unchanged: he can still take any ball up to the ceiling. No new tuned number.

Tests: `a_liner_he_can_meet_anywhere_is_planned_at_his_eyes` (a liner at the centre fielder: the plan has the ball 1.4–1.7 m up; the old rule gave 2.28 m and fails it) and `a_liner_he_can_reach_only_overhead_is_still_planned_in_the_air` (the take at the eyes is out of reach in time, so he still plans the overhead take, not the hop).

**One saved play changes.** Seed 264 play 109 (a sinking liner to left, runner on second, none out): the left fielder used to catch it at his shoetops; now he takes it on the short hop, 0.08 s after it lands, 0.2 m short. Early in his run his read still had the ball deep, and the later planned take gave him more time in hand, so he ran in a little slower (2.0 against 2.2 m/s at 1.15 s). That is the "run only as fast as needed" of McLeod & Dienes (their Experiment 1), and a ball this close is a step either way. Its two tests were changed: `seed_264_play_109_the_sinking_liner_is_now_a_short_hop_single_and_he_only_comes_in` now guards the old fault (he never goes back from where he stood) and that he fields it on the fly or its first hop; the jobs test checks the bases are covered until the ball is secured or first comes down.

## 5. Result (600 games, same seeds)

| Lands near his spot | Before | After | MLB |
|---|---:|---:|---:|
| Level and behind, side < 6 | 92.8% (348) | 94.5% (361) | 97.2% |
| Level and behind, side 6–15 m | 84.3% (362) | 86.9% (352) | 94.4% |
| In front | 58.8% (199) | 57.7% (208) | 58.4% |
| Caught balls taken 2.0–2.4 m up (side < 6; catches with a recorded height, see §2) | 116 of 154 | 38 of 335 | – |

(The counts per cell change a little because the games change after the first changed play.) Most catches are now 1.2–2.0 m up. Misses level and behind within 6 m: 25 → 20. Of the 20, 9 are glove failures with the ball in reach.

Standard run (ledger): runs 3.06 → 3.06 [2.93 → 2.88]; line-drive hits .677 → .672 [.661 → .655]; fly-ball hits .106 → .109 [.098 → .099]. Small, as expected: the change moves a few balls a game.

## 6. Open

- **Glove failures on hard liners.** In the sim about 2.5% of hard liners in his reach near his spot are muffed (9 of 361); MLB charged 1 error on 290 such balls (0.3%). The glove error grows with ball speed (`glove_sigma_mult`, k_v = 0.25, and `hands` = 1.8 cm, both [E], fitted to the routine-play band). The spec's own check (agent-models §5.4) gives 0.4% only for a slow ball; at 30 m/s it is about 3%. This is the rest of the gap at the fielder's spot. It needs a source for how a catch fails with ball speed before any change.
- Balls 6–15 m to his side: sim 87% vs MLB 94%. MLB positions by batter (not in the data), so this comparison is unsure.
