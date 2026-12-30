# 3D Baseball (Three.js) launcher

One click in the laptop's app menu plays a new game and opens it in the browser. It is the Three.js
sibling of the Unreal launcher (`bin/launcher.py`) and uses the same update check.

## Install (once)

From the main copy of the game:

```sh
cd ~/Projects/"3D Baseball" && git pull && bin/install_launcher.sh
```

This adds **3D Baseball (Three.js)** next to **3D Baseball** in Activities. Remove both with
`bin/install_launcher.sh --uninstall`. The installer leaves matching shortcuts in place on
reinstall. If either name belongs to a different shortcut or a symbolic link, it stops and
leaves both alone.

The installer also turns on a check that keeps this folder on `main` for the launchers
([The project folder stays on main](#the-project-folder-stays-on-main)).

## Daily use

1. Open **3D Baseball (Three.js)**. It checks for updates first. If the main copy was left on
   another branch with nothing unsaved, it goes back to `main`. Then `main` moves straight
   forward. Otherwise the launcher says why it kept your version. After a successful update,
   the launcher restarts once to load the new code before opening a game.
2. Leave the seed blank for a new random game, or type a seed. Under **Watch**, choose the six-play
   reel, one inning (both halves, top or bottom) or the whole game. Inning and whole-game replays
   include pickoff attempts between pitches. Whole games include extra innings.
   If the game is still tied after the simulator's 99-inning limit, the launcher reports it as unfinished.
3. **Watch a new game** shows plain-words progress (the first simulator build
   can take a few minutes), then opens the viewer in the default browser at a
   `127.0.0.1` address. The page is only reachable from this laptop, or from another of your
   laptops through its own SSH sign-in ([From another laptop](#from-another-laptop)).
4. Close the launcher window, or press **Stop and close**, to stop the local server.
   This also stops any league work in progress and waits for the save lock to be
   released. If you stopped during a save, reopen the league to check the last
   committed day. A completed day stays saved even if its replay never opened.

The first window controls the game. Open the same address in another tab, browser or
phone and choose **Watch** to play the recording there, or **Take over** to make changes.
A link to a play still opens at that moment. The previous window can **Watch** or **Take back**.
On a phone, **Playback** reveals the button to take control later.

Reload or reopen the address to return. After a crash you may need **Take over**.
If the launcher restarts, the old window keeps its place until you choose **Reconnect**.
Reopen **Reports** and the same report in this tab to find unfinished edits, comments
and captions. **Flag play** returns to your unfinished note and its original play.
If a report is still waiting after a restart, **Reconnect** can send it before opening the new game.

To change teams, finish your live game or report, open **Settings**, pick two clubs and
choose **Start new game**. **Cancel** keeps the old game if the launcher hasn't switched
yet. **Save exhibition** saves the launcher's current game. Earlier saves stay available.

Each game gets a private replay and viewer. The launcher leaves `threejs/public/replay.json` alone
and reuses a working `threejs/node_modules` if available. Otherwise it installs a separate copy
of the dependencies under the launcher's state folder for reuse. If that copy is damaged,
the launcher installs and checks a fresh copy, then reuses it on later launches. It leaves
the damaged folder alone.

When a new build starts, the launcher checks earlier sessions by process number and start time.
Once the old launcher has exited, it removes only the files recorded for that game and the
empty folders it created. An unexpected file, a missing or changed file, or a symbolic link
leaves the entire session untouched.

## League menu

**League** pauses the exhibition. On a narrow screen, tap **Playback** first. Inside
the league, the heading keeps the season, day and club in sight. The
list on the left groups the schedule, standings and statistics under
**League**, your players and staff under **Team**, and league files
under **Saves**. On a phone, tap **Menu** for the same list. Escape
closes the list first, then the league window.

The camera, **Play** and **Playback** stay on the bottom bar. Space starts
or stops play. The score box keeps the score, count, runners, outs,
pitch count, speed and pitch type in sight. The hitter’s **1st** through
**9th** is his place in the batting order, including after a substitution.

**Playback** pauses the game and reveals the play list, timeline, speed,
bookmarks and **Fielder** camera (**C**). Scroll for review tools and
**Picture & sound** on a phone. The same panel gives access to **League**
or **Back to Hub**, **Tracking** and **Stats** when space is tight.
**Playback** or Escape closes it and stays paused. **Play** resumes.
Use **S** for Tracking or select **Broadcast · 3 Panel** under
Experimental in the regular camera list.

See the [launcher screenshots and design notes](live-broadcast.md).

### First upgrade from a launcher without League

The old launcher can load the new page while it is still running. If you see
**Reopen the launcher to use League**, close the launcher window, open
**3D Baseball (Three.js)** again and choose **Watch a new game**. In a terminal,
press Ctrl+C and run the command again. Refreshing the tab alone keeps the old
server. You can also dismiss the message and finish the exhibition first.

### See the players' ratings

While an exhibition plays, click **Ratings** or press **R** to show or hide what each player can do.
Every exhibition player has his own abilities, height and weight, and is drawn to that size.
In a league, the ratings are in the League menu. See [Scouting reports and the draft](#scouting-reports-and-the-draft).

### Try a scheduled game

1. Open **3D Baseball (Three.js)** and choose **Watch a new game**. The short
   reel is enough. Click **League** in the browser to pause the exhibition.
2. Open a saved league or enter a name and seed and click **Create league**.
   Each new league has 30 clubs and 162 games per club, and starts with
   [a hundred years of history](#the-hundred-years-before-season-1). Try seed `2026`
   and the Boston Lanterns for a quick way to find the game-day controls.
3. Click **Choose My club**, pick your club, then **Save club** and confirm.
   The Hub shows your record, cap room and next opponent. You can also start
   the game from **My club**. That page shows the active and farm counts,
   next starter and closer. Press a name to inspect a player. Expand
   **Change club** to switch teams.
4. Choose **Watch in 3D** and confirm. Keep the launcher open. It plays and
   saves the whole day once, then opens your scheduled game at the first
   pitch. This can take a few minutes. Press **Play**. Use the camera, speed,
   pitch list and batter jumps just as in a whole exhibition.
5. Click **Stats** (or press **B**) at any time for the box score so far and each club's
   [season statistics](../threejs/README.md) before this game. **Back to game** goes on from there.
6. Click **Back to Hub** at any time, or in the box score after the last out. Check the final, **Box score** and
   **Standings**. **Replay in 3D** watches the same game from the beginning.
   **Back to game** returns to the paused exhibition and its camera.

### Following the season

- **Play day** saves the same slate without opening the viewer. When your
  club has no game, this is the way to advance. To go faster, see
  [Play several days at once](#play-several-days-at-once). The next playoff round
  includes its rest day. When the champion is
  decided, **Start season 2** (then 3, and so on) runs the off-season: players
  age and develop, veterans retire, and clubs re-sign, draft and sign players.
  Your front office does this for My club too. It drafts from your
  [draft board](#scouting-reports-and-the-draft) first. To choose the contracts and free
  agents yourself, press [**Run my off-season myself**](#run-your-own-off-season).
- **My club** then lists how each of your players changed over the winter, with
  how much he played. A player of 25 or younger grows less when he sits. It also lists
  the players you drafted.
- **Schedule** is the calendar of the whole season. See
  [The calendar and older box scores](#the-calendar-and-older-box-scores). **Lineups** compares the
  orders against left- and right-handed starters. **Stats** has the leaders and
  every table. See [Statistics and player cards](#statistics-and-player-cards). **Box score** includes both teams and substitutes from the
  saved game log. **News** filters league updates by all, league, division,
  or club. The tab shows how many items are new since you last opened it. **History** opens the hundred years before Season 1. **Since Season 1** there lists
  this season's trades and call-ups alongside champions, awards, records, current leaders, and the Hall of Fame.
- Watch or replay My club's game **before advancing again**. The replay is
  available for the latest completed league day. Box scores stay available all season. **Leagues** lets
  you reopen a save, including after restarting the launcher. Changing My
  club switches which team's game you see.
- Reloading during playback opens the same game at the start if it's still
  current. Reloading during a save waits for the lock and opens the Hub.
  If a request fails, use **Reopen league** to see the last saved day.
  A second window may briefly hide **League** while a save is busy. The
  button returns automatically.
- The recording uses that day's actual players, starters, weather and
  pitching workloads. The [home park](park-visuals.md#30-parks) supplies
  the outfield wall, backstop and foul ground for both teams. Games saved
  before named parks replay at Cedar Hollow with their original weather. The viewer checks the complete game against its saved
  result before showing it. If a later simulator version can't reproduce
  the game, the saved score and stats stand and the replay is refused.

League files live in `$XDG_STATE_HOME/3d-baseball/threejs-leagues/`, normally
`~/.local/state/3d-baseball/threejs-leagues/`. Archived pages and standalone
Vite builds have no league access.

### Play several days at once

On the Hub, press **Play a week**, **Play to the playoffs** or **Play to the end of the season**.
You can also pick a later day in **Schedule** and press **Play through day**.

- The league plays and saves one day at a time. The line at the top shows the day and how long
  the rest will take. A full day of 30 clubs took about a minute on a 4-core computer, so a whole season takes hours.
- Press **Stop after this day** to stop. Every finished day is saved. If the page or the launcher
  closes, the league stays at its last saved day.
- You can read the standings, schedule and news while the days play, and the statistics tables that
  you opened before the run. New statistics, changes to your
  club, box scores and other leagues wait until the run ends. You can go back to the game and
  the days keep playing.
- Your front office and the computer's lineup choices work as they do for a single day. Only the last day can be replayed in 3D.

A league day uses all processor cores of the computer except one. The results do not depend on the number of cores.

### The calendar and older box scores

**Schedule** shows one club's season by month, with each opponent and result. League day 1 is
April 1. Choose any club, and press **◀** or **▶** to change the month. Press a day to list all of
its games. **Box score** opens any finished game of this season. Playoff games join the
calendar when their round is known.

### Statistics and player cards

**Stats** opens with the leaders. The buttons at the top choose a table: batting, pitching, fielding,
clubs, pitch movement, streaks, measurements (sprint speed, arm strength, bat speed and size), or
the league beside recent MLB.

- Pick the season, then the regular season, the playoffs or the farm league. You can also pick one
  club or position. The batting and pitching tables show players with enough playing time.
  Choose **Everyone** to see all of them.
- Press a heading to sort by it. Hold the pointer on a heading to see what it stands for.
- Press **Export CSV** to save the table for a spreadsheet, in the order shown.
- Press a player's name to open his card: every season and his career, splits, streaks, each
  game, and a pitcher's pitches. **Splits and games from** picks another season. A retired
  player keeps his card, with his age now. The card starts with his
  [scouting report](#scouting-reports-and-the-draft).
- The first look late in a season can take several seconds, because the game reads the whole
  league. Pitch movement and streaks read the record of every game.
- The fielding table has no putouts, assists or errors, because the game does not record all of them yet.

### Scouting reports and the draft

**Scouting** shows how good the players are, as your scouts see them. The grades go from 20 to 80, and
50 is an average big leaguer. "55 (51–59)" is the best guess and the range where the truth is. One
number alone, such as bat speed, is measured. The more a player plays, the narrower his range. Your
scouts know your own players best. The game never shows the true ratings.

- **Hitters** and **Pitchers** list every player in the league. Filter by club, level, position and
  age, and press a heading to sort. Overall puts the skills that win games in one grade.
  Potential is how good he can become. A dash means that he will not get better.
- Press a player's name for his full report. This also works in **Roster**, **Pitching**, **Lineups** (the bench),
  **My club** and **Stats**. For a player of your club, the card also lists his last winters.
- **Draft prospects** lists the next draft class in the order of your scouts. Press **Add** to put a
  prospect on your board (15 at most), move him up or down, and press **Save draft board**. In the
  off-season your club picks from your board first, then from your scouts' list.
- **Assistant and difficulty** gives jobs to your assistant: every draft pick, trades, daily
  call-ups, the lineups and pitching staff, and the three jobs of the off-season: contracts that end, free
  agents and the last cuts. The off-season jobs count when you [run your own
  off-season](#run-your-own-off-season). If you start the next season without that, your front office does them all.
- **Scouting difficulty** makes the ranges narrower (Easy) or wider (Hard) for every club. It does
  not change the players.

### Contracts, trades and free agents

**Front office** shows the money of every club and lets you make deals.

- **Contracts** lists each player's salary and the last season of his contract. Above the list
  are the salary cap, the payroll and the cap room, and below it the same for the next seasons.
  Choose any club at the top. When a club releases a player, half of what he is still owed
  stays on its cap.
- **General managers** compares the clubs: what kind of general manager each one has, if the
  club wants to win now or builds for later, and its cap room. In a league made since December 28,
  2026, **Young players** says how fast players improve at each club. Your own club is average. The list below the table says what each
  kind likes. Your own assistant has a kind too, and uses it when he decides for you.
- **Managers** shows who runs each club's games, his age and record, and what he does his own way: when he takes his
  starter out, how often he uses a pinch hitter, when he walks a batter on purpose, when his infield
  comes in and how boldly his runners go. Choose your own club's under **Your manager**. He runs your games when you do not,
  and he is your bench coach in a practice game. The change counts from your next game.
  In the winter the other clubs can let their managers go, most often after a bad season, and the **News** says who
  came and who went. The managers without a club are in a table of their own: press **Hire** to take one.
- **Trades**: choose one of your players under **Shop a player** to see what other clubs offer for
  him. Press an offer to look at it. You can also build an offer yourself, with up to three things from each
  club (players or picks of the next draft), and press **Ask their general manager**. The answer is yes, close or no, with
  the reason. For a no, it names one player or pick of yours that would make it a yes, if there is one.
  Nothing changes until you press **Make the trade**. A trade sets the lineups
  and the pitching staff of your club back to automatic.
- **Free agents** lists the players without a club. One signs at once for what he asks, for the rest of
  the season. You hold 46 contracts, so you choose a player to release in his place. The game shows
  the cost before you confirm.

A draft pick in a trade is a club's turn in one round of the next draft. The list shows the round and
the turn, for example "1st-round pick · about 12th". The turn changes with the standings until the
season is over. The club that holds the pick makes it. A bad club's pick comes early, so it is worth
more. **Scouting** shows the turns that you have now.

The trade window closes about three quarters of the way through the season. The screen shows the last day.
It opens again after the playoffs, until you make the first choice of your off-season or start the next
season. A player whose contract is over cannot be traded then.

Another club can offer you a trade, at most once a week. To get offers, open **Scouting**, then
**Assistant and difficulty**, and choose **I trade, and other clubs send me offers** under **Trades**.
The Hub tells you about an offer. Open **Front office**, then **Trades**, and press **Take the trade** or
**Refuse**. An offer stands for a week. Your assistant says what he thinks of it, but his scouts
can be wrong.

### Run your own off-season

When the season is complete, press **Run my off-season myself** on the Hub. The steps are:

1. **Contracts that ended.** For each player choose for how many seasons he stays, or let him go. He
   stays for the salary he asks.
2. The draft follows, from your [draft board](#scouting-reports-and-the-draft).
3. **Free agents, five rounds.** Choose the players you want, the seasons and the salary. All clubs
   make their offers at the same time. A player takes the offer with the most total money, which is
   salary times seasons. One who gets no offer asks 10% less in the next round. After each round you see who
   signed and where.
4. **Last cuts.** A club keeps at most 46 players, with at least 21 pitchers and 21 hitters. Choose the
   players to release. **Advice** shows whom your front office would release. Half of what a released
   player is still owed stays on your cap. Your front office fills open places with free agents, but not
   with a player you released.
5. **Your club for next season** shows the result. Press **Start season**.

Each step is saved, and you cannot change it later. You can stop at any step: press **Let my front
office do the rest**, or press **Make no more offers** in a round. If your front office makes the last cuts, it releases the
players you signed this winter only when nobody else can go.
The screen keeps $1.5M of your cap free for the last places on the roster.

You can leave some of these jobs to your assistant every winter. Open **Scouting**, then **Assistant and
difficulty**, and choose **My assistant does it** under **Contracts that end**, **Free agents** or **Last
cuts**. The off-season then stops only at the steps that are still yours. The first step always waits for you: it shows
whom your assistant keeps, and **Go on** starts the draft. You cannot change these choices
after the first step.

### Alerts

The Hub shows a short list when there is something to know about My club: a trade that your front
office made in the last seven days (a trade sets your lineups and pitching staff back to automatic), the trade
deadline when it is seven days away or less, and your place in the playoffs.

### Copy a league

Open **Leagues**. Under **Copy a league**, choose a league, enter a name and press **Save a copy**.
The copy starts from the last saved day, and the two leagues then go their own ways. A copy never
replaces a league that exists.

### Go back in a league

A league keeps a copy of itself when a season starts (before its first day, and before you make changes
in a new season) and when it ends (after the last playoff game, before the off-season). It keeps the
last three. To go back, open **Leagues**. Under **Go back in a league**, choose a point, enter a name and
press **Go back**. This makes a new league from that point and opens it. The league you have now stays as
it is. If a copy could not be made, for example because the disk is full, the Hub says so; your league
itself is saved.

The copies are in `backups/<name of the league>/` in the folder of the leagues. Each is as large as the
league was then: about 200 MB for each season played, so three of them after ten seasons need about
6 GB. You can delete that folder at any time.

### The hundred years before Season 1

Under **Start a season**, choose the **History before Season 1**: a new one, one that you saved, or none.
The years go by on the screen while clubs move, stars fall out and curses begin. Press **Skip** to read
the history now, or **Go to the Hub** to start your season. The history stays under **History**:

- **The story** tells the century in short, with stories to start with. Every name, year and club with a line under it
  opens a page.
- **Newspapers** has the front pages of each year. **Surprise me** opens one at random.
- **Interviews**, **Hall of Fame**, **Tall tales** (curses, feuds, lucky bats), **Seasons**, **Clubs**, **People** and
  **Records** do what they say. **People** can also find a person by name.
- **Since Season 1** has your league's own champions, awards and records.

Some of your league's players have a past in these pages. The history is made up: it does not change a player, a result or
a statistic.

**Latest news** has the newspapers of the seasons that you play. Each day has a front page for the league and one from
your club's city, written from the real results and box scores. Each week has two interviews. After a season
come the awards and interviews with the winners. **Read the newspapers** on the **News** screen opens the
same pages. A league without a history has them too.

**Use a history again.** At the end of **The story**, enter a name and press **Save this history**. You can then
choose it when you start another league. The past is the same there, and the players of the new league take the last places in it.
A saved history is a file `NAME.history` in the same folder as the leagues.

**A league without a history** can still get one: open **History** and press **Make the history**. Nothing else in the league changes.

[How it works](league-history.md).

### Edit your lineups

Open **Lineups** and press **Edit lineups**. Changes count from My club's next league game.
The last game's box score and replay keep the lineup that played.

- **Positions:** pick who plays each position and who is the designated hitter. If you pick a man
  who already starts, the two men change places. If you pick a bench player, he takes the place of
  the man he replaces in both batting orders. The list shows where each man usually plays and
  which side he bats from.
- **Batting orders:** there is one order against right-handed starters and one against left-handed
  starters. Press **▲** or **▼** to move a batter in one of them. The same nine men play in both.
- Press **Save lineups** to write the lineup to the league, or **Cancel** to go back. The Hub asks
  before it drops changes that you did not save.
- A trade by your club, or a new season, sets the automatic lineup again. You cannot edit after the
  season is complete.
- **Use automatic choices** lets the computer set your lineups, rotation and bullpen roles again.

### Set your pitching staff

**Pitching** shows your five starters in turn, your relievers and their roles, how tired each man is
and his season so far. The highlighted starter pitches your next game. A starter who pitched in the
last three days is skipped, and the next rested man starts.

Press **Edit pitching staff**, make your changes and press **Save pitching staff**. Changes count from
the next league game.

- **Rotation:** pick each of the five starters in order. The man you pick and the man he replaces
  trade jobs, so a reliever can become a starter and the starter a reliever.
- **Closer:** pick one man. He finishes close games that you lead.
- **Other relievers:** choose **Setup** (close games from the seventh inning), **Middle** (other innings
  from the sixth) or **Long** (several innings when a starter leaves early). The computer's manager
  still decides when to change pitchers. If nobody with the right role is rested, another man pitches.

### Call up and send down players

**Roster** lists your 26 active players and your farm club, with this season's numbers at the level
where each man is now. Use **Show players** to narrow the list to hitters
or pitchers at either level. Press a column heading to sort. The names
stay in view as you scroll across the numbers. Open a player and press
**Close** to return to his row. Press **Call up a player** to jump to
the form below the lists. Choose a farm player to call up and an active player to send down, read the
line above the button, and press **Make the move**. The move counts from the next league day.
Overall and Potential are your scouts' grades.

- When both are hitters, or both are pitchers, the new man takes the other man's job: his place in the
  field and in both batting orders, his turn in the rotation or his bullpen role. The rest of your
  orders stay as you set them.
- You can call up a pitcher for a hitter, or the other way round. You must keep 11 to 15 of each on the
  active roster and at least eight of each on the farm. The computer fills a starting place that
  the move leaves open, so look at your lineups and pitching staff afterwards.
- A player you send down must stay on the farm for ten league days. You cannot undo a move sooner.
- A young player's first three-year contract starts with his first big-league game day.
- The replay of the last game keeps the players and the roles that played it.

The computer clubs do this job each day. They call up a farm player when he is clearly better than a
man they have, or when a trade left a hole. **History** lists all call-ups of the season. Your club
waits for you, unless you choose **My assistant does it each day** under **Scouting**, **Assistant and
difficulty**, **Call-ups**. The Hub then tells you about his moves for a week.

Once a week a computer club can also sign a free agent who is clearly better than a man it has, and
release a player for him. Before the trade deadline each computer general manager looks at his record
and chooses again if he builds for this season or for later. Your club signs only the players you sign.
**History** lists all **Signings and releases** of the season, with the money. Choose **My club** or
**All clubs**. A player's card shows his own.

### Manage your league games

On a day when your club plays, press **Manage this game** on the Hub. You manage your club in 3D with
the same menu as in a [practice game](#manage-a-practice-game), and the result counts: the
standings, the statistics, the playoffs and your pitchers' tired arms.

- **Stop at any time.** The game is saved after each pitch and each order. Press **Back to Hub**, or
  close the page. The Hub then shows **Your game in progress**. Press **Go on in 3D** to continue at the
  same pitch, with all earlier pitches in the list.
- **When the game is over,** press **Back to Hub**. The other games of the day are played then, and the
  day is saved. **Replay in 3D** shows your game again with your orders.
- **Let the computer finish it** hands your club to the computer from where the game stands, and plays the
  rest of the day.
- **Start over** forgets the game and your orders. It then starts again from the first pitch.
- **The league waits for the game.** You cannot change your lineup or roster, trade or play another day before it is over.
- **After an update of the simulator** the same pitches can come out in another way. A game that began
  before the update cannot go on then. The Hub says so, and you can start it again.
- Only the window in control can give orders.

### Manage a practice game

Choose **My club** first. On the Hub, under **Manage a practice game**, pick an opponent and
where to play, then press **Manage in 3D**. Both clubs use their real rosters. The game does not
count, is not saved, and never changes the league. The launcher keeps practice running if the
connection drops or you close the tab. Reopen the address or take over to continue at the
latest pitch. In practice and league games, **Watch** follows the latest available pitch.
A pitch taken back before delivery stays off the board. Once a result is shown it stands,
even after a reload or a change of manager. If the game fails to open, choose **Retry**.
To end practice, choose **Back to Hub**
and confirm. Closing the launcher itself ends practice.

- The game goes on by itself, one pitch at a time. The computer manages the other club, and fills
  open positions for yours after a pinch hitter or runner.
- Press **Manager** (or **T**) at any time the ball is not in play: after a play, between halves,
  or before the pitcher lets go of the ball. The game stops at once, and your orders apply to that
  pitch. While the ball is in play, the menu waits and opens when the play is over.
  The heading shows the game clock and conditions when recorded. You can
  check your pitcher there even when your team is batting.
- Choose **Tactics**, **Bench** or **Pitchers** on offense, or **Pitchers**,
  **Fielders** or **Tactics** on defense. A note explains unavailable orders.
  Confirm the players involved before a substitution or an intentional walk.
  **Coach & auto** has the bench coach, automatic stops and the option to
  let the computer manage. **Play ball** stays at the bottom as you scroll.
- **In the field:** the list shows each reliever's role, throwing hand, how tired he looks and
  yesterday's pitches. Press **Bring in** to change pitchers. A starter must finish his first
  batter, and a reliever must face three batters or finish the half-inning. Press **Walk him** to
  put the batter on first without a pitch. You cannot do this with the bases full.
- **Warm up your relievers.** A pitcher in the bullpen needs about 18 pitches of the game to get
  ready, fewer when an inning ends in that time. Press **Pitchers**, then **Warm up** beside his
  name. You can do this while your club bats too. Two can throw at a time. A ready man stays ready
  for about two half-innings, and then he is cold again. A second warm-up tires him.
- **The other club must warm up too.** The line on the field and the menu say what you could see
  from your dugout, for example "Warming up for them: a lefty" or "Ready for them: a righty". If you
  get to their starter early, nobody may be ready yet. The computer uses the same rules when it
  manages your club, and when you take over, whoever is throwing goes on.
- **You can bring in a man who is not ready.** He is wild until he has thrown enough: he walks his
  first batter about twice as often. The menu shows **Not loose yet** beside him until then.
- **Mound visit** gives your bullpen half a minute more. It does not help the pitcher. You have four
  in a game, one for each pitcher in an inning.
- **Fielders:** press **Fielders**, then **Change** beside a position. **Bring in** sends a bench
  player there, and the man who leaves cannot return. **Swap** lets two of your fielders change
  places. The list says how much ground each man covers and where he usually plays.
- **At bat:** press **Bench**, then **Bat** beside a bench player to send him up, or **Run 1st**, **Run 2nd** or
  **Run 3rd** to send him in as a runner. A player who leaves cannot return.
- **Steal:** **Steal** sends your runners on first and second with the next pitch. **Hold**
  stops them until you change it. With **Hit and run** they go, and the batter swings at the next
  pitch whatever it is. With **Normal** they decide. You cannot send them with a runner on third.
- **Tactics at bat:** tell the batter to **Take** the next pitch, to **Be patient**, or to
  **Protect** (swing at close pitches too) until his at-bat ends. **On a hit** says how boldly your
  runners try for an extra base, until you change it.
- **Tactics in the field:** press **Tactics**.
  - **Pitching:** **Throw strikes** or **Pitch around** the batter, until his at-bat ends.
  - **Throw:** with a runner on, your pitcher throws to that base first. He has two such throws in
    an at-bat, so a button is off when he has none left.
  - **Infield:** **In** cuts off a run at home, but more ground balls get through. **Corners** moves
    only the first and third basemen in. **Lines** guards against a double. **Shift** puts three men
    on the side where the batter pulls the ball. Batters in this game pull few ground balls so far,
    so the shift often does not help.
  - **Outfield:** **Shallow** or **Deep**. Positions go back to normal when the half-inning ends.
- **Automatic stops:** the game also stops by itself, before the next batter, when a half-inning
  starts, when your starter may be done soon and nobody is warm, when your pitcher is tired and may leave, and when a runner is on base from the seventh
  inning on with the clubs two runs apart or closer. Clear **Stop at important moments** to turn
  this off.
- **Bench coach:** he says what the computer would do now, if it would make a change, and when a
  reliever should start to warm up. You can turn
  him off.
- **Computer manages:** press **This inning** or **To the end** to let the computer manage your
  club. The game does not stop during that time. Open the menu and press **Take over** to manage
  again. After **This inning**, the game always stops and gives the club back to you.
  Your tactics are then back at **Normal**, and a reliever is ready if you will need one soon.
- In **Playback**, use **What to show** to choose **Every pitch**, or **Balls in play and big
  moments**. See [below](#watch-less-or-skip-ahead). You still manage your club: the automatic stops
  come as usual, also after a pitch that is not shown.
- **Skip to…** plays on without the picture, to the next half-inning, an inning or the end of the
  game. The computer manages your club in that time. Then the game stops and the club is yours again,
  unless you gave it to the computer **To the end**. A skip to the end shows you the last play.
  A whole game takes about 20 seconds. Press **Stop here** to stop sooner.
- You can go back to an earlier pitch at any time, also to one that you skipped. The game waits at the newest one.
- If the connection to the game drops for a moment, no pitch is lost or played twice. Close the
  message and press **Play**. If the answer to an order was lost, the menu says so and shows the
  game as it is now.
- When the game is over, press **Back to Hub** in the box score. The same button in the
  viewer ends the game at any time. A page reload ends it too.

### Watch less, or skip ahead

Open **Playback** to find both lists in an exhibition, league game or practice game.

- **Balls in play and big moments** leaves out the other balls, strikes and fouls. It shows about 80
  of the 280 plays of a game: each ball in play, hit batter, run, steal and last out of a half-inning,
  and each pitch of a plate appearance that can turn the game. Such a plate appearance can move the
  chance to win at least twice as much as an average one. FanGraphs also calls that
  ["high leverage"](https://library.fangraphs.com/misc/li/). About one plate appearance in ten is so big.
  The last pitch before a new pitcher is always shown, so that you see him come in.
- **Skip to…** goes to the next half-inning, an inning or the end. A half-inning that may not be
  played says "if needed", so that the list does not tell you how the game goes. If the game ends
  first, you see the last play.
- The pitches in between stay in the list of plays. **‹ Play** and **Play ›** still go through all of them.

## Saving and reopening

- **Save exhibition** always archives the original exhibition, even while you watch a league game.
  It asks for a short note and stores the seed, date, note, the exported replay file
  (`replay.json`) and the built viewer in `~/3D Baseball Saved Games/<date time> seed <N> - <note>/`.
  New saves include the player model and all 11 textures.
  Each save appears under a new name only when complete. An interrupted save can leave a hidden
  `.saving-` folder that the list skips.
- **Open a saved game…** lists saves newest first by date and note. It skips unreadable saves,
  damaged file lists and missing or changed replays. It checks the replay again when you open it.
  - **Open exactly as it was saved** serves the saved viewer with the saved replay, so it looks and plays
    as it did even after the game code has changed. If any part of the saved viewer is missing or damaged,
    the launcher builds a new viewer for the saved replay. A changed replay is refused.
  - **Re-simulate with today's code** plays the same seed again with the current simulator and viewer.
    It does not change the save.
- The same seed and simulator version export the same replay (`Determinism` in `bin/test_threejs_launcher.py`).

## Highlights

At the end of a whole game, a league game or a practice game, press **Watch the highlights** in the box
score, or open **Playback** and choose **Highlights** (the **H** key) at any time. The [viewer guide](../threejs/README.md) says how the plays are chosen.

- The launcher keeps the recordings of the key plays by itself when you reach the end of a game. You do not
  have to save anything. They are recordings, so they look the same after the game code changes, and a league
  game's highlights stay after the league has moved on.
- **Highlights**, then **Earlier games**, lists them, newest first. The newest 30 games stay, and an older one
  goes when a new one comes. Press **Keep** to hold a game for good. Press it again to let it go.
- **Watch** plays an earlier game's highlights over the game on screen. **Back to your game** returns to it.
  In a practice game, leave the practice game first.
- They are in `~/3D Baseball Saved Games/Highlights/`, two files for each game and about 1 MB
  ([data formats](data-formats.md)). `python3 bin/test_threejs_highlights.py` checks them.
- A league day that you only play, and do not watch, has no highlights. Neither has a single inning or the play reel.

## Saved plays

Open **Playback** and choose **Saved plays** to watch one kept play and then go back to your game.
The [viewer guide](../threejs/README.md) says what it shows.

- The list has the plays that you flagged, if the launcher kept a recording of them, and the plays in
  `saved-plays/` that the Unreal client saved with a `.timeline` file. The older saves without that file have only a note.
- Each recording is checked when you open it. The launcher changes nothing (`bin/threejs_saved_plays.py`).
- In a practice game, leave the practice game first.
- `python3 bin/test_threejs_saved_plays.py` checks the launcher's side and `node --test saved-play.test.js` in
  `threejs/` checks every saved play. `python3 bin/check_threejs_saved_plays.py` opens some in a real browser, and
  all of them with `BB_ALL_SAVED_PLAYS=1` (about 10 minutes without a graphics card). It sends nothing to GitHub.

## Flagging a play for the agents

While watching, press **F** or choose **⚑ Flag play** in **Playback** at the moment that looks wrong. The replay
pauses. Write what the agents should look at and press **Save and send to GitHub** (or press
Ctrl+Enter / Cmd+Enter).
The window closes at once and a notice at the bottom of the game says when the report is
sent, with a link to it. If the report is refused, **Try again** brings back your note.

If the launcher was closed while the page stayed open, the notice says so. Your browser keeps the
report, also when you close the page. Open **3D Baseball (Three.js)** and watch a new game, and the
report goes out by itself with the right seed and play. If you flagged the play in a saved game, open a
saved game. If the game came from [another laptop](#from-another-laptop) or a terminal, start it that way again.

After sending or cancelling, press **Play** or **Space** to continue from the same moment.
The viewer restores game sound at your previous volume and keeps it off if you chose **Mute**.
If the browser interrupts sound just after play resumes, the viewer tries again while the game
runs. Sounds missed during the interruption stay skipped.

- The launcher saves the game once, the same way as **Save exhibition**, with a note starting
  `Flagged:`. Later flags in the same game point to that save. Flagging a reopened
  play keeps its position in the original game, including the teams and game mode.
- In a league or practice game the launcher keeps a recording of the flagged play and the next one, in
  `~/3D Baseball Saved Games/Play archives/`. **Open a saved play…** shows it again, with the clubs and
  your note. It does not need the league file. This also works while the players walk back.
  A practice game is not saved in the league, so this recording is the only one, and the report says so.
- It files a GitHub issue labelled `play-report` with your note, the seed, the play, the moment
  on the replay clock, the camera, the game code version and how to watch it again.
- A copy of each report stays in `~/3D Baseball Saved Games/Play reports/`. If GitHub can't be
  reached, the report is kept there and goes out by itself the next time you start a game.
  `bin/threejs_launcher.py --send-reports` sends it at once.
- Games use the same local address each time, because the browser keeps waiting reports for each address:
  port 23170 for the window, 23171 for a terminal and 23172 for saved games. If a second launcher finds
  its address in use, it takes any free one. A report from that game can't wait for a later game, and the notice says so.
- A viewer address ending in `#play=12&t=1.250&view=game` opens play 12 of the list at
  1.250 seconds with the game camera. Each issue gives the one for its moment.

**Flag play** also attaches a picture of the moment unless you untick the box.

### Reading and changing reports

**Reports** in **Playback** lists the open play reports (or the closed ones). A report from
the game on screen is marked **This game**. Click one to open it:

- **Go to this moment** jumps to the play, time and camera. It appears only for reports
  from the game on screen; for others, open the saved game from the launcher first.
- Change the title or note and press **Save changes**.
- **Take a picture from the game** hides the window. Pick the moment and camera, then press
  **Take picture**. **Add a picture file…** adds a screenshot from elsewhere, and you can also
  paste a picture into the window. Pictures are kept on the repository's
  `play-report-pictures` branch (never on main) and shown in the issue.
- Read the agents' comments and add your own.
- **Close report** when it is done, or **Reopen report**.

The repository is public, so the pictures are too.

### For agents: see what Nathan saw

Run this before you change anything:

```sh
bin/play_reports.py              # list the open reports
bin/play_reports.py 704 702      # replay these reports and take pictures
bin/play_reports.py --all        # replay every open report
bin/play_reports.py 704 --today  # also replay with today's code, to check a fix
```

For each report, `out/play-reports/issue-<N>/` gets Nathan's own picture and pictures from the same
camera 0.5 s before, at and 0.5 s after his moment (`--around 0.2` changes the step).
The pictures have the same shape as his, so the camera frames the same field.

- `as-seen` pictures show the game that he watched. On his laptop they come from the saved game or
  saved play. Elsewhere the command gets the game code named in the report, if it is on `main`, and plays
  the same seed again. The same code and seed give the same game. The first replay of each version builds
  that code in `~/.cache/3d-baseball/play-reports/` (about 150 MB each; you can delete the folder).
- `today` pictures use the code in your folder. The command says when the game now goes another way and a
  different play is at that place.
- A league or practice play can be replayed only on the laptop that has its recording.
- If Nathan turned or zoomed the **Fielder** camera, only his own picture shows that angle.

It needs Node, Rust and Playwright with Chromium (`npm install -g playwright`). Set `BB_CHROMIUM` to use
a Chromium that is already installed. `python3 bin/test_play_reports.py` checks the command offline.

Close an issue when the
fix is merged, or say in a comment why the play is right.

## From a terminal

```sh
bin/threejs_launcher.py --serve 42 --open            # a seed; blank --serve for a random game
bin/threejs_launcher.py --serve 42 --inning 3 --half top
bin/threejs_launcher.py --serve 42 --whole-game --save "watch the 4th"
bin/threejs_launcher.py --list-saved
bin/threejs_launcher.py --open-saved "<folder name>" [--resimulate]
bin/threejs_launcher.py --send-reports                # file play reports GitHub missed
```

It prints `URL http://127.0.0.1:<port>/` and runs until its input closes or it is stopped.
Ctrl+C, closing the input pipe and termination signals stop the server and its
league jobs, including child processes. Ctrl+C also stops a build in progress.
A successful update keeps the same terminal options and input across the restart.
Use `--no-update` with `--serve` to skip the update and restart.

## From another laptop

`bin/threejs_remote.sh` runs on the laptop you are sitting at. It signs in to the game laptop over
SSH, starts the launcher there and opens the viewer in the browser of the laptop in front of you.
The game, the league files and saved games all stay on the game laptop. The page travels through
the SSH connection, so nothing new is opened to the network.

It needs `ssh <game laptop>` to work from the other laptop without a password prompt, and the game
laptop has to be on and awake. Install it once, on the other laptop (here the game laptop is `fedora`):

```sh
scp "fedora:Projects/3D Baseball/bin/threejs_remote.sh" /tmp/ && bash /tmp/threejs_remote.sh --install fedora
```

This adds **3D Baseball (on fedora)** to that laptop's app menu and a `3d-baseball-remote` command.
Run the same line again to pick up a newer version of the script.

1. Open **3D Baseball (on fedora)**. A terminal window asks for a seed (Enter for a new game) and
   what to watch: the whole game, one inning or the six-play reel.
2. The window shows the launcher's progress, then opens the viewer in the browser. League, saving
   and the rest of the page work as they do on the game laptop.
3. Keep the window open while you watch. Close it, or press Ctrl+C, to stop the game on both laptops.

From a terminal: `3d-baseball-remote [HOST] [--seed N] --reel | --whole-game | --inning N [--half top]`.
The game laptop updates itself as usual before each game. The shortcut needs a terminal program the
desktop can start. If nothing opens, run `3d-baseball-remote` in a terminal instead.

## The project folder stays on main

Both launchers, and `3d-baseball-remote` from another laptop, play whatever the main copy
(`~/Projects/3D Baseball`) has checked out. Agents therefore work in folders of their own
([AGENTS.md](../AGENTS.md) rule 2), and two guards keep the main copy on `main`:

- **Before each game** the launcher looks at the main copy. A clean copy on another branch, or on
  no branch, goes back to `main` and then updates. This works offline too, with the `main` this
  laptop last fetched. The branch and its commits are kept. The launcher leaves the copy alone
  and says why if it finds unsaved changes or new files, a merge or rebase in progress, commits
  that are on no branch, or a local `main` with commits of its own.
- **A commit check** refuses any commit made in the main copy and prints how to make a work
  folder. Switching the main copy to another branch prints a warning with the way back. Work
  folders made with `git worktree add` are unaffected. `git commit --no-verify` skips the check,
  so it catches slips and is not a lock.

`bin/install_launcher.sh` turns the commit check on and `--uninstall` turns it off. The check
is `bin/project_folder_guard.sh`. Git keeps its hooks inside `.git`, which is never pushed, so
the check is on only where the installer has run. A cloud agent's fresh clone is unaffected.
The installer copies the check into `.git/hooks`, so it keeps working when the main copy is
switched to an older branch that lacks the file. Run the installer again after the check itself
changes. If `.git/hooks/pre-commit` or `post-checkout` already holds something else, the
installer stops and leaves it alone.

## Tests

`python3 bin/test_project_folder_guard.py` checks the commit check in a throwaway copy: refused
commits, the warning, untouched work folders, a branch older than the check, someone else's hook,
and the installer turning it on only for a real install. `python3 bin/test_launcher.py` covers the return to `main`.

`python3 bin/test_threejs_remote.py` checks the other-laptop script against a stand-in for SSH: what it
asks the game laptop to run, the forwarded port, refused input, a busy port, a lost connection and
the shortcut it installs.


For the league checks, run these from the repository root after `npm ci` in `threejs/`.

```sh
python3 bin/test_threejs_league.py
node --test threejs/league.test.js threejs/manager.test.js
(cd sim && cargo test --locked --no-fail-fast -p bb_league --example three_league)
python3 bin/check_threejs_league.py
```

The Rust tests also play whole practice games as the viewer does, with repeated requests and pitches
taken back. Every pitch, every box score and the final log must equal the same game played straight
through without graphics. `manager.test.js` loses calls and answers in every order around a pitching
change, and the pitches shown must stay the ones the simulator has.

The endpoint tests include stopping a delayed child before it commits a
SQLite transaction and a normal retry. The last command is an opt-in end-to-end
check using Python Playwright and Chromium with WebGL 2. It starts a private
launcher with temporary saves, checks the first-upgrade notice, holds and
releases a real lock, watches one scheduled game, plays ahead and stops, copies the league, retries a
stale request, checks both clubs and their recorded final, returns to the
exhibition, then replays and reloads the game. Allow several minutes.

For a shorter keyboard and touch walkthrough, run `python3 bin/check_threejs_ui.py`
with the same tools. It starts a private launcher and a new league without
prior seasons, inspects the roster at 320 pixels wide, manages on a landscape
phone and checks the return to the exhibition on desktop. The
[interface study](research/in-game-ui.md#launcher-comparisons) shows the
same views before and after the redesign.

`python3 bin/test_threejs_launcher.py` covers seed and argument handling, the update
check, one-time restart in terminal and window modes, saving and
listing, serving and stopping. With Rust installed, it checks that one seed exports identical bytes
twice. After `npm ci` in `threejs/`, it also checks that the model and textures load after reopening a save.
Run `cargo test --manifest-path sim/Cargo.toml --release -p bb_game --example three_replay` to check
the exporter, including walk-offs, extra innings, every player's ratings and body, pickoffs that end an inning
and a game starting in inning 31.
Set `BB_SKIP_SLOW=1` to skip the export check.
