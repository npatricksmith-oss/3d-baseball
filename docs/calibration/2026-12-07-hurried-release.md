# A hurried throw cannot cut the exchange (2026-12-07)

Branch `claude/project-thread-e9th0j` from main `303edfe`. Task: the next step of the [right-side grounders note](2026-12-07-right-side-grounders.md) §3 (review 2026-12-07 P2-1): on a hard ground ball right at the first baseman, with a runner on second, first and third open and 0–1 out, the runner went at once and was put out at third on 15% of those plays (MLB 2024: 0.3%).

## 1. Result

`caught_probe`, seed sets 0 and 1000 (600 games), average fielders. Runner on second, first and third open, 0–1 out, ground ball first played by an infielder. Batter out and runner to third / batter out and runner stays / runner out at third (share of that fielder's plays; MLB from `analysis/retrosheet/runner_on_second_grounders.py` on the 2024 Chadwick files):

| Fielder | MLB 2024 | Before (`303edfe`) | After |
|---|---|---|---|
| First baseman | 64 / 1 / 0.3 (351) | 76 / 4 / 15 (75) | 82 / 4 / 8 (77) |
| Second baseman | 76 / 3 / 0.2 (475) | 84 / 7 / 1 (76) | 85 / 9 / 0 (87) |
| Pitcher | 49 / 28 / 8 (109) | 2 / 69 / 17 (52) | 4 / 75 / 11 (57) |
| Third baseman | 12 / 58 / 2 (381) | 11 / 70 / 2 (94) | 10 / 73 / 2 (91) |
| Shortstop | 34 / 31 / 8 (472) | 11 / 61 / 10 (101) | 13 / 68 / 5 (110) |

All runners put out ahead of their base, all situations, 600 games: 174 → 145; force outs on runners 2,640 → 2,508. Double plays (`dp_probe`, seed set 0): 11.4% → 11.1% of chances (MLB 9.8%). Standard run: runs 3.76 → 3.83 [3.71 → 3.79], K% 19.4 [19.2], BB% 11.7 [11.9], GB hit .276 → .277 [.275], no rules warnings (ledger row). The rise in runs comes from the fewer runners put out on the bases.

## 2. The cause

The first baseman let go of the ball 0.38–0.42 s after he caught it (review P2-1). That is the hurried throw: the earliest release was `RUSH_MIN_FRAC` = 0.6 [E, unsourced] of his catch-to-release (`Transfer` 0.65 s plus his turn), 0.39 s for an average infielder. No measured player lets go that quickly:

- **Kita, Yamamoto & Maeda 2014** (*Int. J. Sport Health Sci.* 12:17–23, Table 1). Twelve college and two professional infielders fielded a ground ball rolled to them and threw "as quickly as possible" to a net 20 m away, with their usual footwork; the best of five tries each, timed at 300 Hz from the ball entering the glove to its release: **0.640 ± 0.068 s**. This is the grade-50 infield `Transfer` (0.65 s).
- **Statcast.** Báez's backhand from deep in the hole, 0.60 s, was shown as the quick exchange that made the play (MLB.com, "Javier Báez is baseball's best infielder", 2020). Catchers on steal throws, who always hurry: league mean 0.73 s, best catcher 0.64 s (Petriello, MLB.com 2018); fastest single plays 0.57 s (Cervelli) and 0.62 s (Maldonado, called "the standard for an individual play"; MLB.com 2016).

So a hurried throw can skip the footwork (the plant before a set throw), but not the exchange itself. Fix: `RUSH_MIN_FRAC` = 1 (agent-models §5.5). The runner's belief of a fielder's catch-to-throw (`TYPICAL_TRANSFER`, 0.75 s) is close to these measured times and is not changed.

`exchange_probe` (seed set 0, plays where the batter was put out): releases quicker than 0.55 s after the catch, shortstop 11.5 → 9.8%, second baseman 7.2 → 7.2%, third baseman 4.5 → 2.6%, pitcher 9.0 → 8.4%. Those left are short flips (`FLIP_S_50`, a separate [E]) and throws off the glove shoulder (turn −0.12 s, so 0.53 s).

## 3. Trials not kept

- **The runner allows for a hurried throw** (his belief of the catch-to-throw is the hurried 0.39 s on infield balls, and of the man holding the ball his earliest release): out at third on balls to the first baseman 15 → 9%, but stays 4 → 23% (MLB 1%) and second baseman stays 7 → 19% (MLB 3%); runs 3.71 [3.69]. It made the runner believe a time no player achieves.
- `RUSH_MIN_FRAC` 0.985 (Kita's 0.640 over 0.65): the same as 1 within the sets' spread (first baseman 7% out at third, runs 3.82 [3.78]). 1 is the plain statement of the source.

## 4. Where the runner is

His lead does not explain the outs. At contact he is 5.7 m off second moving toward third at 3 m/s (traced plays). Savant's 2024 basestealing data give runners on second 13.2 ft (4.0 m) off at the primary lead and 17.3 ft (5.3 m) at the pitcher's release ([caught-runners note](2026-12-06-caught-runners.md)); with his shuffle during the pitch's 0.4 s flight that is about 5.7 m at contact.

## 5. Open

- **The outs at third that are left (first baseman 8%, MLB 0.3%).** Traced after the fix (seeds 79/325, 34/92, 1000003195/40; the first baseman takes the ball 0.8–1.2 s after contact and lets go 0.62–0.70 s later, the runner is 0.2–0.3 s short). In two, the runner's first look reads the hard ball as going through to right field: his believed intercept is at (45, 66) and (32, 71), so he times the race to third as 6.8 s and goes. In the third, he reads the first baseman fielding it, but his race to third looks close enough (value 0.67) that he expects the play at first (0.9) and times third by the throw on from first. The world's first baseman, who sees him running, has p ≈ 1 at third (weight 1.1) and throws there. Roberts (*Baserunning*, Coaches Insider 2021-09-07): on a ball hit behind him to the first or second baseman the runner "can delay his reaction slightly and still advance". A sourced size for that delay, or for the runner's read of a hard ball at a fielder, is the next step.
- **Infielders' set exchange in games.** Kita's 0.64 s is a best effort on an easy roller. Game exchanges are longer: Statcast's 2016 second basemen on assisted outs averaged about 1.2 s (best 1.02 s; MLB.com "Measuring slick", 2016; text not read, search-engine summary only), and a Division I study estimated 1.0–1.1 s (Frey 2023, post). The sim's second baseman takes 0.79 s on the same plays (`exchange_probe`). Not changed here.
- The Báez test (`the_hurry_rule_matches_a_measured_backhand_exchange`) now keeps 86–89% of his arm against the measured 92% (tolerance 0.05 → 0.06): his 0.60 s is near his earliest release, so nearly the whole hurry cost applies. The speed losses (`RUSH_SPEED_LOSS`, `OFF_SPEED_LOSS`) are unsourced.
- The base receiver's catch-and-throw (TASKS) now has no hurry: 0.455 s at its quickest (`QUICK_RETURN_S` follows, 0.27 → 0.455 s).
