# The runner's own steal decision; the slide in the steal race (2026-12-13)

Branch `claude/project-thread-idvbmn`, from main `d836f6d`. Follows the [catcher's throw](2026-12-13-catcher-throw.md) §5.

## 1. Result first

- The steal race was about 0.07 s too kind to the runner (catcher-throw note §4). **Cause: the sim's runner ran through second base.** A real runner slides, and a slide is slower than a run-through. With the sourced slide the race's 50% line now sits about 1 ft *closer* to second than MLB's (about 0.03 s too hard), inside the sources' error.
- The runner on first now makes his own steal decision before each pitch, the same way he judges any other race (pinned model): he knows his own legs, takes the battery from typical values, misreads the catcher's arm, and goes when his chance, one spread of doubt taken off, beats the run table's break-even.
- **A league-average runner (27.0 ft/s) never steals in the sim.** Against an average pitcher and catcher his real chance is 30% from a normal lead and 53% from a big one, below the break-even (about 72%). MLB runners of that speed go on 1.4% of chances and are safe 75%.
- Faster runners do go, and the attempt rate rises with speed as in MLB, but too steeply, and they are almost never thrown out (sim 99–100% safe, MLB about 80%). See §4 for why.
- Full-count sends check: with runners as fast as the ones MLB managers send (27.7 ft/s, Retrosheet + Statcast), strikeouts with the runner thrown out are 45.5% against MLB 39.7% (§5).
- Games: runs 3.37 → 3.36 [3.42 → 3.38]. Every baseline runner runs at 27.0 ft/s, so the decision does not fire; the change comes from the slide on full-count sends.

## 2. The slide (the 0.07 s gap)

Sources:
- **Ficklin, Dapena & Brunfeldt (2016)**, *J Sport Health Sci* 5:356 ([PMC6188574](https://pmc.ncbi.nlm.nih.gov/articles/PMC6188574/)): nine Division I players, a steal of second from a 13 ft lead, 22.9 m timed. Run through (toe past the front of the base) 3.28 ± 0.09 s; head-first slide (first contact with the base) 3.33 ± 0.10 s; feet-first 3.40 ± 0.08 s. Head-first +0.05 s, feet-first +0.12 s.
- **Sports Info Solutions, 2024** ([Stat of the Week, slides](https://www.sportsinfosolutions.com/?p=6845)): every tracked slide into second, 68% feet-first, 30% head-first.

Built (`bb_game::steal`): `SLIDE_EXTRA_S` = [0.05, 0.12] s added to the runner's touch, head-first on `HEAD_FIRST_SHARE` = 30% of attempts (drawn per attempt, `AgentPolicy` sub-index 2). The mean cost is 0.10 s.

Race against Statcast's caught-stealing table (`examples/steal_race_table`, 28.5 ft/s stealer, 40,000 races; MLB 2023–26 from `analysis/statcast/catcher_throwing.py`):

| Distance from 2B at the catch (ft) | pop 1.8 | pop 1.9 | pop 2.0 |
|---|---:|---:|---:|
| 54–57 | 50% (MLB 36) | 16% (22) | 0% (7) |
| 57–60 | 74% (56) | 66% (45) | 30% (29) |
| 60–63 | 83% (65) | 80% (68) | 73% (58) |

Before the slide the sim had 1% / 0% / 0% in the first row and 14% at 57–60, pop 1.9: its 50% line was about 2 ft farther from second than MLB's. Now it is about 1 ft closer. The sim's edge is still sharper than MLB's, and its top cells higher (MLB's 65–68% ceiling has bad throws and missed tags the sim does not have).

## 3. The decision

`bb_agents::running::{StealParams, steals, steal_values}`; called from `live::pitch_moves` for the runner on first with second and third open when `on_the_pitch` does not already send him.

His believed margin = the ball's time from the pitcher's first move to the tag − his own time from that move to the bag:
- Ball: the pitcher's first move to the release (`steal_go_s`, 1.10 s), the pitch's typical flight 0.43 s, exchange 0.64 s and throw flight 1.27 s (Statcast league means), the throw's flight scaled by his misread of this catcher's arm (σ 2.5 mph, drawn once a game per runner and catcher: the pinned model's arm misread), and the typical catch-to-tag of the sim's race, 0.32 s.
- Him: his primary lead, top speed and τ (he knows his legs) and his slide, 0.10 s.

He goes when Φ(margin / 0.20 s − 1.0) beats the break-even (hold − out) / (safe − out) of the 2021–24 run table, with the gain weighted by the scoreboard (`run_weight`): the general runner values, no new knob.

The typical tag is the one value set from the sim itself: with the quoted 0.25 s his belief was 0.06 s short of the race's own margin at every speed, because the race's catch-to-tag averages 0.32 s (a step on throws beyond his tag reach). A runner knows how the race he has run many times comes out. With 0.32 s, belief and race agree within 0.013 s (`examples/steal_chance`):

| Runner | Lead | Real chance | Real margin | Believed margin |
|---|---|---:|---:|---:|
| 27.0 ft/s | normal | 30% | −0.025 s | −0.014 s |
| 27.0 ft/s | big | 53% | +0.048 s | +0.059 s |
| 29.5 ft/s | normal | 99.9% | +0.223 s | +0.236 s |

## 4. Check against Statcast

Statcast Basestealing Run Value leaderboard, target base 2B, 2023–25 pooled by sprint speed (`analysis/statcast/steal_by_speed.py`; 7,513 attempts, 79.8% safe). Sim: `examples/steal_decisions`, 200 games, every runner at one speed.

| Sprint speed (ft/s) | MLB attempts / chance | MLB safe | Sim attempts / chance | Sim safe |
|---:|---:|---:|---:|---:|
| 27.0 | 1.38% | 75.5% | 0% | – |
| 28.0 | 2.45% | 79.5% | 0.22% | 100% |
| 28.5 | 3.43% | 80.3% | 0.83% | 98.9% |
| 29.0 | 3.77% | 79.5% | 2.75% | 100% |
| 29.5 | 5.12% | 83.8% | 6.60% | 99.7% |

(Sim chances: a pitch with first taken and second open. Statcast's also counts first and third.)

What this says, without tuning anything:
- MLB runners at every speed are safe about 80% of the time, close to the break-even plus a little. The sim's are safe nearly always. **The sim's race has too little spread** for a runner deciding before the pitch: every pitch is the same race (same pitcher time, same catcher, same jump), so the runner who goes is sure. In MLB the same runner meets different pitchers' times to the plate, slide steps, holds, catchers, and his own jump differs each pitch.
- MLB's curve is shallow: slow runners still go now and then, fast ones not every pitch. The sim's is steep because the decision has nothing that varies pitch to pitch.
- The missing parts are physical and exist even with average players: **the runner's jump on each pitch** (how well he times the first move; he goes only when he times it well) and **the pitcher's time to the plate varying from pitch to pitch** (slide step, hold). Player variety (runner speed, catcher arms, pitcher deliveries) comes later with ratings.

Two-out excess: with two out the runner takes a big lead (`choose_lead`), +0.6 m, so most of the sim's attempts come with two out (29.5 ft/s: 18% of two-out chances, 1.2–1.4% of others). MLB's split by outs is not checked.

## 5. Full games

Standard run (300 games per set) against main `d836f6d` (ledger): runs 3.37 → 3.36 [3.42 → 3.38]; K% 19.3 → 19.4 [19.4 → 19.4]; BB% 11.9 [11.9]; HR/PA 2.16 → 2.15% [2.25 → 2.24%]; GB .247 → .247, LD .626 → .621, FB .068 → .070 (seed 0). No rules warnings. No steals by the runner's own decision (all runners 27.0 ft/s). Full-count sends (`examples/steal_rates`):

| | Runners | K + thrown out |
|---|---|---:|
| main `d836f6d` (no slide) | 27.0 ft/s, 1,200 games | 34.0% of 156 |
| this branch | 27.0 ft/s, 600 games | 67.4% of 89 |
| this branch | 27.74 ft/s, 1,200 games | **45.5% of 145** |
| MLB 2024 | | **39.7% of 156** |

At first the slide looked wrong here. But MLB managers do not send just anyone on 3-2: Retrosheet 2024 joined to Statcast 2024 sprint speed (`analysis/retrosheet/runner_speed_of_senders.py`, Chadwick register for the ids) gives

| Runners on first | n | Mean sprint speed |
|---|---:|---:|
| at every pitch with second open (the chances) | 143,556 pitches | 27.24 ft/s |
| sent on 3-2, first alone, 0–1 out | 654 | 27.74 ft/s |
| of those, struck out with a throw | 157 | 27.73 ft/s |
| every steal attempt of second, first alone | 3,647 | 28.19 ft/s |

With runners at the sent runners' speed the sim's thrown-out rate is 45.5% against 39.7%, inside the two samples' spread (about 5.6 points). The race is steep in speed: half a foot a second moves the result by 20 points.

Tests: full workspace suite 687 pass, 0 fail; new `running::tests::a_steal_is_judged_against_the_run_tables_break_even` passes.

## 6. Open

- The jump read and pitch-to-pitch delivery time (§4): the next step for the attempt rate and the 80% success.
- Steals of third; first and third (the catcher's choice to throw).
- The slide's mix is drawn per attempt; no runner has a slide of his own.
