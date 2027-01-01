# Who gets the force at second?

**This study changes no play.** It shows how the game decides a force at second today, when the shortstop feeds the second baseman or the second baseman feeds the shortstop. It also recommends the first physical play to build there. It follows the [owner's decision on physical play](../PLAN.md#0-purpose). First base has its own work in [PR #1133](https://github.com/npatricksmith-oss/3d-baseball/pull/1133).

## Result

- In 600 games the two men tried 809 forces with a throw to each other. They got 797 outs: 791 at the bag and 6 by a tag.
- The 12 failures are 11 men who came off the bag and one feed that was not held. **No feed was late.** The closest out in each direction had 0.088 s to spare.
- The game does not know if a foot was on the bag. It uses the distance from the middle of his body to the middle of the bag. Thus it can show that his body went past the bag, but not that his foot came off.
- **Why they pass up second** ([second part](#why-do-they-pass-up-the-lead-runner)): in the games that you watch, the old gap to MLB is nearly gone, 63.1% against 64.2%. The biggest measured shortfall that is left is the pitcher's. The likely cause is that the far middle infielder covers second for him and arrives too late. That cause is not proven.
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

The time to spare is approximate (see the next section). Before the throw, the thrower's own estimate of the chance of an out had a median above 99.9%. In nine tries of ten it was above 97%. He seldom starts a close play. That is why [no feed is late](#why-is-no-feed-late).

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
4. A force **at the bag** needs control and a shoe on the bag at the same time, before the runner arrives. A tie goes to the runner, as in #1133.
5. If his shoe is off the bag when he gets control, the play is not over. He can put a shoe on the bag, or tag the runner with the ball held. A tag on a runner who is still forced is also a force out.
6. If he fails, the ball and the runners keep going.

This play needs the shared slide and clearance parts below. On a measured play the old runner arrival is for diagnosis only. It decides nothing. Then add the same throw with fewer than two out, where he must also prepare to throw. Then add the second baseman's feed to the shortstop, with the other foot.

### How to prove it

Use one fixed throw and change one thing at a time. The same rules must give both results.

| Change | Success | Physically possible failure |
| --- | --- | --- |
| Width of the throw | Pocket closes with the left shoe on the bag: out | The shoe leaves the bag before control. He has the ball, but the runner touches first: safe |
| His start position | He gets there in time to plant: out | He has the ball while his shoe is still in the air, and the runner arrives before he plants or tags: safe |
| Runner's distance | Control and shoe are first: out | The same catch is late: safe |
| His read or glove error | The pocket meets the ball | The rim deflects it. The ball stays live and the runner can go on |

Then check full games:

- Every out at the bag has an interval with control and shoe contact before the runner's arrival. Every other force out has a tag with the ball held. Find these plays by what happens in them, not by seed.
- The sample has outs, late feeds and lost-foot plays. If one kind is absent, say so.
- Games with recording on and off are the same, including the contact evidence.
- At the call, the shoe and glove surfaces in Three.js match the Rust shapes. Check for overlap with the runner.
- Compare both 300-game sets before and after. Do not tune a double-play rate.

### One slide and one clearance check, shared with third base

**Nothing here is built.** The third-base studies in [PR #1135](https://github.com/npatricksmith-oss/3d-baseball/pull/1135) need the same two things, so there must be one of each. This section follows [Codex's answer](https://github.com/npatricksmith-oss/3d-baseball/pull/1134#issuecomment-8288029652). I read [PR #1133](https://github.com/npatricksmith-oss/3d-baseball/pull/1133) at `6645e88a` and #1135 at `2ba5b713`.

**What exists now:**

| Part | Today | Missing for second and third |
| --- | --- | --- |
| Runner's arrival | #1133 has a runner with shoes who runs **through** first | A runner who **tries to stay on** the base, sliding or on his feet |
| Slide in the live play | `main` has a decision to slide and a braking rate ([`come_in.rs`](../sim/crates/bb_game/src/live/come_in.rs)). It also keeps him above 1 m/s until the bag, puts his lead foot a fixed 40 cm ahead, and stops him on the bag | A body whose slide can end short, miss or go past |
| Room between the players | In #1133's full games, 13 body parts of each man are checked on each tick, and contact changes both men's motion. It leaves out cleats and mitts, and can miss a touch between ticks | The same for a slide, with cleats and hands, between ticks also |
| After the force | `main` ends the slide at the out. At second a formula ([`pivot_slide.rs`](../sim/crates/bb_game/src/live/pivot_slide.rs)) moves the fielder 85 cm to one side and adds 0.12 s to a throw to first. Third has nothing | The slide goes on and the fielder gets clear with his own body |
| Place and direction | #1133's parts are written for first and the batter | The actual two men, the bag's centre and direction, and the runner's line |

**First, a separate change that alters nothing.** Make #1133's shared parts independent of first base. Give them the runner, the receiver, the bag's centre and direction, and the runner's line from the base path. Reuse the live gait, the fixed bones, the bag, the glove and the 25 ms of closing. The first baseman's mitt, the batter and the run through first stay with first base. First-base facts, calls, poses and replays must be identical before and after.

**Then the two shared parts:**

1. **A slide in which he tries to stay on the base.** To stay on is what he wants, not what must happen.
   - The decision to slide and the braking are inputs. The 1 m/s floor, the stop on the bag and the fixed 40 cm go.
   - He can stop short, miss the bag, go past it and come back. He can also brake on his feet.
   - Measure each interval in which either shoe, flat or rolled, a shin, or a hand with its fingertips touches the bag, also between ticks. Join intervals that overlap. Then a change from foot to hand is one contact, and a gap is a gap.
   - Record the first arrival, each time he leaves and each time he touches again.
2. **A clearance check that changes the motion.**
   - Carry the receiver's speed and his support foot on from the release of the throw.
   - Find the smallest gap and the first contact between moving surfaces.
   - If contact stops a step or a reach, resolve it there. Work out the rest of the motion again **before** a catch or a touch of the bag counts.
   - A runner who is out keeps moving and can still be in the way, also after the third out. He gives the rules no more facts.
   - On measured plays this replaces the 85 cm and the 0.12 s, so that the delay is counted once.

**Score in time order, for all runners.** As [D28](../PLAN.md#0-purpose) asks, measure first and judge afterwards:

1. Possession: the ball in the pocket, then 25 ms of closing.
2. Contact: the fielder's shoe on the bag, a tag with the ball held, and contact between the men.
3. Runners: each arrival, leave and new touch.
4. Give the rules these facts in the order of their times. A tie goes to the runner.

The rules then decide. Possession with a shoe on the bag is a force. So is a [held tag on a runner who is still forced](../sim/crates/bb_rules/src/engine.rs). An out on a runner behind him removes the force, and then only a tag will do. This is frequent at third, where the runner from first or the batter can be out first. Nothing counts after the third out.

**What stays separate:**

| | Second | Third |
| --- | --- | --- |
| First plays | Two out, a runner on first only, shortstop to second baseman | From release: the 25 throws by the shortstop and 21 by the pitcher in #1135's official 600 games, with the pull-off and the ball that the left fielder gets |
| Runner's line | From first | From second |
| Receiver | Second baseman or shortstop, each with his own foot and side | Third baseman, often on the run to the bag |
| If his shoe is off the bag | Plant or tag | Plant or tag. #1135 has eight failures with his **body centre** away from the bag. Nobody knows where his shoe was. They come from a wider sample, of all infielders and of other games. Only one of the eight is in the 46 |
| Next throw | To first, later | Across the infield, later |

What happens on these plays today is an observation. It is not the result that the new play must give.

**The same test plays at both bags,** turned from one to the other. Gaps and times must not change:

- a clean slide, a slide past the bag, a slide that stops short, and a runner who brakes on his feet
- the fielder's foot lifts while the glove closes
- the runner changes from foot to hand with no gap, and the same with a gap and a tag
- the same change while a shin still touches the bag, so that the contact does not stop
- the runner blocks the fielder's step
- another runner is out just before, or just after, the contact
- a runner who is out and keeps sliding

**Order of work and owners.** Codex proposes this. Antigravity has not yet agreed in writing.

1. #1133 lands.
2. Codex makes the shared parts independent of first base, with no change in any game.
3. Codex builds the slide and the clearance check.
4. Claude supplies the test plays for second and builds the play there. Antigravity does the same for third.

I agree with this. Interference and the slide rule are a separate decision, for later.

## Why do they pass up the lead runner?

This part answers [issue #769](https://github.com/npatricksmith-oss/3d-baseball/issues/769). It starts with **every** fair ground ball that an infielder, pitcher or catcher fields while a runner is on first, also when nobody throws to second. Bunts are out, as in the MLB count.

### The answer

- **In the games that you watch, the old gap is nearly gone.** With fewer than two out, the force at second is made on 63.1% of these balls. MLB made it on 64.2% in 2026.
- **In #769's own test, about half of the gap is left.** That test uses average teams. It gave 47.9% when the issue was filed and gives 56.6% now.
- **The biggest measured shortfall is the pitcher's.** He gets the force 26% of the time. MLB gets it 38% of the time.
- **The likely cause is who covers. This is a hypothesis.** On a ball back to the middle, the nearer middle infielder often runs at the ball. The far man then has second and arrives about 1 s later than the near man can. The pitcher sees too little time and throws to first. The games show that these things go together. Only a controlled test can show that one causes the other.
- **The smallest change to test:** when the pitcher has the ball, give second to the middle infielder who can get there first. Do not change the pitcher's caution.

### Does the gap still exist?

Share of runners from first who are forced out at second:

| | 600 exhibitions | 300 average-team games | MLB 2026 |
| --- | ---: | ---: | ---: |
| **Fewer than two out** | **63.1%** of 2,061 | **57.7%** of 1,271 | **64.2%** of 7,891 |
| First only, none out | 67.2% of 567 | 62.9% of 399 | 69.2% of 2,225 |
| First only, one out | 68.7% of 812 | 61.2% of 407 | 66.2% of 2,785 |
| First only, two out | 17.8% of 788 | 13.1% of 426 | 22.0% of 2,797 |
| Fielded by the pitcher | 26.0% of 196 | 18.8% of 154 | 38.2% of 595 |
| First baseman | 55.1% of 254 | 51.6% of 124 | 53.5% of 1,134 |
| Second baseman | 69.2% of 600 | 66.5% of 352 | 72.1% of 2,250 |
| Third baseman | 63.1% of 426 | 49.8% of 275 | 57.6% of 1,707 |
| Shortstop | 76.2% of 550 | 76.2% of 349 | 76.0% of 2,134 |

The rows by fielder are for fewer than two out. MLB was 66.1% in 2024 and about 64.6% in 2025. Chance alone can move the two bold game numbers by about 2 and 3 points.

- **Exhibitions:** the gap is 1.1 points, which chance can explain. The pitcher's shortfall is worth 1.2 points.
- **Average teams:** the gap is 6.5 points. The pitcher is worth about 2.3 of them, the third baseman 1.7 and the second baseman 1.6. I did not find why the third and second basemen do worse there. The runner is about 0.1 s quicker to second in those games, but that is not proof.
- [`caught_probe`](../sim/crates/bb_game/examples/caught_probe.rs), the tool in #769, counts bunts too. With them the two game numbers are 61.4% and 56.6%.

### What the fielder does

600 exhibitions, fewer than two out, 2,061 balls:

| What he did | Balls | What his own table said about second then |
| --- | ---: | --- |
| Threw to second | 1,152 | Chose it. 1,120 outs, 32 safe |
| Carried it to second himself | 166 | Chose it. All outs |
| Threw to first | 439 | Nearly always no more than a 30% chance (342), or the pitcher's caution (46) |
| Carried it to first | 40 | No more than a 30% chance (22), or first was worth more (11) |
| Went for third or home | 127 | Another out was worth more (101), or no more than a 30% chance (20) |
| Tagged the runner from first | 15 | No record |
| Kept the ball, or got another man out himself | 70 | No record for most |
| Got the ball after the force was gone | 51 | No force to weigh |
| Threw to second too late for a force | 1 | The runner was there |

**Abandoned carries:** he set off for second with the ball and then gave it up on 4 balls.

**Considered or never evaluated?** The game weighs every play on every tick, but it keeps a record only when he runs, throws or settles a two-out choice. Thus “no record” does not mean “not considered”. I added one trace line to a throwaway copy and played exhibitions 0–299 again. Of 1,062 balls with the force still on, second was in his table on the first tick 1,052 times and later 9 times. One time it was never there: he was so near the bag that he made the out at once. **So the code does not forget second. He weighs it and rejects it.**

**When is it lost?** In the same 300 games, second had already no more than a 30% chance when he got the ball on 192 balls. That is most of the plays with no throw there. These are slow or wide balls, and going to first is right.

With two out, he takes second on 17.3% of balls. MLB does it on 19.9%. He goes to first because the out there is as good or better.

**The special two-out rule** makes him choose early between the two force outs. The report works out what he had settled from the trace, before it looks at the play he took. Then it asks if that settlement changed the play. Of the 1,368 plays:

| Did the two-out rule change the play? | To first | To second |
| --- | ---: | ---: |
| Yes. A `decide` row in the trace names the settled base | 4 | 194 |
| Yes, but inferred: no row names it | 0 | 0 |
| Unresolved by this report | 11 in all | |

**Unresolved** means that this report cannot work it out, not that the game has no answer. A soft toss can change the sum. A pitcher can settle while he holds the ball, with no row. Or the `decide` row names a play that is neither of the two force outs, such as a throw to third. The report does not count such a play as a throw to second.

So the rule is behind most of the 236 plays where he takes second with two out. On the 194, his values alone would have sent him to another play. Average teams: 0 to first and 83 to second with a row, 3 to second inferred, 2 unresolved.

### Who is late: the runner, the ball or the man who covers?

At the moment he gets the ball, the fielder estimates three times. These are his estimates for a **throw** to second, in the 300 games with the extra trace. A ball counts if the throw is possible, also when he then runs there himself:

| Fielded by | The cover man is last, by more than 0.1 s | Median extra wait |
| --- | ---: | ---: |
| Pitcher | 37 of 86 (43%) | 0.59 s |
| First baseman | 28 of 150 (19%) | 0.27 s |
| Second baseman | 82 of 293 (28%) | 0.38 s |
| Third baseman | 37 of 222 (17%) | 0.47 s |
| Shortstop | 60 of 288 (21%) | 0.50 s |

When he commits, a throw to second is in his table on 1,876 of 2,061 balls in the 600 games. On 189 of the 1,876 (10%) he would still have to wait more than 0.02 s for the cover man. The median of those waits is 0.53 s. On 165 of the 1,876 he ran there himself.

**The delay is his starting place.** On 235 of these 238 plays with a known cover man, he started 10 m or more from the bag.

| Step | What the cover man does on these plays |
| --- | --- |
| Starting place | Median 13.5 m from second. The near man starts about 8 m away |
| First step | Median 0.30 s after contact, the same as the near man |
| Route | Straight, 1.00 times the shortest way |
| Best speed | Median 7.2 m/s. The near man reaches about 6 m/s |
| Able to take a throw | Median 2.6 s after contact. The near man: 1.8 to 1.9 s |

Usually the wait costs nothing. The runner needs about 3.3 s, so 183 of these 244 balls were still forces. In 52 of them the fielder ran to second himself. The wait matters most when the pitcher has the ball, because he wants more time in hand than the others do.

The first step is read from the trace, which starts about 0.25 s after contact. All places are body centres. **Shoe and glove contact stay unknown.**

### The likely cause: the far man covers for the pitcher

Since 2026-12-08, with fewer than two out and nobody on second, a pitcher throws to second only if he has 0.7 s in hand (`P_FORCE_SECOND_SURE_S`). That number was [fitted to MLB](calibration/2026-12-08-double-plays.md). In the 600 games it turned down 46 throws to second, and every runner was safe there. **On 43 of the 46, the far middle infielder had the bag.**

This is how it goes on those balls:

1. The ball comes back to the middle. The nearer middle infielder goes for it (`Role::Chase`). The far man is told to cover second.
2. The pitcher gets the ball at about 0.7 s. The near man is then about 7 m from second and runs toward it. The far man is about 12.5 m away.
3. The jobs stay as they are (`cover_after_chasers` keeps “the covers already taken”). The near man stops or backs up. The far man arrives at about 2.7 s, and by then the force is often over.

Sometimes the near man does take second. That gives a comparison inside the game. The report now prints it. These are balls that the near man had gone for and that the pitcher had before 1.1 s after contact (fewer than 66 ticks), with a runner on first only and fewer than two out:

| Medians | Near man ended with second | Far man ended with second |
| --- | ---: | ---: |
| Balls | 13 | 44 |
| **Forced out at second** | **12 (92%)** | **8 (18%)** |
| Near man from second: start, then at the gather | 8.05 m, 6.51 m | 8.02 m, 6.85 m |
| Far man from second: start, then at the gather | 13.55 m, 12.96 m | 13.54 m, 12.91 m |
| Pitcher gets the ball | 0.77 s | 0.70 s |
| The man at second can take a throw while the force is on | 13 of 13, at 1.70 s | 18 of 44, at 2.53 s |
| Pitcher's caution said no | 0 | 33 |

With all base states it is 19 of 25 against 13 of 73. In average-team games it is 13 of 14 against 0 of 36.

The count of 18 is not proof that the far man was too late on the others. On those 26 balls the pitcher threw to first, and that out ended the force. So the count also shows what the pitcher chose. With no end at that out, the far man got near enough to take a throw on 43 of the 44 balls, at 2.70 s (median).

“Ended with second” is the man that the throw would go to in the pitcher's table. `--chances` gives the start, the place at the gather, each job with its time, and the time at second for **both** men. On 72 of the 73 balls and 24 of the 25, the same man also had the job at second at the end.

**Who covers is still a hypothesis, not a proven cause.** The two groups start alike, but nobody chose them at random. The game's own rules decided who got second, and the same things can also decide the out, such as the pace and the line of the ball. Thirteen balls are few. The test is to change only who covers, on the same balls.

**MLB uses the near man.** In 2026, with a runner on first only and fewer than two out, pitchers fielded 396 of these balls. On 144 outs at second with a named middle infielder, the one on the near side for that batter took the throw 138 times. I used the batter's side for this: the second baseman for a right-handed batter and the shortstop for a left-handed batter. The count has two limits. It has only outs with a named man, so it does not show the balls where nobody got to second in time. And it does not show where the men stood or who went for the ball. I checked eight of these on video, and the near man covered in all eight.

**How much can it be worth?** If the hypothesis is right and the far man's 73 balls went as the near man's did, that is about 40 more outs in 600 games, or 2 points. That is a ceiling, not a forecast. A projected time advantage does not prove an out.

### A second group: his own plan gets slower

On 34 balls in the 300 games, an infielder had at least a 95% chance at second when he got the ball, but he went to first. On 27 of them second was also his first choice. Most often he takes the ball on the run at 5–7 m/s and keeps going away from second. His planned throw gets later with each step. On 7 balls the plan changed in one tick from a quick throw to a toss that arrives 0.3–0.6 s later. Example: exhibition 149, pitch 136. The shortstop has the ball 1 m from second, runs past it, holds the ball for 1 s and throws to first.

This does not prove 34 lost outs. His first estimate did not allow for his own run, so it was too hopeful. It needs its own study.

### Are his estimates right?

He estimates on **two clocks**. He **commits** when he settles his choice. He **lets go** when the ball leaves him. With two out he can commit first and then wait for his feet or for the cover man. That happened on 122 of the 1,353 throws to second. These are all throws to second with the force on, with any number of outs and no bunts:

| What happened, less what he expected | Clock | 10% | Median | 90% |
| --- | --- | ---: | ---: | ---: |
| The out at second (1,320) | Commits | −0.04 s | 0.00 s | +0.11 s |
| | Lets go | −0.04 s | 0.00 s | +0.05 s |
| The runner's arrival when he was safe (33) | Both | +0.05 s | +0.13 s | +0.19 s |

| Chance that he gave the throw | Throws, commits | Outs | Throws, lets go | Outs |
| --- | ---: | ---: | ---: | ---: |
| Less than 80% | 6 | 6 | 6 | 6 |
| 80–95% | 41 | 40 | 41 | 40 |
| 95–99% | 349 | 332 | 419 | 401 |
| More than 99% | 957 | 942 | 887 | 873 |

With fewer than two out the two clocks differ on one of 1,152 throws.

The estimates of time are good, and better when he lets go. Above 99% he is a little too sure, because he does not count a man who comes off the bag. On balls with no throw to second, there is no real result to compare. There, his numbers stay estimates.

### Why is no feed late?

Three possible reasons:

1. **The decision removes the close plays: yes.** When he gets the ball, his chance at second is between 30% and 80% on only 50 of 1,062 balls. He went to second on 9 of the 50. Of the 1,353 throws, 6 had less than an 80% chance, on either clock. On the 809 feeds between the two middle infielders, his own chances add up to 9 expected failures. There were 12, but all from the bag or the glove.
2. **The report misses late feeds: no.** A try counts from the release, if the force is on then. If the runner arrives while the ball is in the air, the try stays and is called late. That happened 15 times, all on throws from outfielders. One infield throw was released after the runner was there.
3. **The runner's approximate arrival hides close finishes: not proven.** When an out is made, the game divides the distance left by his fixed top speed, and does not move him on. I can test that sum only on runners who did arrive. For the 33 who were safe after a throw, from 5 m out, the real time was 0.09 s longer (median, 0.04 to 0.17 s). If the others are like them, an out has a little more time to spare than the report says. But these 33 are not a fair sample, and **the 1,320 runners who were out have no finish to compare**. Their true time to spare is unknown. By the game's sum, only 6 of them had less than 0.1 s.

**The slide today.** The game does have a slide: he leaves his feet, brakes, and his lead foot counts as 40 cm ahead of his body point. So a runner can beat a throw. But nobody measures a shoe or a hand on the bag. A finish that close rests on the 40 cm, not on a contact.

### Example plays for the decision

Times are in seconds after contact. “Expected” is the fielder's estimate.

| Play | Exhibition and pitch | What happened |
| --- | --- | --- |
| **First made sense** | 234, bottom 6, pitch 175 | One out. The second baseman gets an 88 mph ball at 2.05, 18 m from second. The shortstop is already there. Expected at the throw: runner 3.47, ball 3.84. He throws to first for the out. |
| **Second may have been passed up** | 92, bottom 2, pitch 38 | None out, 82 mph. The pitcher has the ball at 0.72. Expected at the throw: runner 3.34, ball 2.03, **shortstop 2.70**. He started 13.4 m away. That is 0.52 s in hand, under 0.7. He throws to first. The runner gets to second standing up. |
| **The same, with the near man** | 66, top 8, pitch 230 | One out, 89 mph, runners on first and third. The pitcher has the ball at 0.70. The shortstop started 7.6 m away, went for the ball, then took second. Ball there at 1.95. Out at second, then a double play. |
| **The thrower waits** | 146, bottom 3, pitch 85 | One out, 100 mph. The third baseman has the ball at 1.18. The ball could be there at 2.62, but the second baseman comes from 14.3 m and is expected at 2.78. He throws at 2.10. Out at 2.83. |
| **His plan gets slower** | 280, top 7, pitch 164 | None out. The second baseman has the ball at 1.73, 1 m from second. He runs 5 m past it, holds the ball for 1.6 s and throws to first. |

**MLB, the same start:** runner on first only, ground ball back to the pitcher. Times are from contact, read from video to about 0.1 s.

| Play | Pitcher lets go | Near man |
| --- | ---: | --- |
| [Houser to Basabe](https://mlb-cuts-diamond.mlb.com/FORGE/2026/2026-07/31/1e45e93e-31fbb5fb-fdef1c1f-csvm-diamondgcp-asset_1280x720_59_4000K.mp4), none out, 91 mph | 1.7 s | At the bag at about 1.85 s, before the ball |
| [Milner to Hoerner](https://mlb-cuts-diamond.mlb.com/FORGE/2026/2026-06/23/dbad687e-21c4a5f2-8bea10ea-csvm-diamondgcp-asset_1280x720_59_4000K.mp4), none out, 88 mph, knocked down first | 1.7 s | Gets to the bag with the ball, about 2.45 s |
| [Warren to Bichette](https://mlb-cuts-diamond.mlb.com/FORGE/2026/2026-06/21/73692a36-a92a7a4f-d2c25831-csvm-diamondgcp-asset_1280x720_59_4000K.mp4), none out, 74 mph | 1.3 s | Takes the ball at about 1.9 s |

Our far man can take a throw at about 2.7 s. These clips are highlights, so all of them are outs. They show who covers and when. They do not show how often it works.

### What to change, and how to prove it

**Smallest change worth testing.** When the pitcher gets a ground ball and the force at second is on, give second to the middle infielder who can get there first, also if he has just gone for the ball. He calls it, and the other man lets him have it. Before the pitcher has the ball, nothing changes, because the near man must still go for a ball that gets by. Leave the 0.7 s rule, speeds, arms and ratings as they are. This is the controlled test of the hypothesis above, and it belongs in its own pull request. The place is `cover_after_chasers` in [`live.rs`](../sim/crates/bb_game/src/live.rs).

**This changes a choice, not a result.** The pitcher must still see the man, throw well and beat the runner.

| Test | Must happen |
| --- | --- |
| Ball back to the pitcher, near man 7 m from second | The near man takes second. The pitcher throws there. Out |
| The same, and the runner is much faster or the ball is slow | Too little time in hand. The pitcher goes to first, as now |
| The same, and the throw is wide | The near man comes off the bag. Safe |
| The ball gets by the pitcher | The near man is still going for it |

Then play both 300-game sets before and after. Look at forces by fielder, double plays that the pitcher starts, and runs. Look at the pitcher's share again **before** anyone changes the 0.7 s. That number was fitted when he had to wait for the far man, so it can be too high or too low afterwards. Do not tune it to close the gap.

**Smallest thing to record.** One line in `holder_act` would keep his table when he gets the ball. Then the normal report could show the first decision without a changed copy:

```rust
self.trace_choice(by, "weigh", best.map_or(0, |i| options[i].base), false, best, &options);
```

The 80 two-out feeds from shortstop to second baseman stay the starting group for the [first physical play](#recommendation-the-first-physical-play-at-second).

### Checks and limits

- All 600 exhibitions (160,639 pitches) and all 300 average-team games (84,146 pitches) were played again with recording and traces off, with the report at `a0a98cd9`. Every fact, event, call, log and digest was the same. The game code has not changed since. The present report gives the same lines for every feed in all 900 games, and 40 exhibitions and 20 average-team games were checked again with recording and traces off.
- The fielders' tables have 6,616 rows with a chosen play, exhibitions and average teams together. The report works out the choice from the trace and only then compares it. It gives the game's play on **6,601**. On **15** it is unresolved. It gives another play on none. On 6,032 of the 6,601 the two-out rule made no difference. On 566 it did and a `decide` row names it. On 3 it is inferred.
- **How strong is that?** On a `decide` row the settled base comes from the game's own record, so it is not an independent check. But the rule can also be worked out without that name on 856 of the 957 such rows. It gives the named base on all 856. On the other 101 a soft toss can change the sum, and the trace does not hold its cost.
- Twenty-four [tests](../sim/crates/bb_game/tests/second_base_chances.rs) cover the labels, with controlled inputs. One plays three games with and without the traces. Another follows the force through the rules in three games and checks what ended it each time.
- The tables at the moment he gets the ball come from a changed copy that only writes more lines. It is not in this branch. Each ball ended the same way as in the real game.
- MLB counts are from [Retrosheet](https://www.retrosheet.org/game.htm) play files ([Chadwick copy](https://github.com/chadwickbureau/retrosheet)) with the repository's [parser](../analysis/retrosheet/runners_on_bip.py). The information used here was obtained free of charge from and is copyrighted by Retrosheet. The cover man on the 396 pitcher balls is from the [MLB Stats API](https://statsapi.mlb.com/api/v1/schedule?sportId=1&season=2026&gameType=R).

### What the reviews changed

**The first review.** [Codex's review](https://github.com/npatricksmith-oss/3d-baseball/pull/1134#issuecomment-8286939277) of `5b6a6835` found four errors in this report. All four were real. The plays, the forces and the outs are the same as before. 600 exhibitions, no bunts, as counted at `a0a98cd9`:

| | Before | After |
| --- | ---: | ---: |
| Balls with a throw to second in his table, fewer than two out | 1,710 of 2,061 | **1,876** of 2,061 |
| Of those, more than 0.02 s to wait for the cover man | 77 | **187** |
| Median of those waits | 0.34 s | **0.53 s** |
| Error of his estimate of the out, 90% | +0.11 s, called “when he let go” | +0.11 s when he commits, **+0.05 s** when he lets go |
| Pitcher's caution said no | 46 | 46 |
| Two-out rule sent him to first | 4 | 4 |
| Two-out rule sent him to second | Not counted | **195** |
| Cover man at the bag before the force ended | | **8 fewer**. Able to take a throw: 1 fewer |
| Other times of the cover man | | 0.017 s later |

In the average-team games one label changed. A second baseman ran for second and tagged the runner on the way. He did not pass up second.

**The second review.** [Codex's re-review](https://github.com/npatricksmith-oss/3d-baseball/pull/1134#issuecomment-8288021311) of `a0a98cd9` found that the report tried one explanation after another until one fitted. With 0.24 s in hand at first, it credited a two-out choice that the live rule cannot make. That was real. A test now has that case. The cover man now comes only from a throw for this force, and each cutoff uses the number before rounding.

| | Before | After |
| --- | ---: | ---: |
| Two-out rule changed the play, 600 exhibitions | 4 to first, 195 to second | 4 and **194** with a row that names it, **11 unresolved** |
| The same, 300 average-team games | 0 and 87 | 0 and **83** with a row, **3 inferred**, **2 unresolved** |
| Rows where the report gives the game's play | 6,616 of 6,616, fitted | **6,601** worked out first, **15 unresolved** |
| More than 0.02 s to wait for the cover man | 187 | **189** |
| Throws in the 95–99% group, commits and lets go | 337 and 412 | **349 and 419** |
| Average teams, far man covers for the pitcher | 0 of 36 | 0 of **37** |
| Balls with a cover man but no throw for this force | 7 in 900 games | **0** |

No other count in this study moved. The feeds, the outs and the reasons he passed up second are the same.

**The third review.** [Codex's review](https://github.com/npatricksmith-oss/3d-baseball/pull/1134#issuecomment-8288994774) of `37a4bf65` found two wrong labels. Both were real.

- **The 1.1 s line.** 66 ticks are 1.1 s, but the difference of the two clock times was 1.0999999999999994. So a ball on the line counted as “before 1.1 s”. The report now counts ticks.
- **The end of the force.** When the batter is out first, the runner from first is forced no more. The report looked only at the runner. It now reads the force from the rules after each fact, in order. Within a tick, the man with the ball tags and throws before the runners move.

| | Before | After |
| --- | ---: | ---: |
| Average teams, far man covers for the pitcher | 0 of 37 | 0 of **36** |
| Exhibitions, far man can take a throw while the force is on, same kind of ball | 43 of 44 | **18** of 44 |
| Average teams, the same | 37 of 37 | **6** of 36 |
| Balls with a new label, 900 games | | **4** of 5,714 |
| Average teams, throws to second for the force, no bunts | 731 | **730** |

The four balls are exhibitions 113 (pitch 92), 286 (383) and 503 (130), and average-team game 62 (230). On each one the force was already over. In the last one the catcher had tagged the batter out and then threw to second. That throw was not for the force. No rate of forces, outs or reasons in this study moved.

## Run it again

From `sim/`. The [report](../sim/crates/bb_game/examples/second_base_force/main.rs) changes nothing in the game.

```sh
# All counts. About eight minutes on four cores; use --games 40 for a quick look.
cargo run --locked --release -p bb_game --example second_base_force -- --seed 0 --games 600 --rows /tmp/second.jsonl --chances /tmp/chances.jsonl

# The same counts for average teams, the test in #769.
cargo run --locked --release -p bb_game --example second_base_force -- --seed 0 --games 300 --average

# One play, with every fact and what the rules did with it.
cargo run --locked --release -p bb_game --example second_base_force -- --seed 102 --games 1 --show 216

# Play each game again with recording and traces off, and compare.
cargo run --locked --release -p bb_game --example second_base_force -- --seed 0 --games 40 --verify
```

`--rows` writes one line for each try. `--chances` writes one line for each ground ball with a runner on first, with his choice and his estimates. Each time has its `basis` and its source. An unknown time is `null`. Pitch numbers start at 1, as in the viewer. To watch a game, run `npm run export -- 102 --whole-game` and then `npx vite` in `threejs/`, and choose “Pitch 216”.

**Watching does not change the games.** All 600 games were played again with recording and traces off, as [the checks](#checks-and-limits) say. Every fact, event, call, log and digest was the same. The report also judges each play's facts again on a copy of the rules state, and the outs were the same in all of them. (The base named for a later tag is not compared, because the rules also use path samples that `facts` leaves out.)

**Limits of the counts.** These are simulated exhibition teams, except where the text says average teams. The MLB numbers are for context and use a different definition of a try. The report repeats some private numbers from `live.rs`, such as the tick, the 60 cm circle and the 0.7 s rule. If those change, change the report.
