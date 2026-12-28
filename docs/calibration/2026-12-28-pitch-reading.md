# Does reading sideways movement and height together help matchups?

**Keep [#1026](https://github.com/npatricksmith-oss/3d-baseball/pull/1026) in draft.** Same-hand strikeouts came down from 3.86 to 2.26 percentage points above the opposite-hand rate. That puts them within one point of the major-league gap of 1.7. But in every league, hitters lost some of the advantage of facing the opposite hand. It fell from +.0132 to +.0008 wOBA overall and reversed in the third league. The goal in [#831](https://github.com/npatricksmith-oss/3d-baseball/issues/831) is +.015 to +.045. Walks also miss the goal. The manager work in #819 should wait.

Fewer extra strikeouts against the same hand account for .0046 of the .0124 decline. The home-run advantage also shrank, especially in the third league. And the mix of batted balls got worse. Opposite-hand hitters popped up 2.16 points more often, up from 1.58. In the majors they pop up about half a point **less** often ([#906](https://github.com/npatricksmith-oss/3d-baseball/issues/906)). A better prediction of fastball movement alone cannot resolve these differences.

## Reproducing the comparison

Main was `68a969f005d4f06b9d8b928757fee2ec14406599`. The candidate was `fbb8af404e3b9459f53224e3dbb9dd631c72996f`. Later test and reporting changes at `42ddba62` left game code unchanged. Between the measured main and `f71b79dd` the only changes inside `sim/` were in the Three.js replay exporter. The final checks include that exporter.

Use the same collector on both builds. I linked the collector from #866 against the original main libraries and used the identical file on the candidate. To reproduce in disposable worktrees, copy only the candidate’s `bb_league/examples/platoon_gap.rs` and `bb_game/examples/platoon_choice.rs` under `sim/crates/` into the baseline for measurement. Run from each worktree’s `sim/` directory. These commands generate new games and leagues.

```sh
for seed in 1 2 3
do
    cargo run --release --locked -p bb_league --example platoon_gap -- 45 "$seed" 30 > "gap$seed.csv"
done
for seed in 0 1000
do
    cargo run --release --locked -p bb_cli -- games --n 300 --seed "$seed"
done
cargo run --release --locked -p bb_game --example platoon_choice -- 60
```

For each build, run `python3 -I /path/to/candidate/analysis/retrosheet/platoon_gap.py big gap1.csv gap2.csv gap3.csv` and repeat with `farm`. See the [metrics ledger](../metrics-ledger.md#3-the-rows) for both 300-game sets. For the contact experiments, run `cargo run --release --locked -p bb_game --example platoon -- 4000 111` on the draft, then repeat with each of `axis`, `late`, `break`, `release` and `both` as a third argument.

## Three paired leagues

The first 45 calendar days of each new 30-club, 162-game league used the same seeds on both builds. Switch hitters are excluded. The [original measurement](2026-12-25-lefty-righty-gap.md) supplies the 2022–24 MLB comparison (489,043 PA). Compare each hitter with himself, weight by the product of his two denominators divided by their sum, then give left- and right-handed hitters equal weight. Each league counts once. The gap is **opposite minus same**. K, BB and HR gaps are percentage points. The ± figures are one standard error across three leagues, or across three paired changes. Three observations give a rough estimate of variation.

| Metric | Main same / opposite | Candidate same / opposite | Main gap | Candidate gap | Paired change | MLB gap |
| --- | --- | --- | --- | --- | --- | --- |
| K% | 26.47 / 22.61 | 25.36 / 23.10 | -3.86 ± 0.12 | -2.26 ± 0.20 | +1.60 ± 0.08 | −1.7 |
| BB% | 7.50 / 7.28 | 7.36 / 7.37 | -0.23 ± 0.06 | +0.01 ± 0.34 | +0.24 ± 0.28 | +1.6 |
| HR% | 2.58 / 2.91 | 2.85 / 2.88 | +0.33 ± 0.03 | +0.03 ± 0.14 | -0.30 ± 0.16 | +0.76 |
| BABIP | 0.2846 / 0.2794 | 0.2851 / 0.2767 | -0.0053 ± 0.0020 | -0.0083 ± 0.0038 | -0.0031 ± 0.0018 | +.007 |
| wOBA | 0.2837 / 0.2970 | 0.2918 / 0.2926 | +0.0132 ± 0.0011 | +0.0008 ± 0.0032 | -0.0124 ± 0.0022 | +.029 |

| Seed | PA main → candidate | K | BB | HR | BABIP | wOBA |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | 39,153 → 39,290 | -4.01 → -2.48 | -0.34 → -0.68 | +0.27 → +0.21 | -0.0013 → -0.0008 | +0.0152 → +0.0050 |
| 2 | 39,548 → 40,146 | -3.62 → -1.86 | -0.14 → +0.36 | +0.36 → +0.13 | -0.0070 → -0.0112 | +0.0133 → +0.0030 |
| 3 | 40,011 → 39,682 | -3.96 → -2.45 | -0.19 → +0.35 | +0.35 → -0.25 | -0.0075 → -0.0130 | +0.0112 → -0.0055 |

Raw totals below pool all eligible major-league PA. Batter and pitcher quality can differ between these groups. Use the matched results above to judge the split.

| Build | Pitcher | PA | K% | BB% | HR% | BABIP | wOBA |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Main | Same | 66,041 | 26.38 | 7.43 | 2.55 | 0.2844 | 0.2824 |
| Main | Opposite | 52,671 | 22.50 | 7.27 | 2.93 | 0.2803 | 0.2984 |
| Main | All | 118,712 | 24.66 | 7.36 | 2.72 | 0.2825 | 0.2895 |
| Candidate | Same | 66,148 | 25.46 | 7.41 | 2.85 | 0.2856 | 0.2915 |
| Candidate | Opposite | 52,970 | 23.05 | 7.32 | 2.88 | 0.2772 | 0.2930 |
| Candidate | All | 119,118 | 24.39 | 7.37 | 2.86 | 0.2818 | 0.2922 |

Farm clubs (45,728 → 45,795 PA) share these league seeds. Their matched gaps were K -3.81 → -2.54, BB -0.21 → -0.69, HR +0.18 → -0.10, BABIP -0.0059 → -0.0128, wOBA +0.0109 → -0.0042.

## Accounting for the change in wOBA

Treat each additional strikeout, unintentional walk, hit batter or homer as replacing a ball in play. For each hitter, use the midpoint value of a ball in play across the two matchups. Use the midpoint frequency of balls in play for the remaining change in their value, including extra bases. If one side has no such balls use the observed value on both sides. The five terms sum to the wOBA gap before rounding. This is an accounting identity and does not isolate causes.

| Contribution | Main | Candidate | Paired change |
| --- | --- | --- | --- |
| Strikeouts | +0.0109 ± 0.0002 | +0.0063 ± 0.0004 | -0.0046 ± 0.0002 |
| Unintentional walks | -0.0009 ± 0.0003 | +0.0000 ± 0.0015 | +0.0009 ± 0.0014 |
| Hit batters | +0.0003 ± 0.0003 | +0.0001 ± 0.0003 | -0.0002 ± 0.0001 |
| Home runs | +0.0058 ± 0.0006 | +0.0004 ± 0.0026 | -0.0054 ± 0.0029 |
| Value per ball in play | -0.0028 ± 0.0013 | -0.0060 ± 0.0016 | -0.0032 ± 0.0004 |
| Total | +0.0132 ± 0.0011 | +0.0008 ± 0.0032 | -0.0124 ± 0.0022 |

## Batted balls

Shares include home runs. Hit rates exclude them. The game logs classify balls by launch angle, with boundaries at 10°, 25° and 50°. All six runs check counts against the league books. Caught fouls and sacrifice bunts can appear among classified balls, so the hit rate on classified balls differs slightly from official BABIP.

| Metric | Main same / opposite | Candidate same / opposite | Main gap | Candidate gap |
| --- | --- | --- | --- | --- |
| GB% | 55.21 / 50.65 | 55.19 / 51.00 | -4.56 ± 0.56 | -4.19 ± 0.18 |
| LD% | 18.33 / 18.63 | 18.21 / 18.11 | +0.30 ± 0.33 | -0.10 ± 0.15 |
| FB% | 19.57 / 22.24 | 19.91 / 22.03 | +2.67 ± 0.35 | +2.13 ± 0.26 |
| PU% | 6.90 / 8.48 | 6.69 / 8.86 | +1.58 ± 0.18 | +2.16 ± 0.32 |
| GB hit | 0.2497 / 0.2643 | 0.2504 / 0.2617 | +0.0146 ± 0.0036 | +0.0112 ± 0.0064 |
| LD hit | 0.6538 / 0.6393 | 0.6605 / 0.6467 | -0.0145 ± 0.0110 | -0.0138 ± 0.0019 |
| FB hit | 0.1182 / 0.1040 | 0.1122 / 0.1043 | -0.0141 ± 0.0040 | -0.0078 ± 0.0025 |
| PU hit | 0.0031 / 0.0011 | 0.0033 / 0.0029 | -0.0020 ± 0.0008 | -0.0004 ± 0.0023 |
| all hit | 0.2836 / 0.2786 | 0.2844 / 0.2760 | -0.0050 ± 0.0019 | -0.0084 ± 0.0037 |

On classified balls staying in the park, the part of the hit-rate gap due to the mix was -0.0073 ± 0.0002 → -0.0104 ± 0.0006. Hit rates within each kind contributed +0.0023 ± 0.0021 → +0.0021 ± 0.0035. The split uses the same midpoint approach within each hitter. If a kind is missing on one side, its change goes to the mix.

## What changed in the batter’s read

The game already projects a pitch with each source of uncertainty moved one standard deviation in each direction. The change from [#866](https://github.com/npatricksmith-oss/3d-baseball/pull/866) keeps the product of the sideways and vertical shifts from each of those flights. A four-seamer that runs more toward the throwing arm generally has less lift. The filter now uses that evidence.

The batter’s mistaken picture affects how he thinks the pitch gets to the plate. It cancels from his initial estimate of where it crosses, since the pitcher aims with the actual pitch. Real variation between pitches stays in the estimate. There’s no extra random draw or handedness adjustment.

On correctly identified four-seamers in 16 games, measured toward the throwing arm, the actual and predicted error correlations were −.348 and +.001 on main (2,242 pitches), then −.305 and −.245 (2,085). Centering the errors matters because the modeled bias about late movement shifts their means. The original uncentered comparison passed on unchanged main. The centered test fails on main and passes here. A second test checks that the cross term changes sign for the other pitching arm, stays within the variance bounds and cancels correctly at the target.

## Why the gap needs more work

**Walks (#864).** In `choose_pitch_told` the pitch type comes from usage by count. The zone and chase targets use type, count, the strike zone and instructions. There is no plan for each side of the plate. In the first controlled comparison below the initial pitch type and target agreed exactly for both batting sides with the same pitcher and seed. Different swing decisions can then lead to different counts. This rules out a deliberate change of pitch mix by batting side in this experiment. It cannot tell us how much a real pitcher-specific plan would improve walks.

**Pop-ups (#906).** Using `simulate_pa` with average players, all four pitcher/batter pairings and 2,000 plate appearances per pairing (seed 11), the candidate produced 5.20% pop-ups against the same hand and 6.59% against the other. On curveballs alone it was 3.92% versus 10.30%. With the batter’s bias about the bend still to come turned off in the lab it was 5.89% versus 10.27% on curves.

I repeated this with 4,000 PA per pairing (seed 111). Every row below uses 16,000 PA. The percentages divide by balls put in play in the plate-appearance lab, which doesn’t play out the fielding. They are separate from the league rates.

| Lab setting | All pitches, same → other | Curveballs, same → other |
| --- | --- | --- |
| Candidate | 4.76% → 6.00% | 3.91% → 7.15% |
| No initial spin-axis error | 4.05% → 5.50% | 3.11% → 7.77% |
| No bias about the remaining bend | 4.56% → 6.36% | 4.07% → 7.44% |
| Turn movement vertical | 4.39% → 6.39% | 4.15% → 8.08% |
| Release over the middle | 5.35% → 5.64% | 3.91% → 6.69% |
| Both geometry changes | 5.25% → 5.48% | 4.77% → 6.86% |

On the repeat, curves accounted for 41 pop-ups in 1,049 same-hand balls and 75 in 1,049 opposite-hand balls. Sliders were 43/1,185 and 63/1,212. The four-seam gap was smaller at 160/2,800 and 184/3,005. These are exploratory comparisons of the pitches that ended in play. Centering the release also raises it about 20 cm, and turning movement vertical alters drop. This points to release geometry and contact on breaking pitches for further study. It does not establish a single cause or justify changing release points, adding a handedness bonus or reducing spin error arbitrarily.

## Late pinch hitters

For each of 60 games per build with average players, start at the first eligible plate appearance from the seventh inning onward when tied or one run down. After the computer’s calls, keep a same-hand position player or send an available opposite-hand bench hitter of equal ability through `order_hitter`. Exclude catchers and pitchers. Clone the game at the decision, hold both managers fixed, play through the plate appearance and count its immediate runs.

| Build | Decisions | Keep / change hits | Keep / change walks | Keep / change K | Keep / change runs |
| --- | --- | --- | --- | --- | --- |
| Main | 19 | 1 / 2 | 3 / 0 | 5 / 8 | 0 / 1 |
| Candidate | 29 | 6 / 8 | 5 / 3 | 3 / 6 | 2 / 2 |

In the candidate’s eighth innings, down one with two outs and a runner on third, a pinch single tied the score where the original hitter walked. Tied with one out and runners on first and second, a pinch out replaced a run-scoring double. In a tied seventh with two outs and a runner on second, a single replaced a walk and neither scored a run. The builds produced different opportunities. The comparison is paired within each decision only. This small sample cannot measure win probability or justify a change to the computer manager.

## Separate test prerequisites

**Scoring.** The two readers agree on 24 outs and 7 strikeouts. On the candidate a swinging third strike got through the catcher. The log records a strikeout and advances the batter to first on a passed ball. That makes 6 outs on strikeouts plus 18 fielding plays. On the same input, main has 5 strikeouts, all outs, with 18 fielding plays and 24 total outs. The upper bound at `bb_stats/tests/game_book.rs:146` subtracts every strikeout. A separate change should count outs actually recorded on strikeouts, retain the bound on fielding plays and exercise a batter reaching on strike three. No scoring or test changes were made for this.

**Viewer.** The runs at `fbb8af40` and `42ddba62` showed the same 32 failures. The corresponding 25 test files all passed on clean `68a969f0` (210 tests). The new game sequences exposed both missing sample plays and measurable drawing problems. The [four logs](https://github.com/npatricksmith-oss/3d-baseball/actions/runs/52208112052) give the individual assertions.

| Area | Failures | What the new plays exposed |
| --- | ---: | --- |
| Sample coverage | 4 | Two broadcast tests lacked an empty-base throw or a second-base cut. The motion reel lacked a returning runner. Review setup found no relay. |
| Camera and tags | 3 | A camera lost an errant throw. The steal and safe-pickoff tag checks failed different hand-to-ball distance checks. |
| Feet and body | 8 | A hitter’s back shoe slid. A pitcher’s foot jumped 14 cm. A neck moved 5.0 m/s. A trunk shortened to 0.77. Four runner sweeps found vertical steps, a missing hand on second or a foot jump. |
| Fielding and throwing | 11 | Three defense checks caught elbow movement, a planted foot moving or ankles too close. A relay hand stayed up. A flip missed palm orientation. A dive recovery started high. A throw lacked torso rotation. Two crow hops came around the target. Three wave-off gestures missed hand, elbow or speed limits. |
| Running and contact | 6 | A runner stopped abruptly, the receiver overlapped a rising runner by 9 cm, a slide ended with the hand 35 cm from the bag, a steal stayed high, a crossover was missing, and the pre-contact lead differed by 9 cm. |

The sample-dependent tests should find the required events in more games. The measured limits need separate playback review. No viewer code, thresholds or special-case seeds are included here.
