# The computer warms up its relievers

**In short.** A computer manager's reliever must now warm up before he comes in, by the same clock
and with the same penalty as a person's (#817). The viewer shows the hand of whoever is throwing for
the other club. Scoring, strikeouts and the number of pitchers stay where they were. What changes is
what you see: a man getting ready an inning ahead, and a starter who has to face another batter
because nobody is ready.

## What he does

Before each pitch the computer asks if it will need a reliever soon (`relief_needed` in
`bb_game::manager`):

- his pitcher is tired, whatever the manager's style, or would come out as things stand,
- or if the runners on base scored,
- or after one more inning (16 pitches and four batters, as the bench coach counts it),
- or, without a designated hitter, his pitcher is due to bat late in the game, or was batted for.
  He sends up the pinch hitter only if a man will be ready to follow, or his pitcher is worse off.

He then gets the man his usual rules would pick for that inning throwing, unless someone who suits
the spot is already throwing or loose. The closer's and the setup men's spots are theirs. Elsewhere a
middle or a long man will do for the other.

When it is time to change, the man for the spot comes in if he lacks no more than four warm-up
pitches, or else whoever is loosest. A man who needs rest is not used just because he
is warm (a person may have had him throw before he handed the club over). With nobody loose he waits, unless his pitcher is more tired
than the cold man would seem on the same scale (agent-models §2.5). So he takes a cold arm only
before an exhausted one.

**Style.** Each style already moves the pitch count and the runs at which a starter comes out, so a
quick hook also gets a man up sooner. He takes the chance on a cold arm a little sooner too. With the
game on the line (from the seventh, one run behind to three ahead, a runner on) nobody's style keeps
a starter in longer than usual.

The sizes (four pitches, 16 pitches an inning, the four batters before the pitcher's turn) are [E].

## Whole games, before and after

300 games for each seed set, `sim-cli games`, measured 2026-12-27 on main `a1878f7c` (with bunts, manager signs and
PR #852) and on this change on top of it (`16f3ba2a`).

| Measure | Seed 0 | Seed 1000 |
|:---|:---|:---|
| Runs a team-game | 4.52 → 4.38 | 4.40 → 4.40 |
| K% | 19.9 → 19.8 | 19.4 → 19.4 |
| BB% | 9.9 → 9.9 | 9.8 → 9.8 |
| HR/PA | 2.60 → 2.56 | 2.54 → 2.53 |
| Reached on balls in play | 32.8 → 32.4 | 31.9 → 32.1 |
| Pitchers a team-game | 4.73 → 4.68 | 4.63 → 4.62 |
| Starter's innings | 5.36 → 5.41 | 5.37 → 5.42 |
| Starter's pitches | 83.7 → 84.3 | 82.5 → 83.4 |

No rules warnings. The starter stays about one pitch and 0.05 innings longer. He did in all eight sets we
played, so that is an effect of the change. Runs go both ways: down 0.14 in one
set and level in the other. On three earlier versions of main the same change gave +0.03 and −0.05 (`2d8b54e5`),
+0.19 and −0.04 (`f310e4de`), and −0.06 and +0.02 (`9e5db65b`). The eight sets average −0.01.

## The clubs' habits again

`cargo run --release --locked -p bb_league --example manager_styles -- 60 2`, the run of the
[style note](2026-12-24-manager-styles.md), on main `9e5db65b` (before PR #810) and on this change on top of it: 60
games, 120 team-games a row, one number for a team-game. "Not quite loose" counts relievers who came in
lacking up to six warm-up pitches, "Cold" those who lacked more. Nobody is in both.

| Style | Starter's pitches | Pitchers | Pinch hitters | Pinch runners | Late field changes | Intentional walks | Steal tries | Runs | Not quite loose | Cold |
|:---|:---|:---|:---|:---|:---|:---|:---|:---|:---|:---|
| No club | 85.5 → 86.4 | 3.83 → 3.93 | 0.71 → 0.75 | 0.07 → 0.08 | 0.26 → 0.25 | 0.00 → 0.00 | 0.88 → 0.88 | 2.88 → 3.05 | 0.13 | 0.03 |
| Balanced | 85.5 → 86.4 | 3.87 → 3.83 | 0.71 → 0.75 | 0.08 → 0.11 | 0.27 → 0.28 | 0.07 → 0.13 | 0.91 → 0.83 | 2.92 → 3.05 | 0.12 | 0.03 |
| Quick hook | 79.3 → 79.5 | 4.45 → 4.33 | 0.82 → 0.88 | 0.17 → 0.20 | 0.28 → 0.27 | 0.13 → 0.13 | 0.88 → 0.86 | 3.01 → 3.12 | 0.19 | 0.02 |
| Trusts his starters | 91.1 → 90.7 | 3.65 → 3.79 | 0.68 → 0.72 | 0.08 → 0.12 | 0.24 → 0.27 | 0.17 → 0.14 | 0.88 → 0.83 | 2.96 → 2.85 | 0.13 | 0.00 |
| Uses his bench | 85.5 → 86.5 | 4.01 → 3.98 | 1.21 → 1.23 | 0.13 → 0.12 | 0.37 → 0.34 | 0.09 → 0.12 | 0.88 → 0.86 | 3.14 → 3.34 | 0.15 | 0.03 |
| Bold on the bases | 85.9 → 86.7 | 3.93 → 3.91 | 0.72 → 0.75 | 0.11 → 0.15 | 0.24 → 0.27 | 0.10 → 0.13 | 1.23 → 1.29 | 3.03 → 3.13 | 0.13 | 0.03 |
| By the numbers | 83.5 → 84.3 | 4.09 → 4.24 | 0.95 → 0.99 | 0.17 → 0.19 | 0.38 → 0.38 | 0.00 → 0.00 | 0.96 → 0.93 | 3.08 → 3.11 | 0.16 | 0.04 |
| Old school | 88.6 → 88.9 | 3.85 → 3.99 | 0.66 → 0.71 | 0.09 → 0.11 | 0.22 → 0.21 | 0.18 → 0.23 | 0.74 → 0.75 | 3.18 → 3.29 | 0.12 | 0.01 |

- **The styles keep their character.** A quick hook takes his starter out about 11 pitches sooner than a
  manager who trusts his starters. Starters' pitches stay inside the range of the 30 clubs of 2024 (75.1 to
  91.9).
- **Several styles use fewer pitchers than any club of 2024 did (3.97 to 4.68): four of the seven on main
  and three with this change.** The count fell on main since the style note was measured, together
  with runs. This change moves it by −0.12 to +0.15, both ways. The fall on main is not traced here.
- Pinch hitters, pinch runners, field changes, walks and steal tries move by no more than the luck of
  120 team-games.
- **A cold arm is rare.** There are 12 to 19 relievers a few pitches short, and 0 to 4 cold ones, for each
  100 team-games. No source says how often that happens in the major leagues.
- The most pitches by any pitcher in a game average 86 to 95, so nobody is left out there.

## Checks

`bb_game::bullpen` tests look at every moment of whole games between managers of all seven styles: a
new pitcher is exactly as warm as his time in the bullpen made him; no worn-out pitcher is on the
mound with rested relievers all sitting; with nobody loose the manager waits for a pitcher who can go
on and replaces one who cannot. A person who takes over finds the same men throwing.

## Not built

- The computer does not visit the mound to win time, as a person can.
- A reliever who warmed up and did not pitch carries nothing of it to the next day.
- Pinch hitters and relievers for the hand of the opponent (#819).
