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
