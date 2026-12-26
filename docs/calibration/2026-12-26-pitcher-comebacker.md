# The pitcher with a ball hit back to him (2026-12-26, #258)

**Result.** On a hard ball hit back to him the pitcher now holds the ball until the first baseman is on the bag. On about 7 of 10 of these plays he runs several steps toward first with it. From close in he tosses it underhand. Before, he stood on the mound and threw at full pace about 1 s after he caught the ball.

Issue #258: "On a quick comebacker show the pitcher taking several steps toward first and tossing underhand as the receiver arrives." Nathan's reason: the pitcher has to wait for the first baseman to get to the bag, so he goes nearer meanwhile.

The second half of the issue (the feed to a pitcher who covers first, and the first baseman who waves him off) was already in the game (#189, #361).

## 1. What MLB pitchers do

Statcast's 2024 ground outs from the pitcher to the first baseman ([Baseball Savant search](https://baseballsavant.mlb.com/statcast_search)) with a highlight clip on [MLB's game feed](https://statsapi.mlb.com): the balls hit at 68 mph or more on which the pitcher had time in hand, 22 plays. Read by eye from the video: times are good to 0.1–0.2 s, distances to about 2 m.

| | MLB video |
| --- | --- |
| He lets the ball go after the catch | 1.9–2.8 s, middle about 2.4 s |
| With no runner on third to look at, he goes 4 m or more toward first | 14 of 20 |
| How far these go | about 8 m; they let go 8–14 m from the bag |
| The ball is in the air | 0.45–0.95 s: an easy throw or a toss |
| It beats the batter to first by (18 plays) | 0.35–1.8 s, middle 1.1 s; 1.0 s for batters who ran it out |

- **They turn and run at the bag**, ball in hand, and toss on the run. They do not go sideways. (Looked at closely in three of the clips.)
- The other 6 of the 20 wait near the mound with a step or two and then throw.
- With a runner on third and fewer than two out (2 plays) the pitcher looked at him and stayed.

**How far to trust it.** These are plays that MLB made a clip of, not a random sample. No source was found that measures this play; web pages give only coaching advice and stories.

## 2. The change in the game

`live/close_in.rs`; agent-models §5.6, "The comebacker".

- **Which plays.** The pitcher took a batted ball on his feet, the out at first is his play, and there are two out or nobody else is on base. With another runner on and fewer than two out he throws as before.
- **He holds the ball** while a throw now would beat the batter by more than 1.0 s (`TOSS_AHEAD_S`).
- **He goes toward first** on 0.7 of these plays (`CLOSE_IN_P`), at up to 4.5 m/s (`CLOSE_IN_MPS` [E], by eye). He makes up his mind once in a play. Inside 10 m of the bag (`TOSS_FROM_M` [E]) he waits no longer.
- **He tosses it** when he is in toss range (12 m, as before), also when an overhand throw would be a little quicker.
- **The first baseman stops on the bag.** He sees that the pitcher has time and waits for him. The first build did not have this, and about 1 throw in 12 went past first: he thought that the ball was on its way, ran across the bag to meet it, and was 1.7 m past it when the ball came.

## 3. What it does in games

`examples/pitcher_toss_probe.rs`, 300 games (seeds 0–299), grounders of 68 mph or more that the pitcher threw to first. Middle values.

| | Before | Now | Now, when he goes toward first |
| --- | --- | --- | --- |
| Plays | 533 | 529 | 193 |
| He lets the ball go after the catch | 1.05 s | 1.77 s | 2.05 s |
| He is then this far from first | 18.4 m | 16.5 m | 12.8 m |
| How far he went with the ball | 1.2 m | 2.7 m | 6.1 m |
| Underhand tosses | 0 | 68 | 67 |
| First baseman at the bag | 1.40 s | 1.47 s | 1.67 s |
| First baseman takes the throw | 1.73 s | 2.35 s | 2.57 s |

(Plays with another runner on and fewer than two out are in these counts. On those he throws as before.)

One throw in the 300 games went past first into right field; before, also one. The batter was out on all but one of the 778 plays with a throw taken at first, as before (all but one of 785). Runs and hits did not move ([ledger](../metrics-ledger.md)).

**Dropped throws.** In 700 games (seeds 0–699) the first baseman dropped 15 of about 1,840 of these throws, before 6 of about 1,850. They are good throws to a man who stands on the bag. A drop is drawn by chance from how long he sees the ball and how far he reaches (agent-models §5.4). He sees each of these throws for more than 0.5 s and needs about 0.2 s, so the rule gives no reason for more drops, and this looks like luck.

**Still different from MLB.** The throws from outside toss range leave at about 28 m/s; in the video they are easier. This is the same question as #701 (easy throws).

## 4. The drawing

The viewer turned a man with the ball to his target only 0.7 s before he let it go. So the pitcher went the whole way to first sideways, facing home. Now a man who runs at his target with the ball turns and runs that way (`runsAtTarget` in `threejs/defense.js`; test `comebacker.test.js`).
