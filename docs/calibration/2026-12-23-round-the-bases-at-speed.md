# Runners round the bases at speed (#651)

**In short.** A runner now starts his rounded turn when he sees that the ball will get
to the outfield. The batter does not brake at first when he has time to get back.
Doubles rise by 6%. Runs stay inside the noise (−0.01 and −0.05 a team-game).

## The report

Nathan, seed 71339, play 30 (two out, runner on first, a liner into the right-field
corner): "runner of first should have scored - did he slow up coming into second base?
batter probably should have made it to second. Also Runners need to take a slightly
rounded turn on the bases."

He was right on both runners.

- **The runner from first** ran at 8.1 m/s, then came through second at 4.7 to 5.3 m/s, in
  a straight line with a square corner.
- **The batter** slowed to 4.5 m/s at first, with the ball loose in the corner, and
  stopped there.

## The cause

**The turn at second.** A runner bends out for his turn 15.3 m before the bag. He did it
only if the ball was already 51.6 m from home at that moment. This liner was still
inside that line. He then ran straight at the bag and had to brake for a tight turn. In
60 games, 176 of 256 runners who went on past second (69%) and 161 of 276 past third
(58%) went through at that slow speed.

**First base.** The batter came round first at no more than 4.73 m/s if he had not yet
decided on second. That limit was there so that he could stop on his turn. But from the
speed of his curved path (7.25 m/s) he stops in 5.5 m, and his turn is up to 6 m.

## What changed

The code is in `live/rounding.rs`. No new number was added.

- `swings_out`: where the turn must start, the runner asks himself where a loose ball will
  be picked up, with the read he uses for his decisions. If it is beyond the infield, he
  bends out.
- `hard_turn`: the batter keeps the speed of his path round first if he believes that he
  can stop on his turn and get back before the ball. If not, he slows as before.

In play 30 the runner from first now goes through second at 7.2 m/s and the batter gets a
double. The runner still stops at third. He gets there 7.6 s after the pitch, as before,
and at that moment the relay man has the ball. By his own read he would get home about
0.6 s after it. The slow turn did not cost him time, because the game does not charge the
tight turn for the small bend that it needs
([partway-run note §7](2026-12-09-partway-run.md)).

## 600 games before and after

Main `61d3a653` against this change, the same seeds. Second set in brackets.

| Measure | Before | After |
|:---|:---|:---|
| Runs per team-game | 3.20 [3.43] | 3.19 [3.38] |
| Doubles (300 games) | 843 [907] | 924 [930] |
| Doubles per team-game (MLB about 1.6) | 1.41 [1.51] | 1.54 [1.55] |
| Triples (300 games) | 14 [17] | 16 [21] |
| Batter tagged out (300 games) | 33 [46] | 42 [41] |
| Other runners tagged out (300 games) | 37 [49] | 39 [33] |
| First to third on a single | 28.8% [25.8%] | 24.8% [21.9%] |
| Thrown out on those | 27 [33] | 28 [22] |
| Second to home on a single | 57.5% [53.7%] | 56.0% [55.0%] |
| First to home on a double | 38.1% [36.4%] | 33.6% [30.7%] |
| Rules warnings | 0 [0] | 0 [0] |

Runners who go on past a base at the slow speed, 60 games: past second 69% → 21%,
past third 58% → 11%.

Mean time of the batter to second on a double, 100 games: 8.83 → 8.68 s.

## What is open

- **First to third falls by about 4 points**, further below MLB (about 31%). First to home
  on a double falls too. The likely cause is a change in which hits count. The hits that
  became doubles were deep singles, on which the runner from first often reached third.
  They leave the first group and join the second as its shortest doubles. In 150 games the
  turn at second alone left first to third at 27% (27%), and the batter's change alone
  took it to 24%. I did not pair the plays to prove it.
- **The late deciders.** About one runner in five past second learns too late that he can go
  on, and still turns tight at the bag.
- The tight turn is still about 0.1 s too cheap.
