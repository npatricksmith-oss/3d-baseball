# The hundred years before Season 1

A new league can start with a century of made-up baseball: 1927 to 2026, with champions, stars, feuds,
curses, lucky bats, newspapers, interviews and a Hall of Fame. Nathan asked for it on 2026-12-24: "dwarf
fortress like history generator except for 100 years of fictional baseball history". All people, clubs
and newspapers are invented.

How to use it: [the launcher guide](threejs-launcher.md#the-hundred-years-before-season-1).

## 1. What Dwarf Fortress does, and what we took

| In Dwarf Fortress | In the league |
| :--- | :--- |
| The world runs like a large strategy game that nobody plays, and "history is just a record of that" ([wiki, World generation](https://dwarffortresswiki.org/index.php/World_generation#History)) | Seasons, careers, trades and quarrels are played out year by year with simple rules. The history is the record of them |
| Only important figures are followed one by one. The rest of the population is a number ([wiki, Historical figure](https://dwarffortresswiki.org/index.php/DF2014:Historical_figure)) | About 3,900 people have a page: regular players, managers, owners, writers and some fans. Bench players are not named |
| Legends mode gives each figure, place and object a page of links ([wiki, Legends](https://dwarffortresswiki.org/index.php/Legends)) | Each person, club, season, front page, interview, feud, curse and lucky thing has a page of links |
| The record must be searched for its good moments, and can be dull (its maker, [same page](https://dwarffortresswiki.org/index.php/World_generation#History)). A raw log almost never has the shape of a story ([Emily Short on James Ryan's thesis](https://emshort.blog/2019/05/21/curating-simulated-storyworlds-james-ryan/)) | An event can name the earlier event that caused it, so a story can be followed from its start to its end. Newspapers and interviews choose the best events and tell them |

## 2. Rules

1. **A legend, not the books.** The history never touches the league's own statistics, awards, records or
   Hall of Fame, which start at zero in Season 1. So [D3](league-spec.md) stands: a game that was not
   simulated gives no player statistics. The page for records says so to the reader.
2. **It gives nothing away and changes nothing.** A league with a history has the same players, schedule
   and results as the league of the same seed without one. A player's past is chosen from what every club can see
   (the public scouting view), never from his true ability.
3. **One source.** Every text is written from the events and the tables when a page is opened. So a name, a score
   or a year is the same on every page.
4. **The same seed gives the same history** (stream `Chronicle`, purpose 267).
5. **It ends in the present.** At the end of 2026 the clubs vote to put every player in one great draft.
   That is the draft that starts the league.

## 3. How it is made

Module `bb_league::chronicle` in `sim/crates/bb_league/src/chronicle/`:

| File | What it does |
| :--- | :--- |
| `world.rs` | Runs the hundred years: clubs begin, move and change their names; players arrive, improve, age, quarrel, are traded and stop; seasons and finals are played from the strength of the clubs |
| `mod.rs` | The data, the stored form, and the check of a file that comes from outside |
| `join.rs` | Gives the places of the last players of the history to players of the league |
| `tell.rs` | One sentence for each event, with links |
| `press.rs` | The front pages |
| `talk.rs` | The interviews. Each person has one of eight ways to talk |
| `pages.rs` | The pages and the search |
| `words.rs` | Names, towns, parks, headlines and other word lists |

- **Numbers.** A season's numbers follow the player's ability, his age and the period (few home runs in 1930, many
  strikeouts now). Wins equal losses in each season, and runs scored equal runs allowed. Player lines do not add up
  to the club's runs, because bench players have no lines.
- **Curses** begin when a club trades a great player away or offends somebody, last at least nine years, and end only with a title. A club can
  go into Season 1 with its curse.
- **The league's own players.** People who still play in 2026 have open places. A league fills them with its own players
  of the same role and about the same age and standing: name, birth year and home town are theirs. In a league
  of 30 clubs, about 390 players get a past. Up to eight have a famous father or grandfather in the history.

## 4. In the save

The optional table `chronicle` has two sealed parts: `history` (as it was made, without this league's
players) and `cast` (who got which place). A save without the table is a league without a history, so older saves open as before. The
first part alone can go to another league, which then chooses its own cast. A saved history is the file
`NAME.history` beside the leagues. The program checks every index in it before use and refuses a damaged file or one from a newer format.

Measured on 2026-12-24 on a cloud machine: making a league takes 0.9 s with a history and 0.6 s without. The save grows by about 0.7 MB.

## 5. The bridge

`three_league` (see [the launcher guide](threejs-launcher.md)):

- `create FILE "SEED new|none|HISTORY-FILE"`, `history FILE new|HISTORY-FILE`, `keep FILE HISTORY-FILE`.
  After the first two the view has `years`, one line for each year, for the display that counts up.
- `browse` answers `{"do":"past","page":KEY}` with `{key, kicker, title, player, blocks}`. A block is `head`, `text`, `list`, `table`,
  `row` (buttons), `paper` or `interview`. A link in a text is `[[key|words]]`.
- Keys: `home`, `papers1946`, `papere12`, `talks`, `talk3`, `hall`, `legends`, `a12` (a story), `r2` (a lucky thing), `seasons`, `y1946`,
  `clubs`, `c4`, `people`, `find:NAME`, `p17`, `records`.

`threejs/chronicle.js` draws the blocks. It writes no text of its own about the history.

## 6. The news since Season 1

The made-up century ends where the league begins. From Season 1 the newspapers and the interviews are about
the games that the league really plays (**Latest news** on the History screen). Module `chronicle::today`:

| File | What it does |
| :--- | :--- |
| `game.rs` | Reads a game's log: the box score, and each play that brought in a run |
| `story.rs` | Finds the stories of a day: 26 kinds, from an ordinary good game to a no-hitter, a comeback, a trade or a title. The rarest one goes on top |
| `copy.rs`, `quotes.rs` | The words: headlines, first and last paragraphs, and quotes for each of the eight ways to talk |
| `desk.rs` | Puts a front page together, and the winter edition with the awards |
| `talk.rs` | The interviews |

1. **Only facts from the save.** Scores, innings, numbers, places in the table, trades and awards come from the results, the game logs
   and the award list. What a text makes up happens away from the field: a quote, a pretzel man, the weather of December.
2. **Nothing is stored.** A page is written when it is opened, so every season that was played before this was built has its newspapers too.
   The save does not change.
3. **No page knows the future.** A front page uses only the results up to its day. It reads the same a year later (a test checks this).
4. **The past goes on.** With a history, the same newspapers and writers continue. A curse, an old title, a famous father or an old front page
   of the same date can come into a story. Without a history, the league still has its news.

Each day has a front page for the league, from the city of the best story, and one from the city of My club. Each week of play
has an interview with the man of the week, and one with a man of My club. The winter has the awards and
interviews with the winners and the new members of the Hall of Fame.

Keys: `news` (the newest month), `news2-0` (season 2, April), `issue2-14` (day 14), `issue2-14-7` (the paper of club 7's city),
`chat2-3` and `chat2-3-7` (week 3), `winter2`, `guest2-0`. A link `[[card41|words]]` opens the card of player 41.

Measured on 2026-12-24 on a cloud machine with 4 cores, which also played games at the time: a month page with 18 days (270 games) of a full league opens in
0.5 s, and a front page in 0.05 s.
