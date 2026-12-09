# Runner from first on a double: he decides at the bag, not before it (2026-12-09)

Thread "Fix runner from first scoring on doubles", branch `claude/project-thread-c5rcl8`, from main
`804ea45` (wall balls merged). On main the runner from first scores on a double 18.9% of the time
(MLB 2024 39.1%). Ruled out before: the outfielder's corner gather, the curved base path, wall caroms.

## 1. Cause: he slows to a jog at each bag to decide there

Probe `examples/r1_double_trace` (the runner's own ticks; doubles with only a runner on first,
600 games, average fielders), main `804ea45`:

- His goal becomes third only when he stands on second (221 of 221 with 0–1 out, 127 of 127 with
  two out), and home only when he stands on third.
- He crosses second at 4.7–4.8 m/s on every play, and third at 4.8 m/s when he goes on: the tight
  turn (agent-models §6.2), which a runner rounding his goal "to decide there" may not exceed. He
  never takes a bag at the path's 7.25 m/s.
- Two out, going at contact: at second 3.5 s, third 7.5 s, home 11.2 s after contact. Second to
  third takes 4.0 s and third to home 3.8 s for 27.4 m each.
- Scored: 0–1 out 8.1% (221), two out 30.7% (127). MLB 2024 (Retrosheet, all base states with a
  runner on first): 28.6 / 32.0 / 52.3% by outs.
- By where the double was fielded, two out, 95–105 m: sim 4% scored, MLB 44%; 105–115 m: 41% vs
  62%; 115 m+: 60% vs 76% (MLB from the 2026-12-07 held-runner note §4). On 2026-12-07 the sim
  matched MLB at equal depth; the base path (2026-12-08) made him about 0.5 s slower home.

**Source for his time.** Statcast timed Byron Buxton first to home on a single at 9.47 s, sprint
speed 30.6 ft/s on the play, secondary lead 12.8 ft, two out, going on contact
([MLB.com, 2017](https://www.mlb.com/news/twins-byron-buxton-shows-elite-sprint-speed-c241158208)).
At the 27 ft/s league average (same article) that is about 10.7 s. Seven MLB clips of runners from
first scoring on doubles (double-race note §1): median about 10.7 s. The sim's two-out runner: 11.2 s.

A real runner decides before the bag, so that he can round it at speed (coaching guides: arc about
10 ft before the bag, pick up the coach approaching it; secondary sources only).

## 2. The change

- **The look before the bag** (agent-models §6.2). Coming round second or third to decide there
  (ball beyond the infield, no throw to that bag), he makes his ordinary decision where the tight
  turn's cap would start to slow him (braking from his speed to 4.73 m/s, two ticks to spare). Going
  on, he rounds at the path's speed; told no, he comes on to the bag and looks again there.
- **Timed on the path** (`runner_decide`): at that look his time to the next base is
  `run_time_rounding` over the path he will run, not the straight line.
- **Who gets there** (agent-models §6.3, `believed_field_intercept`): a fielder he sees running keeps
  his speed toward the spot (as in his catch read); a ball that stops out of reach is fielded when the
  first fielder gets to it there (was: a flat second after it stopped).

Tried and dropped:

- A look before first too: the batter-runner went for second more and was tagged out there twice as
  often (40 → 94 in 300 games). The batter keeps his turn at first.
- The look with the old loose-ball read: runners from first were thrown out at third on 3.9% of
  singles (MLB 1.1%). Those were looks made before the outfielder had the ball: the read had every
  fielder start from rest, so a ball rolling 3 m past a charging outfielder was read as going to the
  wall, and the ball was believed at third 4–5 s after it came.
- The fielder's stretch in that read (reach 1.4 m): a runner on third then left his bag 0.02 s before
  a stretched catch (test `a_runner_on_third_keeps_his_tag_up_on_a_deep_fly`, seed 6), because his
  catch read counts the arm's reach only. Kept to one reach for both reads.

## 3. Results

300 games each, game seeds 0–299 (`extra_base_rates`, which now counts the runner put out too):

| | main `804ea45` | look before bag + path timing | final | MLB 2024 |
|---|---:|---:|---:|---:|
| First to third on a single, taken / put out | 22.1 / 1.1% | 31.3 / 3.9% | 27.7 / 2.6% | 30.9 / 1.1% |
| Second to home on a single | 52.6 / 2.9% | 59.2 / 2.1% | 59.1 / 1.3% | 61.5 / 1.8% |
| First to home on a double | 17.6 / 4.4% | 28.0 / 4.1% | 27.5 / 2.4% | 39.1 / 2.6% |
| Doubles (singles) | 902 (3035) | 887 (2999) | 824 (3077) | 2B per 1B about 0.31 |
| Tagged out on hits: batter / other runners | 40 / 29 | 51 / 57 | 34 / 43 | 37 / 30 at MLB's rate |

MLB: Retrosheet 2024 (Chadwick mirror; `analysis/retrosheet/first_to_third.py` with counts of
runners put out added): runners other than the batter put out on hits 0.050 a team-game, the batter
0.061. Final build, 600 games (seeds 0–599; main from the wall-balls ledger row): first to third
22.1 → 26.1% (put out 2.4%); second to home 55.8 → 61.2% (1.4%); first to home on a double
18.9 → 28.2% (2.3%); doubles 1701 → 1590, triples 52 → 42; tagged out on hits a team-game: batter
0.053, other runners 0.065 (MLB 0.061 and 0.050).

Doubles with only a runner on first, 600 games (`r1_double_trace`), scored by outs 0 / 1 / 2:
main 8.1% (0–1 out) / 30.7%; final 17.3 / 16.7 / 46.7%.

Times from contact (300 games, `base_times`, medians, main → final): runner from first home on a
double 11.38 → 11.00 s (MLB about 10.7 s, §1); first to third on a single 7.45 → 7.25 s (Statcast
2016 mean 7.92 s, the sim's mean 7.46 s); batter to third on a triple 12.20 → 12.17 s (Statcast
2016 12.01 s).

Standard run, seed 0 [1000]: runs 3.39 → 3.41 [3.43 → 3.54]; the rest within noise (ledger row).

Tests (656): three changed. `a_runner_on_third_keeps_his_tag_up_on_a_deep_fly` failed with the
stretch in the loose-ball read (§2) and passes without it. `umpire_calls`: the batter cut back in
to first from his turn is drawn up to 2.2 m from the bag while his margin counts the way along
the line; the allowance now includes the path's width. `throw_choices`: seed 3 play 63 no longer
has the runner from first going past second (he stops there, §2), so it is left out of the test it
was the premise of.

## 4. Open

- With 0–1 out the runner from first scores 17% (MLB 29–32%). He holds partway on a ball in the air
  and goes late (held-runner note §6): the next lead.
- Doubles fall about 9% with the read: the batter-runner's read of who gets to the ball was hopeful.
  The sim's outfielders reach balls in front of them about 0.45 s before MLB's (Q88, OF throw video
  note); the read now shows that.
- First to third is put out 2.6% (MLB 1.1%): looks made before the outfielder has the ball. The
  runner's read of a loose ball has no spread of its own beyond the race's 0.20 s.

## 5. After the review (Opus, [review file](../reviews/2026-12-09-opus-decide-before-bag-review.md); `0a4d244`)

- **P1-1 fixed.** Most runners who went on after the look were off the path (the ball went deep
  after the swing start) and took the bag as a square corner at 7.25 m/s. Off the path he now turns
  tight at the bag (`tight_cap`, 4.73 m/s), in his legs and in `run_time_rounding`; his decision at
  the look is timed by `run_time_rounding` whether he is on the path or not, and his look again
  between bases (`runner_relook`) is timed on the path too (P3-7).
- **P2-1 fixed.** The pickup read now takes the first point a fielder plausibly gets to, by the
  catch read's own doubts and plausibility (glove 0.30 m, speed spread 0.45 m/s, 80%), so a ball
  about 1 m off in his look no longer rolls past the outfielder in his read.
- P3-1 (umpire allowance only when drawn off the line), P3-3 (no look while the next base is not
  clear), P3-4 (the look resets at rest on a bag), P3-6 (the over-the-wall check once) fixed.
  P3-2 (a replacement play for the `throw_choices` fixture) and P3-5 (two draws at one bag)
  deferred to TASKS.

600 games after the fixes (seeds 0–599; main → final): first to third 22.1 → 23.4%, put out
1.5% (MLB 30.9, 1.1); second to home 55.8 → 58.4%, put out 1.7% (61.5, 1.8); runner from first
home on a double 18.9 → 28.1%, put out 2.1% (39.1, 2.6); doubles 1701 → 1537, triples 52 → 32;
tagged out on hits a team-game: batter 0.057, other runners 0.049 (MLB 0.061, 0.050). Doubles with
only a runner on first, by outs 0 / 1 / 2: 15 / 16 / 46% (MLB 29 / 32 / 52). Times (medians):
runner from first home on a double 11.10 s, first to third 7.42 s, home to third 12.17 s.
Standard run: runs 3.39 → 3.36 [3.43 → 3.46]. 656 tests pass.

Doubles fall about 10% in all. The review measured the new read against the true pickup for the
batter coming to first: median +0.02 s (old read +0.42 s, hopeful). The rest of the doubles gap
(2B per 1B 0.25, MLB 0.31) is not this read; the lead is the outfielders' early pickup (Q88).
