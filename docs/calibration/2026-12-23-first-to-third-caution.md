# How sure a runner must be to go from first to third

**In short.** Runners now need a little less time in hand to go from first to third.
First to third on a single rises from 25% to 28%, where it was before runners
began to brake, slide or turn at second (#463). Runs do not change.

## Why

A runner used to decide on third while standing on second at full speed. Since #463
he decides before he slides or brakes, about 0.4 s earlier, or on a short turn.
His caution (`caution_z` = 1.0, one spread of doubt or 0.20 s) was set on the old
arrival. On the new one he held on races he used to win. First to third fell from
28.1% to 24.1% [27.2% to 24.8%] in #463. Nathan asked for bolder runners on 2026-12-23.

## What changed

`AdvanceParams::first_to_third_z` = 0.5 takes the place of `caution_z` when a runner
who started on first decides on third. In plain terms he wants about 0.1 s less in
hand. It applies at second, on his turn past it, on a later look from the bag and on
the way to third. His way back to second, his turn's depth, the other bases, steals
and tag-ups keep the general caution.

This is an outcome fit [E]. No source gives a runner's caution in seconds.

## The sweep

Main `61b7568` with only this value changed, 300 games a set, both sets
(`cargo run --release --locked -p bb_game --example extra_base_rates -- 300 0 <value>`,
and first seed `1000003000`). 1.0 is main. Second set in brackets.

| Value | First to third | Thrown out going to third, or later on the play | Runs per team-game |
|:---|:---|:---|:---|
| 1.0 (main) | 25.2% [24.7%] of 920 [920] | 20 [30] | 3.20 [3.44] |
| **0.5 (kept)** | 28.5% [27.3%] of 924 [919] | 25 [32] | 3.22 [3.45] |
| 0.0 | 30.7% [29.5%] of 928 [912] | 32 [34] | 3.27 [3.45] |
| −0.5 | 32.4% [31.6%] of 928 [917] | 40 [39] | 3.25 [3.46] |

What each step adds, both sets together:

| Step | More taken | More out | Safe |
|:---|:---|:---|:---|
| 1.0 → 0.5 | 55 | 7 | 89% |
| 0.5 → 0.0 | 40 | 9 | 82% |
| 0.0 → −0.5 | 37 | 13 | 74% |

By the run table, going to third pays when he is safe 76%, 74% and 90% of the time with
none, one and two out ([going-on-the-pitch note](2026-12-13-going-on-the-pitch.md)).
The first step clearly pays with none or one out. These steps are small counts from
games that play out differently, so the last column is rough.

**Why 0.5.** It gives back the loss of #463 and no more. A lower value would come nearer
to the MLB rate (31.7% in 2024, [decision-model note §1.1](2026-11-15-runner-decision-model.md)),
but by the wrong road, as the next section says.

**Checked again with #633** (runners plant and get back on a line drive), 600 games:
first to third 24.4% at 1.0 and 27.3% at 0.5, runs 3.16 → 3.20 [3.43 → 3.43].

## What is open

**Runners who go are thrown out too often.** Of those who go, about 10% are out, at 1.0
and at 0.5 alike. In MLB it is about 3 to 4%. So the race to third is too close in the
simulation. Boldness does not repair that. The earlier notes put the cause on the ball's
side: hard grounders reach the outfielders too soon
([first-to-third note](2026-12-03-first-to-third-by-spray.md)). If that race is
corrected, fit this value again.
