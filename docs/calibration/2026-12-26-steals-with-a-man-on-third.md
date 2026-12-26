# Steals of third, and steals of second with a man on third

**In short.** Our runners almost never stole third, and never stole second when a man was on third.
Real runners do both. Now a runner on second who is not looked back creeps toward third before he
goes. With men on first and third the runner on first goes, and the catcher may keep the ball so
that the man on third does not score. Both kinds of steal are now near the big leagues' numbers.

## What real players do

- **Third is stolen on the move.** Nobody holds a man on second. Men who stole third in 2023–26
  were 15.5 ft from second at the pitcher's first move and 31.4 ft at the release. Men who stayed
  were at 13.2 and 17.1 ft. A man who stole second from a standing start gained 11.4 ft in the same
  time, 4.5 ft less ([Baseball Savant, Basestealing Run Value](https://baseballsavant.mlb.com/leaderboard/basestealing-run-value),
  `analysis/statcast/steal_leads.py`, 1,158 steals of third and 6,835 of second).
- **With men on first and third the runner on first goes often, and is nearly always safe.** 19% of
  the steals of second in 2023–24 came with a man on third, and 92% of those runners were safe. The
  catcher often holds the ball, because a throw to second can let the man on third score.

## What was counted

- **Big leagues:** [Retrosheet](https://www.retrosheet.org/) event files for 2023 and 2024
  ([Chadwick mirror](https://github.com/chadwickbureau/retrosheet)), `analysis/retrosheet/steals_by_bases.py`.
- **Our game:** `cargo run --release --locked -p bb_league --example steal_timing -- 300 2`, the
  same 300 league games before (with [the runner who picks his pitch](2026-12-26-picking-his-pitch.md))
  and after. All numbers are for one team in one game.

| | MLB 2023–24 | Before | After |
|:---|---:|---:|---:|
| Steals of second | 0.627 | 0.630 | 0.720 |
| Caught at second | 0.133 | 0.130 | 0.137 |
| Steals of third | 0.100 | 0.007 | 0.093 |
| Caught at third | 0.016 | 0.007 | 0.013 |
| Steals of second, men on first and third, 0, 1, 2 out | 0.010, 0.032, 0.074 | 0 | 0.008, 0.017, 0.092 |
| Caught, the same | 0.002, 0.003, 0.005 | 0 | 0.002, 0.005, 0.013 |
| Steals of third, man on second only, 0, 1, 2 out | 0.008, 0.030, 0.022 | | 0.012, 0.020, 0.025 |
| Steals of third, men on first and second, 0, 1, 2 out | 0.006, 0.020, 0.015 | | 0.003, 0.012, 0.022 |
| Steals of second, first base only, 0, 1, 2 out | 0.120, 0.171, 0.190 | | 0.127, 0.157, 0.287 |
| Safe, all | 81% | 84% | 84% |
| Runs | 4.4 | 4.11 | 4.11 |

The 56 steals of third in 300 games are uncertain by about one in seven.

**Standard games** (`bb_cli games --n 300`, average players), before and after:

| | Seed 0 | Seed 1000 |
|:---|---:|---:|
| Steals | 362 → 497 | 333 → 500 |
| Caught | 66 → 78 | 66 → 81 |
| Runs for one team | 4.57 → 4.50 | 4.49 → 4.48 |

## The rules

They are in [agent-models §6.1](../agent-models.md). Fitted to the table above: how often the pitcher
does not look the runner back (20%), how often the runner expects a throw with a man on third (75, 55
and 20% with 0, 1 and 2 out), and how often the catcher sees the man on third come home on his throw
(0.8 of the times he gets no out). Fitted to Savant's leads: the creep, 0.94 m/s after 1.4 s.

A first version leaned into a harder, shorter walk. The runner was then 8 ft ahead at the release,
not 4.5, and he was safe too often.

## What is open

- With two out and first base only he still goes too often (0.29, big leagues 0.19). That is why the
  steals of second are above the big leagues' number.
- The man on third holds when the catcher throws to second. Real runners sometimes go home on it.
- Nobody steals home, and the defense has no play in which an infielder cuts the throw to second.
