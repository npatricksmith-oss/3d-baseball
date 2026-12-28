# Sound in the stands

## Sources

`field.mp3` and `stands.mp3` contain original effects made with OpenAI Sound.
They include synthetic voices. The game also makes some effects and the
stadium reflections in Web Audio. The files contain no music, broadcast
audio, third-party recordings or samples from the listening references.

- **field.mp3** holds 81 mono takes. Six voices cover two umpires, two
  fielders, the vendor and the public address announcer. The physical effects include a wood bat, a foul
  tip, a catcher's mitt, a fielder's glove, the return, a ball skipping in
  dirt and runners sliding. There are also scuffs and rustles in the aisle.
- **stands.mp3** holds 33 stereo takes. Nearby conversations and the
  far sections run on different clocks, with separate layers for applause,
  cheering, a distant roar, wind and rain. Separate sounds cover the groan,
  a home run, a burst of cheers after a big play, four clapping patterns,
  three whoops and three whistles. Eight chant takes and five group
  handclaps let a section of fans get a rhythm going before the pitch.

The owner's clarification of Q123 on December 26, 2026 allows the original
sounds to ship with Three.js. Separately licensed placeholder recordings
stay outside the public repository.

## Listening references

- [Wood and a crowd reacting to a hit](https://github.com/Frankie61/Baseball-Sounds).
  The short wooden crack has weight under the snap and an airy tail.
  In the crowd example the fans react together, then individual voices
  emerge again over a few seconds. We let the big strikeout response
  build over about a second so the umpire comes through. Individual
  claps, whistles and whoops enter at different points in the cheer.
- [ESC-50](https://github.com/karolpiczak/ESC-50), clapping example
  1-104089-A-22. One pair of hands comes through before many overlap.
- [The project's bat acoustics notes](../../docs/sound.md#1-physical-sounds-made-in-code)
  summarize Russell's measurements of the bending modes of wood bats.

The chants start with one generated fan voice. We layered different
readings of each phrase across the seats, varying the pitch, distance
and timing. The leader comes through most clearly on the first call.
On the answer, the section takes over. Each group clap starts with
nearby hands and spreads into the stands over about a tenth of a second.

For the bat we layered two kinds of generated hits. We kept the low
thump very short, staggered the sharper attacks over about 11 ms and
added a short, diffuse tail. We cut a second tick that sounded metallic.
The flight of the ball sets how loud the hit is. On a catch the weight
is lower in pitch and there is less high-frequency snap.

## Matching a sound to the play

A swinging strike with recorded contact uses the short tip sound. The
catcher's mitt and the umpire still have their own cues. When a fly pops
out of a glove, both the first touch and the recovery sound. A slide uses
its recorded spot or the runner's position as the slide starts, with
the bag as a fallback.

The call on a high fly comes from a fielder close enough to get there
based on the flight so far. It can still drop. Each voice comes from
the speaker's position at the time, even if another fielder makes the play.

## File layout

The launcher saves both effects files with the viewer. Vite finds them
through the two URLs in [sound-bank.js](../sound-bank.js). That file lists
each group's start time, the length of a slot in milliseconds, and the number
of takes. The longest take sets the slot length. Each shorter take has
silence at the end to fill its slot. A separate 100 ms of silence follows
**every** slot, including the last one. Decoding extracts just the slots.

To repack, work from the uncompressed sounds at 48 kHz. Crossfade the end
of each continuous layer into its start before packing. The shipped beds
use an 800 ms equal-power crossfade and about −20 dBFS RMS per channel.
Lay out the slots in the order above, then encode each complete file once
with FFmpeg's libmp3lame encoder at quality 2 and keep the gapless metadata.
Update the time table when moving or changing the length of a slot.

## Checking the mix

Run `node --test sound.test.js stands-sound.test.js impacts.test.js crowd.test.js fan-reactions.test.js`
in `threejs/` after setting up the viewer. Listen to a mix of situations.

1. Start a whole game and press Play. Compare a quiet take with a hard
   hit, a routine out with a close call, and both clubs' scoring plays.
   A home run gets one reaction when it clears the fence.
2. Listen through a long pause between hitters and a change of sides.
   Check the return of the ball, the distance of throws across the
   diamond and whether a nearby conversation repeats too soon.
3. Pause, mute, seek, switch camera and play at 2× and above. A change
   of camera should leave you in the same seat. Crossing a missed call
   by a jump should stay silent.
4. Replace one effect with **Sound kit**. Check that the rest still play.
   Try a saved game as well as the launcher. Both banks should load
   locally, including when the machine has no internet access.
5. Compare two outs early in a blowout with two outs and a full count in
   a late tie. Listen for the crowd to gather before the pitch and make
   room for the mitt. With the visitors batting and a runner on second,
   a strikeout should bring the home fans to their feet. Compare that
   release with a walk-off, which should carry to the final card.
6. At 1×, listen for “Let's go!” as home hitters work the count and
   “Bring him home!” with a runner in scoring position. With two strikes
   on a visitor, the section can call for a strikeout. A full count or
   close finish brings more sections in. A runaway game stays quieter.
   The section leaves at least one pitch between turns and starts chants
   at least five pitches apart, even on repeated two-strike fouls.
7. With a home runner on, listen for two claps answering a short organ
   phrase. Other turns feature a chant and its answer, or six handclaps
   that speed up. The browser schedules the rhythm on its audio clock
   so a slow frame between beats keeps the hands in time. The hands
   finish before release. Switch to 2× to stop
   the section, then replay at 1× to hear the same cue. A substitute's
   announcement takes precedence over the section.
