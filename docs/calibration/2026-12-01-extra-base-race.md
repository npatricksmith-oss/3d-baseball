# Why runners take too few extra bases: the race home (2026-12-01)

**Job.** After D24 (owner Q80) runs fell to 3.91 [4.04] a team-game, and runners took fewer extra bases than MLB. The owner ruled that the cause is to be looked for in the runner's read and the throws, not in the leads (Q80 (b)). This note finds where the shortfall is and what it is made of. Branch `claude/project-thread-i58wct`, from main `6f7a5c7`. The two experiments of §3 were temporary builds. It ended with an owner question, **Q86**, answered the same day: option 1 (§5).

Probe: `runner_timing` (one row per runner on first or second on a scorer-credited outfield single), games 0–299, as four runs of 75 games. Standard run on `6f7a5c7`: runs 3.91 [4.04], equal to the ledger's D24 row.

## 1. Where the shortfall is

All singles (`runner_timing` counts; MLB from the [decision-model note §1.1](2026-11-15-runner-decision-model.md#11-extra-bases-taken-from-baseball-references-league-baserunning-table), Baseball-Reference 2024):

| | Sim | MLB |
|---|---:|---:|
| First to third on a single | 29.6% (331/1119) | 31.7% |
| Second to home on a single | 52.2% (271/519) | 61.7% |

First to third is within about 2 points. **The shortfall is second to home**, and only at the corners. Runner on second, outfield single, by the fielder (Retrosheet 2024 counts from the [runner-start note §1](2026-11-23-runner-start-open.md#1-two-out-sends-from-second-on-singles)):

| Sent home | Left | Center | Right |
|---|---:|---:|---:|
| Two out, sim | 73% (36/49) | 98% (64/65) | 71% (42/59) |
| Two out, MLB | 91.3% | 96.2% | 92.9% |
| 0–1 out, sim | 32% (20/63) | 74% (75/102) | 34% (26/77) |
| 0–1 out, MLB | 52.2% | 62.6% | 55.9% |

Center is at or above MLB. Left and right are about 20 points short at every number of outs.

## 2. The runner decides well; the race is too quick for the ball

- **The runners are not timid.** Of the corner runners sent with two out, 6 of 78 were put out (7.7%), against MLB's 2.2–5.6% of those sent. With 0–1 out, 3 of 46 (6.5%), against about 5% of all attempts from second (Baseball-Reference). A runner who went more often would be put out more often than MLB's runners are.
- **The held runners would have been beaten.** With two out at the corners, the 30 held runners were 0.3–0.6 s behind `runner_timing`'s clean-throw benchmark, which is itself about 0.28 s slower than the sim's real throws ([two-out send note §2a](2026-11-23-two-out-send.md#2a-the-runners-read-of-the-throw-home-review-p2-1)).
- **The read costs little.** With two out the runner loses 0.16 s to the read at contact; with 0–1 out 0.32 s, plus his freeze on liners (on 36–66% of line-drive singles), which on the cases traced was a freeze on a ball that looked catchable (seed 12 play 7: his first look read 0.75 with the left fielder 6 m from the catch point; the ball fell beside him). Nothing there is out of line with a real runner.
- **The parts that have a source agree with it.**
  - The throw's flight: the sim's own solver gives 2.77 s for 270 ft at 90 mph (Kagan's drag-and-backspin model, 2.75 s; [The Physics of the Cutoff, 2014](https://tht.fangraphs.com/tht-live/the-physics-of-the-cutoff)) and 3.51 s for 321 ft at 92.1 mph (Dominijanni's model of a Laureano throw, about 3.5 s; [The Physics and Timing of the Outfield Bounce Throw, 2018](https://tht.fangraphs.com/the-physics-and-timing-of-the-outfield-bounce-throw/)). Both pages are models, not measurements.
  - The throw's speed: median first throw 89.6 mph from average left and right fielders, against Statcast's position means of 87.4 and 90.7 mph (`ARM_MEAN_MPH`).
  - The runner's speed: the league's 27 ft/s.
- **The parts that could hold the time have no source:** the outfielder's catch-to-release (0.85 s at grade 50, measured 0.83–0.97 s on these throws) and the catcher's receive-and-tag (0.25 s, one low-confidence quote for a tag at home: [tag-up note](2026-11-14-tag-ups.md)). The recommendation below goes against that quote: it fits the outcome rates, not a measurement. Searches today for a measured outfield catch-to-release found none. This repeats the [throw-race note](2026-11-19-throw-race.md#6-conclusion-stop-and-report-job-step-2)'s finding for tag-ups from third: the ball's race home is 0.3–0.5 s quicker than MLB's outcomes imply.

## 3. Two experiments: where the missing time belongs

Each adds 0.3 s to one part, in the world and in every player's belief of it, on the same 300 games (temporary builds; not kept):

| | Main | +0.3 s outfield catch-to-release (every throw) | +0.3 s for a tag at home only |
|---|---:|---:|---:|
| Runs, seeds 0 [1000] | 3.91 [4.04] | 4.13 [4.25] | 4.06 [4.13] |
| First to third (MLB 31.7%) | 29.6% | **35.5%** | 29.9% |
| Second to home (MLB 61.7%) | 52.2% | 59.5% | 58.7% |
| Corners sent, two out (MLB 91–93%) | 73 / 71% | 87 / 80% | 82 / 86% |
| Corners sent, 0–1 out (MLB 52–56%) | 32 / 34% | 45 / 40% | 41 / 38% |
| Center sent, two out / 0–1 out | 98 / 74% | 100 / 75% | 100 / 71% |

- A slower outfield exchange helps second to home but overshoots first to third by about 4 points: the races to third were already about right.
- Time added only at home closes most of second to home and leaves first to third where it was.
- **So the missing time is in the race to home, not in the outfielder's hands.** The part of the play that is only at home is the catcher: taking a long throw (often off line or on a hop) and putting the tag on a sliding runner. The sim's catcher takes the throw where it comes and tags 0.25 s later, the same as an infielder tagging at second.

The experiment did not touch tag-ups from third, which use the same race home and are short by about 15 points from this race ([throw-race note](2026-11-19-throw-race.md)); they should rise too.

## 4. Q86 (owner)

*What the game does now.* On a single to left or right with a runner on second, the throw home beats an average runner more often than in the major leagues. Runners there go home on about a third of chances with 0–1 out (MLB about 54%) and three quarters with two out (MLB about 92%), and second to home is 52% against 62%. Runners decide well: when they go they are put out a little more often than big leaguers. First to third is right.

*What is wrong.* About 0.3 s is missing from the play at home. Everything with a source (the throw's flight, its speed, the runner's speed) agrees with the source. What is left is unmeasured: the catcher taking a long throw and making the tag (0.25 s now, the same as a tag at second).

*Options.*
1. **(Recommended) A play at home takes the catcher longer:** his receive-and-tag on a throw from the outfield becomes a named, unsourced value about 0.3 s longer than at the other bases (0.55 s), and runners and fielders know it. Closes most of second to home, leaves first to third, and should help tag-ups from third. Runs rise about 0.1–0.15.
2. Keep looking for a measurement first (Statcast publishes no outfield or catcher tag timing that I could find), and leave the game as it is.
3. A slower outfielder catch-to-release on every throw (0.85 → 1.15 s). Closes second to home about as well, but first to third goes 4 points over MLB.

*Recommendation:* option 1. It is the smallest change that fits every measured rate, and it names the one part of the play at home with no source, so a measurement can replace it later.

**Answered (owner, 2026-12-01): option 1.** Built as `HOME_TAG_EXTRA_S` (PLAN D26, agent-models §6.4).

## 5. As built, and first to home on a double

The build equals the §3 experiment on every count (runs 4.06 [4.13]; first to third 29.9%; second to home 58.7%; corners as in §3). On the other seed set (games 1000–1299, measured by the [review](../reviews/2026-12-01-opus-home-tag-review.md), P2-1) the change is larger: second to home 55.5% → 65.6%, first to third 31.3% → 32.1%, corners sent with two out 74/73% → 92/82%, with 0–1 out 50/39% → 56/51%, center with 0–1 out 69% → 76% (MLB 63%). **Second to home is 59–66% by seed set against MLB's 61.7%**: the change closes the gap on one set and overshoots by 4 points on the other. First to third moves within noise on both.

One rate moved the wrong way, which §3 had not measured:

| First to home on a double (runner on first), by outs 0 / 1 / 2 | Main | With the home tag | Retrosheet |
|---|---:|---:|---:|
| Scored | 48 / 50 / 62% (165/286, 57.7%) | 53 / 56 / 71% (182/278, 65.5%) | 31 / 35 / 59% (MLB all 38%) |
| Put out | 3 | 1 | 2.5% of chances |

The owner asked for this to be traced before the merge. On main (temporary probe, games 0–299 and 0–149):
- **The defense almost never throws home on these plays.** 2 throws home in 286 chances; no runner who scored had a throw home. The runners are not winning close races: they score with no play.
- **The sim's doubles are nearly all balls fielded at the wall.** 237 of 286 (83%) were fielded 95 m or more from home; the runner from first scored on 157 of them, on 8 of the other 49.
- **Balls at the wall are often singles.** In 150 games, 122 singles with a runner on first were fielded 95 m or more out, and 208 at 80–95 m: the batter-runner stopped at first on balls a real batter takes second on. This is the open task "Batter-runner stops at first on 97/279 double cuts, some fielded 120 m out".
- So the scorer's doubles in the sim are the deepest balls only, where any runner scores, while the shorter doubles of MLB's mix (cut off in the gap or down the line) are singles here. **The high rate is the batter-runner's fault, not the race home.** The home tag lets runners take what the world gives (more of them go on the deepest balls, still with no throw home and fewer put out); it does not make a race too easy.

Next, in its own task: the batter-runner who stops at first on a ball at the wall. Fixing it should bring first to home on a double down toward MLB and lower first to third on singles a little (the deep singles move to doubles).

## 6. The batter-runner's turn at first (built 2026-12-01)

Branch `claude/project-thread-od1smq`, from main `de10404`. Spec: agent-models §6.2, "the turn at first".

**What the batter-runner did.** A temporary trace of his decision at first (35 games, seeds 0–6, 40–46, 80–86, 120–126; probe removed) found 38 singles fielded 80 m or more out on which he did not go on, and on the deepest ones (fielded 95 m+, margins of 1.5–3.9 s to second) he was *blocked*: the runner ahead had not yet visibly cleared second. A runner may take a base only once every runner ahead has cleared it, so he ran through the bag, pulled up down the line, walked back, and decided again from rest only when back on the bag, about 5 s later. Examples: seed 44 play 169, runner from first 9 m short of second at 7.8 m/s when the batter reached first, ball still loose at the wall (margin 3.1 s); seed 44 play 250, runners on first and second just leaving after a fly that dropped at the wall (margin 3.6 s). When he was not blocked he went on as a real batter would.

**The change.** On a ball beyond the infield that has come down, a batter-runner who does not go on at first rounds the bag and stops on a turn, as coaching teaches on every base hit, farther the farther the ball is from first ([Hitter Turned Base Runner Points](https://s3.amazonaws.com/assets.ngin.com/attachments/document/0011/2207/Hitter_turned_Base-runner.pdf), points 4–6; a youth drill marks 25% of the way to second as an aggressive turn, [Dugout Captain](https://www.dugoutcaptain.com/drill/base-hit-turns/)). From the turn he decides as any runner between bases, and as soon as the runner ahead clears second if that was what held him. For the batter-runner, a runner ahead who is off first and running on through second clears it, as a runner going home already cleared the plate.

**Three builds, measured with `extra_base_rates`** (300 games, seeds 0–299, average fielders; MLB first to home on a double 38%, Retrosheet via note §5):

| | Main | Turn always 6 m | Turn as deep as he gets back from | + no turn or following while the ball is in the air | + follows only a runner who cannot stop at second (built, review P1-1) |
|---|---:|---:|---:|---:|---:|
| First to home on a double | 65.5% (182/278) | 46.7% (164/351) | 46.3% (179/387) | 50.8% (182/358) | 53.1% (182/343) |
| Doubles | 1273 | 1434 | 1409 | 1373 | 1357 |
| First to third on a single (MLB 31.7%) | 29.8% (330/1106) | 22.4% | 22.1% | 24.4% (236/966) | 24.5% (242/988) |
| Batter-runners tagged out | 97 | 589 | 146 | 119 | 107 |

- *Always 6 m:* braking into a 6 m turn and starting back from rest took him about 3 s off the bag, and the defense's routine throw behind him (outfielder to cutoff to first) put him out (seed 0 play 50). The depth is now the farthest, up to 6 m, from which his own legs bring him back before his read of the ball to first plus a tag, with his usual caution; under 3 m he runs through.
- *In the air:* a batter-runner who went on or turned on a fly still in the air ran up behind the runner ahead holding partway, who came back on the catch; the rules then had him passing that runner (seed 37 play 55). On a ball in the air he now runs through as before, and the "following" rule waits for the ball to come down. That cost about a quarter of the gain at first to home on a double.
- *A runner ahead who can stop at second* ([Opus review](../reviews/2026-12-01-opus-batter-turn-review.md) P1-1): following any runner from first running for second, the batter went 15–20 m past first and was tagged going back when that runner held second (tags at first with the runner ahead on second, 3 → 23 per 300 games). He now follows only a runner who visibly cannot stop at second (his speed over the read time, then his braking).

**What it shows.** The deep singles that became doubles were where the runner from first took third. The review split first to third by where the ball was first secured: below 95 m the rates of main and the branch agree within noise on both seed sets; all of the change is in balls secured 95 m or more out, where about 95 singles a set became doubles and the rate on those left fell from about 60% to 41–49%. First to third on all singles is now 24.5%, 7 points short of MLB. The old 29.8% was near MLB only because wall balls counted as singles. As with the race home before Q86, the race to third on an ordinary outfield single now looks too quick for the ball, or the runner too cautious; not traced. Doubles were already high (2.1 a team-game in this probe against 1.57 in the 2024 AL, [Baseball-Reference](https://www.baseball-reference.com/leagues/AL/2024.shtml): 3,808 doubles in 2,428 team-games) and rise to 2.3, so balls reach the wall too often, a matter for the hit and fielding work, not the batter-runner.

**Left:** the turn on a ball in the air; per-runner aggressiveness on the turn; outs on the turn not counted separately from other batter-runner outs.

## 7. First to third on a single: where the shortfall is (traced 2026-12-01)

Branch `work/first-to-third`, from main `c7ec1ee`. Diagnosis only: no sim source changed. Probe: `runner_timing` (games 0–299 and 1000–1299), throwaway trace hooks (not kept). Standard run on `c7ec1ee`: runs 4.08 [4.13], equal to the ledger.

**MLB by fielder.** Counted from Retrosheet's 2024 event files (2,429 games; `analysis/retrosheet/first_to_third.py`, which reproduces Baseball-Reference's 31.7% / 1.1% / 61.7% within a point):

| First to third on a single | Left | Center | Right | Infield | All | Put out (of chances) |
|---|---:|---:|---:|---:|---:|---:|
| MLB 2024 | 17.5% (390/2231) | 36.5% (824/2256) | 45.7% (1181/2582) | 15.8% | 30.9% | 1.1% |
| Sim, `c7ec1ee`, 600 games | 13.6% (63/462) | 41.4% (265/640) | 30.3% (164/542) | about 10% | 25.9% (532/2052) | 2.8% |

MLB's right field is about 45% for every kind of single, shallow liners included (`9 LS` 45%, `9 G` 47%). **Most of the shortfall is on singles to right (−15 points)**; left and infield singles are a few points short; center is 5 points over.

**The held runners would be beaten in the sim's world.** Against `runner_timing`'s noise-free throw (the fielder's real secure, 0.85 s exchange, his arm), held runners at the corners and center lose by a median 0.4–1.4 s; so the hold is right for the world as it is. In right field the sim's throw beats them by a median 0.65 s, where MLB's runners go 46% of the time.

**Where the sim's right-field race differs from center** (eligible runners, median):

| | Secured (s after contact) | Pickup from home | Pickup to third | Exchange | Throw | Benchmark ball at third |
|---|---:|---:|---:|---:|---:|---:|
| CF grounders | 3.45 | 88 m | 72 m | 1.10 s | 89.5 mph | 6.62 s |
| RF grounders | 3.17 | 79 m | 75 m | 0.98 s | 91.4 mph | 6.45 s |

The runner reaches second at about 3.5 s on both. So in the sim the throw from right to third is barely longer than from center, and right fielders field singles sooner. Outfield starting spots (290/320/290 ft at ±30°) agree with the published averages within a few feet (SIS 2017: 296/318/294 ft at ±27°, [SABR, 2024](https://sabr.org/journal/article/plummeting-batting-averages-are-due-to-far-more-than-infield-shifting-part-one-fielding-and-batting-strategy/); FanGraphs 2022: 297/321/294 ft, [Eisert](https://blogs.fangraphs.com/more-than-a-putout-puzzle-revisiting-the-problem-of-outfield-alignment/)). Arms: RF 90.7, CF 89.6 mph (Statcast). Not found yet: what makes MLB's right-field race so much easier than center's.

**Two experiments (temporary builds, not kept), 600 games:**

| | Main | +0.3 s on every tag at third | +0.3 s outfield exchange |
|---|---:|---:|---:|
| First to third (MLB 30.9%) | 25.9% | 33.3% | 30.5% |
| Left / center / right (outfield singles) | 13.6 / 41.4 / 30.3% | 20.5 / 50.2 / 38.8% | 14.5 / 47.5 / 36.1% |
| Second to home on a single | 61.9% | 62.3% | 68.3% |
| Runners from first put out | 57 | 38 | 60 |
| Triples, seeds 0–299 (`extra_base_rates`) | 279 | 377 | — |
| Runs, seeds 0 [1000] | 4.08 [4.13] | 4.24 [4.20] | 4.31 [4.41] |

Both lift every field alike, so center overshoots further while right stays short. The tag at third also lifts triples by a third (they are already 0.47 a team-game against MLB's about 0.13, calibration-targets B2.7), and the slower exchange lifts second to home 6 points over MLB. **So the missing time is not a general one, as it was at home (Q86); it is specific to singles to right.** Neither is kept.

**Other findings.**
- Runners are put out 2.5 times as often as MLB's (2.8% of chances against 1.1%; of those who go, 9.7% against about 3.4%). About 20 of the 57 put out in 600 games went for third and then turned back after the throw, braked over 7 m past second and were tagged going back (seed 77 play 172: 6.8 m past second at 8.2 m/s when the throw was let go). A real runner that far past second keeps going.
- At his first decision at second (about 3.5 s, often before the ball is secured), the runner believes the ball will be at third 0.2 s (left, right) to 0.5 s (center) later than the benchmark: he uses a league-typical arm (37 m/s, 83 mph) and exchange (0.75 s) for every outfielder. This optimism is largest in center, which may explain part of center's excess.

**Next.** Trace singles to right one by one against singles to center: the fielder's route and pickup, his footwork to third, and what the runner sees. The turn-back on a lost race is its own item.

### 7.1 Right against center, by where the ball is fielded (2026-12-01)

Retrosheet's hit-location codes split MLB's rates by where the single was fielded (same script, location instead of depth; codes with 100+ chances):

| MLB 2024 | Toward the line | Straight at him | Toward center |
|---|---:|---:|---:|
| Right (`9L` / `9`, `9S` / `89`, `34`) | 78% | 29%, 41% | 37%, 39% |
| Center (`89` / `8`, `8S` / `78`) | 57% | 22%, 29% | 29% |
| Left (`7L` / `7`, `7S` / `78`) | 22% | 6%, 7% | 27% |

The sim's (runner_timing with the fielder's spot and velocity at the secure, games 0–299, throwaway columns), by the angle of the secure from home: right 15–25° 40%, **25–35° (straight at him) 10%**, 35–50° 55%; center −15 to −5° 37%, **−5 to 5° 8%**, 5–15° 55%; left −35 to −25° 7%. A fielder moving toward the line, away from third, gives the runner third in both (sim right 48–50%, MLB `9L` 78%).

**So the shortfall is on singles straight at the center and right fielders.** MLB's rate there rises with the throw's length (left 6%, center 22–29%, right 29–41%); the sim's does not (9%, 9%, 12%). Straight-in singles, median (eligible runners):

| | Secured | Pickup to third | Exchange | Release | Flight | Ball at third (benchmark) | Margin (ball first) |
|---|---:|---:|---:|---:|---:|---:|---:|
| Left | 2.82 s | 52 m | 0.88 s | 90.6 mph | 1.58 s | 5.23 s | 1.56 s |
| Center | 2.92 s | 69 m | 0.88 s | 91.8 mph | 2.18 s | 6.00 s | 0.83 s |
| Right | 2.97 s | 75 m | 0.88 s | 93.6 mph | 2.40 s | 6.18 s | 0.72 s |

The runner reaches second at 3.5 s on all three. For MLB's right-field rate the race there must be about even, so the sim's straight-in race to third is about 0.5 s too quick for the runner. The sourced parts agree with their sources (flight for the speed and distance; arms; runner top speed). The straight-in release speeds (91.8–93.6 mph) are 2–3 mph above Statcast's top-10% means because of the run-up gain (`momentum_gain_mps`), about 0.07 s of flight: real, but small. The unsourced parts are the outfielder's exchange on a charged ball (0.88 s; but the sim's mean outfield pickup-to-release, 1.12 s, is already above Tango's ≈0.95 s), the tag at third (0.25 s), and the runner's start and read (lead 3.1 m, the read at contact 0.25 s with two out and 0.50 s otherwise).

The runner's own decision is not the cause: at his decision he believes the ball 0.3–0.8 s slower than the benchmark (he uses a league-typical 83 mph arm and 0.75 s exchange), so he is if anything hopeful, and he still holds.

Owner question Q88 (TASKS.md): where the missing half second belongs.

### 7.2 Q88 answered: measurements (2026-12-02)

**Owner, Q88 (2026-12-02):** "We need to get real world measurements for outfielder charge and throw (maybe will be player variability). We also need a baseline (average) Measured runner first to third time. Remember, each player will have their own speed rating so variability is welcome."

**The runner's times, measured.** Statcast's 2016 league averages ([MLB.com, 2016](https://www.mlb.com/cut4/2016-s-fastest-baserunning-feats-in-mlb-c209340878); clock from contact, as for home to first; the article does not state it, but Billy Hamilton's 5.24 s first to third, running on the pitch, only fits a contact start), against the sim on `40af916` (150 games, average fielders, a throwaway probe; times from contact to the touch of the base, runners who stopped there):

| | Statcast 2016 average | Sim | Sim faster by |
|---|---:|---:|---:|
| Home to first (sim: ground balls) | 4.62 s (RHB), 4.58 s (LHB) | 4.31 s | 0.3 s |
| First to third | 7.92 s | 7.26 s (mean; median 6.70) | 0.66 s |
| Home to third (triples) | 12.01 s | 11.02 s | 1.0 s |
| Inside-the-park home run | 16.03 s | not measured | |

**The sim's runners are about 0.35 s too fast for every base they round**, after the 0.3 s at first: home to third has two turns (1.0 − 0.3 = 0.7 s), first to third one (0.66 s, part of it the start). The sim's runner moves along the base line with no cost for the turn: in the seed 77 play 172 trace he passes second at 8.11 m/s and keeps 8.13 m/s. A real runner rounds the bag on a curve, about 20 ft longer from first to third (Kagan's model: 7.25 s on the curve against 7.87 s stopping at second, at 32 ft/s; [First to Third, 2011](https://physics.csuchico.edu/baseball/resources/POBActivities/POB/FirstToThird.pdf)), or slows to turn. Home to first (4.31 s) is inside calibration-targets' 4.2–4.7 s band but 0.3 s under Statcast's 2016 average.

This fits the rest: the race to third is about 0.5 s too quick for the runner on straight-in singles (§7.1); triples (0.47 a team-game, MLB about 0.13) and first to home on a double (53%, MLB 38%) are too high, and both round two bases. Second to home rounds third and is at MLB only through Q86's tag at home (unsourced, fitted to the outcome); a turn cost would lower it, so Q86 may need a second look once the turn is built.

**The outfielder's charge and throw.** No league average or spread of the outfield exchange (glove to release) was found. Statcast records it for outfielders ([Sportradar's field list](https://developer.sportradar.com/baseball/page/mlb-statcast-event-tracking-metrics)) but publishes no leaderboard. Known: two outfielders' early-season means, 0.9 and 1.0 s (sources note, second pass); Tango's empirical pickup-to-release plus tag, about 1.2 s ([Statcast Lab, 2020](https://tangotiger.com/index.php/site/comments/statcast-lab-batter-runner-v-outfielder-play-at-2b)); catchers' exchange spread 0.64–0.85 s about a 0.73 s mean ([MLB.com, 2018](https://www.mlb.com/news/statcast-adds-pop-time-exchange-arm-strength-c268064274)), a different job. The sim's straight-in charge is 0.88 s and its mean outfield pickup-to-release 1.12 s, inside those. Player spread: the `Transfer` rating already scales it; its range is unsourced.

**Next (after the swing refit merges; live.rs is held for it):** build the runner's turn at a base he rounds (a curve or a slowdown by the turn law the fielders already use), and fit it to Statcast's home-to-third and first-to-third averages. Then measure first to third (by fielder), triples, first to home on a double and second to home again, and look at Q86.

## 8. As built: rounding a base (2026-12-02)

Built as agent-models §6.2 "rounding a base": a runner rounding a bag is held to √(v_r² + 2·BRAKE·d), v_r = √(7.0 × 3.2) = 4.7 m/s; plans time him by the same law (`run_time_rounding`). Fit: home to third less home to first 7.40 s (Statcast 7.41 s; the Opus review reproduced 7.45 s). Branch `claude/project-thread-3lzhkc` `0fc486e`, against main `c7ec1ee` (sim code unchanged on main since). Owner chose to merge (2026-12-02) though first to third falls.

Seeds 0–599 (`runner_timing`) and 0–299 (`extra_base_rates`), average fielders:

| | Before | After | MLB |
|---|---:|---:|---:|
| First to third, all singles | 532/2052 = 25.9% | 474/2271 = 20.9% | 30.9% |
| — safe at third, outfield singles to LF / CF / RF | 14.9 / 43.5 / 34.0% | 20.9 / 32.0 / 27.2% | 17.5 / 36.5 / 45.7% |
| Put out going first to third | 57 | 50 | |
| Second to home, all singles | 690/1114 = 61.9% | 631/1241 = 50.8% | 61.7% |
| First to home on a double | 366/701 = 52.2% | 334/711 = 47.0% | ~38% |
| Hits 1B / 2B / 3B (300 games) | 2923 / 1357 / 279 | 3127 / 1347 / 125 | 3B about 84 |
| Runs per team-game, seed 0 [1000] | 4.08 [4.13] | 3.81 [3.83] | |

The review's seed set 2000–2299 gives the same picture (review P2-2: first to third 25.8% → 20.6%, second to home 63.2% → 54.8%, triples 270 → 78). The review fixes (plans charge only the rest of a curve the runner is already in) left the standard run unchanged on seed 0 and moved one figure on seed 1000.

Reading: the runner's own times now match Statcast, so the remaining shortfall in first to third and second to home is on the ball's side of the race (the outfielder's charge, exchange and throw, §7.1) or in the runner's read of it. Triples come near MLB. First to home on a double moves toward MLB but stays high. Q86's 0.55 s tag at home was fitted to second to home with no curve; with the curve, second to home is 11 points under MLB, so Q86 needs another look in the next task. Next (owner, 2026-12-02): measure outfield charge and throw. Done: [2026-12-02-of-throw-video.md](2026-12-02-of-throw-video.md).

## 9. The outfielder's arm against Statcast's measure (2026-12-02)

Branch `claude/project-thread-hyqzjl`, from main `89b27e4` (sim code equal to §8's `0fc486e`). Owner, Q88 (2026-12-02): get real measurements of the outfielder's charge and throw.

**What was found published.**
- *Runner.* First to third, MLB average 7.92 s (Statcast 2016, [MLB.com](https://www.mlb.com/cut4/2016-s-fastest-baserunning-feats-in-mlb-c209340878)); the runner's times already match Statcast (§8).
- *Exchange (glove to release).* Statcast records it for outfielders but publishes no table: "There's no public data on exchange time for outfielders" ([North Side Baseball, 2026](https://northsidebaseball.com/chicago-cubs-news/cubs/seiya-suzuki-has-turned-a-quick-release-into-a-real-run-stopping-outfield-arm-r2976/)). One controlled study: 15 top college softball outfielders, a fly caught at a 45 m depth and thrown home, 300 fps video, best of three: catch to release mean 1.03 s, σ 0.12 s, range 0.87–1.23 s; one step fewer at the catch was 0.15 s quicker ([Itaya, Kida and Kodama 2014](https://www3.sonoda-u.ac.jp/tosyo/ronbunsyu/%E5%9C%92%E7%94%B0%E5%AD%A6%E5%9C%92%E5%A5%B3%E5%AD%90%E5%A4%A7%E5%AD%A6%E8%AB%96%E6%96%87%E9%9B%8648/043-052.PDF), Table 2; softball, a guide only). An NPB outfielder known for a quick release, 0.97 s on television ([FMV Sports, 2023](https://fmv-mypage.fmworld.net/fmv-sports/takahashi-early-return/)). Statcast's model of the extra-base race uses 0.75 s pickup to release and 0.5 s for the tag, as an example ([Tango, 2021](https://tangotiger.com/index.php/site/comments/statcast-lab-distance-time-model-to-taking-holding-extra-base)); its 2020 version 1.2 s for both. The sim: 0.88 s on a straight-in charge, 0.25 s tag. Infield for comparison: 14 college and pro infielders, a rolled ball, 0.64 ± 0.07 s ([Kita, Yamamoto and Maeda 2014](https://doi.org/10.5432/ijshs.201316), Table 1).
- *Throw speed.* Statcast's arm strength is a player's mean over his hardest 10% of throws (outfield).

**The error found.** The sim used that leaderboard mean as the mean of every full-effort throw, which then scatters ±3% (`ThrowNoise::SPEED_REL`) and gains speed on a charge. Measured the way Statcast measures (`of_arm_probe`, 150 games, all fielders average, so one position's throws are one grade-50 thrower's):

| Hardest 10% of throws, mph | LF | CF | RF |
|---|---:|---:|---:|
| Statcast leaderboard | 87.4 | 89.6 | 90.7 |
| Sim before | 93.3 | 94.3 | 96.5 |
| Sim after | 88.9 | 89.9 | 91.8 |

**The fix, after the review** ([Opus review](../reviews/2026-12-02-opus-of-arm-review.md) P2-1). The first build divided the leaderboard mean by 1 + 1.755 × 0.03, as if every tracked throw were a full-effort throw; it overcorrected (full-effort throws 3.5–4 mph under the leaderboard). Most of an outfielder's tracked throws are lobs: Julio Rodríguez 2022, 430 throws, "nearly 80% of them are under 80 mph" ([Petriello, MLB.com 2022](https://www.mlb.com/news/ronald-acuna-jr-owns-2022s-strongest-throwing-arm)). So with at most 20% competitive (`OF_COMPETITIVE_SHARE` [E]), Statcast's top 10% is the upper half of the competitive throws, which sits √(2/π) = 0.798 scatter σ above their mean. The grade-50 `ArmStrength` is the leaderboard mean ÷ (1 + 0.798 × 0.03): 85.4 / 87.5 / 88.6 mph. The 3% scatter (`ThrowNoise::SPEED_REL`) is unsourced and sets this directly. Infielders keep the leaderboard mean (their competitive share differs; TASKS).

| Mph, `of_arm_probe` 150 games, LF / CF / RF | Statcast | Before | First build | Built |
|---|---|---|---|---|
| Sim's hardest 10% (58% of its throws are full effort, so not like for like) | 87.4 / 89.6 / 90.7 | 93.3 / 94.3 / 96.5 | 88.9 / 89.9 / 91.8 | 91.2 / 92.2 / 94.4 |
| Sim's hardest 40% (like for like at a 15% competitive share) | | | | 87.8 / 89.2 / 90.8 |
| Mean of full-effort throws | | | | 86.3 / 87.9 / 89.4 |

**Result** (runner_timing 600 games, seeds 0–299 and 1000–1299; `extra_base_rates` 300 games from 0):

| | Before (§8) | Built | MLB |
|---|---:|---:|---:|
| First to third, all singles | 20.9% | 21.5% (485/2260) | 30.9% |
| — safe at third, outfield singles to LF / CF / RF | 20.9 / 32.0 / 27.2% | 19.9 / 32.2 / 28.7% | 17.5 / 36.5 / 45.7% |
| Second to home, all singles | 50.8% | 53.0% (654/1235) | 61.7% |
| First to home on a double | 47.0% | 46.8% (337/720) | ~38% |
| Triples (300 games) | 125 | 135 | about 84 |
| Runs per team-game, seed 0 [1000] | 3.81 [3.83] | 3.90 [3.87] | |

The fix is right but small: about 0.05 s of a 75 m throw. Right field stays 17 points under MLB. **Open:** where the rest of right field's race is; the video-timing thread (2026-12-02) points at ground balls that slow too little.
