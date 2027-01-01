# First-base receiving in live games

The question is how often a throw becomes an out, including when a runner beats a clean catch. No out rate or throw class goes into a player's decisions. The game records the movement first. A separate report compares the results.

**How to use the comparison.** A large statistical gap is a reason to review the plays. First check that the two samples include similar throws, distances, fielders and runner margins. Then look for a repeated physical error in what the player could see, where he stepped, what the ball hit and when he had control. A plausible miss stands. An out with a forearm through a thigh still needs work. A difference of a point or two by itself is no reason to change a player’s movement, reach, decision or timing.

## Can the defense still get the out?

At `94fbb812`, a missed first base [keeps the first baseman’s shoe check active](../first-base.md#a-missed-bag-and-a-turn-back) during his initial possession. All four games with neither an out nor a runner touch at first had byte-identical replays to `94d821f1`. In two games the first baseman recovered the ball but never got back to the bag. In the other two the ball went out of play.

| Game seed | Viewer pitch | What happened after the miss |
| ---: | ---: | --- |
| 231 | 53 | Pickup at 6.655137 s. The closest shoe was the left, 3.679 m from first. |
| 273 | 97 | Ball out of play at 4.435294 s. No pickup. |
| 1000003059 | 127 | Pickup at 7.430399 s. The closest shoe was the right, 13.272 m from first. |
| 1000003256 | 234 | Ball out of play at 6.453796 s after a rim strike. No pickup. |

These are the **receiver’s** visible shoe gaps from pickup through the end of the recording, including the recorded frames and samples every 0.1 ms. All 3,150 surface measurements at recorded samples agreed with Rust. The [three turns below](#three-turns-past-first) show the **runner’s** gaps earlier in the same plays. Recording on and off gave identical facts, calls, logs and digests in all four games.

## Three turns past first

From `7d96ba84` to `7f053a88`, all 5,744 throws in the two 300-game sets matched by game seed and pitch. The [eight-foot check](#measuring-a-throw) changed no throw classes. The same 5,372 throws produced outs at first, including 4,598 of 4,885 in the comparison. The only CSV differences were three missing runner touches. These were late turns on loose balls. Preserving the full stride changed where the right shoe landed. A fourth play with neither an out nor a measured runner touch (seed 273, CSV play 96) was already present.

**[Watch the three turns at quarter speed](../media/motion/1133-first-base-return.mp4)** after the walk back, starting about 7.5 seconds into the clip. These games use average players. The viewer counts pitches from one. The CSV counts from zero.

| Game seed | Viewer pitch | CSV play | Previous touch (s) | New closest shoe gap | Ball and runner |
| ---: | ---: | ---: | ---: | ---: | --- |
| 231 | 53 | 52 | 4.847957 | 83.7 mm | High miss. Pickup 16.7 ms earlier. Slide into second. |
| 1000003059 | 127 | 126 | 4.752599 | 21.1 mm | Miss. Pickup 16.7 ms earlier. Slide into second. |
| 1000003256 | 234 | 233 | 4.754041 | 4.4 mm | Rim strike. The ball goes out of play and the runner is awarded second. |

The inspector previously showed “Safe at first” on all three. It now shows no first-base ruling. Each runner finishes on second in both builds. Recording on and off gave identical facts, calls, logs and game digests on the revised build. The visible shoe gaps above are minima sampled every 0.1 ms from 4.2 to 5.2 s. Across both versions of the three plays, all 4,941 mesh measurements from 4.1 to 5.4 s agreed with Rust and the soles stayed fixed over 657 planted intervals.

Player contact remains visible. Over the whole recorded first-base movement, the largest overlaps on those three plays changed from 219.3 to 95.8 mm, 123.3 to 104.7 mm and 255.6 to 105.2 mm respectively. The new peaks are arm contacts. Use the full movement for this comparison because there is no longer a safe call to split it in two.

## Low throws and body contact at `cdcfdcf6`

**Start with the movement.** In the [24 roster games](../first-base.md#exhibition-results-at-cdcfdcf6) there were ten catches after a bounce. On seven, the glove forearm crossed the first baseman's leg before the bounce. On 200 plays that ended in outs in both builds, the two players overlapped after the call on 31 plays before and three after. The tag in game 10, pitch 208 shows why it is important to check the legs even when the torsos stay clear.

The following are **separate games with average fielders**. The 600 starting seeds and [selection rules](#sample) are the same. Of 5,744 throws, 809 came from other positions and 50 were outside the comparison. The two sets gave 2,263 outs on 2,404 opportunities and 2,335 on 2,481. The overall result hides a different mix of throws. For example, 87.04% were on target against 81.50% in the MLB sample. Long bounces made up 0.94% against 2.94%. The samples are small in the difficult categories and the game's [zones](#measuring-a-throw) are estimates.

| Throw | Before `52906c1a` | After `cdcfdcf6` | MLB 2024 |
| --- | ---: | ---: | ---: |
| All | 4,606/4,927 (93.48%) | 4,598/4,885 (94.12%) | 15,725/16,626 (94.58%) |
| On Target | 4,135/4,279 (96.63%) | 4,137/4,252 (97.30%) | 13,308/13,551 (98.21%) |
| Low | 65/89 (73.03%) | 68/89 (76.40%) | 417/479 (87.06%) |
| High | 256/310 (82.58%) | 249/299 (83.28%) | 764/848 (90.09%) |
| Wide | 89/137 (64.96%) | 79/136 (58.09%) | 719/909 (79.10%) |
| Scoop | 41/60 (68.33%) | 46/63 (73.02%) | 226/350 (64.57%) |
| Bounce | 20/52 (38.46%) | 19/46 (41.30%) | 291/489 (59.51%) |
| Beyond | 5/46 (10.87%) | 5/50 (10.00%) | — |

### Which plays need review

**Wide throws.** Separate the two sides of the line from the thrower to first. On the thrower's left (negative `wide`), there were 70 catches in 74 tries, but only 36 outs. On 15 catches the runner touched at least 0.2 s after control and still beat the return. This happened seven times in the first set and eight in the second. Look at where the trailing foot landed and how soon the receiver could reverse direction. The time alone cannot tell us whether he could have made it.

On the thrower's right (positive `wide`), there were 46 catches and 43 outs in 62 tries. All eight lost catches on matching wide throws were on this side, five in the first set and three in the second. Six hit the rim 0.27–20.91 ms before the previous pocket entry. Two missed entirely. All eight changed the call. On 102 wide throws caught off first in the earlier build and caught again, outs went from 69 to 70. Review the path into the glove separately from the return to the bag.

**Long bounces.** Of 27 safe calls, 11 were misses, three hit the rim and one hit the runner. Twelve balls were caught. In nine of those twelve the runner was already there by pocket entry, and two more arrived during closure. Check where and when the ball first hit dirt, how it came up and how late the throw was. A different step back to first cannot rescue a catch made after the runner touched.

**Low balls and scoops.** Of the 21 safe calls on low throws, nine hit the rim, three missed and nine were caught. Five other low throws led to outs after a failed catch. On scoops, 59 direct catches produced 46 outs. On 13 the runner beat a catch or return. The game can classify a throw as low at eight feet even if it later bounces. Use the actual bounce to study movement.

**High throws.** Of 50 safe calls, 32 missed, twelve hit the rim, one hit the receiver and five were caught. The matching sample lost three direct catches and gained none. Check the read and the feet before takeoff. An unreachable ball can be a reasonable miss.

### Control and first-base touches

| Throw | Direct catches, before → after | Foot on first at control, before → after |
| --- | ---: | ---: |
| All | 4,690 → 4,693 | 3,878 → 3,865 |
| On Target | 4,154 → 4,164 | 3,579 → 3,568 |
| Low | 67 → 72 | 39 → 43 |
| High | 262 → 254 | 208 → 201 |
| Wide | 126 → 116 | 3 → 4 |
| Scoop | 50 → 59 | 28 → 32 |
| Bounce | 31 → 28 | 21 → 17 |
| Beyond | 21 → 22 | 0 → 0 |

The runner was safe on 115 direct catches. The first shoe arrived by pocket entry on 25, during closure on 11, less than 0.2 s after control on 49 and at least 0.2 s later on 30. The defense got 20 outs after missed catches.

### Changes on comparable throws

Match the game, pitch, thrower's position, class, height and signed miss as printed to four decimal places. Counts are gains / losses. Changed plays can change later innings. Even on matches these fields cannot prove identical flights. The [six filmed examples](../first-base.md#low-throws-and-close-passes-at-first) also compare the incoming flight samples.

| Throw | Matched | Outs | Direct catches | On first at control |
| --- | ---: | ---: | ---: | ---: |
| All | 4,559 | 55 / 30 | 62 / 29 | 64 / 53 |
| On Target | 3,964 | 41 / 14 | 46 / 13 | 50 / 45 |
| Low | 84 | 7 / 4 | 8 / 3 | 8 / 2 |
| High | 287 | 0 / 2 | 0 / 3 | 0 / 2 |
| Wide | 124 | 1 / 8 | 0 / 8 | 2 / 1 |
| Scoop | 56 | 5 / 2 | 7 / 2 | 4 / 1 |
| Bounce | 44 | 1 / 0 | 1 / 0 | 0 / 2 |

## Four builds on the same 600 starting seeds

**The defense made 4,606 outs on 4,927 throws (93.48%) at `6338e1e7`.** The starting point (`4c9c1deb`) reproduced 4,565 on 4,902 (93.13%). High and wide throws improved. Low throws and scoops got worse. The two 300-game sets went from 2,250/2,413 to 2,272/2,429 and from 2,315/2,489 to 2,334/2,498. These are full games, so the later throws can differ.

The new build recorded 5,776 attempts. Excluding 803 from other positions and 46 outside the comparison leaves 4,927. The [sample and definitions](#sample) apply to every column. A fresh download of the 263 Savant reports moved one out from high to on target compared with the earlier table. The total stayed the same.

| Throw | Starting point | First revision | New stance | Elbow change | MLB 2024 |
| --- | ---: | ---: | ---: | ---: | ---: |
| All | 4,565/4,902 (93.13%) | 4,514/4,879 (92.52%) | 4,640/4,909 (94.52%) | 4,606/4,927 (93.48%) | 15,725/16,626 (94.58%) |
| On Target | 4,127/4,272 (96.61%) | 4,094/4,233 (96.72%) | 4,168/4,270 (97.61%) | 4,135/4,279 (96.63%) | 13,308/13,551 (98.21%) |
| Low | 69/89 (77.53%) | 71/95 (74.74%) | 69/89 (77.53%) | 65/89 (73.03%) | 417/479 (87.06%) |
| High | 224/290 (77.24%) | 217/297 (73.06%) | 249/301 (82.72%) | 256/310 (82.58%) | 764/848 (90.09%) |
| Wide | 84/144 (58.33%) | 68/142 (47.89%) | 87/138 (63.04%) | 89/137 (64.96%) | 719/909 (79.10%) |
| Scoop | 42/57 (73.68%) | 44/62 (70.97%) | 47/61 (77.05%) | 41/60 (68.33%) | 226/350 (64.57%) |
| Bounce | 19/50 (38.00%) | 20/50 (40.00%) | 20/50 (40.00%) | 20/52 (38.46%) | 291/489 (59.51%) |
| Beyond | 6/50 (12.00%) | 4/53 (7.55%) | 5/47 (10.64%) | 5/46 (10.87%) | — |

The first revision (`09c49e40`) introduced the approach to a hop, a return with either foot, a fair-side stance and motion through first. It lost 79 outs and gained 53 on 4,349 matching throws. Stepping toward the infield on every throw could leave too little time for a lateral correction or a jump.

The second revision (`5bf2e066`) lets him commit to a sideways step, reverse a supported shuffle on a new read and set his feet before jumping. It also opens a lane for a low pick by turning the free foot. The overall out rate reached 94.52%. Matching the starting build on 4,473 throws, he gained 87 outs and lost 27. But the forearm could still pass through a leg to reach a low ball. The third revision (`6338e1e7`) changes how he positions the elbow. All three revisions keep the pocket dimensions and 25 ms closure time unchanged. No out rate or throw class enters the player’s decisions.

### Where the ball and feet were

Counts below follow the four game columns above, from left to right. The denominator for each count is the number of throws in that column’s out rate. A catch can leave both feet off the bag, or the runner can arrive during closure. A missed catch can still lead to a recovered out.

| Throw | Direct control | Foot on first at control |
| --- | ---: | ---: |
| All | 4,678 → 4,622 → 4,736 → 4,690 | 4,006 → 3,780 → 3,901 → 3,878 |
| On Target | 4,156 → 4,119 → 4,189 → 4,154 | 3,720 → 3,501 → 3,602 → 3,579 |
| Low | 75 → 77 → 75 → 67 | 48 → 46 → 44 → 39 |
| High | 229 → 225 → 255 → 262 | 191 → 183 → 202 → 208 |
| Wide | 130 → 111 → 127 → 126 | 2 → 2 → 3 → 3 |
| Scoop | 54 → 57 → 60 → 50 | 28 → 33 → 31 → 28 |
| Bounce | 34 → 33 → 30 → 31 | 17 → 15 → 19 → 21 |
| Beyond | 21 → 23 → 21 → 21 | 0 → 0 → 0 → 0 |

### Compare similar throws

The two game sets use the same starting seeds. Once an out changes, later pitches and whole innings can change. To isolate similar opportunities, join the CSV rows on seed, pitch, fielding position of the thrower, class, height and signed lateral miss at the report’s precision. This does not guarantee identical flights. Each cell gives gains / losses on matching rows, including changes after a miss. The [seven filmed examples](../first-base.md#seven-throws-before-and-after) check the actual incoming flight separately.

| Starting point to elbow change | Matched | Outs | Direct control | On first at control |
| --- | ---: | ---: | ---: | ---: |
| All | 4,355 | 79 / 68 | 66 / 76 | 182 / 318 |
| On Target | 3,807 | 51 / 51 | 45 / 52 | 164 / 295 |
| Low | 78 | 5 / 8 | 4 / 13 | 4 / 12 |
| High | 259 | 12 / 0 | 15 / 1 | 7 / 7 |
| Wide | 122 | 9 / 4 | 2 / 3 | 2 / 2 |
| Scoop | 49 | 1 / 4 | 0 / 5 | 3 / 2 |
| Bounce | 40 | 1 / 1 | 0 / 2 | 2 / 0 |

| Stance to elbow change alone | Matched | Outs | Direct control | On first at control |
| --- | ---: | ---: | ---: | ---: |
| All | 4,728 | 4 / 47 | 1 / 57 | 1 / 33 |
| On Target | 4,115 | 1 / 34 | 0 / 40 | 0 / 24 |
| Low | 87 | 3 / 7 | 1 / 9 | 1 / 7 |
| High | 292 | 0 / 0 | 0 / 0 | 0 / 0 |
| Wide | 129 | 0 / 0 | 0 / 0 | 0 / 0 |
| Scoop | 57 | 0 / 5 | 0 / 7 | 0 / 2 |
| Bounce | 48 | 0 / 1 | 0 / 1 | 0 / 0 |

**Recovery.** Among 562 matching throws caught off the bag in the starting build and caught again in the last build, outs rose from 475 to 495. On the 456 with a held touch in both, the median change in time from control to the touch was 32 ms earlier. For wide throws those numbers were 69 to 76 outs on 109 catches and 45 ms earlier on 60 returns. This comparison includes times of zero when the new stance kept a foot on first.

**Where the other runners beat him.** Of 4,690 direct catches (95.19%), 109 still left the runner safe, down from 141. The runner got there by pocket entry 26 times, during closure 15 times, under 0.2 s after control 42 times and at least 0.2 s later 26 times. That last count fell from 45 to 26 overall and from 25 to 17 on wide throws. The defense also made 25 outs after misses, down from 28. The count checks out as 4,690 − 109 + 25 = 4,606.

**The cost of avoiding the knees.** On 4,728 matching throws, the elbow change alone lost 57 direct catches and gained one. Of the 57, 27 struck the rim, 19 struck the receiver and 11 missed. Forty were classified on target. Those 40 crossed the reporting circle at a median height of 69 cm and could still descend before reaching the glove. On 22 of the 27 rim strikes, the rim met the ball before the old pocket entry. Look at the path into the catch as well as the final reach. In [24 separate games with rosters](../first-base.md#exhibition-results-at-6338e1e7), actual forearm and leg overlap fell from 470 to 172 sampled instants. The higher out rate in the stance column came with more arm and leg intersections.

**Slower elbow adjustment, tested separately.** In a diagnostic replay, keep the 233 recorded stances and reads from `5bf2e066` through control, impact or miss. Rebuild the arm at each tick, using the previous observation’s face and the recorded steering target. At 300°/s maximum change to the desired elbow swivel, the pocket differed by over 1 cm from the original stance build on 40 samples instead of 267, but forearm and leg overlap rose from 174 to 251 of 14,881 samples. At 540°/s those counts were 73 and 189. Favoring the previous elbow angle could reduce the count to 170 but increased the sum of penetration depths. These fixed paths stop at the old times, so the 174 differs from 172 in the full games. No settings from these experiments went into the game. A better approach needs to leave room for the forearm during the descent and keep the glove facing the throw.

**Different throw mix.** Weighting the six MLB rates by the game’s throw counts gives 96.15%. Weighting the game’s rates by MLB counts gives 91.20%, up from 90.77% at the starting point. Neither calculation controls for runner arrival times. The overall gap of 1.10 percentage points understates the difficulty on some throws.

## Results at `5e8ae93b`

The defense got **4,565 outs on 4,902 throws (93.13%)**. MLB got **15,725 on 16,626 (94.58%)**. The gap is about 1.5 percentage points. The first baseman caught 4,678 directly, but 141 runners still beat the play. The defense recovered 28 outs after misses.

| Throw | MLB outs | Game outs | Game direct catches |
| --- | ---: | ---: | ---: |
| All | 15,725/16,626 (94.58%) | 4,565/4,902 (93.13%) | 4,678/4,902 (95.43%) |
| On Target | 13,307/13,550 (98.21%) | 4,127/4,272 (96.61%) | 4,156/4,272 (97.28%) |
| High | 765/849 (90.11%) | 224/290 (77.24%) | 229/290 (78.97%) |
| Low | 417/479 (87.06%) | 69/89 (77.53%) | 75/89 (84.27%) |
| Wide | 719/909 (79.10%) | 84/144 (58.33%) | 130/144 (90.28%) |
| Scoop | 226/350 (64.57%) | 42/57 (73.68%) | 54/57 (94.74%) |
| Bounce | 291/489 (59.51%) | 19/50 (38.00%) | 34/50 (68.00%) |
| Beyond | — | 6/50 (12.00%) | 21/50 (42.00%) |

Keeping the game’s mix of throws and applying the MLB out rate for each class gives 96.18%. Applying the game’s rates to the MLB mix gives 90.77%. This comparison does not adjust for how much time the runner had left.

The game counted 5,760 physical attempts from all positions. Of those, 808 came from other positions. The table lists 50 throws outside the area separately. The All row covers the other six rows.

## Stopping a shuffle

While trying to beat the batter to first, the holder used to skip the [stop used by other infielders](2026-12-26-first-then-second.md). The [shuffle study](2026-12-23-stop-out-of-the-shuffle.md) describes the measurement and its limits. The first baseman now checks for a support foot in the most recent live stance. On a slow reversal he can plant and turn back with the ball. This affects the next step. It awards no touch. [Watch both returns](../first-base.md#turning-back-to-first).

The previous 600 games (`3a28ebed`) repeated the earlier 4,535 outs on 4,898 throws exactly, including the times on all 5,464 controlled throws across all positions. On 31 wide catches where the runner was safe, the first baseman had at least 0.2 s after control. I replayed each game with recording on and checked that control and runner contact times matched the report. On 30 of those 31 he was still moving away from first at the tick nearest control. The measure was the horizontal component of his velocity away from the bag, counting speeds over 0.05 m/s. The median gap between his nearest shoe and first at the tick nearest runner contact was 52 cm.

After the change, 4,814 rows matched on seed, pitch, throwing position, class, height and lateral miss at the report’s precision. The first impact type and time matched in all of them. All 4,596 direct catches in those rows had identical control times. The defense **gained 24 outs and lost one**. Twenty gains followed direct catches and four followed recoveries. The loss followed a rim strike. The return after pickup took 50 ms longer and the runner beat it by 17 ms. A different stop can change which foot reaches the bag first. Earlier outs change later innings, so these paired counts and the change in totals answer different questions.

## What still costs outs

Of 141 runners who beat a direct catch, 30 reached first by pocket entry, 18 during closure, 48 under 0.2 s after control and 45 at least 0.2 s after control. The split at 0.2 s is for diagnosis only.

**Wide throws.** The first baseman caught 130 of 144. He had a foot on the bag at control on just two. Of the 46 catches with the runner safe, 25 left him at least 0.2 s. Distance, momentum and the available tag path still matter. The game also produces relatively few wide throws compared with MLB.

**High throws.** On 66 safe plays, 40 balls missed, 19 hit the rim, one hit the receiver and six were caught. A jump still needs two planted feet and a stationary start.

**Routine throws.** Even the on-target class includes balls descending toward the dirt after they enter the 8 ft circle. Of 145 safe plays, 51 were direct catches and 55 were rim strikes. Compare the ball height at the circle with the height when the mitt gets there.

## Earlier results

The first revision using the live read, deeper bend and first bounce (`95ac4945`) got 4,449 outs on 4,937 throws (90.12%). The wider stretch, earlier return and jump preparation (`350e245c`) got 4,521 on 4,914 (92.00%). The next change gives the pivot room for a small shift of the hips and lets the player straighten his knees to reach overhead. High throws went from 201 outs on 291 to 223 on 292. Wide throws remained difficult.

Earlier outs can change the rest of an inning. As a cross-check, 4,700 releases appeared in both of the last two sets with the same seed, pitch, throwing position, class, height and lateral miss at the report’s precision. On that subset the new footwork gained 37 outs and lost four. In 917 cases it put the shoe on first at control where it had previously been off or the catch had failed. In 27 the reverse happened. Matching these fields cannot guarantee identical motion or remove selection effects. Use the full samples for the rates.

## Sample

- **MLB.** [Baseball Savant first-base receiving](https://baseballsavant.mlb.com/leaderboard/first-base-scoops-receiving), 2024 regular season. All 263 thrower downloads, bases empty, throws from second basemen, shortstops and third basemen. Include late throws. Use the published throw type and field-out flag. MLB records 15,725 outs in 16,626 opportunities. It doesn't supply an equivalent to the game's pocket-entry and closure test.
- **Game.** Two standard sets of 300 games with average players, using the optional physical rules. The initial measurements used the games command’s Rust functions with extra logging of event times. The regular CLI now includes the times in its report. Limit the comparison to the same three positions. The game measures the initial direct throw after a fair grounded ball with only a batter-runner. Include recovered outs and late throws. A direct catch requires a pocket entry followed by control. The game can record either a catch without an out or an out without a direct catch.
- **Limits.** The game and Savant have different players, parks, throw selection, runner margins and tracking methods. Savant sees throws that come near first. The game also reports throws outside the comparison. The two populations are close enough to locate weaknesses. A similar overall percentage alone cannot establish realistic fielding.

## Measuring a throw

[Statcast's explanation](https://tangotiger.com/index.php/site/article/statcast-1b-scoops-and-more) describes circles at 5 and 8 feet. The [game report](../../sim/crates/bb_cli/src/game_lab/first_base.rs) uses the flight before the first impact. At the 8 ft perimeter, measure ball height and project the lateral miss from the release point. Above 7 ft counts as high, below 1 ft as low, and a lateral miss over 5 ft in between as wide. A ball still in the air here may bounce later. Its class stays the same.

**A throw can enter and leave the circle between two samples.** The report now checks closest approach along each interpolated flight segment, stopping at the first impact or miss. It finds the first entry on the way in. A tangent counts. For example, at 30 m/s, samples 10 ms apart can be 150 mm either side of the closest point and both outside. With a lateral offset of 2.436 m and height of 1.2 m, this is a wide throw even without a sample at the midpoint. At 2.438401 m the same flight stays outside. The regression runs at first and third. This changes reporting only.

For a throw that hits the ground before this circle, use the distance from first at ground contact. A first bounce closer than 15 ft counts as a scoop, a more distant one as a bounce, provided the incoming throw is headed within 8 ft. In the 2024 data with release coordinates, the 435 scoops landed 8.00–14.99 ft from first and the 609 bounces landed 15.02 ft or farther away. Savant's exact handling of combinations like high and wide can differ. Treat game classes as estimates. The 15 m limit on playing a hop with the moving glove is a separate gameplay decision.

## Reproduce

Use a new folder for the reports. Each CSV contains one row per eligible release with the game seed, zero-based pitch, thrower's position, estimated class, height and signed lateral miss in metres, first player or mitt contact, direct control, bag contact at control and out at first. The columns `impact_s`, `control_s`, `runner_s`, `held_touch_s` and `tag_s` give the actual pitch-clock seconds. A blank means that event was absent. For example, an out can end the race before the runner touches. Reusing a CSV name fails. Combining overlapping samples also fails.

```sh
work=$(mktemp -d)
(cd sim && cargo build --release --locked --no-default-features -p bb_cli --bin sim-cli)
for seed in 0 1000
do
  sim/target/release/sim-cli games --n 300 --seed "$seed" --physical-first-base \
    --first-base-csv "$work/$seed.csv"
done
python3 analysis/statcast/throws_to_first.py 2024 --cache "$work/savant" \
  --physical "$work/0.csv" "$work/1000.csv"
```

For a paired comparison, save both sets in a different directory for each build. The following uses the Python standard library. Give it the two directories in order.

```sh
python3 - "$before" "$after" <<'PYTHON'
import csv, pathlib, sys

def throws(folder):
    result = {}
    for name in ("0.csv", "1000.csv"):
        with (pathlib.Path(folder) / name).open() as f:
            for r in csv.DictReader(f):
                if r["pos"] in ("4", "5", "6") and r["kind"] != "Beyond":
                    key = tuple(r[k] for k in ("seed", "play", "pos", "kind", "z", "wide"))
                    assert key not in result
                    result[key] = r
    return result

a, b = map(throws, sys.argv[1:])
both = a.keys() & b.keys()
for kind in ["All"] + sorted({key[3] for key in both}):
    pairs = [(a[k], b[k]) for k in both if kind == "All" or k[3] == kind]
    print(kind, len(pairs), "matched")
    for field in ("out", "control", "on_at_control"):
        gains = sum(x[field] < y[field] for x, y in pairs)
        losses = sum(x[field] > y[field] for x, y in pairs)
        print(field, gains, "gained", losses, "lost")
for sign in (-1, 1):
    wide = [r for r in b.values() if r["kind"] == "Wide" and sign * float(r["wide"]) > 0]
    losses = [b[k]["impact"] for k in both if k[3] == "Wide" and sign * float(k[5]) > 0
              and a[k]["control"] == "1" and b[k]["control"] == "0"]
    late = [r for r in wide if r["control"] == "1" and r["out"] == "0" and r["runner_s"]
            and float(r["runner_s"]) >= float(r["control_s"]) + 0.2]
    print(sign, len(wide), "wide", sum(int(r["control"]) for r in wide), "caught",
          sum(int(r["out"]) for r in wide), "outs", len(late), "late returns", sorted(losses))
PYTHON
```

The [metrics ledger](../metrics-ledger.md#3-the-rows) tracks scoring in these games. The [replay check](../first-base.md#three-plays-to-watch) uses separate exhibitions with rosters. Do not add those throws to the 600-game comparison.
