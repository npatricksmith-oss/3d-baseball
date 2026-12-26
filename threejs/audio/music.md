# Stadium music

For a seat behind home plate, a brief organ answer should be clear over
the clapping. On a pitching change, the drums should sound as though they
come from the loudspeakers across the field.

## When to listen

Start a whole game with **Every pitch** at 1×. The following are good places
to listen. To go back to a break, select the **last** pitch before it and
use the **Next hitter**, **New pitcher** or **Change sides** button, then
press **Play**.

- After the home defense gets its first out, listen for a short organ
  response as the next visitor walks up. In a close late game the crowd
  carries this moment.
- When the home team bats, different places in the order have different
  entrance music. A hit or walk can bring an organ reply. A run, a hit
  batter or the bases filling up leaves the sound to the crowd.
- At a home pitching change, listen for the bass and brass as the pitcher
  heads in. A visiting rally can leave this break quiet.
- Let the teams change sides. Listen for a garage rock guitar riff, a
  bright dance-pop hook, a rap beat with a DJ scratch and a reggaetón
  groove with answering trumpets. These four instrumentals share a
  nine-song rotation with the organ, brass and other band numbers.
  Each game can start at a different point in the rotation. Going back
  to the same break brings back the same song.
- The announcer has two breaks to himself. The organist still gets the
  seventh-inning stretch. Shortened breaks can use a shorter cue and
  high-pressure plays can leave a song out entirely.

Older games that lack player identities can still show changes of sides.
Music follows the breaks the viewer actually shows. Skipping a break stops
its music. **Mute** silences the whole park. **Music** affects only the
music, so you can turn it down and still hear people nearby.

## Timing and source

The game has its own pace. The two saved exhibitions measured during
development had changes of sides lasting 25 to 38 seconds, with most
visible changes of hitter taking 8 to 12 seconds. The organist waits
for the call, and gives big plays more room. The player picks a piece
short enough to finish at least half a real second before the next play.
At 2× the piece may be shorter or absent. It keeps its original tempo
and pitch. At higher speeds all stadium sound is off.

All 23 pieces in **music.mp3** were made for this game with OpenAI Sound.
They include seven electric organ responses, six short walk-up cues and ten
longer pieces for changes of sides and pitchers. The inning breaks mix
rock, dance pop, instrumental hip-hop and reggaetón with drawbar organ,
brass and Latin percussion.
There are no licensed songs, broadcast samples or voices in the file.

The original recordings were mixed to mono, trimmed and given a stadium
speaker tone. The mix rolls off the low end below 168 Hz and the top above
4.9 kHz. A return at 108 ms matches the public address announcer across
the park, with softer reflections and a short diffuse tail. These effects
are part of the recording, so no echo continues under a skipped play.
The rap beat has extra upper harmonics on the bass so the rhythm carries
on small speakers. The DJ scratch and the reggaetón trumpet answers sit
slightly lower in the mix to keep the rest of the band audible.

[The playback table](../music.js) gives start and length in milliseconds
for each piece. Leave a 100 ms gap after each one, including the last, and
encode the complete file once with gapless metadata, 24 kHz mono and
FFmpeg libmp3lame quality 2. One decoded buffer uses about 20 MB. The music
is optional and independent of the field and crowd files. Run
`node --test music.test.js sound.test.js stands-sound.test.js` from
`threejs/` after setting up the viewer to check the timing and controls.
