# Stadium audio replay checks, December 26

The home crowd now waits to see a grounder get by the infield. At a close
force it follows the same call that the umpire makes on screen. Deliberately
slowing the viewer's frames also confirmed that the bat, music and announcer
can play through a late draw.

## What was checked

The initial checks used 77c995f3fa1c55bccf6c9cb30aae115a9386ef56.
All 65 tests passed across the seven existing audio and crowd suites. A
launcher replay still exposed a problem at double speed. Four ball calls
lasting 630 ms stopped after 264 to 325 ms as the next pitch loaded. In
another check with a 620 ms frame delay, crowd audio continued
but the bat, walk-up song and voice never started in the test windows.

For the combined check, I applied the seven changes below in order to a
temporary copy of 68356323f25017bd8306ef9768e38dfb51a17075. All applied
cleanly. The resulting Git tree was
`0eaa9c3135afffc2961e63d5536519294a2c87e6`. This is a test copy.
Each fix has its own review and the game data stays unchanged.

| PR | Issues | Head checked | What to check in the viewer |
| --- | --- | --- | --- |
| #944 | #943 | `63c0723abba53623bfb7c0fc5327364e604f528b` | A blocked pitch sounds when it hits dirt. |
| #946 | #945 | `07d7125b87a5a520e2e4cd91f9c36ae53ff500f8` | An umpire can finish a call over the next setup. Manual jumps cut it off. |
| #956 | #947 | `acecd6dabfd97143ea47535699aac6ccd541adf0` | Slow frames keep recent impacts and ongoing music. A long interruption drops old impacts. |
| #955 | #948, #949, #950 | `3e313ef9c30b54e1aaf3064ab81c0b96b564cb59` | Changing speed preserves the song and introduction. Rally music leaves room for the hitter. A missing name uses the lineup slot. |
| #968 | #951 | `ce8fba2807c5ab4fc06d6710f180e94f3c3a335f` | Condensed playback skips absent hitters' entrances. Every pitch restores eligible walk-ups. |
| #963 | #952, #953, #954, #961 | `ee28538caa38ce94e08a986660ffc9f42ee12713` | A tip is short, a bobble has two glove sounds, a slide follows the runner and a fielder calls by reading the flight. |
| #962 | #957, #958, #959, #960 | `446c346a9d260cfe1d6e58b09e9f5cddb4f6ce1f` | A force stays an out, grounders draw the right response and chants and celebrations respect the game situation. |

All 84 tests in the combined audio and crowd suites passed, with none
skipped. Run them from `threejs/` with the repository's `saved-plays/`
fixtures present. An initial test copy left out this folder and failed
the bobble test. Restoring the tracked fixtures fixed the test setup.

```sh
node --test --test-isolation=none fan-reactions.test.js impacts.test.js music.test.js batter-pa.test.js crowd.test.js stands-sound.test.js sound.test.js break-sound.test.js
```

## What the fans did

I compared 1,690 pitches across six disposable exhibitions. Cases were
selected by play and score. For the groundout rows I sampled the crowd
response every 20 ms from contact until the out.

| Check | Before | Combined |
| --- | ---: | ---: |
| Early reaction on 45 scoreless groundouts when the home team batted | 13 | 0 |
| Early reaction on 42 scoreless groundouts when the visitors batted | 10 | 0 |
| Force at third, with the defender stepping aside | Safe | Out |
| Two-strike chants on seven late pitches with a home lead over four runs | 7 | 0 |
| Extra celebrations scheduled past three home wins | 6 | 0 |
| Home homers that triggered an eruption | 6 of 6 | 6 of 6 |
| Visiting scoring plays that triggered a groan | 18 of 18 | 18 of 18 |

The close force exposed a missing bag marker in the viewer after the
defender stepped aside. The fix uses the recorded catch to recover the
base for the shared umpire signal. Tests cover an out and a safe runner
in both halves. The simulator's decision did not change.

## Combined playback

Chromium decoded all four local audio banks. I recorded the start, stop
and end times of Web Audio sources and sampled the output with an analyser.
The checks used the launcher's viewer controls. I hid the canvas, suppressed
WebGL draws and capped playback steps at 240 ms to isolate audio from
rendering load. The audio context kept its own clock.

- The home song and introduction started in the same break. The change
  of sides had its own music. The output fell to zero after mute and
  pause, returned after unmute and stayed at zero at 4×.
- A fly out produced the bat, two field voices, a glove and an out
  call. The visiting score started a 5.26-second groan and the home
  homer started a 7.5-second eruption. A blocked pitch started a
  145 ms dirt hit before the strike call.
- All four 630 ms calls finished without an early stop at double speed.
  On the separate force-play branch, Chromium started the 850 ms out
  recording alongside the glove. The safe recording did not start.
- In a separate run with a 620 ms delay and no cap on the playback
  clock, the bat, song and announcement started on two passes. The
  output stayed at zero while muted. A second run with replay steps
  limited to 660 ms also produced all three sounds.
- On the music branch, four changes from 2× to 1× each played the
  song and introduction once with full drawing and a 175 ms limit
  on replay advancement per frame. On the playback-mode branch,
  seven entirely skipped hitters lost their calls, including three home
  walk-up songs. Every pitch retained all 73 calls and 38 home songs.

## Limits

These are signal measurements. Speaker and phone listening remain
unverified. Field sound levels were left alone. The test host can take
several seconds to draw a single frame. A 2.69-second gap covered a whole
introduction during one uncapped check. The viewer leaves that expired
call silent so it cannot play over later action. This check does not
establish smooth rendering on a slow device.

## Checking a replay

Run `python3 bin/threejs_launcher.py --no-update --serve 37015 --whole-game`
in a disposable state directory. Use the URL the launcher prints. The
289-pitch exhibition here was byte-for-byte identical before and after.
The seed is a reproduction aid. Choose moments by what happens in the
game since different simulator revisions can produce different plays.

1. At normal speed, listen for the announced home hitter over his song.
   Change speed while the song is playing, then pause and seek back.
2. Compare a visiting score, a home homer and a routine groundout in
   each half. The home fans should reward their own defense as well as
   their hitters.
3. Try consecutive ball calls at double speed. Mute and unmute, pause,
   switch to 4× and then return to normal playback.
4. Switch between condensed playback and Every pitch during a play.
   Check that the next entrance belongs to a hitter who actually appears.
