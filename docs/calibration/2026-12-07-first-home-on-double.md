# First to home on a double, part 2: the held runner goes when he reads the drop (2026-12-07)

Branch `claude/project-thread-gnvdcd`, from main `782a888`. Task (owner, 2026-12-07): "runner from first on a double scores 53%; MLB 38%". Part 1 is the [2026-12-03 note](2026-12-03-first-home-on-double.md); its MLB counts (Retrosheet 2024) are used here.

## 1. Main now (`782a888`)

`double_mix`, 600 games (game seeds 0–299 and 1000–1299), runner on first, scorer's double:

| | 0 out | 1 out | 2 out | All |
|---|---:|---:|---:|---:|
| Chances | 83 | 141 | 229 | 453 |
| Sim scored | 16.9% | 20.6% | 55.0% | 37.3% |
| MLB 2024 scored | 28.6% | 32.0% | 52.3% | 39.1% |
| Doubles per single, runner on first | 0.12 | 0.13 | 0.21 | |
| Doubles per single, bases empty | 0.28 | 0.26 | 0.29 | (MLB 0.26–0.30 either way) |

- **The overall rate is no longer high** (37% against 39%). The 53% the task names was the 2026-12-01 figure; the turn at first, the rounding and the fielding work since brought it down.
- **With none or one out the runner scores 11–12 points less than MLB's**, and with a runner on first the sim makes half the doubles it makes with the bases empty (MLB: the same either way). Two out is close (55% against 52%).
- On balls first fielded 95 m or more from home, 0–1 out: with the bases empty 83% are doubles; with a runner on first 60%. On the 40% that stay singles the runner from first stops at second on 79 of 114: the batter cannot pass him.

## 2. Cause: a runner holding partway did not go when he read the drop

Traced: game seed 80 play 81 (1 out, runner on first; a 96 mph liner at 18° into left-center, down 2.9 s after contact). The runner's looks (catch score): 0.80 at 0.25 s after contact (he holds partway), 0.29 at 0.75 s, **0.05 at 1.25 s, 0.002 at 1.75 s**. He stood 11 m off first, still, until the ball came down at 2.9 s, then started from rest; he reached second at 5.9 s and held there; the batter stayed at first.

The rule (agent-models §6.3, before this change): "A relook never sends him on again from a hold: that ends ... when the ball comes down or is caught." The same runner at his **first** look goes at once when he reads a score of 0.2 or less, and a runner going on keeps looking and is pulled back by a catch he reads later. So the hold was the only state in which reading the drop did nothing.

*Would a real player do this?* No. Coaching tells the runner on first to "assume it will drop for a base hit and anticipate" ([Base Running Fundamentals and Coaching Tips](https://cdn4.sportngin.com/attachments/document/28c5-2360751/Base_running_Fundamentals_and_Coaching_Tips.pdf), runner on first, fly balls). A runner who sees that no fielder can get to a liner in the gap runs; he does not wait for the bounce.

**Why it was left that way.** Part 1 (§4) tried this rule on 2026-12-03 and dropped it: on a liner the left fielder catches, 5 of 20 runners were doubled off, because one look's catch read was too noisy (0.43 then 0.01 on a ball that was caught). Since then the believed launch (2026-12-04) rebuilt how a liner's launch is read from a look, and the outfielders' start and catch height changed; which of these made the difference is not traced. Rerun now, that test (`a_runner_is_not_doubled_off_on_liners_the_left_fielder_reaches`) passes with the new rule: no runner doubled off in its 48 runs, at least 16 catches in each half.

## 3. The change

`fly_relook`, holding branch: when a relook reads the catch at the advance cut-off or less (1 − `RUNNER_CATCH_CONFIDENCE` = 0.2), the hold ends and he decides as at contact (`runner_decide_with_contact`, from where he is, with that look's projection for the pickup race). Going on, he keeps looking as a runner going on. If the decision keeps him at his base he goes back to it tagging and keeps looking, as at his first look. No new parameter. Spec: agent-models §6.3, "He keeps watching while it is up".

Test `a_runner_holding_partway_runs_once_he_reads_the_liner_dropping`: a 98 mph liner at 17° into the left-center gap, 1 out, 24 draws. On every draw on which he held partway (at least 12 of 24 are required; on main all 24 held) he is running at more than 6 m/s toward second when it lands. On main he is at 0–3 m/s on all 24 (the test fails there).

## 4. Results

Main `782a888` → branch `05475b0`, same seeds. `double_mix` (600 games) and `runner_rates` (300 games, seed 0; seed 1000 set on the branch only):

| Measure | Main | Branch | MLB 2024 |
|---|---:|---:|---:|
| First to home on a double, 0 / 1 / 2 out | 16.9 / 20.6 / 55.0% | 22.7 / 25.4 / 55.3% | 28.6 / 32.0 / 52.3% |
| … all | 37.3% (n 453) | 37.7% (n 547) | 39.1% |
| … put out, 0 / 1 / 2 out | 6.0 / 0.7 / 0.9% | 2.5 / 4.1 / 0.9% | 1.5 / 2.4 / 3.5% |
| Doubles per single, runner on first, 0 / 1 / 2 out | 0.12 / 0.13 / 0.21 | 0.18 / 0.18 / 0.21 | 0.26 / 0.28 / 0.30 |
| … of balls fielded 95 m+, 0–1 out, share doubles | 60% | 77% | (bases empty 83%) |
| First to third on a single (seed 0) | 19.1% | 20.8% | 31.7% |
| Second to home on a single (seed 0) | 52.9% | 56.0% | 61.7% |
| Outs after a catch, per team-game (seed 0) | 0.033 | 0.040 | |
| Outs on the bases, all, per team-game (seed 0) | 0.263 | 0.270 | 0.268 |

Seed set 1000 on the branch (`runner_rates`): first to home on a double 23 / 28 / 56% by outs, all 38.7%; first to third 20.3%; second to home 55.9%.

The standard run (300 games each, seed 0 [1000]): runs 3.80 → 4.02 [3.70 → 3.84]; K% 19.2 → 19.2 [19.2 → 19.1]; BB% 11.9 → 11.9 [12.1 → 12.1]; HR/PA 2.31 → 2.38% [2.18 → 2.21%]; reached on BIP 32.4 → 32.4% [31.7 → 31.9%]; GB hit .286 → .284 [.287 → .287]; **LD hit .638 → .651 [.618 → .631]; LD FC .020 → .007 [.018 → .004]**; FB hit .082 → .085 [.078 → .082]; PU .003 → .004 [.004 → .003]; PA/team-game 39.2 → 38.9 [38.6 → 39.1]; rules warnings none.

**Reading.** The change is right in kind: the held runner now runs when he sees the hit, and it gives back about half of the 0–1 out gap. The line-drive fielder's choices fall by two thirds: on a liner that dropped, a runner still standing in his hold was likely forced at second by the outfielder's throw (not traced play by play). Doubles with a runner on first rise, and first to third and second to home on singles rise too (the same hold on liners that fall for singles). Runs rise 0.14–0.22, toward MLB's ~4.4. Runners doubled off after a catch rise by about 4 in 600 team-games: the price of going on a read that is sometimes wrong, as real runners sometimes are.

## 5. Open

- **0–1 out still 23–28% against 29–32%**, and doubles per single with a runner on first 0.18 against 0.27 with the bases empty. Not traced yet. Candidates: the first look's hold on hard liners starts only 5–11 m off first; looks every 0.5 s (`RUNNER_FLY_LOOK_S`, unsourced); the race at third (part 1 §6: two-out 55% is close, so the throw side is probably not the cause).
- **Outs at 1 out 4.1% against 2.4%** (n 193, 8 outs). Three of those traced (seed 196 play 103, 9 play 110, 35 play 144) are a runner who stopped at third and then went home on an outfield throw that bounced in the infield, and was tagged at home. That decision (going on a loose throw) is not this change's; worth a look if it repeats.
