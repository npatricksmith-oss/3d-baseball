# Third-base coach, 7855/83

Local branch `coach/third-7855-83`, baseline `9434897` (sim `30eeb41`). Original save `19cb21b8` scored Johnson. Baseline trace_play and cutoff_trace show him holding third. No outcome is prescribed. Scope is headless advice and runner choice only.

Baseline and candidate commands from sim, for each of 0 and 1000, are `cargo run --release --locked --no-default-features -p bb_cli -- games --n 300 --seed SEED`. Local logs in /tmp/coach83. Record both results in the metrics ledger after review.

## What the two agents know

The coach uses the third-base bag as an estimate of the box position. He reads current loose-ball motion or a throw with his own keyed observation and projects it with the existing physics. He can see a holder's posture, exchanges, visible relay jobs, the scoreboard and runner motion. He estimates a typical arm, transfer and runner speed. He evaluates a race home with the existing tag allowance and run values. He has no access to the runner's timing draw, goal or private top speed in this estimate. A runner approaching third uses his perceived throw destination to decide whether to look early. The second-base gate is unchanged.

On each eligible look the sign is available immediately [E]. The runner makes his own read first. A go adds one race spread to his margin and a stop subtracts one [E, default 0.20 s]. He applies the existing value rule with that evidence. Strong disagreements survive. No new calibration fit, compliance probability, delay, visibility cone, personality, animation or umpire change. Contact reads, forced moves, tag-up starts and between-base turnarounds keep their own logic. Existing two-out caution remains.

## Reproduce from sim

```sh
cargo test --locked -p bb_game --lib --test third_coach third_coach
cargo run --release --locked -p bb_game --example trace_play -- 7855 83 | grep 'third coach'
```

The saved play's MD5 is `87bc73acbcac8e977241d7194708febe`. It has no recorded beliefs. On the candidate, times are seconds from pitch release and positive margins favor running before caution and run value.

| Look | Time | Coach margin (s) | Sign | Runner margin (s) | Own | Final |
|---|---:|---:|---|---:|---|---|
| Approach | 7.373 | −0.044 | Stop | −0.324 | Stop | Stop |
| Touch | 7.907 | +0.170 | Stop | +0.266 | Stop | Stop |
| Shortstop receives | 8.807 | −0.848 | Stop | −0.803 | Stop | Stop |

Two runs of the release trace matched byte for byte. This example shows agreement. Separate tests force disagreement through controlled reads and check the actual runner goals over a range of fielding depths and speeds. The game fixture checks advice, serialization and recording parity without requiring a score or hold.
