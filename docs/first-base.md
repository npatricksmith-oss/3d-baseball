# Can he catch it and stay on first?

Two events have to overlap. The first baseman must have control of the ball and a foot on the bag. If he steps off to make a catch, his first chance for a force comes when he gets back. A runner who beats him there is safe.

This [Rust experiment](../sim/crates/bb_game/src/live/first_base.rs) starts at release on a fair grounder. It runs separately from league games, saved plays and the Three.js viewer. It is the first test of the [physical player model](../PLAN.md#0-purpose).

**[Open the play inspector](play-inspector.md)** to watch the footwork in slow motion, follow estimated weight transfer and judge the race with the ruling hidden. Run `python3 bin/play_inspector.py` from the repository root to build an offline page with the current Rust plays.

## Run the comparison

From `sim/`, run the [example](../sim/crates/bb_game/examples/first_base.rs) to print 21 races. The second command writes a diagnostic trace for inspection. The third checks the movement, contacts and calls alongside the two existing first-base tests.

```sh
cargo run --locked -p bb_game --example first_base
cargo run --locked -p bb_game --example first_base -- --recording > /tmp/first-base.json
cargo test --locked -p bb_game --lib -- body:: first_base:: \
  first_baseman_keeps_his_foot_on_for_a_throw_only_the_stretch_can_reach \
  first_baseman_leaves_for_a_throw_beyond_his_stretch
```

**Read across a row.** “Old reach” applies the live stretch formula at the height and time of the glove crossing. It is a distance comparison only. The full [live baseline](../sim/crates/bb_game/src/live.rs) also moves a fielder and can credit a touch within 60 cm of first. The two baseline throws travel 36 m across the diamond, aimed 1.95 m wide at 36 m/s and 3 m wide at 20 m/s. The experiment uses a left-handed thrower to put the glove toward +Y. A right-handed thrower faces the mirrored throw.

“Offset” measures ball centre to pocket centre when the ball crosses the moving face. If it never crosses near the opening, the miss is measured as the ball passes the glove in X. At control, “Sole gap” measures the shorter distance from either shoe to the raised bag. “With ball on bag” gives the first time possession and a bag touch overlap. Compare that time with the runner's arrival. A dash means the event never happened in this exercise.

## How the play happens

1. **Read the throw.** After his reaction time the fielder takes one look. He projects the ball from that observation using the existing throw physics. An adjustable sideways error changes the read while the actual ball stays on its flight. He first considers a planted reach, then tries a shuffle if he expects to fall short.
2. **Move the body.** The [skeleton](../sim/crates/bb_game/src/body.rs) places the feet, lowers the pelvis to accommodate the legs and leans forward or toward the glove side. It bends each knee and elbow within limits. The hand aims for a point it can reach at the end of each step. This keeps the elbow from snapping straight early on an overthrow. A target beyond reach leaves a measurable gap. The glove pocket sits on the forearm axis beyond the wrist.
3. **Test contact.** Rust finds the crossing of the moving glove face between flight samples. Only the front can receive a throw. The current effective radii give a pocket up to 6 cm from centre and a rim out to 12 cm. A rim strike loses speed and deflects. A clean miss continues on the original flight. Loose balls can bounce and roll through the runner's arrival. A ball in the pocket travels with the hand while the glove closes.
4. **Compare touches.** The receiver's sole and the runner's last stride are tested against the raised, rotated square. Rust refines lift and return times between samples. The [rules adapter](../sim/crates/bb_game/src/live/first_base/ruling.rs) sends touches in time order to the game's rules engine. On equal times the runner touches first. When shoes collide, this comparison describes who got there first. The drill does not rule on obstruction or interference.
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

- **Timing.** The [footwork model](../sim/crates/bb_game/src/live/first_base/footwork.rs) uses the predicted flight to plan for the ball to arrive 94% of the way through the last stride, while the hand is still moving. When time allows, the receiver lowers his hips and presents his glove with both feet down before stepping. A rushed read still costs the full movement time. The planner never sees the true crossing or the runner’s arrival.
- **Reach.** A tap and a stride share a single weight transfer. If the predicted ball is beyond a planted reach, the receiver takes a shorter first step, shuffles off first and opens his stance again if needed. Rust tests the instantaneous shoe and pocket positions even when the ball gets there mid-step.
- **Support.** The [centre of mass estimate](../sim/crates/bb_game/src/body/balance.rs) weights the moving body segments using de Leva's mass fractions. At rest the projection along the line between the feet gives a weight split. Each step allows time to unload the moving foot, gives it zero load in the air and transfers weight back after landing. The support bar shows this planned split. The bag check uses the sole geometry independently.
- **Travel.** The pelvis moves even while both shoes are down. The knees flex through the stride and the pelvis compensates for the moving limbs. A smooth lateral transfer of distance `d` over time `T` has planned peak speed `1.5 d/T` and peak acceleration `6 d/T²`. Each player's speed and lateral acceleration constrain this time. Lateral acceleration represents available force per unit of body mass.
- **Rate limits.** The duration also allows time for the shoe to swing and for both elbows and knees to bend. Rust samples joint angles over 256 intervals along the intended movement and subdivides changing intervals near full extension into 64 parts. It budgets 5% more than the minimum time needed to keep the sampled angular rates within their limits. These are sampled estimates. They do not establish a continuous speed bound.
- **Recovery.** When the glove closes, the fielder finishes the stride already under way, plants and brakes. A stride begun during closure counts as committed. After both control and completion of that stride he takes 60 ms to prepare to push back. He regains a balanced stance while keeping the pivot on first. A miss also completes the committed stride. A subsequent pickup is outside the drill.

## Phase 3 · Reach, glove and runner

**Straight throws.** The old plan aimed every receive 40 cm in front of first. On a straight throw this could pull the mitt back even as the lead foot stepped out. The receiver now estimates width at that reference point, tries a forward stride and looks for the first point on his predicted flight within 95% of his shoulder-to-pocket reach. Stepping out, moving the hips and pitching the trunk forward bring the shoulder closer to the thrower. Wider reads trade forward distance for lateral travel. If a forward reach would put the throw too high or too far to the side, he takes a shorter step and can still shuffle. An inaccurate read or a late start can still leave the glove short.

**Glove direction.** The [wrist model](../sim/crates/bb_game/src/live/first_base/glove.rs) turns the opening toward the expected incoming velocity after the read. The pocket stays attached to the arm. A signed presentation error turns the opening toward the glove side when positive. Try the same throw with a 3 cm read error and three different glove angles. The face can receive the ball, deflect it off the curved rim or let it pass. A ball moving away from the lip gets no impulse. The rim response includes the translation and rotation of the glove at impact.

**Runner contact.** The [last stride](../sim/crates/bb_game/src/live/first_base/runner.rs) used to pass through the fielder on some misreads. Rust now checks the runner’s shoe against both moving cleats in three dimensions. It advances by a lower bound on the time to contact along the diamond axes, independently of recording. A clear lane preserves the original stride. On contact the runner checks his stride, lifts clear, crosses to the outside half and comes down on the bag. The force comparison uses the time that shoe lands. The first baseman follows his own plan throughout.

Compare **Runner · accurate read** with **Runner · read 50 cm too wide** and **Same misread · straddle**. These stress cases use a 2.20 m receiver and an 11 m/s runner. **Runner · contact on the return** asks a different question. Can contact change who reaches first when the fielder has to come back with the ball? Compare the free stride, first touch with control and actual runner touch.

## Estimates and limits

The starting proportions scale [de Leva's male segment lengths](research/body/4-segment-parameters.md) to the player's stature. The arm-length multiplier is independent. The following choices are estimates for this drill.

- Elbows flex 4–145°, knees 5–135° and the trunk can lean 30° sideways and pitch 25° forward. The straight stride uses up to 19° of forward pitch. Hip and shoulder spacing, footwork and the 10.5 cm wrist-to-pocket offset are provisional. Provisional limits are 720°/s for knees, 1,000°/s for elbows and 5.5 m/s for sideways shoe travel.
- Load transfer, stride depth and recovery delay are estimates. The model does not yet solve muscle torques, friction, falls or whole-body collisions. The receiver has one return route. Only the runner’s approaching shoe is modeled. The shoes are boxes 9.4 cm tall. The recovery uses a 3.5 m/s lift and up to 5 cm of extra clearance. It models one contact with a moving obstacle, with no reciprocal impulse to the fielder. The bag measures 18 inches square and 3 inches high.
- The glove starts tipped down 25°. The requested turn takes at least 120 ms and peaks at 540°/s. The face is limited to 105° from the forearm. The model uses a circular opening without fingers or back leather. Pocket contact leads to control after 25 ms. The rim uses the live glove’s 15% normal restitution in the moving glove’s frame. Glove closure, grip loss and ball spin on impact still need measurements.
- This test covers straight and glove-side throws in the air and the force at first. Backhands, tags, short-hop picks, a second pickup, interference and other fielders are outside it. The JSON is a diagnostic export. The game's replay format is unchanged.

Before using the model in games, compare the [current checks and physical contacts](../PLAN.md#14-roadmap) on actual fielding attempts, including failures. Verify that the saved motion alone explains each touch and that the same simulation runs with recording off.
