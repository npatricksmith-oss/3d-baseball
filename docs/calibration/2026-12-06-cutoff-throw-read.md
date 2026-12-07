# A runner on second reads the throw to the cutoff man (2026-12-06)

Review P2-3 of the caught-runners change ([review](../reviews/2026-12-06-opus-caught-runners-review.md), [note §5](2026-12-06-caught-runners.md#5-open)): after a deep fly out, the runner on second went on the outfielder's throw to the cutoff man and the relay beat him at third.

## 1. Result

Runner outs ahead on balls caught by an outfielder, `examples/caught_probe.rs`, seed sets 0 and 1000, 300 games each (main `5e2a4b7` → first version `47a000e` → after the review fixes `50fdb15`):

| | Seed 0 | Seed 1000 | Both (600 games) |
|---|---:|---:|---:|
| Runner from second put out at third: main | 11 | 15 | 26 |
| `47a000e` | 3 | 8 | 11 |
| `50fdb15` | 0 | 0 | 0 |
| All runners put out ahead: main | 16 | 20 | 36 |
| `47a000e` | 5 | 11 | 16 |
| `50fdb15` | 2 | 0 | 2 |

MLB 2024 (Retrosheet, `analysis/retrosheet/runners_on_bip.py`, scaled to 600 games, the caught-runners review's figure): at most 15 runner outs ahead on outfield flies, including flies that fell for hits, so fewer on caught flies alone. No runner was put out going back on an outfield catch either.

Runners from second who advanced on an outfield catch: 177 (main) → 184 in 600 games: the fix does not hold them back. The 11 left on `47a000e` were all sacrifice flies thrown to a relay man 40–56 m from home (review P2-1); the review fix (§3) removed them.

Standard run (600 games, `50fdb15`): runs 3.71 → 3.77 [3.64 → 3.70], within the sets' spread; see the ledger row.

## 2. What was wrong

Traced on seed 173 play 221 (one out, runner on second, the right fielder catches 91 m out):

- With no play, the right fielder throws to the cutoff man in front of him (owner Q76): the second baseman, 43 m from home on the line to the plate, with the cutoff job for home.
- The runner looked at the throw 0.5 s after the release. His read had it coming down well short of home with a cutoff man for home on its line, so he took it as the low throw *through* the cutoff man to the plate (the catch-throw rule of 2026-11-20) and timed it on the hop at the plate: 8.43 s. The ball on to third was then a throw from the plate, 9.84 s, plus the tag: 10.09 s, against his own arrival at 9.41 s. He went.
- The second baseman took the throw at 6.47 s and threw to third; the tag came at 9.22 s.

So the runner read the throw's flight correctly but not who would take it. A throw to the cutoff man and a throw low through him look the same from second base. What tells them apart is the play behind the cutoff man.

## 3. The fix and its source

In the sim a throw reaches a cutoff or relay man and stops there only when the holder aims it at him: the no-play throw (owner Q76) or the relay route on a deep ball. A throw goes low *through* a man only when the holder has a play at the base behind him, and then the man stands at the cutoff spot, `CUTOFF_M` (14 m) from the bag: in 300 games every such throw had his spot 12.1–14.0 m out. The sim has no cut call by the catcher (agent-models §5.5). The runner's read now follows the same routing, from what he can see:

- He follows a low throw on to the bag only when the man in it stands within `THROUGH_MAN_M` = 20 m [E] of the bag (the cutoff spot and slack for a man still settling) **and** there is a play there: some runner visibly on his way to that bag (public motion, `visible_target`, other runners judged as in `with_expected_play`), or the bag is his own next base (if he goes, there is a play on him).
- Otherwise he reads it as a throw to that man: timed where his read passes nearest him, and on to the other bases by the relay read that already existed (the relay man's sourced exchange, `RELAY_S_50`, and a typical throw).

Coaching texts describe the routing this copies: "a routine ball that is fielded ... is thrown to a cutoff player to keep trailing runners from advancing extra bases" (youth coaching "Tips and Drills", SportsEngine, [PDF](https://cdn3.sportngin.com/attachments/document/e0df-1976309/Tips-and-Drills.pdf)); "the first baseman can cut it and throw to second or third ... he can let it go through to home plate for the play there" (A. Swift, "Cut-off procedures for balls hit to the outfield", [baseballtips.com](https://baseballtips.com/?p=220890)). Both are coaching sources, not measurements.

Why the own-next-base part (found by the full test run on the first version): a runner from first who had stopped at second on a ball off the wall held on the shortstop's cutoff for third. With the distance rule the shortstop there is a relay man (45 m from third), and the read is a relay either way; going on, he was tagged at third on main (test `the_batter_runner_rounds_first_on_a_fly_still_in_the_air`, now at two out so that the runner ahead clears second).

## 4. Open

- The sim has no catcher's cut call (agent-models §5.5). When it is built, the runner's read should follow it: a throw through a man at the cutoff spot can then be cut with a play behind him.
- The runner's look at the throw is still 0.5 s after the release (`RUNNER_READ_DELAY_S`, unsourced).
- The two-out version of the turn test was not run on the code before the batter's turn (2026-12-03), so it is not shown that it still catches that old fault.
