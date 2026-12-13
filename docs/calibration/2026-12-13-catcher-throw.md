# The catcher's throw to second; runners sent on a full count with fewer than two out (2026-12-13)

Branch `claude/project-thread-lou1h5`, from main `9734498`. Follows [going on the pitch](2026-12-13-going-on-the-pitch.md) §3 "Not built".

## 1. What the sim had

No steals, no pickoffs, no catcher's throw. The rules engine had no live ball after a pitch that was not hit: every such pitch ended dead. A runner went with the pitch only with two out and a full count, where strike three ends the inning. With fewer out, MLB managers send the runner on first on about a quarter of 3-2 pitches, and strike three then leaves him stealing.

## 2. MLB data

**Statcast Catcher Throwing leaderboard** (Baseball Savant, 2026 season as served; [analysis/statcast/catcher_throwing.py](../../analysis/statcast/catcher_throwing.py)). Means over 72 catchers, weighted by attempts (2,942):

| | MLB |
|---|---:|
| Pop time (catch to the fielder's catch at second) | 1.908 s |
| Exchange (glove to release) | 0.6425 s |
| Throw flight | 1.2655 s |
| Release speed on attempts | 79.7 mph |
| Runner's distance from second at the release | 64.55 ft |
| Runner's distance from second when the pitch crosses the plate | 54.67 ft |
| Stealers' sprint speed | 28.5 ft/s |
| Caught stealing | 21.6% |

Spread of one attempt's pop time 0.085 s (2026); spread of catchers' means 0.056 s. The page also carries every tracked attempt since 2016 (pop, runner distance at the plate, caught or not). Caught-stealing rate, 2023–2026, by runner distance from second at the plate and pop time:

| Distance (ft) | pop 1.8 | pop 1.9 | pop 2.0 | pop 2.1 |
|---|---:|---:|---:|---:|
| 51–54 | 16% | 7% | 4% | 0% |
| 54–57 | 36% | 22% | 7% | 3% |
| 57–60 | 56% | 45% | 29% | 15% |
| 60–63 | 65% | 68% | 58% | 37% |

**Retrosheet 2024** ([analysis/retrosheet/run_on_pitch_outcomes.py](../../analysis/retrosheet/run_on_pitch_outcomes.py)): first base alone taken, fewer than two out, the runner going on a 3-2 pitch that ended the plate appearance (654): walk 199, ball in play 296, strikeout 159. Of the strikeouts with a steal recorded, the catcher threw the runner out on **62 of 156 (39.7%)** (swinging 41 of 115, called 21 of 41). All steals of second in 2024: 3,806 attempts, 82.2% safe. With first and third the runner was never thrown out on a strikeout (0 of 16): the catcher does not throw there.

Share of 3-2 pitches the runner on first goes on, first base alone ([going_on_the_pitch.py](../../analysis/retrosheet/going_on_the_pitch.py)): 25% of 1,555 with none out, 28% of 1,951 with one.

## 3. Built

- **Rules** (rules-spec §8): `BaseLeft` while the pitch is judged marks a runner leaving with it. On a pitch not put in play that is not a foul and does not award him the base, the play becomes `PlayState::Steal`: safe on a `BaseTouched` of the base ahead (`AdvanceCause::Steal`), out on a `TagContact` (kind `Tag`), back on a `BaseTouched` of his own base or a `PlayEndCheck`. Strike three holds the next plate appearance until the steal is settled; a third out on it ends the half, and the next batter leads off the next inning. Tests in `bb_rules/tests/steal.rs`.
- **The send** (`on_the_pitch`): with fewer than two out the runner alone on first goes on `FULL_COUNT_SEND` = 25% / 28% of 3-2 pitches, drawn per pitch (`AgentPolicy`, sub-index 1). This is the measured rate of a manager's choice, an input of the play. It is not fitted to any result of the race.
- **His start** (`ShuffleParams::steal_go_s` = −1.10 s from the release, [E, fitted]): going, he leaves at the pitcher's first move (the drawn delivery's set ends at −1.10 s). Fitted to the stealers' distance at the release (sim 64.9 ft for a 28.5 ft/s runner with the tracked 10.2 ft primary lead and τ 0.76 s); check at the plate 54.8 ft against 54.67. The first version (two out only) left at the shuffle's first step, −0.64 s, and was 9 ft short at the release. This start applies to every runner going on the pitch, two out included.
- **The catcher's throw** (`bb_game::steal::race`): exchange 0.64 s [S] (σ 0.05 s per throw, from the spreads above), full-effort throw 79.7 mph [S] (`CATCHER_ARM_MPH`, also the catcher's `ArmStrength` now; before, the unsourced 36 m/s = 80.5 mph) with the usual 3% speed and 1.2° direction noise, aimed knee-high (0.5 m [E]) at the bag, under drag and backspin. Cover man: second baseman with a right-handed batter, shortstop with a left-handed one [C]; he runs to the bag from his spot after the pitch reaches the plate (+ his reaction). Tag at the bag's front edge `tag_apply_s` (0.25 s) after his catch, plus a step for a ball beyond his tag reach. A throw more than 3 m off gets past him (safe; the extra base on the loose ball is not built). The runner is safe when his foot is within 0.3 m of the bag, the live play's rule.

## 4. Checks

**The catcher** (test `the_catchers_pop_time_is_statcasts`, 400 throws): exchange 0.640 s (0.6425), release 79.8 mph (79.7), flight 1.259 s (1.2655), pop 1.898 s (1.908). The flight is the sim's throw physics alone; nothing was fitted to it.

**The race against Statcast's table** (`examples/steal_race_table.rs`, a 28.5 ft/s stealer, leads spread to cover the distances):

| Distance (ft) | pop 1.8 | pop 1.9 | pop 2.0 |
|---|---:|---:|---:|
| 54–57 | 1% (MLB 36) | 0% (22) | 0% (7) |
| 57–60 | 57% (56) | 14% (45) | 0% (29) |
| 60–63 | 72% (65) | 69% (68) | 15% (58) |

The sim's 50% line sits about 2 ft (about 0.07 s) farther from second than MLB's, and it is much sharper. Every sim stealer has the same speed and the tag time has no spread; MLB's stealers range in speed and slide, throws vary in height, and tags vary. The sharp edge is expected from the baseline (no player variety); the 0.07 s offset is open (candidates: the slide's arrival, which the sim takes as a run-through; the tag).

**Full games** (`examples/steal_rates.rs`, 1,200 games, seeds 0–1199):

| | Sim | MLB 2024 |
|---|---:|---:|
| 3-2 pitches with first alone the runner goes on, 0 / 1 out | 24.9% / 28.1% | 25% / 28% |
| Strikeouts on those with the runner thrown out | **34.0% (53 of 156)** | **39.7% (62 of 156)** |
| Runner from first at the catch, ft from second | 56.3 | 54.7 (stealers) |
| Pop time | 1.896 s | 1.908 s |

The thrown-out rate on strikeouts is the race's outcome and was not fitted. The two samples differ by 5.7 points with about 5.5 points of combined sampling spread. Sim runners are league-speed (27 ft/s), slower than Statcast's stealers (28.5 ft/s), so they are 1.6 ft farther back at the catch.

**Standard run** (300 games per set): runs 3.32 → 3.37 [3.43 → 3.42]; K% 19.4 → 19.3 [19.5 → 19.4]; BB% 11.9 → 11.9 [11.9 → 11.9]; HR/PA 2.14 → 2.16% [2.27 → 2.25%]; GB .245 → .247, LD .626 → .626, FB .065 → .068 at seed 0; no rules warnings. The change is within the two sets' spread.

**Tests:** full suite passes except `throw_choices::a_ground_single_with_a_runner_in_scoring_position_gives_every_infielder_his_job`, which failed on main `9734498` too; after merging main `104f8ea` (its fix) it passes, with the steal, timeline, rules, agents and FFI tests. New: `bb_rules/tests/steal.rs` (4), `steal::tests` (2), `running::lead_tests::going_puts_him_where_base_stealers_are`.

## 5. Open

- Steals at other counts (MLB 1.6 attempts a game): the runner's own steal decision and his read of the delivery. The race is ready for it.
- First and third with fewer than two out (11–23% go in MLB): the catcher's choice not to throw.
- The race's 0.07 s offset and its sharpness against Statcast's table (§4).
- A throw that gets past the cover man gives no extra base; a bounced strike three (the batter running to first) is not modelled.
- Presentation: the timeline shows the throw, the cover man's run and the runner's run; the client has no catcher throw or slide animation yet.
