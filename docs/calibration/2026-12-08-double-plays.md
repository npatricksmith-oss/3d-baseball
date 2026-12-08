# Too many double plays: where the excess comes from (2026-12-08)

Measurement only. No game change. Main `19cb21b`. Branch `claude/project-thread-pk3clp`.

## 1. Result

- The sim turns 11.6–12.1% of double-play opportunities into ground-ball double plays (runner on first, fewer than two out). MLB 2024: 9.8% (Baseball-Reference situational batting, league row: 3,227 GIDP in 33,097 opportunities).
- **About four fifths of the excess is more ground balls, not better fielding.** A double-play chance (fair ground ball, runner on first, fewer than two out) comes from 34% of opportunities in the sim against 29.5% in MLB (9,757 Statcast 2024 chances over B-Ref's 33,097). Once the chance is there, the sim converts 34–35% against MLB's 33.1%. The sim's ground-ball share of balls in play is 54% (`sim-cli games`, 100 games, seed 0) against MLB's 42.7% (Savant league page, 2024, "GB %"). That is batting (launch angle), which this thread may not change.
- **The MLB figures by fielder in the ledger were wrong for the pitcher.** Statcast 2024 (non-bunt ground balls, runner on first, fewer than two out, first fielder from `hit_location`): pitcher 26.4%, first baseman 22.8%, second baseman 43.9%, third baseman 39.7%, shortstop 53.8%. The older 19.6% / 21.5% / 44.7% / 37.8% / 54.1% (FanGraphs 2025, read through the pivot note) put the pitcher 7 points too low.
- Sim by fielder (600 games, seeds 0–299 and 1000–1299): pitcher 50%, first baseman 30–34%, second baseman 45–47%, third baseman 34–36%, shortstop 50–54%. Only the pitcher is far off (about +24 points). The first baseman is about +10. The third baseman and shortstop are a little low. Net, these cancel to the near-MLB conversion above.
- **The runner's read at contact (0.25 s) is not the cause.** It acts on every fielder's double play the same way, and the shortstop, second and third basemen are at or under MLB. A quicker runner would push them further under.

## 2. The pitcher

- He fields 11% of chances against MLB's 6.3%: more balls up the middle (batting; pitcher-ground-balls note §7).
- At the same exit speed he still converts far more. DP / force only / batter only, %:

| Exit speed | MLB 2024 | Sim |
|---|---|---|
| under 70 mph | 19 / 17 / 42 | 42 / 22 / 16 |
| 70–85 | 32 / 18 / 33 | 50 / 24 / 8 |
| 85–95 | 46 / 12 / 20 | 55 / 28 / 3 |
| 95+ | 39 / 13 / 15 | 78 / 17 / 0 |

- On slow balls MLB pitchers throw to first more than they turn two. These are steep chops in both (MLB median launch −57°, sim −62°). MLB records them fielded about 10 m from the plate; the sim's pitcher takes them on the mound (17.6 m) at a median 1.37 s after contact. MLB's `hc_x/hc_y` put every pitcher-fielded ball about 4 m nearer the plate than the sim (hard balls 14 m against 18 m), so part of that is the coordinate, not the play.
- MLB pitchers' outcome mix holds at every distance (10–20 m: about a third turned two, a third to first), and 33 of 617 were deflections, so deflections do not explain it.
- Not yet known: the time from contact to the pitcher's catch on a high chop in MLB. That is what decides whether the force at second is there. It needs video.

## 3. Smaller items

- Runner going on the pitch: MLB conversion falls on 3-2 (35% DP, 29% batter only against 46% / 16% on 0-0). The sim has no runner going on the pitch with fewer than two out. Small, all fielders.
- The pitcher's catch-to-release to second in the sim is 0.59 s (median feed, including the turn), less than Kita et al. 2014's quickest infielder exchange (0.64 s). Pitchers' exchange is unmeasured (agent-models §5.5).

## 4. Tools

- `examples/dp_probe.rs`, `DP_ROWS=1`: one ROW/TIM/POS line per chance (fielder, exit speed, launch, spray, outs, times, where secured).
- `analysis/statcast/dp_by_fielder.py`, `dp_outcomes.py`, `sim_dp_outcomes.py`. Data: Savant weekly ground-ball CSVs for 2024, as in `pitcher_gb_by_speed.py`.

## 5. The chops on video, and where they come down (owner chose "time MLB chops on video", 2026-12-08)

- **Clips.** `analysis/video/find_chop_clips.py`: 2024 non-bunt ground balls first fielded by the pitcher, under 80 mph and steeper than −25°, matched to MLB highlight clips: 154 clips, 24 with a runner on first and 0–1 out. Contact from the bat's sound (`onset.py`), checked against the pitcher's follow-through and the batter's swing in the frames (`multi.py`).
- **Catch times (three clips with the pitcher in view at the catch):** 0.9 s (79 mph, −58°), about 0.9 s (77 mph, −48°, bare hand), about 1.35 s (49 mph, −65°). The sim's pitcher takes these chops at a median 1.30 s. So the catch is not earlier in the sim. What differs is where and how: in every clip the MLB pitcher comes in hard toward the plate and takes the ball on the grass in front of the mound, moving away from second. Two of the three went to first.
- **Where steep chops are fielded (outs by infielders, all 2024, median distance from the plate):**

| Exit speed, launch | MLB 2024 (`hc`) | Sim |
|---|---|---|
| under 65 mph, steeper than −55° | 8.2 m (pitcher 68%, catcher 22%) | 19.6 m (pitcher 67%) |
| 65–80 mph, steeper than −55° | 12.9 m | 19.8 m |
| under 65 mph, −55° to −35° | 20.1 m | 27.2 m |
| shallower than −35° (all speeds) | 30–37 m | 30–39 m |

  Only the steep chops differ. MLB's `hc` puts pitcher-fielded balls a few metres short (§2), but not 11 m, and MLB catchers field a fifth of these balls: they die near the plate.
- **Why the sim's chops carry: their topspin.** The sim's contact gives these balls 7,000–11,000 rpm of topspin (`dp_probe`, `DP_BOUNCE=1`). On the bounce off the dirt in front of the plate, that spin drives the ball forward, and its first hop comes down at 15–20 m, on the mound. With the same ground physics and little spin, the hop comes down at 9–12 m (`examples/chop_bounce.rs`: 60 mph, −60°, down to glove height at 9.5 m with no spin, 13.0 m with 4,500 rpm). So the pitcher stands on the mound and the ball comes to him, while in MLB he must charge in and take it moving toward the plate.
- **Source needed.** No measurement of the spin of a steeply topped ball was found in this search (spin by launch angle from TrackMan/Hawk-Eye is not public below 0°; Nathan's lab work on spin and undercut was not reached). The dirt's bounce at steep angles is also unsourced (Pennbounce stops at 35°, physics-spec §9.2).
- **Owner:** the spin of a batted ball comes from the bat-ball collision, which is batting code. Not changed here.
