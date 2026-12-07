# Two-out force at second: the infielder's choice (2026-12-07)

Thread "Fix too few two-out forces at second"; branch `claude/project-thread-2mtnkd` from main `782a888`. Owner question Q119: the owner chose option A (build the rule fitted to MLB), 2026-12-07. Opus review: [2026-12-07-opus-two-out-force-review.md](../reviews/2026-12-07-opus-two-out-force-review.md).

## 1. Result

With two out and a runner on first, sim infielders took the force at second on about 1–9% of the ground balls they fielded. MLB fielders took it on about 24% (shortstops 57%). The cause is the fielder's choice, not the race. At the moment he can first let the ball go, both outs are sure on most plays, and the near-tie went to the out with more time in hand. That is nearly always the batter at first.

Built: with the batter's out at first sure, the fielder takes the force at second only when it is clearly the easier out. He must have 0.5 s in hand there, and the ball must get there 0.3 s sooner, carried or thrown. Both numbers are fitted to Statcast 2024. His choice is made once, and it holds while he gets set.

Share to second after the review fixes, runner on first only, 2,000 games (eight sets of 250; MLB 2024 in brackets): pitcher 0% (2), first baseman 6% (1), second baseman 30% (15), third baseman 29% (36), shortstop 60% (57). The 250-game sets spread by about ±6 points (third baseman 20–35%, second baseman 22–36%, shortstop 52–65%). The second baseman's excess comes from where the sim's grounders go (§4). Standard run: §5.

## 2. MLB data

Statcast search, 2024 regular season, ground balls with two out (`hfBBT=ground_ball|&hfOuts=2|`, about one month a call, six calls: 2024-03-20 to 04-30, then May to September by month). Kept: a runner on first only, fielded by P, 1B, 2B, 3B or SS, ended as an out at first or at second by the play's description. The fielded spot is `hc_x`, `hc_y` (converted to metres from home). Exit speed is `launch_speed`. Script: `analysis/statcast/two_out_choice_mlb.py`.

| Fielder | To first | Force at second | Share to second |
|---|---|---|---|
| Pitcher | 234 | 4 | 1.7% |
| First baseman | 373 | 4 | 1.1% |
| Second baseman | 710 | 128 | 15.3% |
| Third baseman | 425 | 240 | 36.1% |
| Shortstop | 350 | 460 | 56.8% |

The reviewer got the same counts. (The first version of this table did not take out plays with runners on second or third as well. Its shares were the same except the third baseman's, 32%.) With two out, MLB force tries at second almost never fail except by an error, so MLB fielders also choose between two sure outs.

By spot and speed: second basemen take second 45–68% of the time up the middle (0–10° from the line to centre field) and 0–6% toward first (25° and more). Shortstops and third basemen take it more often on harder-hit balls (shortstop 23% under 60 mph, 61–83% over 90; third baseman 12% to 47%).

Other base states (same data, first out of the play, to first / second / third / home): bases loaded, pitcher 87 / 0 / 0 / 13% (n 31), third baseman 53 / 32 / 15 / 0% (n 88); first and second, third baseman 52 / 21 / 27% (n 262), shortstop 46 / 54% (n 268); first and third, third baseman 65 / 35% (n 100).

## 3. Cause in the sim

`examples/two_out_choice_dump.rs` writes one line per two-out play with a runner on first. Each line has the base state, the fielder's spot, the ball's exit speed, his options for both outs, and the base he threw or carried to. The options (believed ball time, runner time, distance) are taken as he weighs them at the first tick he could let the ball go (a "decide" record in the choice trace, diagnostic only). On main, at that moment both outs are sure (margin at least `SAFE_MARGIN_S` = 0.25 s) on 297 of 349 shortstop plays, 266 of 419 third-baseman plays and 229 of 313 second-baseman plays (1,000 games, throws only). The value p²·w saturates for both outs. The tie went to the larger margin, which is first (the batter is the farther runner from his base).

## 4. The rule and its fit

Offline rules on the decide-moment tables (`analysis/statcast/two_out_choice_rules.py`, 1,000 games):

- "The out whose ball gets there sooner": shortstop 85%, second baseman 54%, third baseman 58%, pitcher 29%, first baseman 45% to second. Too high everywhere.
- "The shorter throw": shortstop 86%, second baseman 68%, third baseman 63%.
- "First unless second is clearly easier": second only with at least S in hand there and the ball there at least X sooner. Best fit S = 0.5 s with X = 0.3–0.55 s. With X = 0.3: shortstop 51%, third baseman 29%, second baseman 15–24%, pitcher 0%, first baseman 2–9%. With the set-up (no hurry) times instead, no X and S fit (second baseman about 40%, third baseman about 11%). So the numbers also carry the sim's set-up model. A change to the infielders' start or exchange times moves every margin, and then the fit must be done again.

The form is the coaching rule for a second baseman who fields a sharply hit grounder with a runner on first and two out: "It's your choice of 1st or 2nd whichever you determine is the easiest throw. Most coaches will have you go to first since it is a more routine throw." (S. Gelfius, *Situation Baseball: Basics of knowing what to do with the ball*, AuthorHouse 2012, situation "2nd – 3"; quoted in the book's preview on its [AbeBooks listing](https://www.abebooks.com/9781477285091/SITUATION-BASEBALL-Basics-knowing-what-1477285091/plp), read 2026-12-07). The source supports the form: first by default, the force only when it is easier. It gives no numbers. The two numbers come only from this fit.

**The choice is made once.** Built with the rule alone, the fielder weighed his options again every tick while he got set. The margins change as he waits (the runner from first nears second), so third basemen who chose second switched to first (32% → 11% in games). A real fielder decides as he fields the ball. So his choice is made at the first tick he could let the ball go, or as he sets off carrying it, and he keeps it (`two_out_pick`) while it is still a play. The first build set it only in a one-tick window, which 12% of throws missed (review P2-1). It is now a latch (`two_out_decided`), cleared at each catch.

**Carries and scope (review P2-2, P2-3).** The first build let a sure carry (0.25 s in hand) beat any throw to first, and it applied the rule to forces at third and home too. Near the bag, second basemen then took second 75–94% of the time (MLB 45–68%). With the bases loaded, pitchers threw home on 48% of comebackers (MLB 13%), and third basemen stepped on third on 45% (MLB 15%). Now a carry takes the same test as a throw, and the rule covers only the force at second, the measured case. Other outs keep the value rule.

**Checks not fitted** (2,000 games, after the review fixes): by where the fielder takes the ball, sim against MLB, share to second:

| Fielder, angle from the line to centre field | Sim | MLB |
|---|---|---|
| Third baseman −45° / −40° / −35° / −30° / −25° | 12 / 46 / 49 / 41 / 24% | 28 / 44 / 46 / 30 / 24% |
| Shortstop −25° / −20° / −15° / −10° | 72 / 64 / 65 / 54% | 52 / 63 / 66 / 56% |
| Second baseman 0° / 5° / 10° / 15° / 20° / 25° | 82 / 57 / 33 / 12 / 0 / 0% | 45 / 68 / 47 / 31 / 14 / 6% |

Weighted to MLB's spread of spots: third baseman 36% (MLB 36), shortstop 59% (57), second baseman 12% (15). The second baseman's weighted figure covers only 68% of MLB's balls (MLB's beyond 25° have no sim counterpart). It also nets two errors that cancel: too many to second at 0°, too few at 10–25°. The sim's curve by spot is a step; MLB's is a slope. The sim's second basemen take most of their two-out grounders within 10° of the middle, MLB's beyond 20°. That is the batting gap already recorded (pull-side grounders 32% against MLB's 52%; pitcher ground-ball note §7), not this change.

Other base states, 2,000 games (to first / second / third / home; MLB in §2): bases loaded, pitcher 99 / 0 / 0 / 1% (MLB 13% home; main 0%), third baseman 56 / 15 / 27 / 2% (MLB 53 / 32 / 15); first and second, third baseman 51 / 18 / 29% (52 / 21 / 27), shortstop 38 / 53% (46 / 54); first and third, third baseman 81 / 19% (65 / 35).

## 5. Games

Standard run (300 games, seeds 0 [1000]), `782a888` → first build `9062d48`: runs 3.80 → 3.79 [3.70 → 3.69]; K% 19.2 → 19.2; BB% 11.9 → 11.9 [12.1 → 12.1]; GB hit .286 → .286 [.287 → .287]. Reached on ball in play 32.4 → 34.1% [31.7 → 33.4%]: a force at second puts the batter on first, and this line counts that as reaching. Runs do not move: with two out, either out ends the inning. After the review fixes: see the ledger row. Of 355 tries at second (reviewer, first build, 750 games), 5 lost the out (1.4%).

## 6. Open

- Second basemen near the bag take second 82% (MLB 45%), and at 10–20° too seldom; the curve by spot is a step.
- With the bases loaded the pitcher never throws home (MLB 13%), and the third baseman steps on third 27% (MLB 15%). Not measured or fitted here.
- With a runner on first only, 5–6% of the middle infielders' first throws go to third (the runner from first already past second). That was the same on main. MLB's description data shows no outs at third in this state.
