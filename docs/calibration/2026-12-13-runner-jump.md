# The steal start varies pitch to pitch: runner's jump, pitcher's delivery (2026-12-13)

Branch `claude/project-thread-eb5c8d`, from main `24df578`. Follows the [steal decision](2026-12-13-steal-decision.md) §4 and §6.

## 1. Result first

- Every steal race used to start the same way: the pitcher's first move 1.10 s before the release, and the runner off at exactly that moment. Now both vary from pitch to pitch. The pitcher's first move varies by σ 0.025 s (one pitcher's own stretch deliveries, Thorburn 2014), and the runner's timing of it by σ 0.09 s (fitted to the spread of MLB steal attempts, Statcast 2023–26).
- With these, the ground a sim stealer gains by the catch spreads by 2.4–2.8 ft between attempts. MLB's spreads by about 2.5 ft once its lead and speed differences are taken out (§2).
- **The steal curve by speed hardly changes, and the sim's stealers are still safe 96–99% of the time (MLB about 80%).** The runner decides before the pitch. He cannot know this pitch's delivery or his jump, so his choice is the same as before. The race is now less sure, but only by 1–3 points of safe rate.
- A trial in which the runner decided at his first step, on how good his jump felt, gave 3–5 times MLB's attempts and was still 95–98% safe for fast runners. It was not kept (§4).
- **What makes MLB steals only 80% safe is mostly after the catch.** With the runner's distance at the catch and the pop time both known, MLB's outcome still spreads by about 3.75 ft (about 0.14 s). The sim's spreads by about 1.5 ft. This spread comes from tags, the throw's line, slides and the runners' own speeds, not from the jump (§3).
- Games: runs 3.33 → 3.33 [3.38 → 3.39]. Baseline runners (27.0 ft/s) never steal on their own; only the full-count sends feel the change.

## 2. Sources and the fit

**Pitcher's delivery, pitch to pitch.** Doug Thorburn, "Raising Aces: Police and Thieves", Baseball Prospectus, 22 Aug 2014, timed stretch deliveries (leg lift to foot strike) by stopwatch from video: Ross and Burnett 1.00–1.05 s, Feldman 0.85–0.90, Cole 0.90–0.95, Ventura and Iwakuma 0.60–0.65 s. One pitcher's pitches fall within a 0.05 s range, the stopwatch's error included. Pitchers who mix a slide step and a full lift spread more (Lynn 0.60–0.80 s, Fister 0.75/0.85). `StealParams::delivery_sigma_s` = 0.025 s, half the common range. This source is weak (one writer, stopwatch, a handful of pitchers). Pitchers' own mean times differ much more (0.60–1.05 s), but that is player variety and comes with ratings.

Statcast agrees that the delivery's spread between pitchers is small for the runner. On the Pitcher Running Game leaderboard (target 2B, 2023–25, 1,001 pitchers, 6,682 attempts), the ground a stealer gains from the first move to the release is 10.85 ft on average. Its spread between pitchers is about 1.0 ft, and between attempts about 3.4 ft (`analysis/statcast/steal_timing_spread.py`; a fit of each pitcher's mean against his number of attempts).

**Runner's jump.** No source measures a base stealer's timing error of the first move. It is fitted to the per-attempt spread on the Statcast Catcher Throwing leaderboard (2023–26, 9,114 attempts with a pop time):

| Part | Spread in the runner's distance from second at the catch |
|---|---:|
| All attempts | 3.04 ft |
| His speed (stealers' sprint speeds σ 1.07 ft/s × 0.87 s) | about 0.9 ft |
| His primary lead between attempts (Statcast leaderboards, 1.15–1.83 ft) | about 1.5 ft |
| Left for his timing: jump, delivery, the pitch's flight | **about 2.5 ft (2.2–2.65)** |

The sim gives each runner one speed and its own lead choice, so the fit target is the spread of the ground gained past the primary lead by the catch (`StealRace::gain_at_catch_ft`, `examples/steal_decisions`). With `jump_sigma_s` = 0.09 s and the delivery spread, 200 games at each speed:

| Runner (ft/s) | 27.0 | 28.0 | 28.5 | 29.0 | 29.5 |
|---|---:|---:|---:|---:|---:|
| Spread of ground gained by the catch (ft) | 2.59 | 2.78 | 2.38 | 2.52 | 2.52 |

(0.06 s gave 1.9 ft; 0.10 s gave 2.6 ft.) The Basestealing Run Value leaderboard gives a larger attempt-to-attempt spread of the gain to the release (3.4–5.3 ft), but from a fit of runner means, which is less firm than the per-attempt distance.

## 3. Check against Statcast

Statcast Basestealing Run Value, target 2B, 2023–25, by sprint speed (as in the steal-decision note §4). Sim: `examples/steal_decisions`, 200 games at each speed.

| Sprint speed (ft/s) | MLB attempts / chance | MLB safe | Sim before | Sim now |
|---:|---:|---:|---:|---:|
| 27.0 | 1.38% | 75.5% | 0% | 0% |
| 28.0 | 2.45% | 79.5% | 0.22%, 100% safe | 0.22%, 95.8% safe |
| 28.5 | 3.43% | 80.3% | 0.83%, 98.9% | 0.85%, 96.9% |
| 29.0 | 3.77% | 79.5% | 2.75%, 100% | 2.75%, 99.0% |
| 29.5 | 5.12% | 83.8% | 6.60%, 99.7% | 6.60%, 98.8% |

The attempts do not change because the decision does not change: before the pitch the runner reckons with the typical delivery and his typical jump, as before.

**Where MLB's 20% caught comes from.** A probit fit to MLB's attempts (Catcher Throwing, 2023–26): caught = Φ((distance − 58.75 − 20 × (pop − 1.9)) / 3.75), distance in ft at the catch, pop in s. With both known, the outcome still spreads by 3.75 ft, about 0.14 s at a runner's speed. The same fit to the sim's races (29.0 and 29.5 ft/s runners, 1,026 races, few caught) gives 59.0 ft and a spread of about 1.5 ft. The 50% line agrees (as the slide fix found). The sim's edge is too sharp. Part of MLB's 3.75 ft is runner speed (σ 1 ft/s over the 2 s after the catch, about 2 ft); the rest is the tag, the throw's line, the slide and tracking error. The sim's tag takes the same 0.25 s on every steal, and its throw errors are small.

## 4. Trial: deciding on a felt jump (not kept)

The runner decides at his first step, on his felt jump: the real jump plus an error of 0.15 s (the pinned runner model's timing error for one look). He goes when the margin less his felt lateness passes the same test.

| Runner (ft/s) | Attempts / chance | Safe |
|---:|---:|---:|
| 27.0 | 4.72% (MLB 1.38) | 79.9% (75.5) |
| 28.5 | 15.4% (3.43) | 95.2% (80.3) |
| 29.5 | 26.3% (5.12) | 98.2% (83.8) |

With an exact feel (error 0) and σ 0.08 s, 29.5 ft/s runners went on 17% and were 100% safe. A runner who feels his jump goes on every good one, and the decision's break-even (about 72%) with one spread of doubt lets far too many through. The curve gets shallow at the slow end, but at the fast end MLB's runners go much less often than the run table says they could. That is a question about the decision and its costs, not about the race.

## 5. Full games

Standard run (300 games per set, on the branch before merging main `477243f`) against main `24df578` (ledger): runs 3.33 → 3.33 [3.38 → 3.39]; K% 19.4 → 19.5 [19.5 → 19.4]; BB% 11.9 [11.9]; HR/PA 2.13 → 2.13% [2.23 → 2.25%]; GB .245 [.244], LD .622 [.610], FB .067 [.076]. No rules warnings.

## 6. Open

- The race after the catch: tag time, throw line and slide spread as MLB's (§3). This is the main cause of the sim's 96–99% safe rate.
- Why MLB's fast runners go less often than the break-even allows (§4): pickoff risk, the hitter's count, the manager's choice. Not built.
- Holding when he times the first move badly (a shut-down): not built; the trial in §4 is the strongest form of it.
- Pitchers' own delivery times, slide steps and holds (ratings).

Tests: after merging main `477243f` (runner catch track), full workspace suite (`cargo test --release --locked --workspace --no-default-features`) 688 pass, 0 fail.
