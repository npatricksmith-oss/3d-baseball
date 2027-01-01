# Who gets the force at second?

**This study changes no play.** It shows how the game decides a force at second today, when the shortstop feeds the second baseman or the second baseman feeds the shortstop. It also recommends the first physical play to build there. It follows the [owner's decision on physical play](../PLAN.md#0-purpose). First base has its own work in [PR #1133](https://github.com/npatricksmith-oss/3d-baseball/pull/1133).

## Result

- In 600 games the two men tried 809 forces with a throw to each other. They got 797 outs: 791 at the bag and 6 by a tag.
- The 12 failures are 11 men who came off the bag and one feed that was not held. **No feed was late.** The closest out in each direction had 0.088 s to spare.
- The game does not know if a foot was on the bag. It uses the distance from the middle of his body to the middle of the bag. Thus it can show that his body went past the bag, but not that his foot came off.
- The first physical play to build is the shortstop's throw to the second baseman with two out and a runner on first only.

## Counts

The sample is exhibitions 0–599, the same games that the viewer plays. It has 160,639 pitches. A play counts if a fair ground ball (launch angle under 10°, no bunt) is fielded while the runner from first is forced to second. Each throw to second with that force active is one try.

| How the try ended | Shortstop to second baseman | Second baseman to shortstop |
| --- | ---: | ---: |
| Tries | 449 | 360 |
| Out on the catch | 397 | 285 |
| Out after a return to the bag | 47 | 62 |
| Out on a tag | 0 | 6 |
| Off the bag, runner safe | 5 | 6 |
| Feed not held, runner safe | 0 | 1 |
| Late feed | 0 | 0 |
| **All outs** | **444 (98.9%)** | **353 (98.1%)** |

- **Out on the catch.** His body was at the bag when he got the ball. The out came on the same tick.
- **Out after a return.** He got the ball away from the bag, then came to it in time.
- **Out on a tag.** He got the ball away from the bag and tagged the runner.
- **Feed not held.** His glove error was too large.
- **Off the bag.** He got the ball before the runner arrived. He was away from the bag and did not get back in time.
- **Late feed.** The runner arrived before he got the ball.

| More about these tries | Shortstop to second baseman | Second baseman to shortstop |
| --- | ---: | ---: |
| With two out | 128 | 14 |
| With two out and a runner on first only | 80 | 6 |
| His body crossed the bag circle and was past it at the catch | 12 | 17 |
| Median time to spare on an out | 0.48 s | 0.59 s |
| Outs with less than 0.2 s to spare | 5 | 3 |

The time to spare is approximate (see the next section). Before the throw, the thrower's own estimate of the chance of an out had a median above 99.9%. In nine tries of ten it was above 97%. He seldom starts a close play. That is one probable reason that no feed is late. [Issue #769](https://github.com/npatricksmith-oss/3d-baseball/issues/769) already follows forces at second that are too seldom.

The man who fields the ball can also run to second himself. He got the out that way 130 times at shortstop and 70 times at second base. The report does not count a run that he gives up, so these are not success rates.

Other feeds are not part of this study. They show that the game can make a late feed: all 15 late feeds in the sample came from outfielders, more than a second after the runner. The 91 throws back to second with no out in mind are not in any count.

## Where each fact comes from

The live play runs in ticks of 1/60 s in [`live.rs`](../sim/crates/bb_game/src/live.rs). It sends facts to the [rules engine](../sim/crates/bb_rules/src/engine.rs). `PitchStep.facts` holds those facts. `rules_events` and `calls` come from them. `viz` is the recording and decides nothing.

| Question | What the game uses today | Basis |
| --- | --- | --- |
| Who fielded it, who covered? | The player in `GloveSecured`. The receiver that the thrower chose. | Known from the play |
| Was the force active? | The rules state. `base_touched` in `engine.rs` gives the out only if the runner is still forced there and has not touched second. | Known from the rules |
| When was the throw released? | A set-up clock. The ball starts at a formula point (`throw_release_point`), not at a hand. | Approximated |
| Where was the ball? | Simulated flight with drag, spin and bounce. | **Physically measured** |
| When did the ball reach the glove? | There is no glove. The ball counts as reachable within 1.5 m of his body centre (`RECEIVE_REACH`) and up to 2.75 m high. | Approximated |
| When did he have control? | On the same tick. A random glove error of 6 cm or less is a catch. Up to 12 cm is a deflection. There is no closing time. | Approximated |
| When did he touch second? | `BaseTouched` with the ball: his body centre is within 60 cm of the centre of the bag (`BAG_TOUCH_M`). | Approximated |
| Did his shoe touch second? | No shoe exists in the live play. | **Unknown** |
| When did he leave second? | No fact exists. `BaseLeft` is for runners only. The report can see only his body centre leave the 60 cm circle. | **Unknown** |
| When did the runner arrive? | His distance along the base path. A sliding foot adds 40 cm. | Approximated |
| When would a runner who was out have arrived? | The distance that was left, at his top speed. The game stops moving him after the out. | Approximated |
| When did the thrower think they would arrive? | His own estimates, in `choice_trace.rs`. | Estimated by the player |
| What was the call? | The rules engine, from the facts above, in order. | Result of the facts |

Three details can change a close call:

- **The bag is too big.** The bag is 45.7 cm square. The circle reaches 60 cm from its centre, and it uses his body, not his foot. In 218 of the 791 force outs, his body centre was outside the bag itself. That does not prove an error, because a foot can reach farther than the body centre. It proves that the game does not know.
- **A tie goes to the fielder.** In one tick the game checks the holder before it moves the runners.
- **The body is a point.** In 415 of the 808 catches, his body centre is within 1 cm of the centre of the bag. A real receiver keeps a foot at the edge. Arm length has no effect on the catch. In full games, arm length follows height, so two players of the same height cannot have different reach.

## Example plays

Each time is in seconds after bat contact. To see a play, run the command in [Run it again](#run-it-again).

| Play | Exhibition and pitch | What happened |
| --- | --- | --- |
| **Clean force** | 1, top 1, pitch 14 | Shortstop Cole Brown releases at 1.917. Second baseman Ramon Cruz has the ball at 2.417, with his body 14 cm from the centre of the bag. The runner has 6.2 m left. Out. |
| **Closest force in the two directions** | 350, top 3, pitch 60 | Shortstop Justin Collins releases at 2.417. Second baseman Jun-seo Oh has the ball at 3.083. The runner would arrive 0.088 s later. Out. In the other direction: 338, top 8, pitch 220, also 0.088 s. |
| **Pulled off, runner safe** | 102, bottom 7, pitch 216 | The second baseman crosses the bag and goes past it. He has the ball at 3.633, with his body 1.48 m from the centre. He stays there. The runner touches second at 3.967. Safe, 0.33 s later. |
| **Pulled off, runner safe** | 46, top 4, pitch 87 | The second baseman feeds from 4 m. The shortstop goes across the bag and has the ball at 3.217, 1.37 m from the centre. The runner touches at 3.500. Safe. |
| **Feed not held, runner safe** | 553, bottom 2, pitch 43 | The second baseman feeds from 5 m. The ball meets the shortstop's try at 2.667 with an 8.0 cm glove error, more than the 6 cm limit. The ball gets away. The runner touches second at 3.583. |
| **Pulled off, then a tag** | 96, top 4, pitch 85 | The shortstop has the ball at 2.917, 97 cm from the centre. He tags the runner at 3.500, then reaches the bag at 3.633. |
| **Late feed** | None in the two directions | The nearest example is an outfield throw: 143, bottom 5, pitch 121. The runner touches second at 4.850. The ball gets there at 6.367. This is not the infield play that we want to study. |

“Pulled off” here means that his **body** left the bag. The game cannot say when his foot did.

**Do not use the picture as proof.** I opened exhibition 102, pitch 216 and exhibition 242, pitch 35 in the viewer.

- In 102 the picture agrees with the facts. He stands past an empty bag with the ball.
- In 242 the second baseman runs at 4.7 m/s and his body is 60 cm from the centre of the bag. The viewer puts his shoe on the bag at the instant of the catch. One tenth of a second later the shoe is on the dirt. Rust has no shoe there. [`footwork.js`](../threejs/footwork.js) draws that step because the recording says that he took the ball at a base.

## What real middle infielders do

**Counts from MLB, 2026 regular season** ([MLB Stats API](https://statsapi.mlb.com/api/v1/schedule?sportId=1&season=2026&gameType=R), play by play, 2,420 games with such a play). On ground balls with a runner on first, the shortstop to second baseman feed got 1,743 forces at second. The second baseman to shortstop feed got 1,510.

The failures are harder to count, because the play-by-play does not always name the throw. When every runner was safe on a fielder's choice:

| Scored as | Shortstop fielded | Second baseman fielded |
| --- | ---: | ---: |
| Catch missed by the other middle infielder | 4 | 5 |
| Throwing error by the man who fielded it | 24 | 14 |
| No error | 17 | 6 |
| Another error, often a bobble before any throw | 74 | 38 |

The first two rows are certain or probable bad feeds. They are 1.6% of the shortstop's tries and 1.2% of the second baseman's. With every row, the numbers are 6.4% and 4.0%, but some of those plays had no throw to second. The game fails on 1.1% of the shortstop's feeds and 1.9% of the second baseman's. **The rate is not clearly wrong. The kinds of failure are.** MLB has late feeds and feet that come off by inches. The game has bodies that stop a metre past the bag.

**Six replay reviews, watched frame by frame.** I chose reviewed plays because their cameras show the feet. They are close plays and not a fair sample. I read the order of events from slow-motion video, so I give no times.

| Play | What the frames show |
| --- | --- |
| [Cronenworth to Song](https://mlb-cuts-diamond.mlb.com/FORGE/2026/2026-08/10/78c1692e-644840d0-98cb205c-csvm-diamondgcp-asset_1280x720_59_4000K.mp4) | High feed. Song starts with one foot on the bag and strides up and out to the ball. The heel lifts, but the toe is on the bag at the catch. It leaves the bag a moment later. Out after review. |
| [Volpe to Caballero](https://mlb-cuts-diamond.mlb.com/FORGE/2026/2026-07/31/41c9bb4e-a4446dbf-55f37df5-csvm-diamondgcp-asset_1280x720_59_4000K.mp4) | High, wide flip. Caballero leaves the ground behind the bag, catches it, lands and **then** puts a foot on the bag. Out after review. |
| [Lindor's feed, Turner safe](https://mlb-cuts-diamond.mlb.com/FORGE/2026/2026-09/17/e5269a1a-af501ba6-9f020e9c-csvm-diamondgcp-asset_1280x720_59_4000K.mp4) | The ball is in the glove first. The receiver's foot is still in the air above the bag when the runner's hand gets there. Safe after review. |
| [Vivas to Abrams](https://mlb-cuts-diamond.mlb.com/FORGE/2026/2026-09/07/72eaf7c5-d6fe723b-3847194a-csvm-diamondgcp-asset_1280x720_59_4000K.mp4) | Late feed. Abrams has a foot on the back edge of the bag. The runner's foot gets there as the ball meets the glove. Safe after review. |
| [Báez's feed, Lawlar safe](https://mlb-cuts-diamond.mlb.com/FORGE/2026/2026-03/30/4c04ee19-53ce6c4b-06f91a87-csvm-diamondgcp-asset_1280x720_59_4000K.mp4) | Late feed to a second baseman who waits with a foot on the bag. Safe after review. |
| [Hoerner to Swanson](https://mlb-cuts-diamond.mlb.com/FORGE/2026/2026-09/23/fd7bb5ec-26774491-03840f03-csvm-diamondgcp-asset_1280x720_59_4000K.mp4) | High, late feed. Swanson keeps his rear foot on the bag and reaches forward. The runner's foot gets there first. Safe after review. |

In all six, control, foot and runner are separate events. The game today has no late feed like the last three, and it cannot measure the foot that decides the first three.

**Coaching.** The receiver at second does not set up as a first baseman does.

- He arrives early and under control, faces the thrower and expects a bad throw ([Bernier, second basemen](https://probaseballinsider.com/baseball-instruction/second-base/how-to-turn-a-double-play-second-basemen/); [Bernier, shortstops](https://probaseballinsider.com/baseball-instruction/shortstop/fielding-for-shortstops-how-to-turn-a-double-play/)).
- The second baseman puts his **left** foot on the bag. His right foot steps to the ball and lands as he catches it, so that he can throw ([Bernier](https://probaseballinsider.com/baseball-instruction/second-base/how-to-turn-a-double-play-second-basemen/); [Piraro](https://coachesinsider.com/baseball/access-level-baseball-2/executing-the-double-play-in-the-middle/)).
- The shortstop puts or drags his **right** foot on the back of the bag, then steps to the ball with his left ([Piraro](https://coachesinsider.com/baseball/access-level-baseball-2/executing-the-double-play-in-the-middle/); [USA Baseball](https://usabdevelops.com/page/5015/blog/17827/middle-infield)).
- If there is doubt, he gets the first out ([Piraro](https://coachesinsider.com/baseball/access-level-baseball-2/executing-the-double-play-in-the-middle/)).
- Since 2016, replay can check whether he had the ball while he touched the bag ([MLB, neighborhood play](https://www.mlb.com/glossary/rules/neighborhood-play)).

The body thus moves through the bag and stays ready to throw. A long stretch is for a bad throw, as Song's play shows. The game already sends the pivot man through second (`wants_bag_stretch`), but as a point with no feet.

The repository has no clip of a force at second in `docs/media/motion`. Its [earlier pivot timing](calibration/2026-12-26-first-base-double-plays.md) from MLB clips stays useful for the relay, which is out of scope here.

## What is missing, and the smallest way to get it

None of this is built. Each item adds evidence only and would leave the calls as they are.

1. **When his body enters and leaves the bag circle.** Keep two times for each covering fielder on `PitchStep`, with recording on or off. Today only a test trace (`job_trace`) shows it.
2. **The glove try.** Keep the time, the ball position and the glove error of each try. Today only `read_trace` has them.
3. **The runner's path after a force out.** Continue his movement to the bag as evidence only. The close calls then have a real arrival time.
4. **Shoe and pocket contact.** This needs a receiver's body at second. PR #1133 builds that body for first base. Its contact search, glove closing and shoe contact times are the parts to use again. They are on that branch and not on `main`.

## Recommendation: the first physical play at second

**Two out, a runner on first only. The shortstop fields a fair ground ball and throws directly to the second baseman for the force.**

This is the smallest useful play:

- It is the more common direction here and in MLB.
- With two out, the force ends the inning. There is no relay to first to build or to judge.
- One runner can be forced, so one race decides the play.
- The sample has 80 such tries in 600 games. All 80 are outs today, so a physical failure will be new and easy to see. Because 80 is few, the proof needs fixed throws as well as full games.

Decide which plays qualify at release, as first base does. Do not look at how good the throw is.

**What must happen in Rust, on the same tick clock and with the same ball:**

1. The second baseman goes to the bag from where he is. He reads the throw with an error and after his reaction time.
2. He puts his left shoe on the bag and steps to the ball with his right. He can lift the left shoe for a bad throw.
3. His arm carries the glove. The moving pocket meets the ball, or the rim deflects it, or the ball goes by. Control comes after 25 ms of closing, the same estimate as at first.
4. The out needs control and a shoe on the bag **at the same time**, before the runner arrives. A tie goes to the runner, as in #1133.
5. If he fails, the ball and the runners keep going.

Today's runner arrival stays as an approximation until slides are built. Say so in the results. Then add the same throw with fewer than two out, where he must also prepare to throw. Then add the second baseman's feed to the shortstop, with the other foot.

### How to prove it

Use one fixed throw and change one thing at a time. The same rules must give both results.

| Change | Success | Physically possible failure |
| --- | --- | --- |
| Width of the throw | Pocket closes with the left shoe on the bag: out | The shoe leaves the bag before control. He has the ball, but the runner touches first: safe |
| His start position | He gets there in time to plant: out | He has the ball while his shoe is still in the air: safe |
| Runner's distance | Control and shoe are first: out | The same catch is late: safe |
| His read or glove error | The pocket meets the ball | The rim deflects it. The ball stays live and the runner can go on |

Then check full games:

- Every out of this kind has an interval with control and shoe contact before the runner's arrival. Find these plays by what happens in them, not by seed.
- The sample has outs, late feeds and lost-foot plays. If one kind is absent, say so.
- Games with recording on and off are the same, including the contact evidence.
- At the call, the shoe and glove surfaces in Three.js match the Rust shapes. Check for overlap with the runner.
- Compare both 300-game sets before and after. Do not tune a double-play rate.

## Run it again

From `sim/`. The [report](../sim/crates/bb_game/examples/second_base_force/main.rs) changes nothing in the game.

```sh
# All counts. About eight minutes on four cores; use --games 40 for a quick look.
cargo run --locked --release -p bb_game --example second_base_force -- --seed 0 --games 600 --rows /tmp/second.jsonl

# One play, with every fact and what the rules did with it.
cargo run --locked --release -p bb_game --example second_base_force -- --seed 102 --games 1 --show 216

# Play each game again with recording and traces off, and compare.
cargo run --locked --release -p bb_game --example second_base_force -- --seed 0 --games 40 --verify
```

`--rows` writes one line for each try. Each time has its `basis` and its source. An unknown time is `null`. Pitch numbers start at 1, as in the viewer. To watch a game, run `npm run export -- 102 --whole-game` and then `npx vite` in `threejs/`, and choose “Pitch 216”.

**Watching does not change the games.** All 600 games were played again with recording and traces off. Every fact, event, call, log and digest was the same. The report also judges each play's facts again on a copy of the rules state, and the outs were the same in all of them. (The base named for a later tag is not compared, because the rules also use path samples that `facts` leaves out.)

**Limits of the counts.** These are simulated exhibition teams. The MLB numbers are for context and use a different definition of a try. The report repeats two private numbers from `live.rs` (the tick and the 60 cm circle). If those change, change the report.
