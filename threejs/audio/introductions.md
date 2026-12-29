# Batter introductions

Choose **Every pitch** at 1× and follow a change of hitters. The home
crowd claps as the walk-up starts. The song drops under the voice and
comes back as the stands answer the name. A close game and a runner in
scoring position make that answer louder. For visitors the same announcer
reads the batting spot and name in a flat, matter-of-fact voice. He keeps
the energetic readings for home hitters, whichever club you manage.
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

The two `visiting-` recordings use the same words, offsets and lengths as
the originals. Each part goes through Praat's pitch-synchronous overlap-add
resynthesis offline. The pitch moves about 12% as far in semitones around
a common 172 Hz center. A short volume envelope softens strong syllables.
This preserves the consonants and spaces between words. A home hitter
always uses the original files. If a visiting file is unavailable, the
whole visiting introduction uses the original pair too.

After updating either original file and its index, run
`python3 threejs/audio/visiting_pa.py` from the project root with Node,
FFmpeg (including libmp3lame), NumPy and praat-parselmouth 0.4.7 installed.
The script checks the decoded lengths. The visiting files add about
2.3 MB to the download and 24 MB of decoded audio. The viewer reads the
prepared files locally and needs no speech software.

Batter calls and park notices share the [stadium PA](../pa-system.js).
A bandpass filter gives the speakers their characteristic midrange sound.
The first reflections arrive after 31 ms. A stronger echo crosses the
stands at about 108 ms and decays into a wider stereo tail. Only the PA
travels through this speaker system. The plate umpire and players keep
their positions on the field.

## Listening checks

- Listen to both leadoff hitters. The visiting order and name should be
  level and easy to hear. The home delivery should rise and fall over
  the music. Repeat while managing the other team. Jump into a surname
  and check that the announcer stays in the right register.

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
- From the viewer folder run `node --test batter-pa.test.js music.test.js
  sound.test.js stands-sound.test.js manager.test.js`.
