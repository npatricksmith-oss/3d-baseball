# Outfielders no longer loop under easy flies (2026-12-25, #149)

Measured with PR #867 (first look), before and after this change.

## 1. Result

- **The fault.** An outfielder with a high fly coming down close to him ran hard at each of his early guesses of the spot. The guess moves by metres from look to look, so he made a loop. On flies that came down less than 12 m from him, he ran more than 5 m too far on 24% of them, 13.5 m at the worst.
- **Now he runs only as fast as he needs.** The same share is 5%, 6.7 m at the worst. On all flies: 7.4% → 1.5%.
- **He catches the same balls.** On 8,107 of MLB's own balls of 2024 the share caught does not move by more than 0.3 points in any group.
- **Games do not change:** runs 4.43 → 4.45 [4.50 → 4.52].

## 2. The three parts of the issue

The issue came from [three plays of November](2026-11-30-fielder-anim.md). Two parts were already right on main:

| Part | State on main |
| --- | --- |
| Early under a fly, he catches it at the top of his reach (2.4 m) | Right since 2026-12-05: he plans to take it at eye height. When he has been under it for 0.7 s or more, the middle catch is at 1.5 m and 4% are over 1.9 m. |
| A 10 m feed leaves at 37 m/s (83 mph) from 1.8 m up | Right since the flips and PR #761: 40 feeds of 12 m or less between the second baseman and shortstop in 40 games have a middle speed of 34 mph (at most 59), and flips leave at 0.9 m. MLB's feed is about 44 mph ([throw-speeds note](2026-12-24-throw-speeds.md)). |
| The first steps make a loop for 1.5 s | Still wrong. This change. |

## 3. Why he looped

`examples/read_track.rs` shows his read and his steps through one play. On a fly to right that came down 3 m from him, up for 6 s, his read was 15 m off at the first look, 5 to 7 m off for the next two seconds, and right to 1 m only 2 s before it came down. That is how sure a man can be of a ball 40 m up: these errors are fitted to MLB's catches (agent-models §5.1). He ran at each read as hard as he could and still stop there, up to 5.6 m/s, first the wrong way, then too far, then back.

He already slowed for his doubt (§5.2, arriving under control), but only for the last part of the way. Nothing told him that he had four seconds for 7 m.

## 4. What real fielders do

[McLeod & Dienes 1996](https://didawiki.di.unipi.it/lib/exe/fetch.php/geospatialanalytics/gsa/mcleod_1996_do_fielders_know_where_to_go_to_catch_the_ball_or_only_how_to_get_there.pdf) filmed six skilled ball catchers (cricket and soccer players, not outfielders):

- With less far to go they ran more slowly, "rather than running to the point where the ball would fall and waiting for it" (experiment 1).
- For the same 8 to 10 m, a higher ball (64° against 45°) made them run more slowly. They got there with the ball both times (experiment 2, Figure 4).
- They were still moving at the catch, except when they had only 1 to 2 m to go.

Their reason is ours: a man who does not know the spot cannot go there and wait.

## 5. What is built

`live/easy_fly.rs`, `Fielder::be_there_by`. For a ball that he takes in the air, his speed is at most the one that brings him to his spot 0.4 s before the ball. That is the 0.3 s that a sure call needs and the 0.1 s by which he counts as early, so no value is new. He allows for one spread of his doubt on top of the way he has to go. If he sets up behind the ball for a throw, he is there in time to come through. A man who is late runs flat out, as before.

The new test `he_runs_more_slowly_to_a_higher_fly` is the second experiment. A fly 9 m away, up 3.9 s and 6.6 s: his fastest is 4.7 and 2.6 m/s. Before, the time made no difference.

## 6. Numbers

`examples/fly_take_probe.rs`, 80 games, flies up 3 s or more that an outfielder caught. "Too far" is what he ran more than the straight way.

| Down this far from him | Flies | Too far, middle | 1 in 10 more than |
| --- | --- | --- | --- |
| under 12 m | 226 → 227 | 2.8 → 1.6 m | 7.3 → 4.2 m |
| 12–20 m | 319 → 319 | 1.3 → 0.7 m | 3.6 → 1.8 m |
| 20 m and more | 329 → 331 | 0.6 → 0.4 m | 1.7 → 1.0 m |

Statcast's jump on the harder balls (`examples/of_jump.rs`, 120 games) stays: 31.6 → 31.8 ft in the first 3 s (MLB 33.5, #857).

Tried and not kept:

- **No allowance for his doubt.** He wanders a little less, but catches up to 0.8 points fewer of the hard balls.
- **There 1.0 s before the ball.** It gives back about a third of the gain and catches no more.
- **With a runner on, there in time to set up.** He wanders more, and does not come through the ball more often.

## 7. Limits

- **His first step still goes the wrong way** (more than 90° off) on about 1 in 7 flies 6 to 12 m away. Expert outfielders did it once in 180 balls from a launcher ([Oudejans, Michaels & Bakker 1997](https://doi.org/10.1080/026404197367029)), straight in front or behind and with no batter. That comes from his first look, not from how he runs, and is not changed here.
- No public data gives the way an MLB outfielder runs under an easy fly. The size of the wandering that is left has no MLB number beside it.
