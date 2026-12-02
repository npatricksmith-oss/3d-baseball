# Review: pitchers' zone targets and the batter's chase lean (2026-12-02, Opus, high effort)

Brief: `REVIEW-zone-chase.md`. Range `daca86e..7b0795f` on `claude/project-thread-dk1ks2`. Reviewer: a separate cloud thread that wrote none of the change.

## Result

The change is sound in its mechanism (no outcome roll, no world state, draw order kept, all tests pass) and its claimed numbers are correct. **One P1 is in the MLB targets:** the two-strike zone target (36%) is the 0-2 value only, but it is applied to all two-strike counts. MLB's two-strike group is about 42%. This puts too few strikes in two-strike counts and adds walks, which the b 0.9 → 1.4 raise then partly hides. Two P2s: when behind, pitchers throw more strikes than their target (64% vs 58%); and b 1.4, not the perception scale, makes the waste-band and in-zone swing excess. Fix the P1 before the merge; then refit b once.

## Findings

### P1-1. The two-strike zone target uses the 0-2 value for 1-2, 2-2 and 3-2 too

`ZONE_TARGET_BY_COUNT[3] = 0.36` (`pa.rs`). Its own comment says "36% at 0-2". But `count_group` puts every count with two strikes in group 3, and 1-2, 2-2 and 3-2 are most of those pitches.

Statcast 2024, five full days (May 14, Jun 4, Jun 11, Jul 9, Aug 13; 21,346 pitches; zone 1–9 from the Savant search CSV):

| Count | 0-2 | 1-2 | 2-2 | 3-2 | Group (2 strikes) |
|---|---|---|---|---|---|
| Zone% | 30.6 | 37.7 | 46.6 | 59.6 | **42.1** |

The other groups agree with the targets: ahead (0-1) 45.5 (target 46), even 51.7 (53), behind 56.9 (58).

Sim at `7b0795f`, `zone_target_probe 100 5000`: two strikes 34.5%. So two-strike pitches are 7.6 points short of MLB. Before this change they were 47.0% (5 points high); the change moved the error to the other side.

Effect, measured (100 games, seeds 5000–5099, only this value changed to 0.42): two-strike Zone% 34.5 → 39.6, BB% 9.2 → 8.7, K% 19.7 → 19.8, runs 4.05 → 3.82. The b refit (P2-2) was fitted with this error in place, so it is part of why b had to go to 1.4.

**Fix:** set group 3 to about 0.42 (or keep per-count targets for 0-2, 1-2, 2-2, 3-2), correct the comment, and refit b after it. The new test checks only 0-2, so it passes with either value; add a check on the group.

### P2-1. Behind in the count, pitchers throw more strikes than their target

Sim behind group: 63.6% (target 58%, MLB 56.9%). Four-seam behind: aimed in 70.7%, arrived in the zone 86.2% when aimed in, against the belief 0.80. The cause: `zone_arrive_if_in` is one value per pitch class, measured over all counts, but behind in the count the in-zone aims are central (`spread 0.5`), so they miss the zone less often. The belief does not follow the aim's spread.

This lowers walks and partly cancels P1-1. Both together give the right overall Zone% (50.3) with the wrong split.

**Fix:** give the belief by aim spread (central or edge), or by count group. A small change; measure with `zone_target_probe`.

### P2-2. The b raise makes the waste and in-zone swing excess; the note blames perception

Note §8 and the ledger say the waste-band excess (12% vs MLB 5%) is the perception scale's. The runs below disagree (100 games, seeds 5000–5099, `chase_band_probe`):

| Swing % by band | Base `daca86e` (b 0.9, old aims) | b 1.4, old aims | Head (b 1.4, new aims) | MLB, same bands |
|---|---|---|---|---|
| Heart | 71.7 | 77.9 | 77.1 | 72.3 |
| Shadow in | 57.5 | 65.7 | 62.5 | 61.0 |
| Shadow out | 35.9 | 44.6 | 42.9 | 45.4 |
| Chase | 16.0 | 20.7 | 21.7 | 26.1 |
| Waste | 7.6 | 11.1 | 12.1 | 7.7 |

"MLB, same bands" is my own count: the probe's band rule (rule zone plus ball radius, 8.5 cm and 25.5 cm from the edge) applied to the 21,346 Statcast pitches above, with Statcast's `sz_top`/`sz_bot`. The note's MLB values (chase 23, waste 5) are from Savant's attack zones, which have different edges, so they are not like for like with the probe.

What this shows:
- At b 0.9 the waste band was at MLB (7.6 vs 7.7). b 1.4 alone takes it to 11.1. So the waste excess is new, and b makes it.
- b moves every band up by about the same amount. It is a uniform lean, not a chase fix. Heart goes 5 points above MLB, chase stays 4 points below.
- Z-Swing 71.1% (seeds 5000) vs Savant 2024 67.8%. The note gives Z-Swing in §8 but not as a cost in the ledger's "Cause" column.

**Answer to brief Q4:** yes, it is a compensating pair. Zone targets alone: BB 13.0%. b 1.4 alone (old aims, seeds 5000): BB 5.9%, P/PA 2.87. Together: 9.2%. The zone targets are sourced and own Zone%. b has no measure of its own here except O-Swing, and it overshoots heart and waste to reach it.

**Fix:** correct the note and the ledger (the waste excess is b's, and the MLB band targets are on a different band rule). After P1-1, refit b to O-Swing and check Z-Swing against 67.8%. A lower b than 1.4 will probably do, because P1-1 removes some walks.

### P3-1. The timeline test's chord-sag derivation names an acceleration the model does not have

`timeline.rs` test comment: "15 m/s², 3.0 m/s over 0.2 s". `ShuffleParams::default()` ramps to 3.0 m/s over 1.04 s (2.9 m/s²), and the runner brakes at `BRAKE_MPS2` 4.75 m/s². a·Δt²/8 at 0.02 s gives 0.14 mm and 0.24 mm. The 0.13 mm seen on seed 2 play 87 agrees with the ramp. The 1 mm bound is safe (about twice the sum of two segments' sag at the brake), but correct the text so the bound is derived from the model's values.

### P3-2. Small points

- `zone_offset` averages +0.5 points over MLB's pitch mix and +0.55 over the sim's (more four-seams). The overall Zone% is 50.3 vs 49.1–49.5. Small; note it if the offsets are refit.
- `zone_arrive_if_in` is the same for every pitcher. A low-Command pitcher believes he hits the zone as often as an average one, so his zone share falls and he walks more. That is a real-player mistake and acceptable for the bootstrap; record it in agent-models §2.4.
- In-zone aims for breaking pitches drop 5 cm, so the lowest of them sit up to about 1 cm below the zone. `zone_target_probe` then counts them as "aimed out". Diagnostic only.
- `zone_target_probe` "aimed in" uses the target's centre without the ball radius; `in_zone` uses the radius. Diagnostic only.
- Context for P/PA: in the sim 19% of pitches come with two strikes, in MLB 30% (sample above). This is the parked foul gap (Q93), not this change.

## Answers to the brief's questions

1. **D1 and world state.** Yes, a decision. `aim_in_zone_share` uses only constants and the count; `zone_arrive_if_in` and `ZONE_ARRIVE_IF_OUT` are fixed beliefs, read by nothing else. The arrival comes from the release with command noise. `mu.zone` was already used before. The crate-graph test passes.
2. **Targets and sources.** Type offsets agree with Statcast (sample: FF 55.7, SI 56.3, FC 51.6, SL 45.7, CU 42.9, CH 36.3; FanGraphs 2024 SP FF 54.4, SI 56.3, FC 51.1 seen in the search snippet of [Know Your Averages 2024](https://fantasy.fangraphs.com/know-your-averages-2024-sinker-edition/)). Count groups 0 = pitcher ahead, 2 = behind: correct. Ahead, even and behind targets: correct. Two strikes: wrong (P1-1). Zone comparability: the sim's rule zone with the ball's radius, applied to Statcast pitches, gives 49.2% against Statcast's own 49.1% on the same pitches. So the zones are comparable.
3. **Headline claims on new seeds (5000–5099).** Band shares 28.9 / 41.2 / 23.5 / 6.4 (claim about 28.6 / 41.3 / 23.9 / 6.3); chase swing 21.7 (claim 22); BB 9.2 (claim about 9). Confirmed. MLB band shares on the same rule: 27.9 / 39.1 / 21.7 / 11.2, so the sim throws too few waste pitches. Waste swing: new, from b (P2-2).
4. See P2-2.
5. **Timeline.** The knot fix came from main; the branch adds only the bound. Skipping a repeated knot time is right for linear sampling (a zero-length segment gives a division by zero or a jump). The bound is safe; its derivation text is wrong (P3-1).
6. **Determinism.** `choose_pitch` draws the same number of uniforms in each branch as before; only the threshold changed. No new `Purpose`, no `HashMap`, no new transcendental call. No other stream moves.

## Verification

- `cargo test --workspace` at `7b0795f`: 607 passed, 0 failed, 4 ignored.
- Standard run at `7b0795f` (`sim-cli games --n 300`, built `--no-default-features`): seed 0 runs 3.98, K 20.5, BB 9.7, HR/PA 2.83%, PA/team-game 38.3, pitches/game 235. Seed 1000 runs 3.75, K 20.5, BB 9.3, HR/PA 2.79%, PA/team-game 38.0, pitches/game 231. Both equal to the ledger row.
- `run_env_diag 100 5000`: base `daca86e` runs 3.66, K 21.0, BB 8.0, Zone 55.4, O-Swing 24.4, Z-Swing 65.9, P/PA 3.07; head runs 4.05, K 19.7, BB 9.2, Zone 50.3, O-Swing 29.2, Z-Swing 71.1, P/PA 3.03. Same direction and size as the claims.
- Ablations (scratch worktrees, not committed): b 1.4 on `daca86e`; two-strike target 0.42 on `7b0795f`. Figures above.
- MLB 2024 full season, Savant custom batter leaderboard (all 651 batters, weighted by pitches; 182,449 PA): Zone 49.5%, O-Swing 28.5%, Z-Swing 67.8%, BB 8.2%, K 22.6%, P/PA 3.89. The calibration targets (Zone 48, O-Swing 29) are close to these.
- MLB by count, band and type: five days of 2024 Statcast pitch data (Savant search CSV, regular season). Sample error about ±1 point per count cell, ±0.7 on the chase band.

## Resolution

Fixed at `bec9301` (author thread), re-measured and merged.

- **P1-1 fixed.** Two-strike targets per count from the reviewer's sample (0-2 30.6, 1-2 37.7, 2-2 46.6, 3-2 59.6%), ahead/even/behind 45.5/51.7/56.9% (`zone_target`). `zone_targets.rs` now also checks the two-strike group (0.37–0.48; MLB 42.1%). Probe: two strikes 34.5 → 40.5%.
- **P2-1 fixed.** `zone_arrive_if_in(ty, central)`: +0.08 when aiming toward the middle (behind). Behind 63.6 → 58.6%.
- **P2-2 fixed in the text; b refit and kept at 1.4.** Note §8 and the ledger now say the waste-band and in-zone excess is b's, and give the MLB band values on the probe's rule. Refit after P1-1 (note §8.1): b 0.9 / 1.1 / 1.25 / 1.4 give O-Swing 22.8 / 25.0 / 26.9 / 28.9 and Z-Swing 64.6 / 67.2 / 69.4 / 70.9; b is a uniform lean and cannot fit both. Kept at 1.4, fitted to O-Swing as the review asks (walks 8.5%); the Z-Swing and waste costs are stated in the ledger, the note and the constant's comment, for the perception refit (Q87 step 4).
- **P3-1 fixed.** The test comment now derives the bound from the ramp (2.9 m/s²) and `BRAKE_MPS2` (4.75 m/s²).
- **P3-2.** The common belief for every pitcher is recorded in agent-models §2.4. The other points are diagnostic only; not changed. No re-review: the fixes are small and test-covered (CLAUDE.md "Pace").
