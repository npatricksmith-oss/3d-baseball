# Why MLB runners take riskier steals than the sim's (2026-12-13)

Branch `claude/project-thread-7c6jbi`, from main `a5063f2`. Follows the [steal tag note](2026-12-13-steal-tag.md) §4 and §6. No game change in this note.

## 1. Result first

- **Cause found, with sources: in MLB the steal is a two-sided game.** The defense answers a runner who is a threat (quick deliveries, holds, pickoff throws, pitchouts), and the runner answers by mixing when he goes. That pushes a runner's success down to near the break-even and keeps his attempts rare. **The sim's defense never answers a runner**: every pitch has the same delivery, so a runner who goes is almost sure, and a fast runner goes on most chances where the run table allows it.
- **The MLB data show this pattern.** Statcast 2023–25: in every sprint-speed group, runners who steal rarely are safe 74–78% of the time, near the break-even (about 70–72%); runners who steal often are safe 82–84% (§3). Turocy (2014) found the same rule in 37 seasons of Retrosheet data, as a game-theory model predicts (§2).
- **Speed alone does not set how often a runner goes.** In MLB, runners of the same speed attempt on 0.6% to 7% of chances (§3). That spread is steal skill (jump, reads of the pitcher) and the defense's answer to it, not speed. In the sim every runner has average steal skill and every pitcher the same delivery.
- **A change on the runner's side alone does not fix it.** With less caution the runner would be thrown out more, but would go even more often (§4).
- The fix is to give the pitcher his answer: mix a quicker delivery (and later pickoff throws) with his normal one, at a cost against the batter, and let runner and pitcher each choose by the run table. One value is not yet sourced: what the quicker delivery costs the pitcher against the batter (§5).

## 2. Sources

**Turocy (2014)**, "An inspection game model of the stolen base in baseball: a theory of theft", University of East Anglia working paper ([PDF](https://tturocy.github.io/papers/theft-20140822.pdf); RePEc [uea/aepppr/2012_32](https://ideas.repec.org/p/uea/aepppr/2012_32.html)). The steal is a zero-sum game: the offense steals or not; the defense attends to the runner (lowers the success chance from β to ρ) or to the batter. Attending to the runner costs the defense against the batter. In the mixed equilibrium a runner's success π and attempt rate p follow a straight line, π = BE + (β − BE)·p, with BE the break-even. Retrosheet 1974–2011 (first inning, tied, none out, runner on first alone, 625 player-seasons): intercept 0.61 / 0.65 (just under the computed break-even of the era), β ≈ 0.9. Batters hit better with a runner on first (wOBA +0.012) and better still when the runner is a steal threat (+0.035 × attempt rate): the defense's attention to the runner has a real cost against the batter.

**Melville, Greathouse, Mott, Archibald & Grimsman**, "The Pitcher's Dilemma: A Game-Theoretical Model of Pickoffs and Stolen Bases", MIT Sloan Sports Analytics Conference ([page](https://www.sloansportsconference.com/research-papers/the-pitchers-dilemma-a-game-theoretical-model-of-pickoffs-and-stolen-bases)). An extensive-form game of lead, steal, pickoff and pitchout under the 2023 rules, solved for equilibria with models fitted to MLB steal attempts 2016–25. Results: the runner should mix his attempts; he should not steal at 3-0 and should prefer pitchers' counts (0-2, 1-2) to hitters' counts; pitchouts against steals are almost never worth a ball.

**Thorburn (2012)**, Baseball Prospectus, "The slide step" ([link](https://www.baseballprospectus.com/?p=17445)): a slide step saves 0.1–0.2 s against a normal stretch delivery (foot strike at 0.95–1.05 s for an average MLB pitcher). No figure for its cost in speed or command.

**Tokai University study (2014)** ([PDF](https://www.u-tokai.ac.jp/uploads/2024/02/P045-051.pdf), as reported in search results; not read in full): university pitchers, pitch speed 137.2 km/h windup, 137.8 set, 137.3 slide step; motion time 1.5, 1.2, 0.8 s. No speed loss found from the slide step in that sample.

## 3. MLB check: success against attempt rate, Statcast 2023–25

Statcast Basestealing Run Value leaderboard, target 2B (opportunity = a pitch with a runner on first alone), 2023, 2024, 2025 seasons, runners with at least 100 opportunities. Same pages as `analysis/statcast/steal_by_speed.py`; grouping in `analysis/statcast/steal_choice_by_rate.py`.

| Sprint speed (ft/s) | Runner's attempt rate | Opportunities | Attempts / opp | Safe | Pickoffs / opp |
|---|---|---:|---:|---:|---:|
| under 27.5 | under 2% | 174,394 | 0.60% | 74.5% | 0.04% |
| under 27.5 | 2–5% | 23,717 | 2.93% | 80.3% | 0.08% |
| under 27.5 | 5% or more | 1,106 | 6.60% | 83.6% | 0.09% |
| 27.5–28.5 | under 2% | 52,681 | 1.05% | 73.9% | 0.05% |
| 27.5–28.5 | 2–5% | 39,484 | 3.30% | 79.7% | 0.15% |
| 27.5–28.5 | 5% or more | 13,113 | 6.49% | 82.4% | 0.24% |
| 28.5 or more | under 2% | 11,500 | 1.31% | 78.1% | 0.07% |
| 28.5 or more | 2–5% | 40,236 | 3.39% | 80.1% | 0.12% |
| 28.5 or more | 5% or more | 20,680 | 7.10% | 83.7% | 0.24% |

All runners by attempt rate: under 1% → 70.2% safe; 1–3% → 78.4%; 3–6% → 80.8%; 6–10% → 83.8%; 10% or more → 82.3%.

What this says:
- A runner who goes rarely is safe at about the break-even. In the sim the rare goers are the surest (97–99%).
- At one speed, success rises with how often the runner goes: the runners who go often are the better stealers, and the defense attends to them more (pickoff throws that get an out are 3–6 times more common against them).
- Pickoffs are rare: 304 in 376,911 opportunities (4% of the number of attempts).
- Lead on attempts: 11.2–12.0 ft against 9.7–11.4 ft on all pitches.

## 4. Why a runner-only change does not fix it

The sim's runner goes when his chance, one spread of doubt taken off, beats the break-even (pinned model). MLB's rare goers show no such margin on steals. But with no caution the sim's runner goes on every pitch where his believed chance passes the break-even: the fast runners already go on 7.5–28% of chances (MLB 3.4–5.1%) and would go more. The real limit on attempts is the defense's answer, which the sim does not have. Tuning the runner's caution to match one number would hide this.

## 5. Proposed build (not done)

1. The pitcher mixes a quick delivery (slide step, 0.1–0.2 s sooner to the plate, Thorburn 2012) with his normal one when a runner is on first with second open. The runner cannot know which comes before he decides.
2. Runner (steal or not) and pitcher (quick or normal) each choose by the run table, both mixing, solved per base-out-count state (Turocy's equations; the sim's own race gives β and ρ).
3. The quick delivery's cost against the batter must be measured first: Statcast pitch speed and location with a runner on first against bases empty, same pitchers (the Tokai study found no speed loss in university pitchers; Turocy's batter gain is a whole-defense figure).
4. Later: pickoff throws (Melville et al.'s pickoff-by-lead model), steals by count.

Check after the build: success against attempt rate (§3) and the by-speed table (steal tag note §4), with the note that MLB's spread inside a speed group is steal skill, which the baseline does not have.

## 6. Measured: what attention to the runner costs the pitcher (Statcast 2024)

Statcast pitch data, 2024 regular season, fastballs (FF, SI), 261,125 pitches with bases empty or a runner on first alone; runner's sprint speed from the 2024 sprint-speed leaderboard. Each pitch is compared with its own pitcher's mean for that pitch type. Script `analysis/statcast/quick_delivery_cost.py`.

| Runner on first (sprint, ft/s) | Pitches | Release speed | Called balls | Batter's run value / pitch |
|---|---:|---:|---:|---:|
| bases empty | 191,565 | +0.01 mph | −0.0 pt | −0.0017 ± 0.0005 |
| under 26.5 | 15,225 | +0.02 mph | −1.1 pt | −0.0031 ± 0.0018 |
| 26.5–27.5 | 17,222 | +0.01 mph | −0.5 pt | −0.0000 ± 0.0017 |
| 27.5–28.5 | 16,796 | −0.12 mph | +0.6 pt | +0.0021 ± 0.0018 |
| 28.5–29.5 | 9,138 | −0.08 mph | +1.2 pt | +0.0015 ± 0.0023 |
| 29.5 and over | 3,673 | −0.10 mph | +2.4 pt | +0.0044 ± 0.0036 |

(Run value excludes steals and pickoffs. Bases empty and runner on first have different run tables, so compare the runner rows with each other.)

- With the same pitchers, the faster the runner on first, the more balls the pitcher throws: 3.5 points more against the fastest runners than the slowest. Fastball speed falls by only about 0.1 mph. The batter gains about 0.004–0.007 runs per pitch against the fastest runners' pitchers, compared with the slowest (noisy, about 2 spreads).
- This is the cost of the defense's attention to a steal threat, in the same direction as Turocy's batter gain (§2). It is a whole-defense figure (quick deliveries, pitchouts, holds, and a held first baseman), and it may include some effect of who bats behind a fast runner (top of the order).
- The quick delivery itself costs almost no speed (agrees with the Tokai study). Its cost is in control: more balls.

## 7. Build trial: the steal game with a quick delivery (branch only, NOT merged)

Built on branch `claude/project-thread-7c6jbi` (owner chose "Build pitcher's answer", 2026-12-14):
- `running::steal_mix`: a 2×2 game per pitch, runner (go / stay) against pitcher (normal / quick), solved for its equilibrium from the run table (Turocy's model). `StealParams::mix` gives the runner's chances against each delivery from his believed margin; steal caution 0 (§3).
- `live::quick_delivery`: the pitcher draws a quick delivery at the game's share; `steal_starts` moves his first move 0.15 s closer to the release (Thorburn 2012); `game.rs` widens his release-angle spread by `QUICK_COMMAND_MULT`.
- `examples/quick_cost`: forced quick on every runner-on-first pitch. Spread ×1.5: called balls 40.2% → 51.2%; ×1.25: 40.6% → 46.2% (+5.6 points). The runs a game are too noisy to give the cost (paired seeds drift apart). MLB 2024 (same Statcast fastballs as §6, runner on first alone): a ball is worth 0.079 runs more than the pitch's other outcomes, so +5.6 points of balls is about 0.0044 runs a pitch. MLB's whole batter gain against the fastest runners (§6) suggests about 0.008–0.012.
- `examples/steal_decisions` (100 games a speed):

| Runner (ft/s) | Cost (runs/pitch) | Attempts / opp | Safe | Quick deliveries | MLB attempts / safe |
|---:|---:|---:|---:|---:|---:|
| 30.0 | 0.0044 | 53.3% | 91.2% | 63% | ~5–7% / 84% |
| 28.5 | 0.0044 | 17.4% | 78.6% | 57% | 3.4% / 80.3% |
| 30.0 | 0.010 | 53.8% | 91.1% | 63% | |
| 28.5 | 0.010 | 18.6% | 78.7% | 57% | |

What this says:
- **The success rate comes out right** (78.7% at 28.5 ft/s, MLB 80.3%): the pitcher's answer holds the runner near the break-even, as Turocy's model says.
- **The attempts are 5–10 times MLB's.** A 0.15 s quick delivery is not enough answer to a fast runner: against it he is still above the break-even, so he goes on most pitches (at 0 out, 71% of pitches at 30 ft/s) and the pitcher is quick on most. The cost of the quick delivery does not change this (0.0044 and 0.010 give the same), because the game has no mixed answer when going beats staying against both deliveries.
- So MLB's defense limits a fast runner with more than the slide step. Candidates, each with a source to find or a part to build: the pickoff threat on his lead (Melville et al. use a pickoff-by-lead model from MLB data; MLB pickoffs are 4% of attempts, §3), the time to the plate of a normal delivery (the sim's 1.10 s from first move to release was fitted to MLB attempts, which already include quick deliveries, so the normal delivery may be slower and the quick one quicker than modelled), and the fast runner's own run values (a fast runner on first already scores more often on hits, so second base is worth less to him than the league table says).
- No tuning was done to hit MLB's attempt rate.
