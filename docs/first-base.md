# Can he catch it and stay on first?

Two events have to overlap. The first baseman must have control of the ball and a foot on the bag. If he steps off to make a catch, his first chance for a force comes when he gets back. A runner who beats him there is safe.

This [Rust experiment](../sim/crates/bb_game/src/live/first_base.rs) starts at release on a fair grounder. It runs separately from league games, saved plays and the Three.js viewer. It is the first test of the [physical player model](../PLAN.md#0-purpose).

## Run the comparison

From `sim/`, run the [example](../sim/crates/bb_game/examples/first_base.rs) to print eight races. The second command writes a diagnostic trace for inspection. The third checks the movement, contacts and calls alongside the two existing first-base tests.

```sh
cargo run --locked -p bb_game --example first_base
cargo run --locked -p bb_game --example first_base -- --json > /tmp/first-base.json
cargo test --locked -p bb_game --lib -- body:: first_base:: \
  first_baseman_keeps_his_foot_on_for_a_throw_only_the_stretch_can_reach \
  first_baseman_leaves_for_a_throw_beyond_his_stretch
```

**Read across a row.** “Old reach” applies the live stretch formula at the height and time of the glove crossing. It is a distance comparison only. The full [live baseline](../sim/crates/bb_game/src/live.rs) also moves a fielder and can credit a touch within 60 cm of first. The two baseline throws travel 36 m across the diamond, aimed 1.95 m wide at 36 m/s and 3 m wide at 20 m/s. The experiment uses a left-handed thrower to put the glove toward +Y. A right-handed thrower faces the mirrored throw.

“Offset” measures ball centre to pocket centre when the ball crosses the moving face. At control, “Sole gap” measures the shorter distance from either shoe to the raised bag. “With ball on bag” gives the first time possession and a bag touch overlap. Compare that time with the runner's arrival. A dash means the event never happened in this exercise.

## How the play happens

1. **Read the throw.** After his reaction time the fielder takes one look. He projects the ball from that observation using the existing throw physics. An adjustable sideways error changes the read while the actual ball stays on its flight. He first considers a planted reach, then tries a shuffle if he expects to fall short.
2. **Move the body.** The [skeleton](../sim/crates/bb_game/src/body.rs) places the feet, lowers the pelvis to accommodate the legs and leans toward the glove side. It bends each knee and elbow within limits. The hand aims for a point it can reach at the end of each step. This keeps the elbow from snapping straight early on an overthrow. A target beyond reach leaves a measurable gap. The glove pocket sits on the forearm axis beyond the wrist.
3. **Test contact.** Rust finds the crossing between flight samples. The current effective radii give a pocket up to 6 cm from centre and a rim out to 12 cm. A rim strike loses speed and deflects. A clean miss continues on the original flight. Loose balls can bounce and roll through the runner's arrival. A ball in the pocket travels with the hand while the glove closes.
4. **Compare touches.** The receiver's sole and the runner's last stride are tested against the raised, rotated square. Rust refines lift and return times between samples. The [rules adapter](../sim/crates/bb_game/src/live/first_base/ruling.rs) sends touches in time order to the game's rules engine. On equal times the runner touches first.
5. **Inspect the evidence.** The trace samples the completed motion at 120 Hz and includes the event times. Coordinates are metres relative to first, +Z up. Times are seconds from release. Sampling can be skipped or repeated in any order. The call has no role in positioning the joints, glove or ball.

## Estimates and limits

The starting proportions scale [de Leva's male segment lengths](research/body/4-segment-parameters.md) to the player's stature. The arm-length multiplier is independent. The following choices are estimates for this drill.

- Elbows flex 4–145°, knees 5–135° and the trunk leans up to 30°. Hip and shoulder spacing, footwork and the 10.5 cm wrist-to-pocket offset are provisional. The model constrains lengths and some angles. It still needs joint speed, strength, balance and collision limits.
- A step takes 400 ms and a shuffle 380 ms. The player starts his return 60 ms after control. The receiver has one return route. The runner has a single shoe on a timed approach. The bag measures 18 inches square and 3 inches high.
- The glove face points toward the thrower throughout the exercise. Pocket contact leads to control after 25 ms. The live glove model uses 15% restitution normal to the rim in the moving glove’s frame. Glove closure, grip loss and ball spin on impact still need measurements.
- This test covers glove-side throws in the air and the force at first. Tags, scoops, a second pickup, interference and other fielders are outside it. The JSON is a diagnostic export. The game's replay format is unchanged.

Before using the model in games, compare the [current checks and physical contacts](../PLAN.md#14-roadmap) on actual fielding attempts, including failures. Verify that the saved motion alone explains each touch and that the same simulation runs with recording off.
