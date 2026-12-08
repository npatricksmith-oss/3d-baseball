# Infielders' start: when they first move after contact (2026-12-07)

Thread "Measure infielders' start against Statcast", branch `claude/project-thread-dhtdr6` from main `782a888`. Measurement only: no game code and no tuning value changed. Lead from the [outfield-jump note](2026-12-07-outfield-jump.md) §7 and the [Opus outfield-jump review](../reviews/2026-12-07-opus-outfield-jump-review.md) (P1 and P3-5): an average outfielder now starts sooner than an average infielder.

## 1. Result

- **The sim's infielders start late.** An average infielder starts his push 0.25 s after contact. He is 2 cm off his spot at about 0.27 s and 5 cm off at about 0.31–0.35 s (§3).
- **The best source says skilled infielders push at about 0.14 s.** College infielders on a force plate at shortstop, live batting: force onset 0.102–0.169 s after contact (mean 0.140 s, 7 players). Novices: 0.221–0.319 s (mean 0.259 s, 6 players). The sim's 0.25 s is the novices' value (§2, Kasai et al. 1970).
- **Statcast's published "first step" times agree in direction.** Six infield plays from 2015 that MLB.com reported: 0.05, 0.084, 0.117, 0.226, 0.24 and 0.245 s from contact to first movement toward the ball. All six are sooner than the sim's first 2 cm (0.27 s). These are highlight plays, so they are biased quick, and Statcast never published a league average or the threshold it used (§2).
- **Statcast has no infield jump data.** Baseball Savant has the Outfielder Jump split only. Its infield Outs Above Average page gives no start or reaction column (checked 2026-12-07).
- **Trial (not for merge):** infield push start 0.25 → 0.15 s, all else the same. In 600 games: ground-ball hits .286 → .256 [.287 → .254] (MLB about .24); runs 3.80 → 3.36 [3.70 → 3.48]; liners and flies about the same (§4).
- **Proposed fix:** infielders (1B, 2B, 3B, SS) start their push 0.15 s after contact, the same as the outfielders, sourced to Kasai et al. 1970 (0.14 s) with Statcast's first-step plays as a check. The pitcher and the catcher keep 0.25 s (the pitcher is finishing his delivery; the source for him is Lyu et al. 2025). The fix waits until the outfielder catch-range work merges, because that work changes the shared start and job-pick time (§5).

## 2. Sources

- **Kasai, Tawa, Eda & Matsunaga 1970.** "Experimental study in relation to responsive motions in ball games: analyses of starting motions by an infielder to batted balls." Taiikugaku Kenkyu (Japan J. Phys. Educ.) 14(4) (received 1969-12-09). [J-STAGE](https://doi.org/10.5432/jjpehss.kj00003396682) (read, Japanese full text). The subject stood at shortstop on two strain-gauge plates set in the ground. A pitcher threw a softball by the regulation method (16–19 m/s from film) and one batter hit it. 16 mm film timed the contact and the movement. Movement start = the first change in the force on either foot. Table 1:

  | Group | Players | Start after contact, s (each player's mean) | Mean |
  |---|---|---|---|
  | Experts (Tokai University baseball team) | 7 | 0.102, 0.113, 0.139, 0.148, 0.154, 0.157, 0.169 | 0.140 |
  | Novices (Tokyo University of Education students) | 6 | 0.221, 0.243, 0.251, 0.256, 0.265, 0.319 | 0.259 |

  The difference is more than 0.1 s (p < 0.01). The authors compare a whole-body reaction to a light of 0.18–0.21 s (Ikai et al.), which does not differ between athletes and non-athletes, and conclude that the experts take the ball's direction from the batter's swing before contact. Experts started later on balls hit near the middle (straight at them) than on balls clearly to the left or right. From one foot's first move to the other foot leaving the ground: experts 0.229 s, novices 0.422 s.

  Limits: a softball pitch is slow, so the swing is easier to read than at MLB pitch speed; the players are college players, not MLB players; force onset comes before visible movement. The players are seven, the trials per player are few and the paper gives no trial counts in the readable text.
- **Statcast "first step" (2015).** MLB.com glossary, 2015-04-15: "First step: Measure the time elapsed from time of bat-on-ball contact to the fielder's first movement toward the ball" ([glossary](https://www.mlb.com/news/major-league-baseballs-statcast-glossary-of-terms-of-state-of-the-art-tracking-technology/c-118508858)). Infield plays reported by MLB.com (read):
  - Alcides Escobar, SS, 2015-05-09: 0.245 s on a grounder to the hole (EV under 77 mph), 0.226 s on a 92.7 mph liner ([MLB.com](https://www.mlb.com/news/statcast-royals-shortstop-alcides-escobar-makes-two-quick-amazing-plays/c-123356618)).
  - Mark Teixeira, 1B, 0.084 s, and Stephen Drew, 2B, 0.117 s, on a blooper with 1.75 s hang time, 2015-05-10 ([MLB.com](https://www.mlb.com/yankees/news/statcast-tracks-mark-teixeiras-range-stellar-grab/c-123572626)).
  - Francisco Lindor, SS, 0.05 s on a 108.5 mph grounder to the hole, 2015-09-17 ([MLB.com](https://www.mlb.com/news/statcast-examines-lindors-diving-stop/c-150227382)).
  - Ryan Goins, SS, 0.24 s on a grounder to the hole, September 2015 ([MLB.com](https://mlb.com/news/statcast-examines-blue-jays-ryan-goins-play/c-150068508); figure from the search summary of that page and Fox Sports, not read in full).

  Limits: the plays were chosen because they were good. 0.05 s is too quick for a reaction to the ball, so Statcast's first movement can include a move begun before contact. MLB later dropped time for the outfield jump and used distance, because time was "unsatisfying" (FanGraphs, "Learning From Statcast's Outfield Jump Metrics"). So these times are a check on direction, not a value to fit.
- **Lyu, Smith & Smith 2025** (Sports Eng. 28:42; the source of the 0.25 s now in the code): slow-pitch pitchers, catching-arm EMG onset 0.202 s after contact on balls hit back at them, visible motion about 0.05 s later. That is a pitcher at the end of his delivery, not a set infielder. Read as the push start, it gives 0.20 s, not 0.25 s.
- Not used: Fujii 2014 (basketball 1-on-1 defence, side-step start 301–314 ms after the attacker moves; a different task); Owings et al. 2003 (children); split-step studies (Woolley et al.; Maurer 2018; Seet 2017), which found little or no effect of a pre-hop on the start in a lab task.

## 3. The sim's infielders now

Probe `sim/crates/bb_game/examples/if_start.rs` (seeds 0–199, main `782a888`): every fair ball in play, every infielder. Summary script `analysis/statcast/if_start.py`. The fielder tracks are kept every 0.1 s, so the small-distance times are coarse; the distances at 0.5 s and 1.0 s fall on samples.

| Ball (launch) | Infielder | n | 2 cm, median s | 5 cm, median s | 15 cm, median s | Off his spot at 0.5 s / 1.0 s |
|---|---|---|---|---|---|---|
| Ground ball (< 10°) | man who fields it | 4,579 | 0.27 | 0.32 | 0.40 | 0.38 / 2.44 m |
| Ground ball | the other three | 23,277 | 0.27 | 0.32 | 0.40 | 0.38 / 2.44 m |
| Liner (10–25°) | man who fields it | 147 | 0.27 | 0.32 | 0.40 | 0.38 / 2.34 m |

All four positions are the same (1B, 2B, 3B, SS each 0.38 / 2.43–2.45 m). The start does not depend on the ball: every infielder starts at the same time on every ball. About 6–7% are already moving at contact (by 2 cm or more). With the movement law (top speed 7.9 m/s, time constant 0.7 s), a push at 0.25 s gives 0.31 m at 0.5 s and 2.29 m at 1.0 s; the measured 0.38 and 2.44 m fit a push at about 0.23 s (the samples fall up to one tick after the time). The analytic first-movement times for a push at 0.25 s are 0.31 s (2 cm), 0.35 s (5 cm) and 0.42 s (15 cm); at 0.15 s they are 0.21, 0.25 and 0.32 s.

## 4. Trial: push at 0.15 s (not for merge)

Patch `docs/calibration/patches/2026-12-07-infield-start-015.patch` (one value: the infield `reaction` in `FielderAttrs::average`, 0.25 → 0.15; pitcher and catcher too, as that function gives them the infield value). This also moves the staff's first job pick to 0.15 s, because that waits for the first infielder or battery man to react. Standard run, 300 games each, seeds 0 [1000]:

| Measure | Main `782a888` | Trial | MLB |
|---|---|---|---|
| Runs per team-game | 3.80 [3.70] | 3.36 [3.48] | about 4.4 |
| Reached on ball in play | 32.4% [31.7%] | 30.1% [29.9%] | |
| Ground-ball hits | .286 [.287] | .256 [.254] | about .24 |
| Liner hits | .638 [.618] | .622 [.620] | about .68 |
| Fly-ball hits | .082 [.078] | .087 [.085] | about .13 |
| K% / BB% | 19.2 / 11.9 [19.2 / 12.1] | 19.4 / 11.6 [19.5 / 12.0] | |

The quicker start takes about 0.03 off the ground-ball hit rate and brings it near MLB's. Runs fall further below MLB's; the missing runs are on air balls and in where the balls go (batting code), not on ground balls. Note: the 2026-12-06 pitcher ground-ball note §7 found that with MLB's mix of ground-ball direction and speed the sim's ground-ball hit rate would fall by about 0.04. If the batting work fixes the direction, ground-ball hits with this start could go under MLB's. That is a check for after both changes, not a reason to keep the late start.

## 5. Proposed fix (waits for the outfielder catch-range work)

- Infielders (1B, 2B, 3B, SS): push start 0.15 s after contact, a named infield constant like `OF_REACTION_S`, sourced to Kasai et al. 1970 (expert mean 0.140 s force onset). Statcast's first-step plays are the check (sim first 5 cm at 0.25 s, against 0.05–0.245 s on highlight plays).
- Pitcher and catcher: keep 0.25 s until a source says otherwise. The job pick then comes at 0.15 s, from the infielders, which also removes the special case the outfield-jump review P1 needed (the outfielders reading alone before the job pick).
- Tests: expect frozen plays to move, as with the outfield start. A full test run, a standard run and an Opus review, as for any change that can alter a game.
- Open: whether the start should depend on the ball (Kasai's experts started later on balls straight at them). Not built; no size is sourced.

## 6. Built (2026-12-08, thread "Fix infielders' late start on batted balls", branch `claude/project-thread-tqb0lu`)

- **Change.** `play::IF_REACTION_S` = 0.15 s for 1B, 2B, 3B and SS (Kasai et al. 1970, §2). `play::BATTERY_REACTION_S` = 0.25 s for the pitcher and the catcher (unchanged). Outfielders keep `OF_REACTION_S` = 0.15 s.
- **When each man first decides (the outfield-jump review's P1-1, carried on).** The staff's first assignment (everyone's read and decision, then the cover, relay and backup tables) now waits until every infielder and the battery have reacted, the latest of the six, not the first: with the infielders at 0.15 s, the first would have had the pitcher and the catcher decide 0.1 s before they could see the ball. A man who reacts sooner (now the infielders as well as the outfielders) reads the ball at his own reaction and, if he decides to go for it, goes then; any other decision (a middle infielder covering second, a first baseman staying with his bag) waits for the assignment, 0.1 s later for average men. Spec agent-models §5.7. The trial in §4 had instead moved the whole assignment, pitcher and catcher included, to 0.15 s.
- **Open.** With ratings, the assignment waits for the slowest of the six, so one slow man would delay everyone's cover jobs; a cover decision at each man's own reaction would remove that. Kasai's experts started later on balls straight at them; not built.
- **Tests.** One lab test (a grounder passing between the intercept scan's samples) keeps the 0.25 s reaction its figures are for: at 0.15 s the shortstop steps in and meets the ball 1.5 m in front of his depth.

Standard run, 300 games each, seeds 0 [1000], main `4df987f` → branch `788382e`:

| Measure | Main | Branch | MLB |
|---|---|---|---|
| Runs per team-game | 4.01 [3.85] | 3.48 [3.52] | about 4.4 |
| Reached on ball in play | 32.4% [31.9%] | 30.0% [30.2%] | |
| Ground-ball hits | .284 [.287] | .251 [.252] | about .24 |
| Liner hits | .651 [.632] | .625 [.631] | about .68 |
| Fly-ball hits | .085 [.082] | .085 [.083] | about .13 |
| K% / BB% | 19.2 / 12.0 [19.2 / 12.1] | 19.2 / 11.9 [19.5 / 12.0] | |
| Rules warnings | none | none | |

Ground-ball hits fall by .033 [.035] to within about .01 of MLB's. Runs fall by about 0.4 a game, as in the §4 trial; the runs that are missing against MLB are on air balls and in the batted-ball direction (pitcher ground-ball note §7, fly-ball hits), not on ground balls.

With main `6b6ed02` taken in (outfielders start at Savant 2024 spots), main `6b6ed02` → branch `7c637bb`: runs 3.75 → 3.49 [3.86 → 3.54]; ground-ball hits .278 → .249 [.285 → .255]; liners .629 → .630 [.621 → .609]; flies .082 → .078 [.090 → .084]; K% 19.0 → 19.3 [19.1 → 19.4]; BB% 12.0 → 11.7 [12.0 → 12.0]; no rules warnings.

**Frozen plays.** Nine tests of frozen plays (`tests/throw_choices.rs`) lost the situation they were frozen for and replay with the old infield start (`old_if_start`); with it each play is the one main played. Traced: seed 3 play 63 and seed 9 play 9, an infielder now fields a ball the outfielder used to; seed 51001 play 102, at the first hearing nobody is going for an uncalled grounder up the middle and the shared order now picks the second baseman over the centre fielder (a near tie), who gives it up when the centre fielder is heard; seed 106 play 191, the third baseman's first look now comes at another tick, so with another reading error: it has the foul pop 11 m short, he waits for his next read and is 4.6 m away when it comes down, too far to lay out. Not traced: seed 13 play 140 (the home force now has 0.15 s in hand, under the test's 0.2 s), seed 5 play 149, seed 23 play 94, seed 109 play 209, and the ground-single job set. To be re-frozen from the new games. The pole home run in `home_run_trot.rs` is now seed 1 play 82.

**Review fixes (2026-12-08, Opus review, `docs/reviews/2026-12-08-opus-infield-start-review.md`; `71a9b29`).** The review found that only the man going for the ball started at 0.15 s; the other three infielders still started at 0.25 s, as their jobs waited for the assignment. Now a middle infielder who reads his partner fielding a ground ball goes to cover second at his own reaction, and a first baseman whom the ground-ball rule leaves at first goes to his bag then. Relay, cutoff and backup jobs still wait for the assignment. Standard run (seeds 0 [1000]): runs 3.47 [3.50]; ground-ball hits .251 [.254]; liners .626 [.607]; flies .079 [.083]; K% 19.4 [19.4]; BB% 11.7 [12.0]; no rules warnings. Ground-ball double plays per opportunity, seeds 0-299: main 11.5%, branch 11.6% (MLB 9.8%); the excess is on balls the pitcher and the first baseman field (ledger §5).
