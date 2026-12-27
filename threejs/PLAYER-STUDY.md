# How players run, catch and throw

This pass started with a problem visible from the stands. Even at a jog,
both arms swung like empty hands. Up close, the glove had a round back,
the collar stood away from the neck and the shoulders formed a shelf.
The jersey turned with the chest but the creases at the waist stayed put.

I stepped through short sequences from these eight recordings. Times are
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

## Walking the ball in

After a fly out, follow the infielder who receives the last throw on the
grass. In Broadcast, watch his stance narrow after he turns. In Action
cam, look for the throwing hand swinging past his hip. The glove stays
closed and follows a shorter arc. A return that looks like a walk from
high behind home can reach an easy jog at about 3.5 metres per second.

The catch used to keep both hands near the belt and set a new foot down
every 0.225 seconds for the rest of the play. After the last catch, touch
or tag, a fielder carrying the ball back in now takes steps timed to the
distance he covers. At a walk, the next heel lands before the rear toe
lifts. The hips rise over the supporting leg. At a jog, the knee bends
under the load and both shoes leave the ground briefly. If the recording
cuts away mid-step, the foot aims beyond the cut at the last measured
speed. This changes neither the recorded route nor when the play ends.

This applies to sustained carries on foot. A throw, a diving recovery
and the catcher's receiving stance keep their own footwork. For a slower
look, use half-speed playback. To check a true stroll and a normal walk,
`field-walk.test.js` also exercises straight routes at 0.8 and 1.38
metres per second with the same pose and ball code.

## The transfer from glove to hand

In [Atlanta and Miami, 20:18–20:22](https://www.youtube.com/watch?v=bpMXFUKR8Lc&t=1218s)
the outfielder brakes near the wall. His hips stay low as the glove rises.
Both hands come up together before he separates them, strides and throws.
The rear shoe comes up and around as his torso goes forward. Compare the
quicker return in [Atlanta and Cleveland, 1:38–1:41](https://www.youtube.com/watch?v=UGqCeA6FxXc&t=98s).
Even from the wide camera you can see the receiver adjusting his feet.

The old transfer pulled one hand to the other for an instant. The fingers
could remain open until the throw began. In a clean overhand exchange the
hands now share a moving target relative to the chest. The fielder turns
his head toward the throw, rolls the web inward and closes his fingers
around the ball. The glove peels away as the arms separate. A delayed
return leaves the hands together lower on the shirt until the stride.
An outfielder with a firm front foot can trail the rear cleat farther
behind the hip before landing on the same print.

For inspection, sample `fieldingAt` in `tags.js`. This is the pose and
ball the scene draws during possession. The handoff in `exchange.js`
uses the elapsed time from catch to release and the height of the pickup.
The original contact paths still handle underhand feeds, catcher throws,
dives, tags, bag plays and exchanges shorter than 420 ms.

## Following a throw from the feet

The [long-toss review](https://pmc.ncbi.nlm.nih.gov/articles/PMC8137765/)
describes how the legs, trunk and throwing arm work together. Watch a
fielder who has time to set his feet. Before this change the back cleat
usually lifted flat and the hand could reach its fastest speed well
before release.

The rear ankle now pivots about the front studs during the push.
The heel angle carries into the next step, while the lead foot braces.
The push shortens when the player has less time or space. The throwing
hand trails the chest until the last part of its arc. At the recorded
release the ball still leaves the same hand at the same spot. Quick
feeds, dives and plays on the bag keep their own timing.

This is skeletal animation fitted to a recorded play. It models the visible
sequence of a throw without calculating muscle forces. To check the timing,
sample the last 140 ms of each set throw in 5 ms steps. Compare when the
belt and chest turn fastest and when the hand moves fastest.

## Player builds

Players can share one of nine painted faces without sharing height or
shoulder width. Every player in an exhibition, a scheduled league game or a
practice game is drawn at his own height and weight. The exporters share one
rule (`physique` in `sim/crates/bb_game/examples/three_replay/body.rs`), so a
man of one size looks the same in all of them.

- **Height is to scale.** The base model stands 1.81 m from the ground to the
  top of his head, and grows 1.43 m for each 1.0 of `stature`. His head keeps
  one size. A 1.76 m man is drawn 1.76 m tall next to a 1.97 m man.
- **Width follows weight.** `build` goes with the square root of his weight
  for each metre of height. The waist, chest depth, hips and legs follow his
  weight for his height. How far those move the drawing is art direction.
- **Strength and speed** also change the chest, arms and waist a little, in
  an exhibition only. In a league those ratings belong to the scouts, so the
  recording leaves them out.

Recordings made before this carry no bodies for league players, and older
exhibitions have a smaller spread of heights. For a player with an ID and no
body, `profile(actor)` in `profiles.js` maps the ID to two made-up frame
dimensions. Without an ID, the viewer keeps a preset frame for the team, role
and slot.

**Umpires** have sizes of their own (`crew` in `profiles.js`), on the same
scale. The plate umpire is 1.84 m, a little under the average player. That is
the mean of the 119 umpires since 2015 with a listed height in the
[Retrosheet biographical file](https://www.retrosheet.org/BIOFILE.TXT), read
on 2026-12-24. They average 92 kg. The base umpires are 1.88, 1.79 and 1.84 m.

The optional `physique.stature` (0.90–1.17, 1.67 to 2.05 m) and `physique.build`
(0.92–1.13) scale the joint frame used for stride, reach and clothing.
They are ratios to the base model, not measurements in metres. Set them
consistently on every appearance of a player. The eight surface dimensions
below adjust the silhouette independently. The viewer blends two of five
sets of surface proportions when it creates the rig.

An actor can override any subset of the surface dimensions in `physique`.
These multipliers range from 0.86 through 1.24. For example,
`physique: { chest: 1.07, depth: 1.05, waist: 0.94 }` widens the chest,
adds depth and narrows the waist. The other fields are `neck`, `hips`,
`arm`, `thigh` and `calf`. Unspecified dimensions keep their generated
values. This is a viewer option. It adds no roster editor or save fields.

The close uniform follows the chest, seat, thighs, knees and calves.
The simpler distant mesh shares the same proportions. Compare players
with the same face in front and side views. The differences should
remain visible through a jog without changing hand or cleat targets.

The uniform fit in `profiles.js` applies after the individual proportions.
The cut takes more depth out of the chest than width across the shoulders
and tapers the seat, sleeves and thighs. The glove on a diving tag uses the
same sleeve thickness as the visible runner. Base umpires wear a plain polo
with room for the arms to hang beside the trouser seams. Only the plate
umpire has the extra chest depth of a protector beneath his shirt.

### Cleats and cuffs

Compare the low collars, broad forefeet and narrower arches in the
[What Pros Wear cleat photos](https://www.whatproswear.com/baseball/news/what-cleats-do-pro-baseball-players-wear-heres-your-2021-mlb-cleats-report-by-what-pros-wear/).
The viewer uses original panels in team colours. High socks expose the
ankle taper. Long trousers gather just above the shoe. At a distance the
one-piece player mesh keeps the light upper and dark sole. Umpires wear
black shoes.

In `cleat.js` the sections run from the toe to the heel in millimetres.
Keep the stud tips and the curved sole on the contact envelope in
`legs.js`. The bag solver checks the actual shoe triangles. A vertical
edge on the heel can lift a runner abruptly as he brushes a base. Check
the shoe from the side during push-off and from behind as he rounds a bag.

### After the stretch at first

Watch a long catch without a relay or tag. The back foot holds the bag
through the catch. His hips stay low and open to the bag until that foot
leaves it, so the back leg never has to be drawn longer than it is. As it
steps off, the hips unwind and that toe turns toward the throw. The glove foot stays planted. Once the back foot lands,
the player rises over both feet with his knees tracking over his shoes.
The ball should travel back toward his chest with the closed glove.
A man who is still running to the bag as the ball comes keeps running until
each foot can reach its place.

## Player looks

The recordings carry the code of each player's country (`country` on an actor).
`looks.js` draws his skin tone, painted face, hair colour, jaw and small changes
to his features from that country and his ID. He looks the same in every game
and in the dugout. His name plays no part, and men from one country differ
from one another as people there do.

- **Skin tone** follows the measured mean and spread for the Dominican
  Republic, Venezuela, Mexico, Panama and Colombia: whole populations in the 2010
  AmericasBarometer, rated on an 11-step palette
  ([Telles and Flores 2013, Table 1](https://perla.soc.ucsb.edu/sites/default/files/docs/2013_Not%20Just%20Color-Whiteness,%20Nation%20and%20Status%20in%20Latin%20America.pdf)).
- **The United States** follows the 2023 count of major leaguers: 6.2% Black
  and 40.5% players of color in all
  ([CBS Sports on the TIDES report card](https://cbssports.com/mlb/news/mlb-has-record-low-percentage-of-black-players-on-opening-day-rosters-for-second-consecutive-year)).
  About 72% of players that year were born there ([MLB](https://mlb.com/press-release/press-release-opening-day-rosters-feature-269-internationally-born-players)).
- **Estimates:** the tones for all other countries and groups, hair colours,
  facial hair, and the shades that stand for the 11 steps.

Ballplayers from a country may differ from its whole population. Players in
older recordings, and umpires, keep the eight looks in `profiles.js`.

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

In **Fielder**, choose **First baseman** and zoom in on his collar.
The dark undershirt should meet the piping on both sides and come to a
point at the top button. Turn the camera to check the edge under the
neckband. The opening and its trim follow the same curve. The inset is
part of the jersey mesh, so it follows the shoulders through a throw.

The close jersey blends two sets of positions and normals on the GPU.
The hem and numbers stay fixed relative to the underlying garment.
The catcher and umpires keep their separate uniforms. Distant players
keep the lighter field mesh. The folds are a small set of shapes, so the
cloth cannot bunch freely at the elbow or react to contact with a glove.
The face still uses the existing expressions and skin maps.

After exporting a replay, run `node --test athlete.test.js lettering.test.js locomotion.test.js field-carry.test.js field-walk.test.js gait.test.js ground-motion.test.js rig.test.js`
from this directory. The checks cover both glove hands, catches, throws, the walk back, reverse
seeks, shoe placement on steps, and pose agreement at 30, 60 and 120 Hz.
These rates sample the same movement and do not measure GPU throughput.
