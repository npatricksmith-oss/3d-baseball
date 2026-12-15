# Look check: PR 7 review fixes (BASE 05 pitcher)

For the owner, after the fixes on branch `claude/pr7-pitcher-fixes` (PR 14). The code checks pass except the two noted at the end. This list is the part only your eyes can check.

## Running the game

From the repository root. `client/run.sh` builds the sim and the client, then opens the game in a window.

| What | Command |
| --- | --- |
| New pitcher on (right-handed) | `client/run.sh 7 -BbBasePitcher` |
| New pitcher on (left-handed) | `client/run.sh 6 -BbBasePitcher` |
| Switch off (the old pitcher, as before PR 7) | `client/run.sh 7` (and `client/run.sh 6` for the lefty) |

- **Left-handed pitcher:** seed 6 opens with a left-hander on the mound. I checked this on 2026-12-14. If rosters change and seed 6 stops giving a lefty, try other seeds with `client/run.sh <seed> -BbBasePitcher -BbPitchStrip -NullRHI -unattended`. Then look in `client/Saved/Logs/BaseballClient.log` for `BB_PITCHSTRIP start play=1 left=1`.
- **Only the pitcher on the mound** gets the new figure. Everyone else is the old figure.
- **Keys:** Space pauses. `-` slows down 0.25x at a time (down to 0.25x). `1` goes back to normal speed. `C` changes the camera. Enter goes to the next pitch. Q quits.
- **Watch live pitches, not replays.** In a replay (`R`), the held ball is still drawn on the old figure's hand.
- **Still frames:** each strip run also leaves stills of the right-hander's delivery, every 10 ms from four sides, in `client/Saved/Shots/pitchstrip_{side,front,back,top}_*.png`. For example, `pitchstrip_side_229_m0010ms.png` is 10 ms before release. The movie step could not run on this laptop: its ffmpeg has no H.264 encoder.

## What to look at

1. **Arm motion with the switch off** (`client/run.sh 7`, then `6`). It should look exactly like the game before PR 7. Watch the throwing arm from the hands' break to release.
   - The logs show the same pitcher poses as the pre-PR 7 game for both pitchers. This is only a sanity look.
2. **Left-hand thumb** (`client/run.sh 6 -BbBasePitcher`). Slow to 0.25x and pause just before release.
   - The thumb should wrap the underside of the ball, the same as the right-hander's.
   - Before the fix it stood about 2.6 cm off the ball.
   - The same fix also moved the right-hander's glove-hand thumb. Check that it does not poke out through the mitt.
3. **Ball in the fingers at release**, for both pitchers.
   - The ball should sit in the fingers with the thumb under it, not sunk into the palm. Before, it was drawn 1.75 cm inside the hand.
   - When the ball leaves, it now jumps about 3.5 cm, from his fingers to where the game's ball flight starts. At full speed that is far less than one frame of hand travel. At 0.25x, look for a small hop.
4. **The mitt.** The mitt is still the old one, worn on the old figure's hand. The new figure's glove-hand fingers close inside it.
   - Look for fingers or a thumb showing through the leather. Check while the hands are together in the set, at the break, and when the glove tucks after release.
   - The ball is now drawn in the new figure's throwing fingers for the whole delivery, set included. Check that it does not float outside the mitt while the hands are together.
5. **Sleeve and pant seams at full arm length** (review item P2-4, not changed here). Check at release and in the follow-through, with the throwing arm straight and the front leg braced.
   - Look for stretched cloth at the sleeve edge, the elbow and the pant knee.
   - The new figure is pulled to the old figure's elbow, wrist, knee and ankle, so its arms and legs can stretch.
6. **Does the first pitch still hitch?** Launch with the switch on and watch the first windup. There should be no pause before or during it.
   - The log line `BB_BASE05 loaded at level start in N ms` shows the load now happens while the level opens. Here it took about 450 ms.
   - Before, the play froze for about 0.4 s of play time (about 1.7 s on the clock) at the start of the first windup.
7. **The ball past the back thigh at the hands' break** (switch on). This is not a fix in this PR; it is a question for you.
   - With the new arm motion from PR 7, the ball passes 13 cm from the centre of the back thigh. The game's own pitch check wants at least 15 cm; the old arm gives 22 cm.
   - The check calls this "ball cut through the rear thigh". Look at about 0.42 s before release, from the side and from behind. Does the ball or hand brush through the back leg?

## Frame time for one new pitcher

1. Launch `client/run.sh 7 -BbBasePitcher`.
2. Press the backtick key (`` ` ``) to open the console. Type `stat unit` and press Enter, then do the same with `stat gpu`. Press the backtick key again to close the console.
3. Use the default camera. Pause (Space) in the windup with the pitcher on screen. Note:
   - from `stat unit`: **Frame**, **Game**, **Draw** and **GPU**, in ms;
   - from `stat gpu`: the top few lines, mainly base pass, shadow depths and anything with "skin" in the name.
4. Do the same with `client/run.sh 7` (switch off), at the same moment and camera. The difference is the cost of one new pitcher.
5. `run.sh` caps the game at 120 fps, so **Frame** stays near 8.3 ms. **GPU** is the number that shows the cost. To see the uncapped frame time, add `-BbUncapped`.

## Checks that still fail

- **With the switch on, the pitch-strip check fails for both pitchers:** "Ball cut through the rear thigh on the hand break" (item 7 above). It already failed at the PR 7 merge. Changing the arm path is a choice about how the delivery looks, so I left it for you.
- **The movie in `client/check-base-pitcher.sh` is not made on this laptop.** ffmpeg here has no H.264 encoder. The still frames are made.
