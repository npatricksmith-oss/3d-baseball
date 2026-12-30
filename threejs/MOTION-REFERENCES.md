# Gameplay study

Times below are elapsed times in each recording. The rebuild used
sampled gameplay frames to study movement and camera placement. The
viewer uses a [CC0 human model](./ASSETS.md) with original poses. No footage,
models, player likenesses or animation data from these games are bundled.

## MLB The Show 26 · Boston at New York

The [requested PS5 gameplay video](https://www.youtube.com/watch?v=W91jlBOD2-0)
was accessible for this pass. I sampled two sections, 00:20–02:30 and
08:00–11:00. These are observations from decoded frames.

| Video time | On screen | In the Three.js viewer |
| --- | --- | --- |
| [00:29–00:58](https://www.youtube.com/watch?v=W91jlBOD2-0&t=29s) | Fielders jog out with elbows bent and the mitt hanging low. The close view of No. 54 shows a dark brim shadow, broader shoulders than waist, short sleeves over elbow layers and fabric gathered above the belt. | Opposing arm drive, shaped faces and caps, tapered sleeves, jersey folds and a flatter treatment of the back numbers. |
| [01:02–01:13](https://www.youtube.com/watch?v=W91jlBOD2-0&t=62s) | The grey hitter keeps his hands by his face. His knee tucks before the turn. A low angle behind home gives way to a high view moving across the infield toward two converging defenders. | Game view cuts up from behind home after contact and follows the ball into the field. |
| [01:46–01:54](https://www.youtube.com/watch?v=W91jlBOD2-0&t=106s) | High hands, much flatter barrel and a bouncing front heel from the other box. | A heel tap pivots around the toe while the barrel rolls above the hands. |
| [02:11–02:19](https://www.youtube.com/watch?v=W91jlBOD2-0&t=131s) | Lower hands, more upright barrel, knee to belt height. A high angle down the line keeps the catcher and runner in view before panning to right. | Different starting grip heights, knee lifts and follow-through into the first steps. |
| [03:45–03:49](https://www.youtube.com/watch?v=W91jlBOD2-0&t=225s) | Rear close-up of the batter exploding out of the box with deep forward torso lean (~35–40°), low hips, rear shin pushing behind along the torso line, and strong opposite-arm drive. | Deep acceleration lean out of the box and from leads/ready stances, easing to about 23° at top speed. It first eased to 10–12°, which the owner found too upright on 2026-12-19. See [Feet on the ground](#feet-on-the-ground). |
| [06:00–06:08](https://www.youtube.com/watch?v=W91jlBOD2-0&t=360s) | Infielders break from their crouched ready stance toward a grounder down the line while the batter accelerates out of the box; arms widen slightly for balance as defenders decelerate into the play. | Low-hip break out of the ready stance, braking arm relaxation/balance flare, and safe lateral arm clamping on sharp turns. |
| [08:27–08:33](https://www.youtube.com/watch?v=W91jlBOD2-0&t=507s) | After a sharp pivot the shot down first shows the defender with glove up as the runner comes into frame. | The last feed opens wide and closes on the bag and approaching runner. |
| [08:30–08:36](https://www.youtube.com/watch?v=W91jlBOD2-0&t=510s) | Batter sprints through first base with high heel recovery, crosses the bag upright, then decelerates into shorter steps while leaning back before turning to walk back. | Braking lean-back during deceleration and shorter braking steps into a base. |
| [10:28–10:34](https://www.youtube.com/watch?v=W91jlBOD2-0&t=628s) | High socks and a bright elbow band. The barrel rocks much farther than the hands before the knee lifts, the front leg firms and the rear heel turns up. | The setup rotates around the grip, with sleeve and sock differences retained into the run. |
| [11:58–12:06](https://www.youtube.com/watch?v=W91jlBOD2-0&t=718s) | Runner rounds second on a smooth banana curve leaning into the turn with the inside foot on the bag, then shortens strides to brake into third. | Centripetal inward bank lean (`atan2(v·ω, g)`), curve look-ahead, and inside-foot (world left) bag touches on rounded turns. |
| [12:15–12:20](https://www.youtube.com/watch?v=W91jlBOD2-0&t=735s) | Outfielder sprints across the gap at full speed with high front-side knee drive, heel tucking under the hips, forward drive lean, and arms pumping from the shoulder with elbows near 90°. | High front-side knee drive, asymmetric forefoot strike under the body, 90° sprint elbow bend, and rigid running torso for fielders. |
| [16:04–16:07](https://www.youtube.com/watch?v=W91jlBOD2-0&t=964s) | Side profile of the batter's first steps out of the box: hips drop low, chest pitches sharply forward, and the rear foot comes through low under the hips right past the planted front cleat. | Low-hip acceleration drive phase with compact first steps and zero upward pop out of stance transitions. |
| [17:19–17:23](https://www.youtube.com/watch?v=W91jlBOD2-0&t=1039s) | Runner sprints into second and brakes upright with choppy steps onto the bag. | Smooth transition from top-speed sprint to upright/backward-leaning deceleration at a base. |

## Frame comparisons

I compared successive frames at quarter speed, matching release, catch or
foot contact. On the Show 26 walk away from first at 08:33–08:34.6 the
rear heel lifts as the other knee bends. In the Show 20 play at
13:15.8–13:16.9 the runner carries the next knee through the bag. These
informed the heel roll on the walk and forefoot push on the run. The
pitch and throw comparisons below also informed the split, elbow lead,
glove tuck and recovery step. The comparison frames stay outside the repo.

## Earlier gameplay notes

The following tables retain the earlier study. During this pass I
also sampled the windup and outfield return from the archived Show 18
recording, the Show 20 double play directly from YouTube, and the Show 22
set delivery from the archive after the direct Oakland download failed.

## MLB The Show 18 · Legends Team Gameplay

[Long Ball Beasts vs Mid-Century, PS4](https://archive.org/details/mlb-the-show-18-legends-team-gameplay-long-ball-beasts-vs-mid-century-the-show-18-gameplay-ps-4)

| Elapsed | What was visible | How it informed the motion |
| --- | --- | --- |
| 1:21–1:26.5 | No. 55 starts with hands low, rocks sideways and brings both hands up toward his face. At about 1:24.5 his front knee is up. The hands come down and split. He strides, folds over the plant leg, kicks the trail shoe up and begins to step through. No. 42 takes the pitch. | The long delivery has a rocker, high gather, leg tuck, late split and a separate recovery step. |
| 2:02–2:08.4 | The catcher changes the target, comes up a little, then sinks. The hitter flexes his knees as the barrel changes angle. Around 2:07 he plants and turns. The bat wraps high across the opposite shoulder. The catcher starts up after the swing. The wider shot shows the hitter leave for first and an infielder turn toward the grass. | A moving target in the squat, a delayed rise, a planted lead foot and a cut that keeps the first steps visible. |
| 2:10.5–2:15 | The right fielder settles and holds the glove above his head around 2:11.3. As he moves forward the mitt comes to chest height. The bare hand is high with the ball by about 2:13.3. He turns sideways, extends the glove, throws and finishes with the arm across the body and the rear foot up. | The fly-ball sequence separates tracking, closing the web, gathering at the chest, loading the bare hand and following through. See seed 1, play 7. |
| 2:45–2:52.7 | The next hitter, No. 14, is narrower and taller than No. 42. He leans over the plate with the barrel nearly upright. He takes the pitch and the catcher makes a return from low down. | Separate stance width, knee bend and barrel rhythm. The sample reel has balls put in play, so it has no catcher return on a taken pitch. |

## MLB The Show 20 · New Gameplay Today

[Game Informer on YouTube](https://www.youtube.com/watch?v=R85bNjYOPYw) · [Playback copy](https://archive.org/details/youtube-R85bNjYOPYw)

| Elapsed | What was visible | How it informed the motion |
| --- | --- | --- |
| [6:11.9–6:13.8](https://www.youtube.com/watch?v=R85bNjYOPYw&t=371s) | No. 20 starts compact, strides, braces on the front leg and raises the rear heel. Both hands go over the shoulder. He watches with his chest open before dropping his weight forward to go. | The upper body stays turned after the hips start to open. The first strides are lower than the run down the line. |
| [11:07–11:14](https://www.youtube.com/watch?v=R85bNjYOPYw&t=667s) | The pitcher in orange has a longer face, dark eyebrows and hair around the chin under the cap shadow. The stockier red hitter looks down, then up toward the mound. One sleeve stands out and his red socks show. | Separate jaw and build profiles, facial hair, sleeve lengths and sock heights. |
| [11:39–11:44](https://www.youtube.com/watch?v=R85bNjYOPYw&t=699s) | No. 9 is in the opposite box. He sets the bat near the back shoulder, lifts the knee high around 11:42 and coils the hands back. After turning through the pitch, one hand takes the bat back while the other reaches out. He leans toward first before the bat comes free about 11:43.6. | Vary leg lift. Fold the upper hand toward the ribs as the arms separate after the final bat sample. The Three.js bat ends at the last recorded sample. |
| [12:19–12:25](https://www.youtube.com/watch?v=R85bNjYOPYw&t=739s) | A middle infielder moves out onto grass, settles low as the outfielder approaches and bends again for the return. | Keep a receiver active beyond the first play on the ball. |
| [13:10–13:19](https://www.youtube.com/watch?v=R85bNjYOPYw&t=790s) | No. 22 starts with his hands high. His front toe lifts before the turn and he leans out of the box. Two infielders converge, a runner slides at second and the throw goes on to first. Around 13:16.5–13:17 the receiver reaches with glove and lead leg while his back foot stays near the bag. He steps away as the runner passes. | The relay has its own catch, turn and throw. The receiver stretches with one foot anchored at first. The runner's route and the endpoint of the throw still come from Rust. |

## MLB The Show 22 · Oakland at San Francisco

[GameSpot on YouTube](https://www.youtube.com/watch?v=boH0m36Gof4) · [Playback copy](https://archive.org/details/youtube-boH0m36Gof4)

| Elapsed | What was visible | How it informed the motion |
| --- | --- | --- |
| [0:14–0:22](https://www.youtube.com/watch?v=boH0m36Gof4&t=14s) | A player jogs out with a glove hanging by his side. In the box the grey hitter makes small changes in barrel angle with less movement at the hands. | Give the resting mitt its own orientation. Pivot the setup waggle about the grip. |
| [0:31.3–0:33.7](https://www.youtube.com/watch?v=boH0m36Gof4&t=31s) | No. 17 lifts his front foot and draws the bat upright. At about 0:32.1 the heel turns up, then the barrel circles back high. The chest tips toward first, the arms separate and the trailing leg crosses through as he pushes out of the box. | Keep the back toe planted as the heel lifts. Bring that leg through first and let the head trail the turn into the run. |
| [2:26.3–2:30.8](https://www.youtube.com/watch?v=boH0m36Gof4&t=146s) | No. 30 starts with a pronounced knee lift in the other box. The bat finishes high with one arm extended. As he breaks to the right the masked catcher rises and turns. A defender moves down the line to meet the ball. | Different stance and lift profiles, and a catcher who comes up to follow the play. |
| [2:41.5–2:45.3](https://www.youtube.com/watch?v=boH0m36Gof4&t=161s) | No. 47 pauses with the hands around waist height. The knee rises around 2:43.3, the hands separate as the leg goes out, the glove leads, then the chest folds and the rear shoe rises. The catcher remains low through the pitch. | Use a shorter set alongside the rocker delivery. Keep the glove and throwing arm distinct and the lead shoe planted through release. |

The times above describe the reference clips. In the viewer, pitch release
is always **0.000 s**. No clip timestamp is used to retime a simulated pitch,
collision, throw, bat sample or player track.

## Feet on the ground

A review of a whole game on 2026-12-19 found players sliding as if their
feet were not connected to the ground. For this pass I stepped through
real footage and Show 26 gameplay frame by frame, looking only at where
each foot is when it lands, where it is when it leaves, and what the hips
do in between. The clips are examples to look at. No measurement from
them is copied into the viewer.

| Clip | What was visible | In the Three.js viewer |
| --- | --- | --- |
| [A sprinter in slow motion, 0:47–0:55](https://www.youtube.com/watch?v=PH-3cHxXAK0&t=47s) | At toe-off the stance leg is one straight line from hip to toe, far behind the hips, with the heel well up. The other thigh is near horizontal. The foot lands only a little ahead of the hips, about a foot length or two. | At speed each foot stays down while the hips travel about a metre over it. It leaves behind the runner with the heel up and the knee nearly straight. |
| [A steal of second, 0:02.3–0:03.7](https://www.youtube.com/watch?v=Y8FNye5LBTc&t=2s) | The whole body leans about 45° for the first three or four steps. Each of those steps lands under or behind the hips and the rear leg finishes fully extended. | A player gaining speed lands each foot farther back and pushes longer, by an amount that follows the recorded gain in speed. A player losing speed lands ahead of his hips. |
| [A shortstop fielding a grounder and throwing to first](https://www.youtube.com/watch?v=9KsStpFQyjA) | He fields with his feet wide and his hips low. He gathers over the back leg, takes a long stride, pushes off the back leg and finishes over a braced front leg. | A fielder scooping on the move takes long planted strides and lifts each shoe clear to the next print. A fielder with time to set his feet sits back over the rear leg, then drives his hips toward the target and up onto the front leg. |
| [A crow-hop throw](https://www.youtube.com/watch?v=QpRxubqEXdw), [an infielder fielding and throwing](https://www.youtube.com/watch?v=IhcGhE6LssE) | Watched as whole clips for the same gather over the back leg and drive onto the front. | The same rule as above. A throw on the run keeps its running steps. |
| Show 26 baserunning: [one](https://www.youtube.com/watch?v=7iAWcMSuyDw) (a runner going to first, 0:20.6–0:23), [two](https://www.youtube.com/watch?v=aoQjYkeiUFA), [three](https://www.youtube.com/watch?v=xLAjr7iw3DU) | Watched to see how far behind the runner the game leaves each foot. | Compared with the viewer's batter running to first. |
| [A full game's baserunning highlights](https://www.youtube.com/watch?v=ekU-vKjm6yE), a runner at full speed from the side at [2:24–2:27](https://www.youtube.com/watch?v=ekU-vKjm6yE&t=144s) and a runner rounding third at [3:45–3:48](https://www.youtube.com/watch?v=ekU-vKjm6yE&t=225s). The owner sent this one after seeing the first pass. | At full speed the chest stays well ahead of the hips and the head ahead of the chest. The legs split wide from front to back. The pushing leg trails long behind with the foot coming up high, and the other leg reaches out ahead, close to straight, before the foot comes back to land. The arms swing through a big arc. Rounding third the runner leans hard into the turn and keeps his strides long and low. | A runner at full speed leans about 23° and more while he is still gaining speed. His legs open front to back: the pushing foot trails farther behind the hips with the heel up, the knee drives forward to about 70° instead of pumping up to 80°, and the foot reaches about half a metre ahead before it lands. |

After the first pass the owner still saw runners "quite upright" with legs
that "chop up and down instead of driving the body forward". Side by side
with the footage above, the viewer's runner leaned 11°, lifted his knee
to 81° with the shin hanging under it, and folded his trailing leg under
the body at once. The second pass changed those three things. He also saw
a leading runner's legs grow as he shuffled off first. The shuffle covers
more ground than his legs can span, and the leg bones had been stretched up
to 12% to reach the footprints. A running or leading leg is now held to its
own length: the foot comes off the ground sooner instead.

Pitchers and fielders now follow the same rule
([#203](https://github.com/npatricksmith-oss/3d-baseball/issues/203)). Their
legs had been drawn up to 14% too long as a pitcher followed through, a
fielder strode into a throw or a first baseman stretched. A foot braced for
a throw or held on a bag cannot move, so the hips go to it. He sinks into
the stride over 0.15 s and rises out of it. A pitcher's back toe leaves the
rubber once that leg is straight, and he steps back out of his finish a
little lower. The 0.15 s and the 6 cm the pitcher sinks are our choice, with
no source.

An outfielder at the foot of the wall used to lean back into it as he threw.
`wall-room.js` brings his trunk, hands and shoes to the near side of the
padding and folds the elbow, for a short throw. The ball still leaves from
the recorded point.

The viewer still draws what the simulation recorded. Where a recording
puts a standing runner straight into a jog, as on a walk-in after a hit
batter or the trot after a home run, no push from the ground could
explain it and the stride does not pretend to make one.

A runner getting up from a dive back to first steps onto the bag. That
foot is set down on top of the bag from above, and the other foot stays
up while it swings in beside the bag and then comes straight down. Aimed
at the dirt under the bag, the first foot came in below the bag's top and
through its side, and the fit to the bag snapped it up 9 mm in a single
frame. That showed once leads started behind the baseline (#422) and the
dive came at the bag from a new direction: the shoe check failed on
pickoffs in games 7, 15, 23, 30 and 35.

## Running at full speed and out of the box

On 2026-12-20 the owner watched the running again and said three things:
the legs do not extend far enough behind, the players look stiff, and
the change from hitting to running is still off. He sent a list of clips
of big-league hitters running to first and asked for the running to be
modelled on them. I stepped through each clip frame by frame. As before,
the clips are examples to look at and no measurement is copied.

| Clip | What was visible | In the Three.js viewer |
| --- | --- | --- |
| [Simpson beats out a routine grounder](https://www.youtube.com/watch?v=d5BdwlQqbcA), the side-on close-up at 0:01.4–0:03.6 | A step lands about every 0.23 s and both feet are off the ground between steps. As each foot leaves, that leg is one long line from hip to toe, 45–50° behind upright. Straight after, the shin folds up so the heel is at seat height by the time the other foot lands. The front thigh is 60–70° ahead with the shin hanging under the knee. The foot lands a little ahead of the hips. The hands travel from the hip to the chin, and the back arm opens long behind with the elbow up. The shoulders turn against the hips. | The foot stays down until the leg is nearly straight behind the runner. The thigh trails about 37° behind upright, where it was 24°. The heel then kicks up toward the seat before the knee comes through. |
| [Fastest runners from home to first](https://www.youtube.com/watch?v=Jqid92KzwjU), Witt at 0:06.3–0:07.9 from the side | The best single look at a full stride. The rear leg is long behind him with the knee nearly straight. Right after the push the shin flicks up to level or higher while the thigh still points back. The chest turns with every stride and the shoulders rise and fall a little. | The chest turns farther against the hips at speed, the shoulders rock, and the trunk dips as each foot takes the weight and rises through the push. Fielders run the same way. |
| The same reel, Trout at 0:14.9–0:19.4 | Contact at 0:14.95. He is tipping toward first by 0:15.4. His first drive steps at 0:15.6–0:15.8 have the chest about 50° forward, the front knee deep under it and the rear leg stretched straight behind. The bat is still trailing in his bottom hand and he lets it go near 0:15.9. He holds about 40° for a second and is up to 20° a second after that. | See the next three rows. |
| [Gardner out by a hair](https://www.mlb.com/video/statcast-gardner-out-by-a-hair-c1797131383), the replay from behind home at 0:18.6–0:20.7, left-handed | Contact near 0:19.07. He never stands up after the swing. As the bat comes round his back foot is already off the ground and crossing toward first, and it lands 0.4 s after contact. The chest is at 45° by 0:19.6. The bat is let go low and behind him. The first steps land 0.26, 0.2, 0.2 and 0.2 s apart, quick and short, and each pushing leg finishes in a straight line with his back. | The back foot comes through and lands toward first while the front foot stays down behind it, turned on the ball of the foot with its heel up, pushing. The second step comes a quarter of a second after the first and the next three are quick. Before, the front foot left the ground as the back foot landed, and he hopped with his feet together. |
| [Acuña sprints to first](https://www.mlb.com/brewers/video/statcast-acuna-s-sprint-speed-c1978692883), close from the first-base side at 0:09.3–0:11.5, right-handed | The bat wraps high behind his head while the chest is still turning. The front foot stays down and pivots, and the back leg comes through as the first step. At that step the chest is tipped 45–50° toward first with both knees deeply bent. The bat is let go low and behind with the bottom hand. | The chest tips toward first steadily from the end of the swing through the second step. Before, he stood upright until 0.4 s after contact and then folded forward in a tenth of a second. |
| [Ichiro legging out infield hits](https://www.youtube.com/watch?v=LPyhx1p5sQY), closer looks at 7:10–7:16 and 10:45–10:52 in slow motion and 16:02–16:06 at full speed, left-handed | He is already drifting toward first in the swing. The chest is over the front knee right after contact, the back leg crosses as step one, and the bat trails low in the bottom hand for two steps before it falls. | The top hand comes off the bat and drops past the body. Before, both hands reached out in front of him together. |
| [Simpson races to first on a bunt](https://www.mlb.com/video/chandler-simpson-races-to-first-on-bunt-single), from behind at 0:18–0:20.3 | The trailing heel kicks up to seat height every step, with the sole facing back and up. He keeps his forward lean all the way to the bag. | The same heel kick as in the first row. |
| [Witt's inside-the-park home run](https://www.youtube.com/watch?v=8mJaUa9zpYI), the tracking shot at 1:20–1:30 | He leans 20–25° into the turns at second and third with the whole body, from the feet, and keeps his strides long. | Both the planted and swinging foot follow a line outside the hips as the runner banks. On a home run trot the heel stays behind the hip longer and the knee comes through lower than at full speed (#392, #393). |
| [Getting out of the box, right-handed hitters](https://www.youtube.com/watch?v=ZxvGEECGJZQ) and [getting out of the batter's box](https://www.youtube.com/watch?v=4vvUYMD6LTU), two coaching videos | Finish the full swing. Drop the bat, never throw it. The first step is with the back foot. Get into a running position as quickly as you can and do not stand up tall. Run through the front of the bag and only then slow down with short steps. | The same first steps as above. |
| [Hamilton beats out a grounder](https://www.youtube.com/watch?v=07oGjRYpEg0) and [running through first base](https://www.mlb.com/video/running-through-first-base) | The camera on Hamilton is too high and wide to see his stride. The second is children learning the rule in a gym. | Not used. |

The list also had a frame-by-frame study of a Mickey Mantle drag bunt.
That video is copy-protected and could not be opened, so it was not
watched. Three pictures in the list had no link behind them.

Side by side with these clips, the viewer's runner before this pass left
the ground with his knee still bent 40° or more, never let a hand pass
behind his hip, and held his trunk at one angle like a plank. He now
pushes off a nearly straight leg, his foot trails about 65 cm behind his
hips where it was 58, his heel comes up to about 66 cm where it was 58,
and his elbow closes to about 60° in front and opens to about 120°
behind. These are still short of the clips, where the foot trails close
to a metre. The viewer's legs are held to their own length, and the
recorded runner covers less ground per step than Witt does.

On a home run trot the cleat lands under the belt. The heel rolls up
as the hips pass the planted toe, and the leg trails behind as the
opposite knee comes through. At 4.8 m/s the line from halfway between
the ankles to the hips averages about 23° forward of vertical, up from
6°. The rear elbow swings behind the belt as the opposite hand comes up.

In this [side view of a treadmill runner](https://github.com/zzzhushi/running-gait-analysis/blob/14cb02910007fcbabc70a5585e2206a0d3e3fca7/docs/validation/assets/overstride-timebase-male_side-frame-120.png)
the shoulder stays just ahead of the hip. Use the picture as a visual
guide to posture. In the viewer the torso leans about 14° at a trot
and 20° at a sprint. The pelvis tilts forward with the lower back.
The belt sits higher at the back, with the jersey hem and both trouser
seams moving with it. The runner straightens as he brakes. A walk to
first keeps its easy jog.

Fielders use the same stride, arm swing and belt position while chasing
the ball. As they turn to face the ball, they shorten the arm swing and
settle the belt before the glove reaches across the knees. The pickup,
catch and throw still use their own foot placements and timing.

Hitters in these clips carry the bat in the bottom hand for a step or two
and drop it behind them. The viewer does the same (`bat-carry.js`, #204).
The top hand lets go as the recorded swing ends, and the bottom hand opens
0.42 s later, about 0.75 s after contact. Trout lets go about 0.95 s after
contact. The 0.42 s is an estimate that fits the first two steps.

In the recording the hitter's body starts for first 0.2 s after contact,
and the bat finishes its follow-through 0.14 s after that. The bat used
to finish in place over the plate while he left. The owner ruled on
December 20 that the bat's finish goes with the hitter, so the recording
now moves each bat sample as far as he has gone from his spot in the
box: 12 to 19 cm by the end of the swing.

The owner also saw, in the first pictures of this pass, that the hitter
got into his crouch before he started to move, and that his knees then
chopped up and down. The hitters in the clips bend while their legs are
already pushing them toward first. The viewer's hitter now bends and
sinks with the ground he has covered: he is nearly upright until he has
gone a shoe length, about half way down after half a metre, and fully
down in his drive after 1.2 m, about when his second step lands. His
first steps stay low, with the foot coming up toward the seat only as he
gathers speed. Judge this from a camera that stays put. A camera that
follows him hides how far he has travelled, and any run then looks like
running on the spot.

A follow-up pass on 2026-12-20 smoothed the swing-finish into the first
ten steps alongside the simulator's slower, momentum-building runner
starts. The bat-release arc now uses a normalised Bezier midpoint and
hands off to running arms over a longer window while chest unwind eases
steadily out of the follow-through. Rather than dropping deeply at the
hips and folding forward over a level belt, the pelvis now pitches
forward with the torso during acceleration (`hipPitch`), torso lean
builds smoothly without waist folding, opposite-arm drive engages on the
first steps out of the box, and the crossover step times off ground
covered (`0.32 m`) with a calmer initial launch cadence so the opening
steps open cleanly into the full sprint stride.

The owner flagged a left-handed hitter on a hit whose legs passed
through each other (play report #114). It was every left-handed hitter
who left the box, running or walking. First base is behind his front
shoulder, and his front foot is planted toward the pitcher with its toe
at the plate, across the lane the back foot needs. The back foot went in
a straight line to a print on the far side of it, which took one shin
through the other. A quarter of a second later the front foot's high
first step came up through the other thigh.

A left-handed swing turns the hitter toward first. The viewer's front
foot now spins open on its heel as the swing comes round, until it
points up the line. The back foot then comes
past it on its own side and lands beyond its toe, and the front foot
follows low on the other side. A hitter given first base turns his front
foot out the same way before he steps. The clips above were not watched
again for the front foot's turn. Its angle and timing are chosen so that
the legs and shoes clear, and still need checking against Gardner and
Ichiro. The middles of his shins and thighs stay
16 cm or more apart, where they met before. A right-handed hitter's
never come within 28 cm. A foul he starts to run out is stepped the same
way as a ball in play, including when the recording stops a moment after
the swing.

Watch the first steps out of the box from behind the plate, from the
first-base side and from above before calling them right. From the open
side a leg passing through the other looks like a leg passing behind it.
Then run the 35-game check of the shoes (`runner-games/`):
the shins can be clear while a toe still clips the other heel.

With the slower start in #443, the left-handed hitter's back foot
needs more room to pass the front toe as the heel rises. The crossover
now aims for 34 cm of sideways clearance at the planted ankle, up from
26 cm. The landing spot stays the same so the leg can reach it.
On sharp turns away from the bases, the runner takes longer to fold
the trailing leg after push-off. When the supporting shoe is on a bag
and the other foot strides past it, that foot swings up to 4.5 cm
farther out to clear the raised shoe (#496).

## Leading off and moving on the pitch

The owner's brief of December 21 describes what a runner on base does on
every pitch: a still **primary lead** while the pitcher holds the ball, a
**secondary lead** as the pitch is thrown, then a different move for each
way the pitch ends. He sent two coaching videos with it,
[How to Take a Lead From First Base](https://www.youtube.com/watch?v=yHhqjPTkLeE&t=2s)
(Ultimate Baseball Training) and
[Primary and Secondary Leads](https://www.youtube.com/watch?v=4_1yyhAaT_8)
(Ripken Baseball). The poses below follow his written brief. The videos
could not be played in the build environment, so no frames were sampled
from them.

Before this pass every runner stood in one upright stance with his
forearms held out, whichever base he was on. He turned up the line a third
of a second before the pitch reached the plate, and after a taken pitch he
walked back to his base with his back to the infield.

| The brief | In the Three.js viewer |
| --- | --- |
| Primary lead: a low, balanced half-squat. Feet wider than the shoulders, knees bent, hips hinged, arms relaxed and a little bent in front of the thighs, chest to the infield, head turned to the pitcher. | The runner sits lower with his feet about three quarters of a metre apart and both flat. His arms hang in front of his thighs with a small bend. His chest stays to the infield and his head follows the ball in the pitcher's hand. |
| First base: taut and coiled, chest square. Second base: the loosest and most upright, chest angled to home. Third base: chest to the infield, a quiet walking lead down the line. | Each base has its own stance. From first he sits lowest and square to the line. From second he stands a little taller with his chest turned toward home. From third he turns partly down the line and takes narrower walked steps as the pitch is thrown. |
| From second the head swivels to check the middle infielders, then locks on the pitcher. | As he walks out to his lead from second he looks over the shoulder nearer third for the shortstop, then watches the pitcher. |
| Secondary lead: side shuffles with the hips and head level, feet never crossing, landing wide as the ball reaches the hitting zone. | The foot nearer the next base stays in front. The front foot reaches out and the back one closes up close behind it, so the feet are at most about 1.35 m apart in mid-step (1.5 m before [#203](https://github.com/npatricksmith-oss/3d-baseball/issues/203)). The hips keep one height through the shuffle. That front foot lands as the pitch arrives, with the feet wide. Either shoe is in the air for at least 0.16 s, and a step beside the bag takes 0.24 s to clear its edge (both our choice, with no source). |
| Pitch taken or missed, including the [return report](https://github.com/npatricksmith-oss/3d-baseball/issues/642). | He follows the pitch to the mitt and brakes. He glances toward the bag, rises and loosens his arms as he steps back, then looks in again. The hips and shoulders turn opposite ways with each step. His chest stays toward the infield. |
| Ball hit: hips snap toward the next base, the left leg crosses over, the chest drops into a sprint lean. | He stays in his lead until the recording shows him run, which is after the ball is hit. Then his left leg crosses over and he turns up the line. He no longer turns before contact. |
| Fly ball or line drive: stop partway in a light athletic stance, facing the fielder, ready to go either way. | A runner the recording stops between two bases waits with his feet apart and his knees bent, and turns his chest part of the way toward the ball. |

**The jump on a steal (#243).** From the steal of second in the table at the
top: his body leans hard and each of his first steps lands under or behind his
hips. The right foot goes first, in a jab step: 48 of 52 major
league runners in [Kato and others](https://www.jstage.jst.go.jp/article/iarshs/3/0/3_21/_article/-char/en)
started so, and none crossed over first. The viewer lifts the right shoe a
little, turns it to the next base and puts it down a short way toward it. The
left leg pushes all that time and then crosses over. Then the right leg pushes
until his hips are well past it. [Miyanishi and Endo](https://ojs.ub.uni-konstanz.de/cpa/article/view/6058)
timed 0.56 s for the push of the left leg, 0.25 s for that of the right one,
and 3.5 m/s at the end. The recording is quicker than that, so the order is
from the source and the times are not.
Not from a source: how far the jab step goes (0.16 of his height) and how high,
how far he has come when the left foot lands (0.86), how far past the
right foot it is (0.62), and how long he stays low (about a second). When he
goes and how fast he runs are the recording's.

The simulation sets the return path and when the runner reaches his
primary lead. On the way back to third he comes inside the foul line
([#488](https://github.com/npatricksmith-oss/3d-baseball/issues/488)).
The viewer varies the line of footfalls by up to 9.5 cm to either side
of the usual prints. It leaves the recorded hip position on the field
unchanged. Each shoe keeps its placement until it lifts.

Parts of the brief still need changes to the simulation.

- The leads from first (3.1 m) and second (4.1 m) are inside the brief's
  ranges. The lead from third (2.1 m) is one to two metres short, and the
  runner on second stands on the base line, not behind it on an arc
  ([#486](https://github.com/npatricksmith-oss/3d-baseball/issues/486)).
- The secondary lead is the same move from every base. The runner is still
  travelling at about 3 m/s when the pitch arrives, so his back foot has to
  keep following. A real runner has landed by then. From third he
  side-steps, where the brief asks for a walking lead
  ([#487](https://github.com/npatricksmith-oss/3d-baseball/issues/487)).
- A foul ball ends the recording at the call. The walk back is the viewer's own (#121, #248)
  ([#489](https://github.com/npatricksmith-oss/3d-baseball/issues/489)).
- There is no freeze on a line drive and no contact play from third
  ([#490](https://github.com/npatricksmith-oss/3d-baseball/issues/490)),
  and no wild pitch or passed ball
  ([#491](https://github.com/npatricksmith-oss/3d-baseball/issues/491)).

### Tagging up on a fly ball (#245, #492)

Before 2026-12-25 a runner who went back to his base stood straight on it, the
way he arrived, often with his back to the next base. He turned only as he set
off. `tag-up.js` now draws the owner's brief (issue
[#492](https://github.com/npatricksmith-oss/3d-baseball/issues/492)) and these
coaching guides. All of them are for youth and school teams. No film of a major
league runner was measured.

| Source | What it says | In the viewer |
| --- | --- | --- |
| [Hopkins Area Little League coach's guide](https://cdn1.sportngin.com/attachments/document/0027/8428/HALL_Coaches_Reference_Guide_to_Baseball_Fundamentals.pdf), "Tagging up (which way to face)" | At third the left foot is on the bag and the right foot on the line, and he faces the catch. At second he faces the left-field fence on balls to left and center, and the first-base dugout on balls to right. From first he rarely tags. | He opens his hips and chest to the ball, up to 66 degrees to the side of the foot on the base and 43 to the other side. Head and eyes do the rest. |
| [Base running tag ups and situations](https://cdn2.sportngin.com/attachments/document/0011/2204/Base-running_Tag_Ups.pdf) | At third the left foot is the one he pushes off, with his hips lined up to home. On a ball down the left-field line it is the right foot. | The same. |
| [Elite Athlete Consulting, Tagging at 2](https://www.eliteathleteconsulting.com/tagging-at-2) | On a ball to right field: left foot on the base, hips a little open, a look over the left shoulder. He pushes off with the left foot and stays low as he squares to third. | The left foot at second on every ball, as in the owner's brief. |
| [Third base tag up drill](https://www.newdiamondsports.com/drills/third-base-tag-up-drill) | A foot on the edge of the base, body turned to see the ball, ready to sprint. "Push off the base low and hard, like a sprinter's start." | His hips drop and he leans toward the next base. The foot on the base comes through first. |

No source gave these, so they are estimates: the right foot on the base at
first, how far apart his feet are (0.5 of a metre), how far his hips drop (12.5
cm, about half of that until a second before the catch), and the time he takes
to get set (about half a second). The recording has him on the middle of the
base, so his hips are drawn up to 19 cm ahead of it. When he gets there and
when he goes are the recording's. He gets set only if the ball is still in the
air for 0.3 s and he is on the base for 0.45 s.

## Stance, stride and swing

For [#231](https://github.com/npatricksmith-oss/3d-baseball/issues/231) 40
swings of two games were measured as they are drawn, for both boxes, and
compared with two lab studies already in
[docs/research/swing](../docs/research/swing/swing-synthesis.md): Fortenbaugh
2011 (33 professionals against live pitching) and
[Welch et al. 1995](https://www.jospt.org/doi/pdf/10.2519/jospt.1995.22.5.193). The bat
and both hands are the simulation's around contact. Hips and shoulders: 0° faces the plate
and 90° the pitcher.

| Measure | Studies | Viewer before | Viewer now |
| --- | --- | --- | --- |
| Hips at contact | 77° | 87° | 76° |
| Shoulders at contact | 75° | 39° | 63° |
| Most the hips lead the shoulders | 18° to 22°, 0.10 s before contact | 54°, 0.03 s before | 24°, 0.07 s before |
| Fastest hip turn | 581°/s, 0.07 s before contact | 853°/s, 0.03 s before | 632°/s, 0.05 s before |
| Fastest shoulder turn | 766°/s, 0.06 s before contact | 1,094°/s, at contact | 850°/s, 0.03 s before |
| Front knee bend at contact | 15° to 18° | 41° | 18° |
| Front knee bend 0.08 s after | 11° | not measured | 10° |
| Head away from the pitcher at contact | 47° | 28° | 46° |

The shoulders used to stay shut and then whip round after the hips, with the
front leg still bent. The trunk was twisted more than 55° in about 130 pictures
of each game tested. That no longer happens. What is still off: the shoulders
are about 10° behind the study at contact, because the hands must stay on the
simulation's bat, and the head still moves about 15 cm back from the plate and
in again as the hands come through.

The clips are 27 MLB swings and misses (13 left-handers, 14 right-handers) and
9 taken strikes of August 15 and 16, 2026, found through the MLB stats API and
read at 15 frames a second from the center field camera:

- The front foot leaves the ground 0.15 to 0.4 s *before* the pitcher lets go,
  about 0.25 s in the middle. It lands 0.26 to 0.33 s after. The viewer picked
  it up 0.1 s after the release.
- 8 lifted the knee about to the belt, 12 about halfway, and 7 took a short
  step. Now each hitter has one of these three, in about these shares.
- 10 took the top hand off the bat, 0.15 to 0.25 s after it crossed the plate.
  So do about 4 in 10 of the viewer's hitters.
- All 9 who took the pitch strode just as on a swing. Then they stayed closed,
  leaned over the plate, followed the ball into the mitt and held still about
  half a second.

Each hitter's stance, stride, lean, bat angle and finish come from his player
ID (`hittingForm` in `profiles.js`), so he looks the same all year. The ranges
of the stance are estimates [E], kept to what leaves the barrel clear of his
helmet. In the stance he is still almost motionless. He keeps his eyes on the
spot where he met the ball for 0.08 s [E], from one slow-motion clip
([research note](../docs/research/swing/13-betts-clip-stance.md)).

### The whole swing next to real hitters

On December 26, 2026 fresh readers, who did not know what had changed, compared
pictures of our swing with frames of nine MLB hitters, five times over. The
frames are from MLB.com clips and are not kept here. They show four camera
angles, both boxes and eight moments from the stance to the finish. Only what most
of the real hitters do was changed. All of it is read by eye.

| What the readers saw | Real hitters | In the viewer now |
| --- | --- | --- |
| Hands in the stance | Behind the back shoulder, barrel tipped over the head toward the pitcher | The same (`WAITS` in `bat-look.js`). The game holds them at the chest, barrel straight up |
| Hands as the bat comes down | They drop 15 to 25 cm and go round clear of the body | The same. The game carries them so ([note](../docs/calibration/2026-12-26-hand-path.md)) |
| Finish | Hands as high as the head, barrel up | The same (`ENDS`). In the game the barrel hangs behind his back |
| Back foot | Up on the toe from contact on, sole to the catcher | The same. It rolls over the ball of the shoe and then its tip |
| Trunk | Leans over the plate and away from the pitcher at contact | About 17° and 19° |

The drawn bat is exactly the bat of the game from the start of the swing to 0.09 s
after contact, so what he hits and misses does not change (`bat-look.test.js`).

What is still different, largest first:

- As the bat comes down the front elbow bends 74 to 82°, and lab hitters bend it 60 to
  67°.
- At contact the front elbow is about as high as the shoulder. In most of the
  frames it is lower.
- The wrists bend more than in the photos, and the forearms make a wider V.
- In the finish his feet are a little closer together than those of most hitters.

## A pitch he takes, and first base on balls

The owner's recording of December 20 (seed 95791, the fifth pitch, ball
four) showed what the viewer did on a pitch the hitter does not swing at.
His front foot came off the ground as the pitch arrived and stayed there,
and he sank into a crouch he never left. On ball four he then twisted as
if finishing a swing, bent over like a hitter beating out a grounder and
ran to first with his knees up.

A hitter loads and strides the same way on every pitch, so a take cannot be
told from a swing early. The first correction kept both feet on the ground on a
take, and that gave it away. Since December 25 (#231) he strides on a take
too: the foot is down again before the ball gets to him, he holds still, and
he steps back into his stance as the catcher throws the ball back. Given first base
(ball four, hit by the pitch), he lets his hands come down, stands up out
of his stance, walks his first step out of the box and jogs to first
upright. Nothing of the swing or of the hard start out of the box is
used. The recording sends him at a jog that builds from standing and
stops on the bag (see [data-formats.md](../docs/data-formats.md),
Awarded bases).

He keeps the bat in both hands until he leaves the box, then tosses it
toward his dugout (`bat-drop.js`).

## A swing he starts and holds up

About three times a game a hitter starts his swing and holds it up, and one or
two more times he tries but the bat goes too far. The game brakes his bat, and
its recorded track ends 0.05 to 0.2 s after the swing began, at the latest
about 0.05 s after the moment the swing was timed to meet the ball. A whole
swing goes on for a third of a second (`STOPPED_S` in `review.js`). The viewer used to play this as a full swing. When the pitch
was ball four the hitter spun through a finish, flung the bat aside as if
he had hit the ball and ran a first step on the spot, and one shoe went
through his other heel (game 13, [#419](https://github.com/npatricksmith-oss/3d-baseball/issues/419)).

A hitter who holds up has strode, and his hips have begun to open with
his hands still back. Until December 25 he then ran the start of his swing
in reverse and was in his stance again 0.6 s after the bat stopped, with the
ball hardly in the mitt. His eyes never left the pitcher, and his hips went
from full speed to nothing in one picture.

For [#237](https://github.com/npatricksmith-oss/3d-baseball/issues/237) MLB
clips of held-up swings were read at 15 frames a second. Three show the pitch
at full speed from center field. A fourth, a slow-motion replay, was used only
for what the hitter looks at. Times are seconds from the picture in which the
bat stands still, good to about 0.07 s:

| Clip | Bat starts back | Stands up | Feet stay where the stride put them |
| --- | --- | --- | --- |
| [Angels hitter against the Yankees](https://mlb-cuts-diamond.mlb.com/FORGE/2026/2026-09/02/4448b044-faabeaee-28137ca1-csvm-diamondgcp-asset_1280x720_59_4000K.mp4) | about 0.3, then lowered to his belt | 0.3 to 0.7 | more than 1.5 |
| [Springer](https://mlb-cuts-diamond.mlb.com/FORGE/2026/2026-08/20/d2238126-deb11f70-54aebd80-csvm-diamondgcp-asset_1280x720_59_4000K.mp4) | about 0.1, at his shoulder by 0.2 | 0.1 to 0.4 | about 0.9 |
| [Schwarber](https://mlb-cuts-diamond.mlb.com/FORGE/2026/2026-07/06/bbf4b047-d26b8e88-3b65edfe-csvm-diamondgcp-asset_1280x720_59_4000K.mp4) | about 0.2, up again by 0.35 | 0.3 to 0.5 | about 0.5, then he steps out |

In all of them the hitter leans over the plate and turns his head with the
ball until it is in the mitt. The viewer now does this (`CHECK` in
`bat-drop.js`, times in between the three clips):

- His hips and shoulders slow down over the last 0.04 s of the bat's way and
  the next 0.06 s [E], so his body and his bat stop together.
- He holds the bat still for 0.2 s, brings it back to his shoulder in 0.35 s,
  and looks into the mitt for 0.25 s more. Both feet stay where they are.
- A bat that stopped out near the plate has up to 4 m to go back. In 0.35 s the
  barrel would move at 30 m/s, about as fast as a swing. So it takes up to
  0.6 s, while he looks into the mitt, and 15 m/s at the most [E].
- He begins to stand up as he looks into the mitt, about 0.12 m at the neck in
  0.4 s. The Angels hitter comes up about twice as far. His hands go down to
  his belt, but our bat goes back the way that it came, so more would pull our
  hitter's shoulders out.
- He steps back into his stance in 0.6 s and looks at the pitcher again.
- On ball four the game sends him about 0.7 s after the bat stopped. He
  stands up and goes from there: the bottom hand takes the bat straight from
  where it stopped to the toss ("The bat after a walk"), then a walking first
  step and an upright jog.

The way of the bat back is its recorded way in reverse.

Until December 26 the game stopped every bat while the barrel was still behind
him. Now it often stops out near the plate, as in the clips. In the Angels clip
the hitter's chest then still faces the plate, he is bent about 45 degrees over
it and his front arm is long. So from 0.065 s before contact the hips and
shoulders of a hitter who stops go on at a third of their pace, and he leans 13
degrees farther over the plate (`holdsBack` and `HELD_OVER` in
`batting-form.js`). A hitter who stops earlier than that is not changed.

## After a miss

A hitter who missed used to start for first in the last 0.08 s of his swing,
as if he had hit the ball. The recording keeps him at the plate, so his back
foot hung up to 20 cm in the air until he brought the bat back. Ten MLB
strikeout clips of August 15 to 22, 2026, all full swings and misses, were read
at 10 frames a second from center field. In none of them does the back foot
hang like that. Its toe, or the knee, stays at the dirt while the bat comes to
rest, and some take a step 0.4 s or more later. Now a hitter who stays at the
plate, after a miss or a foul ball, keeps both feet down (#237). How he brings
the bat back is as it was.

## Pitching delivery

[PR #76](https://github.com/npatricksmith-oss/3d-baseball/pull/76) studied a right-handed pitcher in
[Yankees at Giants, 6:13.5–6:15.1](https://www.youtube.com/watch?v=Zpz08Lab-7A&t=373s).
Its notes describe a brief pause with the knee at belt height, a long low
stride and an elbow level with the shoulders as the front foot lands.
The reference pitch takes about 0.7 s from the top of the lift to release.

[The delivery](./delivery.js) adapts those poses to the current skeleton.
The hips start turning before foot strike. The chest follows, then the upper
arm turns as the elbow opens. Shoulder and elbow angles guide the hand.
The body leans toward the recorded release point and the hand reaches that
point at time zero. The ball follows its original recorded flight.

The lead foot stays planted from 0.14 s before release until the back foot
is down. The next section has the finish.

### Stride, front leg and finish

For [#230](https://github.com/npatricksmith-oss/3d-baseball/issues/230) the
delivery was measured as it is drawn, on the slope of the mound, for 41
pitchers and situations in six games, left- and right-handed. It was compared
with two sources.

The first is a lab study of 19 American professionals:
[Oi et al. 2019](https://pmc.ncbi.nlm.nih.gov/articles/PMC6512154), Table 2.

| Measure | Study | Viewer before | Viewer now |
| --- | --- | --- | --- |
| Stride, share of his height | 82 ± 6% | 88% | 84% |
| Front foot lands on the closed side | 26 ± 11 cm (Japanese group 8 ± 11) | 2 cm open | 17 cm |
| Front knee bend as the foot lands | 45 ± 10° | 30° | 43° |
| Front knee bend at release | 38 ± 13° | 10° | 33° |
| Front knee bend just after (arm fully turned in) | 28 ± 14° | 12° | 26° |
| Trunk forward at release | 31 ± 6° | 42° | 36° |
| Trunk forward just after | 41 ± 8° | 52° | 50° |

The front leg used to land nearly straight and then bend after the pitch, up
to 35°. A real one does the opposite. The slope was the reason: the front foot
lands about 12 cm lower than the rubber, and the poses had been set on flat
ground. The moment after release is taken 0.04 s after it [E]. A study of 315
professionals has a shorter mean stride,
[78.3 ± 5.3%](https://doi.org/10.1080/02640414.2021.1949190) (from its
abstract).

The second is 21 MLB strikeout clips from May to August 2026 (11 left-handers,
10 right-handers), found through the MLB stats API and read at 20 frames a
second from the center field camera:

- The hips turn on well past the plate after the pitch. They carry the back
  leg up and out on the side of the throwing arm, to about the height of the
  belt, 0.3 to 0.45 s after release, over a nearly straight front leg. The
  viewer lifted that leg straight up behind him and set it down behind him.
- The back foot lands beside the front one 0.6 to 1.05 s after release, about
  0.75 s in the middle. The viewer put it down at 0.53 s. Now each pitcher
  has his own time, 0.71 to 0.82 s.
- Some pitchers swing that leg right across in front of them. The next section
  has that.

After the finish he stands a moment, then walks back up in three steps and is
on the rubber 1.9 s after release, before the catcher's throw reaches him. The
times of that walk are estimates [E]. When he has a ball to field, a base to
cover or any other move in the recording, the back foot still lands at 0.53 s,
nearer the rubber, because the recording has him start from there.

The arms follow the collar all the way back up the mound (#933). The step
keeps the body low for longer than the pitching arm takes to relax. At the
end of that arm motion the shoulders used to jump up by the depth of the
step, about 3 cm or 7 cm for a pitcher who spins off. When he fields a hit
instead, the shoulders still follow the collar but the glove reaches the ball.

The four videos Nathan named could not be opened from the cloud. The notes
made from them in
[the delivery study](../docs/research/delivery/2026-12-01-delivery-video-synthesis.md)
agree with the clips on the order of the finish.

### Stepping out of a spin-off

For [#1099](https://github.com/npatricksmith-oss/3d-baseball/issues/1099),
two MLB center-field views from May 1, 2025, studied frame by frame.
Times in the table are on the clips.

| Pitcher | What to watch |
| --- | --- |
| [Yusei Kikuchi, left-handed, 0:05.5–0:07.3](https://mlb-cuts-diamond.mlb.com/FORGE/2025/2025-05/01/65d6549f-c36719e4-c4131fec-csvm-diamondgcp-asset_1280x720_59_4000K.mp4) | The left leg swings high and comes across in front. He turns side-on. The left foot takes his weight and the right comes free almost at once. He steps out, then turns back toward the plate. |
| [Brad Lord, right-handed, 0:03.6–0:05.7](https://mlb-cuts-diamond.mlb.com/FORGE/2025/2025-05/01/104dff03-2aabddcd-e5b9ba0b-csvm-diamondgcp-asset-4000K.mp4) | He comes down on the right toe, still turned to his glove side. The left foot steps through as he rises. He keeps walking to the side. |

Watch the belt as the drive shoe takes the weight. Both men rise and
carry the turn through the shoulders. The stride thigh swings under the
hip with little daylight under the shoe. In the viewer he turns back
toward the plate sooner and backs up the slope to meet the catcher's
throw. The drive shoe lands about a shoe length nearer the plate than
the stride shoe. The belt and shoulders turn together as he steps out,
then the arms swing a little against the legs. The path, the 4.5 cm
foot lift and the timing are estimates [E]. The steps still end at
1.21, 1.60 and 1.91 s after release. He is set at 1.92 s.
See the [viewer comparisons](../docs/media/motion/).

To check the silhouette against 3D movement, I measured both legs at
120 Hz in the [CMU motion capture database](http://mocap.cs.cmu.edu/)
(NSF EIA-0196217), using the [BVH files](https://github.com/una-dinosauria/cmu-mocap/tree/master/data).
The walks are 02_01, 02_02 and 07_01. For the return after the first
pitch I used frames 535–643 of 124_01 and 535–649 of 124_02, counting
from zero. These are peaks in a small sample. The last column rounds
them up for the viewer's three steps on a slope [E].

| Angle | Walk | Pitch recovery | Test limit |
| --- | ---: | ---: | ---: |
| Thigh out of the plane perpendicular to the belt | 13.3° | 20.6° | 22° |
| Knee direction away from the toes | 31.9° | 31.8° | 32° |
| Thigh away from straight down | 42.0° | 42.0° | 45° |
| Knee bend from straight | 78.1° | 64.0° | 79° |

For knee direction, project the leg's hinge axis onto the ground and
take its perpendicular toward the kneecap. Compare with the horizontal
direction from ankle to toe base. In the captures I left out bends of
15° or less and feet pitched more than 45° for this angle because the
directions get hard to read. The viewer test checks every frame from
first toe-off and also limits sole clearance above the slope to 6 cm [E].

### Side by side with real pitchers

On 2026-12-26 Nathan asked for a check of small things, such as the grip and an
elbow that is too high. Frames of real pitchers and of the viewer were put in
pairs, at the same moment and from the same side: six pitches from the center
field camera of MLB clips (three right-handed, three left-handed, two with a low
arm), and photographs from the front, from the side and of the hand. A checker
who knew only which row was real listed the differences. They were corrected and
a new checker looked at the new pictures, twelve times. The frames are not in this
repository. What changed:

- **Grip.** The ball sits at the fingertips with about 1 cm of air to the palm.
  It was in the palm (`ballSeat` in [grips.js](./grips.js)).
- **Hand after the release.** The palm turns out, thumb down, and the wrist
  drops. It turned the other way, palm up.
- **Throwing arm.** The forearm lies back almost level 0.05 s before the release
  and the elbow stays close to the line of the shoulders. After the release the
  arm stays long and swings down across the front leg.
- **Release.** The trunk brings the shoulder to the recorded point, so the arm
  keeps its length. It was drawn up to 13% longer for some pitchers.
- **Glove arm.** Each man reaches to his own height with the elbow up, rolls the
  arm in so that the thumb is down and the glove hangs, then tucks the glove to
  his ribs as the front foot lands. After the pitch the elbow stays
  below the shoulder.
- **Legs.** The back leg is long as the front foot lands and bends at the release.
  In the finish its knee is bent and lower than the hip, and the shin kicks up
  from it. The front knee gives about 2 degrees after the landing and then firms
  up all the way. It bent 13 degrees more first, and the hips dropped as the foot
  landed and jumped up at the release.
- **Head.** It goes part of the way over with the trunk (`tip`).

The shapes of the body limit the rest: the hips and thighs are thin, the neck is
long, and the spine is one straight piece, so it cannot arch.

### A motion of his own

For [#232](https://github.com/npatricksmith-oss/3d-baseball/issues/232) each
pitcher has a motion of his own. It comes from his player number
(`pitchingForm` in [profiles.js](./profiles.js)), so it is the same on every
pitch and in every game. The simulator does not record a style. Nothing in the
recording changes: he starts when it says, and lets go at its moment and place.

The shares and times come from 61 MLB strikeout clips with the bases empty,
May to September 2026, found through the MLB stats API and read at 20 frames
a second from the center field camera. The motion could be read for about 50
of the 53 pitchers in them.

| What differs | MLB clips | In the viewer |
| --- | --- | --- |
| Steps back before the leg lift | about 30% | 30%. The others lift from a side-on set |
| Front foot leaves the dirt, before release | 0.7 to 1.45 s, about 1.1 in the middle | 1.05 to 1.42 s |
| Knee at its highest, before release | 0.5 to 1.0 s, about 0.75 in the middle | 0.68 to 0.88 s |
| Leg lift | belt about 40%, chest about 60%. About 26% also kick the shin out | belt 40%, chest 34%, shin out 26% |
| Hands go up in front of the face | about 36% | 36% |
| Back foot lands after release | 0.65 to 1.0 s, about 0.8 in the middle | 0.71 to 0.82 s |
| Back leg swings right across in front | about 11% | 12% |

He also has his own width of set, turn away from the plate, stride length, line
of the front foot, front knee, glove arm, and path and height of the back foot. Those
ranges are estimates [E], kept inside the spread of the lab study above. With
men on base the recording sets the time of the lift, so there the knee height,
the hands and the finish still differ, but not the clock.

How far he leans to his glove side now follows from his arm slot. The arm slot
is in the recording, as the release point. In 288 professionals
([PMC10601404](https://pmc.ncbi.nlm.nih.gov/articles/PMC10601404), Table 2)
an arm 46, 32 and 15° above level goes with a trunk leaned 34 ± 8, 30 ± 9 and
24 ± 11° to the glove side. The upper arm stays close to square to the trunk.
The viewer had this the wrong way round: sidearm pitchers leaned 41 to 42°,
and high arms 25 to 29°. Now an arm 15° above level has a lean of about 17°, one
at 32° has 23° and one at 46° has 29°. The hips and the front foot go to the side
of his throwing arm as far as that lean needs to bring the hand to the recorded
point.

Not shown: a slide step with the bases empty (1 of the 53 pitchers), and a
style copied from a real pitcher.

With runners on, the pitcher takes the sign before he comes set
([#595](https://github.com/npatricksmith-oss/3d-baseball/issues/595)).
Nathan's reference is Mike Scott's
[Pitching from the Stretch Basics](https://www.youtube.com/watch?v=xXNkgpZGfB4).
Only its four public still pictures could be opened when this was built, so
the poses follow the stills and the timing is an estimate [E]. In the stills
he stands on nearly straight legs both before and in the set. Before the set
the glove hangs at the front thigh and the bare hand is at or behind his hip.
In the set both hands are together at the chest.
[Dan Blewett](https://www.youtube.com/watch?v=mZ9GTYIULfQ) describes the same
order: hands apart and feet wider for the sign, then one motion to the set.

The recording marks one moment, `deliveryStart`, which the simulator calls the
full stop. The runners leave their bases 0.12 s after it. The viewer has the
pitcher stop at that moment ([#241](https://github.com/npatricksmith-oss/3d-baseball/issues/241)):
his hands and front foot move in the 0.65 s before it, after 1.1 s for the
sign, and he is still from then until the hands start up with the knee. The
recording has nothing before the stop, so with men on the picture starts
1.75 s earlier than the recording, with everyone else waiting in his place.
Until 2026-12-25 the sign and the move to the set were drawn after the
recorded stop, about 1.9 s too late, and every runner was on his way before
the pitcher was set. Leads, steals and release times do not change.

The leg lift starts when the recording says the pitcher starts
([#229](https://github.com/npatricksmith-oss/3d-baseball/issues/229)). The
simulator gives each pitch its own time, 0.8 to 1.25 s before release, and
the runners read it. Before, the viewer lifted the leg 0.98 s before release
on every pitch, up to 0.3 s before or after the moment the runners saw.
The stride from the split of the hands to release keeps its time. A quick
start leaves less time above it, so the knee lift, the turn of the hips and
the load shrink with it. How much they shrink is an estimate [E].

The times were checked on MLB strikeout clips from June and September 2026,
found through the
[MLB stats API](https://statsapi.mlb.com/api/v1/schedule?sportId=1&date=2026-09-10).
They were read at 10 frames a second from the center field camera, so each
time is good to about 0.1 s.

| Center field camera | Pitchers | Time before release | In the viewer |
| --- | --- | --- | --- |
| Front foot leaves the dirt, men on | 9 | 0.55 to 1.0 s, median 0.9 | 0.68 to 1.08 s, median 0.90 |
| Front foot leaves the dirt after a rocker step, bases empty | 9 | 0.95 to 1.25 s, median 1.1 | 0.98 to 1.32 s |
| First step of the rocker, bases empty | 9 | 1.7 to 2.7 s, median 2.25 | 1.7 to 2.2 s |

The simulator's windup was 1.65 s with no source. It is now 2.25 s. No play
changes, because it is used only with empty bases. Recordings made before
that still open at the start of the windup. About two of three pitchers in
the clips took no rocker step with empty bases and lifted straight from a
side-on set.

A throw to a base uses the same sign and set. The recorded step, at zero on
the replay clock, takes the place of the leg lift, so he is still for the
last 1.1 s before it. No reference video was measured for the move itself,
and its timing is an estimate [E]. The back foot turns first, in a low hop of
at most 5 cm with both shoes off the dirt, and lands side-on to the base
after 38% of the time to the throw. He pushes off that toe until the ball
leaves. The front foot lands toward the base 0.14 s before the throw. The
hips stay over the rubber for the first 35% of that time. The recording gives
only his start and end positions, the release point and its time, and the
viewer keeps those.

## Comparing the launcher with live baseball

In [Johnmaxmena2’s footage of Hyun-jin Ryu](https://commons.wikimedia.org/wiki/File:Hyun-jin_Ryu_Pitching_motion.webm)
at 2.55–3.05 s, the hands come down from the face as the knee lowers.
At 3.43–3.93 s the chest stays out over the front shoe while the back
heel climbs and the throwing hand passes the front leg. In the launcher
replay (seed 95860), the hands stayed near the belt and the trailing
shoe stopped around knee height. The revised pitch carries the hands
up with the lift and lets the back leg swing up behind the turning torso.

In [MLB’s side view of a sprint to first](https://www.mlb.com/video/statcast-acuna-s-sprint-speed-c1978692883)
at 11.9–13.5 s, the rear elbow leads the hand past the hip. Compare
the batter running out the grounder to third in the same replay.
The runner now carries the wrist delay through the middle of the swing
and eases out of the forward lean as he reaches full speed.
At 12.25–12.85 s, follow the trailing shoe. The heel comes up
before the knee swings through. The shin opens later, with the toe
up as the shoe comes down. In the replay these three movements
now use separate parts of the time between toe-off and contact.

Earlier in the same MLB clip, the glove is down by 2.65–2.82 s.
At 2.98 s the fielder is still bent over the ball. He rises through
3.15–3.32 s and throws at 3.65–3.82 s. The third baseman in the
launcher replay pulled the glove straight to his chest and rocked
backward. The revised pickup starts the glove down on the approach,
brings both hands up under the chest and lets the chest carry
forward through the throw. Compare a quick feed with a full throw
to see how the available time changes the gather.

## Ground contact and throwing review (PR #520)

The report pictures identify the situations. For movement timing use the
running and delivery studies above. The [additional pitching reference](https://www.youtube.com/watch?v=NIgBj2JhEEM)
was supplied for comparison. The changes below use the owner's description
and the existing studies. The new clip and saved plays still need a viewing.

| Report | What changed | What to check in motion |
| --- | --- | --- |
| [#501](https://github.com/npatricksmith-oss/3d-baseball/issues/501), related #203, #204, #227 | Compression follows the time the shoe actually stays down. The belt reverses first, then the chest, upper arm and wrist. A fielder's trunk follows the approach steps into a catch. | At 24770/4, 3.521 s, check the batter leaving the box. The studs should hold while the body passes over them and rises into the next step. |
| [#471](https://github.com/npatricksmith-oss/3d-baseball/issues/471), [#442](https://github.com/npatricksmith-oss/3d-baseball/issues/442) | Walking knees point closer to the toes. The shoulders counter the belt more visibly at walking speed. | Watch the fielder near second at 26416/10, 6.461 s and the walked batter at 71166/33, 7.680 s. |
| [#509](https://github.com/npatricksmith-oss/3d-baseball/issues/509), related #250 | Given time for an overhand throw, the front shoe braces 0.14 s before release. The push starts earlier and settles before release. Quick feeds retain their shorter step. | Back up before 24770/40, 3.982 s to see the thrower. Check the drive off the rear leg and the chest coming through over the plant. |
| [#508](https://github.com/npatricksmith-oss/3d-baseball/issues/508), related #230 | Both empty-base deliveries rock back, each with its own knee lift. With runners on, the pitcher uses the stretch. Forward speed builds before landing and falls through release. | Start before the lift at 24770/32, −0.952 s. Compare both throwing sides with runners aboard. |

The viewer follows the recorded paths and ball timing. The shape of the
turn at third (#510), the slide decision (#504) and the stance after
pitching (#469) are separate from these changes.

## Turn and step of a fielder's throw (PR #660)

Nathan, 2026-12-23: fielders did not twist the upper body against the lower
body or step at the target with the lead foot, and a hard throw needs a big
step and a big turn. The shoulders were only about 60 degrees side-on, the
hips 45, and both shoes pointed at the target.

| Source | Measured | In the viewer (full-effort throw) |
| --- | --- | --- |
| [Miyanishi, Sakurai and Endo 2015](https://doi.org/10.5432/jjpehss.14108), 16 college infielders, shortstop to first | As the front foot lands: chest 109 ± 10 degrees closed, hips 83 ± 17. At release: chest 22 ± 7 past square, hips about square. | Chest 115, hips 81, 177 ms before release. At release: chest and hips 4 past square. |
| The same | Fastest turn: hips 688 ± 139 degrees a second, chest 1058 ± 120. The hips peak first (42% and 60% of the way from landing to release). | Hips peak about 30 ms before the chest. |
| [Miyanishi and Endo 2015](https://ojs.ub.uni-konstanz.de/cpa/article/download/6602/5963) | Front foot down 177 ms before release. Hips already 93 degrees closed as the back foot lands, 176 ms earlier. | Front foot down 140 ms before release, as set in PR #520. Back foot down 340 ms before release. |
| [Perry Hill's infield manual](https://goldglovedefense.com/wp-content/uploads/2020/04/Perry-Hills-Infield-System-Training-Manual.pdf) and [a coaching workbook](https://cdn1.sportngin.com/attachments/document/0090/1480/Villages_baseball_fundamentals_workbook.pdf) | Back foot to front foot, then front foot to the target. The back foot is across the line of the throw. | The lead foot lifts beside the back leg, then steps out. The back shoe starts 69 degrees closed and turns on its ball. |

Not from a source: how the turn and step shrink for an easier throw. They are
full at 33 m/s off the hand, the speed of the measured infielders, and
smallest at 22 m/s. The measured infielders
stride about 76% of their height. Ours is shorter on a throw from a stand, because
the recording sets where the ball leaves the hand and where he stands.

### Planted or hurried (#250)

The game has a set infielder go at his target at 1.5 to 3 m/s as he throws. That
is his step into the throw. The viewer took it for running: the front foot came
down late, under the hips, and could leave the ground again 0.06 s after release,
and set throws looked like hurried ones. The recording now says how hurried each
throw was (`hurry` on a catch, 0 set, 1 as early as he can).

| | Before | Now |
| --- | --- | --- |
| Set, at 1 to 3 m/s toward the target: front foot down after release | 0.09 to 0.29 s | 0.22 to 0.28 s |
| The same: back foot to front foot, median, against 76% of height measured above | 1.39 m, front foot often under the hips at release | 1.35 m (about 74%), hips behind the front foot at release |
| The same: fastest turn of the front knee around release (nine throws in ten are under) | 1,950 degrees a second | 900 |

Before and now are ranges for eight throws in ten, from 16 games. A throw counts
as on the run when he moves to the side of his target, away from it, or faster
than 3 m/s. Then, or in a hurry, he keeps the short step. A hurried man also turns
up to 30% less side-on. That share is by eye. Older recordings do not have
`hurry`, so the time he holds the ball stands in for it.

An infielder with the ball in hand early turns side-on as he comes up and
shuffles at the target. The back-foot, front-foot order is from the infield
manuals in the table. When he starts (0.26 s after the pickup) and the pace of
the shuffle are our choice, with no source.

## Underhand tosses (#256)

An infielder near second or first tosses the ball underhand when that is
quicker. Coaches agree on how it looks:

| Source | What it says | In the viewer |
| --- | --- | --- |
| [Infielder roles and mechanics](https://tshq.bluesombrero.com/portals/29505/docs/skill%20dev/field/infielder_roles_and_mechanics.pdf) | Show the ball early and hide the glove. Stiff wrist, hand below the waist. Keep the body low. Reach the arm to the target and follow the throw. | The glove goes to the waist. He stays low until 0.4 s after the toss, then comes up. |
| [Cal Ripken youth coaching, underhand flip](https://tshq.bluesombrero.com/portals/24519/docs/cal%20ripken/entire%20book/cr_wll_coaching%201.pdf) | Move the feet at the target first. Separate the hands. Stay crouched. Do not swing the arm behind the leg. Leave the hand at the target's face. | The ball goes straight forward from in front of his knees. The hand stays out at the target for 0.4 s, about as high as it let the ball go. |
| [6-4-3 underhand drill](https://cdn2.sportngin.com/attachments/document/0148/6447/6-4-3_Double_Play_Underhand_Drill.docx) | Keep moving to second with the hand left in the air after the toss. | The same, as far as the game moves him. |
| [A Washington second baseman tosses to second](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-06/04/b0af361d-75892aee-e20bf48d-csvm-diamondx64-asset-4000K.mp4), slow replay at 0:14 | His back stays halfway down to level through the toss, over legs that are not deeply bent. The glove hangs at his knee. The ball leaves low in front of him, and the hand drops after it. He runs on after the ball. | `TOSS_BOW` and the toss in `throwPath`, both in `defense.js`. The hand does not drop as far as his, because the coaches ask for the opposite. |

Measured on all 32 tosses in 32 games, middle value:

| | Before | Now |
| --- | --- | --- |
| Lean of the trunk at the target at release | 8 degrees back | 31 degrees forward |
| Height of the belt 0.25 s after release | 0.91 m | 0.80 m |
| Highest point of the glove against the base of the neck, last 0.2 s before release | 7 cm above | 36 cm below |
| Hand against the base of the neck 0.35 s after release | 36 cm below | 8 cm above |

The game gives the place and time of the release (about 0.9 m up, often right
over the spot where he is recorded), and the viewer keeps both. So his body is
drawn a little behind that spot at the toss, and comes forward after it.
The angles, the 0.4 s and the length of the step are by eye. The table is from
before the comparison with film in December 2026. Since then his chest is farther
out over his feet, the belt is higher and the hand stays lower.

**The long swing of the arm.** Compared again with film on December 27, 2026:
[Singleton](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-07/12/bb64d5ea-7ecac985-9712a706-csvm-diamondx64-asset_1280x720_59_4000K.mp4)
(slow replay, release at 12.95 s), [Kreidler](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-07/05/de179f27-a1ef3657-e4aa0d6e-csvm-diamondx64-asset-4000K.mp4)
(5.77 s) and the Washington second baseman above. All three do what the coaches advise against: with room, the hand takes
the ball back past the thigh and swings it through beside the front knee on a long arm, in one pendulum. The front foot
lands 0.13 s before the release, the back leg stretches behind him and comes through after the ball, and the hand goes up
to the height of the shoulder. That is `flip-throw.js`. A softer toss is a smaller one: less swing, less turn and a shorter step.

## A relay man waiting for the throw (#192)

[CoachUp, Hitting the Cutoff Man](https://www.coachup.com/nation/?p=1787): the
cutoff man throws his hands up in the air so that the outfielder can spot him,
and gets ready to shuffle his feet to the throw. The viewer shows the raised
hands. He brings them down in front of his chest once the ball is on its way.
Coaches also want him side-on, with the throwing arm to the outfielder. The
viewer keeps him square until the catch, and he turns with his throw. When he
raises and lowers his hands is our estimate, with no source.

[Dugout Captain, Cuts and Relays](https://www.dugoutcaptain.com/?p=236): "Turn
Gloveside – ALWAYS turn to glove". The viewer now turns every thrower the way
that brings him side-on to his target first. Before, some went 250° one way and
90° back. How far past the target he counts as side-on (52°) is our choice.

## Heads, idle fielders and a steady jog (#227)

| Source | What it says | In the viewer |
| --- | --- | --- |
| [Dorn, Schache and Pandy 2012](https://journals.biologists.com/jeb/article/215/11/1944/10883/) and [Schache et al. 2014](https://paulogentil.com/pdf/Lower-Limb%20Muscular%20Strategies%20for%20Increasing%20Running%20Speed.pdf), figure 1 | Trained runners take about 1.27, 1.31 and 1.47 strides a second at 2.06, 3.48 and 5.03 m/s. A stride is two steps. Up to about 7 m/s they go faster mostly with longer steps. | A steady jog follows these rates. Before, a man at 4 to 5 m/s took a step every 0.25 s. Now it is 0.35 s. |
| [Ferrario et al. 2002](https://read.qxmd.com/read/11853078/) | Healthy young men turn the head 155° from one side to the other. | 77° to each side of the chest. |
| [Head turn speed](https://pubmed.ncbi.nlm.nih.gov/20875135/) | A fast head turn averages about 348° a second. | At most 300° a second on the neck, on top of the turn of the body. |
| [Horton, Baserunning](https://jugssports.com/content/Horton/Baserunning_Horton.pdf) | The hitter finds the ball with a quick look on his third step. | He looks 0.62 s after contact, for 0.45 s. |
| [Swenson, Baserunning Manual](https://cdn3.sportngin.com/attachments/document/4794-3330692/Baserunning_Manual.pdf) | With the ball behind him, a runner picks up the third-base coach two-thirds of the way to second. | The same. |

Not from a source: how long a glance is (0.5 s) and how long he looks ahead
between two (0.8 s), how far the shoulders help, and when a man who stands
moves his feet (the ball is 40° or more round, and he has at least a second).

The two stride rates below 5 m/s come from summaries of the first paper and
from figure 1 of the second, not from its full table.

## Arms and trunk (#228)

`upper-body.test.js` measures both arms and the trunk of every man, frame by
frame. `body-angles.js` says how each angle is counted.

| Source | What it says | In the check |
| --- | --- | --- |
| [Elbow and forearm, 352 healthy adults, 2019](https://pmc.ncbi.nlm.nih.gov/articles/PMC6555111) | Bends to 146°. The palm turns 80° down and 87° up. | Elbow at most 147°. Palm 95° down to 100° up, and past that for at most 0.2% of the time. |
| [Physiopedia, normal ranges](https://www.physio-pedia.com/Range_of_Motion_Normative_Values) | The wrist bends 60° to the palm or its back, and 20° to either side. | 75° and 70°, and 43° to the thumb and 47° to the little finger. See below. |
| [Boone and Azen 1979](https://doi.org/10.2106/00004623-197961050-00017), 109 men and boys | A standard set of active joint ranges. Only the abstract was read. | Not used for a number. |
| [Manzi et al. 2022](https://pmc.ncbi.nlm.nih.gov/articles/PMC9284251), 322 professional pitchers | The shoulder lies back to 165 ± 10° in the delivery. | Shoulder roll is measured but has no limit, because a shoulder does this only in a throw. |

The sideways range of the wrist is about twice the published one. `bat-arm.js`
had this range before, and a smaller one pulls the shoulders off the body in the swing (tried: 30° and 38°).

Not from a source: how long the arms, the trunk and the shoulder blade may
draw longer or shorter than the man's own (10%), how deep a hand may press
into the shirt or a leg, and the share of time allowed past each range. They
were set from games 2 and 3 after the faults were corrected. Games 5, 6 and 8
keep to them too.

## The hands on the bat (#435)

`grips.js` has where each hand is on the bat and how its fingers bend.
`bat-arm.js` keeps the two hands from turning on the handle. The check is
`batters-grip.test.js`.

| Source | What it says | In the game |
| --- | --- | --- |
| [Pro Baseball Insider, bat angle and grip](https://probaseballinsider.com/baseball-instruction/fundamentals-of-hitting/bat-angle-and-grip/), [Oregon State, Hitting Absolutes](https://cdn4.sportngin.com/attachments/document/8610-3018087/Hitting_Absolutes_-_Oregon_State.pdf), [Twins camp tips](https://cdn3.sportngin.com/attachments/document/0151/2900/Twins_Camp_Hitting_Tips.pdf) | At contact the bottom palm faces down and the top palm faces up. The top hand does not roll over before the ball has gone. | At contact the back of the lead hand faces about 57° above the horizon, and the back of the top hand about 78° below it. Before, the lead hand faced the horizon (4°). |
| Seven MLB.com photos at contact in 2026, three left-handed and four right-handed, each next to our hitter from the same camera angle. Read by eye. Not kept here. | The back of the lead hand faces 45° to 55° up, with the thumb side in view. | The same. Our lead forearm is still steeper than theirs. |
| Pro Baseball Insider (above); [eFastball, knuckle alignment](https://efastball.com/hitting/how-to-grip-the-bat-knuckle-alignment); [Dan Blewett](https://www.youtube.com/watch?v=IdnTCVNbowo), from a written summary | The first lines up the middle ("door knocker") knuckles. The second says that most MLB hitters use a box grip. The third puts the top hand's middle knuckles between the bottom hand's middle and big knuckles. | Between the two: the top hand's middle knuckles are about 35° to 40° round the handle, where the big knuckles are at about 58°. The third source agrees with both others. |
| 13 close MLB.com photos of hitters in 2026, from the stance to the finish. Read by eye. Not kept here. | The hands touch. The bottom hand is against the knob. The fingers lie side by side, all the way round the handle, and the thumb closes over the first two fingers. | The same. Before, there were 2 cm to the knob and 2 cm between the hands, and the fingers were half open. |
| [OpenBiomechanics](../docs/research/body/11-hands-and-joint-ends.md), 677 swings, for comparison only | The top wrist is bent back 52° as the front foot lands and 47° at contact. | 11° to 39° before the swing, 54° as the bat comes down and 57° at contact. Before, 17° at contact. |
| [Physics spec 6.1](../docs/physics-spec.md) | The handle of the bat is 0.93 inch thick. | The same, and 1 mm of tape round it. It was drawn 20% thicker. |

The lead wrist bends about 42° towards the little finger at contact. The lab
hitters bend it 16°. Ours needs more because the simulated bat turns past the
line of the forearm early. In the stance the bat stands 57° above the ground,
between the straight-up and the flat bat that Pro Baseball Insider names.
Blewett teaches elbows about 45° down for both arms in the stance.

While he waits, the bat lies across the fingers of both hands. The lead hand has
it along the hand by contact (`settles` in `bat-arm.js`). With the bat along that
hand in the stance, his front arm could not reach back to it and the shoulder
came 0.3 m out of the shirt.

Not from a source: the bends of the single finger joints. They were fitted so
that the skin lies on the handle and the fingers do not go into each other. The
fingers are drawn 25% larger while he holds the bat, because the hand of the
model has short, thin fingers and he wears gloves. The thumb is not.
Also by eye: from contact on, the hands may turn on the handle.

## The catcher's mask and signs (#233)

Seven MLB clips from July 20 to August 9, 2026 show a catcher under a pop-up
from the start (MLB's public game feed, `statsapi.mlb.com`). Read by eye, to
about 0.1 s:

| What he does | Seconds after contact | In the viewer |
| --- | ---: | --- |
| His bare hand is at the mask | 0.85 to 1.55 | 0.95 to 1.25 |
| He throws the mask away as he starts to run | 1.25 to 1.8 | 1.36 to 1.66 |

The helmet or cap stays on. Brent Mayne, who caught in the majors, takes the
mask off for a pop-up and finds the ball
([Active](https://www.active.com/baseball/articles/catcher-s-mask-101)). A
[Cal Ripken drill](https://tshq.bluesombrero.com/portals/24519/docs/cal%20ripken/cal%20ripken_youth%20coaching_drills%20catcher3.pdf)
has him throw it away from where the ball will land.
The viewer's catcher throws it to his bare-hand side.

Since 2022 a big-league catcher may call the pitch on a keypad on his
forearm, and the pitcher hears it in his cap
([MLB.com](https://www.mlb.com/news/pitchcom-approved-for-use-in-2022-regular-season),
[Sports Illustrated](https://www.si.com/mlb/2022/10/27/pitchcom-changing-how-pitchers-catchers-communicate)).
Not from a source: how long the sign and the nod take, how often a pitcher
shakes his head, and which pop-ups are too short or too far to take the mask
off.

## The throw back to the pitcher

Nathan saw that this throw looked wrong: the catcher stood up, turned fully side-on and
threw with the leg kick of a throw to second base. Broadcasts mostly cut away before it.
Two MLB clips in which the announcers talk with a guest stay on the center-field camera
between pitches, so they show it whole:

| Clip | Throws read (seconds into the clip) | How he throws |
| --- | --- | --- |
| [Dontrelle Willis in the booth, Miami, June 9, 2024](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-06/09/3387229d-cf1d0c93-4c3cac9d-csvm-diamondx64-asset_1280x720_59_4000K.mp4) | 70.72, 229.36 | On both knees |
| [Bob Kendrick in the booth, Kansas City, June 26, 2024](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-06/26/4a6c25ab-c3431832-0ee09716-csvm-diamondx64-asset_1280x720_59_4000K.mp4) | 80.08, 192.28 (home), 237.93 (visitors) | Home: the throwing-side knee stays up. Visitors: on both knees |

Read by eye from stills around the moment the ball leaves the hand:

| What he does | In the viewer (`knee-throw.js`) |
| --- | --- |
| The ball goes 1.3 to 2 s after the catch. | About 1.6 s |
| He is tall on his knees 0.6 to 0.45 s before the release, chest turned away by 45 to 60 degrees. A man with a knee up turns farther. | `turn` |
| The ball goes up close beside his ear and behind the helmet, elbow bent, and leaves above and outside his head. | `ARM` |
| The mitt comes across in front of his chest and falls away. On two knees it hangs long beside him. With a knee up he tucks it in at his belt and lets it hang later. | `MITT`, `tuck` |
| As he lets go his weight goes over the knee on the mitt's side and that shoulder drops. | `slide`, `lean` |
| The arm finishes softly across his chest and is down by his side 0.6 to 0.9 s after the release. | `ARM` |
| He stays on his knees to watch it, and only then crouches. | `RETURN.watch` |

Not from a source: that half of the catchers keep a knee up. Nearly all the throws found
were from the knees, and one was from a stand, but these are only a few catchers.

## Head first, feet first and round a tag (#239)

| Source | What it says | In the viewer |
| --- | --- | --- |
| [Sports Info Solutions, 2024 season](https://www.sportsinfosolutions.com/?p=6845) | Head-first slides: 30% at second, 48% at third, 38% at home. Of all slides 62% are feet first, 34% head first, 3% a hook slide with a reach of the hand and 1% a swim move. | The same shares of head-first men at each base (the simulation draws them, `live/past_base.rs`). |
| The same | A player keeps to one way. Shohei Ohtani went feet first on all 79 slides, José Caballero head first on 88%. | Each man always slides the same way at a base. |
| 57 MLB clips of steals and close plays, June 1 to 20, 2024 (MLB's public game feed, `statsapi.mlb.com`), read by eye | Head first: he leaves his feet about 0.45 s before the touch, is flat at the touch, on his hands and knees 0.6 to 0.7 s after it and on his feet about 2 s after it. Feet first: up in about 1 s. | The simulation's times down to the touch. Hands and knees about 0.7 s after he stops, standing 1.75 s after it. |
| The same clips | Either leg leads. One arm reaches for the base and the other is out to the side. With a fielder in the way the runner goes by on the open side and reaches with the near hand. | The same. |

Past the base (2026-12-27): 38 men on MLB clips, listed with their links in
[the note](../docs/calibration/2026-12-27-past-the-base.md). Head first a man slides on for 0.3 to 0.5 s after the
touch. Most stop with the hand on the base; about one in five goes over it until his feet are at it.
Feet first he stops with his foot at the near edge and stands up over it. Some lie well back with the
front leg long and off the ground, others sit nearly upright. On his feet his hips go up to 0.5 m
past the base over the foot that is on it, and he is back after 1 to 1.5 s.

Not from a source: the share of men who lead with the left leg (35%), how wide
a runner goes round a tag (0.36 of his height at a bag, 0.6 at home), and how
near the ball must be for him to do it.

Not shown: the feet-first hook slide with a reach of the hand, and the swim
move. In both, the hand gets to the base after the feet have gone by, which is
later than the touch that the simulation recorded. A runner who steals goes
straight in, because the fielder's tag is set to his recorded route.

## Through first and round a base (#246)

Sources, looked at on 2026-12-25:

- 24 MLB highlight clips of ground outs to short, second or third with a throw to
  first (June 2024, from the `content` lists of statsapi.mlb.com, mostly last outs of a
  game or an inning). In 22 of them the hitter can be seen at the base or past it. All 22
  ran through first or right past it, also when the ball was there about 1 to 1.5 s before
  him (Jesse Winker, Vinnie Pasquantino, Carlos Correa). Those were at a jog by then. In
  the other two the picture changes before he gets there. Nobody stopped short or turned
  off before the base. The clips are not a random sample of ground outs.
- Nathan on play 156 of game 3647: he should run through the base as if he was safe,
  because he cannot stop that quickly.
- The game's own numbers: a safe man slows by 4 m/s² past first (`OVERRUN_DECEL`), and a
  man who swings out for a turn is about 2 m wide of the line ([agent-models §6.2](../docs/agent-models.md)).

Not from a source: 1.6 s as the most he can be beaten by and still run through (no clip
shows more), how much he eases off (to 60% of his speed), how far he keeps from a man on
the base, the shape of the curve, and 2.2 m/s² for the last steps of the walk back.

In games 1 to 24 the recording turned a home run hitter by a right angle in one step at
second and third every time, at 4.8 m/s. The curve starts and ends where the recording has
him, at the same times. It is the easiest of up to 36 curves for his legs. In 37 of the 219
curves the turn stays harder than a real one (more than 1.5 g), because the recorded times
leave no more room.

## The hitter and the runners on a foul ball (#248)

Sources, looked at on 2026-12-25:

- About 20 MLB highlight clips of foul balls (June to August 2025, from the `content` lists
  of statsapi.mlb.com), read by eye. On most clear fouls the hitter stays in or beside the
  box with his bat and watches the ball, for example
  [Orlando Arcia](https://mlb-cuts-diamond.mlb.com/FORGE/2025/2025-06/13/7d51b8f8-cb72d689-9dbbcf24-csvm-diamondgcp-asset-4000K.mp4),
  [Adley Rutschman](https://mlb-cuts-diamond.mlb.com/FORGE/2025/2025-06/19/83cac45b-9e382e69-e9efe48a-csvm-diamondgcp-asset_1280x720_59_4000K.mp4) and
  [Drake Baldwin](https://mlb-cuts-diamond.mlb.com/FORGE/2025/2025-08/03/5ba5c545-707c499c-cc53ac8f-csvm-diamondgcp-asset_1280x720_59_4000K.mp4).
  A few walk some steps toward first, such as
  [Aaron Judge](https://mlb-cuts-diamond.mlb.com/FORGE/2025/2025-07/21/1568e36f-d27f8643-a3e500f6-csvm-diamondgcp-asset-4000K.mp4) and
  [Matt Vierling](https://mlb-cuts-diamond.mlb.com/FORGE/2025/2025-07/19/d0330f7b-cb57885f-2247caa8-csvm-diamondgcp-asset-4000K.mp4).
  One ball close to the line was run out. The clips are not a random sample.
- Only one clip shows a runner on first well. He stays near the base and goes back to it.
- Nathan: on an obvious foul the batter does not run to first. On a foul pop fly the runners
  get back to their base, ready to tag up. On a foul grounder they do not run on.

Not from a source: what counts as clear (7° and 2 m outside the line, half a second ahead of
the ball), 0.8 s as the latest that he still stays, 0.25 s to react, the speeds on the way
back (2.8 m/s at a jog, 4.5 m/s under a high foul) and the times of his bat.

In games 1 to 24 there are 797 fouls that nobody catches. On 611 the hitter now stays, on 93
he slows down on his way, and 93 are near the line. A man who is far from his base can still
be on his way back when the next pitch comes.

At the end of some long swings the hands pull the shoulders 7 to 9 cm out of place. A hitter
who stays is there for half a second, after a foul or a third strike. His chest now turns and
leans up to about 8° toward his hands (`easeShoulders` in `hitter-walk.js`, checked by
`upper-body.test.js`).

## The first baseman holds the runner (#242)

Nathan flagged the old stance in
[#437](https://github.com/npatricksmith-oss/3d-baseball/issues/437): he stood upright at
the bag with his hands at his sides, faced the plate, and then walked off with his side
to the hitter. The recording gives his spot at the bag, the moment he leaves it (when
the pitcher commits to the plate), and his fielding spot.

| Source | What it says | In the viewer |
| --- | --- | --- |
| [Wikipedia, First baseman](https://en.wikipedia.org/wiki/First_baseman) | With a runner on first he "stands with their right foot touching the base to prepare for a pickoff attempt". | The right shoe is against the side of the bag that faces home, for right- and left-handed throwers. |
| [Baseball Monkey, How to play first base](https://www.baseballmonkey.com/learn/how-to-play-first-base) | Stay on the base for the throw over, in a "quick, watchful stance". | Knees bent from the pitcher's set until he goes. |
| Coaching pages that we saw only as search summaries, because the pages did not open ([Pro Tips](https://www.dickssportinggoods.com/protips/sports-and-activities/baseball/baseball-infielder-tips-runner-first-base)) | The mitt is up as a target. He shuffles off to his right in front of the runner when the pitcher commits to the plate. | The open mitt points at the pitcher. He takes two hops to his right. |

Sources do not all agree: one page puts the left foot on the bag. These are estimates by
eye, with no source: how far apart his feet are, how low he sits, how far out the mitt is,
the two hops and their times, and how much room he leaves the runner before the lead.

### Returning to first between pitches (#1107)

* [Oakland at Anaheim, June 26, 2024](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-06/26/2728096f-e8a3f14b-11793fcc-csvm-diamondx64-asset_1280x720_59_4000K.mp4),
  0:01.5–0:06.5. After the throw over, the first baseman comes up out of the
  tag, steps clear on the infield side and takes the ball out of the mitt.
  The runner is still flat. The umpire signals safe and steps away as the
  runner gets to his knees. The replay around 0:09 shows how wide the
  first baseman starts, with the runner's lane clear beside him.
* [Cleveland at Baltimore, June 24, 2024](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-06/24/2baa3c3e-974ab10e-21613b54-csvm-diamondx64-asset_1280x720_59_4000K.mp4),
  3:16–3:25. After the foul the pitcher walks upright, the catcher rises
  and the hitter steps away. In the cut to the runner his shoulders turn
  first and his arms swing low as he comes back. They reset at different
  times. Neither shot follows the entire return to the hold. The number
  and spacing of the infielder's return steps are estimates.

After the throw back, the viewer checks which shoe rises from release
through the follow-through. A right-hander lands the right foot partway
to first and gathers the left under his hips. A left-hander keeps his
right shoe planted, lands his left beside it and steps right toward the
bag. Both cleats stay down briefly at each transfer of weight. A fielder
covering a steal starts in his usual waiting stance and steps forward
as he bends. The timing of these steps is also an estimate.

## Tags between the bases and rundowns (#244)

| Source | What it says | In the viewer |
| --- | --- | --- |
| [Inside Pitch, ABCA, March/April 2022](https://abca.org/magazine/2022-2-March_April/The_Hot_Corner_Rundown_Execution.aspx) | The man with the ball attacks "at full speed" and gets "the ball up in a throwing position". After the throw he must "get out of the way" of the runner. | A fielder who chases a runner holds the ball up in his bare hand until he throws. |
| [Larry Mason, Rundowns](https://mason.web.unc.edu/2018/10/rundowns/) | Hold the ball in the throwing hand "above their shoulder ready to throw as they run". The fielders stay on one side of the baseline. | The hand is above the shoulder. The man who makes the tag steps to one side of the runner's lane. |
| [Baseball Tips, Rundowns](https://baseballtips.com/?p=221035) | He holds the ball "steady beside his ear". No pump fakes. | Beside the ear, with no fake. |

The simulation gives the routes, the catches, the throws and the time of the tag. Not
from a source: how far the fielder steps aside (as little as keeps the two bodies apart,
at most 1 m), how fast he does it (3.6 m/s at most), the 0.2 m between the two when they
stand still afterwards, and how long the hand takes to go up (0.28 s).

## An outfielder's throw home (#251)

| Source | What it says | In the viewer |
| --- | --- | --- |
| [Dugout Captain, the crow hop](https://dugoutcaptain.com/?p=312) | The throwing foot goes up and over the front foot, and the hips and shoulders turn side-on. | He pushes off the front foot. The back foot goes over in front of it, lands across the line of the throw, and he strides from there. |
| [Inside Pitch, ABCA, July/August 2020](https://abca.org/magazine/2020-4-July_August/The_Hot_Corner_Execution_of_the_Cutoff_and_Relay_System.aspx) | The outfielder throws through the cutoff man, not to him. The catcher usually starts the call. A cutoff man who lets the ball go acts as if he cuts it: he slaps his glove and makes a throwing motion. Fielders point to the base. | The catcher holds both hands up, calls just before the ball is cut, and points to the base where it goes on to. The man who lets it go brings both hands to his throwing shoulder and turns to watch the ball. |

**What was wrong** (counted on 2026-12-25, before PR #845). In 96 of 110 outfield throws (games 1, 2, 3, 4, 6 and 8) the recording has
the outfielder stand still from the catch to the release. The viewer had no room for a hop, so
he stepped in place and then back. The catcher had his back to the ball for 0.3 s or more in 62
of 144 balls in play (games 1 to 3).

**What the viewer does.** `crow-hop.js` changes the viewer's copy of the play. The outfielder goes
up to 1.15 m toward his target by the release, and up to 1.8 m in all. The ball leaves his hand up to 0.075 s
later, at the point where its recorded flight passes. After that the flight is the recorded one.
75 of the 110 throws have a hop. There is none on a hurried throw, on a throw from less than 60 m
from home, or for a man who was going away from his target. `cut-call.js` draws the catcher and the
man who lets the ball go.

**From the game, not changed.** The cutoff man decides by himself, so the catcher's call has no
effect on the play. In 27 games one throw reached the catcher and 16 were cut near home, two of
them with a throw on to third.

**By eye, with no source:** the height of the hop, its 0.15 s in the air, how much the back knee
gives, the distance he goes, and the times of the hands and of the call.

## A throw that bounces or goes wide (#252)

| Source | What it says | In the viewer |
| --- | --- | --- |
| [First base, UNC](https://mason.web.unc.edu/2018/10/first-base/) | The first baseman should not hesitate to leave the base for a bad throw, because the first rule is to get the ball. | He steps to a ball that is off line, and goes after one that he does not reach. |
| [Infield Skills and Drills](https://cdn4.sportngin.com/attachments/document/0116/9536/Infield_Skills_and_Drills.pdf) | "Always Expect a Bad Throw!" He faces the thrower, does not stretch until the ball is near, and takes it with one hand. "Ball First": see that the throw is bad and go to the ball. | He waits square to the thrower. His steps start 0.25 s or more after the release. He puts out only the glove. |

**What was wrong** (counted on 2026-12-25, before PR #870, in games 1 to 48). Low throws and short
hops already looked right. In 32 plays a throw went by a man near a base, or came off his glove,
while he stood with his arms down. In 258 more he stood on his spot and leaned to a ball that he
caught up to 1.5 m from his feet.

**What the viewer does.** `wide-throw.js` changes the viewer's copy of the play. A man who is not on
the base moves over, up to 1 m, until the ball is in front of him, and goes back afterwards. He stays
where he is when he has less than 0.45 s before his own throw or tag, or when another man is in the
way. A man whom the throw gets by goes after it with his glove out, stays 0.3 m short of it, and then
turns to see where it went. The way he faces while he waits does not change with these steps.

**From the game, not changed.** How often a throw is off line, who gets it, when, and the flight of
the ball. A man who takes the ball on the base stays on it, as the game has him.

**By eye, with no source:** how long the steps take (0.62 s), how far he goes, how far short the
glove is, and how fast he turns after the ball.

## A fielder at the wall (#253)

| Source | What it says | In the viewer |
| --- | --- | --- |
| [Advanced Drill: Outfielder's Toolbox](https://cdn3.sportngin.com/attachments/document/efa9-2709803/Advanced_Drill_Outfielder_s_Toolbox.pdf), stage 6 | The player jumps, or will "find the fence with the throwing hand before making the catch". | Under a ball in the air his bare hand is on the wall until he needs it for the catch. |
| [Outfield Article](https://cdn1.sportngin.com/attachments/document/0147/3170/Outfield_Article.pdf), "Catches At the Wall" | "use our glove or throwing hand out to help us get a sense of where the wall/fence is at" | With the wall on the side of his glove, the glove goes to the wall while the ball is still far away. |
| [Outfield wall drill, BV Sports Academy](https://bvacademy.com/?p=29201) | He is "feeling with his other hand to let him know how close he is", and he knows "when to pull up". | He leans back as the recording slows him down. |
| [Wall awareness, Baseball Tips](https://baseballtips.com/?p=303033) | He shortens his strides on the warning track. At the wall his throwing arm protects him, and he meets it with his forearm and shoulder, not his head or knees. | He puts his hand out first. His chest or shoulder then meets the padding, and he comes back off it. |

**What was wrong** (counted on 2026-12-25, before PR #872, in games 1 to 60). On balls in play 667
men came within 1.6 m of a wall, and they touched it about 790 times, at 2.6 m/s in the middle case and
6.7 m/s at most. The game already slowed them down, and the viewer already drew the jump. But nobody
leaned back, put a hand on the wall or showed that he hit it.

**What the viewer does.** `wall-play.js` changes only the pose. The free hand leaves the wall in time for
a two-handed catch, a pickup, a throw or a tag. After a hit against the wall the ball stays in
the glove until the other hand is free. In a corner the hand stays on the wall that he ran into.

**From the game, not changed.** Where he is and when, how fast he meets the wall, and whether he
makes the catch. A hit against the wall does not hurt him or make him drop the ball.

**By eye, with no source:** how far he leans, how deep he goes into the padding, how far he comes back
off it, and the times of the hand.

## Reaching for a high ball (#254)

| Source | What it says | In the viewer |
| --- | --- | --- |
| [Anthropometric guidelines, US Department of Defense](https://www.denix.osd.mil/ergo-wg/denix-files/sites/58/2016/04/AnthropometricGuidelines.doc), from NASA's *Anthropometric Source Book* (1978) | Men's "functional overhead reach" is 82.5 and their stature 68.7 (the page gives no unit, probably inches): 1.20 times his height. | For a man of 1.81 m that is 2.17 m. The pocket of a glove is about a hand higher, so he takes a ball up to about 2.25 m with his feet flat. |
| [McLeod & Dienes 1996](https://doi.org/10.1037/0096-1523.22.3.531) | Fielders run to where the ball drops to catch height, and stretch only as a last correction. | The game already plans the catch at 1.7 m, his eyes. |

**What was wrong** (counted on 2026-12-26, before PR #875, in games 1 to 48). Easy flies were right: of
694 flies caught in the air without a dive, 505 were taken from 1.25 to 1.9 m up, and only 33 at 2.2 m or higher.
But of 237 balls taken over the head away from a base, 141 were caught with both feet off the ground,
most by 5 to 25 cm and with flat shoes. The shoulder of the glove arm went down as the arm went up.
At a base the glove stayed 7 cm or more short of 7 throws.

**What the viewer does.** The shoulder goes up with the arm, he stands closer under the ball, and his heels
come up before he leaves the ground. Now 36 of the 237 are in the air: the jumps, and a few men in the middle
of a running stride. He also comes down when a high catch ends the play. At a base 1 throw of the 7 is
still 21 cm out of reach. The game has that man on the bag with the ball in his glove.

**From the game, not changed.** The height, place and time of each catch.

**By eye, with no source:** how far the heels come up (about 7 cm) and how the shoulder moves.

## Two fielders who run to the same spot (#255)

| Source | What it says | In the viewer |
| --- | --- | --- |
| [Flyball Priorities](https://tshq.bluesombrero.com/portals/29505/docs/skill%20dev/field/flyball_priorities.pdf), a youth league's coaching page | "If two players call for the ball, the player who has priority should catch it. The other player will move to a backup position." | The man who takes the ball keeps his line. The other one goes round him, behind him when he can. |
| [Fly ball drills from Cal Ripken's youth coaching book](https://tshq.bluesombrero.com/portals/24519/docs/cal%20ripken/cal%20ripken_youth%20coaching_drills%20fly%20balls7.pdf), "Communication Drill" | One man calls "I got it!" and "The other player then backs up the other player." | The same. |

**What was wrong** (counted on 2026-12-26, before PR #878, in 48 games). The game has no bodies, so
fielders ran through each other. On balls in play the middles of two men came nearer than 0.9 m 217 times:
129 in the open field and 88 near a base. A man who caught a fly on the run also stopped dead
in the viewer, at up to 11 m/s².

**What was already right.** The game's own men slow down at 4.75 m/s². An infielder already runs on
after a ball that gets by him (#158).

**What the viewer does.** `pass-behind.js` looks for two men who come too near each other. The man without the
ball bends his line and comes back to it. He never leaves his line for his own catch, throw, tag, dive
or base. Now 11 of the 217 are left. In those both men must be there: one dives at the ball that the other one takes,
or they turn a double play. A man who catches a fly on his feet brakes as he does on any other run
(`ease-down.js`).

**From the game, not changed.** Who takes the ball, and the place and time of each catch, throw and tag.

**By eye, with no source:** the room between two men, how far one goes out of his way, and how soon he starts.

## Feet at the bags (#257)

| Source | What it says | In the viewer |
| --- | --- | --- |
| [Dugout Captain, double-play drill for a shortstop](https://www.dugoutcaptain.com/?p=176) | "Approach the bag, place right foot behind the bag as ball is received, place left foot, shuffle/click and throw." | A man who waits at second for a feed from the first-base side has his right foot on the bag at the catch, then puts the left foot down, the right and the left again, and throws. For a feed from the other side see the double-play turns below. |
| [Baseball Tips, pivots for a second baseman](https://baseballtips.com/?p=303026) | On the straddle, "push off with your left foot toward first base." | Not the same turn, but the same push: a man who comes across the bag on the run has his left foot on it, plants the right one and strides to first. |

(For a left-handed thrower the feet change over.)

**What was already right** (800 catches at the bags in 48 games, measured on 2026-12-26 before PR #885).
On a stretch at first the glove meets the ball where the game has the catch. The back foot stays on the
bag, the ball stays in the glove or the hand, and he then steps toward the thrower.

**What was wrong.** Only 3 of 57 turns at second used the real steps. In the others a shoe
jumped to its next place, at up to 47 m/s. A few men threw their trunk to the other side for a moment about
0.8 s before the catch, as they turned round to the bag. A few pulled a shoe back to the bag as they left it.

**What the viewer does.** Every man who is on the bag at the catch and has 0.26 s or more before the throw takes
the real steps. No shoe goes faster than 12 m/s there. The other two faults are gone in all 48 games.

**From the game, not changed.** The catch, the throw and their times.

**By eye, with no source:** the time and length of each step, and when he steps clear after the throw.

## Whole motions: steps, ground balls and throws (PR #896)

Nathan, 2026-12-26: "Walking running, catching, making plays on grounders, and fielders
throwing are particularly bad looking." Single faults had been corrected many times.
This pass replaced the way the motion is made.

| Source | What it gives | In the viewer |
| --- | --- | --- |
| [CMU motion capture database](http://mocap.cs.cmu.edu), 12 walking strides at 1.5 m/s and 6 running strides at 3.7 m/s | The angles of the thigh, knee, foot, hips, chest and arms through a stride, and how the body rises and falls | The curves in `stride.js` for a walk and a jog are these averages. |
| The same, a baseball throw (subject 124, trial 1) | The order of the throw: the elbow comes up first, the forearm lies back as the chest turns, then the elbow straightens | The order and the timing in `throw-arm.js` |
| [Chalmers and others 2017](https://pmc.ncbi.nlm.nih.gov/articles/PMC5435152), table 1, pitchers | Forearm laid back 178 ± 7 degrees at most and elbow bent 29 ± 6 degrees at release (the Fleisig group; the groups differ: 158 to 178, and 25 to 57) | Laid back 167 degrees at most, 0.04 s before release. Elbow bent 30 degrees at release |
| MLB replays, 2024: [Correa](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-06/09/ae1e9621-da30f78f-7fd58470-csvm-diamondx64-asset_1280x720_59_4000K.mp4), [Lewis](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-06/08/e423363b-4b5ba93c-41085361-csvm-diamondx64-asset_1280x720_59_4000K.mp4), [Betts](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-06/06/2d6aa7ed-ffaf996d-62ddcc73-csvm-diamondx64-asset_1280x720_59_4000K.mp4), [Bohm](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-06/04/5870acc6-a3a747ae-7c0347ac-csvm-diamondx64-asset_1280x720_59_4000K.mp4) on ground balls | He starts down early, over about a second, and is low before the ball comes. Seat low, back near level, arms nearly straight under him. He comes up through the ball, turns side-on with the ball at his chest, and his chest goes on past the front leg after the throw | `fielding-body.js`: one line for the hips and trunk through all of it |
| MLB replays, 2024: [Happ](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-06/09/2693af93-29980a0b-88721fd7-csvm-diamondx64-asset_1280x720_59_4000K.mp4), [Ward](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-06/08/d11d467c-100ccdcb-d8bd3382-csvm-diamondx64-asset_1280x720_59_4000K.mp4), [Greene](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-06/07/d39a9b2d-b1d750fc-54c6c810-csvm-diamondx64-asset_1280x720_59_4000K.mp4), outfielders | The same line, with a longer way up and a crow hop | The same code |

**What was wrong.** Each part of the body had its own keys in time, so hips, trunk and hands started
and stopped at different moments. The swinging foot went in an arc and the knee followed. The throwing
hand went through points in space and the elbow followed, so it could turn over in one frame.

**What the viewer does.** On a step, the angles of the leg come first and the shoe follows from them. On a
throw, the angles of the shoulder and the elbow come first and the hand follows. A small correction
puts the hand on the ball at the recorded release, and he stands where that correction is small. The feet on the ground stay where they were planned.

**From the game, not changed.** Where and when he catches and throws, his place and his speed.

**By eye, with no source:** the sprint curves (they follow what the clips above show), how fast and how low
a fielder goes down, how a soft throw differs from a hard one, and the finish of a toss at shoulder height.

**How to check it.** Look for sudden changes in the speed of a joint from one frame to the next, at 60 frames a second.
In a thousand pictures of every ball in play of one game (`steady-motion.test.js`):

| Joint | Before | After |
| --- | ---: | ---: |
| Hips | 16.1 | 1.5 |
| Neck | 14.2 | 1.4 |
| Elbows | 21.7 | 3.3 |
| Hands | 26.1 | 5.1 |

**Also seen by eye.** A ball scooped on the run is taken with the hips up, at about 0.74 of his stature scale, and
the trunk nearly level. With the hips as low as for a set pickup the leg that steps through goes into his chest.
On a turn round a base the arms hang along the leaning trunk. Hung straight down, a hand goes through the thigh.

## Waiting for a throw

| Source | What it gives | In the viewer |
| --- | --- | --- |
| [Bohm's throw to first](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-06/04/5870acc6-a3a747ae-7c0347ac-csvm-diamondx64-asset_1280x720_59_4000K.mp4), slow replay at 14.3-15.2 s | The ball is still far away, and the first baseman already holds the open glove and the bare hand up in front of him. He is low, over a wide step | He raises both hands in front of his chest as soon as he is at his place, at the latest 0.42 s before the ball. He keeps them there until the glove goes to the ball |
| [Infielder roles and mechanics](https://tshq.bluesombrero.com/portals/29505/docs/skill%20dev/field/infielder_roles_and_mechanics.pdf) | The first baseman must "sprint to the bag to give the infielders a target to throw to" | The same |

**What was wrong.** From his last running step until 0.4 s before the ball he stood with his arms down. A man at
second lifted his glove as he ran, let it fall, and lifted it again. On a ball on the hitter's side of the bag the
free foot of the first baseman still went half a metre the other way, so he bent back up to 39 degrees.

**What the viewer does.** `throw-target.js` is for every man who waits for a throw, at a base or not. A relay man
first brings down the hands that he held up for the outfielder. `footwork.js` keeps the free foot closer when
the ball comes to the hitter's side.

**By eye, with no source:** the times, and how much he bends his knees.

## Leaning into a turn

Before, the belt of a man who ran a curve stayed level and only his chest leaned, so he looked bent at the waist.

| Source | What it gives |
| --- | --- |
| [Churchill, Salo and Trewartha 2011](https://ojs.ub.uni-konstanz.de/cpa/article/download/4874/4513), sprinters on a bend | The whole body leans in from the shoe. The pelvis tips about three quarters as far as the body |
| [Judson and others 2019](https://shura.shu.ac.uk/25564/3/Judson-KinematicModificationsLower%28AM%29.pdf), bend and straight at full speed | The legs lean too, and the inside leg most |
| [Kovše and others 2026](https://www.ncbi.nlm.nih.gov/pmc/articles/PMC12852323/) | On a straight run the pelvis also rocks a few degrees in each step |
| [Langford rounds a base](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-06/09/5a424ad8-18bf384c-c0d359a9-csvm-diamondx64-asset_1280x720_59_4000K.mp4), 6.0-7.2 s and 23.4-26.7 s | By eye: his body leans 19 to 27 degrees and his belt tips 8 to 22 degrees |
| [Duran](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-06/09/f9803a6d-f7c8834b-a8afcbbf-csvm-diamondx64-asset_1280x720_59_4000K.mp4) at 6.0 s, [Witt](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-06/07/86a5089a-22619d2b-3ee40042-csvm-diamondx64-asset_1280x720_59_4000K.mp4) at 11.4 s | More runners in a turn |

**In the viewer.** `turnLean` in `gait.js` moves the hips in over the shoes and lets them down a little, and `tipHips`
rolls the belt by 0.75 of the lean of the legs. At 7 m/s and more the belt now tips 6, 13 and 18 degrees where the
speed and the curve ask for a lean of 10, 20 and 30 degrees. Fielders do the same. The belt of a batter-runner
now also rocks on a straight run, as that of the other men did.

**By eye:** the legs lean 0.9 as far as the trunk. Close to a base the hips do not come down, because the leg must
still reach the bag.

## How close the legs pass

Before, there was a clear gap between the thighs at a walk and at a run. The body and the motion were both wrong.

| Source | What it gives | Before | Now |
| --- | --- | ---: | ---: |
| [D'Amico and others 2017](https://pmc.ncbi.nlm.nih.gov/articles/PMC5480974/), men; [Kramer and others 2023](https://pmc.ncbi.nlm.nih.gov/articles/PMC10112780/) | Hip joints 16.7 cm and 18.8 cm apart | 21.9 cm | 18.4 cm |
| [Howard 2015](https://hdl.handle.net/10211.3/158473), walking | Shoes land 6.5 to 13 cm apart, closer when faster | 26 cm | 10 cm |
| [Stiffler-Joachim and others 2018](https://doi.org/10.1249/01.mss.0000537173.88205.d4), college runners | Men land within 1 cm of one line at 3.4 to 4.5 m/s | 26 cm | 4 cm |
| [Nagahara and others 2016](https://www.scitepress.org/PublishedPapers/2016/60585/60585.pdf), sprinters | 34 cm at the start of a sprint, 8 cm at top speed | 19 cm | 7 cm at 8 m/s |
| [CMU motion capture](http://mocap.cs.cmu.edu/), walk and jog | The knees pass 14 to 18 cm apart | 28 to 35 cm | 16 to 21 cm |

The thigh bone also [slopes in 8 to 11 degrees](http://www.christine-tardieu.fr/Tardieu%20&%20Trinkaus%201994%20AJPA.pdf)
from the hip to the knee, so the knees are closer than the hips.

**In the viewer.** `HIP_HALF` in `legs.js` is the hip joint of every man on the field. `HALF_WIDTH` in `gait.js`
gives the step width for each speed. Shoes on closer lines can touch, so `besideShoe` takes a swinging shoe round the
planted one. The knees at a walk are still a little wide. If they come closer, the trousers go through each other.

**No source found** for how thick the thighs of ballplayers are. Those of the model are about 60 cm round.

## Fielding films

Public films used only to compare body positions. Do not put films or pictures from them in this repository.

| Film | Use |
| --- | --- |
| [Lindor on fielding](https://www.youtube.com/shorts/hsFj-L1UlHo), [Winn's mechanics](https://www.youtube.com/shorts/Y7_CZOOrpuI) | Shortstop, ready to throw |
| [A ground ball in 60 seconds](https://www.youtube.com/watch?v=OPg_PMXBnjU), [fielding mechanics](https://www.youtube.com/watch?v=hH9utNx6N4o), [Ripken's tip](https://www.youtube.com/watch?v=GfqSNwFVv1s), [Bregman's footwork](https://www.youtube.com/watch?v=o62E2M0lMGc), [making the routine play](https://www.youtube.com/watch?v=9c34Sj0IEqo) | Ground balls at an infielder |
| [Barney in slow motion](https://www.youtube.com/watch?v=jJEdvKcGeh0), [Hoerner](https://www.youtube.com/watch?v=v8vWdgO_cqE) | Ready hop, ground ball, throw |
| [Rollins on the slow roller](https://www.youtube.com/watch?v=Q97Pr6yxjno) | A scoop and a throw on the run |
| [Dickerson on double plays](https://www.youtube.com/watch?v=3N-aeO5n1ro), [Ripken's pivot](https://www.youtube.com/watch?v=hvcNIPyAB78) | The turn at second |
| [Peña on first base](https://www.youtube.com/watch?v=-yvJBXEcDes) | The first baseman's stretch |

**What they show, and what the viewer does now**

| In the films | Before | Now |
| --- | --- | --- |
| Both feet are down and wide at the pickup. The hips stay well above the knees and the back is level | A squat: hips 67 cm up, knees at 65 to 104 degrees, often with one foot in the air | Hips 74 cm up, trunk 87 to 88 degrees from upright, knees at 107 to 135 degrees |
| The face stays in view as the ball comes in. He looks down with his eyes | The cap hid the face | The head tips 16 degrees down at most from the level |
| He stays bent until the ball is at his throwing shoulder | He stood up with the glove at his chest | Bent until the last step |
| The elbow is level with the shoulders, and the hand passes beside the cap | The arm went up nearly straight | `SHORT` in `throw-arm.js` |
| In a hurry he throws from a trunk that leans at the target | He stood up first | `RUSHED` in `fielding-body.js` |
| The back leg swings through behind him | The foot stayed near the ground | The foot comes up about 27 cm |
| A pitcher bends over long legs too | A deep squat, hips about 50 cm up | The same motion as the infielders, hips about 75 cm up |

These numbers come from five plays, for a man of 1.81 m. **By eye:** all the settings. The films give positions, not
measurements.

**Still different:** the game lets the ball go 1.80 m above the ground, which is high for an infielder. The hand must
be on the ball, so his arm goes a little higher than in the films.

## Funnel, long arm and loose walk

Read frame by frame from video. The times are from the release.

| Source | What it shows | Here |
| --- | --- | --- |
| Omar Vizquel takes ground balls (coaching film of the owner, not in the repository) | He lets the ball come in and takes it near the foot on his throwing side. Both arms are long, and his shoulders and hands make a triangle. The hands bring the ball to his body, and one step later he throws. | `besideBall` in `fielding-body.js`, `SET_BESIDE` and `onceUp` in `field-steps.js`, the funnel in `defense.js` |
| [Santander throws home](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-06/14/5fee6a4e-2c8c7075-92384501-csvm-diamondx64-asset_1280x720_59_4000K.mp4), with [Soto](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-06/16/f31e6a14-be46a823-2c8f5352-csvm-diamondx64-asset_1280x720_59_4000K.mp4) and [Rojas](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-06/03/1698df0b-7fdb7371-209f4a82-csvm-diamondx64-asset_1280x720_59_4000K.mp4) | The hands part 0.47 s before the release. The arm hangs straight down at 0.32 s, with the hand on top of the ball. It is level and almost straight behind him at 0.19 s, the forearm is up at 0.12 s. The glove arm points at the target until 0.17 s. | `LONG` in `throw-arm.js`, for an outfielder with 0.9 s or more; less than 0.62 s keeps the short way |
| Nathan (the owner) | The palm faces behind the thrower at about the moment he is twisted the most, before he unwinds. | The palm and the extra 11 degrees of the chest (`wind` in `defense.js`) are at their most 0.2 to 0.16 s before the release. The 11 degrees are by eye. |
| [Tylor Megill walks off the mound](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-06/03/17bdf227-6f24df95-9cf2b2bd-csvm-diamondx64-asset_1280x720_59_4000K.mp4) | The shoulders are low and the arms hang beside him with a soft elbow. They swing from the shoulder. | `LOOSE_SHOULDER` in `defense.js` and `strideArm` in `gait.js`, now also for the men who walk between the innings and after an at-bat (`side-change.js`). The bat goes with the arm (`bat-hold.js`). |
| [Miami's double play](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-06/05/df5396b3-c69d8bc9-7b1550c2-csvm-diamondx64-asset_1280x720_59_4000K.mp4) at 0:10 and [Isbel out at first](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-06/09/d0e00099-5d99dcc7-659e22cf-csvm-diamondx64-asset_1280x720_59_4000K.mp4) at 0:22, slow replays | The first baseman's front foot is down far out while the ball is still metres away. His trunk goes out over it after that, and the glove last. In the second one the throw is wide. His foot was down before he knew that, and he leaned the other way over the bag. | `EARLY` in `footwork.js` (0.15 s sooner on a full stretch), `out` and `lastly` in `defense.js`. The times are by eye: the replays are slowed by an unknown amount. |
| [Stubbs throws out Wong at second](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-06/11/2a8eda6a-900b9c48-e6c7fbe7-csvm-diamondx64-asset_1280x720_59_4000K.mp4), slow replay at 0:07 | He takes the ball to his chest at once and his trunk comes up with it, knees still bent. The ball goes from the mitt straight to his ear. The elbow stays bent at the height of his shoulder and the hand is never far behind his mask. | `pullTime` and `pullUp` in `catcher.js`, `QUICK` in `throw-arm.js`. |
| Double-play turns: [Hoerner](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-06/04/80a65e3b-f393f660-c673ff15-csvm-diamondx64-asset_1280x720_59_4000K.mp4) at 0:15, [Miami](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-06/05/df5396b3-c69d8bc9-7b1550c2-csvm-diamondx64-asset_1280x720_59_4000K.mp4) at 0:08, [Boston](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-06/08/ffec5e5c-7080f775-51ebeb0a-csvm-diamondx64-asset_1280x720_59_4000K.mp4) at 0:23 | A second baseman waits with his left foot on the bag, both hands at his chest, steps back off it with the right and strides to first. A shortstop drags his right foot across the bag. | `onTheEdge` in `footwork.js`: a man who opens to his glove side for the throw waits behind the bag with that foot on its edge, the other one wide behind him. He turns on the back foot and takes one step. His hips stay between his feet, and his arm goes the short way beside his cap (`compact` in `defense.js`). |

**The back leg of the stretch** is almost straight at the catch, with the front of the shoe on the bag (Nathan, from the
Miami replay). Drawn on the bag, the knee bends 12 to 21 degrees on 16 long stretches of two games. `REAR_LEG` in
`defense.js` puts the hips that far out toward the throw. For a low ball the chest goes down and the leg stays straight.
The game often brings the ball only 1.4 to 2 m from the bag, so he stays more upright than the man in the replay.

**Low throws.** Infielders often let the ball go lower than the 1.80 m of the game now. In Savant's 2024 data on throws
to first (from the game's throwing work), the middle is 1.57 m at short and 1.43 m at second. `UPRIGHT_ARM` in
`fielding-body.js` bends him at the hips for a lower release, and `slotOf` in `throw-arm.js` drops the arm. A ball that
leaves a low hand faster than 20 m/s is such a throw. A slower one is an underhand toss (`TOSS_PACE` in `defense.js`).
How much is trunk and how much is arm is **by eye**, and so is the head on a fly ball: he watches it into the glove,
then looks down at it.

## Throws next to film

Compared in December 2026 in rows of twelve frames, real over ours, from 0.5 s before the release to 0.2 s after it.
Checkers who were told only which row was real listed what was different, four rounds with new ones each time. A point
counted when more than one film showed it. The films are three outfielders, four infielders and a catcher in practice (the
owner's reference films, not in the repository), [the double-play relay from Miami](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-06/05/df5396b3-c69d8bc9-7b1550c2-csvm-diamondx64-asset_1280x720_59_4000K.mp4)
and the toss under [Underhand tosses](#underhand-tosses-256).

| In the films | In the viewer |
| --- | --- |
| An outfielder leans back over his rear leg, then bows deep over a straight front leg after the ball. An infielder stays more upright. | `THROUGH_FAR` and `THROUGH` in `fielding-body.js` |
| The forearm lies back beside the head until about 0.05 s before the release, then the elbow opens | `ACTION` in `throw-arm.js` |
| The glove arm goes out at the height of the shoulder with a high elbow. The glove comes in to the ribs as the chest opens. An infielder keeps it in front of his chest until the ball is gone. | `leadArm` in `throw-arm.js` |
| A catcher's hands meet at his chest, and he keeps the mitt out in front of him until the front foot is down | `QUICK` and `LEAD_QUICK` in `throw-arm.js` |
| On a relay at second the front foot steps low, the glove stays folded at the front shoulder and the trunk stays upright after the ball | `LEAD_FOLD` in `throw-arm.js`, `turns` in `defense.js` and `field-steps.js` |
| The head goes over to the glove side as the arm comes through, and the face is a little open to the side until then | `tip` and `head` in `defense.js` |
| After the ball the back knee comes up beside the front one, and only then does the shoe kick up behind | `finish` in `field-steps.js` |

As a check, one more checker compared two of the real outfielders with each other. It found four large differences
between them, the same number as between either of two outfielders and ours. The lists alone cannot show much below that.

**An infielder's turn.** Three of the infielders are filmed from in front, about 30 degrees to the side of the throw. Seen
from there, all three turn past side-on: from 0.5 s to 0.26 s before the release a part of the back shows to the target.
The glove is then out in front of the chest, away from the target, and the ball is already behind him. A fourth, in the
major leagues, does the same. `infieldHips` and `infieldChest` in `defense.js`, `LEAD_TURNED` and `ROUND` in
`throw-arm.js` follow them, and meet the measured angles above as the front foot lands. He is up out of the pickup
0.34 s before the release, his back toe stays down until the ball goes, and his arm comes down past his chest over a
longer time.

One checker found four large differences between two of these infielders and another found seven between two others. Ours
next to a real one had five or six. **Still different:** two of the men step out later and shorter, one sits deeper
before the step, and all hold the glove closer after the ball. After a toss he stops, because the recording does not take
him farther.
All angles are **by eye**.

**Low and high throws of infielders.** Statcast's [first-base receiving data](https://baseballsavant.mlb.com/leaderboard/first-base-receiving)
gives the height at which each throw to first left the hand, so the clips are chosen by it. Low: [De La Cruz](https://bdata-producedclips.mlb.com/de3cdb42-0f4a-48e8-99c7-2efc22483321.mp4)
(1.15 m, release at 6.36 s), [Witt](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-09/27/918f4858-4239518f-20adf791-csvm-diamondgcp-asset_1280x720_59_4000K.mp4) (1.11 m, 3.56 s), [Turner](https://bdata-producedclips.mlb.com/d3093b95-0cad-4afd-965c-0e1181b7d5e7.mp4) (1.04 m, 6.28 s),
[Winn](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-05/10/1808e210-f70c8a73-5d2bbd15-csvm-diamondx64-asset_1280x720_59_4000K.mp4) (0.93 m, 4.55 s) and [McNeil](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-05/30/b4d94d45-2e570d12-fdceda11-csvm-diamondx64-asset-4000K.mp4) (1.15 m, 6.37 s). High: [Correa](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-06/01/6a9ac85a-0ad310eb-53cd27e4-csvm-diamondx64-asset-4000K.mp4) (2.22 m, 6.10 s).

| In the films | In the viewer |
| --- | --- |
| For a low one he is bent over his back leg 0.2 s before the release, hips first, and then stands up. He does not bend down to the ball's height as it leaves. | `BESIDE` in `fielding-body.js` |
| The elbow goes up first with the hand hanging from it. The hand is beside the cap 0.13 s before the release, lies back level with the elbow at 0.05 s, and comes round at the belt with a long arm. | `SIDE` and `LOWEST` in `throw-arm.js` |
| The glove goes out long at the target, below the shoulder, and stays there until the ball is gone | `LEAD_BESIDE` in `throw-arm.js` |
| His chest stays about side-on. It does not turn past that. | `closed` in `defense.js` |
| The front foot is down 0.18 s before the release, and the back one is off the ground 0.06 to 0.09 s before it | `ownSlot` in `field-steps.js` |
| For a high one the elbow opens as soon as the forearm is back: a long line up and away from the head | `HIGH` in `throw-arm.js` |

Three rounds of checkers: 5 or 6 large differences at first, 4 or 5 at the end, and 4 between Turner and McNeil. After the
last round the shoulder on the throwing side was put lower at the release and the back shoe kicks up less. **Still
different:** the feet come together about 0.1 s later than on film, he looks at the target earlier, and the high throw
rests on one close film, in which the glove goes up in front of the face. Ours keeps it in front of the chest.
All angles are **by eye**.

**From a toss to a full throw.** Between these there is a whole range, and the recording says how much of his arm a man
uses: `effort` in the catch, 1 for his own full throw, with `throw` for the way of the hand (`flip` is underhand). The
softest overhand one is read from [Singer](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-07/26/34ba17ef-e89cdf73-3d4a2762-csvm-diamondx64-asset_1280x720_59_4000K.mp4)
(release at 11.2 s), who walks into a throw to first: upright, the ball goes from the chest straight up past the ear, the
glove hangs low, and he walks on. That is `easy-throw.js`. From an effort of 0.58 to 0.92 the body, the feet, the turn and both
arms go little by little from that throw to the full one. A checker who saw four of these throws, without the numbers, put
them in the right order. An older recording does not have the two values. The speed and the height of the ball then
stand for them.

After the ball the finish grows with the effort as well. Read from the infield films under
[Throws next to film](#throws-next-to-film), two of them side by side with ours: after a hard throw from a stand the chest bows over the front leg and turns on past the
target, the arm sweeps down past the other knee and the elbow then bends again, and the back leg rises late, long and high.
The front foot stays down until the other one lands. After a soft throw he stays upright and his feet stay near the ground.
`DEEPER` in `fielding-body.js`, `goesOn` in `defense.js`, `PAST` in `throw-arm.js` and `braced` in `field-steps.js` hold this.
Moving, he runs on through the throw and the leg does not go up. **Still different:** on the films he goes on one or two
steps toward the target. The recording stops him where he throws. The amounts are **by eye**.

**An infielder who takes the ball to the base himself.** [Chisholm](https://mlb-cuts-diamond.mlb.com/FORGE/2025/2025-04/17/61f94f2e-55c8c9ee-62c190ec-csvm-diamondgcp-asset_1280x720_59_4000K.mp4) (slow replay, release at
20.8 s), [Albies](https://mlb-cuts-diamond.mlb.com/FORGE/2025/2025-08/20/b58ad384-98f0659e-5d11f937-csvm-diamondgcp-asset_1280x720_59_4000K.mp4) (slow replay, 23.0 s), [Winn](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-06/15/8b83fbaa-11dd32c1-cdefce0e-csvm-diamondx64-asset_1280x720_59_4000K.mp4) and
[Volpe](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-08/20/aada4404-5ad7b4f5-93e97adc-csvm-diamondx64-asset_1280x720_59_4000K.mp4) all run with both hands on the ball at the chest. The hands part about 0.3 s before the release, as the foot
comes to the base, and the arm goes up the short way. `takesItHimself` in `exchange.js` picks these plays. Before, he
held the ball beside his ear while he still ran. A checker found five large differences between ours and Chisholm, and
five between Chisholm and Albies. **Still different:** Chisholm throws while his foot is on the base, ours one step past it,
where the recording has him. All angles are **by eye**.

**The jump throw from the hole.** Six plays of 2024, chosen by the thrower and the height of the release: Peña
([September 22](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-09/22/c66b1339-af8c2629-edabe0de-csvm-diamondgcp-asset_1280x720_59_4000K.mp4), slow replay, release at 12.62 s, and
[May 20](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-05/20/6db5b7bd-59ef0659-e8a37215-csvm-diamondx64-asset_1280x720_59_4000K.mp4), slow replay, 15.79 s), [Lindor](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-05/20/690d115d-d9c561ed-12be24d4-csvm-diamondx64-asset_1280x720_59_4000K.mp4) (5.33 s),
[Ornelas](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-07/23/42ef25c7-91f4176c-bbf4c631-csvm-diamondx64-asset_1280x720_59_4000K.mp4), [Kreidler](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-08/31/b6f5838a-d0c86269-9ef267a8-csvm-diamondgcp-asset_1280x720_59_4000K.mp4) and
[Anderson](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-04/22/5cbb42f3-ad90565f-772190ee-csvm-diamondx64-asset_1280x720_59_4000K.mp4) (these three from behind). All throw right-handed.

| In the films | In the viewer (`jump-throw.js`) |
| --- | --- |
| He plants the foot on his glove side 0.36 s before the release, in front of him on his way, and goes up from it at 0.17 s | `PLANT` |
| The other knee comes up past that leg and out to the side, and the leg kicks out long behind him, away from the target. The belt tips up over it. | `KICK`, `KICK_OUT`, `BELT` |
| The leg he went up from hangs straight, then swings to the target. He lands on it. | `HANG` |
| Both hands go from his belt to the back shoulder, and part there 0.18 s before the release. The ball goes straight up beside the cap, with no swing down and back. | `ARM`, `AT_SHOULDER` in `exchange.js` |
| The glove stays in front of the chin and the front shoulder, and goes up to the height of his face after the ball | `GLOVE` |
| He is side-on as he leaves the ground, and turns to the target in the air | `HIPS`, `CHEST` |

His hips fly as any thrown body does: `flight` puts the top near the release, higher for a higher ball. Five rounds of
checkers against Lindor and both Peña plays: 4 to 6 large differences at first, 3 or 4 at the end, and 5 between Lindor and
Peña. **Still different:** the other leg comes through a little late with the thigh too level, he stands too upright as he
plants, and the elbow is straighter at the release. A ball that leaves above about 2.5 m needs the whole length of the arm,
and no man on the films reaches so far. How he lands and runs on is not on the
films, so that part is **by eye**, as all angles are.

## Outfielders taking a fly

Compared in December 2026 in rows of eight frames, real over ours, at the same moments and from the same angle. A
checker who was told only which row was real listed what was different. Clips are linked, never copied here.

| Source | What it shows | In the viewer |
| --- | --- | --- |
| [A fly to the Orioles for the last out](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-06/20/8989b5da-7d0a5af6-39690f5d-csvm-diamondx64-asset_1280x720_59_4000K.mp4), 0:05–0:07 | An easy fly: the glove alone goes up beside his face, stays there a moment, comes down past his shoulder and then to his belt. The other arm hangs. | `flyHands` and `gloveAt` in `fly-hands.js`, `gloveAlone` in `catch-form.js` (three outfielders in four) |
| [Caratini's sacrifice fly](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-06/10/72f78909-936110d7-ee963f72-csvm-diamondx64-asset_1280x720_59_4000K.mp4), 0:05–0:07 | The same with a throw to make: both hands are at his chest about half a second before the ball goes. | `HANDS_S` in `fly-hands.js` |
| [Ramos comes in on a fly](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-06/05/77ec0b79-f9bb0039-f6241258-csvm-diamondx64-asset_1280x720_59_4000K.mp4), slow replay 0:16–0:21 | A low one on the run: back flat, one arm far behind him, the glove swings on under him past the knee and comes up in front. | `low` in `fly-hands.js`, `bowOver` in `fielding-body.js` |
| [Gurriel's running catch](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-06/09/9a8ac5dd-7f6f2b78-46991cf1-csvm-diamondx64-asset_1280x720_59_4000K.mp4), slow replay 0:20–0:22, and [Siani over the shoulder](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-06/17/f1e46e03-fceb6d85-2545da14-csvm-diamondx64-asset_1280x720_59_4000K.mp4), 0:16–0:20 | Over the shoulder: head right back, chest behind the hips, the other arm out level. The glove and his eyes stay up for more than half a second. | `over` in `fly-hands.js`, the arch and `chinUp` in `defense.js` |

**Revised 2026-12-28 (play report #1049, two more rounds of checkers against the first two clips).** The game now has
him take a fly over his cap and not at his eyes (`docs/calibration/2026-12-28-fly-above-the-eyes.md`), and the drawing
goes with it:

| What the real men do | In the viewer |
| --- | --- |
| The glove is on the glove side of his face, which stays in view; it never waits in front of his eyes | `gloveSide`, `CATCH.beside` in `catch-form.js`; the ready point under `aloft` in `defense.js` |
| The glove is still on its way up when the ball comes into it, and the elbow is under it on the way | `rises` and `bent` in `defense.js` |
| A fly a little over his cap he takes with a bent arm and stands straight under it; he leans away only under one far over his head | `high` and `up` in `fly-hands.js` |
| After the catch the glove gives down beside his cheek and his head comes down at once | `give` in `gloveAt`; `easy` in `defense.js` |
| The other arm is a little out from his hip as the glove goes up | `out` in `bareAt` |
| With both hands up, his elbows are down in front of his shoulders, not out by his ears | the two-hand pole under `lifts` in `defense.js` |
| With a throw to make the hands come down together to his chest, not in one frame | `high` in `gatherBall`, `exchange.js` |

**Still different:** the real men walk or drift under the ball and ours stands on two planted feet (the recording);
with nobody on base ours throws the ball in after 0.75 to 0.9 s and the real men take about 2 s (the game); a ball
that the game has him take 2.1 m up or more needs an almost straight arm.

He dives off one foot with both arms out, and his legs swing up behind him as his chest stops (`fielder-dive.js`).
Going back for a ball he keeps his eyes on it over his shoulder for the first second (`FIRST_LOOK_S` in `eyes.js`).
All angles and times are **by eye**. How soon he stops after the catch and gets up from a dive comes from the recording.

## Walk and jog beside real players

Compared in December 2026 in rows of eight frames, real over ours, at the same moments of one stride and from the same
angle. Checkers who were told only which row was real listed what was different. Clips are linked, never copied here.

| Source | One stride (two steps) |
| --- | --- |
| Walks: [Goldschmidt](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-07/10/e236cbc9-d8cfe981-9cc8c442-csvm-diamondx64-asset_1280x720_59_4000K.mp4), [Megill](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-06/03/17bdf227-6f24df95-9cf2b2bd-csvm-diamondx64-asset_1280x720_59_4000K.mp4), [Skenes](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-06/11/aa1d5a2a-610bcdb8-c521283b-csvm-diamondx64-asset_1280x720_59_4000K.mp4) | 1.05 to 1.15 s |
| Home run trots: [Robert](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-06/04/0b2bff5d-f839756a-20eb6ea2-csvm-diamondx64-asset_1280x720_59_4000K.mp4), [Morel](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-06/04/8a8cc451-80b06608-05be8872-csvm-diamondx64-asset_1280x720_59_4000K.mp4), [Rodríguez](https://mlb-cuts-diamond.mlb.com/FORGE/2025/2025-06/05/af7cf3e6-da3cc4f6-468d6f19-csvm-diamondx64-asset_1280x720_59_4000K.mp4), [Grisham](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-06/09/5d8a71a9-43b9469b-84df629c-csvm-diamondx64-asset_1280x720_59_4000K.mp4) | 0.62 to 0.77 s |

- **Walk.** The heel lands first in front of an almost straight knee. The back foot rolls up on its toes before it
  leaves (`HEEL_UP` in `change-steps.js`), and the free foot passes low over the ground (`SKIM`). `SWING.walk` and
  `CYCLE.walk` in `stride.js` hold the leg and arm angles.
- **Trot.** The foot lands a little ahead of the hips on an almost straight leg, and the body goes over it. The free heel
  folds up behind before the knee comes through. The hands stay low, near the ribs.

## Runners beside real players

| Source | What it shows |
| --- | --- |
| Full speed: [Carroll](https://mlb-cuts-diamond.mlb.com/FORGE/2025/2025-05/10/0bc5bd64-df70f1bf-76e1bcdc-csvm-diamondgcp-asset_1280x720_59_4000K.mp4), [Crow-Armstrong](https://mlb-cuts-diamond.mlb.com/FORGE/2025/2025-05/17/d811ce44-c90e61ad-63b810ee-csvm-diamondgcp-asset_1280x720_59_4000K.mp4), [Witt](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-06/30/e0fb464c-0084f821-7067d885-csvm-diamondx64-asset_1280x720_59_4000K.mp4), [Langford](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-06/09/5a424ad8-18bf384c-c0d359a9-csvm-diamondx64-asset_1280x720_59_4000K.mp4) | 0.21 to 0.24 s for a step. The foot lands a little ahead of the hips with the knee bent. The front hand comes to the chest or chin, the back elbow almost to the shoulder, and the arm opens as it passes the hip. |
| Stops without a slide: [Edman](https://mlb-cuts-diamond.mlb.com/FORGE/2025/2025-05/21/349b8e1f-60c7f046-dea3be75-csvm-diamondgcp-asset_1280x720_59_4000K.mp4), [Wood](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-07/01/de0fce2d-ca637378-f2b19c4b-csvm-diamondx64-asset_1280x720_59_4000K.mp4) | The steps get shorter, the heel lands well ahead, the hips sit low behind the feet. He looks down at the base. On it he sinks on bent knees for most of a second, his hips back, and one arm swings up in front of him (`settle` in `gait.js`, `CHIN_DOWN` in `eyes.js`). |
| Slides, feet first: [Judge](https://mlb-cuts-diamond.mlb.com/FORGE/2025/2025-05/20/b7cff811-ef61d3f6-23bf830e-csvm-diamondgcp-asset_1280x720_59_4000K.mp4), [Chourio](https://mlb-cuts-diamond.mlb.com/FORGE/2025/2025-05/13/82ee6110-29590239-fc96debe-csvm-diamondgcp-asset_1280x720_59_4000K.mp4), [Freeman](https://mlb-cuts-diamond.mlb.com/FORGE/2025/2025-05/31/3805e19c-c8062b75-62b868ae-csvm-diamondgcp-asset_1280x720_59_4000K.mp4), [Ohtani](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-06/17/660f594d-6c5e10f3-7476440b-csvm-diamondx64-asset_1280x720_59_4000K.mp4), [Ozuna](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-07/06/ba470c1e-504bcf15-35dd2591-csvm-diamondx64-asset_1280x720_59_4000K.mp4), [Meadows](https://mlb-cuts-diamond.mlb.com/FORGE/2025/2025-06/02/e522b643-f801ebac-907532db-csvm-diamondgcp-asset_1280x720_59_4000K.mp4) | The hips drop first. One leg goes out long and low, the other folds flat under him with its knee on the dirt. The arm over the leading leg goes up high, the other hand goes down behind him. He gets up over the folded leg in one motion (`feetFirst` in `field-slide.js`). |
| Slides, head first: [Cruz](https://mlb-cuts-diamond.mlb.com/FORGE/2025/2025-06/04/1f742903-b8113aac-0ecffd8f-csvm-diamondgcp-asset_1280x720_59_4000K.mp4), [Crow-Armstrong](https://mlb-cuts-diamond.mlb.com/FORGE/2025/2025-05/17/d811ce44-c90e61ad-63b810ee-csvm-diamondgcp-asset_1280x720_59_4000K.mp4), [Kim](https://mlb-cuts-diamond.mlb.com/FORGE/2025/2025-05/15/b49646a9-aff0a9d0-85ec4f79-csvm-diamondgcp-asset_1280x720_59_4000K.mp4), [Springer](https://mlb-cuts-diamond.mlb.com/FORGE/2025/2025-05/21/f6bfcab2-1f56ac31-ccfd3e03-csvm-diamondgcp-asset-4000K.mp4) | The chest goes down over the last foot (`bowOver`). The hands meet the ground first, with the legs still up behind, one well above the other (`flying`, `legsUp`). He gets up over his knees. Then he pushes his chest up on his arms (`prop`) and a knee comes under him. |
| Round a base: [Langford](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-06/09/5a424ad8-18bf384c-c0d359a9-csvm-diamondx64-asset_1280x720_59_4000K.mp4), [McCarthy](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-06/16/2b07d72d-7eed7d9c-feac5159-csvm-diamondx64-asset_1280x720_59_4000K.mp4), [Carroll](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-06/11/a4a04b83-e048f4ba-90285b02-csvm-diamondx64-asset_1280x720_59_4000K.mp4), [Chourio](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-06/18/447d8d86-6d2d319d-6d98b009-csvm-diamondx64-asset_1280x720_59_4000K.mp4) | He leans in from the feet up in one line. The inside shoulder drops with the belt (`shoulderTip` in `gait.js`). |
| Out of the box: [Shaw](https://mlb-cuts-diamond.mlb.com/FORGE/2025/2025-05/27/082fb516-91643753-dff7d28d-csvm-diamondgcp-asset_1280x720_59_4000K.mp4), [Miranda](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-07/06/b8f2e81b-df1f2ff5-1f816795-csvm-diamondx64-asset_1280x720_59_4000K.mp4), [Greene](https://mlb-cuts-diamond.mlb.com/FORGE/2025/2025-05/12/03ee06f3-725e6c6c-34a0c6c2-csvm-diamondgcp-asset_1280x720_59_4000K.mp4) | He stays low for four steps with his head level. He does not put his head far back for a high ball (`HEAD_BACK` in `swing.js`). On seven clips he picks his front foot up 0.50 to 0.67 s after contact and puts it down again shorter, on a long, wide base. His top hand leaves the bat after 0.33 to 0.42 s, and the bat then trails behind him from the other hand (`SHORTER` in `swing.js`, `TRAILS` in `bat-carry.js`). The back foot takes the first step and lands after 0.83 to 1.0 s. The next step takes about 0.32 s, then each about 0.17 s (`CROSS_S`, `BOX_SWING` in `gait.js`). |
| Back to his base when the ball is dead: [Santander](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-06/24/2baa3c3e-974ab10e-21613b54-csvm-diamondx64-asset_1280x720_59_4000K.mp4), 3:20 and 4:36, after two foul balls | He looks to the plate over his shoulder for about a second as he turns, then drops his head and walks with his arms loose, straight to the base. Coaches ask a man on a taken pitch to work back with his eyes on the ball ([Moeller](https://chadmoellerbaseball.com/leads-secondaries-and-working-back-to-the-base/)), so ours first comes back a step or two sideways (`back-to-base.js`, `watchful` in `gait.js`). His walking pace is **by eye**. |

The real men differ: Carroll runs more upright than ours and Witt leans more. A trotter's planted foot starts ahead of
him, so his whole leg leans forward for less of the step than `runner-lean.test.js` asked before. The test now follows
the film. The angles in `stride.js` are fitted **by eye** to these frames, and so is how low he sits to stop
(`BRAKE_SINK` in `gait.js`).

## Tags on a man who slides, the backhand, and the last changes from the checkers (December 26)

| Source | What it shows | In the viewer |
| --- | --- | --- |
| Rafaela's throw home, Jung is out (MLB 2024, slow replay from center field) | The catcher is down on his left knee before the ball comes and sits back over that heel. The right foot is flat, out to the side and under his hips, with that knee turned out. Both arms reach out, the glove goes down to the shin and rides up the leg to the hip. The runner takes him along: 0.35 s after the tag he is up over him, on both knees, with his chest the higher one and an arm round him. | `low-tag.js`, `onLeg` in `body-tag.js` |
| [Kiner-Falefa at second](https://bdata-producedclips.mlb.com/e218c2ea-6d6c-43e8-a5cc-d207d2cc6317.mp4), slow replay 0:18–0:21 | The throwing-side leg goes far out and that knee sinks to the dirt. He leans to the runner over the other knee, with the bare hand on his thigh. The glove stays on the runner. | `KNEEL` in `steal-cover.js` |
| [A tag at second](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-06/07/0c81f5c0-16052a65-0c54add3-csvm-diamondx64-asset_1280x720_59_4000K.mp4), 0:06–0:09 | The same on the other knee. The glove waits low in front of the bag. | `KNEEL` in `steal-cover.js` |
| Two third basemen take a grounder backhand on the run (the owner's reference films, not in the repository) | The legs stay long and the chest goes lower than the belt. The glove goes out beyond the throwing-side foot, fingers down, about half a metre past the foot he stands on. He folds late, in the last quarter of a second, and his face goes down along the arm. The back foot has only just left the ground and trails far behind. The bare arm is stretched out behind him until he has the ball. He stays bent as he brakes, and the glove stays low with a long arm until his hands meet. | `backhand` in `catch-form.js`, `HEAD_DOWN` in `fielding-body.js`, `BACKHAND_PAST` in `field-steps.js` |
| A shortstop turns a double play (the same films) | He bends at the hips over the ball and stays bent until he throws. | `turnTwo` in `defense.js` |
| Rollins takes a slow roller (the same films) | He is tall until about 0.2 s before the ball, then bends at the waist over nearly straight legs. He takes the ball with his bare hand outside that foot, with the arm straight down, that shoulder low and his head over that foot. The glove hangs beside his other hip, with a loose elbow. The arm goes back low and he stays bent. The throw is the next row. | `bare-hand.js` when the recording marks the catch, `fieldingBody` in `fielding-body.js` |
| The same play, from the pickup to 0.2 s after the ball | He throws in the next step, off the foot on his throwing side. That foot is down from about 0.25 s before the ball goes. Both arms go out long at the height of his shoulders, with his back still bent and his face down. Then he comes up on that leg and leans back from the target. The other foot trails behind him, swings out long, and is still in the air as the ball goes. It lands about 0.1 s later. The arm comes round level or lower, and the hand rises after the ball. This ball leaves at his belt, lower than most: in MLB (Statcast 2024) third basemen who charge let it go at 1.67 m in the middle and 1.25 m in the lowest tenth | `run-throw.js` |
| [Arenado](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-06/28/0221f4c2-4566b7bc-9d9848e5-csvm-diamondx64-asset_1280x720_59_4000K.mp4), [Bregman](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-06/30/e5f699cb-d8ed43cd-9a728432-csvm-diamondx64-asset_1280x720_59_4000K.mp4), [Paredes](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-09/15/9bc8cef6-7d443ac2-18ff3e88-csvm-diamondgcp-asset_1280x720_59_4000K.mp4), [Arcia](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-09/01/04934be1-5f7b63b5-3c5037e6-csvm-diamondgcp-asset_1280x720_59_4000K.mp4): four bare-hand throws on the run (MLB 2024), 60 frames a second, seen from the side of the throw | His chest stays low until 0.2 s before the ball goes. The arm goes out long, then bends at 0.1 s: the hand is up beside his cap and the elbow no higher than the shoulder. The elbow drops to his ribs, the forearm falls back level and comes round low. Three of the four let it go at the belt or just over it, one at his chest. The other leg swings out long at the target, with the foot as high as the knee or the hip, and lands 0.15 to 0.2 s after the ball. He comes off the foot he threw from first, so both are in the air. | `run-throw.js`, also after a pickup with the glove at a full run |
| A pitcher takes a ball right back at him (the same films) | He is still bent over his front leg from the pitch, with the back leg up behind him, 0.7 s after the ball left his hand. That foot comes down just before he has the ball, in one long step to it. He does not stand up in between. | `freeLeg` in `delivery.js`, `staysBent` in `fielding-body.js` |

He goes down before the catch only for a low ball in front of him. For any other he needs 0.42 s
from the catch to the tag (`TIME`). With less he tags on his feet. He goes to a place beside the
runner's way, because the recording can have him in it.

The recording ends a slide at the out. A runner who is tagged or forced out on the way in still has his
speed, so the viewer lets him slide on until his recorded path stops, over the base if it goes there
(`slidesOut` in `slide-choice.js`). Still different from the replay: the runner sits more upright than
the real man, and a throw that comes in on the ground is taken by the shin, not at the belt.

On a throw across the infield the front foot lands about half his height ahead of the back one in the
films. In the viewer it is 40 to 52 percent, longer for a harder throw (`SET_STRIDE` in
`field-steps.js`). His feet pass beside each other on the way.

A man who was running sits down to stop. One who only jogs in, such as a hitter who walked, stops
upright (`settle` in `gait.js`).

On a long stretch at first the glove waits in front of his face and goes out last, the other arm is
out low to the side, and the front foot is far out and a little to the glove side (`footwork.js`).
When the ball is farther than his arm reaches, his chest and hips go to it, and his back keeps its
length. An infielder who takes a
ball at his throwing-side foot stays bent over it until the ball leaves the glove (`late` in
`fielding-body.js`). The bodies were compared from the same camera angle as the replays. All
distances, angles and times are **by eye**.

## The back and the build

Checkers who saw all the moves next to film kept naming the same three things: a back that folds in one sharp bend at the
belt and is stiff above it, a thin body, and a long neck. `spine.js`, `rig.js` and `fittedBody` in `profiles.js` hold the
corrections. The poses did not change: the belt, the neck, the hands and the feet are where they were.

| Source | What it gives | In the viewer |
| --- | --- | --- |
| [Esola and others, 1996](https://pubmed.ncbi.nlm.nih.gov/9122766/): a man who bends forward to 111 degrees has 41.6 degrees of it in the loin and 69.4 at the hips. In the first 30 degrees the loin has 1.9 times the part of the hips, from 30 to 60 degrees 0.9 times, and from 60 to 90 degrees 0.4 times | The back bends first and the hips later | `PELVIS`, `DEEPER`: the pelvis takes 0.31 of a lean of 30 degrees and 0.37 of one of 90. That is less than here in a deep bend. It is **fitted** to the outline of real backs on film (below) |
| [Sharif University of Technology, sensors on the back](https://repository.sharif.edu/resource/428551/) (read from the summary only): a full bend of 118 degrees has about 48 at the pelvis, 50 in the loin and 20 in the ribs, where the lower ribs have 15 of the 20 | The ribs bend little and the shoulder blades least | `LOIN` and `RIBS` shape one curve from the belt to the neck, **by eye**; `rig.js` hangs the shirt on three places along it |
| [López-Miñarro and Muyor, 2017](https://doi.org/10.26582/k.49.1.2) (read from the summary only) and the owner's reference films with MLB clips, not in the repository | Athletes who stand have ribs that are round to the back and a hollow loin, and the ribs stay round as they bend. In seven film frames, from upright to bent low, the back goes out behind the line from belt to collar by 0.12 to 0.19 of its length, highest at 0.7 to 0.8 of the way up | `resting`: the curve of a man who stands, a third of it, because the shirt hangs over the hollow. Ours went out by 0.07 to 0.10, highest in the middle. Now it is 0.12 upright and 0.14 to 0.18 bent, highest at 0.7 |
| [ANSUR II, the US Army's survey of 2012](https://www.openlab.psu.edu/ansur2/), public file for men. Middle of the 218 men from 1.83 to 1.93 m and 86 to 102 kg (1.86 m, 93.8 kg): neck 400 mm round, chest 1084, waist 962, seat 1052, thigh 645, calf 402; the waist is 336 wide and 240 deep | The girths of a man of a ballplayer's size | The ratios in `fittedBody` and the rows of the shirt and trousers in `uniform.js`. A tape round the drawn usual man gives about 400 for the neck, 980 for the belt and 1140 for the chest with the shirt on. The seat and thighs are a little more than the skin, because the trousers are loose |

Ballplayers are not soldiers: the same height and weight can sit in other places. A heavier or lighter player is still drawn
heavier or lighter, from his own height and weight in the recording. The shoulders keep their width and the legs their
length, because the gloves, the bat and the shoes are fitted to them.

After the ball is gone and there is nothing to field, a pitcher now comes up slowly, still turned to his glove side, and his
back leg swings on and lands turned (`until`, `easyHips`, `easyArm` in `delivery.js`), as in six MLB clips from center field.

The owner looked at the men close up on 2026-12-28 and named three faults. His word goes before the film comparison:

- **Collar:** "it's big and bulky". The neck of the drawn man is 6.3 cm from the middle to each side, 3 to 4 cm above the
  base of the neck. The collar stood 2 to 4 cm off it, as a ring. Now the top of the shirt, the neckband of the undershirt
  and the piping lie on the neck (top rows of the shirt and `placket` in `uniform.js`). The umpire's collar lies flat too.
- **Seat:** "we don't need to see the split between their butt cheeks". Each trouser leg was round by itself up to the
  belt. Now the cloth goes straight across from one buttock to the other, down to where the legs part (`seat`, `MIDDLE`),
  the middle of the seat moves with the belt and not with a thigh, and the two legs are lit as one piece of cloth.
- **Thighs:** "too far protruding". A man who stood had his hips so low that his knees were bent 29 degrees and his thighs
  leaned 15 degrees out in front of his belt. `STAND_HIPS` in `change-steps.js` puts the hips higher: 10 to 15 degrees at
  the knee. The thighs and the seat are slimmer again (`fittedBody`: thigh 0.93, hips 0.96), and the front of the thigh
  stays behind the buckle. This is less than the ANSUR girth of the thigh, **by eye**. The owner said on 2026-12-29
  that he gave this note before he knew that the fault was in the clothes: see "The build of an athlete".

**Still different:** real clothes hang over the belt and fold, and ours are smooth. A man who bends very low is still a little flatter than on film. Many real pitchers step off the mound to the side after a pitch.

## Real proportions

The owner asked for a full check of the body of the drawn man against real players (2026-12-29): proportions, sizes and
details. The man who stands was drawn from all sides next to photos of MLB players, and two fresh checkers, who knew
nothing about the work, listed each difference (21, then 25). The moves did not change.

| Source | What it gives | In the viewer |
| --- | --- | --- |
| [ANSUR II](https://www.openlab.psu.edu/ansur2/), [public file for men](https://tools.openlab.psu.edu/publicData/ANSUR_II_MALE_Public.csv), the same 218 men as in "The back and the build" | The base of the neck is at 0.85 of the height (0.82 at the notch in front, 0.87 at the bone behind) and the shoulder point at 0.82. Upper arm 34 cm round when it hangs (37 flexed), forearm 32 flexed, wrist 18, hand 20 cm long. Shoulders 43 cm from point to point and 52 across the muscles | The skeleton of the poses has the base of the neck at 0.83: the back is about 4 cm short and the legs are that much long. `BACK_RISE` in `rig.js` draws the neck and the collar 2.5 cm higher, and the cloth on the shoulders half of that. The upper arm was 30 cm round and is now 34 (`UPPER_ARM` in `retarget.js`). The forearm was thin near the wrist (`fullForearm` in `athlete.js`). The hand was already 20 cm |
| 30 photos of MLB players at games from [Wikimedia Commons](https://commons.wikimedia.org/wiki/Category:Major_League_Baseball_players), free licences, most by Keith Allison. Reference only, not in the repository | The shoulder of the jersey lies flat on top with a seam where the sleeve starts. The sleeve is wide and ends 5 to 10 cm above the elbow. The shirt is flat across the chest and hangs a little over the belt. Long trousers are straight and open, and end on the shoe. The cap is a round dome, pulled down to just above the eyebrows, with a bill as wide as the face. The buckle is small | Top rows of `shirtRows`, `YOKE_RISE` and the rows at the belt in `uniform.js` (the top rows changed again in "The side outline"); sleeve rows in `rig.js`; `LONG_HEM` and the straight rows of `trousers`; the dome rows, `nape`, `billWide` and `CAP_DOWN` in `head.js`; the buckle is 5 cm by 3 cm. All these shapes are **by eye** from the photos |

What follows from these changes in other files:

- A hitter's long trousers go in to the ankle (`tapered`), because the shin guard is strapped over them.
- The catcher's shirt is flatter under the chest pad.
- The place of the glove in a dive tag is fitted to the thicker sleeve (`TAG_OFF` in `tags.js`). Fit it again when the arm or the sleeve changes.
- The outline for "elbow in shirt" (`body-angles.js`) follows the new rows up to the chest. The cloth that stands over the shoulders is not part of the trunk there.

**Still different:**

- Professional players are heavier in the shoulders and the neck than soldiers of the same height and weight. Each man keeps the build that his own height and weight give. For the thighs and the seat, see "The build of an athlete".
- The skeleton keeps its short back and its low shoulder joints. To correct them, each move must be fitted again: a trial that moved the shoulder joints up changed the dives, the tags and the throws.
- The head is about 4 percent large.
- A man who stands holds his arms about 20 degrees out from his sides, and real players let them hang.
- Real cloth has folds and the shirt hangs farther over the belt. The seat has no pockets.
- A real sleeve hangs on the arm. Ours is a stiff cone that is widest at its hem.
- See "The side outline" for the hump behind the neck, which this check did not find, and for the slope from the neck to the shoulders.

## The build of an athlete: thighs, seat and waist

The owner asked for the thighs, the seat and the waist of an athlete (2026-12-29). A tape was held to the drawn man
of the usual size (1.87 m, 94 kg) where he stands at ease, close up and far away, and to the men of the survey.

| Source | What it gives | In the viewer |
| --- | --- | --- |
| [ANSUR II](https://www.openlab.psu.edu/ansur2/), [public file for men](https://tools.openlab.psu.edu/publicData/ANSUR_II_MALE_Public.csv). Of the 218 men from 1.83 to 1.93 m and 86 to 102 kg, the 72 with the smallest waist for their seat (1.87 m, 92.7 kg) | On the skin: thigh 65.0 cm round just under the seat, seat 105.3, waist 90.6, calf 40.5, neck 39.7. All 218: thigh 64.5, seat 105.2, waist 96.2. The lean men have the same thighs and seat and 6 cm less waist | Near body, with the cloth: thigh 63.0 → 67.3, seat 106 → 110.7, belt 92.5 → 89.6. Far body, which has no cloth: thigh 55 → 66, seat 90 → 106, belt 92 → 92 |
| The model's own body (MakeHuman, see ASSETS.md), measured in its rest pose at 1.81 m | Thigh 60 cm, calf 39 cm. A third of all the 4,082 men of the survey have a thigh below 60 cm: this is an average fit man, not a player | The far body is this mesh. It was drawn with the thigh at 0.86 of its width and was 15 cm smaller round the seat than the near body, so a man got thinner when the camera went away |

What changed:

- `fittedBody` (`profiles.js`): thigh 0.93 → 1, hips 0.96 → 0.97, waist 0.93 → 0.91. The trouser legs, the seat, the
  belt and the bottom of the shirt follow these.
- `uniform.js`: at the top of the leg the added size of the thigh is in front, on the quadriceps (`forward`), and the
  cloth of the seat stands 0.4 cm farther out (`glute`). A first trial made the hips 0.99 and the seat 0.8 cm
  farther out, with the thigh larger behind too. In the slow clip of a shortstop from behind, the two legs under
  the seat then showed as two buttocks with a line between them, which the owner did not want to see (note of
  2026-12-28). The seat that is drawn now is 111 cm round because the thighs under it are larger.
- Far body: the thigh is 0.93 of the model's width (`retarget.js`), and the hips and the seat of the mesh are made
  larger one time when it loads (`fullSeat`, `HIPS`, `SEAT`, `WAIST` in `distance.js`).
- Far body, the waist: the model's own waist at the navel is 82 cm round on this man, and the men of the survey are
  91 (32 cm wide, 22 deep). The first form of this change made it 79, which gave the far body wide hips under the
  waist of a much lighter man. `NAVEL` in `distance.js` now makes it 88 (32.5 wide, 22.5 deep). The loose shirt of
  the near body is 96 there.
- Umpires keep their size at both distances.
- The neck did not change. A level tape round the neck of the man who stands gives 44 to 46 cm, near and far. The
  survey gives 40 cm at the thinnest place, with the tape square to the neck, and 44 at the base (see "The side
  outline"). It is not thin.
- `fit.test.js` holds the tape to a man of each fielding position, near and far: the thigh from 65 to 70 cm, the seat
  from 108 to 114, the belt below 0.84 of the seat, and the far body within 4 to 8 cm of the near body at each height.

### What the body weighs

The owner asked for the weight of the body as a check that does not depend on the eye (2026-12-29). The far body is
one closed surface, so its volume is exact. The near body is clothes only and has no body to weigh.

| Source | What it gives | In the viewer |
| --- | --- | --- |
| The simulation (`physique` in `three_replay/body.rs`) | The usual player is 1.87 m with a body-mass index of 27: 94 kg (208 lb) | The far body of that man, without the cap: 83.8 litres before this change and 92.8 now. Long trousers add 1.9 litres of cloth |
| [Prior and others, 2001](https://journals.physiology.org/doi/full/10.1152/jappl.2001.90.4.1523): 67 male college athletes of 185 cm and 97.8 kg | 14.6% fat from body density, which is 1.065 kg for each litre by the Siri equation (495 / density − 450) | Weight = (litres − air in the lungs) × 1.065 |
| [StatPearls, functional residual capacity](https://www.ncbi.nlm.nih.gov/books/NBK500007/) | A man at rest has about 3 litres of air in his lungs. Body density is measured without that air | 3 litres are taken off the volume |
| de Leva, 1996 (segment weights of men, not read again for this change) | One foot is 1.37% and one hand 0.61% of the weight | The shoes (1.9 litres) are replaced by two feet, and the hand in the glove, which is not drawn, is added |

The far body weighed about 87 kg (192 lb) before and weighs about 97 kg (213 lb) now. Its surface is the cloth, which
is about 1 cm larger round than the skin at the thigh and the seat, so the body in it is nearer to 95 kg. The added
weight is in the legs (5.7 litres), the hips and belt (2.1) and the waist (1.2). `fit.test.js` weighs the far body of
each man with the short form (litres − 3) × 1.065 and requires 89 to 99 kg.

**Still different:**

- There is no published girth of the thigh of professional players. The survey is of soldiers, and players are
  probably heavier in the thigh than this.
- The body under the clothes did not change: near the camera it is hidden, and only the clothes have the new size.
  The file of the model (`athlete.glb`) is as it was.
- A deep bend at the hip still makes the trouser leg a block, because each leg has four parts only (thigh, knee, shin,
  belt). The size does not correct that. The fold of the cloth under the seat of a leg that is in front is as sharp
  as it was.
- The calf is as it was (40 cm with the sock or the cloth).

## The side outline

The owner saw that every man who stood had a hump behind his neck (2026-12-29). The check of "Real proportions" had
compared front and back views only. Compare the **side** outline with side photos before work on the body is shown.

The cause was the shirt, not the body. The body under the cloth has a normal back. The shirt stood 5 to 6.5 cm behind
it from the shoulder blades up, and its top rows were as deep at the collar as at the chest. So the cloth went out to
its full depth 1 cm below the collar, 8 cm behind the neck, and that corner was the hump. A higher collar made it
larger.

| Source | What it gives | In the viewer |
| --- | --- | --- |
| Side and three-quarter photos of first-base coaches and players at games, [Wikimedia Commons](https://commons.wikimedia.org/wiki/Category:First_base_coaches). Reference only, not in the repository | From the side, the back of the neck goes into the upper back in one slope with no step. The cloth is highest at the neck. The back is flat from one shoulder blade to the other. The top of the shoulder slopes down from the neck to the shoulder point | Rows of `shirtRows` in `uniform.js` from 0.18 up: the back is up to 2 cm nearer the body, and from the shoulder blades the rows go in to the neck (a slope of about 35 degrees). The chest side of each row did not move, so hands at the chest keep their room. `FLAT_BACK` and `FLAT_CHEST` make the trunk square from above. `YOKE_RISE` 4.3 cm puts the cloth on the top of the shoulder. All **by eye** from the photos |
| [ANSUR II](https://tools.openlab.psu.edu/publicData/ANSUR_II_MALE_Public.csv), the same 218 men | Neck 40 cm round at its thinnest place and 44 at its base. Chest 26 cm deep. The bone at the back of the neck is at 0.866 of the height | `NECK` 1.09 in `retarget.js`. `BACK_RISE` 0.055 in `rig.js` (the neck and collar are 3 cm higher than in the pose). `HEAD_AHEAD` 0.4 cm (the head of a man in a cap was carried 2.2 cm in front of his neck) |
| The same photos | Arms of players are thicker than the arms of soldiers of the same weight. A sleeve head is round over the shoulder muscle | `UPPER_ARM` 1.1, `FOREARM` 1.14 (`retarget.js`), `FOREARM_MID` (`athlete.js`), **by eye**. `bigMan` gives a big man half of the added thickness in arms and neck: with all of it his head looked small. Sleeve rows in `rig.js` |

Other changes that came with it:

- The dark band across the chest is gone: the shadow under the arm is only under the arm (`cloth` with `trunk`).
- The shadow of the head is on the collar only, not on the tops of the shoulders.
- The top of the arm piece is thin inside the sleeve (`tuckedArm`, `athlete.js`): its edge came out through the sleeve.
- The neckband is inside the new shirt back.
- A man who bends keeps his curved back: `spine.js` did not change.
- The hem of the sleeve is 1 cm nearer the arm, so the glove of a dive tag was fitted again (`TAG_OFF` in `tags.js`, measured on the 294 cases of `rig.test.js`).
- A wide surname takes 30 cm of the back, not 31.6: on a flat back it goes farther to the sides.

**Checks.** Two fresh checkers compared the fixed views (side, front, three-quarter, back; standing and bent) with
the photos. The second found no hump in any view. What it still named is in the list below.

**Still different** (the arms, the sleeve line and the hair were corrected after this, see the next section):

- The shirt has no folds. Trousers have no folds and no pockets.
- The far body is a simple shape for men who are small in the picture. Near the camera it has rough edges.

## Trunk, neck, hair, cap and sleeves

The owner compared the side view with a photo of a real player and with a 3D model of another maker, and it was still
wrong. The fixed set of pictures for each round is his six pictures and 15 photos from Wikimedia Commons (reference
only, in the project files, not in the repository). The numbers are from
[ANSUR II](https://tools.openlab.psu.edu/publicData/ANSUR_II_MALE_Public.csv), now 222 men of 1.83 to 1.93 m and 86
to 102 kg.

**Cause in the side view.** The trunk was a box. Measured on the standing man of 1.90 m: the shirt was 31 cm deep at
the waist and 27 cm at the chest, and its back was farthest out at the belt (15 cm behind the hip joints, 11 cm at the
shoulder blades). On the measured men the waist is 24 cm deep, the chest 26 cm and the seat 25 cm, and a back goes in
from the shoulder blades to the belt.

| What | Real | Before | Now | In the viewer |
| --- | --- | --- | --- | --- |
| Depth at the belt | 24 cm (ANSUR II) | 27 cm | 25 cm | `BELT.deep` 0.87 in `uniform.js` (the seat goes with it: 27.5 to 25.5 cm) |
| Shirt above the belt, back | in front of the shoulder blades | 4 cm behind them | 1 cm behind them | rows of `shirtRows` up to 0.27; the push at the loin is 2 mm, not 11 |
| Shirt width at the waist | waist 33.5 cm wide (ANSUR II) | 39 cm | 35 cm | the same rows; `body-angles.js` has the new outline |
| Upper chest from the side | the chest is farthest forward at the nipples and goes back to the collarbones (photos; the owner: "chest is protruding") | as far forward below the collar as at the nipples: 23 cm deep at the collarbones | goes back 3 cm from the nipples to the collar | rows of `shirtRows` from 0.38 up: the front goes back, the back stays |
| Neck | players' necks are thicker than soldiers' (photos); 40 cm on the measured men | 40 cm | 42 cm | `NECK` 1.15 in `retarget.js`, **by eye** |
| Neck to shoulder | the neck gets wide from above the collar in one slope, and the collar lies close on it (photos) | a column down to the collar | wider from 4 cm above the collar | `neckSlope` in `athlete.js`, up to 1.2 cm each side, **by eye**. A trial with 2.4 cm and a wider collar gave a cone of bare neck |
| Head | ear above the shoulder joint | 2 cm in front of it | above it | `HEAD_AHEAD` -1 cm in `rig.js` |
| Sleeve | the hem is 4 to 8 cm above the elbow and hangs near the arm (photos) | hem 8 cm above the elbow, 46 cm round | 6 cm, 44 cm round | sleeve rows in `rig.js`; three wide folds, not six narrow ones. A trial with 4 cm and 47 cm was a bell. The arm is 33 cm round there, the folds go out only, and the arm piece is thin from the hem up (`tuckedArm`, `athlete.js`), so that no skin comes through. Check the catcher: his bent arm came through first |
| Seat from the side | stands behind the belt (photos) | 1.5 cm behind the belt | 2 cm | `glute` in `seat` (`uniform.js`). A trial with 2.6 cm was a ball on a heavy man |
| Hands of a standing man | at the seams of the trousers | the bare hand 9 cm out from the thigh | 4 cm out; the hand in the glove is 3.5 cm nearer | `HANG_THIGH` and the standing angles in `strideArm` (`gait.js`). Only an arm that hangs: a swing keeps `PAST_THIGH` |
| Cap | the band is on the top of the ear, the bill slopes down (photos) | 2 cm above the ear, bill 7.5 degrees down | 0.7 cm lower, bill 9.5 degrees down | `CAP_DOWN`, `BILL_DOWN`, `nape` in `head.js` (a trial with 12 degrees put the eyes in shadow); the crown is 6 mm farther forward so that the brow stays under it |

**Hair.** The base model's hair has one mass and 21 loose strands. With a cut-out texture the strands were patches
with hard edges round the ear, and the mass went 6 cm down the neck to a point. Now only the mass is drawn, it stops
at the nape and round the ear (`shortHair`, `athlete.js`), and the skin has the colour of the hair where short hair
grows (`scalp`, `skinWithHair`): over the ear, in front of it and at the nape.

**Skin.** The neck part of each skin picture had another tone than the head part, which gave a patch with a hard edge
on the side of the neck. The neck part of `skin0` to `skin8` now has the tone of the head at the line where they meet.

**Other changes that came with it:**

- The shirt ends at the point of the shoulder and the head of the sleeve is the surface from there (`SHOULDER_END`,
  `uniform.js`). The chest goes round toward the armpit, so there is no hard fold between chest and sleeve.
- The collar ring and neckband are fitted to the thicker neck.
- The back of the shirt has a softer corner at the sides (`FLAT_BACK` 2.7, was 3.2): the corner was a hard
  upright line behind the arm.
- The glove of a dive tag was fitted again to the new sleeve (`TAG_OFF`, `TAG_OFF_STATURE` in `tags.js`, measured
  on the 288 cases of `rig.test.js`).

**Cloth that hangs.** A fresh checker said that the shirt lay on the body like paint, with the shoulder blades as
hard lumps and a clean line at the belt. Now the shirt has folds from below the chest to the belt, at the sides and at
the front beside the buttons, and its edge over the belt is uneven (`FOLD`, `BLOUSE` in `shapeJersey`, `uniform.js`).
The folds are valleys of up to 8 mm, so nothing under the shirt comes through, and the buttons and the number stay
flat. The shoulder blades show 4 mm, not 7 mm. This is **by eye** against the photos; real cloth moves, and ours does
not.

**Looser cloth, collar and eyes (second group).** Folds of 8 mm did not show on dark cloth in soft light. The folds
are now up to 15 mm deep (`FOLD` 0.09) and the cloth's own colour is 30% darker at the bottom of a fold (`FOLD_SHADE`,
`foldValley`; the trim, the number and the letters keep their colour, and a catcher's pad has no folds). The roll of
cloth over the belt stands 1.5 cm out at the front and the back and half of that at the sides, where the forearms
hang (`BLOUSE` 0.1): on the photos a tucked shirt hangs over the top of the belt.

The top of the shirt, its piping and the undershirt inset were level, 2 cm above the undershirt's neckband at the
throat, because only the neckband was made lower at the throat on 28 December. The line of the collar on the neck
was flat, and the two top corners of the inset showed as dark points on the skin at the sides of the neck. Now all
three stay below the top edge of the neckband (`belowNeckband`, `uniform.js`), so the undershirt is a round crew neck
that goes under the collar at the sides.

The iris of the eye picture (`public/models/eyes.webp`) was a saturated red. It is brown now.

**Shoulders, collar, trousers and eye black (third group).** A fresh checker, with 19 photos, ranked the faults that
were left. Its sizes from pixels were checked on the surface of the model before a change: the standing arms are 7 to
11 degrees out from the trunk, as on the photos, and did not change.

- **Shoulders.** A trial made the top of the sleeve head lean 3 cm to the neck and put the end of the shirt down into
  it. From the front and the back the shoulder was rounder, but from the front quarter and the side the corner of the
  shirt on the shoulder showed above the sleeve head as a pointed flap. It is out. Shirt and sleeve were two pieces
  that overlap; "One cloth over the shoulder" below replaces that.
- **Collar and neck.** The collar and the neckband are 6 to 7 mm nearer the neck at each side, and the neck base is
  0.7 cm wider at each side (`NECK_SLOPE`; 1.2 cm gave a cone of bare neck in a wide collar). The top edge of the
  neckband turns in to the neck. The collar stays below the neckband only at the front (`belowNeckband`): at the
  sides and the back the neckband is inside the collar, because a neckband above the collar showed from the side as
  a dark flap. From the top of the V to the side of the neck the piping goes round the edge of the shirt. Below the collar the skin of the base model goes out to the shoulders at the height
  of the collar's own edge, and points of the collar came out through it at the sides of the neck; that part of the
  skin is 2 cm lower now (`NECK_UNDER`, `athlete.js`).
- **Trousers.** An open leg was as wide at the hem as at the calf (53 cm round) and ended in a level edge 8 cm above
  the ground: a pipe. Now it is 46 cm round at the hem, the hem is 4 cm lower at the heel than on the laces
  (`HEM_HEEL`), and the cloth above it lies in folds 5 mm deep (`HEM_FOLD`). Trousers to the knee and a hitter's
  tapered leg did not change.
  The heel of the shoe is 12 cm high, and it stood 1 to 1.4 cm behind the cloth from 6 to 10 cm above the ground: its
  top came out through the back of the leg. The hem now goes 2 cm out to the rear, round the heel (`HEM_BEHIND`),
  as long trousers lie on a real shoe. Clips of a right fielder who runs to the wall and throws, main beside the
  change: `docs/media/motion/1115-trouser-hem-close.mp4`, `1115-trouser-hem-broadcast.mp4`.
- **Eye black.** The marks under the eyes on three of the skin pictures were 2.2 cm high with hard edges. They are
  about 1.4 cm high now, with soft edges, and the skin shows through a little.
- **Shoes** use the smooth material. With the weave of the cloth they looked knitted.
- **Side piping.** A fold on the line of the side piping was deeper than the cloth between its two nearest columns
  of points, and the piping showed in short pieces. The folds stay off that line now (`foldValley`).

**Still different:**

- The folds of the shirt and the trousers do not move.
- The cap, the catcher's pad, the lower leg in high socks and the hands are not corrected yet.
- The far body has no name, buttons, stripes or face.

The hard fold between sleeve and chest was a step, not light: the front of the sleeve head stood 2.5 cm in front of the chest beside it (shirt 9 to 10 cm in front of the middle at 16 to 18 cm from the middle line, sleeve 11 cm), and its back was 1 cm inside the back of the shoulder. The sleeve head is now 1.4 cm farther back (`HEAD_BACK`, `rig.js`), so its front is level with the chest. Two trials that changed only the light (normals of the sleeve and of the shirt at the join) gave no visible change and are out.

A trial that held the chest and the back flat into a deeper sleeve head, to hide the fold between sleeve and chest, made a lump at each side of the chest. It is out.

## One cloth over the shoulder

The sleeve was a stiff tube with a round head, and the shirt was a second piece that ended on top of it. Beside the
photos of real players this was the first thing a viewer saw: a square shoulder, a hard fold between sleeve and
chest, and a rough line where the two pieces crossed. Three rounds that moved the two pieces did not remove it. A
real shirt has one cloth from the collar to the sleeve hem, with a seam round the armhole.

- **The cloth** (`shoulder.js`, meshes `shoulder_l` and `shoulder_r`). The stiff sleeve now ends 20 cm above the
  elbow (`SLEEVE_TOP`). From there a new cloth goes up the sleeve, leaves it, and goes in one curve to the edge of
  an armhole in the shirt. On the sleeve it moves with the upper arm. At the armhole it has the shirt's own skin
  weights, light and colour, so the two are one surface there. Between, it moves partly with each.
- **The armhole** (`cutArmholes`, `uniform.js`). The shirt has a real hole: 13 columns of the pattern wide, from
  0.30 to 0.545 up the pattern (`HALF`, `LOW`, `HIGH`). Trials that left the shirt whole under the new cloth, or
  moved it inward there, always gave a rough line with pieces of shirt through the cloth: two surfaces that cross at
  a small angle cross in a ragged line. The edge of the hole is made of straight pieces, so the new cloth goes on
  6 mm past it in the shirt's colour (`LAP`); without that a thin line of light showed between them.
- **The outline of the shoulder** of a standing 1.90 m man, at 18, 20, 22, 24 and 26 cm from the middle line: before
  1.577, 1.570, 1.557, 1.541, 1.494 m; now 1.583, 1.570, 1.545, 1.523, 1.479 m. A real shoulder with cloth, from the
  ANSUR II sizes, is at about 1.565 m at 20.5 cm, 1.54 m at 23.5 cm and 1.50 m at 26 cm. Longer curve handles
  (`FROM_SLEEVE`, `ONTO_SHIRT` 0.3 and 0.35) gave a padded shoulder 1.4 cm too high; they are 0.2.
- **The base body's shirt** is not drawn now (`notDrawn`, `athlete.js`). The jersey, the sleeves and the new cloth
  are one closed surface over it, and it showed only where it came out through them: a smooth patch behind the
  armpit, a ball on the shoulder when the arm went up, and a patch on the back in a throw that hid part of the number.
- **The sleeve does not turn over** (`hang`, `rig.js`). The sleeve was turned round the arm by the direction to the
  man's right, which has no answer when the arm points to his side. In a throw, a dive or a tag the sleeve turned
  over there, and the new cloth from it to the shirt was wrung to a thin neck, like a sweet wrapper. A sleeve hangs
  from its seam and does not turn round the arm, so it now goes from one arm direction to the next by the shortest
  way, from an arm that points down, out and forward. The one direction without an answer is up and back behind his
  own neck. With the arm down the sleeve is as it was. The mitt's place at a tag was fitted again (`TAG_OFF`,
  `tags.js`: 0.1853 and 0.1745, each case with 3 mm or more to spare).
- **Moves in the fixed views.** Each round of pictures now has a pitcher's throw, an infield and an outfield throw,
  a high catch, a swing, a dive, a tag and a catcher's throw from two sides, beside main. The first pictures of this
  cloth were of a standing man only, and the wrung sleeve was not seen until a throw was drawn.
- **Kits.** A sleeve of another colour (raglan, yoke) keeps a hard colour edge at the armhole. Pinstripes go on
  over the shoulder to the armhole.
- **The test** "jersey covers both shoulders and stays tucked through a pitch" (`rig.test.js`) now counts the new
  cloth with the shirt, because the shirt has a hole at the shoulder joint.

**Still different:** with the arm straight out or up, the cloth below the armpit is one tight web without folds, and
the place where the stiff sleeve goes into the cloth shows as a small bend from behind. The far body has no sleeves
of this kind. The neck in the collar is corrected in "Neck in the collar" below.

## Neck in the collar, undershirt, cap bill, trouser stripe

From the fresh checker's list of round 13 (9 sheets of standing views and moves beside 21 reference pictures) and
from pictures of the collar in six moves beside main.

- **Neck in the collar** (`neck_00` in `athlete.js` and `retarget.js`). The neck was one bone from the collar to the
  head. When a man leaned forward and looked up, as in each throw, the whole neck turned about its base and the
  back of the neck came out through the back of the collar: a V of skin down into the shirt. In the infield throw
  of the fixed views, 21 of 28 skin points at the back of the collar band were outside the cloth, by up to 1.5 cm.
  The near body now has a second neck bone at the same place. It has the line that the neck of a standing man has
  in the frame of the top of his back (`NECK_LINE`), which is also the frame of the collar, and it turns with the
  head as the neck bone does. Below the top of the collar the skin goes with it, and from there to 6 cm higher the
  skin changes to the neck bone (`NECK_STAYS`, `NECK_BENDS`), so the neck bends above the collar. From 1.47 to
  1.51 m in the base model (`COLLAR_LOW`, `COLLAR_BAND`) the part of the skin that went with the bones of the upper
  back and the shoulders also goes to the new bone, because those bones are not in the collar's frame. Now 5 of 28
  points are outside, by 0.5 cm or less, and no skin shows. A standing man does not change above the collar by
  more than 6 mm.
  - Trials that failed: a bone that does not turn with the head (the skin between the two bones was wrung into
    ridges); all of the head piece's skin below the collar on the new bone (the neck bone is drawn 1.28 times
    longer and 1.15 times thicker than the base model's, so skin far below its joint came out through the shirt);
    the cloth that follows a shoulder starting farther out (no change: the V was not the cloth).
- **Skin under the collar** (`TUCK`, `neckSlope` in `athlete.js`). The skin of the head piece below the collar is
  always under cloth, and it came out through the shirt by up to 2 cm in a throw. It is now 40% nearer the middle
  line of the neck, from 2 cm below the top of the collar down.
- **Undershirt** (`uniform.js`). The neckband was an open ring, and the shirt has a flat top end inside the collar.
  When the throat moved away from the band in a throw, that end showed in the shirt's colour, with the ends of the
  band as dark points: a torn edge at the throat. The edge of the band now turns up and in, and the undershirt is
  closed inside it, above the shirt's top end. With the neck in its usual place this part is inside the neck.
- **Cap bill** (`head.js`). The bill was two plates of 5 mm, 8 mm thick in the picture; a real bill is about 5 mm.
  It is now 4.4 mm. Its back half was as round as its front, so it met the cap 6 cm from the middle and its ends
  showed as a step at each side from the front. The ends now go back along the cap to the temples (`BILL_BACK`,
  `BILL_END`). Measured on the 1.90 m man: bill 17.7 cm wide, 7.5 cm out from the cap, cap 11.5 cm high above the
  bill: these agree with a real cap and did not change.
- **Helmet brim.** A hitter's helmet had the cap's bill in the cap's colour, and read as a cap with a shell on it.
  The brim is part of the shell: 1 cm shorter (`billDepth` 0.064) and in the shell's colour.
- **Trouser stripe.** The stripe of long trousers stopped above the hem, on the line of the cloth before its folds,
  and its end showed in pieces. It now goes down to the hem and lies in the folds (`drapeLeg`).

**Still different:** in a throw the cloth of the shirt lies in a pile round the neck, and the throwing sleeve is a
long cone at release. The trousers are straight tubes without a break at the knee. The crown of the cap is a round
dome; a real crown has a higher, flatter front. The far body does not match the near body.


## Shoulders in a throw, a turned head, catcher's pad, shoe toe

From pictures of the throws beside 15 photos of real players in a throw (pitchers at release, infielders, catchers;
project files, reference only) and from close pictures of the neck with the head turned.

- **A turned head** (`retarget.js`, `neck_00`). The base of the neck turned with the head. It is wider than it is
  deep, so with the head turned to the side, as each batter and each pitcher in the set position has it, the base
  came out through the back and the side of the collar: a notch of bare skin 6 to 8 cm down into the shirt, and a
  hole below the collar in an infield throw. The base now has the direction of the top of the back and does not
  turn; the neck turns above the collar, as a real neck does at its top. The fault began with the closer collar of
  the earlier rounds, not with the second neck bone. The ridges of the earlier trial without the turn do not show
  with the present weights (pictures of a batter and a pitcher from eight sides).
  - Trials that did not help and were taken out: more tuck under the collar, a higher start of the tuck, all the
    skin from 3 cm below the collar on the second neck bone.
- **Shoulders in a throw** (`chestTop` in `spine.js`, used by `rig.js` and `retarget.js`). In the poses of a throw
  the line of the shoulders is not square to the back: 22 degrees in the outfield throw of the fixed views, with
  the throwing shoulder 8 cm above the base of the neck. The chest and the collar had none of that tilt, so the
  cloth went up 10 cm from the collar to the high shoulder, in a lump beside the neck. A real man has most of that
  tilt in his ribs, which lean to the side below the neck, and the rest in the shoulder, which goes up on the
  ribs. The top piece of the shirt (chest, collar, number) and the base of the neck now lean to the side by 0.65
  of the tilt, 0.3 radians at the most, and not at all below 0.04 radians, so a man who stands does not change.
  The lump is 4.5 cm.
- **Catcher's pad** (`cutArmholes` in `uniform.js`). The pad and its straps are in the same piece as the shirt.
  The cut for the armholes also took the faces of the pad's shoulder caps that are over the hole, and the caps had
  holes with teeth. Points that stand out from the cloth by more than 4% of its radius are not cut.
- **Shoe toe** (`cleat.js`). The top of the toe went down to the sole in a thin wedge. It is now a round, full toe
  box. The underside did not change.

**Still different:** the catcher's pad stands off his upper chest and its straps go under the shirt in front. In
the poses of most moves the two shoulders are as high as the base of the neck, 7 cm higher than in a man who
stands, so the shoulders look square. The crown of the cap is a round dome. The far body does not match the near
body.

## Shoulders in play, batter's helmet, trousers, the name on the back, the shirt over the belt

From a fresh checker's list (11 sheets of our model beside 24 photos of real players, project files, reference
only), each item then looked at and measured on the model.

- **Shoulders in play** (`shoulderSettle`, `settleArm` in `arms.js`; `rig.js`). A pose has its two shoulder joints
  level with the base of the neck: measured on 12 moments of a game, the middle of the shoulders was 0 cm below the
  neck joint (batter, runner, fielder, catcher, thrower), and 3.5 cm for a pitcher in the set position. Only a man
  who stands at ease had them where a man's shoulders are, 6.9 cm lower (12.6% of the trunk; ANSUR II has the
  acromion 8 cm below the cervicale). So each man in a play had his shoulders up at his jaw and no neck: a batter in
  his stance and a runner from the front were the plainest. The drawn shoulder now goes down the trunk to that
  level when the upper arm is low, and less and less as the arm comes up (none from 120 degrees), because a
  raised arm takes its shoulder up. The tilt between the two shoulders stays. Nothing in the pose changes: the hand,
  the wrist and the palm stay exactly where the arm solver put them, so each catch, tag, grip and release is as it
  was. Only the elbow moves.
  - *Trials that failed.* (1) The same move inside `shoulderCap`: the arm solver turns the whole arm about the
    hand, so each mitt and glove turned 6 degrees and moved 2 to 3 cm, and tests of catches, exchanges and dives
    failed. (2) The shoulder straight down after the solve: a hand above the shoulder got a straighter arm (35
    degrees of bend became 18 at a release) and a hand below it a more bent one; 1 cm from shoulder to wrist is 16
    degrees on a straight arm. Now the shoulder goes round the wrist at the distance it had. An arm bent more than
    50 degrees can bend up to 29 degrees more. (3) A man who bends low for an underhand toss had his forearm 1 cm
    from his thigh: the elbow does not go nearer to a leg than it was, or than 19 cm between the two bones.
  - *Limits.* A man who slides or dives keeps the shoulders of his pose (no move when the trunk is less than 27
    degrees from level, all of it from 49 degrees): the tags on a head-first slider are fitted to his sleeve. When a
    pose has its shoulders above the neck, the move is the at-ease amount and not more, so a reach above the head
    is as it was. The amount for an arm is recorded with its drawn elbow, so a pose that is drawn two times gives
    the same shoulders.
- **Batter's helmet** (`headgear` in `head.js`). It had two ear flaps, a cap's button on top and a cap's rows of
  stitches on the brim, and each ear hole was a round knob. It has one flap now, on the side of the front shoulder,
  which is toward the pitcher (a batter is built with that side on +X and the rig is turned over for the other
  hand). On the other side the edge goes above the ear and down behind it to the nape. The ear hole is flat and
  only on the flap. A catcher's helmet keeps its shape.
- **Pale patches on the trousers** (`athlete.js`). The base body's legs (`Leggings`) are drawn in the colour of the
  trousers with a smooth surface. They came out through the trousers in the fold of the hip when a man lifted his
  knee or went down (pitcher, catcher, dive). The trousers, socks and shoes are a closed surface, so those legs are
  not drawn, as the base body's shirt is not.
- **The name on the back** (`jerseyBack` in `uniform.js`). A long name was 30 cm wide and its first and last letters
  went into the armholes, where the cloth of the shoulder begins. It is 21 cm at the most, between the armholes.
- **A slit beside the name** (`shoulder.js`). The last edge of the cloth over the shoulder lay 1.5 mm above the
  shirt. From behind and to the side the eye went under it and through the armhole, and a thin line of the field
  showed. The edge now goes down into the shirt.
- **The shirt over the belt** (`shirtRows` in `uniform.js`). The cloth came out over the top of the belt in 5 mm of
  height, and that slope went through the wall of the belt in a line of teeth, seen from below when a man leans away
  in a throw. It comes out in 1.5 mm now, as a ledge. At the sides the cloth was inside the top of the belt: it is 5
  mm wider there.

**Checked and not changed:** the checker's "glove arm through the body" in the outfield throw is the glove tucked at
the hip. The side profile of a man who stands: seat 2 cm behind the belt, chest 26.8 cm deep, waist 27.8 cm.

**Still different:** the catcher's pad stands off his upper chest and its back harness is thick; the collar opening
is wide with a large piece of undershirt; the helmet has a ledge above its brim; trousers in moves have no knee; the
far body does not match the near body. A second fresh checker (12 sheets, 36 photos) put first the cloth of the
shoulder and armpit with a raised arm (a crumpled patch, a ridge from the collar to the shoulder), then the catcher's
gear, the heavy build's flat chest and wide collar opening, and bent legs without a knee. A trial of back pockets as
a slit with two welts did not show from behind and was taken out.

## A batter's shoulders, the sides of the shirt, the dome of the helmet

Three faults that a first look at the men in play showed, each measured on the model before a change.

- **Shoulders like pads** (`shoulderSettle` in `arms.js`, `panels` in `rig.js`). The joint of the drawn arm is 10 to
  12 cm below the top of the shirt's shoulder (a man's own joint is 5 cm below the point of his shoulder). With the
  arm down this does not show. With the upper arm up to level, as a batter in his stance and a runner have it, the
  sleeve came out 3 to 5 cm below the top of the shoulder, and a hump of cloth stood above the arm. The shoulder of
  the shirt also went up with the arm, to the jaw. Now the shoulder of the shirt stays at the at-ease level while the
  arm comes up to level, and the arm's joint goes up under the cloth, so the top of the arm comes to the top of the
  shoulder. Only an arm above level takes the shirt's shoulder up with it, as a throw or a high catch does.
  - *Trials that did nothing or made it worse:* a longer straight part of the cloth from the sleeve (a larger
    hump), more of the cloth's weight on the trunk (a dent in the shoulder), the arm's joint down for longer (the
    hump stays, because the cloth above the joint is rigid with it).
- **Ragged sides of the shirt** (`foldValley`, `jerseyFolds` in `uniform.js`). A fold was a valley 1.5 cm deep in 5
  cm of height. Seen from its end at the side of the man it was a tooth in his outline, and the side piping was a
  zigzag. A fold is half as deep now (`FOLD` 0.045) with more shade (`FOLD_SHADE` 0.38), and a quarter of that at
  the side seam (`FLANK_SMOOTH`). The folds of a twisted trunk are longer and softer (11 cm, 0.7 of the depth).
- **Dome of the batter's helmet** (`head.js`). By measurement the helmet was not large: its top is 2.8 cm above
  the skull and it is 20 cm wide. But its sides were straight up to 12 cm and its top flat, as a bucket. The dome is
  round now. The catcher's shell is as it was, for its ribs.

## The cloth of the shoulder in a throw

In a throw at its release, the line between the shirt and the cloth of the shoulder was torn, with small flaps. The
cloth next to the armhole had a share of the sleeve's motion (4% in its last row). An arm that goes up by 120 degrees
pulled that row across the edge of the armhole and through the shirt, and two surfaces that cross at a small angle
give a ragged line. The last quarter of the cloth now moves with the shirt only (`WITH_SHIRT` in `shoulder.js`). A
share of 0.6 put a dent in a batter's shoulder; 0.87 left the flaps.

**Still different:** a lobe of cloth in front of the armpit of a raised arm.

## The catcher's chest protector

Compared with photos of catchers from the front, the side and behind (reference only), three parts were wrong
(`catcher-gear.js`). The harness on the back was round tubes 3 to 4 cm thick on fixed points: they went across the
number and stood 2 to 3 cm off the back, round the catcher as a hoop. It is now flat webbing 2 cm wide that lies on
the shirt (`onShirt` puts each point of it 7 mm outside the shirt's own pattern): a strap over each shoulder, outside
the digits, down to one band round the back below the number. The pad's
top rows were vertical and stood 3 to 4 cm off the upper chest, since the shirt goes back to the collar there; they
now have the shirt's slope. For a club without a gear colour the top band of the pad had the shirt's colour, so the
pad seemed to end a hand below the collar; it has the pad's colour now, and the piping stays in the trim colour. The
shoulder caps are smaller.

**Still different:** a real pad has a tongue below the belt and separate flaps at the shoulders; the straps do not
move on the cloth when the catcher throws.

## Knees and the seat of the trousers

A fresh checker (round 18) put the trouser legs first: a bent leg was a hose with no knee, with a wavy outline.
The cloth turned from the thigh to the shin over 14 cm above and below the kneecap; it is 5 cm now (`KNEE_BEND` in
`uniform.js`), so a bent leg has a knee. The folds round the knee were all round the leg and 6 mm deep, which made
the outline of a bent leg wavy; they are behind the knee only and 3.5 mm deep, and the kneecap stands 7 mm out in
front (`KNEECAP`). Below the seat the cloth hangs 1.4 cm behind the thigh (`SEAT_SLACK`): it went in under the
buttock as tights do.

**Tried, no gain:** more of the belt's hold on the middle of the seat, to join its two halves when a man bends. The
notch seen from behind a man in a squat is where the two legs part, not a gap in the cloth.

**Still different:** real cloth is pulled tight across a bent knee and breaks in long folds from the crotch; no back
pockets; a man who dives or squats has a very round seat.

## The armhole of the shirt, the height of the back number

A fresh checker (round 18) still saw a padded upper body on the batter and the runner: a level shoulder line that
ends in a round cap, and a sleeve head with a ridge where it goes into the shirt. In debug colours the rigid sleeve
is only a cuff above the elbow, and the mass is the cloth from it to the armhole on the shirt (`shoulder.js`). That
armhole was 25 cm from front to back (the whole side of the trunk) and went down to 1.31 m on a man of 1.90 m. The
armhole seam of a real shirt is about 12 cm wide, and its lowest point is 4 to 6 cm below the armpit (armpit height
is 0.755 of stature in ANSUR II: 1.43 m), so the cloth was a wide cone, as the shoulder of a jacket. The armhole is
now 17 cm wide (`HALF` 4.5 columns) and its lowest point is 5 cm higher (`LOW` 0.35). A second trial (4 columns,
0.37) gave no more and a harder crease at the armpit.

The digits of the back number were 25 cm high on a man of 1.90 m and ended near the belt. Real numbers are 8 inches
(20.3 cm). `DIGIT_HIGH` 0.036 gives 21 cm with the outline.

**Still different:** the cloth does not lie on the top of the arm and hang below it; it is a tube round the arm.

## The front of the shirt of a man who bends

A fresh checker (round 19: 13 sheets against 36 photos) put the heavy man in a throw first: a barrel chest with two
chest muscles through the shirt, as a bodybuilder. His size was not the cause. Against tall men of 108 to 125 kg in
ANSUR II, with tall men of 86 to 102 kg as 1, our heaviest man has a chest girth of 1.12 (real 1.11), a waist girth
of 1.17 (real 1.15) and a seat girth of 1.13 (real 1.09). Only the line of his shoulders is too wide (1.09 against
1.03), which is 1.6 cm over the sleeves.

The cause was in the skin weights of the shirt, on each man who bends forward. Then the front of the shirt is 10 cm
shorter from the chest to the belt. The cloth went from the bone of the ribs to the bone of the chest in 11 cm of
its pattern, with a slow start and a slow end, so half of the 10 cm was in 5 cm of cloth below the chest: the cloth
was in a pile there, a hard shelf across the shirt, and the chest above it stood out. On the front (`front`, not on
a catcher's pad) each bone now lets go of the cloth at an even rate from its own height to the height of the next
(`FRONT`), and the front gets shorter by the same share at each height.

The bones also hold each point by the height that it has on the man, not by its height in the pattern (`stood`). A
shoulder panel of a man who stands is 7.7 cm below its place in the pattern (`STANDS`), and the cloth at the side of
the chest is lower by its share of that (`panelReach`), so the side of the chest went with the top of the chest
where the middle at the same height went with the ribs. A panel holds no more of a point than the chest bone does;
the rest of its share is in the shape of the cloth (`shapeJersey`, `shaped`), so a man who stands is as he was.

Not the cause, each tested: the valleys of the folds, the fold shapes of a turn, the flat chest, and the moves of
the shoulder panels (with the panels held at their standing place the shelf stayed).

**Still different:** a crease from the armpit to the buttons of a throwing arm, and the back of a heavy man who
bends is not smooth.

## One cloth between the legs

Each leg of the trousers is its own skinned piece, and above where the legs part the two lie on one another. When
the thighs went apart or one went forward (a shortstop's ready crouch, a pitcher's stride, a catcher's squat), each
leg took its half of the seat with it: from behind the seat was two lobes with a split between them, as tights
(owner, December 28: no split between the buttocks; checker round 19, fault 3). Real trousers are one piece of
cloth there.

`seat.js` adds that piece. Its edge on each leg starts on the inner side at the top of the seat, where the legs
touch, goes out to 30 degrees from the rearmost line of the leg, and comes back to the inner side at the crotch
(`TOP`, `OUT`, `CROTCH`). So it has no width at its two ends, a man who stands shows no piece at all, and below the
crotch there is nothing between the thighs, as on real trousers. Each point of it is held by the left leg's thigh
and belt bones at one edge and by the right leg's at the other, in even steps across, so it is always a straight
sheet from leg to leg. Its light at each edge is the leg's own (`outOf`). The far body and the umpires do not
have it.

**Tried, worse (do not repeat):**

- A filler shape at the middle of each leg: a lump below the crotch of a man who stands.
- The piece along the inner edge of each leg, up the front too: a flat band from thigh to thigh in a crouch seen
  from the front, and the split behind stayed (the edge was down in the valley, 45 degrees behind the inner side).
- The same piece from near the rearmost line with a top edge and a light of its own: a panel with hard edges on
  the seat of a man who stands.
- A part below the seat, from the lowest line of the back part forward to the crotch: a fresh checker (round 20)
  saw it first of all faults, as a flat brown sheet between the legs of a man who stands, strides or crouches
  (it faces down and takes the colour of the ground), and the seat in a crouch had a straight lower edge.

**Still different:** no centre seam and no back pockets; a catcher's seat is wide and very round.

## The seat of a man in a crouch

With the piece above, a man in a deep crouch (a shortstop ready, a catcher) still had a notch in the lower outline of
his seat, seen from behind: below the crotch nothing joined the two thighs, so the seat ended in two lobes with the
ground between them. On photos of real catchers from behind (Flickr, in the reference set) the seat is one mass with
a soft lower outline and at most a shallow dip at the middle. Two fresh checks compared the old and the new seat
with those photos: the new one is nearer in each view from behind, and the notch showed at game distance.

`seat.js` has a second part for this. It starts 3 cm above the crotch on the rear inner side of each thigh (30
degrees from the rearmost line), where the first part still lies across the valley, and goes 5.5 cm down the thighs
below the crotch (`LAP`, `UNDER`, `DROP`). Its lower edge is an arch as the web between two fingers: in the middle
it is nearer the crotch, and it comes down steeply to each thigh (`ARCH`). Its light at each edge is the leg's own.

- It has its place only in a crouch: the thighs apart to the sides and both bent forward (`crouch()`: `NEAR`,
  `WIDE`, `BENT`). At other times it is drawn up into its own first row, a line inside the first part, so a man
  who stands, strides, runs or swings shows nothing of it: pictures of those poses from behind are the same as
  before, pixel for pixel. Each side is made small about the place where its own bones put that row's end, after
  the bones have moved it. Measured in the studio: shortstop ready and catcher open it fully; the pitcher's stride
  opens it by a sixth at most; the other infielders, the batter and a standing man not at all.
- It has only its outer face. From the front a man in a crouch shows the ground between his thighs, as before.
  Pictures from the front are the same as before, pixel for pixel.

**Tried, worse (do not repeat):**

- The part with both faces: from the front a dark flat sheet hung between the thighs (first fresh check).
- A piece from the crotch point to the part's first row: a flat tab under the crotch from the front and when
  standing.
- The edge 45 degrees from the rearmost line and the lower edge straight, or hanging in the middle: a flat sheet
  below the seat with the two lobes still in front of it.
- The part open in each wide stance: in the pitcher's stride it was a sheet between the legs.
- The first part's edge kept out to the crotch and below as one piece: a dark bow-tie mark in the middle of the seat.
- The shut part drawn into the crotch point: while a man came up out of a crouch, the ground showed between the
  part and the thighs.
- Only the part's depth made small: a pouch between the legs in the pitcher's stride, and strips on a standing man.
- The part made small about its first row before the bones moved it: thigh and belt hold its points in different
  shares, so a small flat sheet stayed below the crotch of a standing man and in the pitcher's stride.

**Still different:** from a camera below the hips the part is one flat cloth between the thighs; no game view is
that low.

## The shirt over the belt

Three fresh checkers in a row (rounds 16, 18 and 20) named the same thing: the shirt met the belt in a hard level
line, as a tight vest, where a real tucked shirt swells over the belt at the front and the back and hides its top
edge. The roll of cloth above the belt is now twice as full (`BLOUSE` 0.2 in `uniform.js`, 3 cm at the front and
the back, less at the sides where the forearms hang), its fullest line is 1 cm higher (9 cm above the hem, so the
swell is above the belt and not on it), and the ledge where the cloth comes out is 2 mm lower (`shirtRows`). With
the ledge 8 mm lower the cloth hid half of the buckle. At the front the roll is 0.6 as full: it stays with the belt
when a man bends forward, and a full one hung in front of his thighs as a lip (checker round 21).

## Sleeve length

Two fresh checkers in a row (rounds 22 and 24) named the sleeves first: the hem was at the elbow, so the short
sleeve looked like a three-quarter sleeve, at game distance too. Measured on the standing model, the hem was 86%
of the way from the top of the shoulder to the elbow. On nine photos of real players (the owner's pictures and
Flickr and Commons photos of the reference set) the hem is 60% to 85% of the way down, and most are near 70% to
75%. The owner's own side photo has a long sleeve, almost to the elbow.

- The hem is now 10 cm above the elbow, 78% of the way down (`HEM` in `shoulder.js`; it was 6 cm above the
  elbow): in the range of the photos, and still a long, loose sleeve. The sleeve is as wide as before (44 cm
  round at the hem), and the rows above 13 cm are not changed.
- The two stripes above the hem, the shade inside the sleeve and the start of the pinstripes go up with the hem
  (`armModel` in `rig.js`).
- The far body is not changed: its sleeve already ends at 77% of the upper arm (`SLEEVE_END` in `distance.js`).
- The mitt's place at a dive tag was fitted again to the shorter sleeve (`TAG_OFF`, `TAG_OFF_SLEEVE`,
  `TAG_OFF_STATURE` in `tags.js`). For each of the 294 cases of `rig.test.js` the offset at which the mitt
  touches at the recorded time, and the offset at which it touches 1 ms early, were found by halving; the
  constants are those with the most room in all cases (7 mm to spare on each side; the old ones had 2 mm).

## Folds at the waist of a man who leans

The folds of the shirt are 6 cm from top to top, and the rows of the shirt's pattern at the waist were 1 to 2 cm
apart. On the short side of a man who leans, as a pitcher at release, the folds were a line of teeth in his
outline, and the side piping went in a zigzag. The rows between 9 cm and 27 cm above the hem are now 6 mm apart
(`WAIST_FOLDS`, `fineTop` in `uniform.js`), so a fold is a round wave. The change shows from 2 m or nearer. A
standing man does not change.

## The catcher's pad in a squat

A fresh checker (round 20) saw the chest protector as a dark mass whose rows did not show. With each row of foam
marked in its own colour, the cause was plain: when the catcher squats, the front of his trunk is 10 cm shorter,
and the two rows at mid-chest were pressed to lines while the other four kept their height. The catcher's front
had been left out of the even change from bone to bone ("The front of the shirt of a man who bends"). It is in
now, so each row gives the same share and all six show.

**Tried, worse:** a plate in the club's colour on each row. Before this correction only three of them showed, as
a ladder on the belly.

**Still different:** the pad is one dark colour with thin trim at its sides; real pads have panels with edges in
a second colour, and flat shoulder caps.

## The catcher's chest protector and harness against photos

A fresh checker (round 21) put our catcher beside twelve photos of real catchers, front and back (reference set,
not in the repository). Three more fresh checks followed, one after each change.

- **The harness was an "H".** Two upright straps stood beside the digits, a frame round the number. On real
  harnesses the two shoulder straps come together between the shoulder blades and one strap goes down to the band
  round the ribs, across the number: a "Y". Ours joins at the middle of the number (`JOIN`) on the near and the far
  body, and the near body has a flat pad there.
- **The webbing was 2 cm wide,** a thin line at a game camera. It is 3.7 cm: seven cords so near to each other that
  the strap is flat. Four cords further apart showed as a bundle of cords. The band round the back is 3 cm.
- **The straps go over the shoulder beside the neck** (`NECK_SIDE`), not at the shoulder point. At the shoulder
  point the cloth turns so quickly that the cords came apart into loose tips.
- **The pad was a slab 5 cm deep whose rows stood 6 to 7 cm off the chest.** The near pad lies on the shirt, 2.4 cm
  deep (`THICK`) with rows of foam 1.2 cm more (`FOAM`). Its top is 5 cm higher, at the base of the throat, and its
  lower end is 1 cm higher.
- **The dark pad had no edge on the dark undershirt.** One binding in the trim colour goes up each side and across
  the top, round the throat.
- **The wire of the mask was 11 mm thick, with four bars across.** A real cage has wire of 6 to 7 mm and two bars
  above the eyes (flickr-catcher-026, -080 in the reference set). The near wire is 8 mm, and one more bar is above
  the eyes. The far mask keeps its thick wire, which is all that shows at that size.

Slow-motion clips of one pitch and the throw back, main beside this change, are in `docs/media/motion/`
(`1106-catcher-broadcast.mp4`, `1106-catcher-front-side.mp4`, `1106-catcher-back-side.mp4`).

**Tried, worse:** a flat plate for the shoulder cap on top of the shoulder. Its edge in the folds of the cloth was
ragged. The cap is a round pod again, a little higher and smaller. A part that is half in the cloth has a clean
edge only if it is thick enough to cross the cloth in one line.

**Still different:** the pad is one dark colour without panels in a second colour; the caps are pods in front of
the shoulder, where real caps lie on top of it; the far body keeps its old pad and caps.

## The far body

A man who is less than about a ninth of the picture's height is drawn as the far body: one simple shape with a colour
for each part (`distance.js`). At the largest size it has in a game (124 pixels high on a 1080 screen) it was plainly
another man than the near body: the edges of the shirt, the sleeves, the collar and the trousers were the edges of
its few triangles, so they were torn; it had no belt, no number and no hair; long trousers were tight on the calf and
stopped above a dark ankle; and the feet were bare, with toes.

| What | Near body | Far body before | Far body now |
| --- | --- | --- | --- |
| Edges of shirt, sleeves, collar, knee trousers | straight | torn (edges of triangles) | straight lines in the rest pose: each point has the colour of the other side and its distance to the line (`other`, `cut`) |
| Belt | 4.3 cm, dark | none | a band of the same height (`belt`, `band`) |
| Number on the back | 19 cm high | none | drawn from seven bars for each digit, same place and height (`numeral`); the right way round on a mirrored man |
| Hair | from the cap to the nape | bare head | the colour of the hair on the back of the head |
| Long trousers | straight to the shoe | tight calf, dark ankle | straight to the shoe (`longTrousers`) |
| Feet | shoes | bare feet with toes | one round cap over the toes (`shoes`) |
| Thighs and seat | an athlete's, with cloth: 67 and 111 cm round | the model's slim body: 55 and 90 cm | 66 and 106 cm (`fullSeat`; see "The build of an athlete") |

Still different: the far body has no name, no buttons, no stripes on sleeves and trousers and no face. The lines of
its kit are where the near body has them on the standing man (`BELT_TOP`, `SLEEVE_END`, `KNEE_HEM`, `NUMBER_TOP`).
When the near body's sleeve, belt or number moves, move these too.

## Before the pitch

Every fielder used to stand still in the same half crouch until just before the pitch arrived. `prep-step.js` gives
each man a way to wait, a bend, a step and a hop.

| Source | What it gives | In the viewer |
| --- | --- | --- |
| [Perry Hill, infield coach, "The 6 F's of Infielding"](https://www.youtube.com/watch?v=pkRofgRjcP0) (read from the transcript) | Stand as you like. At the pitcher's first move bend the back and take the glove off the body. As his arm goes forward, a step of half a shoe with the right foot, then the feet separate. Down on the balls of the feet with the ball in the hitting zone. A base 2 to 3 inches wider than the shoulders on each side | The order and the clock (`BENDS`, `STEP_S`, `SPLIT_S`, `LANDS_S`). The step is 12 to 31 cm, **by eye** |
| [MLB.com on the Phillies' infielders, 2021](https://www.mlb.com/news/phillies-infielders-work-on-setup-drills) | They move with the pitcher: a shuffle, a quick hop or a bend, ready just before the ball gets to the plate | Everything ends by contact |
| [GRB Academy](https://grbacademy.com/2020/01/29/the-importance-of-pre-pitch-movement/) and [Diamond Defense Academy](https://www.diamonddefenseacademy.com/pre-pitch-routine) | One step with each foot and a small hop, 1 to 2 inches high; middle infielders split, corner infielders hop | The hop lifts the shoes 2 to 5 cm |
| The owner's reference films of two shortstops, not in the repository | One stays tall, with his bare hand at the belt and the glove swinging out as he lands. The other sits down with his thighs level and comes up into the step | `staysTall`, `sitsDown`, `hipBend`, `stanceHalf`, all **by eye** |

Which man has which habit comes from his player number. No source gives how many men do each. Outfielders do the same
with a smaller step and hop, which is **an estimate**.

**Still different:** the real shortstop has his weight a little more over one leg as he steps, and both films show a rounder back.

## A fielder who takes the ball to a base himself

| Source | What it gives | In the viewer |
| --- | --- | --- |
| [Alonso, 2024-06-05](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-06/05/8954961d-90a62560-a8d71d1c-csvm-diamondx64-asset_1280x720_59_4000K.mp4) and [Santana, 2024-06-13](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-06/13/fde4b232-33618888-7b8a80d4-csvm-diamondx64-asset_1280x720_59_4000K.mp4) | He runs with his hips over his steps, bent a little forward, with the glove in front of his ribs and the other arm swinging. He looks down at the base, steps on it with one foot and runs on for some steps | `runsWithIt`, `findsBag` in `defense.js`; `stepsOn`, `OVER_BAG` in `ease-down.js` |
| The owner's reference film of a pitcher who covers first, not in the repository | He takes the toss at his chest, holds it there in both hands, bent forward, with his eyes down on the base. He steps on it with his right foot and walks on for some steps before he lets go of the ball with his bare hand | `tossOnTheWay` in `defense.js`; `past`, `ROUND` in `ease-down.js`; `WALKS_ON` in `defense.js` |
| The owner's reference films of a double play and of a pitcher's throw to first, not in the repository | The first baseman is upright about 0.7 s after the catch and takes a step into the infield about a second after that. The pitcher walks on with loose arms as soon as he has thrown. Nobody stands bent and still, as ours did after a play (`at-ease.js`). |

How far he leans, how far he looks down and how he slows down after the base are **by eye**. That a pitcher comes
round to the infield as he slows down is **an estimate**. In the game he can reach the base with either foot.

**Still different:** Santana gets to the base in a full running stride. The recording slows our man down before the
base, so his steps are short and his hips are low there.

## The bat after a walk

Until December 27 a hitter with his base let the bat fall beside the plate. Real hitters toss it to where the bat boy
picks it up. Read frame by frame from 15 MLB walks of 2026. The time is when the bat leaves the hand in the clip.

| Source | Released | What it shows |
| --- | --- | --- |
| [Mitchell](https://mlb-cuts-diamond.mlb.com/FORGE/2026/2026-06/28/b2f88712-92f5613b-94d29696-csvm-diamondgcp-asset_1280x720_59_4000K.mp4), left-handed, dugout ahead of him | 5.12 s | The bat hangs from his front hand, almost straight down. A short swing forward, and the hand floats up beside his face. The other hand stays folded at his chest. |
| [Alonso](https://bdata-producedclips.mlb.com/2ceab86e-95ff-4165-a8f7-e68cd7e38685.mp4), right-handed, dugout behind him | 4.40 s | Both hands bring the bat down in front of his belt. The front hand tosses it from beside his thigh and stays low. |
| [Caissie](https://mlb-cuts-diamond.mlb.com/FORGE/2026/2026-06/20/8c834291-de74e72c-6ee7e38f-csvm-diamondgcp-asset_1280x720_59_4000K.mp4), left-handed, dugout across the plate | 1.80 s | Across his body and quick, on his first step. |
| [Gelof](https://mlb-cuts-diamond.mlb.com/FORGE/2026/2026-06/06/27841b4d-e246c84d-437dedce-csvm-diamondgcp-asset_1280x720_59_4000K.mp4), [Contreras](https://mlb-cuts-diamond.mlb.com/FORGE/2026/2026-04/08/76074be4-51b8d458-937c5f51-csvm-diamondgcp-asset_1280x720_59_4000K.mp4), [Rafaela](https://mlb-cuts-diamond.mlb.com/FORGE/2026/2026-07/01/46b576ee-ab1f8da0-97252f6f-csvm-diamondgcp-asset_1280x720_59_4000K.mp4), [Lewis](https://mlb-cuts-diamond.mlb.com/FORGE/2026/2026-04/03/2c1f838e-a00c4183-cabb6c55-csvm-diamondgcp-asset-4000K.mp4) | about 2.5 s, 2.2 s, 3.6 s, 6.15 s | The same underhand toss with one hand. |
| [Altuve](https://mlb-cuts-diamond.mlb.com/FORGE/2026/2026-06/30/af9903e7-f9f73743-b88d5198-csvm-diamondgcp-asset_1280x720_59_4000K.mp4), [Stewart](https://bdata-producedclips.mlb.com/4a9ec180-8e2f-4147-91f3-718aa95c762c.mp4), [Machado](https://mlb-cuts-diamond.mlb.com/FORGE/2026/2026-04/22/c832eb08-7b309330-eb6a46bf-csvm-diamondgcp-asset-4000K.mp4), [Bauers](https://bdata-producedclips.mlb.com/0607d22b-2de6-4fc4-80df-98d2cb2f6a72.mp4), [Carpenter](https://mlb-cuts-diamond.mlb.com/FORGE/2026/2026-04/22/f0e20d89-eae37955-f0492eb0-csvm-diamondgcp-asset-4000K.mp4), [Bleday](https://mlb-cuts-diamond.mlb.com/FORGE/2026/2026-06/15/4448fff7-bce8febd-64436113-csvm-diamondgcp-asset_1280x720_59_4000K.mp4), [Shaw](https://mlb-cuts-diamond.mlb.com/FORGE/2026/2026-06/15/0851af72-f23dc516-3c378bae-csvm-diamondgcp-asset_1280x720_59_4000K.mp4), [Olson](https://bdata-producedclips.mlb.com/2c566f5b-f5b7-4a97-a31d-cce95ec9845b.mp4) | not timed | The same toss, toward their own dugout. |

What they have in common, and where it is in `bat-toss.js`:

- The bottom hand tosses it, low, toward his own dugout. He looks that way.
- The hand opens at about the height of his belt, with the arm on its way up (`LINE.leaves`).
- The bat turns end over end at about 4 radians a second and lands 3 to 4.5 m away. Ours turns at 2 to 3.6 (`TURNS_AT`)
  and lands 3.3 to 4.8 m away. These values are read **by eye** from one camera.
- The hand stops low or beside his face (`LINE.low`, `LINE.high`). How many men do each is **an estimate**.

One who runs on a foul after a held-up swing only lets the bat fall.

**Still different:** some hitters carry the bat far up the line before they toss it. Most real hitters walk a few steps
first; ours jogs at once, because the track of the game does so.

## "I got it": the first baseman takes the ball to the bag himself

He used to lift his free hand over his shoulder. Nathan (2026-12-27): he should hold the arm out more level, palm to the
pitcher, "stay there, I got it". `wave-off.js` draws it.

Films of four first basemen (MLB.com game highlights, not in the repository): Ildemaro Vargas in "Gerardo Carrillo escapes a
bases-loaded jam in the 8th", Ryan Vilade in "Bryan Baker secures Rays' 4-3 victory", Jared Young in "Daniel Duarte closes out
the Mets' 6-5 win", and Eric Wagaman in "Calvin Faucher seals the shutout win". Many other first basemen give no signal.

| In the films | In the viewer |
| --- | --- |
| The arm is out 0.25 to 0.5 s after he has the ball, and down 0.9 to 1.6 s after it | Out 0.42 s after the call, down by 1.35 s after it (`RISE`, `DOWN`) |
| The hand is between the shoulder and the chest, the arm nearly straight | At shoulder height or up to 8 cm lower, elbow 140 to 165 degrees (`signalOf`) |
| The hand is open and loose, and each man does it differently | Fingers tipped 14 to 28 degrees to the pitcher; the player number gives the man's own signal. The amounts are **by eye** |
| The ball stays in the glove, at the belt or lower | The glove comes up to the belt, elbow down (`ballToBelt`) |

A left-handed thrower has his glove on the pitcher's side. He takes the arm in as he turns his back to run, which is **an
estimate**: all four men on film throw right-handed.

**Still different:** the real hand often hangs with the fingers down. Ours stays up with the palm to the pitcher, as Nathan
asked. Real men also lean more into the run, and their glove swings lower with the stride.

## The bunt (#899, December 27)

Twelve big-league bunts on video (June 2026: Cox twice, Díaz, Taylor, Carrigg, Robinson, Freeman, Dubón, Duran, Mack,
Nuñez, Collins), seen beside ours from the same camera angle and moment. All angles, distances and times are **by eye**.
How the bat moves comes from the game (`docs/agent-models.md` §3.9); `bunt.js` draws the man round it.

| What the films show | In the viewer |
| --- | --- |
| He turns on both feet to face the pitcher, with the toes of the back foot opened and that heel up. The belt turns less than the chest. | `PIVOTS`, `SQUARE` |
| He sits: a half squat, seat down and back, chest over the plate, eyes just over the bat. Some left-handed hitters stay taller. | `SITS`, `SQUARE` |
| Both hands are in front of the chest with bent elbows. The top hand slides up near the label. The barrel is 20 to 35 degrees above the hands as he waits, and nearly level at the ball. | `HIGH_GRIP`, `HANDS`, `BUNT_ARMS` |
| He pushes with the arms in the last tenth of a second. He does not swing. | `pushedOut` |
| The bat comes back in front of the chest with both hands on it for about 0.3 s. He drops it 0.4 to 0.6 s after the ball, already running. | `bat-drop.js` |
| He leaves low and leans toward first, 0.1 to 0.2 s after the ball. | `LOW_START`, `LEANS_OUT` |
| He pulls the bat back from a ball and goes back to his stance. | `pulled`, `home` |

What fresh checkers still named, after four rounds: the first step is a little upright, a right-handed hitter has his feet
close together 0.3 to 0.5 s after the ball, and a left-handed hitter keeps his trunk more upright and his arms closer than
in the films. The real hitters differ from each other as much as that.

`bunt.test.js` checks 14 bunts of the game (`fixtures/bunts-d3b920c7.json.br`): the hands stay on the bat, he faces the
pitcher and sits, and nothing jumps.

## After the last out, up from a backhand, out to the runner at home (December 28)

Seen beside ours from the same camera angle and moment. All angles, distances and times are **by eye**. The first two
films are the owner's reference films and are not in the repository.

| What the films show | In the viewer |
| --- | --- |
| Votto after a stretch: he pushes back from the front foot and is upright in about 0.7 s, with his feet still well apart. Then he brings them together and walks off, with loose arms. | `COMES_UP_S` and `anchor` in `footwork.js`; the fielders of a live game go in at the last out (`main.js`) |
| A third baseman takes a backhand on the run: he stays folded over his legs for about three steps with his face to the glove, and comes up only as he sets the foot to throw. | `stopping` in `fielding-body.js`, `facesHand` in `defense.js` |
| Rafaela's throw home (above): the catcher stays low all the way from the ball to the runner, with long arms, his face to the glove and the glove near the dirt. | `far`, `PACE`, `ARM` in `low-tag.js` |

What fresh checkers still named, after two rounds: Votto swings his free arm wide and brings his hands together at his
chest, ours lets both arms hang; the real third baseman reaches farther out and his free arm goes higher behind him; the
real catcher is on his knee before the ball comes, ours often has to take the throw first and then go to the runner.

## Up from a long stretch (December 28)

Votto on a low throw (one of the owner's reference films, not in the repository), beside ours from the same camera angle
and moment. All angles, distances and times are **by eye**.

| What the film shows | In the viewer |
| --- | --- |
| At the catch his chest and his head are above his hips, even with the glove near the dirt. | `HEAD_UP` in `defense.js` |
| His chest comes up first. He pushes himself up and a little back off the front foot, and that knee opens. | `sitsUp`, `SITS_UP` in `defense.js` |
| His back foot is still at the bag 0.45 s after the catch. Only then does he bring it in. | `comesUp` in `footwork.js` |
| His arms hang as he comes up, with the glove low inside his front leg. | `sitsUp` in `defense.js` |

What fresh checkers still named, after three rounds: his hips are lower at the catch, almost at the height of his front
knee; his arm reaches farther out; his front foot is on its heel with the toes up, ours is flat.

## Stopping after a fly and walking to the plate (#1051, #1053)

* [Baltimore takes the last out](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-06/20/8989b5da-7d0a5af6-39690f5d-csvm-diamondx64-asset_1280x720_59_4000K.mp4),
  0:04–0:07, and [Caratini’s sacrifice fly](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-06/10/72f78909-936110d7-ee963f72-csvm-diamondx64-asset_1280x720_59_4000K.mp4),
  0:04–0:06. One outfielder walks through an easy catch. The other shortens his steps
  and bends his knees to throw. The shoes come clear in turn. Where the replay has
  him stop with the ball, `field-steps.js` places his final two prints under his
  hips, allowing time to recover from leaning back. Turning above them no longer
  sends his feet through more strides. A throw or dive keeps its own steps.
* [Tylor Megill walks off the mound](https://mlb-cuts-diamond.mlb.com/FORGE/2024/2024-06/03/17bdf227-6f24df95-9cf2b2bd-csvm-diamondx64-asset_1280x720_59_4000K.mp4),
  0:01–0:08. The arms swing freely and the belt stays fairly level as
  weight goes from one foot to the other. At an ordinary walk, including the
  hitter approaching the plate, `change-steps.js` puts the centres of the shoes
  about 15 cm apart and moves the belt about 4 cm side to side over the stride.
  `stride.js` keeps the turn of the belt smaller than the counter-turn of the chest.
  These are visual estimates. The footage does not give measured joint angles.

`braking.test.js` measures how far the studs travel on the ground and within
1 cm of it separately, allowing for the ankle rolling over the heel and toe.
`hitter-walk.test.js` measures the belt and foot placement across the hitter’s
path, so a bend in his walk does not count as sway.
