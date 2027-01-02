# 3D Baseball for Three.js

Seed 1 opens paused on **play 9, Mendoza’s groundout to third**. Press
**Play** to see the setup, pitch, swing, first steps, pickup, throw and catch
at first. **Broadcast** changes angles as the play unfolds.

## Player model 2

**[Physical play (D28)](../PLAN.md#0-purpose).** Rust decides the play. The 53-bone model here draws the player. Most poses are estimates. [Measured races at first](#inspect-first-base) carry their own Rust joints and contact surfaces. Report a mismatch with the player, time and distance.

The game now uses the first realistic player body by default in exhibitions,
league games and replays. The gray [MakeHuman body](./ASSETS.md) from
`710684d9` has its original widths and face. Its 53 bones follow each
player's movements and reach. Players keep their cleats, bats and fielding
gloves. The catcher keeps his mitt and wears no other protective gear.
The umpires, coaches and managers stay dressed.

Use **Playback → Fielder** to follow a player. Drag to turn the camera and
scroll to zoom. For a comparison with the dressed players described later
in this guide, add `?uniforms=1` before any `#` in the viewer URL and reload.
This only changes the picture. It leaves the recording and league save alone.

The [Sullivan clip](./sullivan.webp) and its timing table below come from
an earlier simulation. Leads, steals and pickoffs changed the plays in
the default reel.

The [app-menu launcher](../docs/threejs-launcher.md) also plays a single
inning or a whole game and can save the viewer with its replay.

## Run the viewer

Use Node 22.12 or newer, stable Rust with Cargo and a WebGL 2 browser.
From this directory run

```sh
npm ci
npm run dev
```

Open the Vite URL. The viewer runs entirely in the browser once the data
has loaded.

- **Playback** pauses and opens the play list, timeline, bookmarks, speed,
  pitch and batter jumps, **Fielder**, saved plays and review tools.
  Choose **Picture & sound** for lighting, the strike zone and sound options.
  Press **Play** to resume. When Playback fits below the field, it stays open
  until you press **Playback** again or Escape. The viewer remembers that choice
  across games and reloads. Reopening it automatically leaves playback and focus alone.
  On short or narrow screens, scroll in Playback for more controls. The sheet
  closes when you resume or choose a play, moment or camera so you can see the field.
  The score sits above the field with the matchup below it or alongside it.
- **Settings** (or the **,** key) opens the game settings screen (`settings.js`, `settings-bridge.js`).
  It pauses while open, keeps its choices across reloads, and stays in step with the playback speed,
  **Mute**, and **Stadium** volume controls. It sets **playback speed**, the **break between halves**
  (0 to 30 real seconds; default 5 s, 0 skips the wait), **mute**, **master volume**, **crowd volume**
  (ambient murmur, cheers, chants, aisle and vendor cues without changing wind, rain, field impacts or
  PA announcements), and **umpire and fielder voice calls**. In the launcher, **Away** and **Home**
  list all 30 clubs and swap if you pick the same club twice. **Start new game** plays a full
  exhibition at the home club's ballpark. Finish any live game or open report first. The viewer
  covers the game in each tab while the launcher checks the new recording. **Cancel** keeps the
  current game until the launcher switches. The page then reloads at the start of the new game.
  If the launcher stops answering, reconnect and choose **Reload** to see which game is active.
  Static builds and archived viewers can’t start a new exhibition.
- Choose a **play** to pause at the start of its setup. Switching **camera**
  keeps the current time. **Play** and **Pause** also work with the space bar,
  wherever the focus is (a button, the camera or play list, or the slider).
  Only a text box, such as the Flag play note, takes Space as a typed space.
- Select a speed from **1/16× Spin** to **10×**. The keys **1** to **5** go to 1×, 2×, 4×, 6× and 10×.
  **-** and **=** go down and up by ¼× at a time, from ¼× to 10× (`playback-speed.js`). They work while
  the play runs or is paused. The sound is off above 2×.
  For a close look at the seams, pause at **Release** or **Contact**, choose **1/16× Spin**
  and press **Play**. A magnified ball appears in a bottom corner during
  measured flights and follows the camera angle. Drag the slider in either direction
  to pause and scrub. The left and right arrows step by 1/60 second.
  Hold Shift to step by 0.1 second. Ctrl+Left and Ctrl+Right go to the
  previous and next play (Alt+Left would clash with the browser's Back).
- **Setup**, the first of the named moments, restarts the play from any point. It pauses at the start.
  Press **Play** or Space to watch the play again.
- After a home run, a TV-style **graphic** (`home-run-card.js`) names the hitter one second after the
  ball comes down and stays until the play ends. It shows his home runs and runs batted in today, the
  projected distance (to field level, as if there were no seats), the greatest height above the field, and the speed off the bat. A league game also shows
  his regular-season totals; they include this game when it counts toward the season, but not in a
  practice or playoff game. Exhibition players have no season, so only today's figures appear.
- In an inning or whole-game replay, a TV-style **banner** crosses the bottom of the
  picture while the teams change sides (`change-banner.js`): the half that ended, a row
  for each club with its runs by inning (nine columns, more in extra innings), then runs,
  hits and errors, the next three hitters with their places in the
  batting order, the pitcher they face and the time of day. The banner uses the
  recorded first pitch when available. Otherwise it starts at 1:05 PM in daylight or 7:05 PM under the lights
  (`FIRST_PITCH_MIN`). The time since then is the recorded plays plus fixed gaps: 20 s
  between pitches and 2 min between half-innings ([data formats](../docs/data-formats.md)
  §2.2). A replay that starts partway through a game shows no time. The hitters
  come from the pitches that follow, so a pinch hitter has his own name. Where those run out,
  as in a live practice game, the batting order fills the list (`dueUp`, exported with the
  line score on the play that ends the half). In a league game each of them has his regular-season
  batting average before that game (`batting` in the recording), once he has an at-bat this season.
  After his first at-bat of the game his hits and at-bats so far follow, such as 1-2. An exhibition's
  players have no season, so they show only the game's figures. The score box is
  hidden while the banner shows. The banner stays for the whole change; **Enter** skips to the next
  half. After the last out of the game a **line score** card shows the same rows, with an
  X for a last home half that was never batted. It stays up for five real seconds at any
  speed. **Pause** (or Space) holds the countdown; **Enter** closes it. Every figure is the simulator's box score,
  exported on the play that ends the half. League games name the clubs by their nicknames;
  an exhibition's clubs are called Away and Home in the simulator, so the card says so.
- In an exhibition, the **Ratings** button or the **R** key shows or hides the players' ratings
  (`ratings.js`). **This at-bat** follows the pitcher and the batter, and adds the fielder picked for the
  close-up. **Away** and **Home** list each club. Click a name for everything about him, with his
  height, weight and age. Ratings use the 20 to 80 scouting scale: 50 is an average big leaguer, and
  each 10 points is one standard step. Only abilities the simulator uses are listed. The viewer
  remembers whether you left them on. League and practice games have no button, because a club knows its
  players only through its scouts ([league spec](../docs/league-spec.md) §8). Recordings saved before
  ratings existed have none either.
- **Tracking** (or the **S** key) shows the measurements of each pitch, in the way of MLB's Statcast (`tracking.js`,
  `tracking-panel.js`, `tracking-lines.js`). Each number appears when it is known, the newest on top, and stays until the
  next pitch gets to the plate. It works in inning and whole-game recordings, live games and saved plays.
  The short exhibition reel has no pitch data for Tracking. In portrait it is under **Playback**, and the field makes room for it.
  - **The pitch.** Its speed from the hand and at the plate, its spin, and the part of the spin that moves it (active spin).
    The spin axis is a clock as the pitcher sees it: 12:00 is pure backspin, 6:00 pure topspin. The chart shows how far the
    spin moved each of this pitcher's pitches so far, against the same pitch with no spin, as the catcher sees it. That is
    over the whole flight ([physics spec](../docs/physics-spec.md) §12), so it is not exactly Savant's figure. The gold dot is this pitch.
  - **Against the last pitch** to the same hitter in this turn at bat: how far the two went before they looked a ball's
    width apart to him, and how far apart they were when he had to decide and at the plate. He has to decide about 150 ms
    before the plate ([Baseball Prospectus](https://www.baseballprospectus.com/?p=37436)). On the field this pitch is gold,
    the last one is blue beside it, and the white ring is where they stopped looking the same.
  - **The swing.** Bat speed 6 in from the end of the bat, the angle the barrel goes up or down at the ball, and how far
    the end of the bat traveled. That last one starts with the swing, earlier than Statcast's, so it is longer than MLB's 7 ft.
    The white area is what the barrel swept. On a miss they are taken where the bat came nearest to the ball.
  - **The ball in play.** Exit speed, launch angle, where it came down or was caught, its highest point and its time in the
    air. The first man to the ball: how far he ran, how straight, and his top speed. Each throw's speed and length. When the
    play is over, each runner's top speed. Top speed is a man's fastest second, as in Statcast: 27 ft/s is average there.
    The routes are drawn as in **Straight down, with routes**, in every wide view.
  - **Older recordings.** Without contact measurements, the first recorded velocity can understate the speed of a hard
    grounder. Without spin data, the panel leaves out spin figures. For hits with no recorded flight segment it uses
    a marked catch in the air or estimates the first bounce from changes in the ball's velocity.
- **Stats** (or the **B** key) opens the statistics screen (`stats.js`). It holds the replay while
  it is open; **Back to game** or Escape goes on from there. **Box score** shows the line score, every
  batter, substitute and pitcher up to the moment on screen, so it never gives away the play being
  shown. It opens by itself after the final line score card. In a league game or a practice game
  each club also has a **season** page: its record, a line for each batter and pitcher with OPS+,
  ERA+ and WAR, and the club's totals. These are the regular season before this game. Click a
  column to sort by it. Every figure is the simulator's (`pitch.box` and `seasonStats` in the
  [recording](../docs/data-formats.md)). For an older recording without `pitch.box` the viewer
  counts the box score from the plays, which can miss a substitute who did not bat.
- **Saved plays** shows one play that was kept, over the game on screen (`saved-plays.js`). The list has the
  plays that you flagged and the older plays in [`saved-plays/`](../saved-plays), newest first. Type words
  to find a note. The play has its own park, teams, board, note and movements. It starts on the Broadcast
  camera at normal speed and stops at its end. **Go to the flagged moment** shows the moment and the camera of
  the flag. **Back to your game** returns to the moment, the camera and the speed that you left.
  - **Choose files…** opens a play from the disk: the `.toml` and the `.timeline` file together, or one
    `.json` recording. A recording with more than two plays opens as a game. It also works without the launcher.
  - `saved-play.js` reads the two older files. A play that is damaged, or that has only a note and no
    recording, is refused with the reason. An old save without its own park gets the exhibition's, and says so.
- As each hitter walks up, a card shows his name, uniform number, position and a fact from the
  roster or the game so far. The previous hitter leaves the score box when his turn ends.
  The new hitter takes his place when the next pitch comes up.
  League hitters get season average, home runs and runs batted in
  when those figures are available. Otherwise look for today's hits and at-bats, home runs,
  runs batted in and walks. The card works with sound off and clears before the pitch.
- In **Playback** during a whole game, choose **Every pitch** or **Balls in play and big moments**.
  If you skip a hitter’s whole turn, the announcer skips his name and the DJ skips his walk-up song.
  Switch back to **Every pitch** during a play to get the next hitter’s entrance.
  Use **Skip to…** for the next half-inning, an inning or the end (`pacing.js`). See the
  [launcher guide](../docs/threejs-launcher.md#watch-less-or-skip-ahead).
- **Highlights** (or the **H** key) shows the key plays of a whole game (`highlights.js`). At the end of
  the game the box score offers them too, with **Watch the highlights**. **Play all** shows them one after
  the other, and a click on a play starts there. Under the picture, **‹ Highlight** and **Highlight ›** step
  through them and **Leave highlights** goes back to the moment you were at. If you open the window before
  you have seen the last play, it asks first, because the highlights show who wins.
  - **Which plays.** At most eight, in the order they happened. The last play is always one of them. The
    others are the plays that most changed the chance to win, with a little extra for home runs, triples
    and outs on a diving catch. A quiet game gets at least five. The chance to win is an estimate from the
    score, the inning, the outs and the runners (`homeChance`). It only ranks the plays and is never shown.
  - **What stays on disk.** When you reach the end of a game, or ask to see its highlights, the launcher
    keeps the recordings of those plays. **Earlier games** lists the newest 30 games. Press **Keep** to hold
    one for good, and **Watch** to see one again. See the [launcher guide](../docs/threejs-launcher.md#highlights).
  - An earlier game's highlights have the season average but not the hitter's day or the pitch count,
    because those are counted from every play. **Flag play** is off there.
- Select a named moment to pause there. A pitch starts its clock at **Release**.
  A pickoff starts at **Step** and the ball leaves the hand at **Throw**. **Contact**
  uses the precise recorded collision, even when the displayed clock rounds
  to milliseconds. **Replay** starts again from setup.
- Use the **Camera** menu to change angles. **Broadcast** is the default.
  - **Broadcast** mimics MLB television coverage, switching dynamically between real ballpark camera positions as the play unfolds: one fixed center-field camera during the pitch and contact (laid out on a World Baseball Classic broadcast picture: about 130 m from the plate, 11.7 m up and slightly to the left-field side, on a very long lens, so the batter, catcher and umpire stand nearly as large as the pitcher and his whole mound is in view), a fixed high-home press-box camera that pans and zooms smoothly across the field after contact (angled downward on the players, zoomed in after the hit, opening a little for hits and baserunning action, turning quickly to the lead runner on a hit to the outfield with men on base, pulling back to one still, wide shot of the ball, the batter and every runner on his way as an outfielder throws the ball in (or as any throw gets away), closing in as the fielder gathers the ball, staying on the infielder who called for a high fair or foul pop fly instead of tilting up into empty sky, and lingering past the wall on home runs; it stops turning 20° either side of second base, so a ball hit toward a corner moves to the side of the picture instead of staying in the center; a narrow window, such as a phone held upright, turns 5° to 8° farther to show the same corner; only an uncaught foul ball or a throw that gets away is followed farther, up to 65°, into the side seats), base/line cameras for decisive throws, double-play pivots, steals, pickoffs, and tags (each stays on one side of the bag for the whole shot; looking down on first from 13 m above the third-base side so the stretch, bag and runner’s foot are visible together), and brief cuts to the third-base coach's signal.
    Each change of sides uses the next of four cameras: high behind home, the third-base side,
    center field, the first-base side (`CHANGE_CAMERAS`). A camera you picked yourself stays.
    When a new pitcher comes in during an inning, **Broadcast** shows the old one start his walk, the
    bullpen gate as the new one comes through it, and the old one again as he reaches his dugout.
    When a new hitter comes up, **Broadcast** follows him from the on-deck circle to the box. After a
    strikeout it stays with the retiring hitter for his first steps, then cuts to the other
    side of the field to catch the new hitter walking in. On the third out it shows the change of sides.
    On a fly, line drive or ground ball to the outfield, **Broadcast** keeps the ball in view and
    moves in smoothly for the catch or pickup. It aims to show the outfielder as tall as an infielder
    fielding a grounder, then opens up for the throw. It stays wider near the foul lines and when
    it needs room for another fielder or a runner. The camera stays in the press box throughout.
    On a hit to the outfield with men on base, **Broadcast** and **Action cam** turn to the lead
    runner as soon as the ball is down (`runner-watch.js`). The view opens just enough for him, the
    ball and the man who has it. It stays with him until he stops or has crossed the plate, then goes
    to the next man still running. A man who tags up on a caught fly and a man who scores on a ball in
    the infield are shown too. A cut to a base where nobody is put out waits until a scoring runner
    has crossed the plate. In a very narrow window Action cam gives the runner priority over the ball.
    When a runner is on base, a live inset follows his lead during the pitch.
    With several runners on, it shows the one closest to home and labels his
    starting base. The inset moves to the lower right on narrow screens and
    disappears when Broadcast cuts away from the pitch. Pickoffs go straight
    to the base camera. If the note of a saved play, the ratings or the manager's
    box lies where the inset belongs, the inset takes the next free corner.
    A faint white strike-zone border sits over the midpoint of home plate
    during the pitcher/batter confrontation in **Broadcast** only (hidden in
    all other cameras, after contact, and during the change of sides). It
    uses a fixed regulation size that does not vary with batter height: 17 in
    wide (home plate, MLB Official Baseball Rules) and 19.98–39.59 in high
    (27%–53.5% of a standard 6'2" batter, 2026 MLB ABS ratios). Toggle it with
    the **Zone** button next to the Camera menu or the **Z** key.
    A baseball-sized circle marks where each pitch crossed the plate, on the
    same plane as the border. It is red for a strike and blue for a ball, by
    the umpire's call, so a swing, a foul or a ball in play is red wherever it
    was. It stays up until the pitcher starts his motion to the same hitter's
    next pitch. A pitch hit or stopped in front of the plate is
    marked where its line would have crossed. **Zone** and **Z** hide it too
    (`pitch-marker.js`).
  - **Broadcast · 3 Panel** (experimental) keeps the normal pitch picture with nobody on. With runners aboard, it includes second base in the pitch picture and shows first on the left. A runner at third gets a matching inset on the right at the same height. In portrait the bags sit below the picture, with first filling the row when third is empty. Normal Broadcast cuts take over the full screen for fielding and tags. [Camera comparisons and limitations](../docs/broadcast-panels.md).
  - **Action cam** starts 8.5 m (28 ft) behind home plate and about 3.7 m (12 ft) up, in front of the backstop.
    The batter fills more of the lower part of the picture, with a small strip of dirt below the plate
    umpire's shoes. The lens fits first and third base across the picture and keeps the pitcher and
    middle infielders in sight. On an upright phone the camera moves closer and opens the lens wider.
    On extra-wide screens it sits a little lower to keep third below the score box. After contact it
    glides toward the play, moving in for a fly-ball catch and staying wider for hits and runners.
  - **Stands** offers three fixed lower-bowl spectator seats (**Left field side**, **Behind home**, and **Right field side**) positioned inside each ballpark's seating bowl, with the spectator's gaze turning naturally toward live action.
  - **Birds-eye view** holds a static zoomed-out view of the entire field—from the catcher through both foul poles, the outfield wall, and partial center-field bleachers—with relaxed fog and a small glint on a far ball so every player and the ball remain easy to follow.
  - **Straight down, with routes** is the second Birds-eye view (`overhead.js`). The camera looks straight
    down with center field at the top. It shows the infield for the pitch and opens once after contact, just
    enough for the ball, the runners and the men who get the ball. Then it holds still. A line shows where
    each man has been since the release: yellow for fielders, blue for the batter and runners, white for the
    ball. The lines never show what comes next. A ring marks where each man is now. The long lens is hundreds
    of metres up, so a man or a ball in the air stands almost over his true spot. In a wide window the field
    is to the right of the score box.
- **Close play again** (or the **A** key) shows the last close play at a base again at ¼ speed, from the angle
  that shows it best and then from a second side (`close-play.js`). It goes back to the moment, the camera and
  the speed you were at. **Other angle** changes the angle, and **Back to the game** or **A** ends it. Pause and
  the slider work, so you can look at one moment from the best angle.
  - **Which plays.** A tag, or a ball and a runner that get to a base within half a second of each other. There
    are about 6 to 12 in a game. The button waits until the play has been on screen, so it gives nothing away.
    It looks back at most 40 pitches. In the highlights and in a saved play it only uses the play on screen.
  - **Which angle.** It tries 180 places around the base, 9 m away. It keeps the one with the clearest view of
    the ball, the glove, the runner's foot, the fielder's foot and the bag, from 0.3 s before the play to just
    after it. It prefers a view from the side of the runner and the throw, a low lens, and no umpire in the
    front of the picture. The weights are our choice. The place is on the field, away from walls and runners.
  - A flagged moment keeps the angle (`#view=close-1` or `close-2`).
- **Fielder** in **Playback** (or the **C** key) turns a close-up of one fielder on and off, to check how he
  moves (`fielder-camera.js`). It works at any speed and while paused. **Follow the play** shows
  the man about to get the ball and cuts to the next man on a throw. A dive that misses is shown
  until he is up. The list beside the button stays with one position instead. The camera keeps
  one direction while he moves, so any turn you see is his own. Near a wall it takes the nearest
  direction that keeps the wall out of the way for the whole play. Drag the picture to turn around
  him, scroll to zoom and double-click to go back to the first angle. A flagged play keeps the
  close-up and the chosen position, but not the angle you dragged to; the picture shows that.
  Choosing from the Camera menu turns the close-up off.

The seating rows and crossed mowing lines give the moving cameras
fixed background landmarks. Spectators are a static, locally drawn
texture on staggered rows. Soft shadows under the cleats fade as each
foot rises. Park and base dimensions still come from the replay.

The ball is drawn at its true size, 7.4 cm across (OBR 3.01). A soft glint
keeps a distant ball visible. On a large screen its bright centre is about
2.5 pixels across (3 in the Birds-eye views). It fades as the ball comes
closer. A high fly keeps a dark edge longer so it stands out against clouds.
On a phone the glint, trail and shadow shrink with the field, down to a
minimum that depends on how many pixels the browser is drawing.

In flight the ball leaves a short white trail, ball-wide at the ball, narrowing and
fading over the last 0.08 s of the flight (`ball-trail.js`). Every camera
shows it after contact and on throws. Stands and Birds-eye also show it on
the pitch. Action cam and Broadcast do not. A ball in a hand has no trail.
From bat contact until a catch or pickup, a shadow stays directly under
the ball. Its edge sharpens near the ground and softens as the ball rises.
A dark centre keeps pop flies easy to track even in wide shots.

Red stitches turn about the axis saved by Rust. The replay gives the
[initial spin for each flight](../docs/data-formats.md)
in radians per second. The viewer holds that rate until the flight ends,
then uses the next recorded vector. The starting seam placement is
illustrative. The recording has no grip orientation or continuous spin
decay. When spin is missing, including on old saves, the seams stay still
and the close-up disappears. A catch stops the spin even when the
pitch samples continue past the mitt.

A low flight ending on dry dirt or the warning track kicks up dust. A
short scuff follows the first stretch of ground travel after the last hop.
It marks where the ball settles onto the ground. The recording does not
distinguish the exact end of a skid from the start of a roll. When a
ball reverses off the wall, its white streak starts again at the rebound.
These cues use the existing spin boundaries and ball path. They do not
move the ball or change the timing of the play.

## Score box

The box at the top left follows the same broadcast picture (`scoreboard.js`):
a title strip, each club on its color with its runs, the inning
between a top and a bottom arrow, the count, the bases, two outs and the
pitcher's pitch count. Gold marks the live half inning, the outs and the
occupied bases. A white dot follows a runner once he leaves his base. The
pitch count goes up as the ball leaves the hand, leaves out pickoff throws, and
shows a dash in a recording that starts partway through a game. The box keeps
one size whatever the clubs are called: a name too long for its cell is set
smaller, and the other with it. Its lettering ships with the viewer (`fonts/`).

Two lines under the box name the men at work, each on his club's color:

- **Batter** shows his place in the order (1 through 9), last name and position,
  as in **1. ROGERS 2B**, then his batting average and his day so far, such as
  “1-3, HR, 2 RBI”. His day changes when the play ends. The average is his regular season before this game, the same figure as on the
  change-of-sides banner. It shows only in league games and once he has an at-bat this season.
  Exhibition players have no season.
- **Pitcher** shows his last name, pitches thrown directly under the batter’s position,
  and the speed and type of his last pitch, such as
  “81 mph Slider”. They change when the ball reaches the plate or the bat, and stay until his next pitch
  gets there. The count and velocity have separate columns, so a long name cannot hide them.

A pinch hitter takes the same batting slot and shows PH until he takes the field.
The slot comes from the [recorded batter ID](../docs/data-formats.md) on each play.
An unknown slot stays blank. A gold **Replay** tag at the top left of the
box marks a moment that has been on before: a close play shown again, a highlight, or an earlier moment of
a live game. Stepping back through a recording shows no tag.

A recording that starts partway through a game leaves out the batter's day and the pitch count.

**Playback** shows the full matchup with uniform numbers, the next three
hitters of the club at bat and the last play. The
simulator names the hitters with every play (`onDeck`), so a live game has them too.
Over-the-fence home runs show the hitter's full name, distance and exit speed once the ball lands (during
the trot and after), and bang-bang base outs note the close out at the umpire's
call (within 0.15 s). The line names the men: who made an error, what kind and which
bases it gave; who was out on a fielder's choice or on the bases, and who threw to
whom; and whom a runner passed. The game writes it from the scorer's rulings
(`bb_game/src/describe.rs`, `credits.rs`). A man whose family name another player has
gets his first initial. The ball’s speed and angle off the bat are
beside the named moments in Playback. In clips without a score box the pitch details appear there too.

## Weather

Choose **Day** or **Night** in **Playback** under **Picture & sound**. This changes the sky, shadows and stadium lights immediately, even when paused. The moving clouds follow replay time. Weather and ball flight stay the same.

Open **Manager** for the recorded temperature and wind. The game clock
starts at the recorded first pitch and uses the same elapsed time as the
change-of-sides banner. In a recording without Manager, **Picture & sound**
shows conditions and the first pitch time when available. Read left and right from home plate in every camera. “In from
right” means the wind blows from right field toward home. The row adds
rain when present and elevation at 3,000 feet or higher.

Switch to **Game view** to see three flags in left-center. They hang in
calm air and stream downwind in a breeze. Rain and flags move with the
replay clock, so you can pause or rewind them. League replays use the saved
game's conditions. Older recordings without weather omit the row and
effects, even when they include park elevation.

Exhibitions default to 70°F and calm. To try a rainy first inning, run

```sh
npm run export -- 7 --weather-seed 39 --inning 1
npx vite
```

The optional weather seed selects midsummer conditions for the simulation
(day 110). Put `--park 27` before `--weather-seed` to try Denver instead of
the reference park's Boston climate. To try wind out to left in Boston,
use weather seed 380.

## Choose a ballpark

Use a [club park number](../docs/park-visuals.md#30-parks) after the seed.
For example, to watch the first inning at Boston’s Charles Bend Park, run

```sh
npm run export -- 1 --park 0 --inning 1
npx vite
```

The game uses that field and elevation. The viewer draws the fence at the
heights recorded in the replay. The screen behind home, the dugout openings
and the walls down the lines follow the same field. Older recordings with
one fence height or no foul walls keep their original fence or backdrop.
Run `node --test field.test.js park.test.js` to compare the meshes with
replay exports from every club and Cedar Hollow.
Omit `--park` to play at Cedar Hollow. Running `npm run dev` or `npm run build`
exports the default replay again.

Each club's park also shows its own city beyond the outfield, built from
simple shapes in `skyline.js` from the [city notes](../docs/research/city-skylines/README.md).
Loading a recording rebuilds the field, stands, distance markers and skyline
for the recorded home club. Returning from League Hub restores the exhibition
park and paused frame. Hover over the seed or matchup to see the park name.
Cedar Hollow and older recordings have no city.
Seen from behind home at eye level, no landmark goes behind
the score box at the owner's usual window sizes; `node --test skyline.test.js`
checks that for every city from a fixed low camera behind the catcher. How much
of the skyline you see during the pitch in Action cam depends on the shape
of the window. See [City skylines](../docs/park-visuals.md#city-skylines).

League Hub gets the park from the scheduled home club. A saved league
game from before named fields uses Cedar Hollow and its original weather.
Both modes use the same wall geometry exporter.

## Watch an inning

From `threejs/`, export a game and start Vite without regenerating the reel.

```sh
npm run export -- 1 --inning 1
npx vite
```

The first number is the game seed, the second is the inning. Add `top` or
`bottom` for one half, as in `npm run export -- 42 --inning 3 bottom`.
The default is `both`. If the home team never bats in the last inning,
only the top plays. Asking for a half that never happened gives an error.

Press **Play** once. Inning mode follows every pitch and pickoff attempt, pauses briefly for
each result and waits longer between batters. The scoreboard shows ▲ for
the top and ▼ for the bottom, balls–strikes, outs, occupied bases, score
and the matchup. **Replay** restarts the whole selection.

Use the **Play** and **Batter** arrows to jump while playing or paused.
The slider and moment buttons pause within the current play. Pick any
play from the menu to start paused there. Run `npm run dev` to return
to the six-play reel.

**Coach** pauses on the third-base coach’s signal. In Broadcast the shot includes
the approaching runner. Two hands up means stop. A circling arm sends him home.
The caption gives the runner’s choice on that look. He may disagree or get
another look later.

**Coach at first** pauses on the first-base coach's sign. He gives one as the batter comes to the
45-foot mark, on a ball that goes through on the third-base side of the shortstop. Two arms
up mean round first and find the ball. One arm in circles, with the other hand pointing to
second, means go for second. He keeps his arms down when the batter should run through the
bag. The caption adds what the batter does once he is at first. He decides that by his own look, so
he may go on when he was only told to round the bag (`firstSign` in the replay JSON).

**Receive** or **Touch** marks the play at second, while
**Slide** shows the heel arriving after the force. Step between them to see
the fielder clear the line. A throw to first depends on the time left.

Fielders turn no farther round than a play needs. A man taking slow steps
under a fly faces the ball, and his turns over the whole play are chosen
together so that small ones do not add up to a full circle (`watchBall` in
`motion.js`, checked by `keep-sight.test.js`).
No infielder or outfielder turns, or lifts a foot from a set stance, for the
play until the ball is hit. The umpires and the cameras wait too
(`first-look.test.js` draws each batted ball with and without what follows
contact and compares the two).

Run `npm run export -- 7855 --whole-game` and then `npx vite` for the
current simulation of the [two examples](../docs/calibration/2026-12-19-slide-and-coach.md).
The replay JSON carries separate `go` and `runnerGo` choices in `homeDecisions`.
An optional `pivotSlide` identifies the runner, fielder, touch and finish.
A play's `slides` list holds each slide into second, third or home that the simulation
made (runner, base, start, touch, end, and when he is up). At home he slides on over
the plate to the point `to`, gets up there and walks to his dugout. The recording says
if he goes in head first (`headFirst`), and his track has how far he slides or steps past
second or third (`spot`) before he comes back. The viewer gives each man a leading leg and
a way to lie back of his own (`slidingForm` in `profiles.js`, `slide-choice.js`):

- feet first on his own leading leg, left or right. As he drops, he lifts that
  heel clear of the dirt and reaches forward with the opposite arm for balance.
  Out on the way in, he slides on until his recorded path stops (`slidesOut`).
- head first, for about 30% of the men at second, 48% at third and 38% at home.
  His hand is on the base at the recorded touch. Then he gets to his hands and
  knees and stands up, about 1.75 s after he stops.
- round a tag. When a man at the base has the ball, or gets it within 0.35 s, a
  head-first runner goes by on the far side of the base and reaches back with
  the near hand. At home he does this for a man in his way without the ball too.

A man who goes on to the next base at once slides feet first, because he gets up
faster. Sources and what is not from a source: [MOTION-REFERENCES.md](MOTION-REFERENCES.md#head-first-feet-first-and-round-a-tag-239).
A runner with nothing on him brakes onto the bag on his feet. A late slide that
starts less than 1.5 m from the bag is drawn on his feet.
**At first base (#246).** A hitter who is out at first runs through the base, as if he
was safe. If the ball beats him by more than a step he slows down a little on the
way. Only a man about 1.6 s or more from the base when the ball gets there turns off
before it. If a fielder still stands on the base, the hitter goes by in foul ground
(`runner-finish.js`). A man who goes round a base, or swings out to round first and
then runs through it, does so on a curve. The recording turns him on the base in one
step (`bag-turn.js`). A man who ran through first and walks back slows down over his
last steps and stops on the base (`base-stop.js`). The runs, outs and calls are the
recording's. Sources: [MOTION-REFERENCES.md](MOTION-REFERENCES.md#through-first-and-round-a-base-246).

For inning and full-game replays the viewer also carries moving runners through
recorded outs. On a relay from second to first, a runner within 1.6 seconds
of second can finish feet first even when the force came too early to affect
the throw. These extra steps and slides leave the calls and throw times intact.

Pickoff attempts have their own menu entries and leave pitch numbers alone.
Try `npm run export -- 75 --inning 1 top` to watch the runner dive back to first
before pitch 11. His hand lands on the bag 68 ms before the tag and stays
there through the call. He draws one knee underneath him and plants a cleat
on the bag before lifting his hand. The first baseman brings the closed mitt down
onto the jersey sleeve of the runner’s reaching arm, from above and the
bag side. The mitt lies across the arm the same way on every tag, web
down, wherever the first baseman’s shoulder is: only his wrist turns to
suit. How far off the arm the pocket stops follows the runner’s build.
Select **Tag** to see the leather meet his arm. The same batter faces
the next pitch.
In `npm run export -- 98 --inning 6 bottom`, the pickoff is the third out.
The next pitch belongs to the seventh.

### How the catcher works

`catcher.js` draws the catcher from his setup until the ball is thrown back
or hit. All its numbers are in `CATCHER` at the top of that file.

**Stance.** With nobody on and fewer than two strikes, three catchers in four
receive with the glove-side knee on the dirt. The choice comes from the
player's id, so he does the same thing in every game. The others sit in a low
squat with their feet about 48 cm apart. A man on base or two strikes brings
every catcher up into the ready crouch: hips about 9 cm (4 in) higher than the
low squat, feet about 60 cm apart, and the throwing foot 12 cm behind the
other.

[MLB.com, July 2025](https://www.mlb.com/news/explaining-the-one-knee-down-catching-stance)
counted 96% of pitches received on one knee in June 2025. Coming off the knee
with men on is Nathan's decision of December 23, 2026 (#639). It replaces his
decision of the day before.

While the pitcher gets ready he re-sets his feet: two to five short steps
of 3 to 7 cm, one foot at a time. Each pitch has its own steps, and the same
pitch always shows the same ones. The feet stop 1.27 s before release,
before the pitcher lifts his leg. A knee on the dirt stays where it is.
Catchers vary in crouch depth, foot spacing and how high they draw back
the throwing hand. League players keep their style across teams.

**Sign.** At the start of every pitch and pickoff throw he looks down and
presses the keypad on his glove forearm with his bare hand, and the pitcher
nods (`signs.js`, #233). Since 2022 big-league catchers may call pitches this way
instead of with their fingers
([MLB.com](https://www.mlb.com/news/pitchcom-approved-for-use-in-2022-regular-season)).
The nod is over before the pitcher moves. With the bases empty the pitcher
shakes his head about once in 15 pitches, and the catcher calls another pitch.
That adds 0.86 s. The game does not record signs. The times and the share are
estimates.

**Bare hand.** It is a fist with the thumb folded in, put away behind his
throwing-side shin guard in every stance, men on or not (Nathan, December 23,
2026). It stays there until he has held the catch, then comes to the ball. On
a steal it comes up from 0.65 to 0.25 s before the catch, so it is waiting
behind the mitt when he lunges for the ball. On a block it covers the back of the mitt. The arm goes
around his legs, never through them.

**Mitt.** The catcher sets a target and reacts to the incoming pitch.
The mitt follows his hand as he leans or drops to block. Older replays
omit the called location. The viewer's estimate of the target is for
display only. Check the pocket against the flight, including pitches
the catcher misses. The fingers point up
on high pitches and lie across his body, thumb underneath, on low ones. His
elbow comes up and out as they do.

**Very low balls.** He turns the mitt over, palm up with the fingers down,
only when nobody could call the pitch a strike: it missed the zone by more
than 10 cm (4 in), low or low and to the side, and reaches the mitt under
34 cm (13½ in) off the dirt. That is about one received pitch in six. A ball
on his glove side is met with the fingers out and the thumb on top. The hand
rolls over like a handshake with the elbow coming in behind it, so the wrist
never bends more than 40 degrees sideways. He doesn't frame these
([Wahl](https://wellcoachedbaseball.com/catching/2017/8/19/receiving),
[Hucks](https://thediamondprospects.com/cc-huckscs2/); #637, #638).

| What he does | When |
| --- | --- |
| Sways over planted feet, up to 17 cm (7 in) | The ball crosses the front of the plate over it, or up to 10 cm (4 in) off the side |
| Steps with the near foot, 10 to 34 cm (4 to 13 in), from 0.10 to 0.30 s after release | It crosses more than 10 cm (4 in) off the side |
| Blocks | It lands before it reaches him, or would reach the mitt under 13 cm (5 in) off the dirt. He starts down 0.25 s before the ball arrives |
| Frames in full | It crosses from 2 cm (1 in) inside the edge of the zone to 10 cm (4 in) outside |
| Frames less, fading to nothing | Out to 9 cm (3½ in) inside or 16 cm (6 in) outside |

**Framing.** On the sides the mitt starts a little outside the ball and
carries it at most 4.5 cm (1.8 in) toward the zone in 0.08 s. The pocket turns
in up to 10 degrees at the corners. A high pitch comes down by a third as much
and never drifts up.

A low pitch gets more, so it can be seen from the **Broadcast** camera (#640).
The mitt is 10 cm (4 in) under the ball 0.15 s before the catch. It comes up
through the ball without stopping and lifts it up to 10 cm (4 in) in 0.14 s,
but never more than 3 cm above the bottom of the zone. The wrist hinges up by
up to 22 degrees. Real catchers get the glove low first and push up through
the ball ([NBC Sports Chicago](https://www.nbcsportschicago.com/mlb/chicago-cubs/film-study-framing-raised-contreras-into-gold-glove-contention/161142/),
[FanGraphs](https://blogs.fangraphs.com/william-contreras-defense-has-done-a-complete-180/)).
No source gave a distance, so the 10 cm was judged by eye.

Then the mitt, head and shoulders hold still for 0.33 s. After that he
straightens up and brings the ball to his chest and his bare hand to it. That
takes 0.26 s from behind the mitt and 0.38 s from behind the shin guard. Many recordings of a
taken pitch end before that, so the viewer lets the catcher finish while
everyone else waits.

**Throw back.** After a taken pitch or a swing and a miss he comes up on his knees
and throws the ball back to the pitcher with a short, easy arm, then goes down into his
stance for the next pitch (`return-throw.js`, `knee-throw.js`, #191, #234). About half
of the catchers go down on both knees. The others keep the knee on the throwing side
up. Each man always does it his own way. The pitcher steps back, takes the
ball and gets into his own setup. The hitter brings the bat back and steps back into his stance.
It leaves the catcher's hand about 1.6 s after the catch at 21 m/s (47 mph) and arrives
about 0.9 s later. He stays on his knees until the pitcher has it. His motion and its
times come from [film](./MOTION-REFERENCES.md#the-throw-back-to-the-pitcher). The speed of
the ball and the pitcher's and hitter's times are estimates, in `RETURN` at the top of the file. With nobody on, the next pitch waits for the throw,
about 1.5 s longer than before. With men on, it fits in the time the runners
take to go back. He throws it back too when he lets a man steal without a
throw. There is no throw back after a third out, a ball in the dirt or a hit
batter. After a steal that he threw on, it comes back from the base (below).
The recording is unchanged.

**Pop-ups.** He takes his mask off for a ball that stays up for at least
2.6 s and comes down within 25 m (82 ft) of the plate (`mask.js`, #233). His
bare hand is at the mask 0.95 to 1.25 s after contact. He throws it to his
side 0.4 s later as he runs, and his helmet stays on. The mask lies where it
falls until the next pitch. He keeps it on when the ball would reach him
less than 0.9 s after that. The times come from
[game clips](./MOTION-REFERENCES.md#the-catchers-mask-and-signs-233).

**Foul tips and dropped third strikes.** He catches a foul tip like any other
pitch and throws it back. The game does not make foul tips yet (#353). On an
uncaught third strike he blocks the ball, picks it up and throws to first.

**Blocking.** Both knees go down, the mitt closes the gap between them with
the bare hand behind it, the shoulders round and the chin tucks. The sim
stops a pitch where it lands. The viewer adds the hop into the catcher and
the ball dying in front of him. It changes nothing in the game.

**Pitches that get away (#491).** The game plays these itself: `pitch.loose`
holds the time `at` which the ball leaves him, `byHim` if it went by, and the
time to `go` after it. For a ball in the dirt he slides over behind it onto one
knee, with the leg that pushed him stretched out (`CATCHER.slideTime`). He
looks for the ball, stays down until `go`, starts bent low (`chaseLow`) and
runs round the hitter (`loose-pitch.js`). The hitter backs out of the box with
his bat (`stepAside` in `hitter-walk.js`), after the catcher if he runs past.
**Broadcast** goes from the center-field view to the high view one second after
the ball is loose. Made after MLB's game clips of 2024.

On a steal, **Broadcast** cuts from the catcher’s throw to the play at the
base, and **Action cam** glides smoothly along the infield toward the tag. The ball stays in the catcher’s glove until his
throwing hand takes it, then follows that hand until release. Select
**Tag** to pause when the glove touches the runner.
The tag remains visible even when the runner beats it (seed 150, inning 1, play 21).
The game records who made the tag, who was tagged and when. The viewer
animates the glove and ball together between the catch and the tag,
including on a rundown. On a long tag the fielder steps toward the
runner and leans over his lead foot. Try seed 3, inning 4, play index 117, or seed 219,
inning 1, pitch 17 (index 16).

**A steal from start to finish** (#243). The runner stands still in his lead.
When he goes, he turns on his right foot, the left foot crosses over it, and he
stays low for his first steps (`jump` in `gait.js`). The base umpire calls him
safe or out just after the touch and the tag, not before. Then the play goes on
until the runner is on his feet (`steal-finish.js`). The man who made the tag
throws the ball to the pitcher, who has turned around for it. A runner who is
out walks toward his dugout. After the third out both teams go in at once, in a live game too. The
next pitch waits for all this, about 3 s after most steals. If nobody throws
(defensive indifference) the runner slows down and goes in standing up. The
times after the tag are estimates, in `TOSS` at the top of the file.

For steals of second or third the viewer recognizes the final glide in
the recorded route. The game decides if he goes in head first (`headFirst` in
the export), because that takes a different time. Even when the tag beats him,
his hand or heel slides on to the bag before he gets up. The viewer finishes
the glide at the same speed and keeps the recorded tag time and call.
The man who covers the bag (`steal-cover.js`):

- moves toward it square to the hitter with both hands in front of him, and
  sprints once the pitch has gone by. He slows down over his last steps, so
  he comes to rest up to a third of a second after the recorded arrival.
- straddles the bag, low, with his chest to the throw and his glove up as a
  target. At third he turns toward the mound, which keeps his feet out of the
  runner's path there.
- leaves the straddle only for a throw he cannot reach from it, then comes
  back to the bag. He goes in shuffle steps, two with each foot if it is more
  than about a yard, and starts once he can see where the throw is going.
- puts the glove down at the front edge with its back to the runner. A runner
  who is out slides his shoe or his hand into it. If the runner is on the bag
  before the tag, the glove comes down on his shin, or on his arm if he came
  head first. Then he lifts it away.

His route, the catch and the tag time are the game's. The game has him at up
to 5.5 m/s before the pitch arrives, so his approach is quicker than a real
shuffle. A dive back on a pickoff keeps its own motion.

When a new pitcher comes in during an inning (`pitching-change.js`), the recording
only has the old one in one pitch and the new one in the next. The viewer adds the
break between them, about 27 s long; **Enter** skips it. The old pitcher walks to his
dugout with his own number, build and glove hand. The new one jogs in from the bullpen
through a gate in the fence (`pen-gate.js`): visitors use the one in left field, the
home club the one in right. The others go to their places for the next pitch, the new
hitter waits on deck, and nobody walks through anybody. A banner names both pitchers.
The walk needs player ids, so a very old recording goes straight on to the next pitch,
and so do the highlights. The speeds (`PITCHER_WALK_MPS`, `RELIEVER_JOG_MPS`) are
estimates. Warm-up pitches and the manager's walk to the mound are not shown. A new
fielder or a pinch runner who comes in without a new pitcher still appears at the next
pitch.

**The next hitter** (`hitter-walk.js`, #235). The recording has a hitter only in the box.
The viewer adds the rest:

- The man who hits next waits in the on-deck circle with both hands on his bat and his eyes
  on the ball. Each park draws two 5-foot beveled rubber/turf mats in the home club's colors
  and monogram (`on-deck.js`, part of #929), positioned 37 ft from home and capped at 33 ft
  off the foul line on wide parks (`dugouts.js`). Flat warm-up gear (a weighted bat, batting
  doughnut, bat sleeve, pine tar rag, and rosin bag) sits just off the dugout edge of the
  batting team's circle only; both sides clear while teams change sides. He gets out of the
  circle if the play comes to him. The pitches that follow tell who he is. At the end of a
  half, or in a live game, the batting order does.
- When it is his turn he takes the bat in his bottom hand, barrel low and ahead of him, and
  walks to the plate by a way that is clear of the others. He has the barrel up in front of his
  chest before he is near the catcher. Then he sets his back foot, his front foot and his grip,
  and ends in the stance in which the next pitch starts. The bat keeps clear of his legs and
  of the catcher all the way (`bat-hold.js`).
- After a strikeout the hitter brings his bat back, stands a moment and walks slowly to his
  dugout with it. After the third out he walks a little faster.

The break is about 10 s long, and the cue is **Next hitter**; **Enter** skips it. It is there
only when the viewer shows every pitch, not in the highlights. After ball four or a strikeout he
starts as soon as the box is empty. The walk needs player ids. No source gave the speeds
(`WALK_UP_MPS`, `STRUCK_OUT_MPS`) and times: they are estimates. In a view that is not
**Broadcast**, the others stand up straight from the end of the play when the break starts,
and a man who has not reached his dugout is gone when the next pitch starts. A bat that was
dropped stays on the ground until then.

On every other tag (`body-tag.js`), a runner caught between bases, coming home
or sliding in on a ball in play, the glove stops where it meets the drawn
runner: his trunk if he is up, the nearest leg if he is down. It gives with him
for up to 0.3 s while he is in reach, and his body and arms push it aside if
they come through it. Then the fielder lifts it in front of his shoulder to
show the umpire the ball. With a throw still to make he takes it straight off.
He and the runner keep moving for this after a short recording ends, except
at the end of a half inning, when the change of sides starts at once.
The hold and the lift are the viewer's; the recording has only the time of the
tag.
If the runner slides and the throw is low, or there is time, the fielder goes down on his
glove-side knee for it (`low-tag.js`). The glove rides up the leg that slides in under it, and the
runner takes him along, up on both knees with an arm round him. If the throw takes him away from
the runner's way, he steps out to it low and comes down on that knee with the tag. On a steal he goes down on the other one.

The game lets the two men run through each other, because it only knows how near
they are. In the viewer's copy the fielder steps out of the runner's lane as he
reaches for him, by up to a metre, so that their bodies pass side by side and do
not end inside each other (`tag-room.js`, #244). He is on his recorded spot when he
takes the ball, throws it or touches a base. With less than about 0.4 s between the
catch and the tag there is no time for all of the step, and they can still brush.
A man who tags a base stealer keeps the straddle of the bag and then steps off (`steal-cover.js`), and dives back have their own step (`bag-room.js`).

A fielder who runs after a runner caught between two bases, and then throws, holds
the ball up beside his ear in his bare hand until the throw (`chase.js`, #244).
The hand stays clear above the shoulder when he runs bent over.

An uncaught foul ends the play. A caught foul fly stays live for runners
to tag up. **First step** follows the final fair or foul ruling, even when
the ball rolls across the line.

The simulator sends the hitter and the runners on until the foul is called. In the
viewer's copy they see it sooner (`foul-read.js`, #248). When the ball is well outside
the line, a hitter who can tell in the first 0.8 s stays at the plate. He brings his bat
back, turns to the ball with the bat down in one hand, and gets set for the next pitch
(`foulWait` in `hitter-walk.js`). If he can tell only later, he slows down and
walks back. The runners stop and go back to their bases, at a run under a high foul with
less than two outs. Fielders who come past the plate go round him. A ball near the line is
run out as recorded. On a foul that is caught the runners tag up as recorded.

The game supplies the bat and ball tracks. The viewer adds a catch cue
only when an ordinary pitch reaches glove depth. A pitch that hits the
batter disappears at his depth or the last incoming sample. The replay
skips any recorded steal on that dead ball. The scoreboard keeps the
game’s count, outs and bases so they match the next pitch. It flags the
conflict on older recordings. The current rules cancel the steal even
when the pitch counts as a swinging strike.
A pitch that lands short of the catcher hops into him and dies in front.
To check the export against the game log, run
`cargo test -p bb_game --example three_replay` from `sim/`.

## Tuning player motion

Edit `motionConfig` in [kinetics.js](./kinetics.js) and reload the viewer.
Watch a throw at ¼× speed, then step backward through release to see the
same hand and foot positions on each pass.

| Setting | Default | Effect |
| --- | ---: | --- |
| `stiffness` | 100 | Higher values bring the hands toward the next pose faster. |
| `damping` | 20 | Controls how quickly the spring settles. Critical damping is twice the square root of stiffness. |
| `phaseLagMs` | 60 | Sets the timing between the belt and upper body. Short steps compress the delay. The hand still meets the recorded release. |
| `leanFactor` | 1 | Scales the extra lean into a start, cut or pitching stride. Zero keeps the underlying stance and running lean. |

The viewer samples a spring from replay time and uses smoothstep to finish
at each fixed deadline. The wrist and shoulder turn along quaternion arcs.
In open running, the distance covered between footfalls drives stride
progress. Over a bag or into a stop, the planned landing takes priority.
The legs bend to reach the planted studs as the hips turn above them.
As a runner reaches full speed, the chest rises out of the drive, the
elbow draws behind the ribs and the hand follows it past the hip. Fielders
keep a shorter delay so the glove is ready when they reach the ball.
At ¼×, follow one cleat from toe-off to the next landing. The heel
folds up behind the runner, the knee drives forward, then the shin
unfolds and the toes come up. The extra lift fades on short steps,
side shuffles and steps over the bag.

The body motion of a man who runs or fields a ball comes from three tables,
not from separate corrections:

- [stride.js](./stride.js): the angles of the legs, trunk and arms through one
  step, for a walk, a jog and a sprint. The walk and the jog are averages of
  motion capture (credit in [ASSETS.md](./ASSETS.md)). `gait.js` plans the
  footprints and the time of each step, and these tables fill in the rest.
- [fielding-body.js](./fielding-body.js): his hips and trunk through one play,
  down to the ball, up over the back leg and through the throw. He
  bends from the waist over long legs, and his face stays up. In a hurry he
  throws while he is still bent.
- `gait.js` also leans a man into a curve from the shoe up: his legs, belt and
  chest tip together. His hip joints are as far apart as a real man's
  (`HIP_HALF` in `legs.js`) and his shoes land near one line. See
  [the lean](./MOTION-REFERENCES.md#leaning-into-a-turn) and
  [the legs](./MOTION-REFERENCES.md#how-close-the-legs-pass).
- [throw-arm.js](./throw-arm.js): the angles of the throwing arm from the glove
  to the follow-through. The hand is on the recorded ball at the release. An
  outfielder takes his arm long and straight back first, an infielder keeps it
  short, and a catcher takes the ball straight to his ear. For a release from
  lower down the arm drops, and `fielding-body.js` bends him at the hips.
- `footwork.js` plans the feet of a man at a base. On a long stretch the front
  foot is down early, the back leg is straight at the catch and the glove goes
  out last (`arm-slot.test.js` checks this and the low throws). How deep he goes
  depends on the throw, but his chest stays above his hips (`HEAD_UP` in
  `defense.js`). After a long one his chest comes up first, over both feet, and
  then the back foot leaves the bag (`comesUp`).

Poses are worked out on level ground. A pitcher who fields a ball on the mound
sees it lower by the height of the mound under him (`on-the-mound.js`), so that
his glove is on the ball once the picture lifts him. A man who throws with his
back to the outfield wall uses a short arm (`wall-room.js`).

`steady-motion.test.js` counts the jerks in every ball in play of two games: a
joint that changes its speed too much from one picture to the next. Run it after
each change to these files. A frame-by-frame row of pictures shows what the count
does not. Sources are in [MOTION-REFERENCES.md](./MOTION-REFERENCES.md).

## Swing and first steps

Every hitter picks up his front foot before the pitcher lets go and has it
down again before he swings, on a take as on a swing (`batting-form.js`,
#231). Some kick high, some only step. Each has his own stance, stride and
finish, drawn from his player ID (`hittingForm` in `profiles.js`).
Watch the rear heel turn up as the front leg braces. The hips start to
open before the chest. He looks down at the ball through contact. The bottom
hand holds the bat until its last sample. About 4 hitters in 10 take the top
hand off once the bat has come round. The others keep both hands on it. A
hitter who runs then lets go with his top hand, if it is still there. His bottom hand brings
the bat down to his side for a step or two (`bat-carry.js`, 0.42 s, an
estimate) and opens, and the bat falls behind him. On a walk or hit-by-pitch
both hands bring the bat down in front of his belt. The top hand lets go, and
the bottom hand swings the bat low and tosses it underhand toward his own
dugout for the bat boy (`bat-toss.js`). It turns end over end, lands 3 to 5 m
from him and slides to a stop. His hand stops low or floats up beside his face,
drawn from his player ID. On a hit-by-pitch the batter flinches,
pulls away from the plate, turns his back toward the incoming ball and
reacts to the height of the hit (ducking on a high pitch, turning on a
mid-body hit, glancing down on a low hit) while keeping his hands on the bat
until he starts for first, and the ball glances off or drops onto the dirt
and rolls to a stop (following any recorded post-impact path when present,
`hbp.js`).
The top hand folds back toward the ribs as the rear leg comes through.
Use **Batter** at ¼× to watch the hitter leave the box and run down the line.

| Moment in the Sullivan clip | Seconds from release | What to look for |
| --- | ---: | --- |
| Setup | −3.200 | The catcher shows a target as the hitter waggles the barrel. |
| Release | 0.000 | The throwing hand meets the first recorded ball position. |
| Contact | 0.44549 | Both batting gloves still hold the recorded handle. |
| Last bat sample | 0.78135 | The top hand lets go. The bottom hand brings the bat down to his side. |
| First step | 0.91135 | The back foot has passed the front foot and lands. |
| Bat dropped | 1.20135 | The bottom hand opens and the bat falls behind him. |
| Pickup | 2.17882 | The second baseman lowers the glove with the bare hand close by. |
| Throw | 3.07882 | The throwing hand reaches the recorded release point. |
| Receive | 3.69549 | The first baseman strides toward the throw, keeping his back cleat flat on the bag. |

## Running the bases

On a short foul the replay can stop during the first step out of the box.
The back foot lands outside the planted front shoe even when the recording
ends before the second step.

Use **Batter** on seed 1, inning 2, play 38 to see the hitter round first
and brake at second. Try **Lead runner** on seed 28, play 34 to follow a
runner home from first on a double. On seed 1, play 33, the
hitter runs through first, slows and walks back. When rounding a base,
the runner adjusts nearby steps to plant the inside cleat on the bag.
That adjustment ends before the next turn. Each landing leaves room
for the other shoe, and the swinging foot passes outside the hip on a
reversal. A trot can cut across a corner between two recorded positions.
The runner adjusts nearby landings even for a half-step correction, then
resumes the original rhythm.

**Current playback limitation.** When a recorded runner falls short of a credited
advance, [approachTrack](tracks.js) can bend the last nine metres of the displayed
route toward the bag. **Lead runner** follows that adjusted route. A foot on the
bag in this view cannot prove a touch in Rust. For [new physical recordings](../PLAN.md#14-roadmap),
use the recorded route and contacts even with the score hidden.

The recording stops a man dead when he reaches a base he is not going past.
In the viewer's copy, a hitter who gets to first with his fly still in the air
slows down over his last few steps and gets there a little later
(`base-stop.js`). He keeps to his path and to the time he next moves. If the
recording of him ends there, he finishes his stop on the bag. If a foul ends the
play as he gets there, he runs over the bag, slows down and walks back. A
runner who has to beat the ball to the base is left alone. A runner from third
who gets home while a foul is still in the air slows down on his way to the
plate (#247).

A runner who stops on a base comes onto it with one foot. That foot stays where
it came down, and the other one steps up beside it (`keepBase` in `gait.js`,
#247). If he then turns to tag up or goes back to his lead, he moves his feet.

A runner who dives back to his base on a ball in play is recorded in
`divesBack`. He is drawn like a runner who dives back on a pickoff: laid out,
hand on the bag, then up over it.
The hitter dives and slides like any other runner (`hitterIntoBase` in
`defense.js`), also after his own hit.

After a steal the runner gets up on the base, where the recording has the fielder too (#1024).
The man who tagged him steps back off the runner's path as soon as the tag is made, to the
side he has his back to (`OFF_PATH` in `steal-cover.js`). With no tag he steps to an open side
of the base, like the man at a dive back below. A man without the ball who waits beside a base
stands 0.95 m from a runner who stops there (`restsNear` in `footwork.js`).

**Replay spacing workaround.** Some recordings put the covering fielder
and runner on the same spot. These adjustments describe playback only.
They cannot establish a tag, a catch or a base touch in the simulation.
In the viewer's copy the fielder leaves the bag to a runner who dives back
(`bag-room.js`): he steps to an open side of it, past the bag from the runner if
he can, and faces the ball. He takes a throw there if it is in reach, and
`bag-room.js` counts the steps he takes to get behind that ball when it picks
his spot. If he takes it right over the runner, the runner keeps his hand on the
bag until the fielder has straightened up. On a late throw the replay may end
while he is still down. He always leaves in time for his next advance. `bag-room.js` keeps
the fielder within about 1.45 m of where the recording has him: if he has to
leave, he is off sooner. It then checks the two bodies as they are drawn. If they
touch, he gives way by a little at that moment. If that is not enough it tries
other spots and lets the runner get up later. It guesses
from the first drawing which five to try. If the bodies still overlap, it tests
a few small changes in footing with the best timing it found. That can
still take a quarter of a second, so `room-ahead.js` has a worker do it for the
whole game as it loads. The page does it itself if the answer isn't there yet.
He is on
his recorded spot for a tag, a force or a throw he cannot reach from beside the
bag. After a tag on a man who dived back he stands up and steps off
(`afterTag`). How far and how fast he steps are our choices.

The recording ends when the play is over, often with men still on the run.
`ease-down.js` adds to the viewer's copy: fielders and runners brake over a few
steps (4.5 m/s² if nobody is in the way, up to 2 s) before the teams change
sides or the next pitch. After a foul there are three seconds (`FOUL_BREAK_S`):
the ball falls, hops and rolls on, the umpire keeps his arms up, and the batter
and runners turn and walk back, or jog if they are more than four metres away. The braking and the ball's hops are estimates.
`play.recordedEnd` is when the recording stopped. The simulator's part of every
route is unchanged, but for one sample. A recording that ends between two samples
repeats the last place of everyone, so men on the run seemed to stop for a moment.
`keepRunning` leaves that sample out (#247).
A fielder who takes the ball to a base himself, as a first baseman does on a ground
ball, steps on it with one foot and runs on over it for a few steps (`stepsOn`).
A pitcher who covers first steps on the base with the ball, walks on, lets his arms come
down and comes round to the infield (`past`, `ROUND`, `WALKS_ON`). He runs with his hips along his
way while he takes the toss, bent over the ball with both hands at his chest, and looks
down for the base (`tossOnTheWay`, `ON_THE_WAY`, `TOSS_BEHIND`).

When the play is over each fielder brings his feet under him, stands up and lets his arms
hang (`at-ease.js`). If the next play is known he turns to his place, or to his dugout after
the third out, with a step or two and walks there from the body the play left him in, also
while the last runner still slows down. A man with the ball waits for the end of the play.
Before the next pitch he takes up the pose in which that pitch begins, so that no fielder
jumps from one play to the next. The times are estimates. `at-ease.test.js` checks the pose,
the speed of his joints as he sets off, and both ends of the break.

The recording stops a man who scores on home plate. `scorer-finish.js` carries
the viewer's copy on: he runs through the plate, brakes to a walk and goes to
his own dugout. The home club turns toward first base. The visitors walk in a
long arc behind the plate umpire toward third. The route keeps clear of the
umpire, the catcher and the other runners, and goes on through the pause before
the next batter. A tag at the plate comes first. The cameras, the calls and the
score box still use the recorded route.

A caught fly ends the recorded route of its batter wherever he is. He stood there
until the next pitch, and a runner who went back to first ran through him.
`fly-out-walk.js` carries him on: he keeps his run for a moment, jogs, then
walks to his own dugout. In MLB clips the batter meets that runner on the
outfield side, so he goes on past first before he turns, but no more than 4.5 m
into the outfield if there is another way. A batter who had stopped may let the
runner go by first. After the third out both clubs leave together instead.
If only the bevel of a cleat would catch the wall, the runner plants it
farther onto the rounded shoulder. A shoe swinging back across the bag
from outside still lifts to clear it, even when the toe points down.
On a restart, the runner leaves room
for the swinging toes to pass the supporting cleat. A supporting foot beside
the bag stays on the dirt.

A force out can end the recorded route a step or two short of first.
The viewer continues from the last recorded speed. In a close race the
hitter runs through first before easing off. With time to spare he
shortens his steps sooner and veers into foul ground. His arms settle
after his hips slow. The extension leaves the call and replay unchanged.
On a set catch the first baseman holds the bag through the force,
lets the glove give and steps off toward his planted foot. He looks
back toward the mound before his chest turns. A carry or relay follows
the next recorded play instead.

Walkers roll from heel to toe. Sprinters load the front studs and lift
the trailing heel as the opposite arm comes through. The knee bends under
load and the hips counter the shoulders. Cadence, arm drive and lean
respond to speed and acceleration. A runner shuffling off the bag staggers
his feet to keep the cleats apart. Reverse seeks use the same footprints.

A man at a steady jog takes long steps, about 0.35 s apart. Quick steps are for
speeding up, braking, turning and running flat out. `steadyBeat` in `gait.js`
has the measured step rates.

Once the ball is hit, `eyes.js` plans where each man looks for the whole play.
A runner looks where he is going and glances at the ball, about half a second
at a time. The hitter peeks on his third step out of the box. Over the last
4.5 m he looks at the bag. With the ball behind him, a runner on his way to
third looks at the third-base coach. No head turns more than about 80° from
the chest.

A runner at full speed carries his chest about 20° ahead of his hips. He
leans more while he is gaining speed, up to about 40° out of the box, and
leans back as he brakes into a base. His legs open from front to back. The
foot that has pushed trails behind the hips as its heel comes up. The knee
then drives forward, not up, and the foot reaches out ahead before it
comes back to land. Watch the batter on 9 from 3 s in **Broadcast** at ¼×.

A leg is never drawn longer than it is. Where a recorded shuffle or a
late push would need a longer leg, as on a wide lead off first, the foot
leaves the ground sooner. A walking leg may land up to 5% long. A pitcher's
delivery and a first baseman's stretch are separate motions and are not
held to this yet.

The feet push the player along. At speed a foot stays down while the hips
travel about a metre over it, and it leaves behind the runner with the
heel up and the leg nearly straight. A player gaining speed lands each
foot farther back, under his hips, and pushes longer. A player slowing
down lands ahead of them. The amount follows the gain or loss of speed in
the recording. A shoe that is moving is off the ground: its sole stays
clear of the dirt from the print it leaves to the print it lands on, so a
runner taking his lead lifts each foot through the shuffle. Use **Lead
runner** at ¼× on any pitch with a man on first. The
[motion notes](./MOTION-REFERENCES.md#feet-on-the-ground) list the footage.

A runner on base holds his lead in a low, wide stance with his chest to
the infield, his arms hanging in front of his thighs and his eyes on the
pitcher. Each base has its own look: lowest and square from first, taller
and turned toward home from second, turned partly down the line from
third. From second he first looks over his shoulder for the shortstop. He
stays on the bag while the pitcher looks in for the sign and comes set, and
walks out only once the pitcher has stopped. How far he goes is his own
choice in the game: a close, normal or big lead, from his speed, his nerve,
the outs and the score. From third both shoes stay in foul ground. As
the pitch is thrown he side-steps toward the next base without bouncing or
crossing his feet, and his front foot lands as the pitch arrives. On a
take or a swing and miss, a runner coming back toward his base rises out
of the crouch, sometimes nearly upright. He glances back, lets his arms
swing and shifts his weight with each step, keeping his chest toward the
infield. His feet can trace a slight arc either way along the recorded
route. How tall he stands and where he steps vary by runner and pitch.
He settles back into his original lead as he stops.

After a pitch that nobody hits, a runner comes back a step or two sideways, turns,
walks to his base and stands on it (`back-to-base.js`). The next pitch waits for
him, about 2.4 seconds with a runner on.

Before each pitch the fielders wait, each in his own way: hands on his knees, at ease,
or with the bare hand in the glove (`prep-step.js`). As the pitcher starts home they bend at
the hips, and some infielders sit right down first. As his arm comes forward they take a short
step with the foot of the throwing arm and hop into a wide stance, which they land in just
before the ball gets to the bat. When nobody hits it they come up and step back to where they
wait for the next one. Some infielders stay tall with their hands at the belt. A
man's habits stay with him. Nothing in it depends on where the ball goes. The first baseman
who holds a runner, and a man on his way to a base, have their own moves.

When a runner on first can steal second, the first baseman holds him at the bag
(`hold-runner.js`). His right shoe is against the bag and he faces the pitcher.
He stands easy during the sign. As the pitcher comes set he bends his knees and
holds his open mitt out as a target. When the pitch goes home he takes two side
hops to his fielding spot with his face to the hitter, and is still before the
ball arrives. On a throw over both shoes stay where they are while he catches the
ball and tags. The runner stands tall on the bag until he goes, so that the two
men have room. The game records no look or step-off by the pitcher without a throw,
so none is shown. The
[motion notes](./MOTION-REFERENCES.md#the-first-baseman-holds-the-runner-242)
say what is a source and what is an estimate.

On a hit he crosses over and runs only once the ball is off the bat. A runner
who stops between two bases to watch a fly ball waits with his feet apart
and knees bent, turned toward the ball. If he goes back to tag up, he gets set
on his base: one foot on it, the other a stride toward the next one, low, with
his eyes on the ball (`tag-up.js`). He goes off the foot on the base after the
catch. If he stays, he comes up a little. Use **Lead runner** at ¼× on any
pitch with men on base. The
[motion notes](./MOTION-REFERENCES.md#leading-off-and-moving-on-the-pitch)
give the owner's brief and list what the simulation does not record yet.

The recording decides how fast a player moves. Runners there gain speed
over about three seconds, but stop dead on a base, and fielders do not
slow down to field a ground ball. The viewer shows those as recorded.

## Pitching from the windup and stretch

Watch a pitch in **Broadcast** at ¼× speed. With the bases empty, the
pitcher raises both hands with the front knee. Each pitcher has his own
motion and keeps it: about three in ten rock back first and the others lift
from a side-on set. They lift the knee to the belt or the chest, some kick the
shin out, and some bring the hands up in front of the face. A pitcher with a
high arm leans farther to his glove side than one who throws from low. With runners on, he starts in the
stretch. He stands tall while he looks in for the sign, with the glove at
his front thigh and the ball at his side. Then his front foot comes in as
his hands meet. He stops when the recording says he does (`deliveryStart`), and
the runners leave their bases just after that. He stays still for about three
seconds. Then he starts when the recording says so (`deliveryCommit`), and his front foot leaves the
dirt 0.1 to 0.2 s later. A pitcher with a fast runner behind him starts
later and lifts the knee less. The play opens before the first step of a
windup, and as he looks in for the sign with men on (`playStart` in `swing.js`). The
back shoe rests along the front edge of the rubber until the stride.

A pickoff starts with the same sign and set. At **Step** he turns with a low
hop on the back foot, looks at the base, and strides to it. The ball leaves
his hand at **Throw**.

The front cleat lands about 0.14 s before **Release**. The pitcher braces
that leg, tucks the glove under the chest and follows through past the
front knee. His hips turn past the plate and swing the rear leg out on his
throwing side, about as high as the belt. After a pitch that is not hit he
lands beside the front foot, stays a moment and walks back up the mound. About
one in nine swings that leg right across in front of him. With
a ball to field or a base to cover he gets out of it sooner.
See the [motion notes](./MOTION-REFERENCES.md#pitching-delivery) for the timing.

## Catches, throws and relays

On **play 7, Jenkins**, right fielder Hunter Murphy
tracks the fly, takes it at 5.415 s, closes the glove, gathers near the
chest and throws left-handed at 6.265 s. The cutoff man receives it at 7.748 s.

In the current reel on **play 9, Mendoza**, the third baseman fields low at
1.964 s and throws directly to first at 3.081 s. The first baseman receives
at 4.314 s. For a double play through second, try seed 97, play 27.
Seed 1 still shows the second baseman’s sliding stop and rise on **33**.
For an underhand feed, try seed 45, play 19. The pitcher turns
and follows through palm up as he flips it to the first baseman.

The fielder sets up behind a close pickup to keep the web in front of the
body. On 9, look for the free hand just over the pocket at the grounder.
Watch the next step at ¼×. With time for a full throw, the fielder
stays bent over the glove as both hands come up, separates the hands
and carries the chest over the lead leg through release. A quick feed
shortens the gather. Tags and pivots on the bag keep their own timing.

On a quick double-play turn (0.26 s or more from catch to release) the man at
second still takes his steps: glove foot, foot on the bag, glove foot, then the
back foot after the throw. If he has less than half a second, he starts the
first step before the ball arrives. He finishes the throw where he stands and then
steps clear of the runner. A man who comes across the bag on the run touches it with
his glove-side foot, plants the other one and strides (`bag-pivot.test.js`).

A man who takes a force and then walks off the base starts his step as his hips go.
Each knee stays over its own shoe while he turns (`hand-over.test.js`).

On an underhand toss he stays low. His hips stay behind the ball and his chest
goes out over his front foot. The glove drops to his waist, so that the other
man sees the ball. The hand swings past the thigh, not behind it, and stays up
at the target for 0.4 s. Unless he runs at full speed, across the toss or away
from it, he steps at the target with the glove-side foot just before the toss.
With room his arm swings back past his thigh first. How big the swing, the turn
and the step are comes from the share of his full throw that the recording gives
(`effort`), and an overhand throw grows in the same way from an easy one to a full one.
For the sources see the [motion notes](./MOTION-REFERENCES.md#underhand-tosses-256).

A man with time in hand who runs at his target with the ball before he lets it go,
such as a pitcher with a ball hit back to him, turns and runs that way
(`runsAtTarget` in `defense.js`, `comebacker.test.js`). For what MLB pitchers do see
[the note](../docs/calibration/2026-12-26-pitcher-comebacker.md).

A pitcher with a ball right back at him takes it out of his finish: the back leg stays up behind him
and comes down in one long step to the ball (`freeLeg` in `delivery.js`).

A fielder who stands and watches turns to the ball, feet and all, and turns
again when it has gone well round him (`standing` in `motion.js`). His head
follows it between turns. A man covering a bag waits until no runner needs the
lane beside it. A pitcher finishes his delivery first. A fielder running with
the ball behind him glances over his shoulder.

When a fly pops off the glove and he catches it again, he keeps his body to the
flight and the glove meets the ball both times (`poppedCatches` in `events.js`).

An infielder with time to spare slows into a routine grounder, takes it with
both hands and steps toward the base as he throws. On a slow roller or a close
play he still charges it.

A fielder who dives leaves his feet, meets the ball laid out, slides on his chest
and kicks his heels up as he lands (`fielder-dive.js`). He keeps his chest to a
ball that crosses in front of him, so he goes down on one side or the other. Then
he gets onto his hands and knees, puts one foot under himself and stands up before he
throws. When the ball gets by him, the glove comes down short of it or too late.
When he only knocks it down, he goes after it on his hands and knees and picks it
up there. The recording has the time the glove is at the ball, where he stops
and when he is up. The shape in between is drawn by eye, not measured. `missedDives`
lists each dive that did not hold the ball. Its `glove` is his own spot when the ball
was in reach without a step.

Over his last steps a fielder turns his chest to where the ball came from,
steps across to get behind it and bends his knees. The rules for how he
takes it are at the top of `catch-form.js`, for a player of average size:

| Catch | When |
| --- | --- |
| Two hands (the default) | Crossing or drifting back at 4 m/s or less, with the ball within 22 cm of the middle of his chest after his last step across, and no more than 2 m up. |
| One hand | Moving faster than that, or the ball is wider, over 2 m up, or more than 1.1 m from the bag he is on. |
| Over the shoulder | A ball in the air above the waist, running at least 5.5 m/s and within 35° of straight away from it. |
| Basket | A ball in the air 0.95–1.25 m up and dropping at 35° or steeper, while he runs in or across at 4 m/s or more. |
| Backhand | A ball on the ground that he runs across to on his throwing side at 2.8 m/s or more. The glove goes out beyond that foot with the fingers down, and the other arm stays back behind him. He stays bent as he stops, his arm stays long until the hands meet low under his chest, and he looks at the ball until he has it in his hand. He comes up as he sets his foot to throw. |
| Bare hand | A slow roller that the recording marks with `bare: true` on the catch. He runs up to it tall and folds late over nearly straight legs. His hips go round the ball to the glove side, so that he leans to it, with the throwing-side foot beside it. He stays bent as his hand leaves the ground, and the glove hangs near him (`bare-hand.js`, `field-steps.js`). When his hand does not hold the ball, there is no catch: `missedBareHands` lists the man and the moment. His hand goes down to the ball, stays there for a moment, and he goes after it (#1027). |
| Scooped on the run | A ball on the ground that is rolling away or has nearly stopped. He keeps facing the way he is running. |

His glove fingers point up from 0.95 m and down below it. The step across is
at most 55 cm. A man still crossing at speed, or reaching wide, stays turned
at most 50° from the ball and looks back at it.

At any base a man taking a throw more than 25 cm off the bag keeps his
throwing-side foot on it and steps at the throw with the other. His glove
arm is straight once the throw is about 1.1 m out. For a throw above the
shoulders he stays taller over a shorter step. When the ball comes in over
the bag he sets the free foot back under himself instead. At first that is
on the infield side, clear of the hitter's lane. A wide throw can pull him
off the bag. In a replay, check both the catch and the foot against the
recorded play. Report any frame that requires more reach than he has.

For a ball over his head he does only what the height needs. He gets under it and
straightens his arm (up to about 2.25 m for a man of 1.81 m), then goes up on his toes
(about 2.4 m), and jumps only for the rest. That is mostly at a wall, where the game lets
him reach 3 m. An easy fly he waits for is taken at chest to eye height, because the
game plans it there (`overHead` and `tallFor` in `defense.js`, #254).

On a high diving catch, his whole body is off the ground as the glove gets to
the ball, and then he drops.
On 7, the fly comes in at chest level in the replay. The outfielder
catches with the right glove, loads on the back leg, steps toward the
target and opens the left fingers on the throw. His glove-side foot
braces the longer follow-through. The exact height still comes from the
reel, so a chest-high fly stays chest-high.

An infielder who goes out for an outfielder's throw turns to the outfielder as
he stops and holds both hands up over his head. After the throw he brings them
down in front of his chest and waits for the ball (`relay-ready.js`). If he is
still running at the throw he gives no sign. If the ball makes him run, his arms
go back to the run. The times are estimates. For an example, look at seed 1,
whole game, play 55 with the Fielder close-up on the second baseman.
With the ball he turns to his glove side, comes side-on and throws, all in one
direction. His body goes back from the target and not round the ball.

Every man who waits for a throw, at a base or not, holds the open glove and the
bare hand up in front of his chest until the ball comes (`throw-target.js`,
`throw-target.test.js`).

A man who tags a runner leans out in time for the tag and comes back after it
(`lungeAt` in `tags.js`). A wall stops a man whose recording ends as he runs at it
(`ease-down.js`). `no-jumps.test.js` looks for any fielder with the ball whose
body jumps from one picture to the next.

An outfielder with time to throw takes a crow hop (`crow-hop.js`). On his throw
toward home the catcher holds both hands up, calls for the cut and points to the
next base. An infielder who lets the ball go by acts as if he cuts it, then turns
to watch it (`cut-call.js`).

A fielder who waits for a throw goes to the ball when it is off line
(`wide-throw.js`). He steps over to have it in front of him. If it gets by him,
he goes after it with his glove out and turns to see where it went. The ball
flies as the game has it. See [MOTION-REFERENCES.md](MOTION-REFERENCES.md).

Fielders do not run through each other (`pass-behind.js`). The game has no bodies,
so two men can cross the same spot. The man with the ball keeps his line. The
other one slows down and goes round him, on the far side from home when he can.
At a base the man who does not need it stands beside it. A man who catches a fly
on the run takes a few steps to stop (`ease-down.js`).

A fielder who comes to a wall leans back as he slows down (`wall-play.js`). Under
a ball in the air he feels for the wall with his free hand. One who gets there too
fast puts his hand out, goes into the padding and comes back off it.

A throw is driven from the ground. A fielder who has time to set his feet
sits back over the rear leg as the stride starts, with his hips a little
lower. He then carries his hips about 30 cm toward the target and up onto
the front leg by the release. Step through play 9 from 2.7 s at ¼× in
**Fielder**.

With that time he also turns side-on. His glove shoulder points at the
target, his back shoe goes down across the line of the throw, and his lead
foot steps out at the target. His hips open as that foot comes down and his
chest follows about 40 ms later, so that his upper body twists against his
hips by up to about 45 degrees. The harder the throw, the bigger the turn
and the step: the full size comes at 33 m/s (about 74 mph) off the hand, as
from third to first or from the outfield to a base. The angles come from
measured infielders. See [MOTION-REFERENCES.md](MOTION-REFERENCES.md).

An infielder who has the ball for longer does not wait square to the plate.
He starts to turn about a quarter of a second after the pickup, brings both
hands up to his chest, and shuffles at the target side-on until he plants his
back foot and throws. He takes fewer, slower steps than he runs with. For an
example, look at seed 32209, play 5 with the Fielder close-up.

A throw on the run, an underhand flip, a turn on a base and a
throw after a dive keep their own footwork. A fielder scooping a grounder
on the move takes long planted strides through the ball and lifts each
shoe clear to its next print.

## Hitters

Pause on **7, 9, 14, 27, 31 or 33** at −1.24 s. Compare stance
width, knee bend, leg lift and waggle tempo in **Batter**. The closer view
shows different builds, jaw widths, brows, facial hair, sleeves and socks.
The looks and jersey numbers are illustrative. They stay with the roster
slot when a hitter becomes a runner.

Look for the glance down, shift onto the back leg, tapping front heel
and changing rear elbow. The barrel rolls around the hands in two axes.
Compare the hands on 31 with the compact waggle on 7.
The hitter stays almost still while he waits (Nathan, 2026-12-21): before
the load his shoulders and hands move less than 4 cm, and the barrel moves
less than 16 cm at a slow rhythm. `WAGGLE` and `SLOW` in `swing.js` set
the size and speed. `motion.test.js` checks every setup in the reel.
The setup offsets fade away before the replay
takes over. The recorded grip and collision are unchanged.

### Hands and gear from close up

Open a play with `view=fielder-2` or `fielder-3` for the catcher and the first
baseman, or **Batter** for the hitter (issue 226).

- **Gloves and mitts** (#372, #507). The short infield glove has four
  stalls and an open H-web. The outfield glove is longer, with two posts
  and a deeper pocket. The pitcher hides his grip behind a closed web.
  The first baseman has a long, laced scoop. The catcher has a shorter,
  wider mitt with a padded crescent. The two mitts have no separate fingers.
  The web, bindings and fingers all bend together around the same 74 mm
  ball. Both levels of detail hide the hand inside the glove and follow
  the wrist solved by `arms.js`. The tag edge on the first baseman’s thumb
  keeps its original curve. During the transfer the web opens toward
  the bare hand. For an ordinary gather, `glove-transfer.js` uses the
  current hand position to flex the pocket without sampling other frames.
  On a low pickup with time for a two-handed underhand toss, the hands
  follow the bend of the chest as the fielder stands. That keeps both
  hands in front of the jersey and clear of the knees at the handoff.
  When he raises a knee on the run, the throwing elbow stays above
  it until the hands part. This changes only the direction of the elbow.
  The catch, handoff and release times stay the same. Rushed flips,
  dives and tags keep their own motions.
  For constrained throws it checks the direction of the withdrawal. When
  the hand crosses the heel, it fits a single turn to the recorded motion.
  A pitcher can bring his hands together again as he sets for a soft
  return. The viewer checks the initial transfer and the start of the
  throwing motion more closely than the intervening hold. That cuts
  the number of poses needed to check a long return on a direct seek.
  The viewer spreads the fit over preceding frames or finishes it on a
  direct seek. After the ball leaves, the binding and web ease back over
  105 ms. Rewinding or changing
  detail levels gives the same result. The small model keeps the open
  spaces between the web posts and the different finger lengths.
  The handoff in `exchange.js` or `tags.js` sets that progress for the
  leather. The glove never drives the ball. On the mound the heel also
  gives on low pickups. The fingers backing a low catch curl outside the
  pocket while the wrist stays put. See `hands.js` and `glove-pattern.js`.

  The models and leather grain are original. Photo studies covered the
  [infield glove](https://www.directsports.com/products/2026-wilson-a2000-classics-series-1786-11-5-infield-baseball-glove-wbw104109115),
  [outfield pocket](https://production.rawlings.com/product/PROR3039-6SH.html),
  [pitcher’s web](https://peligrosportsnyc.com/products/rawlings-heart-of-the-hide-rprot206-9b-12-inch-baseball-glove),
  [first baseman’s scoop](https://sandiegobaseballsupply.com/rawlings-pro-preferred-prosdctcc-13-first-base-mitt/),
  [catcher’s rim](https://www.justballgloves.com/product/rawlings-pro-preferred-33--baseball-catchers-mitt--proscm33brc/34616/)
  and [a glove in use on a grounder](https://v.daum.net/v/5a2MBohVBK).
- **Hitter.** His batting gloves are white in the palm and have the club's
  colour across the back of the hand. He wears a guard on the shin nearest the
  pitcher, and keeps it on until the next pitch. As a runner after that he has none.
- **Helmet and cage.** The helmet is one shell over the ears and the back of
  the head. The bars of a mask all end on a frame that runs from the brow to the chin.

`gear.test.js` checks the moving ball against the triangles of the mitt
through the transfer, on both hands at both distances. It checks the
glove’s turn and travel relative to the wrist through the release,
including throws after a tag and after the ball is out of reach. It checks
both forearms against the shirt and trouser legs during a low transfer,
the cost in pose samples of fitting a slow return, the pocket of each
mitt, the heel over the fingertips, the guard over
the trousers of every build, the colours of the gloves, and that the fingers
are closed round the ball after the handoff for right- and left-handed throwers.

### Close-up rendering

Try **Broadcast** during the windup, then **Action cam** as a hitter leaves
the box. Pause and scrub backward to see the belt turn ahead of the shoulders
and the sleeves follow the throwing arm. Face and hand detail follow camera
size, so pausing alone no longer changes them. The detailed rig shows eyes
and brows at 128 pixels per metre and individual fingers at 190. Wide views
keep the simpler field mesh.

The 53-joint model keeps eight faces. A league player's height and
frame width vary independently of the face. Chest depth, waist, hips and
limb sizes can also vary. A league player keeps these proportions by player ID across roles.
Without an ID, the viewer uses the team, role and roster slot. See the
[player study](./PLAYER-STUDY.md#player-builds) for individual overrides.

The jersey and trousers share
a tiled knit with colour, normal, roughness and occlusion maps. The knit
follows the cloth as it bends around the shoulders and belt. Equipment has
its own finish, with softer highlights on leather than on the helmet.

Fielders shift their weight while waiting and settle before contact. During
a run, the chest follows the hips through each stride and dips during braking.
A hitter walking back after overrunning first can briefly support his weight
on both shoes. The viewer blends idle, walk, jog and sprint by speed on the
replay clock. The original recorded path and event times still determine
where the player goes and when the bat, ball and glove meet.

On a fly ball, look for the glove rising before the ball arrives. Watch
an outfielder set his feet to throw. His rear heel rises as the lead leg
braces. The belt turns first, the chest follows and the hand comes through
last. The glove arm draws in and drops as the back foot comes through. Compare a jog on ball four with the longer arm drive on
a hit and the heel-to-toe walk back after running through first.

Pause after a clean pickup and follow the hands as the player rises.
He turns toward his target while drawing the ball in. The fingers wrap
around the ball inside the glove before the arms separate. The rear leg
swings farther back on a planted outfield return.

Between innings, watch the glove travel in a shorter arc than the bare
hand. The feet stop first, then the glove swings in toward the belt and
drops back to the hip. The [player study](./PLAYER-STUDY.md) shows how
eight videos informed the arm swing, posture and uniform details.

The [gameplay study](./MOTION-REFERENCES.md) includes the requested
MLB The Show 26 footage, timestamps and notes on how the movements
informed the viewer. See [model credits](./ASSETS.md) for source files,
changes and licenses. The poses, uniforms and equipment are original.

## Umpires

Four umpires work the field (`umpires.js`): the plate umpire behind the catcher
(shifted into the slot on the batter's side) and three base umpires down the
first- and third-base lines and behind second base. With runners on first or
second, the second-base umpire moves inside the working area behind the mound.
All four wear pale blue short-sleeve shirts (with no back numbers or team
crests), charcoal slacks, black caps and black shoes; the plate umpire also
wears a wire face mask and twin black ball bags at his hips.

As the pitch is thrown, all four drop into a hands-on-knees set stance (lower
behind the plate). Once the ball is hit or a play develops on the bases, they
go to a clean angle, turn to watch the ball, and face the play they call.

They stay out of the way of the play (`umpire-paths.js`, #662). Each has a list
of places he likes, best first: about fifteen feet from the bag and square to
the throw at first, toward the coach's box at third, in front of second or
behind it, on the side he started. He takes the first one he can reach before
the call that keeps him 1.5 m from every player and coach and 1 m from a low
ball for the whole play. If none does, he steps aside on the way. The plate
umpire keeps 1 m from everyone but the catcher and hitter. The places follow
Baseball Canada's
[two-umpire manual](https://www.baseball.ca/files/Two%20umpire%20position%20manual.pdf)
(first base) and the OHSAA's
[four-umpire mechanics](https://ohsaaweb.blob.core.windows.net/files/Officiating/dod/Baseball/4Man-BBMechanics.pdf)
(third base). The room he leaves and his top speed (6 m/s) are estimates.

Signals come directly from the recorded play and stay seek-safe in either
direction: **strike** (called or swinging, with a punch-up on strike three;
balls have no signal), **foul** (both arms raised overhead by the line or plate
umpire), **fair near the line** (within 4° of either foul line when decided
under OBR, pointing the infield-side arm toward fair ground), **out** (fist
punched forward by the base umpire or the umpire nearest a caught fly), and
**safe** (both arms swept out flat horizontally on close plays at the bases and
pickoffs, starting at the exact instant a runner reaches home plate). Active
calls also show in the replay status bar.

While the teams change sides (`umpire-break.js`), each umpire finishes his call,
lowers his arms and walks to a waiting spot: the plate umpire along a foul line
about a third of the way to first or third, the second-base umpire just onto the
outfield grass, and the corner umpires toward the grass near their own lines. The
first two follow "Positioning between innings" in Baseball Ontario's
[two-umpire manual](https://cloud.rampinteractive.com/stcatharinesbaseball/files/Umpires/2_Umpire_Positioning_Manual.pdf);
the corner spots are an estimate. They stand easy, look around, keep clear of
the players' paths, and are back in place before the next pitch.

## Dugouts, benches and side changes

Both sunken dugouts (`dugouts.js`, home on the first-base side and visitors on
the third-base side) follow each park's recorded foul-wall openings with steps,
rear and end walls, roof fascia, protective rails and wooden benches. Each side
seats its lineup players whenever they are not on the field or walking off it,
plus four reserves wearing numbers unused by the starters, and a manager
standing at the plate-near end under the roof. Dugout figures wear team caps
and bare hands and cast no shadows under the roof.

Both benches turn their heads to follow the live ball and react smoothly once a
play's outcome unfolds (without spoiling it early): leaning forward during balls
in play, sitting up or standing to cheer and clap on hits, home runs, runs
scored, strikeouts and big defensive outs, and slumping when a play goes against
them. Each man reacts a little sooner or later than the next.

Both base coaches stand in their boxes on the batting side, square to the mound.
They put their hands on their knees for the pitch, then watch the ball. They clap
when their club gets a hit or a run and a runner has reached their base, and on a
walk, a hit batter or a home run. The first-base coach's sign to the batter stays up until
the batter reaches the bag. A new sign by the third-base coach rises straight
out of the last one. `crew-look.js` turns the heads of the coaches, the bench and the
base umpires: their eyes trail the ball by up to 0.35 s, so a ball hit past them
does not spin them around. That time, the bench's reaction spread and the
length of the clapping are estimates.

Between half-innings (`side-change.js`), players and both base coaches walk or
jog off and onto the field on the replay clock (inspectable with the **Change
sides** cue). The leadoff
hitter waits in the dugout until a quarter-second after both his own fielding
figure and the outgoing catcher reach the dugout. Then he comes out with his bat and walks
by the on-deck circle to the plate (#692), and the man after him goes to the circle. Any incoming fielder (including the incoming catcher)
who was batting, on base or on deck waits until his exit clears the dugout first—so no
player is ever duplicated across the field or benches.

During **Change sides**, watch a fielder slow to take the dugout steps.
The roof and rail leave the middle stairway open. Players approach that
opening from different angles, slowing to a walk before the first step.
The change can take longer because the stairs have their own pace.
`change-steps.js` computes distance from the speed curve and plans the
footprints along that route. Each leg bends to reach its footprint, with
the heel and toe checked against the treads. Once at his position, the
fielder looks toward home and steps around to face it.

## Watch the physical outfielder

Run `npm run export -- --average-players 10 --physical-outfield default --inning 3 bottom`
and then `npx vite` here. On a fly that an outfielder chases with his own
Rust body, `outfield-play.js` draws his measured skeleton and glove as a
plain capsule figure in place of the usual player. While the figure is on
the field the ball is drawn from the same Rust frames, with the exact
instants of contact and control, so the ball and the glove on the screen
are the pair that Rust measured. The figure ends at the time Rust gives
(`until`): at control for his own glove's catch, and before the usual
player has the ball in any other way. Where Rust has no pose for a tick
the figure is not drawn and the console names the gap. Use **Fielder** to
watch him from close. The [study](../docs/calibration/2027-01-02-outfield-fly.md)
gives the results and the known gaps.

## Inspect first base

Run `npm run export -- 14 --physical-first-base --whole-game` and then
`npx vite` here. Open **Playback → Inspect first base…**. Choose the
inning and pitch, then jump to **Control**, **Held touch** or another
recorded event. Use **Cleats** and **±1 ms** for a close call or
**Infield** to see the glove from the mound. The
[guide](../docs/play-inspector.md#inspect-an-actual-game) explains the
distances, the offline inspector and an example between two ticks.

Measured races draw the two players' contact shapes in all cameras.
The other players and older files keep their usual poses. **Picture &
sound** identifies missing evidence. Running `npm run dev` restores
the ordinary reel.

## Replay boundaries

The existing `three_replay` example in `bb_game` writes the park and six
plays to the ignored `public/replay.json`. The simulation owns the outcome,
actor paths, bat, ball and collision. This client has no Unreal dependencies.

An exhibition's two clubs come from its seed (`bb_league::exhibition`). They are a league of two, with
the same player maker, draft, lineups, designated hitters and bullpens as the League Hub's, so the players differ
as league players do. `players` in the recording holds their true ratings, height and weight.
`--average-players` before the seed plays the older game between average men instead. Only the motion
tests use it, through `pool-games.js`: their seeds were picked for the rare plays in those games.

- **Animated setup** starts at the recorded stop or windup. Older reels
  default to −3.2 s. The windup and waggle are
  authored poses before the recorded pitch. The waggle settles onto the
  first bat sample. The pitcher holds a ball in the animated setup.
  At release compare the fingertips with the start of the recorded flight.
- **Rust replay** starts at 0.000 s. The viewer uses the existing Hermite
  ball curve, linear knob and player positions, and quaternion interpolation
  for the bat. The first duplicate ball timestamp marks contact. Check the grip
  on the handle until each hand lets go (`bat-drop.js`): 0.42 s after the
  final bat sample on a swing he runs out (the top hand at the sample), or as
  he starts for first on a walk or hit-by-pitch. The fingers open during
  release, and the bat arcs down onto the dirt, bounces once and slides to
  rest until the play ends. After a swing it falls behind the runner on his
  way to first. A bat that he tried to stop, with the ball in play all the
  same, he lets go where it stopped, clear of his legs. Walks and
  hit-by-pitches toss it toward the batting team's dugout (third-base side in the top half, first-base side in the bottom).
  Any gap that requires a change in arm length is a replay defect.
- The exporter reads each player’s throwing hand from the roster and records
  catches, dives and base touches while holding the ball. A defender plants
  a foot at the catch if he touched the bag then. If he carries the ball to
  a base, **Touch** jumps to that later step. Try seed 1, play 31 to see
  the pickup at 1.683 s and the touch at first at 3.783 s.
- When the first baseman keeps a grounder and waves the pitcher off, the
  exporter records who called and when (`firstBaseCall`). `wave-off.js`
  keeps the ball in his glove at his belt and holds his free arm out level,
  open palm to the pitcher ("stay there, I got it"), then brings it down
  before he steps on the bag. Each man holds it a little differently. The game
  already has the pitcher pull up 0.3 s after the call. Expect about two a
  game: try whole game 1, pitch 32. The times come from four MLB films
  (`MOTION-REFERENCES.md`).
- **Receive** goes to whoever made the catch, including a pitcher covering
  first. Broadcast cuts earlier on quick throws and leaves room for high
  catches and dives. **Throw** and **Relay** use the first ball sample at
  or after the recorded release.
- **Legacy playback only.** Older reels without those records use the ball and player tracks and the
  scored result to infer missing events. Their estimates allow 1 m horizontally and up to 2.4 m
  high. A receiver can reach 1.5 m standing or stretch up to 2.1 m from
  the bag. These estimates cannot establish possession in a new game. See [first base](../docs/agent-models.md#58-first-base).
  An inferred throwing hand applies throughout the play. Without a roster
  hand or a release to measure, the viewer assumes a right-handed throw.
- **Legacy carry approximation.** The game can record the ball at the fielder’s center.
  The viewer keeps it in his glove from the catch or pickup through a tag
  or a step on the bag. If he throws, his bare hand takes the ball and
  follows through to the recorded release point. The ball then follows
  the recorded flight again. Try seed 1, inning 2, play index 55 to see
  the shortstop tag a runner and throw to first.
- The moving Broadcast and Action cameras plan each batted ball once
  (`camera-path.js`). The shot is about one man at a time: the ball off the
  bat, the fielder making the play, then each man he throws to, passing
  between them over the flight of the throw. A fielder who calls for a fly
  has the camera by the time he calls (`flyCallAt`, the same moment as his
  voice). The plan is then averaged over about 0.85 s either side of the
  moment shown, so the camera starts and stops gently and never jumps.
- `runner-watch.js` says which runner belongs in the picture and when. On a
  throw from the outfield, or one that gets away, its `wide` list holds the
  way of the ball and of every man still moving until the play ends. Broadcast
  frames that list once and stays still, so it never swings out to a runner
  and back. If they do not fit (a narrow window), it follows the lead runner
  and the ball as before. Action does this when nobody is ahead of the batter.
- Poses and camera cuts depend on the selected time. They require no
  previous frame. The viewer uses a lighter skinned mesh at a distance
  and reduces resolution during slow rendering. Below a playback pixel
  ratio of 0.9 the directional shadow map drops from 1024 to 512 pixels
  per side. Pausing or seeking restores both resolutions.

## Reproduce the checks

The [Viewer workflow](../.github/workflows/viewer.yml) runs `node --test` on
each pull request to main that changes the viewer, the simulator or the saved
plays, because a game change can break a viewer test. It splits the test files
into four parts that run side by side. **Viewer tests** passes only when all
four do. Other pull requests pass it in under a minute without running them.
A new `*.test.js` file is included without a change to the workflow.

- `npm test` exports seed 1 and runs the track, pose, fielding, framing and
  seek tests. Other fixtures use the launcher's standard output export
  so the default reel stays in place. The tests follow the
  ball every 5 milliseconds through each possession in seven innings
  (seeds 1 and 9 inning 2, seeds 7, 103 and 219 inning 1, and seed 201
  innings 3 and 4).
  The hand, camera and rotation checks find relays by the catch at second
  and the throw to first. The movement tests follow every qualifying play
  in each sample. They identify the throwing hand, check the supporting
  studs against the bag and follow each runner’s route through the bases.
  A missing action fails the check. The checks on a hitter who runs
  through first and walks back, and on a hitter braking into second on a
  double, find each moment from the runner's route rather than the clock:
  passing first, stopping to turn back, the moment the route shows him
  walking back faster than 1.3 m/s, and reaching second. They check every
  walk back to first in the reels of seeds 1, 2, 3, 97 and 108. Each walk
  back at that pace must land a step on the heel. Seed 3's left-handed
  hitters don't yet, so their walks run as a todo check.
  The Action cam checks in `camera.test.js` cover the umpire's feet, batter size and infield
  framing in all 31 parks and the first step away from the plate after contact.
  The Action cam test in `review.test.js` checks every frame at 60 Hz for balls that rise above
  10 metres, including fouls, at 16:9, 4:3 and portrait sizes. It covers
  the first inning of seeds 1, 6, 18, 22 and 23 and the third inning of seed 1.
  `npm run build` exports seed 1 and builds the site in `dist/`.
  Run `npx vite preview` to check that build.
- `umpires.test.js` checks all four umpires' near/far rigs, batter-slot and
  base-occupancy mechanics, near-line fair ball geometry (within 4° vs routine
  hits and caught flies), exact-instant safe calls at home plate, zero missed
  or extra fielding outs across real simulated games, and lower-body anatomical
  joint limits across standing, set crouch, movement and all five signal poses.
- `umpire-paths.test.js` checks a whole game and three reels: base umpires stay
  clear of players, coaches and throws, stand still near the bag for their calls,
  and never move faster than 6 m/s.
- `first-coach.test.js` checks the first-base coach's two signs and the caption beside them.
- `crew-look.test.js` plays a whole game and checks that coaches, base umpires and
  the bench never jump between poses, that the coaches watch the ball, and that
  they clap only after a good play has reached their base.
- `locomotion.test.js` compares poses at shared times across 30, 60 and
  120 Hz and on reverse seeks. It checks speed, planted studs and stairs
  across every change of sides in the exported reel.
- `recorded-positions.test.js` compares every saved play with the game's own reading of the same
  file: ten times a second, and just before and after each key moment. The ball in the air and
  each man's path must agree within 1 cm, and the men, the call, the outs and the score must be the
  same. It also plays each kind of play at two speeds and rewinds it, and must get the same moment.
  Only four things on the screen leave the recording on purpose: a runner who brakes onto a base, a
  man who has scored, the pivot man's step away from the slide, and everyone after his own
  recording ends. `timeline-reading.c` reads the files through `bb_ffi.h`, so the check needs a C
  compiler (`CC`, or `cc`). Both the check and the page get the ball and the players from `moment.js`.
- `dugouts.test.js` checks sunken dugout geometry across club parks and Cedar
  Hollow, non-colliding reserve and manager jersey numbers, shadowless team-cap
  rigs, ball tracking and outcome-timed reactions on real runs, hits and outs,
  roof clearance and anatomical leg joints, the first-base coach, and dense
  change-of-sides sweeps verifying coaches walk and neither the leadoff hitter
  nor catcher (nor any `playerId`) is ever duplicated across the field or bench.
- `recorded.test.js` scans the reels and an inning for the actions it checks.
  For example, it tests each short force at first and each full diving stop.
- `fielder-dive.test.js` reads every dive in whole games until it has a caught
  ball, a ball knocked down and picked up, and a ball that went by.
  It uses the recorded touch and catch times, and reports missing examples.
  The runner sweep checks every home run in each game. A separate test
  groups saved running clips by the route taken, including tag-ups and
  turns back to first.
- The arm and leg solvers use two linked segments with elbow and knee
  guides. The 60 Hz test in `joints.test.js` checks lower-body joint ranges
  and frame-to-frame changes for every player in every play of the loaded
  reel. `running.test.js` follows the studs of every shoe of every runner
  and fielder at 120 Hz and fails if one travels 10 cm along the ground
  while touching it. A diving fielder is skipped until he is back on his
  feet. It also measures the thigh and shin of every runner and running
  batter and fails if a leg is drawn more than 2% long in a lead or 6%
  long anywhere else, and it checks the lean and the front-to-back split
  of the legs of every batter who reaches a sprint. `defense.test.js` finds every throw made from a set position and
  checks that the hips travel toward the target and rise onto the front
  leg. In `runner-games/`, a 60 Hz sweep checks every moving
  batter and runner from setup through the last frame in full games 1–35.
  It measures ankle and forefoot spacing and checks cleat
  triangles against the rounded tops of all three bags. From the first
  approach to a raised bag, it also checks the cleat meshes at 120 Hz
  to catch a toe clipping the opposite heel between frames.
  The sweep starts at the recorded setup so it includes each runner’s
  first step off the bag. For pickoffs, `rig.test.js` also checks the
  rendered hands and cleats on live and saved dives. The recorded times
  determine whether the hand gets there first. On safe returns a hand or
  cleat must stay on the bag through the recovery, sampled at 120 Hz.
  When a tag stops the dive short, the runner gets up on the dirt.
  From catch to tag, the test checks the mitt against the runner’s arm
  and sleeve every millisecond. A second test puts each of the eight exhibition
  frames on each of those dives, with and without an elbow guard, and
  the mitt on each of the first baseman’s hands: the leather must be on
  the arm at the tag and clear of it in each of the 12 ms before.
- `upper-body.test.js` does the same for shoulders, elbows, wrists, hands and
  trunk (#228). It measures every man 60 times a second in the default reel,
  and 30 times a second in games 2 and 3. On a pitch that is not hit it
  measures only the batter, the pitcher, the catcher and the men who move. It
  looks for arms and backs that stretch, joints bent
  farther than a man can, and hands or arms inside the shirt, a leg or the
  head. Each measure has a normal range, a small share of the time that may be
  outside it, and a range that nothing may leave. It also checks that the top
  elbow is not above the arm at the end of a swing, and that a man who still
  holds the ball when the recording stops takes it with him. The angles are in
  `body-angles.js`, the sources in `MOTION-REFERENCES.md`.
- `batting-form.test.js` measures every pitch of games 1 and 2 (#231): hips
  before shoulders, a front knee that straightens, eyes down through contact,
  a take that looks like a swing until he decides, the step back into the
  stance, and a form of his own for each hitter. The ranges are in
  `MOTION-REFERENCES.md`, "Stance, stride and swing".
- `pickoff-set.test.js` plays whole games, four at a time, until two of them
  have a throw over, and checks every throw over it finds. The pitcher's
  shoes must be on the mound, he must be side-on and still in the set, and
  his hand must be at the recorded release when the ball goes. It repeats the
  checks for a left-hander and for a mirrored throw to third.
- `hold-runner.test.js` plays whole games until three have a throw over, and
  checks the first baseman on every throw over and on every pitch with a held
  runner. His right shoe is against the bag and stays there, the open mitt faces the
  pitcher, he goes to his spot with his chest toward the hitter, he catches and tags
  without a step, he moves without jumps, and he does not touch the runner.
- `lead.test.js` finds every runner who holds a lead in whole games 1–3
  and checks his stance at each base, where he looks, the level side
  shuffle and the front foot landing as the pitch arrives, the return
  after a taken pitch with his chest to the infield, the turn up the line
  only after the ball is hit, and the waiting stance of a runner who stops
  between two bases. No runner may lift a shoe off his base before the
  pitcher has come set. The shoes of a runner on third stay in foul ground.
  A runner on a pitch that is hit must be drawn as on the same pitch taken,
  up to his last step before the ball arrives. On returns after takes and misses it checks the rise,
  head turn, waist rotation, arm swing, variation in the steps and posture,
  and that rewinding gives the same pose.
- `tag-up.test.js` finds every runner in games 1–16 who waits on his base for a
  catch. He has one foot on the base and the other down toward the next one, he
  is low and looks at the ball, and the foot on the base goes first. A man who stays
  comes up a little and keeps both shoes down. Nobody gets set for a ball on the ground.
- `bare-hand.test.js` follows three saved slow rollers that an infielder takes with
  his bare hand (`fixtures/bare-hands.json.br`): play 94 of whole game 1, play 302 of
  game 6 and play 45 of game 11. His hand is on the ball, the glove is out on the other
  side, the ball stays in that hand, and nothing jumps. It also
  reads whole games until some have a bare hand that does not hold the ball, and checks
  each of those: his hand is at the ball, and he comes out of the try without a jump.
- `jump-throw.test.js` follows two saved throws in the air from deep in the hole
  (`fixtures/jump-throws.json.br`): play 365 of whole game 3003 and play 279 of game 3008.
  He goes up from the foot on his glove side, the other leg kicks out behind him, both feet
  are off the ground as the ball leaves his hand, and nothing jumps. It checks a left-hander too.
- `low-tag.test.js` follows five saved tags on runners who slide after a throw
  (`fixtures/low-tags.json.br`). He is down on his glove-side knee beside the runner's
  way, the glove stays low from the catch to the tag with both hands at it, it stays on the
  runner as he slides on, and nobody jumps. Few games have such a play, so these are kept:
  play 92 of whole game 14, play 50 of game 113 and play 162 of game 9, and two where he steps out
  to the runner first, play 294 of game 216 and play 128 of game 257.
- `checked-swing.test.js` follows eight saved swings the hitter started
  and held up (`fixtures/checked-swings-ffaa28ec.json.br`), from both
  boxes: four where he stays at the plate and four where the pitch is ball
  four. His hips and shoulders may not stop dead. After the bat stops his
  hips may not open further, both feet stay down where they are, both hands
  stay on the bat and he looks into the mitt. The bat is back at his shoulder
  after 0.55 s, and after 1.4 s he is in his stance again. Given first base
  before that, he lets go of the bat as he goes and jogs upright.
  `batting-form.test.js` checks that a hitter who missed finishes with both
  feet down. `runner-clearance.test.js` runs
  its shoe check on the same four walks. The game produces a held-up
  swing about once every other game, and a walk on one about once in nine,
  so the plays are kept. To reproduce the fixture, export whole games 8,
  10, 13, 20, 21, 29 and 35 with `three_replay --stdout SEED --whole-game`
  at `ffaa28ec` and keep the pitches whose bat track ends before the
  second time in `pitch.swing` (8 / 61, 10 / 101, 13 / 128 and 208,
  20 / 228, 21 / 43, 29 / 97, 35 / 53), in arrays keyed by seed.
- The throwing model changed the timing of several plays. The compressed
  fixture `fixtures/plays-6fe9851c.json.br` keeps four original plays from
  the `three_replay --stdout` exporter at that commit. The `pickoffs` array
  holds the throws before pitch 11 (75, inning 1) and pitch 81 (223,
  inning 2). The `feeds` array holds plays 2 / 21 and 149 / 36 from the
  short reels. The tests also run current throws from the exporter.
- The footwork tests also replay eleven saved clips from `15ea38e1`.
  Leads and steals changed which plays those seeds produce. The clips
  keep the original movement and camera checks, including Torres’s double
  (23 / 254) and the return to first (23 / 149, 6.375–6.55 seconds).
  To reproduce `fixtures/running-15ea38e1.json.br`, use the `three_replay`
  exporter at that commit with `--stdout`. The Brotli-compressed JSON
  stores plays 13 and 38 from the seed 1 default reel under `reel`.
  The other keys are seeds. Each holds the array of plays selected by
  index from `SEED --whole-game` (1 / 136, 2 / 115, 3 / 232, 14 / 54,
  23 / 149 and 254, 28 / 114, 35 / 171, 50 / 202).
  Other tests check the skinned hands, elbows, shoulders, grips,
  pitch sequence and contact points at selected times. Full per-frame
  coverage of the upper body is unfinished. In particular, the top arm
  can still turn too far late in a swing.
- For another game run `npm run export -- 42` followed by `npx vite`.
  Try play 6 for a left-handed delivery and plays 35 and 44 for a foul
  and a home run. The dev, test and build scripts reset the reel to seed 1.
- In the browser, play 9 at 1× in Broadcast. Pause at Release and switch
  to Batter at ¼×. Check Contact, drag past the throw and back into setup,
  then jump to Contact again. Repeat for Pickup and Receive, changing
  cameras while paused. The time and pose at each cue should be repeatable.
- In **Game view**, compare the throw and catch on play 9 at a wide and a
  narrow window size. On seed 1, inning 2, play 38, switch from **Batter** to **Fielder** after
  the turn at first. Scrub back to the turn and return to **Batter**
  to see the planted cleat on the bag.

### Compare runner clearance with main

The sweep in `npm test` plays the same tracks through both viewers. It
extracts the JavaScript from your local `origin/main` with Git and tar
into a temporary directory under `node_modules`. From `threejs/`, after
`npm ci`, refresh the reference and run just the comparison with

```sh
git fetch origin main:refs/remotes/origin/main
node --test runner-clearance.test.js 'runner-games/*.test.js'
```

`runner-sweep.js` holds the check. `runner-clearance.test.js` runs it on saved
plays, and the files in `runner-games/` run it on full games 1–35, three to a
file, so that Node can play them side by side. A game takes about a minute.

For a shallow checkout or source archive without that ref, set
`RUNNER_BASELINE` to a copy of the `threejs/` directory from main with
access to the installed Three.js dependency.

These checks measure the current viewer's reconstructed footwork. They cannot establish a touch for the rules. When Rust records physical contacts, compare against those contacts and report missing touches instead of moving feet to satisfy a credited advance. Distances are in metres with one micrometre allowed for rounding.
the report are in metres, with one micrometre allowed for rounding.

- Require a visible touch at 60 Hz on every raised bag along a credited
  advance, including intermediate bags on scoring runs. Also check the
  recorded route for returns and crossings before an out.
- Preserve every bag touched on main, separately at 60 Hz and with the
  extra samples included. Count even a penetration or a gap of at most
  1 mm on main as a required touch. The current cleat must reach the
  rounded surface within one micrometre.
- Compare ankle height before and after fitting each shoe to the bag.
  A lift requires contact. A normal airborne stride adds no bag lift.
- Keep the two cleat meshes apart. Their projections onto the line
  between shoe centres must have a positive gap. A negative value on
  main means those projections overlap. The ankles and forefeet must
  stay at least 14 cm apart. A change of stride moves every footprint, so
  a runner's shoes may pass closer than on main for that same run, but no
  closer than the limits in `floors` in the test: a 5 mm gap between the
  shoes, 18 cm between ankles, 15 cm between forefeet, and 24 cm between
  ankles and 17 cm between forefeet during open running. Where main was
  already tighter for that runner, main's own figure is the limit.
- Keep every cleat triangle above or on the rounded bag. Check the vertices,
  edge tangencies along the shoulders and face tangencies at the corners.
- From the first bag approach, limit vertical ankle and forefoot travel to
  6.5 cm per 120 Hz sample. This is not judged within a quarter second of
  a recorded jump, where the track moves a runner faster than 11 m/s. No
  leg can follow that, and a foot kept to the length of its leg drops onto
  its print when the hips arrive. The report counts these as `jumps`.
  Games 1–35 hold three; the one in game 24 is on a triple. Narrow each transition into or out of bag
  support to at most 0.1 ms and require less than 2 mm of movement in
  three dimensions. Also check runner 9 from 3.9286 to 3.9287 s on 1 / 136
  and sample runner 260's left ankle every 0.1 ms from 6.27 to 6.35 s
  as he leaves second on 28 / 114. Check the same interval between
  samples for runner 262's approach to second on 50 / 202. On the return
  to first after a foul (26 / 147), runner 8 lifts his toe early in the
  turn to clear the edge of the bag at 3.119 s.

### Outfield scenery

The viewer paints the recorded park name in right field and fictional sponsor
signs down both lines. Each club’s signs draw on the real neighbourhoods,
landmarks and trades around its skyline. For example, New York’s Harlem Yard
features Bronx Bagels while Bridgeview features Red Hook Cargo. Cedar Hollow
and recordings without a known park ID use Foxglove Mill and Pine & Post.
Older recordings without a park name omit the name panel.
The central 60 metres stay free of lettering, with lower trees and hills
behind centre field to keep the pitch visible. Taller groves rise above the
stands toward the foul lines, varying in height from 15 to 26 metres.

### Infield dirt

The outer edge follows the recorded dirt radius from the centre of the
pitching rubber to both foul lines. The grass begins two feet inside the
first-base line and three feet inside the other baselines, matching the
simulator’s playing surface.

The round cuts at first and third stop at the chalk. Home plate keeps its
full dirt circle. These visual changes leave the simulator’s surface calculations unchanged.

### Stadium sound

Press Play to listen from a seat behind home plate. You can hear the fans
near you, the crowd across the diamond, the fielders and umpires, and an
occasional vendor in the aisle. Wind and rain follow the weather in the
replay. On a foul ball you hear the bat and see the umpire signal.
A caught foul tip still gets a strike call. At 2× you may hear the umpire
finish a call as the next pitch sets up. Pausing, jumping ahead or muting
stops the call immediately. Use the volume slider to adjust sound.

Choose **Every pitch** to hear the organ after a home out or during a
rally. Each home lineup spot has its own walk-up song. Listen for applause
as the hitter starts in and cheers when the PA announcer finishes his name.
The first time through each lineup you’ll hear “Batting first”, “Batting
second” and so on. Listen for “Now batting” on later trips. A pinch hitter
gets a fresh introduction, even if the previous hitter was already announced.
The organist can play the Can-Can after a second out. Every change of sides
gets music, including extra innings. After the top of the seventh the organist
leads “Take Me Out to the Ball Game”. Other inning breaks mix rock, pop,
rap beats, reggaetón and country with the ballpark band. After the top of
the first and bottom of the fourth, the stadium announcement goes first.
**Music** adjusts just the music, down to silence at the left.
Open **Playback**, then **Picture & sound** to reach the sliders. **Play** resumes the game.
See [Stadium music](audio/music.md) and [Batter introductions](audio/introductions.md)
for the original recordings, name coverage and listening checks.

The [original sounds](audio/README.md) ship with the viewer. To replace
field effects, choose **Sound kit**, then select the local `sfx` folder
with WAV takes in subfolders such as `bat_sweet`, `bat_off`, `mitt` and
`glove`. The number on the button counts loaded groups. Files stay in
the browser for this session. See [Sound](../docs/sound.md#4-threejs-sound).
