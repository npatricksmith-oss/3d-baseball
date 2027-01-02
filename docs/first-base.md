# Can he catch it and stay on first?

The first baseman judges whether he can safely catch the throw with a foot on first. If he cannot, he comes off the bag to save the throw. To get the batter out he needs control and either a touch of first or a tag on the runner before the runner reaches first.

During a live batted ball, Rust now moves the first baseman and batter-runner from contact. [Inspect the live movement](#1-start-before-the-throw) to see how the receiver responds to each new observation. Choose [physical first-base play](#2-let-the-attempt-change-the-game) before the first pitch to let these movements decide eligible races in a full game.

The [Rust drills](../sim/crates/bb_game/src/live/first_base.rs) start at throw release. The [exhibition comparison](#phase-5--throws-from-exhibition-games) tests those movements on throws from simulated games. Both run separately from the official play. The [Phase 5 plan](#phase-5-implementation-plan) brings the body into the live game under the [six principles for physical play](../PLAN.md#six-principles-for-physical-play).

**[Open the play inspector](play-inspector.md)** to watch the footwork in slow motion, follow estimated weight transfer and judge the race with the ruling hidden. Run `python3 bin/play_inspector.py` from the repository root to build an offline page with the current Rust plays.

## Run the original drills

From `sim/`, run the [example](../sim/crates/bb_game/examples/first_base.rs) to print 28 races. The second command writes a diagnostic trace for inspection. The third checks the movement, contacts and calls alongside the two existing first-base tests.

```sh
cargo run --locked -p bb_game --example first_base
cargo run --locked -p bb_game --example first_base -- --recording > /tmp/first-base.json
cargo test --locked -p bb_game --lib -- body:: first_base:: \
  first_baseman_keeps_his_foot_on_for_a_throw_only_the_stretch_can_reach \
  first_baseman_leaves_for_a_throw_beyond_his_stretch
```

**Read across a row.** “Old reach” applies the live stretch formula at the height and time of the glove crossing. It is a distance comparison only. The full [live baseline](../sim/crates/bb_game/src/live.rs) also moves a fielder and can credit a touch within 60 cm of first. The two baseline throws travel 36 m across the diamond, aimed 1.95 m wide at 36 m/s and 3 m wide at 20 m/s. The experiment uses a left-handed thrower to put the glove toward +Y. A right-handed thrower faces the mirrored throw.

“Offset” measures ball centre to pocket centre when the ball crosses the moving face. If it never crosses near the opening, the miss is measured as the ball passes the glove in X. If the runner deflects the throw, the offset and old reach use the instant it hits him. At control, “Sole gap” measures the shorter distance from either shoe to the raised bag. “With ball on bag” gives the first time possession and a bag touch overlap. Compare that time or the recorded tag with the runner's arrival. A dash means the event never happened in this exercise.

## How the play happens

1. **Read the throw.** After his reaction time the fielder takes one look. He projects the ball from that observation using the existing throw physics. An adjustable sideways error changes the read while the actual ball stays on its flight. He checks whether a planted reach will put the ball in the pocket while keeping clear of the runner. He can leave to chase the throw even if the ball is within arm’s reach.
2. **Move the body.** The [skeleton](../sim/crates/bb_game/src/body.rs) places the feet, lowers the pelvis to accommodate the legs and leans forward or toward the glove side. It bends each knee and elbow within limits. The hand aims for a point it can reach at the end of each step. This keeps the elbow from snapping straight early on an overthrow. A target beyond reach leaves a measurable gap. The glove pocket sits on the forearm axis beyond the wrist.
3. **Test contact.** Rust finds the crossing of the moving glove face between flight samples. Only the front can receive a throw. The current effective radii give a pocket up to 6 cm from centre and a rim out to 12 cm. A rim strike loses speed and deflects. Rust also sweeps the ball against the moving runner until glove contact or the end of free flight. A throw that hits him first deflects and cannot be credited as a catch. A clean miss continues on the original flight. Loose balls can bounce and roll through the runner's arrival. A ball in the pocket travels with the hand while the glove closes.
4. **Compare touches.** The receiver's sole and the runner's last stride are tested against the raised, rotated square. Rust refines lift and return times between samples. The [rules adapter](../sim/crates/bb_game/src/live/first_base/ruling.rs) sends bag touches and controlled tags in time order to the game's rules engine. On equal times the runner touches first. When players collide, this comparison describes who got there first. The drill does not rule on obstruction or interference.
5. **Inspect the evidence.** The trace samples the completed motion at 120 Hz and includes the event times. Coordinates are metres relative to first, +Z up. Times are seconds from release. Sampling can be skipped or repeated in any order. The call has no role in positioning the joints, glove or ball.

## Phase 2 · Footwork and recovery

The straddle and tap come from ZONED Sports Academy’s [How to teach first base footwork](https://www.youtube.com/watch?v=J_pHQeIWgsM). Compare these moments with the right-handed throws in the inspector.

| Video | What to watch | Rust drill |
| --- | --- | --- |
| [0:30–0:39](https://www.youtube.com/watch?v=J_pHQeIWgsM&t=30s) | Both heels set near corners, ready to move either way. | Both soles start on the dirt along the infield edges. The receiver picks his setup before reading the throw. |
| [0:45–0:49](https://www.youtube.com/watch?v=J_pHQeIWgsM&t=45s) | The right foot taps toward the middle, then the left strides forward. | A straight throw keeps the pivot near the middle of the infield side. |
| [0:51–0:54](https://www.youtube.com/watch?v=J_pHQeIWgsM&t=51s) and [1:15–1:16](https://www.youtube.com/watch?v=J_pHQeIWgsM&t=75s) | The right foot replaces toward the left heel as the left foot strides out to the glove side. | A wider read moves the tap toward the lead heel. The pivot takes the load before the lead foot swings. A left-handed thrower mirrors the exchange. |
| [1:00–1:08](https://www.youtube.com/watch?v=J_pHQeIWgsM&t=60s) | The small tap leaves room for the runner. | The pivot holds the infield side. The runner aims for the outside half of first. |

The first coach demonstrates the sequence without a ball. In the Athletics’ [Skills Lesson: First Base Footwork](https://www.youtube.com/watch?v=fAiEyJOaRbg), Bobby Crosby shows two valid starts ([0:10–0:23](https://www.youtube.com/watch?v=fAiEyJOaRbg&t=10s)). The drill supports both. With `Setup::OnBag`, the throwing-side foot starts on first and the glove-side foot can stride directly. With `Setup::Straddle`, the receiver can choose his pivot after reading the throw.

[Crosby recommends waiting until about halfway](https://www.youtube.com/watch?v=fAiEyJOaRbg&t=53s) before striding to a routine throw. In the [glove-side example at 1:04](https://www.youtube.com/watch?v=fAiEyJOaRbg&t=64s), the ball enters the pocket as the lead foot settles. This is a coaching cue. The example uses a short toss and cannot establish exact times for a throw across the diamond. In the inspector, **Ball halfway** marks half the horizontal distance from release to the receiving plane. It is a diagnostic. A badly wide throw can require an earlier step to chase it down.

- **Timing.** The [footwork model](../sim/crates/bb_game/src/live/first_base/footwork.rs) uses the predicted flight to plan for the ball to arrive 94% of the way through the last stride, while the hand is still moving. When time allows, the receiver lowers his hips and presents his glove with both feet down before stepping. A rushed read still costs the full movement time. The planner extrapolates the runner’s current approach. It cannot see the actual crossing, a later collision or the final arrival.
- **Reach.** A tap and a stride share a single weight transfer. On a shuffle away from the runner’s lane the receiver takes a shorter first step, shuffles off first and opens his stance again if needed. Rust tests the instantaneous shoe and pocket positions even when the ball gets there mid-step.
- **Support.** The [centre of mass estimate](../sim/crates/bb_game/src/body/balance.rs) weights the moving body segments using de Leva's mass fractions. At rest the projection along the line between the feet gives a weight split. Each step allows time to unload the moving foot, gives it zero load in the air and transfers weight back after landing. The support bar shows this planned split. The bag check uses the sole geometry independently.
- **Travel.** The pelvis moves even while both shoes are down. The knees flex through the stride and the pelvis compensates for the moving limbs. A smooth lateral transfer of distance `d` over time `T` has planned peak speed `1.5 d/T` and peak acceleration `6 d/T²`. Each player's speed and lateral acceleration constrain this time. Lateral acceleration represents available force per unit of body mass.
- **Rate limits.** The duration also allows time for the shoe to swing and for both elbows and knees to bend. Rust samples joint angles over 256 intervals along the intended movement and subdivides changing intervals near full extension into 64 parts. It budgets 5% more than the minimum time needed to keep the sampled angular rates within their limits. These are sampled estimates. They do not establish a continuous speed bound.
- **Recovery.** When the glove closes, the fielder finishes the stride already under way, plants and brakes. A stride begun during closure counts as committed. After both control and completion of that stride he takes 60 ms to prepare to push back. He regains a balanced stance while keeping the pivot on first. A miss also completes the committed stride. A subsequent pickup is outside the drill.

## Phase 3 · Reach, glove and runner

**Straight throws.** The old plan aimed every receive 40 cm in front of first. On a straight throw this could pull the mitt back even as the lead foot stepped out. The receiver now estimates width at that reference point, tries a forward stride and looks for the first point on his predicted flight within 95% of his shoulder-to-pocket reach. Stepping out, moving the hips and pitching the trunk forward bring the shoulder closer to the thrower. Wider reads trade forward distance for lateral travel. If a forward reach would put the throw too high or too far to the side, he takes a shorter step and can still shuffle. An inaccurate read or a late start can still leave the glove short.

**Glove direction.** The [wrist model](../sim/crates/bb_game/src/live/first_base/glove.rs) turns the opening toward the expected incoming velocity after the read. The pocket stays attached to the arm. A signed presentation error turns the opening toward the glove side when positive. Try the same throw with a 3 cm read error and three different glove angles. The face can receive the ball, deflect it off the curved rim or let it pass. A ball moving away from the lip gets no impulse. The rim response includes the translation and rotation of the glove at impact.

## Phase 4 · Two players at first

**Judge the planted catch.** The [receiver’s decision](../sim/crates/bb_game/src/live/first_base/footwork/line.rs) uses the observed throw, the runner’s approach and the receiver’s own body and movement limits. He tries a timed stretch in his prediction. Can he get the ball in the pocket with a sole on the bag at entry and closure? Will the ball get past the runner? Can he keep his body and mitt clear while he waits, reaches and pulls back as the runner approaches first? He allows an estimated centimetre of clearance during the reach. He can misread the flight or turn the glove poorly. A late pivot can also mean he receives the ball before his first foot lands.

**Come off the bag.** In this drill the right-hander’s glove-side throw can cross the runner’s lane. If the stretch falls short or looks unsafe he tries to cut it off down the line on the infield side. Both feet have to move. The charge accelerates for half the transfer and brakes for half, with planned peaks of `2 d/T` and `4 d/T²`. The running step uses his speed limit for shoe travel. A left-hander’s glove-side chase takes him toward the infield, where he can shuffle and try to get back to first.

**Try a tag.** After securing the ball and completing the charge he can swipe back toward the passing runner. He estimates when the runner will pass the mitt and allows time to extend the arm. With a distant runner he waits to begin the swipe. Rust sweeps the [closed glove](../sim/crates/bb_game/src/live/first_base/tag.rs) against the runner’s moving body, using the 12 cm rim as an estimated radius. It records the first contact before first and lets the arm give on contact. An attempted swipe can miss. A loose ball, an empty glove or a tag at the instant the runner arrives cannot earn an out.

**Follow the feet up to the hips.** The previous runner was one shoe and only he reacted. The [running stride](../sim/crates/bb_game/src/body/running.rs) now alternates support and flight. Each planted sole stays fixed. The pelvis has to be within reach of both ankles. The knees bend to fit, the shoulders turn and the arms swing opposite the legs. The left shoe aims 13 cm outside the centre of first. The extra approach width tapers away over the final 1.25 m of each foot's path.

**Find the first contact.** Rust checks both shoe boxes against each other and the other player's shins. It also tests 13 rounded segments per body, including the head, torso, limbs and pelvis. The [contact search](../sim/crates/bb_game/src/live/first_base/impact.rs) advances in smaller intervals as the players close, then refines the first touch independently of the inspector's frame rate. A raised toe can reach a shin before the two arms meet. A shoulder can reach the runner while all four shoes remain clear.

**React on both sides.** The closing speed along the contact normal and both masses give an estimated impulse. The same impulse affects the two players in opposite directions. Its effect depends on the part struck and whether the receiver has both feet down. The trunk carries the arm and glove with it. Contact before the throw arrives can change a reach. Contact after a catch can delay the return. The [runner](../sim/crates/bb_game/src/live/first_base/runner.rs) checks his stride, braces and pushes off again as the receiver clears the lane. He carries the hips forward under the tilting trunk where space permits. Rust tests this transfer against both players every 3 ms through the plant and shortens it when a leg or arm blocks the motion. Each player has a separate time to recover. Rust compares the resulting touches with the ruling still unknown.

Plays 18–25 and 28 deliberately disable the safety read (`protect_lane: false`) to test collisions on the original route. The other plays use the receiver’s judgment. Play numbers never enter his decision.

| Compare | What to look for |
| --- | --- |
| 10 and 13 | The right-handed receiver reaches forward on a straight throw and sideways on a wider one. Both give the runner room. |
| 11 and 28 | The same throw and runner. In 11 the receiver comes off first and catches it cleanly, but has too little time to tag. In 28 the original stretch puts him in the runner’s way. |
| 11 and 12 | A 9 cm read error changes a catch into a rim strike. He still chooses to leave. |
| 26 and 27 | He secures the same throw off the bag and attempts a swipe. A runner starting 30 cm closer gets past the glove. |
| 13 and 22 | The throw stays the same. Bringing the approach 21 cm closer puts the runner in the receiver's path before the catch. |
| 22 and 23 | Increasing the runner's mass from 85 to 104 kg leaves the approach and contact instant unchanged. Compare the two trunk deflections and the recovery times. |
| 18–20 | A tall receiver chasing the throw meets a fast runner. Check which part touches first as the read and setup change. |
| 21, 24 and 25 | Compare a ball striking the runner with a throw that gets through. In 25 a faster runner starts farther back with the same scheduled arrival. Watch the receiver secure the ball off first, make contact and return. |

## Phase 5 implementation plan

**Movement and rulings run inside the existing Rust game.** All games move the bodies. Games with physical receiving enabled use them to decide the initial race. Follow the first baseman and batter-runner from contact through the attempt and its consequences. [Step 3](#3-verify-the-live-play-and-its-recording) shows the same race in the regular Three.js viewer and the offline inspector. Step 4 extends the range of physical plays.

### 1. Start before the throw

**Implemented in live Rust play.** The [two bodies](../sim/crates/bb_game/src/live/first_base_motion.rs) start at bat contact on the same field and 60 Hz clock as the game. Each follows the existing player’s movement, including a charge already under way. The batter starts in his box. There is no restart at release, run of the drill or scheduled time to step on first.

**What the receiver knows.** His [live read](../sim/crates/bb_game/src/live/bag_throw.rs) starts after his reaction delay. It weights his noisy observation against typical throws, including an estimate of the incoming direction. The same observation informs his route and his [reach](../sim/crates/bb_game/src/body/receiver.rs). A look at time `t` guides the arm over the next interval. When a force expires during the throw he keeps his latest aim through that flight. The recording, future ball positions and rulings supply no input to his aim.

- The active batting slot and first-base position resolve to individual players after substitutions. Height sets bone and cleat lengths. Throwing hand sets the glove side. Speed, acceleration, agility and reaction already shape the live paths and reads. Handling and mitt skill scale one pair of motor errors held throughout the reach. For supported throws this error affects the aim once. There is no second draw to decide a catch.
- [Footwork](../sim/crates/bb_game/src/body/locomotion.rs) carries heading, stride phase, planted soles, support and braking between ticks. The first baseman normally plants his throwing-side foot and leads with the other. On a backhand he can reverse the choice to keep the nearer foot at first. A new aim can redirect a swinging foot within its speed limit. The runner adjusts cadence toward the foul half of first. A raised foot must clear the bag. The pelvis lowers to keep both legs connected. Turning the torso carries the arm with it, then the shoulder, elbow and wrist adjust within their own speed limits.
- **Estimates and limits.** The initial stance at bat contact assumes two planted feet even for a pre-contact charge. Arm scale is 1 until the roster supplies wingspan. Step timing, support shares, turn speeds and the depth of the receiving target are estimates. The roster supplies mass, with 96 kg for average players. Its effect on player impacts remains in the drill until collisions are resolved live. Paths still come from the existing movement code. Other covering players and dives have no dedicated live receiving pose here.

**Geometry v1.** [Rust](../sim/crates/bb_game/src/body/geometry.rs) defines segment lengths, joint limits, wrist and ankle offsets, pocket and rim, and the exact contact shapes for this step. A recording includes the [snapshot](../sim/crates/bb_game/examples/first_base/geometry.rs) with the game’s ball radius. The bag is a 457.2 mm square, 76.2 mm high, with sharp edges, centred on first and rotated 45°. The estimated horizontal cleat is 105 mm wide and 94 mm high. Its eight vertices taper the heel and toe. The toe follows the planted foot’s own direction. Rust measures the shortest separation between the solids, including corners. [Three.js](../threejs/physical-geometry.js) builds matching meshes from the snapshot. Outside recorded physical races the viewer keeps its original geometry.

**Run the live check** from the repository root. Choose a new clip filename. The [example](../sim/crates/bb_game/examples/first_base_live.rs) emits a summary row for every throw to first and optionally writes the first three direct races with bases empty after a fair grounded ball. Eligibility uses the situation at release. Add `--variety --limit 30` for a clip of the first occurrence of each contact, tag and ruling combination. This changes only which recordings are written.

```sh
(cd sim && cargo run --locked --release -p bb_game --example first_base_live -- \
  --seed 0 --games 24 --verify --recording /tmp/live-first.jsonl --limit 3) > /tmp/live-throws.jsonl
(cd threejs && BB_FIRST_BASE_LIVE=/tmp/live-first.jsonl node --test physical-geometry.test.js)
```

`PitchStep.first_base_motion` exposes the two profiles, counts and last frame even with recording off. Recording adds a per-tick history for that pitch. The clip file contains one JSON object per line. It uses metres relative to first in the field axes, +Z up, and seconds on the pitch clock. Subtract `release` to align throws. Each frame distinguishes the new `look` from the `steeringTarget` used for that interval. A missing receiver pose gives no contact evidence. After a loose-ball pickup the transfer to the holder is approximate. These files are diagnostic and separate from the saved-game and drill inspector formats.

**Step 1 baseline on exhibition seeds 0–23, before the rules changed.** All 24 games had matching logs, digests, body profiles, tick and read counts and final poses per play with recording on and off. Across 2,102 plays with bodies, the receiver solved all 688,689 ticks. Both players were present before all 393 throws to first. All 242 initial races, including 202 moving starts, used the live receiver’s changing estimates. The 12,310 observations in those races matched the live read times and positions. Other throws remain visible in the report even when a different defender covers first or there is no force read.

The old catch check could end flight well before the pocket. Across the 242 races the median closest sampled ball centre to pocket centre was 1.57 m. This distance covers only ticks still in flight. A throw travels between ticks and can stop at the old reach check. **These distances cannot establish catches or misses.** Step 2 carries the flight to the first physical interaction.

### 2. Let the attempt change the game

**Choose the rules once, before the first pitch.** From `sim/`, run a full game with play-by-play or use the same option on a batch.

```sh
cargo run --locked --release -p bb_cli -- game --seed 0 --physical-first-base --pbp
cargo run --locked --release -p bb_cli -- games --n 300 --seed 0 --physical-first-base
cargo run --locked --release -p bb_cli -- games --n 300 --seed 1000 --physical-first-base
```

The [live export](#1-start-before-the-throw) selects physical receiving for the entire exhibition using `Game::with_physical_first_base()`. The CLI example uses average teams. Both run normal innings and use the same rules whether recording or playing headless. There is one ball, one race and one resulting game state. There is no second simulation deciding the same attempt.

**Rollout.** The launcher, leagues and commands without the option keep the current rules. Turning on the new rules for every game exposed 34 failures in the current viewer tests. Several assume a player will stretch to meet a throw and others exercise new plays later in the game. The [two 300-game sets](metrics-ledger.md#3-the-rows) also showed higher scoring. Before making physical receiving the default, investigate the misses and deflections and check the resulting games and saves. Land the work through a reviewed PR into current `main`. The default can change separately after validation.

**Eligibility at release.** The [live race](../sim/crates/bb_game/src/live/first_base_race.rs) applies to the first throw on a fair grounded ball with no other runners at the pitch. The batter must still be forced to first, the throw must be direct to the first baseman and both bodies must exist. The thrower has already chosen where and how hard to throw. Eligibility does not depend on the receiver being set, how good his read is or what will happen.

1. **Move toward the estimate.** Once he reacts, the first baseman compares the ball he sees with where his earlier read put it. He uses up to 100 ms of noisy observations to refine his estimate of velocity [E]. He aims ahead of his chest, brings his gloved shoulder toward the line, carries his free arm outside and can lean either way. On low throws he opens the lead knee, sinks up to 24% of his height at 0.85 statures per second and can bend up to 55° at the hips [E]. For a throw above his standing reach he can load for 180 ms and jump up to 20% of his height [E]. He needs time, two planted feet and a stationary start. Gravity determines the flight. He loses the touch until he lands.
2. **Find first contact.** The [sweep](../sim/crates/bb_game/src/live/first_base_contact.rs) follows the curved ball path through the physics samples between game ticks. It tests the moving glove face, both bodies and cleats. For a predicted short hop he can reach in front of the bounce or let the ball come up. His prediction assumes level dirt. The actual bounce uses the field, spin and surface variation. Rust checks both sides of that bounce even within one tick. Front pocket entry starts 25 ms of closure. The ball moves with the mitt during closure. A missing pose prevents control. A rim or body strike changes the velocity at impact and the loose ball keeps its spin. A clean miss stays on the original path through the receiving area. The old reach allowance and catch roll cannot rescue the throw.
3. **Decide the race.** [Cleat contact intervals](../sim/crates/bb_game/src/live/first_base_touch.rs) replace the 60 cm holder check and the runner’s distance along his route. If the receiver lifts his shoe before control, he needs another touch with possession or a held tag. As he returns he can reach toward the runner he last saw nearby. A tag requires the closed mitt to meet the moving runner. The existing rules engine receives the facts in time order. The runner wins a tie. A runner coming back after running through first must put a foot back on the bag before play settles there.
4. **Keep playing.** After a miss, a backup can intercept the throw, the ball can bounce or go out of play, and fielders and runners can react. A pickup can still lead to an out. The resulting bases, outs and score carry into the next pitch. The first baseman must react before trying a loose-ball pickup. A ball that passed untouched creates no glove muff on its own.

**Where approximations remain.** The sweep follows one airborne rebound from within 15 m of first while the throw is approaching. Long skips, rolls, second bounces and loose-ball pickups use the ordinary fielding model. The pickup point is recorded, but the transfer into a mitt is approximate. A first baseman who recovers the ball must still touch the bag or make a measured tag in this race. Subsequent throws, plays with runners on, other receivers and later legs of an advance retain existing mechanics. During a measured race Rust also checks for [body contact](#when-the-runner-and-first-baseman-meet). A close pass can still leave visible overlap.

**Read the export.** Each release reports `supported` or a reason for exclusion. `race` holds pitch-clock seconds for a played bounce (`hop`), impact, control, the first held bag touch, the runner’s first touch, tag, miss and recovery when present. A clean miss is reported when the original throw ends. `official` times are relative to release. `continuation` lists later actions on the pitch clock, the batter’s actual final base, award, out or run. A blank call on the original throw can be followed by a dead-ball award or another play. Look at the whole pitch. `--verify` checks recording parity, including the physical evidence, logs and game digests.

#### Step 2 results on exhibition seeds 0–23

With recording on and off, all 24 games matched in event logs, digests and physical evidence. Two runs produced identical rows for all 404 throws to first. Both bodies ran in 2,164 plays with 721,667 solved ticks and no missing poses. There were no rules warnings in the throw report. Different outcomes change later situations, so the Step 1 count of 242 eligible races is historical.

Of 404 throws, 208 qualified. The first baseman was still moving at release on 171 of them. The other 196 involved other runners (150), a subsequent throw (33) or a different defender covering (13), counted by the first exclusion at release.

| First interaction | Attempts | Batter out at first | Batter safe |
| --- | ---: | ---: | ---: |
| Pocket, control on the bag | 73 | 73 | 0 |
| Pocket, held touch later | 45 | 44 | 1 |
| Pocket, held tag | 16 | 16 | 0 |
| Pocket, no held touch or tag | 4 | 0 | 4 |
| Rim | 14 | 1 | 13 |
| First baseman’s body | 29 | 3 | 26 |
| Passed untouched | 27 | 4 | 23 |
| **Total** | **208** | **141** | **67** |

**Follow the runner.** Of 70 throws without direct control, 63 were recovered and seven went out of play for awards. The first baseman recovered 59 and another defender recovered four. Three plays included a later throw. Of all 67 safe runners, 40 finished on first, 25 on second including the seven awards, and two on third.

**What to investigate.** For every untouched pass, the pocket was over 10 cm from the player's aim on the incoming sample nearest his mitt. The median gap to his aim was 27.5 cm and the median ball height at that sample was 13.3 cm. On the 29 body strikes, interpolating the collision segments at impact identified 14 forearms, 11 thighs, three lower legs and one torso. The pocket was within 10 cm of the aim on 25 of those 29 strikes at the last incoming sample. Check low-ball receiving, the position of the free arm and whether a leg blocks the intended path. The hand can reach its target while another part of the body meets the throw first. These measurements suggest where to look. They do not establish how many throws should have been caught.

**Check playback.** Export all eligible clips with `--limit 500` in the command above. The [mesh check](play-inspector.md#checking-physical-contact-in-phase-5) agreed on 12,590 touching and 293,746 clear shoe samples across 76,584 frames. One held touch fell entirely between frames. On seed 16, play 98 of `ea48ff74`, the nearest shoe cleared the bag by 7.93 mm and 0.66 mm at the adjacent samples. Rust measured contact 0.88508 s after release, after control at 0.85644 s. A viewer needs the intermediate event to show why the runner was out.

### 3. Verify the live play and its recording

[Export an actual exhibition and inspect it](play-inspector.md#inspect-an-actual-game). With recording enabled, Rust keeps both players’ tick histories and the ball flight used by the live game. Its [read-only sampler](../sim/crates/bb_game/src/live/first_base_motion/playback.rs) adds samples at exact events and a millisecond either side where available. It follows the same joint paths, turning cleats, curved flight and moving pocket as the sweep. At a deflection it keeps both velocities at one point. A later change of direction replaces the unused flight. The players and rules never consult this history.

In the regular viewer the first baseman and batter-runner are drawn as full Model 2 players in uniform (`threejs/physical-athlete.js`), baked once to Rust’s player dimensions and driven strictly by Rust’s joints, sculpted cleats, sculpted first-baseman’s mitt and ball flight without stretching limbs or sliding planted shoes. The existing coloured collision shapes remain available via **Measured shapes** in the first-base panel (or `?measured=1`) as a diagnostic view. Both players are in the park with the other players and the same game ball. The viewer skips its usual reach, base fitting and ball placement for them, and switches back at the next release or end of the measured track. The initial swing, other players and pickup transfers remain outside the measured receiving motion.

#### Picking a low throw and getting back

**Judge the hop.** Previously a distance cutoff picked the reach. It could also send the feet toward the height of the incoming line *under the ground*, even on a ball bouncing up to the knee. Now the first baseman compares two places along his estimate of the throw. He tries to meet it out in front (39% of his height ahead of his hips) or play it on the rise (24–30.5%) [E]. He estimates how soon the rebound will lift the pocket high enough to keep the rim off the ground. A rising ball he can meet farther out gives him room in front of the knee. A shallow skip can still bring the glove back under his shoulder. He prefers the air ball if the mitt fits above the dirt, otherwise he looks for the higher of the two reachable lines. Both choices can be poor. The rebound estimate includes the predicted change of direction and speed. He steps for the height at the glove and can change the read after the bounce. Dirt roughness can still fool him. See [Doug Bernier on picking throws](https://probaseballinsider.com/baseball-instruction/first-base/picking-balls-in-the-dirt/) for clearing a lane beside the body and working up from the dirt.

**Move the shoulder.** Bending at the waist still takes time. For a low pick he also turns the gloved shoulder down toward the ball. On a high reach he lines up that shoulder with the estimated target. His shoulders have width, so leaning straight toward the glove can actually cost height. When judging whether to jump he allows for the arm length spent reaching forward and sideways. He still needs a stationary start and two planted feet. He cannot initiate a jump during closure. If the force ends and he stops getting new reads, the estimated time to the mitt keeps counting down. Glove placement error now scales with how far across his body he still needs to reach after moving, using the same two errors for the whole throw.

**Recover from a wide throw.** The game skips new flight reads while the pocket closes, so the old instruction to turn back in the read routine never ran. The receiver now starts back at the next movement step after entry. He can use the supported stop described [below](#what-informed-the-movement). While stretching he reserves the lead leg for the throw. Once the ball enters the pocket, either foot can step back. For each free shoe he aims at the nearest part of the raised square, leaving half a shoe width inside the edge [E]. This keeps the recovery step independent of which way he turns for a swipe. As in [Bernier’s footwork lesson](https://probaseballinsider.com/baseball-instruction/first-base/first-base-footwork/), a step can move the pivot toward a corner. A planted foot cannot slide to the target. Every return still needs a measured touch or tag with control.

**Leave room for the pick.** A low throw can bring the glove down inside the lead leg. While the free shoe is in the air, the receiver can turn the toe outward up to 35° [E]. He opens less for a higher reach or one outside that shoe. A planted sole stays put. The knee follows the actual foot heading at up to 300°/s [E] and unwinds on the return. This changes the bend between the hip and ankle, keeping both endpoints and bone lengths fixed. Opening the knee alone can put the other thigh in the way.

**Make room for the arm.** When he crouches he can also turn the bent knee about the line between the hip and ankle. Both ends stay fixed. He considers each leg separately and tries the smallest turn that gives the intended arm a gap of 2% of his height [E]. He tries up to 20° each way in 5° steps at up to 240°/s [E]. A straight leg leaves very little room to turn. The foot still has to lift before it can move.

**Choose the elbow position.** When the pocket comes down below 60% of his height, the first baseman checks the intended upper arm and forearm against both thighs and shins. He uses the same joint-to-joint distances and radii as the contact check. With a bent arm he can rotate the elbow about the line from shoulder to pocket. He tries the smallest change first, up to 60° either way in 15° steps, looking for clearance of 1.5% of his height [E]. If no option leaves that much space, he chooses the largest gap. When the read changes, the preferred bend can turn up to 540°/s [E]. The shoulder, elbow and wrist speed limits still govern the trip there. This can keep his elbow away from a knee without changing his intended reach. He can still hit his leg on the way or have no clear option.

**Set for a high or wide throw.** The fair edge gives the runner more room, but moving nearly 23 cm toward the infield on every throw could take the receiver past a high ball or delay a sideways move. He gives up that step as the estimated height goes from 75% to 100% of his height, or the needed shuffle approaches the pivot’s reach. If a new read calls for reversing a slow shuffle, a planted foot permits the same stop as on the return. The next step checks support again. A completed stop can leave floating-point residue in velocity. Speeds below 0.0000000001 m/s count as stationary for the jump. Even a 1 mm/s shuffle keeps him grounded.

**Run through the play.** [The running references](../threejs/MOTION-REFERENCES.md#through-first-and-round-a-base-246) show runners still moving past first even on clear outs. On a routine throw the receiver sets up toward the fair edge of first to leave a lane. A high throw may require him to stay put for a jump. A throw across the runner’s path can still pull him into the lane. When the runner sees the fielder covering inside, he allows time to react, then can move his line up to 17.61 cm toward the foul edge [E]. A late look allows a smaller adjustment. The route charges him for the extra distance and limits his sideways acceleration. After a measured out the batter keeps his speed and stride in Rust. With time to react he eases toward a jog and bears toward foul ground. Past first he slows at the existing overrun rate. After reacting, the receiver can step away while carrying the ball. The two players finish on the same pitch clock even on the third out. The regular actor tracks and both viewers use that motion. A later shoe contact is visible as **Runner shoe on**. It cannot add a rules touch, change the inning or make the batter safe.

#### When the runner and first baseman meet

**Before they touch.** On a low throw to the fair side, the first baseman can shorten a step across the chalk. If the runner is closing on the same spot, he aims along the fair edge and reaches across with his glove. He uses the runner’s last position and speed, along with his own estimate of when the throw will arrive. He still needs time to brake. The runner can lean away up to 12° at 120°/s [E] after a quarter second to react. The shoulders, arms and head turn about the hips. As one shoulder dips, he holds that arm slightly out from his side. It takes up one fifth of the lean angle at the shoulder [E] so his forearm can pass his rising thigh. The lean leaves his cleats where the stride put them.

**Why the runner keeps his line.** A wider route tested during development left room for the inside foot. When the outside foot came down first, his usual stride could take him right past the bag. In game 2, pitch 100, he missed by 81 mm and the first baseman got back with the ball when the batter was already 7.33 m past first. We dropped that route. The [stride test](../sim/crates/bb_game/src/live/first_base_motion/run_through.rs) varies speed and height and checks that either shoe has chances to land on first.

**Coming back to first.** The middle of the bag used to be the target on every return. On the home side of first, that could put both men in the same lane. The receiver now estimates how soon the runner will draw level, using the runner’s latest speed and the distance between them along the line. With 0.9 to 0.6 seconds left [E] he shifts his aim toward a stance with the near hip above the fair edge. If he is still wide on the foul side with less than 0.3 seconds to spare [E], he aims for the bag without asking for the extra step across. When a teammate has the ball, a player covering first can also give the runner space to walk back after an overrun.

**On contact.** At each 60 Hz step [Rust](../sim/crates/bb_game/src/live/first_base_motion/run_through/contact.rs) checks the 13 rounded parts on each player using the same joints and radii used to test the ball. A closing contact changes both players’ motion. A brush with the forearm or shin transfers less momentum than a torso check. For several contacts on the same tick, use the strongest one. The horizontal impulse uses both masses and their relative speed along the contact normal. The weights for each part are estimates [E]. The runner can lose speed and move sideways. He has to work his way back toward his line. A collision alone gives neither player a touch, tag or out.

**After an out.** The runner and fielder estimate which side they can pass on from their current movement. The fielder allows for his stopping distance. A runner who already saw the fielder can steer around him while still reacting to the call. The [running and coaching references](#what-informed-the-movement) inform these choices. The contact response continues while they slow down.

**Turning on a loose ball.** If he sprinted straight to first and decided at the bag to take second, the old path could turn him 90° in one step. Even before a shoe lands, Rust now carries his position, heading and speed into the [same turn](../sim/crates/bb_game/src/live/overthrow.rs) used for a late start from past first. When the step spans the middle of first, Rust keeps the distance already run past the centre. Clipping the step at the bag could briefly cut the recorded speed in half. A player already rounding first keeps his planned route. One timing estimate still differs from the movement. At the bag a runner deciding whether to take second can credit himself with his full sprint speed toward second, even though his next steps still have to turn. The effect on his decisions has not been measured.

**Limits.** The response uses the players’ ground velocities and continues between running steps and into a straight overrun. It pauses during a planned vertical jump, whose takeoff spot stays fixed. It omits their mitts and cleats. The two players can still meet between ticks, and a swinging arm can pass through a leg. A push changes velocity going forward. It cannot undo an overlap that already happened. The [playback check](play-inspector.md#measure-body-clearance) looks between ticks as well.

#### Walking back to first

The runner’s speed stays positive on the walk back. It now acts **toward** the bag in a collision. Rust checks the preceding poses and relative motion. A closing contact pushes the two players in opposite directions according to their masses. A separating pair receives no second push. A receiver checked near his covering mark brakes from that velocity instead of stopping instantly at the mark. The shoe sweep then measures the new step. This response can slow an impact and still leave the legs intersecting.

If the runner commits to second as he crosses first, he carries the entire stride into the turn even if neither shoe has touched yet. If he changes his mind and runs back to first, the open-field route already includes any outside lane and lateral deflection. Both offsets end at bag centre. While the physical race is active, only the shoe sweep reports a touch. For a force or tag, Rust interpolates the runner and receiver positions at the instant of the out from the same two live frames, including with recording off.

**[Watch the walk back at quarter speed](media/motion/1133-first-base-return.mp4)** in Broadcast, Side and Cleats. In exhibition 16, pitch 6, the runner and first baseman match `7d96ba84` through 10.333577 s. The runner’s right shin meets the receiver’s left. The runner slows from 2.479 to 2.278 and then 2.105 m/s over the next two steps. The receiver starts at rest and moves 21.0 mm by the time the shoe returns. The first touch at 4.626210 s, safe call and return at 10.433577 s are unchanged.

**Remaining contact.** The deepest shin overlap was 121.2 mm at 10.357188 s before and 121.5 mm at 10.359569 s after. The impulse changes the players’ movement but does not stop a swinging lower leg from passing through another. Both builds had four overlapping ticks after the safe touch. From 10.10 s through the return, all 396 viewer distances agreed with Rust across 44 samples, with no sole translation over 116 consecutive planted intervals. A stationary sole can coexist with a shin collision.

**Rechecking the exhibitions.** In all 240 matched races in exhibitions 0–23, the flight samples and event times matched `7d96ba84`. There were 222 outs and 18 safe calls in both builds. The only differing physical frames were on the walk back in 16/6. The thigh overlap in 10/208 remains 171.6 mm at 5.015398 s. Both viewers agreed on 2,569 events and the mesh check passed all 95,373 distance comparisons. The late decision and the return from a turn are covered separately by Rust fixtures. Keep the [closing and separating shin checks](../sim/crates/bb_game/src/live/tests/first_base_race_tests.rs) and the [between-tick viewer check](../threejs/first-base-gaps.test.js) when moving contact handling to other bases.

The last part of the clip shows the [three changed touches in the 600 calibration games](calibration/2027-01-01-first-base-receiving.md#three-turns-past-first). In each case the runner turns toward second and misses first. The viewer reports “No call on this attempt” when the ruling is revealed. No out changed.

#### A missed bag and a turn back

**The force at first.** Once a runner is more than 0.8 m along the path to second, ordinary running and tag checks take over. If he missed first, the game still checks both players’ shoes on the original play. The runner can correct the miss before the first baseman puts him out. The force requires control and a shoe on the bag. A later throw ends these checks.

In the [isolated catch test](../sim/crates/bb_game/src/live/tests/first_base_race_tests.rs) the receiver controls the ball at 2.533070 s with both shoes clear. His left shoe lands at 2.550000 s. With the runner 0.79 m past first and no runner touch, both builds record a force out. At 0.81 m, `94d821f1` lost the contact. The revised build records the same force at 2.550000 s. There is no force if the runner touched first earlier or the receiver stays clear. Both recording settings give the same results.

**Correcting a miss.** In the [review case](https://github.com/npatricksmith-oss/3d-baseball/pull/1133#issuecomment-8294674040), the runner turns back after going 1.2 m toward second. Both players approach first at 2.5 m/s. With the first baseman starting 1.9 m away, the runner touches at 2.866667 s and the first baseman at 3.028964 s. `4a54e279` missed the runner’s touch and called him out. The game now sends both touches in order and he’s safe. When his body reaches the center of the bag, the game counts no extra touch.

Starting the first baseman 1.7 m away gives him the out at 2.833333 s. In a separate test both shoes land at 2.550000 s and the runner wins the tie. A throw before the runner touches leaves the return to ordinary running. A throw after his shoe lands preserves that touch even if he is still coming to a stop. Both the direct return and the return along the base path give one arrival with recording on and off.

**Turning back in open ground.** A runner who starts toward second and turns back has a position and velocity on the field even while his path coordinate stays beyond first. A closing shin contact now changes that velocity and the receiver’s before their next steps. The same test setup uses two 96 kg players. A 22.68 N·s impulse slows the returning runner from 2.500 to 2.264 m/s and moves the receiver from rest to 0.236 m/s. Previously both speeds stayed unchanged. When the players are separating the impulse is zero.

#### Low throws and close passes at first

[Watch the six plays](media/motion/1133-first-base-picks.mp4) at quarter speed. The top panel shows `52906c1a`. The lower panel shows `cdcfdcf6`. Both use the regular Three.js viewer with the ruling hidden. The captions identify the calls after the footage was checked. Pitch numbers start at one in the viewer.

| Video | Game and pitch | What to watch |
| --- | --- | --- |
| 0:00 | 1, pitch 47 | At 4.041261 s the glove forearm went 54 mm into the thigh. Now it clears by 11 mm. Both builds have control and the out at 4.221752 s. |
| 0:06 | 7, pitch 181 | The earlier throw struck the shin at 3.708256 s. Now it enters the pocket at 3.697853 s, stays there through control at 3.722853 s and the right shoe gets back at 3.861157 s. Safe becomes out. |
| 0:11.2 | 10, pitch 42 | He catches it before the old bounce at 4.471264 s. The out moves from 4.640903 to 4.469062 s. By 4.757569 s, 32 cm of torso overlap becomes 53 cm of clear space. |
| 0:18 | 0, pitch 257 | Both outs stand. At 4.582504 s the torsos had overlapped by 270 mm. They are now 560 mm apart. The retired runner goes around the bag. |
| 0:24.9 | 66, pitch 67 | Both outs are at 4.320506 s. Compare the recorded bodies with the visible surfaces at 4.503839 s. The side view can hide the intersection behind the hip. |
| 0:32.5 | 18, pitch 86 | A lost catch. Both balls bounce at 4.157982 s. The earlier glove closed at 4.245701 s. The new attempt hits the rim at 4.187460 s. Both runners reach first safely at 4.366857 s. In the new game the batter is later tagged at second. |

**[Watch the runner’s speed](media/motion/1133-first-base-speed.mp4)** in the final play. On three consecutive intervals, each 1/60 s, his measured horizontal speed went from 8.88 to 2.52 to 11.49 m/s. The revised path gives 8.89, 8.68 and 8.90 m/s. The shoe touch at first stays at the same time. A runner already out can pass without stepping on the bag. A runner who still needs the touch can miss and have to return.

**Rust and the visible surfaces.** On game 66 at 4.503839 s the rounded torsos overlapped by 17.984 mm and the visible triangles by 17.550 mm. The revised bodies are 177.065 mm clear and the triangles are 178.059 mm clear on the same line. The smallest torso gap over the revised run after the out is 158.980 mm. Checking all 169 pairs gives 51.978 mm at the hips. These measurements exclude shoes and mitts.

**Checks on the six plays.** The same players and 640 shared incoming flight samples matched before the first intervention. The two builds supplied 536 recorded frames across the review windows. All 4,824 measured surface distances agreed with the inspector. There was no sole translation in 659 pairs of consecutive planted positions. The [wider check](play-inspector.md#measure-body-clearance) looks beyond the moments selected for film.

#### Exhibition results at `cdcfdcf6`

**The forearm still crosses the knee while he gets ready.** On eight of twelve throws that actually bounced, the first baseman's glove forearm crossed a thigh or shin. All eight reached their deepest overlap **before** the ball hit dirt, 77–959 ms early. Seven ended in a catch. In game 16, pitch 52, the left forearm reached 134 mm inside the left thigh at 4.037862 s, about half a second before the hop. Check the descent of the arm as well as where the pocket ends up.

**A matched short hop.** Game 16, pitch 52 has no matching earlier attempt. In game 15, pitch 3 the same 136 incoming flight samples and player dimensions match. A finer check between ticks puts the maximum forearm overlap at 129.4 mm in both versions, at 4.703432 s before and 4.635230 s after. At that second instant the revised visible triangles overlap by 129.2 mm along the same line. From the bounce through control, the minimum gap improved from 19.0 to 31.4 mm. Control came 29.8 ms after the runner's touch before and 27.8 ms after it in the revision. The runner was safe both times.

We ran the same 24 exhibition seeds (0–23) with roster players. Of 393 throws to first, 114 had other runners, 25 came after another throw and 14 went to a different covering player. Of the 240 eligible throws, 199 found the first baseman moving at release. The defense made 221 forces and one tag. There were 225 direct catches, 176 with a shoe on first at control. On the twelve bounced throws there were ten catches and seven outs. See the [separate 600-game comparison](calibration/2027-01-01-first-base-receiving.md) for average fielders and throw classes.

| Plays with an overlap | Before `52906c1a` | After `cdcfdcf6` |
| --- | ---: | ---: |
| Glove forearm against own leg through control, impact or miss | 24/233 | 20/240 |
| Same, deeper than 5 cm | 14/233 | 14/240 |
| Same, on balls that bounced, any depth | 9/13 | 8/12 |
| Runner's own arm against leg across the full track | 0/233 | 0/240 |
| Any part of one player against the other through the call | 12/233 | 9/240 |
| Torso against torso through the call | 6/233 | 0/240 |
| Any part against the other player after an out | 34/214 | 5/222 |
| Torso against torso after an out | 10/214 | 0/222 |
| Any part against the other player after a safe touch | 7/19 | 5/18 |
| Torso against torso after a safe touch | 4/19 | 3/18 |

The [clearance report](play-inspector.md#measure-body-clearance) checks the 13 rounded parts of each player, excluding mitts and cleats. It includes event frames and samples gaps of up to 0.2 ms near possible contact. This finds one more torso intersection in the earlier races than the older tick count below. An overlap can span the call. On regular ticks alone, the glove forearm crossed a leg 172 times in 14,878 samples before and 79 in 15,265 after. The deepest overlap rose from 130 to 134 mm.

**Compare the same races.** Matching by game, pitch, receiver and release within one microsecond gave 220 pairs. Player overlaps through the call went from 12 to eight, torso overlaps from six to zero and glove forearm overlaps through the attempt from 24 to 18. On 200 outs common to both builds, player overlaps after the out went from 31 to three. Four safe calls became outs (0/28, 7/181, 9/242 and 10/292). The players still intersect in 0/28 and the forearm crosses a leg in 9/242 and 10/292. In 16/6 a held tag became a rim strike and a safe touch at 4.626210 s. A changed play can add or remove later races.

**Where bodies still cross.** In 10/208 the tag at 4.989362 s beats the runner's shoe by 8 ms. At that instant the torsos went from 256 mm of overlap to 127 mm of clearance, but the left thighs went from 47 mm to 112 mm of overlap. They reach 172 mm of overlap 26 ms later. In 14/26 the runner passes a jumping first baseman and their torsos overlap by 153 mm after a safe touch. The other two torso crossings after a safe call are 11/119 and 20/57. The current approach also uses the runner's choice of an outside lane as a cue for the first baseman. He can get that cue before the runner moves sideways.

**Running and replay.** All 222 retired batters passed first and stopped, a median 5.685 m beyond the bag. Their median crossing speed was 6.93 m/s. None of 74,026 pairs of consecutive planted positions showed a sliding sole. Recording on and off gave identical play across 2,193 plays with bodies and 744,811 ticks, with no missing poses. Both viewers passed checks on 2,569 events. The visible shoes agreed with Rust on 16,729 contacts and 362,811 clear positions. A [second throw in 18/86](play-inspector.md#path-to-a-whole-game) exposed an early movement of the held ball in playback. The viewer now follows the pocket up to the release.

#### Seven throws before and after

[Watch at quarter speed](media/motion/1133-first-base-comparison.mp4). The top view shows `4c9c1deb`, the bottom `6338e1e7`. Both use the regular Three.js viewer. The pictures follow the same pitch clock, with pauses at the labelled instants. In the first example, the upper picture holds the last frame once its recording ends at 4.778079 s. The incoming ball matched in all 846 shared flight samples across these seven throws. The two views agreed with Rust within 0.0001 mm on 5,265 measured distances. None of the 583 consecutive pairs of planted sole positions in the selected windows moved. Times below use the pitch clock, and pitch numbers start at one.

| Video | Exhibition | What to watch |
| --- | --- | --- |
| 0:00 and 0:03.6 | 1, top 7, pitch 157 | Control changes by just 19 microseconds, from 4.026422 to 4.026441 s. The return to first is 196 ms quicker (4.457321 → 4.261412 s). The old track leaves the runner’s hips 3.05 m short. Now the runner touches at 4.794746 s and continues past the bag. |
| 0:08.1 | 66, bottom 8, pitch 239 | A rim strike becomes a pocket catch. He controls the throw with a shoe on first at 3.864729 s. |
| 0:11.7 | 0, bottom 6, pitch 185 | Both jump to catch a throw 2.53 m high. The return to first is 33 ms later (4.300009 → 4.333342 s). Both beat the runner. |
| 0:15.9 | 6, bottom 9, pitch 239 | Both see the bounce at 4.208599 s. Control comes at 4.336519 and 4.336746 s. The held touch moves from 5.068507 to 4.751841 s. With the runner at 5.035174 s, a return 33 ms late becomes an out by 283 ms. |
| 0:27.9 | 1, bottom 2, pitch 47 | Watch the elbow during the approach and the catch. Control comes 2.84 ms sooner, at 4.221752 s. |
| 0:32.4 | 66, bottom 4, pitch 131 | Both catch a wide feed off the bag. The held touch moves from 4.720794 to 4.667359 s. The runner’s shoe touches at 4.750692 s. At 4.837 s the two players’ hip surfaces overlap by 9 cm. |
| 0:41.4 | 0, top 2, pitch 28 | An out is lost. Earlier, the ball entered the pocket at 4.497624 s and the tag came at 4.562573 s. Now it bounces at 4.507145 s and hits the right cleat at 4.526005 s. The runner is safe. The players pass through one another. |

**Where the glove arm goes.** On the low throw in game 1 at 4.207928 s, comparing `5bf2e066` with `6338e1e7` isolates the elbow change. The elbow moves 25.65 cm while the pocket stays in place. An 84.3 mm intersection with the shin becomes a 30.4 mm gap. On both this play and the hop in game 6, checks about 1 ms apart found space between the forearm and legs throughout the 25 ms of glove closure. Both still show intersections during the approach and recovery. For instance, on the hop, the overlap is about 123 mm at 4.027 s. The 60 Hz samples alone miss that depth. A few clear frames around the catch do not prove a clear path.

#### Exhibition results at `6338e1e7`

These 24 full games use rosters, including substitutes, on exhibition seeds 0–23. They are separate from the [two sets of 300 games with average fielders](calibration/2027-01-01-first-base-receiving.md). Out of 388 throws to first, 115 had other runners, 26 were subsequent throws and 14 went to another covering player. That leaves 233 physical races. The receiver was moving at release on 191. Neither the launcher's rules nor the saved-game path has switched to this mode.

| Measure | Starting point `4c9c1deb` | New stance `5bf2e066` | Elbow change `6338e1e7` |
| --- | ---: | ---: | ---: |
| Outs | 214/231 | 216/233 | 214/233 |
| Direct control | 218 | 220 | 218 |
| On first at control | 181 | 172 | 171 |
| Safe after direct control | 6 | 5 | 5 |
| Direct catches on a hop | 8/10 | 10/13 | 10/13 |
| Outs on a hop | 5/10 | 6/13 | 6/13 |
| Retired runners finishing past first | 0/214 | 216/216 | 214/214 |
| Torso overlap during the race | 6/231 | 5/233 | 5/233 |
| Glove forearm through own leg | 30/231 | 27/233 | 24/233 |

**The benefit and cost of moving the elbow.** All 233 races in the last two columns match by game, pitch, receiver and release. On each regular tick from release through control, or through first impact or a miss without control, compare the gloved forearm with both thighs and shins. Measure the closest distance between the axes and subtract both radii. A negative value indicates intersection. Overlap dropped from 470 of 14,881 ticks to 172 of 14,878. On hops the count went from 279 to 100 ticks. The number of plays with over 5 cm of penetration fell from 19 to 13. Depth increased on three plays.

Two outs were lost in these exhibitions and none gained by the elbow change. Both were low balls in the air. In game 7, pitch 181, a shin deflected the ball at 3.708256 s and it went out of play. The previous motion got control at 3.722850 s. In game 10, pitch 292, the rim struck the ball at 4.703284 s. Previously the force came at 4.731524 s. Reduced overlap on a pick can expose a miss.

**Running through first.** All 214 retired runners passed first and stopped, including 51 third outs and two tags. The median speed at the first tick past the bag was 6.99 m/s. They stopped a median of 5.77 m beyond first (range 1.45–9.59 m). In 189 cases a cleat touched the bag later. A retired runner can pass the bag without touching it.

**Remaining collisions at `6338e1e7`.** The torso row above covers the time from release to the deciding touch. Separately, after the out, [checking all 13 parts of each player](#runner-and-fielder-clearance-at-09c49e40) found overlap on 34 of 214 plays, including ten between torsos. Of the 20 who passed first within a quarter second of the out, 14 had overlap. Additional 0.2 ms probes around seven gaps below 4 cm found no further cases. This is a lower bound. The old track often stopped early, so a raw before-and-after count after the out would be misleading. In game 66, pitch 67 the same [measured torso overlap](#runner-and-fielder-clearance-at-09c49e40) persists in both Rust and the rendered triangles.

**Recording and playback.** All 24 games matched with recording enabled and disabled. No poses were missing from 732,992 ticks across 2,161 plays with bodies. The reported throws had no rules warnings. The two viewers agreed on 2,596 events in 233 races. The playback checks covered 18,174 body surfaces, 98,775 distances, 17,949 free-ball samples and 4,597 interpolated frames. All 17,071 touching and 352,185 clear shoe measurements agreed with Rust within 0.0001 mm. The eight default game digests and the entire seed 0 default replay matched `4c9c1deb` byte for byte.

#### Four throws before and after

[Watch the 26-second comparison](https://github.com/npatricksmith-oss/3d-baseball/blob/635706735e7d80601ea41bb956c2faca2538de2a/docs/media/motion/1133-first-base-comparison.mp4). The regular Three.js viewer shows `4c9c1deb` above `09c49e40` at quarter speed with labelled pauses. The opening Broadcast camera chooses its own framing in each game. Use the later paired views for distances. The same 505 shared flight samples match across the four throws up to the earlier impact. Pitch numbers are one-based.

| Video | Exhibition | What to watch |
| --- | --- | --- |
| 0:00 | 66, bottom 4, pitch 131 | The old first baseman had to return to first at 4.720794 s. At 4.443526 s he was still 430.561 mm clear. Now he is on the bag as the glove closes at that instant, 277 ms ahead of the old out. The runner’s shoe brushes first at 4.750692 s in both recordings. Previously his hips stopped 0.514 m short. He now runs through at 7.84 m/s and stops 7.24 m beyond first. |
| 0:09 | 6, bottom 9, pitch 239 | The ball bounces at 4.208599 s. Control moves from 4.336519 to 4.328727 s. The first held touch moves from 5.068507 to 4.851841 s. The runner steps on first at 5.035174 s. The old return was 33 ms late. The new one beats him by 183 ms. |
| 0:19 | 1, bottom 2, pitch 47 | Watch the glove drop in front of the knee. Control moves from 4.224595 to 4.216455 s. Both are outs. |
| 0:22 | 1, top 7, pitch 157 | An out becomes a miss. At the old pocket entry of 4.001422 s the new pocket is 231 mm from the ball. A foot on first cannot make up for missing the throw. |

**A problem visible on the short hop.** The glove forearm goes through the first baseman’s own thigh. At the bounce the largest overlap between that forearm and either thigh is 31 mm before and 111 mm after. The deepest overlaps at recorded samples during the approach are about 114 mm and 118 mm respectively. A real player has to keep the arm clear of his leg throughout the pick. Treat the faster return as a result from this model with that limitation.

The four clips covered 176 recorded samples. All 1,584 measured surface distances agreed within 0.0001 mm. None of the 197 pairs of consecutive planted positions moved. These checks compare the viewer with the recording. They do not establish whether the recorded motion is physically possible.

#### What changes with the fielder

The [roster conversion](../sim/crates/bb_league/src/game_spec.rs) supplies speed, acceleration, agility, reaction, hand, height and handling. The [read](../sim/crates/bb_game/src/play.rs) affects the error in the observed position and velocity and how it shrinks as he watches. A quicker reaction gives him more time to move. His feet still have to get there. Hands affects the error between his intended and attempted glove placement. He keeps one placement error for this attempt. Looking again can revise his estimate of the throw.

For a first baseman standing behind the throw with no sideways reach, the per-axis glove-placement standard deviation is 16.4 mm at Hands 30, 14.6 mm at 50 and 13.0 mm at 70. These are the model parameters, computed from the 16.5 mm baseline, the [hands scale](../sim/crates/bb_agents/src/throwing.rs) and the [mitt factor](../sim/crates/bb_game/src/live/bag_throw.rs). They describe the spread of errors. A player can accurately reach for the wrong place. No rating decides whether the ball enters the glove. All players need the same 25 ms for control in this version.

The 600-game comparison uses average fielders. The exhibitions use roster attributes. To isolate Hands, run the [paired pitch example](../sim/crates/bb_game/examples/first_base_hands.rs) from `sim/` with `cargo run --release --locked -p bb_game --example first_base_hands -- 60`. Each grade-50 pitch that produces a physical race is replayed from the same pre-pitch game state at Hands 30 and 70. The three trials use the same fielders, with only the first basemen’s Hands grade changed. Only the original game advances. The example checks the two player profiles and every flight sample before the earliest impact or miss. It reports the distance between the actual pockets of the two extreme grades at that common instant, plus direct control and the eventual out at first for each grade. Missing attempts, mismatched flights and absent poses count as exclusions. This study includes all throwing positions.

**Same pitch, different Hands at `cdcfdcf6`.** In the new set of 60 games, all 563 attempts matched across the three grades. None were excluded. At grades 30, 50 and 70, respectively, there were 544, 546 and 547 direct catches and 533, 535 and 536 outs. The median difference in pocket position between 30 and 70 was 4.09 mm at the earliest contact or miss. The largest was 23.52 mm. The three catches that changed also changed the call. The spread in the glove positions is measurable. Three changed calls tell us little about whether the difference between players is realistic.

**Same pitch, different Hands at `6338e1e7`.** Across 60 games (average fielders, seeds 0–59), all 566 attempts matched, with none excluded. These are the same opportunities in each column.

| Measure | Hands 30 | Hands 50 | Hands 70 |
| --- | ---: | ---: | ---: |
| Direct catches | 548 | 550 | 552 |
| Outs at first | 540 | 541 | 543 |

The median pocket separation between 30 and 70 at the first impact or miss was 4.10 mm. Four misses became catches. Three changed the out. In the fourth, game 49 pitch 82, the defense also got an out after the miss. This is evidence that the rating changes real attempts. With four catches separating the two extremes, it tells us little about the right size of the effect. The previous build, `5bf2e066`, had 568 matched attempts and two catches separating the extremes.

- In game 30, pitch 32, the pockets were 7.35 mm apart. The ball hit the forearm at grade 30, just cleared it at 50 and entered the pocket at both 50 and 70. The arm intersects the torso during the approach.
- In game 24, pitch 203, the ball struck the thigh at 30 and the rim at 50. At 70 it entered the pocket at 4.391752 s and control came at 4.416752 s. A small change in aim sent the elbow along a different path. The gap between pockets at 30 and 70 grew from 5.58 mm at 4.334 s to 142.05 mm by the first impact. The discrete elbow choices can amplify small differences in aim. This is the largest gap in this sample. The arm clips a leg on approach and the players still intersect in two of the three attempts.

#### How the body fits the recording

Each recording supplies the player’s height, mass, arm scale, throwing side and [13 rounded body parts](../sim/crates/bb_game/src/live/first_base/impact.rs). Each part has a radius and two endpoints. For example, the torso runs from the midpoint of the hips to the midpoint of the shoulders. Its radius is 8.5% of height [E]. Two players of the same height currently have the same torso radius. In full games everyone uses the standard arm lengths for their own height (arm scale 1.0). Players of equal height cannot yet have different wingspans. Changing mass alone does not change the outline.

The [viewer test](../threejs/physical-play.test.js) transforms the visible vertices into field coordinates and checks them against those endpoints and radii. It samples both players at release, near their closest approach and between recorded poses. It also widens one torso deliberately to verify the check detects the mismatch. This covers the measured players, whose clothes and bodies currently share the same simple surfaces. The detailed uniforms outside the measured race have no such guarantee.

For a future fitted model, an artist can measure a rig once and export a versioned body profile. Include limb lengths, shoulder and hip widths, trunk depth, joint centres and equipment offsets. Let Rust load each player's measurements without starting a renderer. Keep the profile with the recording so a later model revision cannot change an old play. Check the posed mesh against the profile through a deep pick, twist, sprint and full extension. Flag visible intersections when the contact shapes are clear, and visible gaps when Rust reports contact. A mismatch needs a geometry fix. If the body shapes themselves overlap, the players need better avoidance or contact response in Rust.

#### Runner and fielder clearance at `09c49e40`

In the previous exhibitions all 214 retired runners ended with their hip centres short of first, by a median of 5.02 m. In the new games **212 of 212 passed first and stopped**, including 51 third outs and three tags. None reversed. At the first tick past the bag the median speed was 7.04 m/s. The median stopping point was 5.89 m beyond first (range 1.45–9.59 m). There were 190 later shoe contacts with first. These may be brief brushes with the bag after the out.

At each recorded tick from the out onward, compare all 13 × 13 pairs of player body parts. Subtract both radii from the minimum segment distance. A negative result indicates overlap. This excludes the mitt, shoes and intersections between parts of the same player. **27 of 212** plays had overlap, including seven between torsos. Of 22 runners passing first within a quarter second of the out, 11 had overlap. For eight more plays where the smallest nonnegative gap was below 4 cm, sampling every 0.2 ms within 40 ms of that tick found three more intersections. The count of at least 30 is a lower bound. The earlier recordings often stopped at the out, so comparing total overlap counts would be misleading.

- **Game 66, pitch 67.** The out came at 4.320506 s. At 4.503839 s the torso axes were 304.896 mm apart and the two radii summed to 322.879 mm. The recorded shapes overlapped by 17.984 mm. Rays from the closest points on the axes through the actual Three.js triangles measured 17.550 mm of overlap on the same line. The small difference is the gap between a rounded surface and the flat triangles connecting its vertices.
- **Game 6, pitch 239.** After the out, the shoulders were 13.282 mm clear at 5.085174 s and 5.616 mm clear at 5.101841 s. At 5.094560 s, between those ticks, the interpolated shoulder shapes overlapped by 6.425 mm. Rays through the rendered triangles gave 5.829 mm. Checking only recorded ticks misses this crossing. Neither case is a false ruling. The live race still lacks player collision response.

#### Exhibition results at `09c49e40`

The 24 roster exhibitions (seeds 0–23) produced 394 throws to first. Of these, 125 had other runners, 24 were subsequent throws and 13 went to another covering player. That leaves 232 measured races. The first baseman was moving at release in 190.

| Measure | `4c9c1deb` | `09c49e40` |
| --- | ---: | ---: |
| Outs | 214/231 | 212/232 |
| Direct control | 218 | 216 |
| On first at control | 181 | 163 |
| Safe after a direct catch | 6 | 6 |
| Direct catches on a hop | 8/10 | 8/10 |
| Outs on a hop | 5/10 | 5/10 |
| Retired runners finishing past first | 0/214 | 212/212 |
| Torso overlap before the deciding touch | 6/231 | 3/232 |

Earlier changes in a game can replace later throws. These counts compare the resulting games. Overlap counts use sampled poses from release to the deciding touch. They exclude the later steps discussed above. The [separate 600-game study](calibration/2027-01-01-first-base-receiving.md) uses average fielders and limits the throwers by position.

All 24 games matched with recording on and off, including event logs, digests and final poses. Across 2,198 plays with bodies, all 742,979 ticks had poses. There were no rules warnings on the reported throws. The whole-game exports agreed with the independent first-base reports on all 232 races. Both viewers read the same 2,616 events. The tests checked 18,096 body surfaces, 99,864 distances, 18,178 free-ball samples and 4,630 interpolated frames.

**An edge crossing in the test.** The first all-tick check reported a 0.0037 mm discrepancy for a lifted cleat in exhibition 14, pitch 2, at 3.510912 s. It measured only vertex-to-triangle distances. A corner need not be the closest point when two edges cross in projection. The check now uses the viewer’s upright solids built from the transformed vertices. A separate crossing test exercises that case. The original triangle probes remain. All 16,288 touching and 352,052 clear cleat samples agreed with Rust at the original tolerance of 0.0001 mm.

#### Three plays to watch

Use the game number as the export seed at `5e8ae93b`. Pitch numbers here match the viewer. Keep the call hidden until you decide which touch counts.

| Exhibition | Jump to | What to check |
| --- | --- | --- |
| 14, bottom 1, pitch 16 | **1B shoe on · 3.291092 s** in **Cleats**, then **Control** and **Held touch** | The right shoe touches for 1.758 ms. It clears first by 73.238 and 2.064 mm at the surrounding ticks. The glove is empty. The shoe clears by 67.472 mm at control (3.437042 s). It gets back at 3.694819 s. |
| 4, bottom 1, pitch 20 | **Pocket entry** in **Infield** | The same release hit the bare forearm at `68320637`. Here the ball enters the pocket at 4.162165 s. The shoe is still on first when the mitt closes at 4.187165 s. Pitch 137 in the sixth shows a short hop. |
| 11, top 6, pitch 166 | **Held touch** in **Cleats** | The left shoe touches at 4.199130 s, 5.469 ms after the previous tick. It clears by 5.528 mm at that tick and by 0.962 mm one millisecond before contact. The fielder already has control. |

[Watch the same throw before and after at quarter speed](https://github.com/npatricksmith-oss/3d-baseball/blob/52906c1a994fda30a4c115233c6e9bac644c06b0/docs/media/motion/1133-first-base-receiving.mp4) in the regular viewer. The second play uses the earlier recording from `68320637` above the new one. In the lower view, the receiver keeps the bare arm out of the path. Both use **Infield** with the call hidden.

**A tag between frames.** Outside the 24-game sample, try exhibition 40, bottom 8, pitch 167. The ball hits the runner. After a pickup, jump to **Held tag** at 4.976354 s. The mitt clears the runner by 1.129 mm and 17.702 mm at the surrounding ticks. The recorded gap at the tag is zero. This checks the timing and display of a tag. The pickup transfer is still approximate.

#### Turning back to first

These timings and the linked footage are from the earlier build at `5e8ae93b`.

**Try exhibition 66, bottom of the fourth, pitch 131.** [Watch both returns at quarter speed](https://github.com/npatricksmith-oss/3d-baseball/blob/52906c1a994fda30a4c115233c6e9bac644c06b0/docs/media/motion/1133-first-base-receiving.mp4). With the call hidden, use **Cleats** and **Held touch**. The first baseman has the ball. One millisecond before contact his left shoe is 2.234 mm clear. At 4.720794 s it touches and the runner is still 11.607 mm short. The shoe comes off at 4.726790 s. Both ordinary frames miss the whole 5.996 ms touch, with gaps of 7.674 mm and 46.426 mm.

At `3a28ebed` the same throw reached the pocket at 4.426369 s and the glove closed at 4.451369 s. The runner reached first at 4.750692 s, ahead of the fielder at 4.803625 s. At `5e8ae93b` the flight and catch times match exactly. The earlier stop gets the fielder back 82.831 ms sooner. He gets the out. The runner stopped abruptly after this out in that version. The [new finish](#picking-a-low-throw-and-getting-back) carries the stride on in Rust. This exhibition is separate from the 24-game check below.

**A late return.** In exhibition 6, pitch 239, the fielder controls a hop at 4.336519 s. When the runner touches at 5.035174 s the right cleat is still 4.383 mm short. The first held touch comes 33 ms late. A quicker stop can also alter which foot comes down next. In exhibition 14 it delayed the held touch by about 18 ms.

#### What informed the movement

The [footwork lessons](#phase-2--footwork-and-recovery) and [infield coaching notes](https://mason.web.unc.edu/2018/10/first-base/) describe reading the line of the throw and stepping toward it. Check the [Miami double play](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-06/05/df5396b3-c69d8bc9-7b1550c2-csvm-diamondx64-asset_1280x720_59_4000K.mp4) at 11.2–11.7 s for the high glove and free arm, the [Isbel play](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-06/09/d0e00099-5d99dcc7-659e22cf-csvm-diamondx64-asset_1280x720_59_4000K.mp4) at 23.1–24.4 s for the lead leg and late reach, and [Bohm’s throw](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-06/04/5870acc6-a3a747ae-7c0347ac-csvm-diamondx64-asset_1280x720_59_4000K.mp4) at 14.5–15.1 s for the stretch. These clips show the sequence. The movement limits marked [E] are estimates. Perspective and slow motion make the clips unsuitable for measuring joint angles or reaction times.

On a wide throw the nearer shoe can be the pivot, even on a backhand. When stepping toward the bag he aims to leave at least 6.5% of his height between that shoe and his midline [E]. A small weight shift can then leave his foot planted. The minimum clearance is still 4%. The player can keep that foot planted until it is 29% of his height from the hip in the horizontal plane [E]. When he comes back, he aims the next reachable plant at first. To try a swipe after control, he leads the runner’s hip by at most his reaction time, using the last observed velocity. The glove still has to get there.

After control the first baseman was skipping the [stop used by other infielders](calibration/2026-12-26-first-then-second.md). The [holder’s decision](../sim/crates/bb_game/src/live.rs) now checks the previous live stance for a planted foot. With support he can brake out of a slow shuffle to reverse toward first on a pending force. The existing limit is 3 m/s with the target more than about 135° behind him. The [measurement](calibration/2026-12-23-stop-out-of-the-shuffle.md) gives 10.2 m/s² on dry footing at 1.84 m/s. Using that rate up to 3 m/s is an estimate. Without support he gets ordinary braking. A fast run or a shallower turn also uses the usual movement limits. The rules still need a measured touch or tag.

For a high throw he can straighten his knees to raise his hips by up to 6% of his height [E], limited by both legs and the current stance. This takes time at the same speed as a crouch. He can stop shuffling and set both feet. He can wait up to 120 ms before his 180 ms load. He allows up to 9% of his height in spare lift for a sideways adjustment, within the 20% maximum rise [E]. An airborne player cannot move his feet to the bag until he lands.

#### Exhibition results at `5e8ae93b`

The 24 exhibitions on seeds 0–23 still had 379 throws to first, 231 eligible races, 191 moving starts, 218 direct catches and 214 outs. Of the 218 catches, 181 had a foot on the bag at control (179 outs). There were 32 returns to first (30 outs), three tags (three outs) and two with no held touch or tag. One step back now beats a swipe to the out. Two outs followed misses. Use the separate [600-game study](calibration/2027-01-01-first-base-receiving.md) to assess rates.

All 24 matched with recording on and off. The bodies covered 2,145 plays and 701,432 ticks without a missing pose. No warnings on the reported throws. The regular exports and live reports matched on all 231 races. Both viewers agreed on 2,011 events, 75,348 surface checks (5,727 shoe contacts and 27,761 clearances), 17,407 ball positions and 3,508 interpolation checks. As before, one held touch coincided with an approximate pickup transfer. The six-millisecond held touch in exhibition 66 is outside these 24 games.

#### Exhibition results at `f54d8787`

The first baseman used to aim a step at the narrowest allowed stance. A small shift could make him pick the foot right back up. With more room for that shift and a standing reach on high throws, the foot was on the bag at control on 181 of 218 direct catches. In the previous sample it was on first on 110 of 215. In exhibition 5, top 4, pitch 105, the ball still enters at 4.382523 s. The receiver now keeps a foot on first when the glove closes 25 ms later. At `350e245c` he had to step back for a 7.037 ms touch at 4.500372 s.

In seeds 0–23 there were 379 throws, 231 eligible races, 218 direct catches and 214 outs at first. Six runners beat a direct catch. After 13 misses there were ten pickups and three awards. Two pickups still led to outs. Ten throws continued through dirt contact, eight were caught and five produced outs. Of the other throws to first, 112 involved other runners, 24 were later throws and 12 went to another receiver. The receiver was moving at release on 191 eligible throws.

| First interaction | Attempts | Out at first | Safe |
| --- | ---: | ---: | ---: |
| Control on first | 181 | 179 | 2 |
| Control then a step back | 31 | 29 | 2 |
| Control then a tag | 4 | 4 | 0 |
| Control without a held touch or tag | 2 | 0 | 2 |
| Clean miss | 5 | 0 | 5 |
| Receiver struck | 4 | 1 | 3 |
| Glove rim | 4 | 1 | 3 |

All 24 games matched with recording on and off. There were 2,145 plays with bodies, 701,463 ticks, no missing poses and no rules warnings on the reported throws. The regular game exports and the independent live reports agreed on all 231 races. One held touch coincided with a pickup whose transfer remains approximate.

Both viewers agreed on 2,006 event entries. The 75,132 surface checks matched Rust within 0.0001 mm. These included 5,711 touching and 27,681 clear shoe samples. No first held touch in this set began and ended entirely between ticks. The first example above shows that happening **before** control. The free ball agreed at 17,407 points within 0.001 mm. Interpolation reproduced 3,499 withheld samples. The measured tracks averaged 0.92 MB per eligible play.

#### Exhibition results at `350e245c`

The first baseman caught 215 of 230 eligible throws in exhibitions 0–23. The defense got 212 outs at first. Five runners beat a direct catch. After 15 misses there were 13 pickups and two awards. Two pickups still led to outs. Use the [600-game comparison](calibration/2027-01-01-first-base-receiving.md) for the MLB benchmark. It uses different teams and filters.

| First interaction | Attempts | Out at first | Safe |
| --- | ---: | ---: | ---: |
| Control on first | 110 | 108 | 2 |
| Control then a step back | 100 | 99 | 1 |
| Control then a tag | 3 | 3 | 0 |
| Control without a held touch or tag | 2 | 0 | 2 |
| Clean miss | 8 | 0 | 8 |
| Receiver struck | 4 | 1 | 3 |
| Glove rim | 3 | 1 | 2 |

Of the 383 throws to first, 118 had other runners, 23 were subsequent throws and 12 went to another receiver. In 190 of the 230 eligible races the first baseman was moving at release. Nine throws continued through the first bounce, seven were caught and five produced outs.

All 24 games matched with recording on and off. There were 2,169 plays with bodies, 708,459 ticks, no missing poses and no rules warnings in the throw reports. The regular viewer’s export and the independent live reports agreed on the events and calls in all 230 races. One held touch coincided with a pickup whose transfer into the pocket remains approximate.

The two viewers agreed on 2,515 event entries. All 91,422 measurements of the visible surfaces matched Rust within 0.0001 mm. They included 5,830 touching and 34,802 clear shoe samples. Two held touches fell between ticks. The ball matched at 18,446 positions within 0.001 mm. Interpolation reproduced 4,345 withheld samples. The recorded races averaged 0.94 MB apiece in JSON.

#### Live game results at `95ac4945`

Replayed exhibition seeds 0–23 with recording on and off. All 24 matched in logs, game digests and physical evidence. In 2,176 plays the bodies ran for 711,013 ticks with no missing poses. Of 388 throws, 234 qualified and 194 had a moving receiver at release. The exclusions were 119 with other runners, 25 later throws and 10 with a different receiver. No warnings appeared on these pitches. Independent exports agreed on all 234 releases, impacts, controls, touches, tags, misses, recoveries and calls.

| First interaction | Attempts | Out at first | Safe |
| --- | ---: | ---: | ---: |
| Control with a foot on first | 117 | 115 | 2 |
| Control then a return to first | 72 | 70 | 2 |
| Control then a tag | 24 | 24 | 0 |
| Control without a held touch or tag | 4 | 0 | 4 |
| Rim | 6 | 2 | 4 |
| First baseman’s body | 3 | 1 | 2 |
| Passed untouched | 8 | 0 | 8 |
| **Total** | **234** | **212** | **22** |

The game now follows the mitt through the first short hop. Ten attempts included one. Nine were caught directly, six of those led to outs and another out followed a deflection and pickup. Three throws resulted in awards. Across the full sample, 16 safe runners ended on first, five on second and one on third.

Compared with the [earlier sample](#step-2-results-on-exhibition-seeds-023), direct catches went from 138/208 (66.3%) to 217/234 (92.7%) and outs from 141/208 (67.8%) to 212/234 (90.6%). The original eligibility rules still apply. Earlier outs change later situations, so the same seeds do not yield the same throws. For MLB comparisons, measure comparable throws from second, short and third separately.

The viewer test matched 2,023 event entries and 18,323 ball positions. All 75,276 measurements of visible surfaces agreed within 0.0001 mm. Removing Rust’s extra probes and interpolating reproduced 3,495 samples. This check found one tag close to the edge of the picture when the receiver swiped while his hips stayed near first. Both wide views now follow a long reach. Replays averaged 0.94 MB per eligible play.

#### Earlier measurements

**A touch between ticks.** At `68320637`, export exhibition 16 and choose **Bottom 3 · Pitch 99** (zero-based pitch 98). Jump to **Pocket entry** at 4.049663 s, then **Control** at 4.074663 s. In **Cleats**, **Held touch** places the receiver’s left shoe on the bag at 4.103304 s. It clears again just after 4.117689 s. At the bracketing ticks the gaps are 7.930 and 0.659 mm. The jump uses the full Rust timestamp even though the display rounds to six decimals. Compare the [earlier Broadcast](https://github.com/npatricksmith-oss/3d-baseball/blob/4c9c1deb3a4f99f36473af5e0b15c913769e4051/docs/media/motion/1133-first-base-before.mp4), [measured Broadcast](https://github.com/npatricksmith-oss/3d-baseball/blob/4c9c1deb3a4f99f36473af5e0b15c913769e4051/docs/media/motion/1133-first-base-after.mp4) and [side view](https://github.com/npatricksmith-oss/3d-baseball/blob/4c9c1deb3a4f99f36473af5e0b15c913769e4051/docs/media/motion/1133-first-base-side.mp4) at quarter speed. This example locates the observation in this sample. Tests search across games.

**Original viewer check at `68320637`.** Across seeds 0–23, both viewers indexed the same 208 races and 1,943 event entries. Relative to Step 2 (`c7c94d83`), all 404 throw reports matched, including the 196 exclusions. No new throws were made eligible. The [viewer test](../threejs/physical-play.test.js) found no mismatch across 71,703 distance checks near events, including 4,207 touching and 27,661 clear shoe samples. The free-ball curve matched 23,656 Rust positions within 0.001 mm. Removing the extra samples and interpolating at their times reproduced 3,355 checks of joints, shoes, glove, ball and possession before the next release.

Three pickups coincided with a held touch. At that instant Rust records the ball at pickup and the transfer remains approximate. Do not interpret the next in-pocket sample as measured glove entry. The export adds about 1.18 MB per measured pitch on average (244,943,662 bytes across the 208 JSON objects when re-encoded in Node). Three release-build games without recording on this Linux machine took 15.4 s total on seeds 0–2, including game setup and finish after roster generation. Neither frame history nor flight history was retained. [Default game checks](metrics-ledger.md#no-effect-on-games-measured) matched Step 2.

| Check | Evidence to verify |
| --- | --- |
| Perception and attributes | With the same starting state, observations and execution inputs, a change in the unseen future flight cannot alter earlier decisions. Vary one attribute at a time and measure the effect on reaction, movement or reach. |
| Live outcomes | Inspect catches on and off the bag, a held tag, clean misses and deflections. Follow the ball and runners through the next live action. Explain each ruling from timed contacts with the score hidden. |
| Playback | Retain the poses, equipment transforms, ball state on both sides of impacts and exact contact, control and release times. Check [the visible surfaces](play-inspector.md#checking-physical-contact-in-phase-5) against Rust before, at and after those instants. |
| Repeatability and cost | Compare the same build, seed, rosters and orders with recording on and off. Require identical logs and digests. Measure simulation time without recording and bytes per recorded play. Preserve older saves and label absent physical evidence. |
| Coverage and game effects | Repeat the exhibition sample. Report all attempts, newly supported cases and remaining exclusions separately. Compare both [300-game sets](rust-testing.md#when-gameplay-can-change) when gameplay changes. Investigate differences without treating the earlier calls as targets. |

### 4. Expand coverage

Extend the same checks to long skips, moving jumps, other covering players, relays and traffic on the bases. The [whole-game inspector](play-inspector.md#path-to-a-whole-game) should load each recorded play directly.

## Phase 5 · Throws from exhibition games

**Available now as a baseline.** This tool gives the separate model the game's actual throw. The two columns can disagree. Neither the extra attempt nor its exact-look variant can change the game.

Run this from the repository root. Choose a new recording filename each time. The [comparison](../sim/crates/bb_game/examples/first_base_compare.rs) uses generated clubs and their players, including substitutions, in the ordinary pitch-by-pitch game. It writes one JSON line per live throw directed to first, plus a smaller collection of inspectable plays. The totals and the time spent evaluating the attempts go to stderr.

```sh
(cd sim && cargo run --locked --release -p bb_game --example first_base_compare -- \
  --seed 0 --games 24 --verify --recording /tmp/first-games.json) > /tmp/throws.jsonl
python3 bin/play_inspector.py --input /tmp/first-games.json --output /tmp/first-games.html
```

Open the page, pick a throw, then press **Show call**. The moving players belong to the physical model. The **Game** column comes from the actual game. Use the [inspector guide](play-inspector.md#compare-a-game-throw) for the timing and the missing events.

- Seeds are consecutive, starting at the literal seed supplied. The default is one game on seed 0. Use `--average-players` for the seed-only game and the drill's default masses and runner height.
- Omit `--recording` for analysis alone. With a recording, `--differences-only` and `--limit 10` filter clips only. The report still includes every release. If nothing matches, the command reports that and creates no recording. A missing pose gets a `recordingError` and no clip.
- `--verify` also plays each game with capture off and with both capture and regular recording on. It compares the complete logs and digests in all three modes, and the per-throw reports in both capture modes. This triples the game count.
- Identify an attempt by `seed`, zero-based pitch `play` and one-based `throw` within that play, counting throws to all bases. `inspectorPlay` is the one-based entry in this recording. World positions are in metres, velocities in m/s and spin in rad/s. `release` is on the play clock. All other event times are in seconds from that release.

### What the comparison measures

1. **Capture the attempt.** An opt-in [trace](../sim/crates/bb_game/src/live/first_base_trace.rs) copies the executed throw, park, weather, receiving player and runner state. It takes the first noisy ball observation after the receiver's reaction delay. The game's subsequent estimates of where the ball will pass first are evidence for the report. The model never sees the later estimates or the official call. The alternate play used to diagnose sun glare is excluded.
2. **Check the starting situation.** The [comparison](../sim/crates/bb_game/src/live/first_base_trace/compare.rs) takes a direct first throw after a fair ball has grounded, with the bases empty at the pitch, the batter still forced and the first baseman covering. He must already meet the live stretch test at release, within 60 cm of first and moving at most 1 m/s. A set receiver starts in the drill's straddle facing −X. Live play has no measured shoe positions. Short hops, reads needing a backhand in that stance and other unsupported motions get an explicit exclusion reason. The first failed check determines the category. No outcome is used to select attempts.
3. **Replay the flight.** Translate the game's unimpeded trajectory to first and start its clock at release. Keep its direction, velocity and spin. Plan the reach from the first raw observation and estimated spin. The game instead weighs observations against typical throws and repeatedly updates its estimate. The physical trial measures glove contact directly and omits the game's random glove error. Roughness after a loose ball lands is omitted.
4. **Estimate the sprint.** The release comes before the current tick's runner movement. Advance that elapsed tick using his speed and acceleration, then use a straight sprint at the constant speed that gives the same estimated time remaining. His lane and dimensions feed the stride and collision model. His eventual arrival in the game plays no part. A small timing difference can reflect the tick, stance or stride approximation.
5. **Compare the evidence.** From this release until the next throw, match possession, a held touch or tag, and the batter's touch to the correct players. An out needs a matching first-base call at the deciding fact's time. An earlier runner touch settles the race in his favour. Missing evidence stays unresolved. The live game can award control and a force together using its reach and proximity tests. The model needs a pocket catch, closure, and a held sole touch or tag in time.
6. **Check sensitivity.** Repeat the same physical attempt with the actual position and velocity at the first observation, keeping its time, estimated spin, runner, flight and movement limits fixed. The `exact` result helps identify sensitivity to that look. It can be a miss or a different exclusion (`exactSkipped`). It does not simulate the live player's repeated reads.

`status` is `agree`, `game_only_out`, `model_only_out`, `unresolved` or `unsupported`. Agreement concerns an out on this attempt. A loose ball leaves the rest of the play open. Look at `physical.reason`, the ball-to-pocket offset, the sole gap at control, and the separate times for the force, swipe, tag and runner. In `gameEstimates`, each `side` is the live estimate of horizontal displacement from first across the throw. The separate `gloveSideM` measures signed lateral offset where the actual ball crosses the plane X = 0 relative to first. The two measurements have different axes on oblique throws.

### First sample after #1132

In 24 exhibition games on seeds 0–23, 393 throws went to first. Of those, 25 were subsequent throws, 114 had other runners and 12 went to another covering player. Of 242 remaining releases, 202 had a receiver still approaching or braking. Of the 40 set starts, 19 required a backhand from the fixed stance, 3 came from an unsupported direction, 1 hopped short and 1 had no supported motion.

The game credited an out on all 16 comparable throws. The model made one out and missed the glove 15 times. With an exact first look, six of those misses became outs, three stayed misses and six required a backhand. The one original catch became a rim deflection. The game made 16–54 estimates per throw. In five model attempts the players collided after the ball passed the glove. These are observations from a small, selected sample. They cannot estimate a league catch rate or tell us how many official calls are wrong.

Try throw 3 (seed 8, play 61). The game credited control and a force together at 1.050 s. The physical attempt missed by a 54.1 cm centre-to-centre offset, then the players collided. With an exact first observation the receiver made the out. Compare throw 11 (seed 18, play 13). Both credited the out, with the model securing it 73 ms later. The sample numbers refer to this build and can change as the simulation evolves.

The game and the separate model differ in tracking, stance and execution. This comparison cannot tell us how many misses continuous tracking alone would prevent. The [live integration](#phase-5-implementation-plan) will let the player act on his own updated reads.

## Estimates and limits

The starting proportions scale [de Leva's male segment lengths](research/body/4-segment-parameters.md) to the player's stature. The arm-length multiplier is independent. The following choices are estimates for this drill.

- Elbows flex 4–145°, knees 5–135° and the trunk can lean 30° sideways and pitch 55° forward including the hip hinge. The straight stride uses up to 19° of forward pitch. Hip and shoulder spacing, footwork and the 10.5 cm wrist-to-pocket offset are provisional. The receiver's planned stride uses provisional limits of 720°/s for knees, 1,000°/s for elbows and 5.5 m/s for sideways shoe travel.
- The runner uses an estimated sprint cycle of 0.39–0.56 s at 1.89 m, scaled with height. The sprint uses the same joint angle limits. It can exceed the receiver's knee speed. The 9.4 cm high shoe boxes have fixed orientations and no ankle roll. The bag is 18 inches square and 3 inches high.
- Contact uses 5% normal restitution and an estimated 10–52% effective mass depending on the part struck. A ball striking the runner retains 15% of its normal speed relative to the limb and its tangential speed. There is no injury or startle response.
- The response is a planned balance correction. The runner can brake abruptly or rock back on a blocked leg and takes about 145 ms to brace. The estimated impact affects motion but does not enforce whole-body momentum conservation. Load, braking and recovery are estimates. The drill handles the first player collision on approach. After a ball strike on the runner, it follows up to four further impacts on his body in the next 100 ms, so a shoulder deflection can bounce off the chest. It cannot guarantee separation through a second collision or model a fall, continuous muscle forces, friction or loss of possession.
- The glove starts tipped down 25°. The requested turn takes at least 120 ms and peaks at 540°/s. The face is limited to 105° from the forearm. The model uses a circular opening without fingers or back leather. Pocket contact leads to control after 25 ms. The rim uses the live glove’s 15% normal restitution in the moving glove’s frame. Glove closure, grip loss and ball spin on impact still need measurements.
- This test covers straight and glove-side throws in the air and a force or swipe at first. The charge and swipe cover one direction of approach. Backhands, short-hop picks, a second pickup, interference and other fielders are outside it. The JSON is a diagnostic export. The game's replay format is unchanged.
