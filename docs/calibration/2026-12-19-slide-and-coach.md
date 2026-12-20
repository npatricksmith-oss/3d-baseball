# A close force at second and the coach at third

## What the original recordings show

Nathan’s [two observations](../../observations.md) refer to build `19cb21b8`.
I checked the binary timelines against the checksums in the saved manifests.
Neither recording has a coach decision. Later simulations can play out differently.

- [7855/113](../../saved-plays/seed7855-play113-20261208-011159.toml) ends the
  runner’s track at 3.465 s, 3.04 m short of second at about 8 m/s. The defender
  secures the feed at 3.549 s. The out signal follows at 3.904 s. There is no
  return throw. On `a059cb19` the force is at 3.549 s and the batter reaches
  first at 4.815 s. This example shows why the runner and fielder must both move
  after the touch. It cannot measure a throw delay.
- [7855/83](../../saved-plays/seed7855-play83-20261208-005950.toml) shows the
  runner near third at 8.507 s and home at 12.157 s. The old track alone cannot
  tell us what advice he got. On `a059cb19` the coach already sends him at
  7.440 s. The runner chooses to go, touches third at 7.890 s and scores at
  11.523 s.

## What changes

The force, scorer and umpire still use the rules touch. A runner from first
within 0.42 s of second at 5 m/s or more, at least 4 cm short, finishes the
slide even when recording is off. The speed and distance gates come from
the previous replay approximation. The remaining path ends at half entry
speed. Only the recorded track is extended. It cannot make him safe or
generate a second touch.

The pivot man steps 0.85 m to the side favoured by his motion, using the
usual acceleration and braking. He allows 0.12 s [E] of extra time for the
part of this step that cannot overlap his turn. This is a working estimate
on the scale of a plant, pending paired footage. It affects a throw to
first after this force, including the post-touch plant of a fielder who
carried the ball himself. A carried ball keeps its original transfer clock.
A man who has no play still clears the lane before jogging in. No interference
call or separate accuracy penalty was added.

The defense estimates the risk before the feed from visible progress and
speed. The actual step requires a force on the bag with the ball. A tag, an
appeal, a later possession and a flip to another base do not pay the cost.
Matched feeds with a runner close and well back check the same catch and
force, then compare release times to within two simulation ticks.

The coach now watches from the same box the viewer draws. He uses his own
noisy read of the ball and typical running ability. The runner uses the
observed flight on the way to third. Changing only the thrower’s intended
base must leave his path and opportunity to read the sign unchanged.
The [existing decision rule](2026-12-12-third-coach.md) gives only a binary
sign on a discretionary look home. The runner can change his mind, disagree
or look again. Advice and response share a tick. Three.js raises the hands
from that point and shows the choice on that look, even if a later look
changes it. A forced runner, a tag-up and a retreat do not get new advice.

## How to check

From `sim/`, run `cargo run --release --locked -p bb_game --example trace_play -- 7855 113`
and repeat with `83`. From `threejs/` run `npm run export -- 7855 --whole-game`
then `npx vite`. In Broadcast compare **Receive** with **Slide**, and use
**Coach** to see the sign beside the runner. Earlier exports without decision
fields have no invented signals. The save and timeline schemas are unchanged.

## What we measured

In the new 7855 game the force is still at 3.549 s. The heel reaches
second at 3.959 s and the batter touches first at 4.815 s. There is no
throw to first. The 7.440 s send and the runner’s choice on 83 still
agree. Two whole-game exports matched byte for byte. The original
recordings remain unchanged.

In 100 standard games (0–99), the coach gave 909 stops and 573 sends.
These are individual looks, including repeat looks on the same play.

| Coach | Runner’s own choice | Held after sign | Went after sign |
| --- | --- | ---: | ---: |
| Stop | Hold | 876 | 0 |
| Stop | Go | 11 | 22 |
| Go | Hold | 17 | 17 |
| Go | Go | 0 | 539 |

The sign changed 28 decisions. On the other 39 disagreements the runner
kept his choice. The viewer shows both reactions. These counts come from
`step_pitch` with recording on, grouping each `home_decisions` entry by
`advice.go`, `own_go` and `go`. They measure choices at the sign, before
any later decision or play at home.

The same sample contained 69 qualifying slides. None produced a subsequent
release by the pivot man. Two cases in the first implementation exposed
a carrier dropping his plant time on a one-tick decision to keep the ball.
Preserving that clock took away both implausibly quick throws. The
separate `dp_probe 100 0` counted 153 → 148 attempts through second, with
139 → 135 double plays. Across those attempts, average catch to release
was 0.734 → 0.733 s. The pool of attempts changed, so this average cannot
measure the step on an individual play.

To see the full throw, a diagnostic export used `Game::with_runner_speed`
with 9.6 m/s for even IDs and 6.4 m/s for odd IDs. In the game from seed 5
the feed on pitch 406 forced the runner at 3.282 s. His heel arrived at
3.818 s, the throw left at 4.116 s and first received it at 5.049 s.
These speeds are a stress test. The [ledger](../metrics-ledger.md) uses
the standard rosters throughout. The two sets added 0.04 and 0.01 runs
per team-game. The existing second-set timeout at seed 1000003297,
pitch 35 had identical traces on both builds.
