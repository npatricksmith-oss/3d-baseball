# Stadium music

For a seat behind home plate, a brief organ answer should be clear over
the clapping. On a pitching change, the drums should sound as though they
come from the loudspeakers across the field.

## When to listen

Start a whole game with **Every pitch** at 1×. The following are good places
to listen. To go back to a break, select the **last** pitch before it and
use the **Next hitter**, **New pitcher** or **Change sides** button, then
press **Play**.

- Listen for the organ after the home defense gets an out. With two outs,
  a short rising riff can get the stands going for the next pitch. Late
  in a close game with runners on, the organist lets the crowd take over.
- Each of the nine home batting slots has a different walk-up song. When
  the lineup comes around, listen for the same drum groove, brass, guitar
  or marimba. A substitute inherits the song for that spot. A hit or walk
  can get a quick organ reply before the next hitter's music starts.
  After a run, the music waits for the first wave of cheering. A hit
  batter or an unusually short break can leave the entrance silent.
- At a home pitching change, listen for the bass and brass as the pitcher
  heads in. A visiting rally can leave this break quiet.
- Let the teams change sides. Listen for a garage rock guitar riff, a
  bright dance-pop hook, a rap beat with a DJ scratch and a reggaetón
  groove with answering trumpets. These four instrumentals share a
  nine-song rotation with the organ, brass and other band numbers.
  Each game can start at a different point in the rotation. Going back
  to the same break brings back the same song.
- The stadium messages have space to play after the top of the first
  and bottom of the fourth. The organist gets the seventh-inning stretch.
  As the home team comes to bat, the inning music can give way to the
  leadoff hitter's song. The music level dips under introductions.

Older games that lack player identities can still play the leadoff
song when the teams change sides, even when they skip other entrances.
Music follows the breaks the viewer actually shows. Skipping a break stops
its music. **Mute** silences the whole park. **Music** affects only the
music, so you can turn it down and still hear people nearby.

## Timing and source

In the three exhibitions used to check the mix, the 33 musical changes
of sides averaged 21 seconds of inning music at normal speed. Most walks
to the plate last 8 to 12 seconds. A shorter break can start a song on
a later beat so listeners still hear its full ending. The player leaves
at least half a real second of space before the next play. At 2× the
piece may be shorter or absent. It keeps its original tempo and pitch.
At higher speeds all stadium sound is off.

All 32 pieces in **music.mp3** were made for this game with OpenAI Sound.
They include eleven electric organ responses, nine walk-up songs, eleven
pieces for changes of sides and one relief pitcher's theme. The inning breaks mix
rock, dance pop, instrumental hip-hop and reggaetón with drawbar organ,
brass and Latin percussion.
There are no licensed songs, broadcast samples or voices in the file.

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
against the beat when replacing a track.
Leave a 100 ms gap after each piece, including the last, and
encode the complete file once with gapless metadata, 24 kHz mono and
FFmpeg libmp3lame quality 2. One decoded buffer uses about 34 MB. The music
is optional and independent of the field and crowd files. Run
`node --test music.test.js sound.test.js stands-sound.test.js` from
`threejs/` after setting up the viewer to check the timing and controls.
