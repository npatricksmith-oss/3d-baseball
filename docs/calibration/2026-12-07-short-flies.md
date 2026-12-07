# Short fly balls: who catches them, against Statcast (2026-12-07)

Thread "Check outfielder positioning by batter", third step (owner, 2026-12-07: short flies first). Main `782a888`. Measurement and trials only: no game change. Follows the [in-and-back note](2026-12-07-outfield-in-and-back.md).

## 1. Data

- MLB 2024 balls in play (Savant `statcast_search/csv`): launch angle, `hit_distance_sc`, who made the out (`hit_location`).
- Statcast catch-rate grid (time × distance; outfielders) and Statcast's direction study ([mlb.com 2017](https://www.mlb.com/news/catch-probability-updated-to-include-direction-c232532408): going back plays 1 ft/s slower; in and side as the model).
- Sim: `examples/short_flies.rs` (new; every fair fly 20–60° that comes down 120–280 ft: who caught it, how far he ran and in which direction, nearest infielder and outfielder, hang), seeds 0–599; `examples/fly_hits.rs` for trials, seeds 0 and 1000 × 300 games.

## 2. Results

**Same launch angle and carry, so the same flight (exit speed within 1–3 mph of MLB's in each cell): MLB hit / sim hit.**

| Launch \ carry | 175–200 ft | 200–225 ft | 225–250 ft |
|---|---|---|---|
| 25–30° | .79 / .58 | 1.00 / .87 | .80 / .62 |
| 30–35° | .62 / .44 | .89 / .60 | .65 / .30 |
| 35–40° | .42 / .32 | .68 / .42 | .40 / .18 |

**Bloop zone (launch 25–40°, carry 175–250 ft):** MLB hit .70, infield out .09, outfield out .21 (1,768 balls). Sim hit .58, infield out .20, outfield out .22 (271 balls). **The outfielders catch MLB's share; the infielders catch twice MLB's.** The outfielders' catches also match Statcast's catch grid at their time and distance (.235 vs .202 expected; short flies 150–275 ft overall +0 to +4 pts).

**The sim's infielders have time to spare on them.** On the bloopers they catch (25–45°, 150–250 ft), running straight back about 50 ft at their own speed from a 0.25 s start, the median infielder has 0.77 s in hand (10%: 0.15 s). On the bloopers that fall, the nearest infielder could not have got there (6% had time).

**Mix (batting):** sim short flies are more often 50–60° pop-ups (60% of 150–200 ft flies, MLB 44%), which nearly always are caught.

## 3. Trials (not merged)

| Trial (600 games) | Short flies 150–200 ft: IF / OF / hit | 200–250 ft hit | 350–420 ft hit | Ground-ball hit |
|---|---|---|---|---|
| Main | .684 / .160 / .156 | .191 | .202 | .287 |
| Infielders read flies as poorly as outfielders (σ 3.5 m at 30 m, was 0.3) | .687 / .167 / .146 | .160 | .207 | .366 |
| Running back 1 ft/s slower, all fielders (Statcast's figure) | .685 / .155 / .161 | .193 | .211 | .288 |
| Running back 1 m/s slower (size test, unsourced) | .647 / .174 / .180 | .191 | .241 | .286 |
| MLB at the same landing places | .606 / .096 / .296 | .310 | .249 | .266 |

- The infielders' read is not the cause, and changing it ruins ground balls.
- Statcast's going-back slow-down is sourced but small; it does not touch short flies. At three times its size it brings deep flies to MLB (.241 vs .249), but that size has no source.

## 4. Conclusion and leads

- Short flies are caught too often because **infielders running back reach bloopers that MLB infielders do not**, with time to spare by the sim's running. The outfielders are right on them. Flight is not the cause: at the same exit speed and angle the ball carries the same, so it hangs the same.
- What the sim lacks is something that costs a real infielder going back on a fly most of that 0.77 s: turning to run back (a drop step) and finding the ball over his shoulder. No source for its size found yet (step-technique studies time 90° turns and side starts, not a 180° turn under a fly).
- Lead: time MLB infielders on bloopers going back from video (contact to first step, to full speed, to the catch or the bounce), as was done for the outfielders' throws (project memory, MLB video access), then model the turn from that.

## 5. Video of infielders going back (2026-12-07, owner chose "time MLB infielders on video")

- **Clips:** `analysis/video/find_bloop_clips.py` matched 2024 bloopers (launch 20–50°, 140–260 ft) with MLB highlight clips: 894 clips, of which 76 are infield catches (most titled "over-the-shoulder", "sliding" or "running catch"). Clips not kept (MLB property).
- **Timing tried on three** (744799 ab 2, 744963 ab 8, 745035 ab 31): contact from the frames and the audio crack, catch from frame strips. The broadcast cuts from the centre-field camera to a high camera at contact, follows the ball with zoom and pans, and often loses the fielder or the ball near the catch; one clip seems to show the catch on a second camera angle. Contact to catch came out 0.8–1.1 s shorter than the ball's flight in two clips and 0.7 s longer in the third, so these reads are off by more than the effect being measured (the oracle's flight for 66–70 mph at 39–48° is 4.4–5.0 s, and barely depends on spin: 4.8–5.0 s from 1,000 to 5,000 rpm at 48°).
- **Conclusion:** highlight video cannot time an infielder's turn and run back to the needed ±0.1 s at reasonable cost: the fielder is seldom in frame from contact, and the cuts hide where time is lost. No game change.

## 6. Parked (owner, 2026-12-07)

The owner parked this as a known gap: sim infielders catch about twice MLB's share of bloopers (balls 175–250 ft, launch 25–40°), with no sourced fix. (Not added to TASKS.md: it is at its size cap.)
