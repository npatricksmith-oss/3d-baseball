# Double plays the first baseman starts (2026-12-26, #159)

**Result.** When the first baseman throws to second, 34% of the plays now become double plays. It was 55%; MLB has 35%. He goes back to first and takes most of the return throws, as in MLB. Before, the pitcher took 109 of 110. Double plays per opportunity do not move: 10.1% → 9.9% (MLB 9.8%).

## 1. What was wrong

Issue #159 had two parts left after `work/dp-cover`.

- **The man covering first timed the pivot from the catch.** A pivot man who takes the feed off the bag must first touch second. The world starts his clock there. The covering man's belief (`Sim::feed_seen`) started it at the catch, so he expected the throw too soon.
- **First basemen started too many double plays.** 600 games, seeds 0–599, main `615e7ef`: 28.7% of their chances, MLB 2024 22.8%. After a throw to second, 87 of 157 were turned.

The slide of the runner into second, which the issue names as missing, was built since (A6).

## 2. What MLB does

**Who takes the return throw.** 2,082 throws to second by a first baseman, 2022–2026, from Savant's `statcast_search` (`analysis/statcast/first_base_double_plays.py`). The spot is Savant's `hc_x`, `hc_y`, which is rough.

| He fielded it, from first base | Throws | Turned | Back to 1B | Back to P |
| --- | --- | --- | --- | --- |
| 0–2 m | 231 | 57% | 102 | 26 |
| 2–4 m | 529 | 41% | 136 | 72 |
| 4–6 m | 583 | 33% | 106 | 79 |
| 6–8 m | 388 | 30% | 45 | 66 |
| 8 m and more | 351 | 22% | 28 | 49 |
| All | 2,082 | 35% | 417 | 292 |

**How long the pivot takes.** Highlight clips from MLB's public game feed (`analysis/video/find_first_base_dp_clips.py`) show these plays from the high home camera. Each was read in steps of 0.05 s, from ball in glove to ball out of hand.

| The feed came from | Clips | Middle | Range |
| --- | --- | --- | --- |
| the first baseman | 19 | 0.74 s | 0.60–1.03 s |
| another infielder | 13 | 0.62 s | 0.50–0.77 s |

After a first baseman's throw the pivot man reaches toward first, with the runner between him and his target. He steps to the side, out of the lane, before he throws. That costs about 0.12 s.

Highlights are mostly plays that worked, so they are not a fair sample of all pivots. Both groups come from the same feed and were read in the same way.

## 3. What changed

1. **The pivot after a feed up the runner's lane takes 0.12 s longer** (`throwing::LANE_PIVOT_EXTRA_S_50`), for a feed from within 25° [E] of the line from second to first. In practice that is the first baseman's throw.
2. **The first baseman goes back to first** (`live/back_to_first.rs`) after his throw to second when he judges that he will be there before the man covering it. That man leaves the bag to him when he sees it.
3. **The covering man times the pivot from the touch of second**, and at the pivot's arm speed.
4. **The men who judge the double play time it correctly.** The holder's estimate of the second out was about 0.12 s late: it counted the 0.05 s margin of the first out as part of the turn, and it ran the throw to the bag and not to the glove of a man stretched toward second. The spec had the second fault as a known gap (§5.8).

## 4. In games

`examples/dp_probe.rs`, 600 games, seeds 0–599.

| | Before | Now | MLB |
| --- | --- | --- | --- |
| First baseman's throws to second, turned | 87 of 157, 55% | 52 of 155, 34% | 35% |
| Return throw taken by the first baseman, all throws | 1 of 110 | 61 of 95 | – |
| the same, completed double plays only | 1 of 86 | 37 of 51, 73% | 57% |
| Double plays per chance, first fielder 1B | 28.7% | 18.2% | 22.8% |
| P | 28.6% | 27.5% | 26.4% |
| 2B | 38.4% | 37.1% | 43.9% |
| 3B | 25.4% | 26.5% | 39.7% |
| SS | 47.5% | 49.5% | 53.8% |
| Double plays per opportunity | 10.1% | 9.9% | 9.8% |

STANDARD_RUN

**What we tried and did not keep.** With the whole 0.74 s of video in place of 0.45 + 0.12 s, only 8 of 78 throws were turned (300 games). We then chose to use only the difference between the two groups of clips. The reason is in the next section.

## 5. Open

- **All our pivots are quicker than on video, and our feeds get to second later.** After a shortstop's throw, MLB's pivot man has the ball 2.48 s after contact and lets it go at 3.02 s (5 clips). Ours has it at 2.63 s and lets it go at 3.01 s (252 double plays). The two errors cancel. `PIVOT_S_50` = 0.45 s must not be corrected without the feeds.
- **The double play "first base, then second" does not exist in the game.** The first baseman steps on first and throws to second for the tag. MLB: 299 for each 2,082 throws to second, 5% of the first baseman's chances in 2024. Our first baseman holds the ball after he steps on first. This is most of the gap between 18.2% and 22.8%.
- Third basemen start far fewer double plays than MLB's (26.5% against 39.7%).
