# Review: honest strike judgment and refitted take shares (Q111-Q113)

Reviewer: Opus, high effort, a separate cloud thread that wrote none of the change. Date 2026-12-04. Read-only: no game code changed, nothing committed or pushed.

Range: `git diff origin/main...origin/claude/project-thread-bf3dxc`, main `3c1736b` to head `88612c6`. Game code: `bb_agents/src/batter.rs` (`DISCIPLINE_C50`, `DISCIPLINE_B50`, `APPROACH_SHARE`), `bb_agents/src/attributes.rs`, one test bound in `bb_ffi/src/lib.rs`. The rest is probes (`bb_game/examples/*_probe.rs`), one Statcast script, notes §35-§37, spec §3.5 and §10, the ledger row and TASKS.

## Result

The change is correct and keeps the invariants. It can merge. Nothing in it needs a new owner ruling. The numbers in the ledger and in note §37 come out the same when I run them, and the heart swing rates by count hold on games the fit did not use. All 611 tests pass on `88612c6`.

There are three P2 items. None of them blocks the merge, but two of them change what the note says is true:

- **P2-1.** The note says that the batter's read of the pitch type is honest. That is true only when you put all reads together. When you split by what he reads, he is too sure when he reads a fastball and not sure enough when he reads a breaking ball or a changeup. The two errors cancel in the pooled table.
- **P2-2.** With grade 50 now honest, the grade spread makes a high-Discipline batter too sure of himself and biased to "ball". A higher grade should come closer to honest, not go past it.
- **P2-3.** The sit approach now covers neutral counts too (1-1 sit share 0.57). The spec still gives the reason as "hitter's counts". The shares cover the same gap as the low edge swings.

The stuck play at `d3ee642` is the known missing rundown. This branch did not cause it. The test bound change is the right size. Its cause is how the 0.1 s positions are taken, not a runner out of place.

## Findings

### P2-1. The pitch-type read is honest only when all reads are put together

`read_calibration_probe 60 0` (my run, same as the note) puts each decision in a bin by his weight on his read, and by where he believes the pitch will cross. The pooled column agrees with the note: share right is within about 5 points of the weight. The probe also prints the same table split by what he reads (fastball group: FF, SI, FC; other group: the rest). That split does not agree:

| He sees it in the zone, weight bin | Reads a fastball: weight / share right | Reads another type: weight / share right |
|---|---|---|
| 0.5-0.6 | 0.55 / 0.27 | 0.55 / 0.61 |
| 0.6-0.7 | 0.65 / 0.41 | 0.65 / 0.71 |
| 0.7-0.8 | 0.75 / 0.58 | 0.76 / 0.80 |
| 0.8-0.9 | 0.86 / 0.76 | 0.85 / 0.87 |
| 0.9-1 | 0.97 / 0.97 | 0.96 / 0.96 |

Seeds 1000-1059 give the same pattern (0.6-0.7: fastball read 0.65 / 0.38, other read 0.65 / 0.74). At the edge and off the plate the fastball reads are still too sure (edge 0.6-0.7: 0.66 / 0.50), but less.

So when he reads "fastball" and is not sure, he is right much less often than he believes. When he reads a breaking ball or a changeup and is not sure, he is right more often than he believes. The pooled table hides this because the two groups have errors in opposite directions. This conditioning is fair: what he reads is his own information. About one decision in ten is a fastball read below weight 0.8.

Two cautions. (a) "Right" means the exact type. A fastball read that is wrong may only be FF against SI or FC. Those pitches move differently, but less than a breaking ball does. The probe cannot tell this apart. (b) This branch did not touch the read, so the problem was already there on main.

The answer to brief question 1: binning by his own aim is a fair test, because his aim is his own information. But the test must also split by everything else he knows that the decision uses: what he reads, the count, and two strikes against fewer. A better test:

1. Use the same bins, split by read group, and score "wrong" two ways: wrong type inside the same group, or fastball against breaking or off-speed.
2. Do this for two-strike pitches on their own.
3. Give one number per group (mean of weight minus right, or a Brier score), so that a later change can be compared.

If the error is mostly fastball against breaking ball, this is a likely cause of the breaking-ball chases and of the edge-swing shape by pitch type. Before you go on with the edge swings, look at the filter's pitch-type model (prior mix and the likelihood width per type) against the world's.

The contact-chance check (`BB_CONTACT_CAL=1`) on `88612c6`: in the zone he is about 3 points too sure (0.76 believed, 0.73 real; 0.81 against 0.78). The "off the plate" rows that note §35 gives (0.65 to 0.76, 0.75 to 0.71) cannot be made again on this branch. With the honest judgment he no longer makes full swings at pitches his aim puts more than 8.5 cm off the plate, so that table is empty. The figure was measured on main, as the note says. But the note should say that the off-plate contact belief is no longer tested by real swings. It still decides his takes there. A probe-only counterfactual swing on taken pitches would test it.

### P2-2. A high Discipline grade now makes the batter mis-judge in the other direction

`attributes.rs` keeps the old spreads around the new centre: c = 1 + 0.15 per 10 grade points, b = 0 − 0.25 per 10 points. Thus grade 80 is c 1.45, b −0.75 (spec §10 table), and grade 68 ("Elite" archetype) is c 1.27, b −0.45. A c above 1 means more sure than his evidence, and a negative b means "everything looks like a ball". When grade 50 had a lean (c 0.5, b +1.4), a higher grade moved him toward honest. Now a higher grade moves him past honest. The comment at `attributes.rs:86` ("removes the 'everything looks like a strike' bias") and spec §10 line 995 ("removes the swing bias") are no longer true.

Games are not changed by this today: `Population` gives every batter grade 50 Discipline, and only `sens_lab`/`arch_lab` use the spread. But it will matter when ratings come. Suggest: cap c at 1 and b at 0 for grades above 50 (a good eye cannot be better than honest), or let the grade move something else (for example the decision noise). Put this in the spec as "Proposed". Until then, fix the two lines.

### P2-3. The sit now covers a neutral count; the spec's reason does not

The refit changed 1-1 from take 0.075 to sit 0.566. It also raised 2-1 sit to 0.804 and 3-1 sit to 0.885. The spec (§3.5) still gives the reason as "Real batters in hitter's counts look for one pitch". A 1-1 count is not a hitter's count. At 1-1, 2-1 and 3-1 most pitches are now sits, so the weighing decision has only a small effect in those counts.

The fit is correct for what it is meant to do (next finding). But the shares now cover the same gap the note finds at the edge: the weighing batter does not believe a strike strongly enough to swing (`approach_fit_probe`: at a heart pitch, weighing swings 76% at 1-1, 43% at 2-0, 24% at 3-1, 0% at 3-0, against MLB 84 / 65 / 82 / 19). The earlier review (sit approach, P2-1) found this gap at 2-0 and 3-0. It is now bigger. Suggest: the spec says plainly that the shares cover this gap, and that they must be fitted again when the edge-swing cause is found. Otherwise a later fix of the decision will push heart swings at 1-1 to 3-1 above MLB, with no sign of why.

### P3-1. The refit method is right; it uses the decision before check swings

`approach_fit_probe`: take share = 1 − MLB / weigh, and sit share = (MLB − weigh) / (sit − weigh). These are the correct inverses of "swing rate = (1 − take) × weigh" and "swing rate = (1 − sit) × weigh + sit × sit-rate". The sit rate in the probe (`decision.swing || decision.heart`) is the same as `pa.rs:610`. The probe fits on the decision at commit, but MLB's rate and the "played" column are full swings after any check. At heart pitches this makes no difference that I can measure: at 0-1, 0.881 × (1 − 0.072) = 0.818, and played is 0.819. A refit on the final commit gives the same shares within the noise (0-0 0.405, 1-0 0.102, 2-0 0.473, 3-0 0.216, 3-1 0.889; 1-1 0.596 and 2-1 0.767 move by about 0.04, inside their noise). Not a defect. Write in the probe's header that it fits before check swings.

### P3-2. The called-zone script puts high pitches inside the zone in "below"

`called_strike_by_edge_distance.py` uses the same distance rule as `swing_curve_by_edge_distance.py` (ball radius 1.44 in, plate half-width 17/24 ft, the rounded corner from `hypot`). That is also the sim umpire's test (`Zone::is_strike`). I fetched the same six Savant days again and ran the script. It gives the note's figures exactly: all 50% at −0.5 cm, beside −0.1, below −1.3; 29.0% at 0-2 cm out, 7.9% at 4-6 cm, 1.3% at 8-10 cm. The "all" result stands.

But the side label is wrong for pitches inside the zone. `'above' if z > top ...` can never be true for a pitch inside the zone, so a pitch inside the zone near the top edge goes into "below". That is why "above" has no rows inside the zone. The "below −1.3 cm" point therefore mixes the top and bottom edges. Use `z > (top + bot) / 2`, as `swing_curve_by_edge_distance.py` does. This does not change the note's main claim.

### P3-3. The test bound: the right size; the cause is how the 0.1 s positions are taken

I put the old bound back in my local copy and ran the test: `play 208 at 8.50 s: 0x106 off the bag while down by 0.143 m (base 1, end_in -0.1047)`. That is 4.7 ms more than 0.1 s, and 14 cm, which is a blend toward the bag, not a runner in the wrong place. `live::Sim::record` takes everyone's position "every 0.1 s" with a floating-point test, `((t − t_contact)/0.1).fract() < DT/0.1`. That test sits on the edge of its own threshold. When I copy it in Python, it now and then gives a 7-tick (0.117 s) gap or a 5-tick gap instead of 6 (about 2 in 250). So one track sample plus one tick is the right bound for the sampler as it is. A cleaner fix is to take positions on an integer tick count (as `SAMPLE_EVERY_TICKS` does for the rules engine). Then the old 0.1 s bound would hold. Client-only effect; defer.

### P3-4. The stuck play is the known missing rundown

`sim-cli game --seed 176 --pbp` at `d3ee642` (game 176 of `games --seed 0`, whose game seeds are `seed × 1,000,003 + i`) shows play 13: a line drive up the middle (84 mph, 18°) with a runner on, then 1,947 `runner_between_bases` warnings and `play_timeout`. This branch changes no live-ball or rules code (`git diff --stat` on `bb_game/src` and `bb_rules` is empty), so it can only change which batted balls happen. The pattern (a fielder holds the ball, a runner is caught between bases, nobody closes) is the case agent-models §6.4 names: "a rundown, which is not modelled (the fielders do not close on a trapped runner)". `MAX_TURNS` = 1 is the stand-in. The timeout puts runners back on the last base touched, so the game goes on with a plausible state, but the clip shows a long stand-off. It is rare: 0 in the 600 standard-run games on `88612c6`, 1 in 600 on `d3ee642`. Severity: low for statistics, visible to the owner if it happens in a watched game. It is already in TASKS. I did not trace it further.

### P3-5. Small docs and test items

- `attributes.rs:86` and agent-models line 995: see P2-2.
- Note §35 item 1, off-plate contact belief: see P2-1 (no longer testable by real swings).
- There is still no test that holds the heart swing rate by count (deferred from the last review). This change is the second time the shares moved without a test failing.
- I found no other stale text about Discipline 0.5 / +1.4 or the old shares in specs, code comments or current-figure text. The old values are only in dated notes and the ledger, which is correct.

## Invariants

- **No outcome rolls; draws unchanged.** The game change is constants only. The approach draw is the same single `AgentPolicy` draw (BATTER, sub_index 0).
- **No probe env read in sim code.** `git diff` shows no `env::var` added under `sim/crates/*/src`. `BB_CONTACT_CAL` is read only in `examples/read_calibration_probe.rs`. The env-override and zone-widen patches are in `docs/calibration/patches/` and are not applied.
- **Determinism.** The standard run on `88612c6` gives the ledger's numbers to the last digit (below).
- **No tautological tests.** The only test change makes a bound wider by one tick, with the physical reason (P3-3). There are no new tests.

## Verification

All on `88612c6` in a fresh worktree, Rust 1.99.1, 4 CPUs.

| Check | Result |
|---|---|
| `cargo test --workspace` | 611 passed, 0 failed, 4 ignored |
| Standard run, seed 0 [1000] | runs 3.09 [3.08], K% 22.6 [22.3], BB% 10.9 [10.9], HR/PA 1.95% [1.97%], pitches/game 279, warnings {} [{}]. Same as the ledger row |
| `approach_fit_probe 150 0` | played heart swing %: 0-0 48.6, 1-0 63.2, 2-0 64.4, 3-0 23.2, 0-1 81.9, 1-1 84.0, 2-1 84.6, 3-1 79.9 (MLB 49.5 / 63.9 / 65.4 / 18.8 / 81.4 / 84.2 / 84.2 / 81.9) |
| `approach_fit_probe 150 1000` (not fitted) | 49.1, 62.6, 66.2, 19.4, 80.8, 85.4, 81.8, 80.5 |
| `value_parts_probe 100 1000` | heart, two strikes: 0-2 92.9, 1-2 91.6, 2-2 85.7, 3-2 78.0 (MLB 88.2 / 94.1 / 94.6 / 93.6). Full counts low, as the note says |
| `read_calibration_probe 60 0` and `60 1000` | pooled is honest; split by read it is not (P2-1) |
| `BB_CONTACT_CAL=1 read_calibration_probe 60 0` | in the zone about 3 points too sure; no off-plate rows |
| `called_strike_by_edge_distance.py` on 2025-06-03/04/05/10/11/12 | all −0.5 cm, beside −0.1, below −1.3: same as §37 |
| `bb_ffi` dive test with the old bound | fails at play 208, 0.1047 s, 0.143 m (P3-3) |
| `sim-cli game --seed 176 --pbp` at `d3ee642` | play 13: 1,947 `runner_between_bases`, `play_timeout` (P3-4) |

## Commands

```bash
git worktree add ../rev origin/claude/project-thread-bf3dxc && cd ../rev && bin/cloud-setup.sh
cd sim && export PATH=$HOME/.cargo/bin:$PATH
CARGO_TARGET_DIR=target/std cargo build --release -p bb_cli --no-default-features
for s in 0 1000; do target/std/release/sim-cli games --n 300 --seed $s; done
cargo test --workspace
CARGO_TARGET_DIR=target/review-probes cargo build --release -p bb_game --examples
E=target/review-probes/release/examples
$E/approach_fit_probe 150 0; $E/approach_fit_probe 150 1000; $E/value_parts_probe 100 1000
$E/read_calibration_probe 60 0; $E/read_calibration_probe 60 1000; BB_CONTACT_CAL=1 $E/read_calibration_probe 60 0
python3 -I analysis/statcast/called_strike_by_edge_distance.py <six Savant day CSVs>
# bb_ffi bound: old line put back locally, `cargo test -p bb_ffi --lib timelines_sample_to_plausible_frames`, then restored
# stuck play: worktree at d3ee642, sim-cli game --seed 176 --pbp
```

## What I did not check

- `sim-cli sensitivity` and `archetypes` with the new grade spread (P2-2).
- Whether the fastball-read error is mostly within the fastball group or fastball against breaking ball (P2-1 test 1).
- The full trace of the stuck play.

## Resolution

Author thread "Fix two-strike chases off the plate", 2026-12-04.

- **P2-1 (read honest only pooled):** accepted. Note §37 corrected. Not fixed here: the read was not changed by this branch; it is the next item for the edge-swing work (TASKS.md).
- **P2-2 (high Discipline past honest):** comment in `attributes.rs` and spec §10 note corrected; the cap is written as *Proposed* for the owner. No game change (all batters grade 50).
- **P2-3 (sit covers 1-1):** spec §3.5 now says the shares also cover the weighing gap and must be refitted when its cause is fixed.
- **P3-1:** probe header now says it fits before check swings.
- **P3-2:** side label fixed (`z > (top + bot) / 2`); rerun: all −0.5 (same), beside −0.1, below −0.2, above −2.3 cm. Note corrected.
- **P3-3:** bound kept; the cleaner integer-tick sampler is deferred (TASKS.md, client-only effect).
- **P3-4:** already in TASKS.md (rundown).
- **P3-5:** heart-swing-by-count test still deferred (TASKS.md).

No re-review: the fixes are comments, spec text, a probe header and a diagnostic script.
