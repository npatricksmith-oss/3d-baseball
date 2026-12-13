# Opus review: air drag on a ball on the ground (rolling and sliding)

Reviewer: Opus 5.5, high effort, cloud thread. I wrote none of this change.
Branch `claude/project-thread-72o8a1`, head `8f83e1a` (game code unchanged since `3b3c46c`; `a86d41c` and `8f83e1a` change test set-ups only), from main `ca56564`. Brief: `REVIEW-roll-air-drag.md`.

**Summary.** The physics is right: the rolling ball's 1/(1 + k), the slide with air, and the closed form all agree with my own integration. Fielders' beliefs and the tables use the new law. No invariant is broken. There is no P1. The main finding (P2-1) is a game effect that the note and the ledger row do not report: **doubles on ground balls fall by about two thirds** (154 → 51 in 300 games), and doubles in all by about 17%, away from MLB. Also, the drag value 0.45 leaves out the one body of data for a sphere that rolls on a plane, which gives about twice the drag (P2-3), and the note understates how much shorter a grounder now rolls (P2-2).

## P1

None.

## P2

**P2-1. Ground-ball doubles fall by two thirds; doubles in all fall 17%. The note and ledger row do not report it.**
`examples/wall_balls` (300 games, seeds 0–299, hits secured by an outfielder past 70 m, by the scorer's bases):

| | main `ca56564` | branch | change |
|---|---:|---:|---:|
| Singles | 2,273 | 2,353 | +80 |
| Doubles, all | 777 | 645 | −17% |
| Doubles, launch below 10° | 154 | 51 | −67% |
| Doubles, launch 10–25° | 540 | 507 | −6% |
| Doubles, launch 25°+ | 83 | 87 | same |
| Triples | 12 | 8 | |
| Hits that reached the wall after a bounce | 870 | 643 | −26% |
| Hits that reached the wall rolling | 118 | 86 | −27% |

Doubles per team-game from these counts: 1.30 → 1.08 (outfield-secured only). MLB 2024: 1.60 doubles and 0.14 triples per team-game ([Baseball-Reference, MLB batting by year](https://www.baseball-reference.com/leagues/majors/bat.shtml)). The short-doubles note §2 already had too few doubles on grounders down the lines (MLB .063 per ball in play, sim .020); this change takes most of what was left. A difference of 103 ground-ball doubles is many standard errors (Poisson SE about 12 on 154), so it is not noise. Cause: the v² term takes a hard grounder's far roll from about 114 m to 73 m (P2-2), so a ball past the corner infielder dies before the corner or the wall, and the outfielder cuts it off. The scorer's count agrees (`extra_base_rates`, 600 games from seed 0): doubles 1,570 → 1,344 (1.31 → 1.12 per team-game, −14%), triples 27 → 19 (0.023 → 0.016; MLB 0.14), singles 6,070 → 6,255, home runs 1,029 → 1,037.
*Ask:* add doubles and triples (and ground-ball doubles) to the ledger row and note §15; say plainly that this change moves doubles away from MLB. Whether to merge as is, or with μ_r refitted (Q3 below), is the owner's choice; it should go to him with this number.

**P2-2. The note understates how much shorter a roll is now.** Note §15 says "a ball rolling from 25 m/s now stops in 74 m instead of 77 m". The 77 m was a ball that met the wall: `roll_air_check` starts it at y = 40 m, the CF wall is about 82 m away, and on main it rolled to the wall and caromed back (the 35 m/s line, 61.9 m on main against 76.3 m now, is the same carom). With no wall, on grass at μ_r 0.28, my integration gives 114 m before and 73 m now (−36%); from 15 m/s, 41 → 34 m. The spec and note figure "the air alone takes another 2–4 m/s²" at 28 m/s is also low: at 28 m/s the air takes 4.4 m/s² from a rolling ball and 6.2 m/s² from a sliding one (ρ 1.194 kg/m³). This matters for the μ_r decision: μ_r was set at M4 only so that a 25 m/s grounder rolls about 110 m; with C_D 0.45, keeping that roll needs μ_r 0.14 (0.18 at C_D 0.30, 0.05 at C_D 1.0).
*Ask:* correct the sentence in note §15 and the spec bullet ("2–4 m/s²"); put in the real roll-out change.

**P2-3. C_D 0.45 leaves out the data for a sphere rolling on a plane.** The spec argues 0.45 from a sphere in free air (the flight law at spin factor 1; smooth spheres 0.44–0.52). The one body of measurements of a sphere that rolls on a plane in still fluid (Carty 1957; Houdroge et al. 2023; Nanayakkara, Zhao, Terrington, Thompson & Hourigan 2024, *J. Fluid Mech.* 984 A13, [PDF](https://flair.monash.edu/publications/pdfs/NaZhTeThHo_jfm_2024b.pdf), §4) gives C_D ≈ 1 for 10³ < Re < 10⁴, against about 0.4 for a free sphere at the same Re. They give the cause as the plane's effect on the wake, not the contact. A rolling baseball is at Re 0.7–1.7 × 10⁵ (15–35 m/s); I found no data there, and a drag crisis could lower it. So the honest range is about 0.3 to 1.0, and the plane points up, not down. Sensitivity (below): C_D 1.0 closes the straight-in pickup gap on the hard grounders (p26 3.54 s against MLB 3.57 s) but stops three of the six video balls short of where MLB fielded them and takes GB hits to .229 [.230].
*Ask:* cite the rolling-sphere data in the spec bullet and widen the [E] range; keep 0.45 if the author likes (it is not worse sourced than the alternatives at baseball Re), but say the plane raises drag in the only data there are.

## P3

**P3-1. `air_law` clamp.** `max(1e-12)` is unreachable today (`drag` is 0; every `decel` is at least 0.1·μ_r·g or μ·g). If `DRAG_GRASS` is ever set above 2·√(decel·air) (0.25 s⁻¹ at full decel, 0.08 s⁻¹ at the 0.1 floor), the law becomes c·(u² − p²) and the clamp silently replaces `decel` with c·s², a faster stop. A `debug_assert!` or the coth branch would make it safe; the doc line already states the condition.

**P3-2. Two forces of the same size class are left out, both in the same direction as the open gap.** (a) Magnus force of the rolling spin, down onto the ground: with the flight law's C_L at spin factor 1 (0.38), at 28 m/s it is about 0.53 of the ball's weight; if rolling resistance scales with load, that is about +1.5 m/s² at 28 m/s (the air's drag there is 4.4). The plane may change this, and lift on a sphere near a wall can act away from it, so this is a size, not a correction. (b) The air's torque on the spin (`tau100` 22 s): to keep rolling, friction must slow the ball by about k/(1 + k)·v²/(τ₁₀₀·44.7) = 2.9·10⁻⁴·v², about 5% of the drag term. The spec names (a) but not its size; (b) is not named.

**P3-3. Relay cut table: the tolerance has crept from 0.04 to 0.09 s, and there is a one-sided bias.** Probe `rv_relay_table` (table vs `cut_throw_time_along`, 270–330 ft, 34–40 m/s): main worst 0.074 s, mean −0.016 s (world quicker in 66 of 83); branch worst 0.106 s, mean −0.022 s (58 of 69). The region where the table says the throw cannot reach home but the world's throw does has grown: main from 315 ft at 34–35 m/s, branch from 300 ft at 34–35 m/s and 315 ft at 36–37 m/s. A runner or fielder there believes a throw home past the relay man never arrives. These throws are rare and slow, so the game effect is small, but the new tolerance hides the bias. Suggest finer steps near each speed's reach limit, or a line in TASKS.md.

**P3-4. The fielder's unforeseen slide misleads him more now.** The spec's review figure ("during a slide his 0.5-s-ahead prediction is 0.25 m ahead") is from before this change. While the ball slips, the world now slows it at μ·g + c·v² and the fielder's model at μ_r·g + c·v²/1.4; at 20 m/s the gap goes from 1.7 to 2.6 m/s², so the 0.5-s error goes from about 0.21 to 0.32 m. Still inside a read's scatter, but the figure is stale.

**P3-5. Stale text and probes.** `examples/wall_balls.rs` computes `law_v_at_wall`/`law_t_at_wall` with constant μ_r·g. Spec §10 golden A13 ("exactly μ_r·g") holds only with ρ = 0 now (the test passes `air: 0.0`). `roll_air_check`: "mean MLB minus sim" divides by 6 when 5 balls reach; "roll from … on grass" starts on the infield dirt (y = 40 m is inside the 95-ft arc) and the 25/35 m/s lines meet the wall (P2-2).

**P3-6. Wind on the ground.** The flight law uses air speed v − wind; the roll and slide use ground speed. Games have no wind now, so no effect; one line in the spec's gap list.

**P3-7. Test set-ups (`a86d41c`, `8f83e1a`).** I checked each against "does it hide a fault": `matched_start` keeps each fielder test's crossing time and speed (its backward integration is independent of the closed form); `grounder_beside_cf` 10.3 → 10.8 and 14 → 15 m/s, `grounder` 30 → 35.5 m/s, the middle-infielder ball 44/−5 → 48/−3 m/s, saved play 102 struck 10% harder and steered 12°, all keep the premise their comments state. Only the cut-table tolerance (P3-3) covers a real belief error, and it was already there. Note that play 102 (a 98 mph grounder through the right side) is now fielded by the second baseman: one more sign of the GB hit drop.

## Answers to the brief's questions

**1. Physics.** Right.
- *1/(1 + k):* drag F through the centre, friction f at the contact, no slip a = r·α: m·a = −F + f, I·α = −f·r ⇒ a = −F/(m + I/r²). Friction acts forward here. My Python rigid-body integration (force and torque, no closed form) gives the roll-out within 0.5 mm of the code's formula (25 m/s: 73.185 vs 73.186 m).
- *Slide:* while it slips, kinetic friction is fixed, so the ball slows at μ·g + c·v² and the spin rises at μ·g/k; `slip_at` is v(t) − (sp − slip) − μ·g·t/k, monotone falling, and the bisection is bounded by the no-air slip time (the slip with air ends sooner). A spinless 25 m/s slide on grass ends at 1.348 s and 14.87 m/s in my integration (5/7 would be 17.86).
- *Closed form:* u = v + s, s = drag/(2·air) ⇒ du/dt = −air·(u² + q²); u = q·tan(θ0 − w·t), w = air·q; distance ∫ = ln(cos θ / cos θ0)/air − s·t; rest at u = s ⇒ t = (θ0 − atan2(s, q))/w. Signs and the shift are right; `roll_at(.., 0, ..)` gives (0, v0), and at the stop with s = 0 it gives speed exactly 0.
- *Clamp:* see P3-1.

**2. C_D.** See P2-3 for the source question. Sensitivity (one ball each, `roll_air_check`, time to the depth where MLB fielded it; MLB times from video):

| Play | MLB | main | 0.30 | 0.45 | 0.52 | 1.0 |
|---|---:|---:|---:|---:|---:|---:|
| q09 108.5 mph 3° 215 ft | 2.88 | 2.02 | 2.10 | 2.15 | 2.17 | 2.32 |
| p26 101.2 mph 4° 254 ft | 3.57 | 2.78 | 2.96 | 3.07 | 3.12 | 3.54 |
| p30 101.4 mph −1° 228 ft | 3.80 | 2.37 | 2.59 | 2.72 | 2.78 | 3.30 |
| p11 96.8 mph −13° 249 ft | 4.50 | 3.53 | 3.90 | 4.13 | 4.26 | stops at 248 ft |
| q19 81.1 mph −19° 219 ft | 4.25 | 4.14 | 4.62 | 4.96 | 5.17 | stops at 204 ft |
| q01 71.2 mph −4° 278 ft | 4.40 | 5.72 | stops 252 ft | stops 236 ft | stops 229 ft | stops 197 ft |

Games (300 games at seed 0 [1000]):

| C_D | Runs | GB hit | LD hit | FB hit | Reached on BIP |
|---|---|---|---|---|---|
| main (none) | 3.38 [3.52] | .249 [.248] | .626 [.617] | .079 [.090] | 29.6 [29.9] |
| 0.30 | 3.28 [3.46] | .244 [.240] | .626 [.632] | .076 [.087] | 29.1 [29.9] |
| 0.45 (branch) | 3.23 [3.52] | .243 [.239] | .628 [.629] | .084 [.096] | 29.5 [30.0] |
| 0.52 | 3.20 [3.43] | .237 [.237] | .631 [.627] | .082 [.089] | 29.0 [29.7] |
| 1.0 | 3.23 [3.32] | .229 [.230] | .646 [.615] | .083 [.087] | 28.9 [29.1] |

K%, BB%, PA and pitches move by no more than 0.3 and 0.5; no rules warnings in any run. Straight-in pickups in games (`runner_timing`, 600 games, runner on first, outfield singles, median time the fielder secures a ground ball of 100+ mph): CF 2.96 → 3.13 s, RF 2.83 → 3.00 s (main → branch); MLB straight-in pickup median 3.54 s (Q88 video note). Doubles by C_D (`wall_balls`, 300 games; all / launch below 10°): main 777 / 154; 0.30: 669 / 73; 0.45: 645 / 51; 0.52: 638 / 46. Even C_D 0.30 removes half of the ground-ball doubles, so a lower C_D alone does not keep them.

**3. μ_r and balls stopping short.** Yes, a game measure shows it: P2-1 (ground-ball doubles −67%, wall-reaching hits −26%). The soft video balls (q19, q01) arrive later than MLB at every C_D, and q01 never reaches 278 ft. The hard ones are still early. One constant μ_r cannot fix both ends; but μ_r has no source and was set only for a no-air roll-out of about 110 m, which this change cuts to 73 m. I think leaving μ_r unchanged is defensible for a change that is "add a missing force", but only if P2-1 is reported and the owner rules on whether to merge before μ_r is refitted. A refit against something measured (a roll-out or a corner-double rate by direction from Savant) would be the next task. I found no measured rolling resistance for a baseball on turf (search: Penn State and K-State work measure pace and timed rolls only).

**4. Fielders' beliefs.** All on the new law: `roll_path` and `fly_estimate` pass `roll_air(env)` to `roll_from`; the track's `roll_to` uses `roll_at`/`roll_stop_time` with `air`; `believed_path` goes through `path_dt` (no slide, as before, P3-4); the throw and cut tables are built at run time from `batted_path_dt` (`throw.rs` 192), so they include the air and the slide. No hard-coded table of roll times exists (I listed every `OnceLock`). The `env` given to `roll_to` is the world's `self.inp.env`, the same air the fielder's flight beliefs already use (`believed_flight`), and `roll_air` reads only ρ and the ball. Consistent with how the game treats what fielders know.

**5. Readers of `Segment::Roll`.** `BallPath::at`, `roll_into_wall`, `roll_from`, `skid` and the fielder track all pass `air`. `timeline.rs` reads only `t0`/`t_stop` and samples `path.at` every 0.05 s: right. `rolling_after` and the live.rs test helpers read `t_stop`/`r0`/`t0` only. Old law left only in `examples/wall_balls.rs` (diagnostic columns, P3-5). Nothing in game code assumes constant deceleration.

**6. Game numbers.** The later pickups explain fewer GB hits (.249 → .243 [.248 → .239]) and the doubles drop (P2-1). Runs 3.38 → 3.23 [3.52 → 3.52]: the seed-0 drop is about the size of the sets' spread, and C_D 0.30/0.52/1.0 give 3.20–3.28 at seed 0. FB hits rise in both sets (.079 → .084, .090 → .096) and LD hits a little; at 0.30 and 1.0 FB goes the other way at one seed, so I read it as noise (about 1.5 standard errors pooled). Not reported anywhere: the doubles and triples (P2-1).

**7. Invariants.** Determinism: every new transcendental call is `m::ln`, `m::cos`, `m::tan`, `m::atan2`, `m::sqrt`; no `mul_add`, no new maps. No outcome rolls: the change is deterministic physics. `ROLL_CD` is a named [E] constant with its argument in the doc comment and the spec. Agents: `bb_agents` is untouched; the fielder model lives in `bb_game` as before. Tests are not tautological: both new tests integrate the equation of motion step by step, separately from the closed form and the bisection.

## Verification

- Worktrees from the fetched branch; Rust 1.99.1 (`bin/cloud-setup.sh`), 4 CPUs.
- `cargo test --workspace` on `e42aa68`: 7 fielder tests failed (the ones `a86d41c` re-set). `cargo test --workspace --no-fail-fast` on `a86d41c` (sources touched): 657 passed, 4 failed (saved-play throw jobs, re-set in `8f83e1a`), 4 ignored. `cargo test -p bb_game --test throw_choices` on `8f83e1a`: 40 passed. Game code is the same in the three commits, so `8f83e1a`: 661 passed, 0 failed, 4 ignored.
- Standard run (`sim-cli games --n 300`, seeds 0 and 1000, `--no-default-features`) on `ca56564` and the branch: equal to the ledger row to the last digit printed. Same run with `ROLL_CD` 0.30, 0.52, 1.0.
- `roll_air_check` on main (example copied in), the branch and the three C_D values; `runner_timing` (600 games) and `wall_balls` (300 games) on main and the branch, summarised with a small script that reuses `analysis/statcast/first_to_third_spray.py`'s bins. `extra_base_rates` (600 games from seed 0) on main and the branch; `wall_balls` also at C_D 0.30 and 0.52.
- Independent Python checks: rigid-body roll with force and torque; slide with air; roll-outs and μ_r equivalents by C_D.
- Probe `rv_relay_table.rs` (P3-3), and the review's scripts: `/mnt/project-files/scripts/roll-air-drag-review/`.
- Sources: Nanayakkara et al. 2024 (above, read §4 for the rolling-sphere C_D and Carty's data); Baseball-Reference league batting for MLB 2024 doubles and triples.

## Resolution

Refit thread, 2026-12-13 (branch `claude/project-thread-nj4cc3`, rebased on main `d6fbb72`).
- P2-1 and Q3: grass μ_r refitted with the air on, 0.28 → 0.10 [E, 0.05–0.15] from slow-roll turf data (soccer, golf) and the one rolling-dominated video ball; doubles and triples now in the ledger row and note §16. Doubles per team-game: main 1.25, air at 0.28 1.03, air at 0.10 1.21 (MLB 1.60); ground-ball doubles 157 / 50 / 111 per 300 games.
- P2-2 fixed: note §15 and spec give 114 → 73 m on open grass and 4.4 m/s² (6.2 sliding) at 28 m/s.
- P2-3 fixed: spec cites the rolling-sphere data (C_D ≈ 1) and gives the range 0.3–1.0; 0.45 kept.
- P3-1 fixed: `debug_assert!` in `air_law`.
- P3-2 to P3-7: not changed (the gap list stands; P3-3 relay-table tolerance and P3-5 stale probe text left as written in the review).
