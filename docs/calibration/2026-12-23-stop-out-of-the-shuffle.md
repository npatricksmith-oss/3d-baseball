# Getting back on a line drive: the stop out of the shuffle (2026-12-23, #490)

After [#620](2026-12-22-double-off-after-a-catch.md) runners were doubled off on about 25% of infield liners with 0-1 out, against 16% in the major leagues. This note finds why and fixes it.

## What was wrong

Traced on 208 runners in 390 games (`doubled_off_probe -- 130 0 why`, sets 0, 1 and 2):

- At contact the runner is 4.8 m off his base (15.7 ft), shuffling at 3.0 m/s.
- He carries on for his 0.25 s reaction, as he should.
- He then stopped at `BRAKE` = 4.75 m/s². That is the rate of athletes stopping out of a sprint. It took him another 0.63 s and 0.95 m.
- So every runner took his first step back 0.90 s after contact, about 1.7 m farther off than at contact. A first baseman often had the ball before that (median 0.67 s).

He is not sprinting. He is in a low, wide side shuffle, and one planted foot stops him. Nathan's description in #490 says the same: "an instant freeze—feet slam wide into the dirt".

## The measurement

Han, Lee, Park & Park 2026, *Korean Journal of Sport Science* 37(2):367-376 ([paper](https://doi.org/10.24985/kjss.2026.37.2.367), read in full): 12 men side-shuffled at full effort, planted, and went straight back.

- Foot contact 0.36 s, of which 48.7% was spent slowing down: 0.175 s (Table 2).
- Speed of the centre of mass over that time: 1.84 to about 0.05 m/s (Fig. 3, read off the graph).
- That is **10.2 m/s²** (`ShuffleParams::stop_mps2`).

Limits: they were slower than our runner (1.84 against 3.0 m/s), and they were in a laboratory, not on dirt in spikes. From 3.0 m/s the stop takes 0.29 s and 0.44 m, so the value is carried beyond the range measured. It was not fitted to double-offs.

For comparison, the peak sideways force in a basketball shuffle was 0.74 of body weight on the pivot foot (three players; Chang, Chang & Li 2008, ISBS) and 0.73 in a shuffle with a change of direction (seven men; Nakamura, Orloff & Warner, ISBS). As a steady stop, 0.73-0.74 would be about 7.2 m/s². So the rate used is at the upper end of what was found.

## What changed

- A runner is in his shuffle from contact until he breaks into a run, stops or turns back. While he is, he stops at 10.2 m/s². After that he stops at 4.75 m/s² as before.
- He uses the same rates when he judges how far he can go and still get back, and whether he must dive. The fielders use them when they judge him.
- He breaks into a run only if he has the room to stop out of one. If his spot is only a step ahead, he shuffles to it.
- Wet dirt takes the same share off either rate.
- A runner going with the pitch is already running, so nothing changes for him.
- Nothing before contact changes.

## Results

`doubled_off_probe -- 600 0` and `-- 600 1`, average fielders, 1,200 games for each build. Main `56bc19cc` against `140138f0`. Major-league figures as in the [#620 note](2026-12-22-double-off-after-a-catch.md).

| Caught by | Runner on | MLB | Before | After |
|---|---|---|---|---|
| First baseman | First | 48 of 92 (52%) | 40 of 61 (66%) | 32 of 59 (54%) |
| Second baseman | First | 22 of 153 (14%) | 14 of 97 (14%) | 4 of 98 (4%) |
| Second baseman | Second | 18 of 75 (24%) | 28 of 58 (48%) | 7 of 56 (12%) |
| Shortstop | Second | 19 of 78 (24%) | 31 of 45 (69%) | 11 of 46 (24%) |
| All infielders | All | 153 of 938 (16%) | 151 of 579 (26%) | 82 of 595 (14%) |

Outfield catches: 24 of 4,658 before, 24 of 4,603 after. The major-league figure for this many games is about 17.

Scoring did not clearly change (300 games per set, [ledger](../metrics-ledger.md)).

## Open

*The first two were taken up the same day ([note](2026-12-23-liner-freeze.md)).*

- Pitchers still double off the runner on first too often: 21 of 25 (84%), against 57% in the major leagues. The liner is on him in half a second, so the runner has only just reacted. Few plays.
- Second basemen now double off fewer runners than in the major leagues, at both bases.
- The runner still does not land his shuffle as the pitch arrives (#487).
