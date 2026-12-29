# Batter introductions

Choose **Every pitch** at 1× and follow a change of hitters. The home
crowd claps as the walk-up starts. The song drops under the voice and
comes back as the stands answer the name. A close game and a runner in
scoring position make that answer louder. For visitors the same announcer
reads the batting spot and name calmly. He stresses each name naturally
and lets his voice come down at the end. Home hitters keep their energetic
readings, whichever club you manage.
**Music** controls the band and DJ. The announcer
follows the main volume with the rest of the park.

The first trip through each batting order uses the same lineup positions
you see on the scoreboard, from “Batting first” through “Batting ninth”.
Later appearances mix in three readings of “Now batting”. Replay a play
and you’ll hear the same introduction. Jersey numbers stay on the uniforms.

A manager can change the hitter even after the announcer has called him.
The replacement gets another introduction, including when the same lineup
slot and count are still on the scoreboard. A player coming straight from
the bench can get a “Pinch hitting” call. A substitute who has already
played defense gets his regular introduction. A new pitch or a new pitcher
facing the same batter doesn't start another introduction.

The viewer schedules the batting spot and name together on the audio
clock. A slow picture can skip over a word without cutting it off.
The same clock lowers the music for the call and brings it back over
0.45 seconds. Pausing or skipping cancels pending speech. Resuming
in the middle of a name plays just the part still to come.

## The voice

OpenAI Sound generated the synthetic stadium announcer for this game.
The 76 original recordings include 63 full names, nine batting order calls, three
versions of “Now batting” and “Pinch hitting”. The three phone exhibitions
have name coverage, including their substitutes. For other rosters the PA
can announce the batting spot alone if a name is missing, including for
a pinch hitter. “Pinch hitting” always has a recorded name after it.
An unknown name without a valid spot stays quiet.

For both teams, the announcer uses the full take when he has it.
For every other generated name he joins the exact given name and
surname in one audio buffer. That keeps both words together on a
slow frame and lets a seek resume partway through a name. The 111
given names and 147 surnames cover all 5,204 combinations in the
four roster pools, including each team's first hitter. A name outside
those lists needs a complete recording or both matching parts.

OpenAI Sound continued the same announcer session for the name parts.
Both 16 kHz mono MP3 files contain trimmed, levelled takes with 80 ms
gaps. They use about 24 MB together when decoded. The indexes for
[complete calls](../batter-bank.js) and [name parts](../roster-bank.js)
give offsets and lengths in milliseconds. Update each gapless file
together with its index. From the viewer folder, run
`node --test roster-intros.test.js` to check the name lists against
the game.

## Visiting delivery

The two `visiting-` banks use the original announcer's words, offsets and
lengths. Home hitters always use the originals. If either visiting file
is unavailable, the entire visiting introduction uses the original pair.

The offline [generator](visiting_pa.py) applies the selected delivery
(option B in #1102) with Praat's pitch-synchronous overlap-add method.
It measures each take's own pitch center and lowers it about two
semitones. It keeps about 44% of the pitch movement in the batting
calls and 50% in the names, with more room for the final fall.
It softens strong peaks and the emphasis on “batting” in “Now batting”
while preserving the stress on names.

For a two-part name, the last voiced sound of the given name and the
first voiced sound of the surname approach 142 Hz. The generator
blends the pitch over the last 185 ms of voicing in the given name
and the first 185 ms in the surname. The rest of each word keeps
its own inflection. Some takes need different pitch tracking to avoid
octave errors. The script also fades out brief noises before speech on
a few takes. Recheck those settings if you replace the originals.

After updating either original bank and its index, run
`python3 threejs/audio/visiting_pa.py` from the project root. The rebuild
uses Node, FFmpeg with libmp3lame, NumPy, SciPy and praat-parselmouth.
The checked build used FFmpeg 7.1.5, NumPy 2.3.5, SciPy 1.17.0 and
praat-parselmouth 0.4.7. The script decodes both new files to check
length and clipping. It compares the median pitch in the nearest 36 ms
of voiced speech at each edge for all 16,317 possible joins and flags
steps over one semitone.

The visiting banks add about 2.3 MB to the download and 24 MB of
decoded audio. The viewer needs no speech software.

Batter calls and park notices share the [stadium PA](../pa-system.js).
A bandpass filter gives the speakers their characteristic midrange sound.
The first reflections arrive after 31 ms. A stronger echo crosses the
stands at about 108 ms and decays into a wider stereo tail. Only the PA
travels through this speaker system. The plate umpire and players keep
their positions on the field.

## Listening checks

- With the crowd and music on, listen after the organ plays for a home
  defensive out. The next visiting name should sound like one person
  speaking calmly. Check the more energetic home voice over a walk-up
  song. Repeat while managing the other team.
- Listen to all nine spots, all three “Now batting” calls and “Pinch
  hitting”. Check short, long, high and low names and the largest pitch
  step printed by the generator. Listen for a clean join, natural stress,
  a falling finish and complete consonants.
- Watch a home strikeout with fewer than two outs. Listen for the field
  call, then the next song, voice and crowd in order.
- Make a substitution during a walk-up and again with a hitter already at
  the plate. The new call should match the new batter. A change of tactics
  on its own should leave the same hitter up.
- Jump into a break, pause and resume. Only the remaining part of the call
  plays. A short walk can leave time only for the name before the pitch.
  The voice keeps its natural pitch at 2×.
- Switch from 2× to 1× during the name and again just after the call.
  The announcer should continue without repeating any words. Seeking
  back to the start of the walk-up lets you hear the whole call again.
- From the viewer folder run `node --test batter-pa.test.js roster-intros.test.js
  break-sound.test.js music.test.js sound.test.js stands-sound.test.js`.
