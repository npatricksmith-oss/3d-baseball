# Throws and covering: Nathan's saved plays (2026-12-26, #152, #359)

**Result.** Issue #152 holds 11 saved plays of seed 3647. Nine were already right on main. Two were not, and are fixed here:

- **The first baseman now leaves a ground ball that the second baseman will field**, and goes to first (play 19).
- **Two outfielders no longer run to the same spot when nobody calls the fly** (play 147). One of them turns off and backs up the other.

## 1. What was already right

| Play | Nathan's note | Check on main |
| --- | --- | --- |
| 56, 107, 142, 32 | Get set before a throw when there is time; a throw on the run is slower | 761 infield throws to first for an out (80 games, bases empty). With 0.5 s or more to spare all were made set; with 0.25 to 0.5 s, half; with less, 29%. |
| 68 (#359) | The outfielder weighs a throw behind the runner against the safe throw to the cutoff man | 774 outfield catches with a runner on and less than two out (about 300 games). He weighs the out on the runner each time. He threw for it 5 times. Otherwise the ball would be there about 1 s late. |
| 19, first half | The first baseman who holds a runner still goes for the grounder | 2,504 MLB balls with a runner held on first, played by our fielders: 10 to 15 ft to his right he fields 51% (MLB 48%), 15 to 20 ft 26% (27%). |
| 52, 63, 159 | The pitcher covers first | Built before (agent-models §5.7). |
| 26 | The pitcher who catches a liner doubles the runner off | Built before (#360). |

## 2. The first baseman and the second baseman's ball

Nathan on play 19: "he should try to go for the grounder anyway, unless it is close enough to 2nd base where the 1st baseman might think that the 2nd baseman might get it and throw to 1st (where he should be). In that case he would go back to 1st."

The first baseman asked only whether he could reach the ball, and whether the pitcher had it. He did not look at the second baseman.

**The rule** (`live/leave_to_second.rs`). He leaves the ball when, by his own read, the second baseman fields it on his feet and his throw beats the batter by 0.25 s (`SAFE_MARGIN_S`). A ball less than 3 m away he always takes [E, unsourced]. He does not count on a second baseman who is known to be on another job.

**Against MLB.** 4,000 ground balls of 2024 with the bases empty, for which the first or second baseman was responsible ([Savant outs above average](https://baseballsavant.mlb.com/leaderboard/outs_above_average), the data of `analysis/statcast/infield_range.py`), each played again by our fielders (`examples/mlb_bip_replay.rs`):

| | Before | After | MLB |
| --- | --- | --- | --- |
| First baseman fields it | 38.6% | 34.2% | 29.7% |
| Second baseman fields it | 40.6% | 44.8% | 47.1% |
| Ball 15 ft or more to the second baseman's left: first baseman fields it | 25.4% | 12.3% | 1.7% |
| Nobody gets an out | 19.4% | 19.3% | |

The batter is out as often as before. With no margin the first baseman fields 32.8%, but a few more batters are safe, so the margin stays. The rest of the gap is open: our second baseman still fields fewer of the balls far to his left than MLB's.

## 3. Two outfielders at one fly

Nathan on play 147: "at this point the right fielder should call off the center fielder. The CF should peel off and do the backup."

A sure call already does this: on 925 of 949 flies (300 games) the man who was called off left the ball and backed up. The fault was a fly that both men only just reach. Neither is sure, so neither calls, and both ran to the same spot at 6 to 8 m/s and ended less than 1 m apart.

**The rule** (`live/give_way.rs`). When two outfielders would run into each other within 1.0 s [E, unsourced], the one who is later to the spot turns off and backs up. In a dead heat center field keeps the ball. From 7 m/s a man needs about 1.5 s to stop, so the man who turns off runs on behind the other.

**In games** (80 games, the same play before and after): the rule was used on 9 flies. Six were caught before and six after. On four of those six the second man is now 2.5 to 4 m from the ball at the catch. On two he is still about 1 m from it: he turned off too late to run clear.

The first trial let the man go on who was first by the order for a ball that all left (`publicly_before`). That order calls two men level when both can be there before the ball, so a nearer man turned off for one farther away, and a caught fly fell. The time to the spot does not have that fault.

## 4. Effect on games

Runs 4.65 → 4.74 [4.50 → 4.52] a team-game, hits on ground balls .243 → .245 [.235 → .236] ([ledger](../metrics-ledger.md)). Nothing moves beyond chance.

The changed games showed the viewer tests one real drawing fault: on a full stretch of 2 m the first baseman's back shoe slid 1 cm along the bag. Now that leg goes nearly straight and the shoe stays. Four other tests measured something that a new play made untrue, such as a coach's sign after the last catch; they now measure what they are for.

Probe: `examples/saved_plays_probe.rs -- <first seed> <games>` (100 games take about 80 s).
