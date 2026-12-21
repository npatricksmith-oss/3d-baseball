# How a fielder carries a glove

This pass started with a problem visible from the stands. Even at a jog,
both arms swung like empty hands. Up close, the glove had a round back,
the collar stood away from the neck and the shoulders formed a shelf.
The jersey turned with the chest but the creases at the waist stayed put.

I stepped through short sequences from these six recordings. Times are
elapsed video times. The shapes and movement in the viewer are original.
The game still uses the [shared skinned athlete](./ASSETS.md). It ships
no samples, likenesses or animation clips from these videos.

## MLB The Show 26

| Recording | What to watch | What changed in the viewer |
| --- | --- | --- |
| [Boston and New York, 0:29–0:31](https://www.youtube.com/watch?v=W91jlBOD2-0&t=29s) | Watch the group jog away from the dugout. The players stay fairly upright. The glove hangs close to the hip while the bare arm has more room to swing. The elbows sit at different angles from player to player. | A jog between innings has less knee lift and recovers the heel behind the hip. Glove carry, shoulder turn and a glance toward the field vary by player. A fielder chasing the ball also has a shorter glove swing until he prepares to catch it. |
| [Los Angeles and New York, 0:32–0:36](https://www.youtube.com/watch?v=a6cpVa0ulvI&t=32s) | The pitcher looks up and widens his stance before his hands come together. The line from neck to sleeve slopes down. Pinstripes change direction across the folds above the belt. | The head leads the turn between innings. The glove-side shoulder hangs lower at rest. The collar follows the neck and the sleeve turns under at the cuff. The two sides of the shirt compress separately. |
| [Los Angeles and Philadelphia, 0:41–0:44](https://www.youtube.com/watch?v=V0KYpJqPmd4&t=41s) | The pitcher walks with the mitt outside his thigh. His stance widens and his feet settle. The glove swings inward toward the belt, then drops again. | On arrival between innings the knees soften, then the hands come in and relax. The glove has a narrow wrist strap, four raised leather finger sections and a laced web. Its angle changes as the wrist turns. |

## Fielding and running during a play

In the [throw to second at 2:18–2:20](https://www.youtube.com/watch?v=V0KYpJqPmd4&t=138s),
the catcher plants wide and pulls his glove arm in. The infielder gets low
to receive the ball, then moves away with the glove still coming up.
The [replay at 2:26–2:29](https://www.youtube.com/watch?v=V0KYpJqPmd4&t=146s)
shows how far the runner pitches forward to leave first.

In the viewer, look for a fly to the outfield followed by a return throw.
The receiving fielder presents the glove early and brings up his bare hand
a little later. The elbow gives on contact. On overhand throws the lead
arm tucks near the ribs while the throwing arm accelerates, then drops as
the rear foot comes through. Dives, tags and reaches across a bag retain
their own contact poses. The recorded flight and possession times stay put.

Compare the arm swing on a walk to first with the sprint on a single.
At a jog the elbow stays closer to the ribs and the forearm folds up.
At a sprint the hand moves inward as it rises. Watch a hitter overrun first,
turn and walk back. Even a brisk return needs a rolling heel and time to
rise over the supporting foot. The walk uses the direction back down the
line as well as speed to keep this step distinct from a jog.

## Other movement references

| Recording | Observation and application |
| --- | --- |
| [Red Dead Redemption 2, 2:41–2:44](https://www.youtube.com/watch?v=Dw_oH5oiUSE&t=161s) | In the rear walking view the hands pass low beside the hips and the head stays quiet while the shoulders rock. The viewer gives the forearm a little delay and limits how much the head follows the chest. |
| [The Last of Us Part II, 8:46–8:48](https://www.youtube.com/watch?v=btmN-bWwv0A&t=526s) | In the street the upper body stays pitched into the move while the elbows recover and the head looks ahead. Between innings the initial forward lean follows acceleration and eases as the player reaches a steady pace. |
| [EA Sports FC 25, 4:04–4:06](https://www.youtube.com/watch?v=QrID0EA3hhI&t=244s) | Three players running toward the camera carry their elbows differently. In the closer view the shirt folds diagonally at the waist. The baseball jersey has two shaped creases driven by shoulder height and the twist between the belt and chest. |

## Checking the result

Watch a change of sides and follow the glove through the last step. Then
scrub backward over the same stop. The motion comes from replay time,
distance and speed, so the wrist and shoulders return to the same pose.
Check the pitcher's collar in Broadcast and follow the sleeve through
release. The helmet and mask keep their original clearance.

The close jersey blends two sets of positions and normals on the GPU.
The hem and numbers stay fixed relative to the underlying garment.
The catcher and umpires keep their separate uniforms. Distant players
keep the lighter field mesh. The folds are a small set of shapes, so the
cloth cannot bunch freely at the elbow or react to contact with a glove.
The face still uses the existing expressions and skin maps.

After exporting a replay, run `node --test athlete.test.js locomotion.test.js field-carry.test.js gait.test.js`
from this directory. The checks cover both glove hands, catches, throws, the walk back, reverse
seeks, shoe placement on steps, and pose agreement at 30, 60 and 120 Hz.
These rates sample the same movement and do not measure GPU throughput.
