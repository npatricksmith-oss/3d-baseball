# Sliding home (2026-12-24, #135)

**In short.** A runner on a ball in play never slid into home. He ran across the plate on every play, close or not. Now he slides feet first when the ball could be there with him. That is about once in four games. Runs, outs and extra bases do not change, because his foot gets to the plate only about 0.02 s later than a run through it.

## 1. The issue, and what was already done

[#135](https://github.com/npatricksmith-oss/3d-baseball/issues/135) asked for four things. Three were on main: a runner brakes or slides into second and third ([note](2026-12-21-coming-into-a-base.md)), a runner forced at second slides, and a man who scores runs on past home in the viewer. The slide into home was missing.

## 2. What runners do

- A base-running manual for coaches says: "Slide on all close plays at the plate", "When in doubt slide" and "Touch the base with the lead foot". It also says to slide late and hard when the ball beats the runner home ([Swenson, *Baseball Manual – Base Running*, 2015](https://cdn1.sportngin.com/attachments/document/4794-3330692/Baserunning_Manual.pdf)).
- No public count of slides at home was found, so the number of slides in §4 has no MLB figure beside it.

## 3. The change

Where he must leave his feet, 0.42 s short of the plate, he asks when the ball could be there. He asks again each time the ball is picked up or thrown. If a fielder holds it, he pictures the quicker of a throw and a run straight to the plate. If the ball could be there before him, or less than 0.5 s after him, he slides. He does not count on the time that the tag takes ("when in doubt slide"). He does not slide while the batted ball is still in the air.

The catcher still goes after a man who slides home until his foot touches the plate. The first version of this change broke that: the rundown rules left out every sliding runner, so a catcher about to tag him threw to first and let him score. An older test found it (`the_catcher_tags_a_runner_coming_home_instead_of_throwing_to_first`), and it was one play in the 200 games of §4.

The slide has the same numbers as at second and third. No new number was added. One thing is different: no bag stops him. The run counts when his foot touches the plate, and he slides on past it to a stop. The model is in agent-models §6.2, "Sliding home".

Tests: two in `live/tests/come_in_tests.rs`, slides home in `tests/runner_arrival.rs` (40 whole games), `threejs/slide-home.test.js` and `threejs/slide-and-coach.test.js`.

## 4. What it does

`examples/home_slides.rs`, 200 games (seeds 0–199), by when a fielder had the ball at the plate:

| Ball at the plate | Safe on his feet | Safe, sliding | Out on his feet | Out, sliding |
| --- | --- | --- | --- | --- |
| Over 0.5 s before him | 1 | 1 | 4 | 16 |
| Up to 0.5 s before him | 0 | 4 | 0 | 1 |
| Up to 0.5 s after him | 0 | 0 | 18 | 4 |
| Later, or never | 1,303 | 27 | 0 | 0 |

- The 18 in "out on his feet" with the ball after them are forces at the plate. In the plays looked at, the runner was still 4 to 16 m away when the catcher had the ball.
- The other four who were out on their feet had the ball at the plate about 0.8 s or more before them.
- The 27 who slid with no ball there saw a ball that could have come: "when in doubt slide".
- He stops 2.2 m past the plate (middle value), and never more than 2.3 m.

On main `5ed48ca4` and on the branch, in 300 games: first to third on a single 273 of 1,032 before and after, second to home on a single 348 of 613 before and after, first to home on a double 135 of 300 before and after. The standard runs are in the [metrics ledger](../metrics-ledger.md).

## 5. Open

*2026-12-27: the first point is done (#805), and he can go head first: [note](2026-12-27-past-the-base.md).*

- **What a slide costs.** A slide on a ball in play takes about 0.02 s longer than running through, at second, third and home. On a steal the game uses 0.12 s for a feet-first slide (`SLIDE_EXTRA_S`). Two studies agree with the larger number: feet first took 3.40 s against 3.28 s for running through, and 0.09 s of that was in the last 10 m ([Ficklin, Dapena and Brunfeldt 2016](https://pmc.ncbi.nlm.nih.gov/articles/PMC6188574/)); over the last 7.62 m, a planned feet-first slide took 1.23 s and an unplanned one 1.09 s, against 1.07 s for running through ([ISBS 2015](https://ojs.ub.uni-konstanz.de/cpa/article/view/6561/5924)). Losing speed at about 9 m/s² and not 6 would give the first study's cost. It would change plays at all three bases, so it needs its own measurement.
- **A fielder running at a man who slides into second or third** still leaves him when the slide starts, as before this change. How often that costs an out was not measured.
- **Which way he slides.** He always goes feet first and straight over the plate. He does not slide head first, or to the side away from the tag. (2026-12-25, #239: the Three.js viewer now draws some men head first and round the tag. The simulation's times do not change.)
