# Fielders reach less far for a ball on the ground, and with a dive on the run (2026-12-25, #139)

**In short.** Our fielders got to too many hard ground balls. A man on his feet reached as far for a ball on the grass as for one at his shoulder, and a running man could dive as far past his run as a man who stands. Both now use measured reach. At the same ball speed and the same distance to go, .187 of ground balls get through our infield (MLB .185, before .132). Runs per team-game go 3.69 → 4.04 [3.69 → 4.08] (MLB about 4.4). Ground-ball hits go .246 → .262 [.239 → .270], and that is now above MLB's .242, because our batters hit too many balls where no infielder stands (#167). No value was fitted to a hit rate.

## 1. The issues, and what was already done

- **[#138](https://github.com/npatricksmith-oss/3d-baseball/issues/138)** (batters stop at first; runners do not go part way on flies) is already repaired on main. In 60 games (main with PR #803), batters who are safe at first on an infield ground ball cross the bag at 7.7–8.1 m/s and stop 8.3 m past it. On outfield hits they turn 2.6–6 m toward second. With fewer than two outs, runners on first go 6.8–22 m off the bag on a fly. How a runner stands while he waits is a viewer question (#245).
- **[#139](https://github.com/npatricksmith-oss/3d-baseball/issues/139)** (too few hits on ground balls) was partly repaired: the infielders' start ([note](2026-12-23-ground-ball-hits.md)) and the ground ([note](2026-12-25-ball-on-the-ground.md)). The hit rate was near MLB's, but for two reasons that cancelled: our infielders still reached too far, and our ground balls went where they do not stand.

## 2. How we know that they reached too far

Savant gives, for each ball, how far its fielder had to go. The sim's `gb_hit_probe` gives the same distance. `analysis/statcast/infield_range.py` now compares balls of the same speed and the same distance to go, on MLB's mix of the two (41,305 MLB ground balls of 2024, 7,410 of ours).

| Exit speed | Through: MLB | Before | After | Hit or error: MLB | Before | After |
| --- | --- | --- | --- | --- | --- | --- |
| All | .185 | .132 | .187 | .271 | .231 | .252 |
| Under 80 mph | .032 | .024 | .033 | .146 | .136 | .134 |
| 80–90 mph | .113 | .094 | .130 | .194 | .195 | .205 |
| 90–100 mph | .235 | .154 | .232 | .314 | .248 | .281 |
| 100 mph and up | .369 | .268 | .364 | .437 | .361 | .399 |

The largest error was on the hardest balls, and it is almost gone. The batter is still put out a little too often on hard balls that a man gets to: MLB has more errors and infield hits there. On our own balls .165 → .216 get through, more than on MLB's mix, because ours pass farther from a fielder.

**A correction to the data.** Savant's points on the field are the corners of 15-ft squares, not the ball's or the man's position. The script now adds half a square. The hit coordinates in Savant's search files are also 5–8° off for balls picked up on the right side, so the direction of an infield ball comes from the first file. The table of distances in the 2026-12-23 note used the corners.

## 3. The two causes

**A low ball.** The reach on his feet (1.0 m, and 0.4 m more with a stretch) comes from men who hold the arm level at the shoulder. The sim used it at every height. A hand on the floor gets less far:

| Source | Men | Fingertip to the floor, from the standing foot |
| --- | --- | --- |
| [Eriksrud et al. 2017](https://www.mdpi.com/2411-5142/2/3/28), Table 1 | 29, mean 1.80 m | 0.795 m, the best of three forward directions |
| [Eriksrud et al. 2019](https://www.frontiersin.org/articles/10.3389/fpsyg.2019.00756/full), Table 2 | 133, mean 1.78 m | 0.801 m |

For a big-league man of 1.86 m that is 0.82 m (`FLOOR_REACH`). At the shoulder (1.52 m up, 0.818 of his height, Drillis & Contini 1966) it stays 1.4 m. Between the two it grows evenly: that part is an estimate.

**A dive on the run.** The dive's 1.5 m comes from goalkeepers who dive from a stand. The sim added it to the run of a man at full speed. The [2026-12-22 note](2026-12-22-dive-on-the-run.md) has the sources: ahead, a dive gains only the arm (hand 0.96 m in front of the body, [Ficklin et al. 2016](https://pmc.ncbi.nlm.nih.gov/articles/PMC6188574/)); to the side, a running man pushes off at 2.13 m/s, not 3 m/s ([Wheeler & Sayers 2010](https://pmc.ncbi.nlm.nih.gov/articles/PMC3761717/)). That note did not change the game, because the dive alone made almost all dives stop: a man on his feet already reached farther than a dive. With both corrected, a dive has a use again.

Each part alone, on 4,000 MLB ground balls played with nobody on base (through the infield, MLB .175): before .091, dive only .128, both .145. These balls start with our fielders at the usual spots, and MLB's men move about 2 m from ball to ball, so this test is stricter than the table in §2.

## 4. What it does to games

Standard run, 300 games per seed set. Before is the ledger row of PR #803, and both versions have it. No rules warnings.

| Measure | Seed 0 | Seed 1000 | MLB |
| --- | --- | --- | --- |
| Runs/team-game | 3.69 → 4.04 | 3.69 → 4.08 | 4.4 |
| K% | 19.6 → 19.4 | 19.5 → 19.6 | |
| BB% | 11.6 → 11.8 | 11.9 → 12.0 | |
| HR/PA | 2.28 → 2.32 | 2.32 → 2.28 | |
| Reached on BIP | 27.9 → 29.4 | 27.0 → 29.1 | |
| GB hit | .246 → .262 | .239 → .270 | .242 |
| LD hit | .631 → .657 | .611 → .632 | .68 |
| FB hit | .073 → .076 | .072 → .075 | .13 |

**Outfield catches** stay close to Statcast, and a little nearer than before (`catch_grid`, 400 games each):

| Balls near the line where MLB catches half | MLB | Before | After |
| --- | --- | --- | --- |
| Up to 10 ft easier | .754 | .845 | .811 |
| Up to 10 ft harder | .251 | .346 | .308 |

Short liners (3.2–3.6 s after the pitch) are now caught 2–3 ft short of MLB, before 1 ft.

**Dives** (`dive_probe`, 150 games): 2.3 → 1.4 a game, 39% → 30% with the ball in the glove. Our estimate for real games is 2 to 3 ([note](2026-11-13-dive-rate.md)), so this is now low.

## 5. What did not change

- A thrown ball, and a ball beside a man who is down, keep the old reach.
- The runners' guess of whether a ball will be caught is fitted to Statcast, so it keeps its own dive. A trial that changed it too broke that fit.
- The fielder's plan on his feet still aims to have the ball within 0.7 m at every height.

Three older faults showed on the new plays and are corrected here. In a rundown, a receiver too far away for a throw made the race calculation go on for ever, and the game stopped (`rundown_throw_outs`). After a missed dive the first and third basemen gave the cutoff job back and forth every 0.3 s; now a man who is out stays out until he knows that the other is out too, and then the man for that outfielder keeps the job (`stays_home`). A runner who got up to sliding speed only on his last step "slid" when he was already on the bag. The numbers in §4 are from before these three; all are rare. On the code with the last two corrected, runs are 4.05 [4.05] and ground-ball hits .262 [.269].

## 6. Open

- **Ground-ball hits are now above MLB's.** At the same speed and distance the fielding agrees, so what is left is the direction of our ground balls: too many up the middle, too few pulled (#167).
- **Infield hits and errors.** On hard balls almost straight at a man, MLB has more errors than we do (#182).
- **Dives are now too few.** `MIGHT_GET_P` (when an infielder goes for a ball he will probably miss) has no source.
- **The viewer draws a caught ground-ball dive as a stop on one knee.** It draws a full-length dive only for a ball more than 1.7 m from his body. In 24 games with average players and 24 with real ones, no caught ground ball was farther than 1.43 m, because his body now goes with his run.
- MLB's infielders move for each batter. Ours have one spot for each side and base state.

## 7. To repeat it

```
cargo run --release -p bb_game --example gb_hit_probe -- 0 100 > <dir>/g_0.csv    (and 100 100, 200 100)
python3 -I analysis/statcast/infield_range.py <Savant OAA files> <Savant ground-ball files> <dir>
cargo run --release -p bb_game --example catch_grid -- 0 200
cargo run --release -p bb_game --example dive_probe -- 150 1000
```

Tests: `live/tests/infield_reach_tests.rs`.
