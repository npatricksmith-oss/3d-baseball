# Review: outfield arm against Statcast's measure (owner Q88)

Reviewer: Opus, high effort, cloud thread. Independent: I wrote none of this change.
Change: `89b27e4..5737dd9` (branch `claude/project-thread-hyqzjl`).
Brief: the coordinator's note (no `REVIEW-*.md` file).

## Result

Tests pass. The code does what it says. But the main claim is not proved: the fix matches one statistic of the sim's throws to the same statistic of MLB's throws, and the two throw mixes are not alike (P2-1). The throws that decide a race are the full-effort throws. Their mean is now 3.5–4.1 mph **under** Statcast's figure; before the fix it was 0.2–0.9 mph over. The correct value is between the two, and depends on a number nobody has sourced yet: the share of an MLB outfielder's throws that are competitive. Merge is acceptable only as an interim [E] with the bracket written down. Better: use about half the divisor (P2-1, fix).

- Tests on `5737dd9`: `cargo test --workspace`, 603 passed, 0 failed, 4 ignored.
- Standard run seed 0 on `5737dd9`: runs 3.87, K% 22.0, BB% 8.0, HR/PA 2.71%, reached on BIP 32.7%. These agree with the ledger row.
- `of_arm_probe`, 150 games from seed 0, on `89b27e4` and `5737dd9`: hardest 10% 93.3/94.3/96.5 → 88.9/89.9/91.8 mph. These agree with note §9.
- `TOP_DECILE_Z` = φ(1.28155)/0.1 = 1.75498: correct. Its test is independent (bisection on erf).

## Findings

### P2-1. The sim's throw mix is not MLB's, so "top 10% matches" does not mean "race throws match"

**What the change assumes.** agent-models §10 (new paragraph) and the `arm_strength_50_mps` doc comment: every outfield throw is a full-effort throw that scatters 3% about `ArmStrength`, so the top 10% of throws sits z̄ = 1.755 σ above the mean.

**What the sim does.** Not every throw is full effort. A throw with no runner moving goes at `EFFORT_MIN` 0.80 (`live.rs` ~9696), and a throw with a safe margin is eased (`live.rs` ~9624). My probe (a copy of `of_arm_probe` with a histogram; 100 games, seed 0) shows two groups: eased throws at 66–72 mph, and full-effort throws near `ArmStrength`. Full-effort throws (≥ 0.95 × arm) are **57–59%** of all outfield throws, on both commits.

**What MLB's measure selects.** Savant: "many non-competitive lobs are captured", so it takes the top portion of each player's throws ([leaderboard text](https://baseballsavant.mlb.com/leaderboard/arm-strength)). Petriello (MLB.com, 2022): Julio Rodríguez had 430 tracked throws, "nearly 80% of them are under 80 mph"; his 43rd-hardest throw (his top-10% cut) is "clearly one he's putting effort into" ([source](https://www.mlb.com/news/ronald-acuna-jr-owns-2022s-strongest-throwing-arm)). Trout 2015: a lob back in at 44.6 mph after a bases-empty single ([Petriello 2016](https://www.mlb.com/news/statcast-shows-astros-have-best-throwing-arms-c164812320)). So in MLB, competitive throws are at most about 20% of an outfielder's throws, and the top 10% is the upper half (or more) of them. In the sim, the top 10% is the upper sixth of its full-effort throws. The sim's top 10% therefore selects deeper into the scatter tail than MLB's does.

**What follows (measured, 100 games, seed 0; mph, LF / CF / RF; Statcast 87.4 / 89.6 / 90.7):**

| Sim statistic | Matches MLB's top 10% if MLB's competitive share is | Before (`89b27e4`) | After (`5737dd9`) |
|---|---|---|---|
| Mean of top 10% (what the change matched) | 57–59%, the sim's own share | 93.2 / 94.0 / 96.6 | 88.9 / 89.7 / 91.9 |
| Mean of top 30% | 20% | 90.6 / 91.8 / 93.9 | 86.3 / 87.4 / 89.3 |
| Mean of top 40% | 15% | 89.7 / 91.1 / 93.0 | 85.4 / 86.7 / 88.5 |
| Mean of full-effort throws (top 57%) | 10% | 88.3 / 89.9 / 91.6 | 84.0 / 85.5 / 87.2 |

(Rule: if a share c of MLB throws is competitive, MLB's top 10% is the top 0.1/c of them; the like-for-like sim figure is the top 0.1/c × 58% of the sim's throws.)

At c = 20% the fix is 1.1–2.2 mph slow and the old value 2.2–3.2 mph fast. At c = 10% the fix is 3.4–4.1 mph slow and the old value 0.3–0.9 mph fast. At c = 15% the two are about equally wrong in opposite directions. So the change probably over-corrects, and it does not "match Statcast's measure" in the sense that matters for the race to third or home.

The note's account of the residual (+0.3 to +1.5 mph "is the run-up gain") is also incomplete: with 42% eased throws, the top 10% of all throws is the top ~17% of full-effort throws (z̄ ≈ 1.5, not 1.755), which pulls down, and the run-up gain pushes up. The near-match is partly the two cancelling.

**Fix (author's choice):**
1. Preferred: match the race-relevant figure. Take MLB's competitive share as about 15–20% (Rodríguez; state it as [E] with that source) and set the divisor so the sim's top 0.1/c × 58% of throws averages the leaderboard. From the table, at c = 15% that is roughly half the current divisor (about ÷ 1.025, which puts the top-40% mean within 0.3 mph of the leaderboard; so LF/CF/RF ≈ 85.3 / 87.4 / 88.5 mph). Then re-measure.
2. Or keep the current divisor as an interim [E], and write in agent-models §10, note §9 and the ledger row that full-effort throws are now 3.5–4 mph under the leaderboard, that the correct value lies between the old and new values, and why.
3. Either way, the 3% scatter (`ThrowNoise::SPEED_REL`, unsourced) now sets every outfielder's arm directly. Say so where the divisor is defined. A smaller real scatter makes the divisor smaller still.

### P3-1. agent-models §10 still says every set throw is released at full effort

The kept sentence "every set throw is released at it (`THROW_EFFORT` 1.0, §5.5 …)" is not true: about 42% of outfield throws are eased to 0.80–0.95 (P2-1). The new paragraph builds on it. Fix the sentence in the same change (AGENTS.md "Stale text misleads").

### P3-2. The order of arms across infield and outfield is now reversed in places

At grade 50, a shortstop (86.1 mph) now out-throws a left fielder (83.0) and a center fielder (85.1); the leaderboard has LF 87.4 > SS 86.1, and Tango's position-change study has the same player about 3 mph harder from the outfield than at short (Petriello 2022, above). The test now checks the order only within each group, so this cannot fail. It follows from fixing one group only, and TASKS records the infield item. But the infield's selection is different (most infield throws to first are competitive), so the infield fix will not be the same divisor. Say in the TASKS item that the infield share must be measured first, and note the reversal there.

### P3-3. The sim's outfielders throw full effort far more often than MLB's

58% of the sim's outfield throws are full effort; MLB's share is about 20% or less (P2-1 sources). A throw goes at full effort whenever any runner is moving (`live.rs` ~9696), so a routine throw back to the cutoff man while the batter-runner jogs past first is a full-effort throw. A real outfielder lobs that ball in. No outcome changes now (no arm fatigue), but effort sets the throw's direction error (`effort_sigma_mult`). Backlog item; not for this change.

## Checked and found correct

- **Run-up counted twice?** No. `momentum_gain_mps` adds speed only for approach speed beyond the crow hop's `HOP_MPS` (3.0 m/s), so `ArmStrength` already holds the crow hop, as Statcast's throws do. The gain on charged throws is real and should stay.
- **Infielders unchanged.** Correct to leave them for now; the change is limited to the group it measured. See P3-2.
- **Runner and fielder beliefs (`TYPICAL_ARM` 37 m/s).** Leaving them is right. Before, grade-50 outfield arms were 39.1–40.5 m/s, so runners' typical-arm reads (tag-ups, plans) thought throws were 2–3.5 m/s slower than real. Now the arms are 37.1–38.5 m/s and the belief is nearly unbiased. A runner's read of the holder's own arm (`ARM_READ_SIGMA_MPS`) follows `arm_strength_50_mps` and moves with the fix. If P2-1's fix raises the arms by about 1 m/s, the gap stays under 1.5 m/s.
- **live.rs test fixtures.** The two tests now pass explicit speeds (40.546528, 40.5) and say why. Their purpose is kept.
- **Arithmetic.** 39.071 / 1.052649 = 37.117, 40.055 / 1.052649 = 38.051, 40.547 / 1.052649 = 38.519 m/s.

## Resolution

Author, 2026-12-02 (`f6cbd4c`):

- **P2-1, fixed (option 1, derived rather than fitted).** With at most 20% of tracked outfield throws competitive (Rodríguez 2022, the review's source; `OF_COMPETITIVE_SHARE` [E]), the leaderboard's top 10% is the upper half of the competitive throws, √(2/π) σ above their mean: divisor 1 + 0.798 × 0.03 = 1.024 (the review's "about 1.025"). Arms 85.4 / 87.5 / 88.6 mph. The sim's hardest 40% of outfield throws now average 87.8 / 89.2 / 90.8 against 87.4 / 89.6 / 90.7; full-effort mean 86.3 / 87.9 / 89.4. Both estimates (the share and the 3% scatter) are named where the divisor is defined, in agent-models §10 and note §9. Standard run 3.90 [3.87] (first build 3.87 [3.87]); rates in note §9 and the ledger row.
- **P3-1, fixed:** agent-models §10's sentence now says throws with time in hand are eased (about 42%).
- **P3-2, deferred with a test:** the TASKS item says the infield's competitive share must be measured first and notes the reversal; a test now asserts CF and RF out-throw SS at grade 50 (LF 85.4 is still under SS 86.1).
- **P3-3, deferred:** backlog line in TASKS §1.

No re-review: a small, test-covered change to one constant's derivation, measured above.
