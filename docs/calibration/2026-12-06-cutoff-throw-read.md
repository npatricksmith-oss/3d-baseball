# A runner on second reads the throw to the cutoff man (2026-12-06)

Review P2-3 of the caught-runners change ([review](../reviews/2026-12-06-opus-caught-runners-review.md), [note §5](2026-12-06-caught-runners.md#5-open)): after a deep fly out, the runner on second went on the outfielder's throw to the cutoff man and the relay beat him at third.

## 1. Result

Runner outs ahead on balls caught by an outfielder, `examples/caught_probe.rs`, seed sets 0 and 1000, 300 games each (main `5e2a4b7` → branch `47a000e`):

| | Seed 0 | Seed 1000 | Both (600 games) |
|---|---:|---:|---:|
| Runner from second put out at third, before | 11 | 15 | 26 |
| after | 3 | 8 | 11 |
| All runners put out ahead, before | 16 | 20 | 36 |
| after | 5 | 11 | 16 |

MLB 2024 (Retrosheet, `analysis/retrosheet/runners_on_bip.py`, scaled to 600 games, the review's figure): at most 15 runner outs ahead on outfield flies, including flies that fell for hits.

Runners from second who advanced on an outfield catch: 177 → 178 in 600 games (unchanged). Every one of the 11 still put out was a sacrifice fly: the runner from third tagged and scored, the cutoff man cut the throw home anyway, and threw to third (seed 1000: 160/13, 279/234, 147/97, 69/297, 242/15; seed 0: 30/170, 215/186, 168/45; seed = set × 1,000,003 + game).

## 2. What was wrong

Traced on seed 173 play 221 (one out, runner on second, the right fielder catches 91 m out):

- With no play, the right fielder throws to the cutoff man in front of him (owner Q76): the second baseman, 43 m from home on the line to the plate, with the cutoff job for home.
- The runner looked at the throw 0.5 s after the release. His read had it coming down well short of home with a cutoff man for home on its line, so he took it as the low throw *through* the cutoff man to the plate (the catch-throw rule of 2026-11-20) and timed it on the hop at the plate: 8.43 s. The ball on to third was then a throw from the plate, 9.84 s, plus the tag: 10.09 s, against his own arrival at 9.41 s. He went.
- The second baseman took the throw at 6.47 s and threw to third; the tag came at 9.22 s.

So the runner read the throw's flight correctly but not who would take it. A throw to the cutoff man and a throw low through him look the same from second base. What tells them apart is the play behind the cutoff man.

## 3. The fix and its source

The cutoff man lets the throw go through only for a play at the base behind him; otherwise he cuts it (agent-models §5.5, the owner's Q32 description: "silence and the cutoff man lets it go; 'Cut!' when the runner will score easily"). Coaching texts say the same and say why: "a routine ball that is fielded ... is thrown to a cutoff player to keep trailing runners from advancing extra bases" (youth coaching "Tips and Drills", SportsEngine, [PDF](https://cdn3.sportngin.com/attachments/document/e0df-1976309/Tips-and-Drills.pdf)); "the first baseman can cut it and throw to second or third ... he can let it go through to home plate for the play there" (A. Swift, "Cut-off procedures for balls hit to the outfield", [baseballtips.com](https://baseballtips.com/?p=220890)). Both are coaching sources, not measurements.

So a runner follows the low throw on to the bag only when some runner is visibly on his way to that bag (public motion, `visible_target`), or when that bag is his own next base: if he goes, there is a play there and the throw is let through on him. (Without that second part, found by the full test run, a runner from first who stopped at second on a ball off the wall held on the shortstop's cutoff for third, and the batter-runner behind him went back to first: test `the_batter_runner_rounds_first_on_a_fly_still_in_the_air`.) Otherwise he reads it as a throw to the cutoff man: timed where his read passes nearest that man, and on to the other bases by the relay read that already existed (the relay man's sourced exchange, `RELAY_S_50`, and a typical throw). No new parameter. Spec: agent-models §5.5, the runner's read of a throw.

Standard run (600 games): runs 3.71 → 3.79 [3.64 → 3.65], within the sets' spread; see the ledger row.

## 4. Open

- **Sacrifice flies.** With a runner going home the runner on second still reads the throw as going through, and the cutoff man sometimes cuts it and gets him at third (11 in 600 games). In MLB the catcher calls the cut when the run will score easily; the runner on second cannot hear that call, so some of these are real. Not tuned.
- The runner's look at the throw is still 0.5 s after the release (`RUNNER_READ_DELAY_S`, unsourced).
