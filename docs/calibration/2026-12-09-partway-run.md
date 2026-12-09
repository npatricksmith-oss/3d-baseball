# Runner from first going partway on a ball in the air (2026-12-09)

Thread "Fix runner holding on doubles with 0-1 out", branch `claude/project-thread-c5rcl8` from main `544df38`. Follows [decide-before-bag](2026-12-09-decide-before-bag.md).

## 1. What the sim did

With 0 or 1 out, a runner from first who reads that a ball in the air may be caught goes partway: as far as he can get back from (agent-models §6.3). He moved out to that spot at no more than `HOLD_CREEP_MPS` = 3.0 m/s, the speed of a lead shuffle.

Probe `examples/r1_double_trace` (600 games, seed 0, main `544df38`), doubles with only a runner on first, 0–1 out, launch angle 10° or more:

| | Runners | Scored | Ball down (median) | Hold ends | At second |
|---|---:|---:|---:|---:|---:|
| Held partway at first look | 131 (86%) | 7% | 3.52 s | 2.23 s, 10 m off first | 4.83 s |
| Went at first look | 21 | 38% | 2.22 s | | |
| Two out (goes at contact), same balls | 96 | 49% | 3.42 s | | 3.48 s |

The hold ends 1.5 s before the ball lands, so the read is not the main delay. The time is lost in the shuffle: at 2.23 s the held runner is 10 m off first and moving at 3 m/s. From there he needs 2.6 s more to reach second. With two out, the race already matches MLB (Statcast LA split: two-out liners 47%, flies 54%; [held-runner note](2026-12-07-held-runner-gap-liners.md)).

## 2. Sources

- No published measurement of how fast a runner goes partway was found. Coaching guides send him "halfway" on a fly with fewer than two out ([USA Baseball, Baserunning](https://cdn3.sportngin.com/attachments/document/e007-2640932/Baserunning_-_USA_Baseball.pdf); [club guide](https://cdn1.sportngin.com/attachments/document/0141/5675/Baserunning.pdf)). They give no speed. The 3.0 m/s value had no source for this use: it is the lead shuffle's speed (Q27).
- MLB 2024 highlight video (owner chose to time video first). Finder `analysis/video/find_partway_clips.py` (Savant 2024 balls in play, launch angle 10° or more, fielded 60 m or more out, only a runner on first, 0–1 out). It found 187 double and triple clips; 82% have the runner scoring (the highlights favour runs). In about 25 clips viewed, the camera follows the ball and first base is out of frame. Only 3 show the runner early:

| Play | Outs | Ball | Runner |
|---|---:|---|---|
| Duran double, Rafaela on first | 1 | fly to deep CF, 113 m | about 12 m off first 1.0 s after contact: ran from contact |
| Harper double, Turner on first | 0 | liner to CF, 109 m | 9.4 m off first 0.6 s after contact: ran from contact |
| Thomas double, Kwan on first | 0 | sharp liner to LF, 95 m | held; rounded second about 4.3 s after contact (sim: shuffler 4.8 s, goes at contact 3.5 s) |

Positions are read along the base line between the two bags in the frame (±1–2 m). The contact time is set from the bat in the frames; the audio onset often picked the release.

## 3. Change

A runner going partway runs out to his hold on his own legs (the cap is removed). His target still moves from one look's hold to the next over one look interval, so he does not surge and stop at each look (review 2026-11-30 P3-2); the test for that still passes. Test `a_runner_holding_partway_on_a_fly_runs_out_without_stop_and_go` now also checks that on a deep fly he is past halfway 2 s after contact (15.5 m; 10.4 m with the old cap, which fails).

## 4. Results

`runner_rates`, 1,800 games (seeds 0–1799), main `544df38` → branch:

| | Main | Branch | MLB |
|---|---:|---:|---:|
| First to home on a double | 27.5% (out 2.6) | 30.5% (out 3.1) | 38.1% (2.5) |
| By outs 0 / 1 / 2 | 13.0 / 14.6 / 44.7 | 17.0 / 21.2 / 44.4 | 28.6 / 32.0 / 52.3 |
| First to third on a single | 22.9% (out 1.5) | 23.3% (out 1.5) | 31.7% (1.1) |
| Second to home on a single | 57.8% | 57.8% | 61.7% |
| Outs after a catch, per team-game | 0.037 / 0.029 | 0.038 / 0.028 | |

## 5. Standard run and what is left

Standard run, main `544df38` → branch `58f7fa0`, seeds 0–299 [1000–1299]: runs 3.36 → 3.38 [3.46 → 3.46]; PA/team-game 37.8 → 37.9 [38.3 → 38.2]; K% 19.6 → 19.5 [19.5 → 19.4]; BB% 11.8 → 11.9 [12.0 → 12.0]; HR/PA 2.21 → 2.18% [2.41 → 2.39%]; reached on BIP 29.6 → 29.8% [29.7 → 29.7%]; GB .250 → .254 [.252 → .251]; LD .627 → .629 [.612 → .612]; FB .080 → .081 [.088 → .090]; PU .004 → .004 [.003 → .003]; no rules warnings. 656 tests pass.

**What is left.** With 0–1 out the runner from first still scores on 17–21% of doubles against MLB's 29–32%. The rest is the hold itself: 86% of these runners hold at their first look (catch read above 20%), and the hold ends about 2.2 s after contact. Two of the three clips had the runner running from contact. Whether the read holds too often on gap balls (catch-chance calibration on balls that drop, the 0.5 s look interval, unsourced) is the next question.

## 6. Review fixes ([Opus review](../reviews/2026-12-09-opus-partway-run-review.md))

No P1. **P2-1 (fixed):** at each look the runner works out his hold again from a fresh noisy read, and the hold moved about 0.8 m from look to look by noise alone. Running to each one at full speed, he rocked back and forth (runner from first on flies, two or more changes of direction while the ball is up: 21% on main, 45% on the first build). Now a later look's hold within `HOLD_BAND_M` = 1.0 m [E, unsourced] of his target leaves it where it is: 25% (the reviewer's probe), doubled off after a catch 13 → 8 of 600 games. Test `tests/partway_hold.rs`. **P2-2 (open):** held runners now leave the hold about 13 m off first, past where the curve round second starts (12.4 m), so 57% take second at the tight turn (4.7 m/s; 27% on main). A late join to the curve, a smaller swing that fits the ground left, is the fix; it changes every rounding runner, so it is a task of its own. **P2-3 (open, not caused here):** with none out the runner sent home from third is out on about a quarter of sends (12% on main; MLB about 6% of all sends); this change gives that rule more close races. **Q5 (advice):** the first look's catch score is the mean of eight read paths, not a chance; flies it scores 0.5–0.8 are caught 89–95% of the time, and 59% of doubles read above 0.2 at the first look. Calibrating it (and refitting the 0.2/0.8 cut-offs fitted on 2026-11-19 with this score) is the lever for the rest of the gap.

After the fixes (`933a68b`): 657 tests pass. Standard run: runs 3.36 → 3.37 [3.46 → 3.48], the rest within noise (ledger row). `runner_rates` 1,800 games: runner from first scores on a double 27.5 → 30.4% (out 2.6 → 2.9%), by outs 13.0 / 14.6 / 44.7 → 17 / 21 / 45%; outs after a catch 0.032 → 0.030 per team-game. Held runners at second 4.83 → 4.22 s after contact (the MLB clip of a held runner: about 4.3 s).

## 7. The turn at second (owner chose "fix the turn at second first")

The review's P2-2: held runners now leave their spot about 13 m off first, past where the full swing round second starts, so 57% run the line and turn at the bag at the tight turn's 4.7 m/s, against 27% on main.

**Built and measured** (`f25c645`, reverted in `3cba562`): a runner who means to go on once he is past the full swing's start takes a shorter swing from where he is: the same 2.2 m out, its two bends as tight as the ground left needs (bend radius ((l/2)² + (h/2)²)/h), down to bends as tight as the tight turn (about 10 m out), within his grip; legs, drawing and `run_time_rounding` alike. A test checked the drawn path (through the bag, never inside the diamond, sideways acceleration within 7 m/s²). Held runners through second: tight turns 57% → 28%, at second 4.22 → 4.32 s after contact. `runner_rates`, 1,800 games: runner from first scores on a double 30.4 → 29.5%; first to third 23.1 → 21.8%; second to home 57.7 → 55.1%; two-out runner from first home 45 → 43%. Every extra-base rate fell, away from MLB.

**Why.** The tight turn does not cost time. A runner's time from where he is to where the path rejoins the next line (league runner, top 8.2 m/s):

| Starts, m before the bag, at m/s | Late swing | Full path | Line and tight turn |
|---|---:|---:|---:|
| 15, 3 | 4.61 s | 4.60 s | 4.58 s |
| 14, 3 | 4.48 | 4.46 | 4.44 |
| 14, 6 | 4.23 | 4.22 | 4.19 |
| 12, 7 | 4.12 | 3.88 | 3.87 |
| 11, 8 | 4.07 | 3.70 | 3.68 |

The line and tight turn is as fast as the full path and faster than any late swing, because it is charged no extra length: it is drawn as a square corner at the bag. A rule that let the runner take the faster of the two would almost never choose the swing. So the slower speed through second does not make these runners later home; it shows only as a square corner on screen. The real fault is that the tight turn is too cheap: a 3.2 m turn that touches the bag needs a small swing about 0.9 m out and some extra length. Pricing it right would make it slower, not faster, so it cannot close the gap to MLB. The late swing is not kept.
