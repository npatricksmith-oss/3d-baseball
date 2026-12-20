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
| [03:45–03:49](https://www.youtube.com/watch?v=W91jlBOD2-0&t=225s) | Rear close-up of the batter exploding out of the box with deep forward torso lean (~35–40°), low hips, rear shin pushing behind along the torso line, and strong opposite-arm drive. | Deep acceleration lean out of the box and from leads/ready stances, easing to about 20° at top speed. It first eased to 10–12°, which the owner found too upright on 2026-12-19. See [Feet on the ground](#feet-on-the-ground). |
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
| [A full game's baserunning highlights](https://www.youtube.com/watch?v=ekU-vKjm6yE), a runner at full speed from the side at [2:24–2:27](https://www.youtube.com/watch?v=ekU-vKjm6yE&t=144s) and a runner rounding third at [3:45–3:48](https://www.youtube.com/watch?v=ekU-vKjm6yE&t=225s). The owner sent this one after seeing the first pass. | At full speed the chest stays well ahead of the hips and the head ahead of the chest. The legs split wide from front to back. The pushing leg trails long behind with the foot coming up high, and the other leg reaches out ahead, close to straight, before the foot comes back to land. The arms swing through a big arc. Rounding third the runner leans hard into the turn and keeps his strides long and low. | A runner at speed leans about 20° and more while he is still gaining speed. His legs open front to back: the pushing foot trails farther behind the hips with the heel up, the knee drives forward to about 70° instead of pumping up to 80°, and the foot reaches about half a metre ahead before it lands. |

After the first pass the owner still saw runners "quite upright" with legs
that "chop up and down instead of driving the body forward". Side by side
with the footage above, the viewer's runner leaned 11°, lifted his knee
to 81° with the shin hanging under it, and folded his trailing leg under
the body at once. The second pass changed those three things. He also saw
a leading runner's legs grow as he shuffled off first. The shuffle covers
more ground than his legs can span, and the leg bones had been stretched up
to 12% to reach the footprints. A running or leading leg is now held to its
own length: the foot comes off the ground sooner instead.

The viewer still draws what the simulation recorded. Where a recording
puts a standing runner straight into a jog, as on a walk-in after a hit
batter or the trot after a home run, no push from the ground could
explain it and the stride does not pretend to make one.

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

On a pitch with no fielding move, the lead foot stays planted from 0.14 s
before release to 0.54 s after it. The back foot lands first. The lead shoe
then lifts about 16 cm, steps back and takes the weight for the final step.
A play back to the pitcher shortens this recovery.
