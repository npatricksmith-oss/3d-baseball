# Batter introductions

Choose **Every pitch** at 1× and follow a change of hitters. The home
crowd claps as the walk-up starts. The song drops under the voice and
comes back as the stands answer the name. A close game and a runner in
scoring position make that answer louder. Visitors get a short introduction
without the home welcome. **Music** controls the band and DJ. The announcer
follows the main volume with the rest of the park.

A manager can change the hitter even after the announcer has called him.
The replacement gets another introduction, including when the same lineup
slot and count are still on the scoreboard. A player coming straight from
the bench can get a “Pinch hitting” call. A substitute who has already
played defense gets his regular introduction. A new pitch or a new pitcher
facing the same batter doesn't start another introduction.

## The voice

OpenAI Sound generated the synthetic stadium announcer for this game.
The 174 original takes include 63 full names, jersey numbers 0 through 99
and 11 ways of introducing the hitter. The three phone exhibitions have
name coverage, including their substitutes. Other lineups can include new
names. In that case the announcer uses the jersey number on the field.
Older recordings may have only the name. If both are unavailable, the
announcer stays quiet.

The voice takes were trimmed, levelled, filtered for clarity over a crowd
and packed with 80 ms gaps into one 16 kHz mono MP3. The viewer adds a
quieter reflection from the far side of the stadium. The decoded recording
uses about 18 MB. [The recording index](../batter-bank.js) gives offsets
and lengths in milliseconds. Match the exact full name or number in the
game before adding a take. Keep the file gapless and update both together.

## Listening checks

- Watch a home strikeout with fewer than two outs. Listen for the field
  call, then the next song, voice and crowd in order.
- Make a substitution during a walk-up and again with a hitter already at
  the plate. The new call should match the new batter. A change of tactics
  on its own should leave the same hitter up.
- Jump into a break, pause and resume. Only the remaining part of the call
  plays. A shorter window can drop the number or the opening words to
  finish before the pitch. The voice keeps its natural pitch at 2×.
- From the viewer folder run `node --test batter-pa.test.js music.test.js
  sound.test.js stands-sound.test.js manager.test.js`.
