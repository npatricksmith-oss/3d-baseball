# Cutoff and relay jobs that change hands (2026-12-27, #161, #162, #163)

**Result.** On a deep ball one middle infielder has the relay job until the throw. In 100 games the shortstop and the second baseman traded a cutoff job on 183 balls, 113 times after a run of 5 m or more. Now it is 146 balls and 88 times. The trades that are left are mostly singles that turn into deep balls, so #161 stays open for them. Two men stood on one bag for more than half a second on 20 plays; now on 5. On a single with runners on first and third the infield now lines up for the throw to third, not for a run that scores anyway (at the throw, a man was in line for third on 0 of 24 such singles; now on 9 of 31). Runs do not move.

Measured with `examples/cutoff_jobs_probe.rs -- 100 0 list` on main `aecc353c`, and after it on the version of the sixth shared run. That version also has the backups behind second, the fifth shared run and one repair for runners.

## 1. The relay man changed (#161)

On a deep ball the relay man was the middle infielder whose spot before the pitch is nearer the relay spot. The relay spot moves as the ball rolls, and it moves again when the throw is for another base. So on a ball up the middle the choice went from one man to the other when the first was already out. Example, seed 7 play 143: the shortstop was in line 57 m from home; at 3.4 s the job went to the second baseman, who stood on second, and the shortstop ran back to the bag.

Now one man gets the job when the ball turns deep, and he has it for that ball: the man who is out on a cutoff already if he is nearer the relay spot than his partner, else the man from the nearer spot.

The trades that are left are mostly balls that change from a single to a deep ball: the shortstop is out for the throw to third, the ball goes by the right fielder, and the second baseman, who is nearer, takes the relay.

The two corner men had the same fault on the cutoff home, but it was rare. In seed 1 play 267 they traded the job 17 times in 2.4 s, because each heard of the other 0.3 s late. Now the man who went out first keeps it.

## 2. Two men on one bag (#161, #163)

The bases are dealt when the ball is called. Nobody dealt them again while a throw was in the air or while a man held the ball. After a first baseman threw to second, he and the pitcher both went to first and both stood there, for up to 7 s.

Now a man on his way to a bag leaves it when he knows that a teammate covers it and sees that this man is there sooner (`live/one_to_a_bag.rs`). The man with the ball, and the man a throw comes to, keep what they do.

## 3. A runner on third on a single (#162)

The game counted the runner on third as the next man to throw out until he had scored. So the first baseman went out for the throw home, and nobody was in line for the throw to third or second. That runner scores without a play on a hit to the outfield. The coaching guide [Defensive Situations and Strategies](https://cdn2.sportngin.com/attachments/document/0098/4522/Defensive_Situations_and_Strategies.pdf) has one page for "runner on first, or runners on first & third": the shortstop lines up for third, the second baseman covers second, the first baseman stays at first, and the pitcher backs up third. [QC Baseball](http://www.qcbaseball.com/situations/cut-off-runner-on-first.aspx) has the same jobs for a runner on first and for runners on first and second.

Now a runner from third who is on his way home on a hit is not counted (`live/run_from_third.rs`), for the cutoff man and for the pitcher's backup. A runner who holds at third still counts.

## 4. What is not changed

- The pitcher changes the base he backs up four times or more on about 10 plays in 100 games. Most are throws to first behind a runner. This is left as it is.
- On two pop-ups in 100 games the second baseman and the shortstop both wait on second while the ball is in the air.
- `relay_base` uses the outfielder's own eyes for all men. This matters only when players' eyes differ.

## 5. Whole games

2 x 300 games, seeds 0 and 1000 (the second set in square brackets).

| | Fifth shared run alone | With this change and the backups |
|---|---|---|
| Runs per team-game | 4.84 [4.81] | 4.84 [4.82] |

The two sets differ by about 0.2 runs by chance alone, so a change smaller than that cannot be seen here. They were played before the last correction of the relay job.
