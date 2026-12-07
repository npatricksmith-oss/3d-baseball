# A hurried throw cannot cut the exchange (2026-12-07)

Branch `claude/project-thread-e9th0j` from main `303edfe`. **Final value `RUSH_MIN_FRAC` = 0.88 (§6); §1–§5 describe the first build with 1.** Task: the next step of the [right-side grounders note](2026-12-07-right-side-grounders.md) §3 (review 2026-12-07 P2-1): on a hard ground ball right at the first baseman, with a runner on second, first and third open and 0–1 out, the runner went at once and was put out at third on 15% of those plays (MLB 2024: 0.3%).

## 1. Result

`caught_probe`, seed sets 0 and 1000 (600 games), average fielders. Runner on second, first and third open, 0–1 out, ground ball first played by an infielder. Batter out and runner to third / batter out and runner stays / runner out at third (share of that fielder's plays; MLB from `analysis/retrosheet/runner_on_second_grounders.py` on the 2024 Chadwick files):

| Fielder | MLB 2024 | Before (`303edfe`) | After |
|---|---|---|---|
| First baseman | 64 / 1 / 0.3 (351) | 76 / 4 / 15 (75) | 82 / 4 / 8 (77) |
| Second baseman | 76 / 3 / 0.2 (475) | 84 / 7 / 1 (76) | 85 / 9 / 0 (87) |
| Pitcher | 49 / 28 / 8 (109) | 2 / 69 / 17 (52) | 4 / 75 / 11 (57) |
| Third baseman | 12 / 58 / 2 (381) | 11 / 70 / 2 (94) | 10 / 73 / 2 (91) |
| Shortstop | 34 / 31 / 8 (472) | 11 / 61 / 10 (101) | 13 / 68 / 5 (110) |

All runners put out ahead of their base, all situations, 600 games: 174 → 145; force outs on runners 2,640 → 2,508. Double plays (`dp_probe`, seed set 0): 11.4% → 11.1% of chances (MLB 9.8%). Standard run: runs 3.76 → 3.83 [3.71 → 3.79], K% 19.4 [19.2], BB% 11.7 [11.9], GB hit .276 → .277 [.269 → .275], GB fielder's choice .077 → .067 [.076 → .067], no rules warnings (ledger row).

What the review measured besides (600 games, review P2-2): outs on runners 2,845 → 2,721, most of them runners forced at second on infield ground balls (2,163 → 2,082). A forced runner from first on an infield ground ball is put out 43.0 → 40.9% of the time (MLB 2024 49.6%): **away from MLB**. Runners on second hold 48.9 → 51.8% (MLB 33%). The batter is safe on more infield ground balls with the bases empty (11.0 → 11.8%). Third basemen's releases under 0.45 s after the catch 120 → 2; infield throws that land before anyone catches them 132 → 96. The rise in runs fits the 124 fewer outs on runners, most of them force plays.

## 2. The cause

The first baseman let go of the ball 0.38–0.42 s after he caught it (review P2-1). That is the hurried throw: the earliest release was `RUSH_MIN_FRAC` = 0.6 [E, unsourced] of his catch-to-release (`Transfer` 0.65 s plus his turn), 0.39 s for an average infielder. No measured player lets go that quickly:

- **Kita, Yamamoto & Maeda 2014** (*Int. J. Sport Health Sci.* 12:17–23, Table 1). Twelve college and two professional infielders fielded a ground ball rolled to them and threw "as quickly as possible" to a net 20 m away, with their usual footwork; the best of five tries each, timed at 300 Hz from the ball entering the glove to its release: **0.640 ± 0.068 s**. This is the grade-50 infield `Transfer` (0.65 s).
- **Statcast.** Báez's backhand from deep in the hole, 0.60 s, was shown as the quick exchange that made the play (MLB.com, "Javier Báez is baseball's best infielder", 2020). Catchers on steal throws, who always hurry: league mean 0.73 s, best catcher 0.64 s (Petriello, MLB.com 2018); fastest single plays 0.57 s (Cervelli) and 0.62 s (Maldonado, called "the standard for an individual play"; MLB.com 2016).

So a hurried throw can skip the footwork (the plant before a set throw), but not the exchange itself. Fix: `RUSH_MIN_FRAC` = 1 (agent-models §5.5).

*Corrected after the review (P1-1):* Kita's infielders used their usual footwork, and Table 1 has a hop (0.075 s) and a stride (0.197 s) inside the 0.640 s. So 0.64 s is the quickest *set* throw, not a floor for a throw that skips the hop or stride. The Statcast cases are long throws made with a step. The value 1 is a choice (a long throw needs a step), not a sourced floor; by the table's phases a throw without the hop takes about 0.57 s (0.88) and one with neither hop nor stride about 0.37 s or more (an inference). §6. The runner's belief of a fielder's catch-to-throw (`TYPICAL_TRANSFER`, 0.75 s) is close to these measured times and is not changed.

`exchange_probe` (seed set 0, plays where the batter was put out): releases quicker than 0.55 s after the catch, shortstop 11.5 → 9.8%, second baseman 7.2 → 7.2%, third baseman 4.5 → 2.6%, pitcher 9.0 → 8.4%. Those left are short flips (`FLIP_S_50`, a separate [E]) and throws off the glove shoulder (turn −0.12 s, so 0.53 s).

## 3. Trials not kept

- **The runner allows for a hurried throw** (his belief of the catch-to-throw is the hurried 0.39 s on infield balls, and of the man holding the ball his earliest release): out at third on balls to the first baseman 15 → 9%, but stays 4 → 23% (MLB 1%) and second baseman stays 7 → 19% (MLB 3%); runs 3.71 [3.69]. It made the runner believe a time no player achieves.
- `RUSH_MIN_FRAC` 0.985 (Kita's 0.640 over 0.65): the same as 1 within the sets' spread (first baseman 7% out at third, runs 3.82 [3.78]).

## 4. Where the runner is

His lead does not explain the outs. At contact he is 5.7 m off second moving toward third at 3 m/s (traced plays). Savant's 2024 basestealing data give runners on second 13.2 ft (4.0 m) off at the primary lead and 17.3 ft (5.3 m) at the pitcher's release ([caught-runners note](2026-12-06-caught-runners.md)); with his shuffle during the pitch's 0.4 s flight that is about 5.7 m at contact.

## 5. Open

- **The outs at third that are left (first baseman 8%, MLB 0.3%).** Traced after the fix (seeds 79/325, 34/92, 1000003195/40; the first baseman takes the ball 0.8–1.2 s after contact and lets go 0.62–0.70 s later). In two, the runner's first look reads the hard ball as going through to right field (a debug print of `with_expected_play`, not committed: believed intercept (45, 66) and (32, 71)); in the third he expects the play at first. *But going is right* (review P2-3): in MLB the runner from second goes on these balls (64% take third with the batter out, 1% stay) and is almost never put out. A delay would add holds, as the rejected trial in §3 shows. In seed 79/325 he is still at his shuffle speed 0.4 s after contact and needs about 1.5 s to get from 3 to 7.5 m/s: the race is lost by 0.4–0.6 s. Next step: the race itself (when he breaks from his shuffle on a ground ball, how fast he gets to full speed, and whether the throw across is quicker than MLB's), checked against a measured contact-to-third time for a runner from second on a ground ball to the right side (video).
- **Infielders' set exchange in games.** Kita's 0.64 s is a best effort on an easy roller. Game exchanges are longer: Statcast's 2016 second basemen on assisted outs averaged about 1.2 s (best 1.02 s; MLB.com "Measuring slick", 2016; text not read, search-engine summary only), and a Division I study estimated 1.0–1.1 s (Frey 2023, post). The sim's second baseman takes 0.79 s on the same plays (`exchange_probe`). Not changed here.
- The Báez test (`the_hurry_rule_matches_a_measured_backhand_exchange`) now keeps 86–90% of his arm against the measured 92% (tolerance 0.05 → 0.06); with 0.6 it kept 91–96% (review P2-1; the test comment gave 88–91%, wrong). His 0.60 s is near his new earliest release, so he pays the whole no-stride loss though the new reading keeps the stride. To fix with the value (§6).
- The base receiver's catch-and-throw (TASKS) now has no hurry: 0.455 s at its quickest (`QUICK_RETURN_S` follows, 0.27 → 0.455 s).

## 6. Review and the owner's choice

Opus review 2026-12-07 ([review](../reviews/2026-12-07-opus-hurried-release-review.md)): P1-1 (the source is the set throw, not a floor), P2-1 (the same release costs more), P2-2 (the force at second moves away from MLB), P2-3 (the next step), P2-4 (ledger GB hit on seed 1000). The value 1 was already on main (`863cf36`, owner "merge what's been done. Test after"). The owner chose (2026-12-07 05:43 UTC) the floor the table's phases give: **`RUSH_MIN_FRAC` = 0.88**, the hop skipped and the stride kept (0.572 s for an average infielder), an inference, not a measured throw.

Measured with 0.88 (`10c78ec`, 600 games; same games as the trial): out at third on balls to the first baseman 7% (MLB 0.3%; before this work 15%), shortstop 4%, pitcher 12%; forced out at second on infield grounders 41.0% (43.0% before, 1: 40.9%; MLB 49.6%); runners put out ahead 145, force outs on runners 2,538; double plays 11.1% of chances (seed 0); runs 3.83 [3.81]; GB hit .276 [.276]; GB fielder's choice .069 [.069]. So 0.88 and 1 give the same games within the sets' spread: the change from the old 0.6 is what moves them. The force-out gap at second was there before (43.0 against 49.6%): a separate fault (TASKS).

With 0.88 the on-balance hurry exists again (0.572–0.65 s). On a 33 m throw to first it does not pay (0.078 s saved, about as much lost to the 10% slower throw), so an on-balance shortstop short of time waits for his set exchange (new test), and the hurry tests use a man moving away. The Báez check keeps 88–93% of his arm (measured 92%) at its old tolerance, 0.05 (P2-1). The hurry cost is not split by what is skipped; at the earliest release he pays the full rush loss, though he keeps his stride (P2-1's deeper point, deferred: the losses are unsourced).
