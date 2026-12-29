# Stadium music

For a seat behind home plate, a brief organ answer should be clear over
the clapping. On a pitching change, the drums should sound as though they
come from the loudspeakers across the field.

## When to listen

Start a whole game with **Every pitch** at 1×. The following are good places
to listen. To go back to a break, select the **last** pitch before it and
use the **Next hitter**, **New pitcher** or **Change sides** button, then
press **Play**.

- Listen for the organ after the home defense gets an out. A strikeout
  that holds a runner in a tight game can earn a reply after the first
  cheer. With two outs, listen for a short rising riff or the Can-Can.
  The organ stays quiet when a visitor reaches, advances or scores on
  the same play.
- At 1×, with a runner on for the home side, the organ sometimes takes
  a turn between pitches while the pitcher looks in. Two handclaps
  answer it. Each phrase ends at least 1.5 seconds before release.
  A speed change ends the phrase and leaves the next walk-up intact.
- Each of the nine home batting slots has a different walk-up song. When
  the lineup comes around, listen for the same drum groove, brass, guitar
  or marimba. Each game, one home spot gets **Neon Cleats**, a country-pop
  track with banjo and electric guitar. A substitute inherits the song
  for that spot. Visiting hitters get an introduction without a personal
  song. A hit or walk can get a quick organ reply before the next
  hitter's music starts.
  If there's only room for one, the hitter gets his song.
  After a run, the music waits for the first wave of cheering. If
  the score is close and the walk is long enough, the organ can answer
  the home team scoring before the next song. A hit batter or
  an unusually short break can leave the entrance silent.
- At a home pitching change, listen for the bass and brass as the pitcher
  heads in. A visiting rally can leave this break quiet.
- Music plays at every change of sides, both in the middle and at the
  end of an inning, including extra innings. After a run or a close
  escape, the music gives the crowd a few seconds first. The final out
  of the game has its own crowd reaction and no inning break.
  Listen for a garage rock guitar riff, a
  bright dance-pop hook, a rap beat with a DJ scratch and a reggaetón
  groove with answering trumpets. In the country two-step **Fence Line
  Friday**, a fiddle trades phrases with a twangy electric guitar.
  These five instrumentals share a ten-song rotation with the organ,
  brass and other band numbers.
  Each game can start at a different point in the rotation. Going back
  to the same break brings back the same song.
- After the top of the first and the bottom of the fourth, the music
  starts once the stadium message finishes.
- In the **middle of the seventh**, listen for “Take Me Out to the Ball
  Game” as the visitors leave the plate. At 1× the organist plays the
  whole chorus once, including the final chord. The viewer schedules
  the organ on the audio clock as the change of sides begins so a slow
  frame won't swallow the opening grace notes. The final chord can ring
  out in the gap before the walk-up. The home leadoff hitter
  waits longer in the dugout during this break. Allow at least 43 seconds
  for the crowd, the chorus and his walk-up, even with sound muted.
  Skip the break as usual to go straight to the next pitch. At faster
  speeds the organist can start on a later phrase and still play the
  ending. The regular rotation resumes after the bottom of the seventh.
  As the home team comes to bat, the inning music can give way to the
  leadoff hitter's song. Music can continue during either lineup's
  introductions. It dips about 10 dB for the words and comes back up
  over just under half a second.

Older games that lack player identities can still play the leadoff
song when the teams change sides, even when they skip other entrances.
Music follows the breaks the viewer actually shows. Skipping a break stops
its music. **Mute** silences the whole park. **Music** affects only the
music, so you can turn it down and still hear people nearby.

## Timing and source

Most walks to the plate last 8 to 12 seconds. The home hitter's music
fades over the last 0.65 seconds before he reaches the box, even when
the pitcher or fielders take longer. With less than 1.2 seconds for the
song, the DJ skips it. The music always leaves at least 0.55 seconds
before the next play. At 2× the
organist can play a short reply when the full inning song won't fit.
The music keeps its original tempo and pitch.
Change speed during a song and it carries on from the same note.
Speeding up can bring the ending forward to keep the next pitch clear.
Seeking back into the break lets you hear the entrance again.
At higher speeds all stadium sound is off.

There are 36 tracks in **music.mp3**. OpenAI Sound generated 34 original
instrumentals for this game, including the ten walk-up songs. The other
two are new instrumental renditions of public-domain music.

- **Take Me Out to the Ball Game**, music by Albert Von Tilzer and words
  by Jack Norworth, follows the supplied 1908 York Music Co. edition
  (Levy 027.125a, printed pages 4–5). Start at CHORUS on PDF page 3
  and take the second ending on PDF page 4. The 31.97-second arrangement
  keeps the vocal line in D major in 3/4. The lower manual and pedals
  share the piano parts. Listen for the opening grace notes, moving bass
  under the count and the accented final chord. The verse and first
  ending are omitted.
- **Can-Can** uses a short phrase from the Galop infernal in Jacques
  Offenbach’s original 1858 score of *Orphée aux enfers*. The organist
  saves it for a second out by the home defense in one of the early innings.

Both were rendered for this game with a tonewheel organ model, two manuals,
bass pedals and a rotary speaker. No outside recordings or modern arrangements
were sampled. All tracks are instrumental.

Several original instrumental arrangements gained four extra bars cut
on the beat, with a short crossfade into the return to the main riff.
The recordings were mixed to mono, trimmed and given a stadium
speaker tone. The mix rolls off the low end below 168 Hz and the top above
4.9 kHz. A return at 108 ms matches the public address announcer across
the park, with softer reflections and a short diffuse tail. These effects
are part of the recording, so no echo continues under a skipped play.
The rap beat has extra upper harmonics on the bass so the rhythm carries
on small speakers. The DJ scratch and the reggaetón trumpet answers sit
slightly lower in the mix to keep the rest of the band audible.

[The playback table](../music.js) gives start and length in milliseconds
for each piece. The separate `starts` table gives later entry points in
seconds from the start of the recording for that piece. Check these
against the beat when replacing a track. At 120 beats per minute, the
24.54-second country song can start one to six bars in, in two-second
steps. The 7.46-second country-pop walk-up at 132 beats per minute can
start one or two bars in. Intermission cuts keep the band's final stop.

For a walk with a known arrival time, the player repeats the opening
two bars of the home song with a 60 ms crossfade at the join. It uses
the second entry point, or twice the first when only one is marked.
The loop has its own buffer so it never runs into the next track.
A seek returns to the corresponding beat. Without an arrival time,
the DJ still picks a recorded cut that fits the break.

Leave a 100 ms gap after each piece, including the last. The file uses
gapless metadata, 24 kHz mono and FFmpeg libmp3lame quality 2. The
two country tracks were appended without re-encoding the earlier tracks.
Check decoded offsets and padding after any edit to the file.
For the stretch, run `python3 stretch.py /tmp/chorus.wav` from this
directory with NumPy and SciPy installed. This offline renderer writes
only the organ take. The phrase offsets for bars 9, 17 and 25 are 8.028,
15.639 and 23.626 seconds. The replacement adds exactly 500 MP3 frames
(12 seconds). Only this slot was encoded, with the surrounding tracks
copied and checked against the previous decoded samples. The browser
needs only the finished bank.

One decoded buffer uses about 40 MB. The music
is optional and independent of the field and crowd files. Run
`node --test music.test.js sound.test.js stands-sound.test.js` from
`threejs/` after setting up the viewer to check the timing and controls.
