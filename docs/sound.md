# Sound

**Three.js (2026-12-26).** See [§4](#4-threejs-sound) for the current viewer.
Nathan clarified that Q123 keeps separately licensed placeholder sounds
outside the public repository. The original game sounds can ship with it.
Sections 1–3 describe the paused Unreal client.

**Unreal status (2026-12-10):** recorded kit added (§1.1). **First status (2026-12-09):** first build on branch `claude/project-thread-7q0vp6`, written in a cloud session with no Unreal Engine: not yet compiled or heard in the game. Owner ruling Q123 (2026-12-09): physical sounds are made in code from the play's speeds; voice clips stay outside the public repository. Background and sources: [research/sound-effects.md](research/sound-effects.md).

## 1. Physical sounds (made in code)

`client/Source/BaseballClient/BbSoundSynth.h` makes each sound from numbers the timeline already holds. It is plain C++ with no Unreal code, so `client/Tools/sound/build.sh` compiles it, runs its checks and writes a listening set of WAV files (to `client/Saved/SoundPreview/`).

| Sound | When | Made from | What changes it |
| :-- | :-- | :-- | :-- |
| Bat on ball | contact (`contact_s`) | where the ball met the bat (from the timeline's bat and ball at contact), exit speed, pitch speed | A hit in the sweet zone gives the sharp "crack"; off the end or in on the hands the bat's bending modes ring (duller, buzzing). Louder the harder the two meet. A foul tip is a quiet tick. |
| Catcher's mitt | each catch by the catcher | the ball's speed into the mitt | A fastball "pops"; a slow ball thuds. |
| Fielder's glove | each other catch | the ball's speed into the glove | Softer than the mitt. |
| Ball on the ground | each bounce found in the ball's path (down, then up; timed where its incoming line meets the ground) | its speed, grass or dirt (the sim's own infield dirt, `bb_physics::ground::Field::dirt_at`, copied) | |
| Ball on a wall | within 1 m of one of the park's wall pieces (fence, side walls, backstop) and its run turns back or halves | its speed | A padded thump. |
| Slide | each drawn slide (from 0.42 s before the bag) | | The body going down, a dirt scrape, the foot on the bag. |

**The bat's physics.** A wood bat's first bending mode is at about 150–170 Hz and its second at 350–750 Hz; the sweet zone, 12.7–17.8 cm (5–7 in) from the barrel end, lies between the two modes' nodes, so a hit there hardly sets the bat ringing (Russell, [Acoustics of Baseball Bats](https://www.acs.psu.edu/drussell/bats/papers/AcousticsToday_Winter2017_Russell.pdf), Acoustics Today, Winter 2017). The synth uses a free–free beam's mode shapes; its nodes for a 34 in bat (11.4 cm and 19.4 cm) bracket Russell's sweet zone (a check in `sound_tool`). The tool's other checks test only that each sound moves the right way (louder when faster, brighter on the sweet spot, a fast pitch pops), not that it matches a recording. The third and fourth mode frequencies, all decay times, the crack's band and every loudness curve are set by ear [E].

### 1.1 Recorded kit (owner, 2026-12-10: "too 8-bit, more realism")

The code-made sounds were too plain to pass for real ones. The client now plays real recordings for the bat and the gloves, and keeps the code-made sound only where the kit has no recording (bounces, the wall and slides for now, and a foul tip's tick). The physics still decides which recording and how loud:

- **Bat:** where the ball met the bat picks the set: in the sweet zone (the first two bending modes hardly excited, `BbSound::BatRing` ≤ 0.5) a take from `sfx/bat_sweet`, otherwise from `sfx/bat_off`. How hard the two met sets the loudness (`BatGain`).
- **Mitt and gloves:** the catcher's catches play `sfx/mitt`, the others `sfx/glove`; the ball's speed sets the loudness (`CatchGain`).
- Each take is picked by the play's seed (the same on a replay) and its pitch moved by up to 3%, so a repeat is not identical.
- Optional sets the client also uses if present: `sfx/bat_tip`, `sfx/bounce_grass`, `sfx/bounce_dirt`, `sfx/wall`, `sfx/slide`.

`client/Tools/sound/make_kit.py` builds the kit into client/Sounds/sfx (kept out of the repository) from public-domain (CC0) recordings on Freesound, listed in the script with their links: 14 bat hits and 12 glove catches from the "Florentine Films SFX" set by martinimeniscus, a softball hit, and close-miked catches by keus92 and Josherman4. It cuts each into single takes, trims them, scales their peaks alike, and sorts the bat takes into the two sets by sound: the brighter, shorter-ringing half are the sweet set (a hit off the sweet spot makes the bat ring; Russell 2017), and the brighter half of the catches are the mitt's. It uses Freesound's MP3 previews; a free Freesound account gives the original files. `sound_tool kit-preview <kit> <dir>` writes the kit as the game plays it.

## 2. When each sound plays

`ABbDirector::NoteSounds` lists the pitch's sounds when it comes up (after the catches, the umpires' signals and the slides). Each frame plays the sounds whose time the play has just passed. Nothing plays while paused, when the play runs faster than 2x, or when it jumps more than 0.5 s (a replay starts the count again from where it is). Each sound is stopped once its length has passed, and at most 48 play at once (the oldest stops); the log line `BB_SOUND_PLAYING` at each pitch shows how many are playing, which should be near 0. `-BbNoSound` turns sound off; `-BbVolume=0.5` sets the level. The unattended picture and timing checks (`-RenderOffscreen`, the strips) have no sound.

Fielders' calls: on a ball caught in the air at least 2.5 s after contact, the man who takes it calls for it (1.2 s after contact, or 2.2 s before the catch if later), and the nearest other fielder within 20 m of the catch, and not much further from it than the caller, answers 0.45 s later. This is the client's choice: the sim's own calls between fielders are not in the timeline.

## 3. Voice clips (kept outside the repository)

Owner, 2026-12-09: voices are left for later. The game is silent where a clip is missing, so nothing changes until clips are added.

The client reads every WAV file under the client's `Sounds` folder (client/Sounds, made by you; or the folder given by `-BbSounds=<dir>`) at start. That folder is in `.gitignore`. A clip missing is silent. Several takes of one line are `name.wav`, `name_1.wav`, `name_2.wav`, …; one is picked for each call, the same one on a replay. WAV: 16- or 24-bit PCM or 32-bit float, any rate, mono or stereo (mixed to mono). Trim silence at the start: a clip plays the moment the call is made.

| File | Line (suggested) | When |
| :-- | :-- | :-- |
| `umpire/strike.wav` | "Strike!" / "Steee-rike!" | a called or swinging strike, a foul tip, not strike three |
| `umpire/strike_three.wav` | "Strike three!" / "Yer out!" | a strikeout (falls back to `strike`) |
| `umpire/ball.wav` | "Ball." | a ball (also the fallback for the next five) |
| `umpire/ball_low.wav` | "No, down low." / "Down." | a ball that missed most below the zone |
| `umpire/ball_high.wav` | "Up." / "High." | most above it |
| `umpire/ball_inside.wav` | "Inside." | most toward the batter |
| `umpire/ball_outside.wav` | "Outside." / "Off the plate." | most away from the batter |
| `umpire/ball_four.wav` | "Ball four. Take your base." | a walk |
| `umpire/hit_by_pitch.wav` | "He's hit! Take your base." | a hit batter |
| `umpire/out.wav` | "Out!" / "He's out!" | every out at a base or a caught fly |
| `umpire/safe.wav` | "Safe!" | a play on a runner who was not out |
| `umpire/foul.wav` | "Foul ball!" | a foul ball, as it is called |
| `fielder/i_got_it.wav` | "I got it! I got it!" / "Mine!" | the fielder taking a long fly or pop-up; in the Three.js viewer also the first baseman who waves the pitcher off and takes a grounder to the bag himself |
| `fielder/take_it.wav` | "Take it!" / "You!" | the man he calls off |
| `fielder/cut.wav` | "Cut!" / "Cut two!" | the Three.js viewer only: the catcher, just before the cutoff man takes an outfielder's throw home |

A phone recording works: speak each line two or three times, cut each take into its own file, and convert, e.g. `ffmpeg -i strike.m4a -ac 1 -ar 48000 umpire/strike.wav`.

## 4. Three.js sound

Press Play to listen from a seat behind home plate. The viewer includes
[original sound effects, crowd layers and voices](../threejs/audio/README.md).
No kit or internet connection is required. You hear nearby conversations,
the far stands and occasional movement in the aisle. A vendor calls out
during quieter stretches in a well-attended game. If you let the teams
change sides, listen for a public address announcement after the top of
the first or the end of the fourth. The wind follows the
park's reported speed. Raindrops are audible only in games with rain.

The home fans follow the count, the runners, the outs and the score. A
full count with the tying run in scoring position can bring the crowd to
its feet. Listen for claps from nearby seats as the pitcher gets set, then
a hush as the ball comes in. The same count in a lopsided game draws much
less attention. Close games build toward the later innings. The number of
fans in the seats affects both the hum and the reactions.

At normal speed, listen between pitches for a section of home fans to
start a chant. With runners on second or third, they might call “Bring
him home!” With two strikes on a visiting hitter you can hear “Strike him
out!” or, late in the game with two away, “One more!” The section can
answer a nearby fan, clap twice after each call, or start a round of
claps that get faster as the pitcher gets set. They leave the first
pitch to the new hitter and finish before the ball leaves the hand.

The seats and the sound follow the same events. A deep drive draws
attention as it carries. Fans wait for the catch or the ball clearing
the fence. Fans wait until a grounder clears the infield before treating it as a
hit. They follow the recorded out even when a defender steps aside
to give a runner room. A hit through the infield and a runner scoring on it can
draw two distinct responses. The second out of a double play, a diving
catch and a big strikeout with runners aboard get extra cheers. A
visiting homer draws groans and a stray whoop from the visitors' fans.
The home fans applaud their hitter for fouling off a two-strike pitch.
A routine safe call lets a scoring cheer continue. An out on the next
runner can turn the mood. A home loss leaves the stands subdued.
On a big lead the fans save their coordinated chants. A walk-off roar
lasts through the celebration. Short endings skip the extra calls that
would have come after the final fade.

The listening position stays fixed through camera cuts. Field sounds pan
from third on the left to first on the right. Distant catches are softer
and less bright. Short echoes off the stands and a diffuse tail follow
the direct sound. A soft limit keeps loud sounds from clipping the mix.

A slow frame keeps the band and announcer playing. Recent field sounds
still play, but old effects do not pile up after a long interruption.
Mute and the volume slider control the full mix. Pauses, inning cards
and speeds above 2× silence it. A whole game leaves at least 3.4 seconds
after the final out call to hear the response. The mix fades over the
last 0.65 seconds before the final card. You can still skip or replay.
If the browser cannot decode a sound bank, the other bank and the built-in
synthesized effects remain available.

### Field effects

Choose **Sound kit** and pick the local `sfx` folder from §1.1 (or a parent
folder that also holds optional `umpire/` and `fielder/` voice folders). The
browser decodes WAV takes in those subfolders, plus optional `whoosh`, `break`,
`backstop`, `bounce_track` and `return` folders. To replace a background
layer use a seamless WAV in `crowd`, `stands`, `breeze`, `rain`, `applause`,
`cheer` or `roar`. The viewer loops the first readable take in each. The groups
`groan`, `eruption`, `clapping`, `whoop`, `whistle`, `surge`, `aisle`, `vendor`
and `pa` take one or more individual effects. For the coordinated claps,
put single beats up to 560 ms long in `rallyClap`. For `chant`, use pairs
of calls up to 1.66 seconds each. Name the eight files in order from
`01.wav` to `08.wav`, two each for “Let's go!”, “Bring him home!”,
“One more!” and “Strike him out!”
Files stay on the device.
The button counts usable groups. Reopen the folder after reloading.
A missing or unreadable take leaves the built-in sound available.

The contact point along the barrel selects a sweet or off-center hit.
Pitch and outgoing speed control level. On a foul ball you hear contact
and see the umpire signal without a spoken call. A foul tip has its own
tick, followed by a strike call if the catcher holds on.
Receives and fielding catches use different sounds. A missed swing,
a slide and a wall hit have separate envelopes. Replay time controls
each cue. A pause or mute stops active effects. Skips over half a second
produce no burst of missed effects.

The current exporter gives ball paths and catch times. The viewer looks
for reversals near the ground or stadium walls and distinguishes dirt,
grass and the warning track. When a pitch skips into the catcher's block,
the thud follows the landing shown on screen, even if the recording ends
before the ball rises. The viewer estimates a routine return during the
pause between pitches to the same batter. It does not assume an
off-center hit broke a bat. The break sound needs a broken-bat description
or a `brokenBat` flag on the pitch or play.

A replay can supply `groundContacts` and `wallContacts` arrays on a play.
Each entry has `at` in replay seconds, optional `speed` in metres per second,
and optionally a `point` and `surface` (grass, dirt or track) for ground hits
or a `backstop` flag for wall hits. Each supplied array replaces inference
for that type. A recorded `returnAt` overrides the estimated catcher return.

### Umpire and fielder voices

To replace built-in voices, choose the folder holding `umpire/` and
`fielder/` alongside `sfx/`, or either voice folder directly. The **Sound kit**
button counts the loaded voices alongside the `sfx` groups. Both
`umpire/<name>.wav` (plus numbered takes like `strike_1.wav`, `strike_2.wav`
as in §3) and `umpire/<name>/<take>.wav` subfolders work, and the same applies
to `fielder/`. Supported names are `umpire/strike`, `umpire/strike_three`
(falls back to `umpire/strike`), `umpire/ball` (fallback for `ball_low`,
`ball_high`, `ball_inside`, `ball_outside` and `ball_four`),
`umpire/hit_by_pitch`, `umpire/out`, `umpire/safe`,
`fielder/i_got_it`, `fielder/take_it` and `fielder/cut`. A local catch-all
takes priority over built-in variations. If both the local kit and the
built-in bank lack a call, that call is silent.

Pitch-location misses compare the ball's crossing against the fixed Three.js
strike zone (`threejs/strike-zone.js`) and the batter's box side (`+x`
first-base side for left-handed hitters, `-x` third-base side for
right-handed hitters) to pick low, high, inside or outside. The built-in umpire usually says
“Ball” and occasionally adds the location. Plate calls leave a little
time after the mitt pop. On a high fly, the nearest fielder calls
`fielder/i_got_it` if the flight so far puts the ball within reach.
He waits at least 1.2 s after contact and expects at least 2.5 s of
total flight, with 0.8 to 2.2 s left. A teammate close to the same spot
can answer `fielder/take_it` 0.45 s later while the ball is still in the air.
Neither voice gives away whether anyone will catch it.
Take selection is deterministic per play seed and cue so replays pick the same
take. Pause, mute, speeds above 2× and skips over half a second silence voices
and avoid any burst of missed calls.
