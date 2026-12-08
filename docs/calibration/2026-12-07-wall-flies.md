# Deep flies at the wall (2026-12-07)

Lead from [outfield in and back](2026-12-07-outfield-in-and-back.md): sim outfielders seemed to catch too
many deep flies near the wall. Result: **the gap is small and half of it is a measurement error. No game change.**

## 1. Method

- MLB: 2024 balls in play from Savant (same CSVs as [fly-ball hits](2026-12-07-fly-ball-hits.md)), flies launched
  25-50 deg, no HR. Savant gives no wall position, so the fence for each park and 15-deg sector is the
  3rd-shortest HR carry (`hit_distance_sc`) there (Fenway left out: 37 ft wall). Script `analysis/statcast/fly_wall.py`.
- Sim: main 7d97df7, `examples/fly_hits.rs` seeds 0 and 1000 x 300 games, and `examples/wall_flies.rs`
  (seeds 0-599: catch height, time to spare, speed before the catch).

## 2. First reading (fence from all sim HRs)

| carry minus fence (ft) | MLB hit (n) | sim hit |
|---|---|---|
| -25..-10 | .144 (2145) | .10 |
| -10..0 | .297 (849) | .13-.14 |
| 0..15 | .368 (372) | .21-.25 |

Sim balls that come down within 8 ft of the wall: 83% caught; sim catcher reaches the spot about 0.4 s early.
17% of those catches are leaps above normal reach (`WALL_CATCH_MAX_Z` 3.0 m, unsourced, no jump time).

## 3. Trial: no leaps (`WALL_CATCH_MAX_Z` = `CATCH_MAX_Z` 2.4 m)

Caught at the wall 83% -> 80%; hit rates by carry minus fence unchanged within noise (-10..0 .13, 0..15 .25).
Outfielders catch most of those balls lower down. The leap is not the cause.

## 4. Fence error

The sim has 110-240 HRs per sector, MLB a median of 28 per park and sector. With fewer HRs the
3rd-shortest is farther past the true wall, so MLB balls that hit the wall or go just past it are counted as
"short of the wall" and raise MLB's hit rate there. Same estimate on the sim with 28 HRs a sector (200 draws,
`analysis/statcast/fly_wall_fence_noise.py`):

| carry minus fence (ft) | MLB | sim, MLB-sized fence sample |
|---|---|---|
| -25..-10 | .144 | .116 |
| -10..0 | .297 | .206 |
| 0..15 | .368 | .180 |

Half of the near-wall gap goes away. The 0..15 bin still holds MLB parks with walls much higher than 8 ft
(Houston LF, San Francisco RF and others), where a ball past the "fence" hits the wall; the sim park has one
8 ft wall. So the gap there is an upper bound.

## 5. Size

What is left, times MLB's share of flies in each bin (25,654 non-HR flies): -25..-10 +.002, -10..0 +.003,
0..15 +.003 (upper bound). Together at most ~.008 of the fly hit gap (.081 vs MLB .129). The cause of the
fly hit gap is elsewhere (spray to the corners, infielders on bloopers: [short flies](2026-12-07-short-flies.md)).

## 6. Open

- `WALL_CATCH_MAX_Z` 3.0 m stays unsourced (leap height and its time cost). Effect is about 3 points of wall
  catches only. A source to try: countermovement jump height and contraction time (Heishman et al. 2019,
  Sports 7(2):37, flight-to-contraction ratio 0.77 with arm swing).
- MLB stadium wall shapes (GeomMLBStadiums `mlb_stadia_paths.csv`) are reachable, but some parks are out of date
  (Houston CF 430 ft, now 409), so they were not used.
