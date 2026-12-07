# Dirt pace and ball speed (2026-12-07)

Task: the ground-bounce review (2026-12-02, P2-1) found that on infield dirt the model's first-bounce pace falls with ball speed, but Brosnan, McNitt and Schlossberg 2007 (Table 4) measured it rising. Find the physical cause with a source and fix it. Branch `claude/project-thread-wc0i3x`, from main `8ed422f`.

## 1. Result

- **No second source exists for the dirt speed trend.** The only measurement at two speeds is one field (Penn State's Beaver Field, 3 blocks, 6 shots a cell). Every later study in the same thesis, and the 15-field survey, used 40.2 m/s only.
- **No one-term loss law fits both the speed trend and the angle trend of that field** (§3). A law that matches the speed trend makes shallow bounces lose almost all their speed, which is not physical.
- **The trend does not change the game** (§4). With the measured trend forced onto every dirt bounce, ground-ball hits go .277 → .268 [.275 → .274] and runs 3.83 → 3.95 [3.79 → 3.76]. Both are inside run-to-run noise.
- So the dirt law stays as it is. The ground-ball hit gap (.27 against MLB .245) does not come from the dirt pace. The known cause is the direction of grounders (too few to the pull side; batting work, note 2026-12-06-pitcher-ground-balls §7).

## 2. The source and its physical reading

Brosnan, J.T. 2007, *Effects of varying surface conditions on baseball field playing quality*, PhD thesis, Penn State (owner's upload; chapter 2 is the 2007 J. Testing and Evaluation paper). Pennbounce: an air cannon fires a spinless ball at the surface at 0.44 or 0.61 rad; light screens read the speed before and after.

Table 5, skinned infield, means of the three blocks (actual inbound speed in brackets):

| Angle | "31.0 m/s" | "40.2 m/s" |
|---|---|---|
| 0.44 rad | 0.549 (30.7 m/s) | 0.610 (37.5 m/s) |
| 0.61 rad | 0.471 (31.1 m/s) | 0.518 (38.7 m/s) |

At 0.44 rad all three blocks at the higher speed are above all three at the lower speed. At 0.61 rad block C is equal at both speeds. The standard error of one cell is about 0.023 (Table 5), so each rise is about two standard errors.

Brosnan's explanation (thesis p. 236, chapter 6 discussion): a skinned infield is a layer of loose soil (survey mean about 9 mm, Table 11) on a compacted sub-base. A fast ball goes through the loose layer and reacts with the firm sub-base; a slow ball reacts mostly with the loose layer. The survey supports the parts of this: pace falls as the loose layer gets deeper (r = −0.47, Table 13) and rises with hardness (r = 0.51). But grooming depth from 0 to 19 mm did not change pace at 40.2 m/s (Tables 109–111), and no study gives pace against speed beyond Table 4. Goodall et al. 2005 (UConn) measured ball-to-soil friction only at low speed.

## 3. Loss laws tried against the four Beaver Field cells

The rigid part of the model (e_n, μ, rolling) gives nearly the same pace at both speeds (0.664 and 0.662 at 0.44 rad). So all the speed trend must come from the soil loss. Each law below has one parameter, fitted to the survey's 0.562 at 40.2 m/s and 0.44 rad (`analysis/ground/dirt_pace_laws.py`):

| Loss law on the tangential speed | Pace 40.2 ÷ 31.0 (Beaver 1.104) | Pace 0.61 ÷ 0.44 rad (Beaver 0.849, all surfaces 0.822) | Shallow skim, 20 m/s at 5° |
|---|---|---|---|
| Keeps 1 − p·\|c_n\| (now) | 0.947 | 0.874 | keeps 0.91 |
| Loses a fixed speed | 1.047 | 0.911 | keeps 0.72 |
| Loses speed ∝ 1/\|c_n\| (time in the loose layer) | 1.107 | 0.955 | keeps 0.04 |

Only the 1/|c_n| law gives the speed trend, and it fails the angle check and stops a skimming ball dead. A two-term law (for example, a normal restitution that rises when the ball reaches the firm base) could fit all four cells, but Pennbounce did not measure the rebound angle, so the four cells cannot tell such laws apart; it would be a fit with no source for its form.

## 4. What the trend would do in games

Where dirt bounces happen (`examples/dirt_bounce_probe.rs`, 100 games, fair balls under 10°): 65% of first bounces are on dirt, almost all in the circle round home (median 1.9 m from the plate, 36 m/s, 24° down, 10–90% 26–44 m/s and 10–53°): the measured range. Later bounces on the skin are shallow (median 4–6°, 17–26 m/s), outside any measurement.

Bound: the trial patch (`patches/2026-12-07-dirt-speed-trend-bound.patch`) multiplies the dirt keep by (v/40.2)^0.587 below 40.2 m/s, which gives the measured 1.104 ratio, on every dirt bounce including the shallow ones. Standard run, 300 games, seed 0 [1000], `8ed422f`:

| Measure | Now | With the measured trend |
|---|---|---|
| Runs per team-game | 3.83 [3.79] | 3.95 [3.76] |
| GB hit | .277 [.275] | .268 [.274] |
| LD hit | .649 [.638] | .650 [.647] |
| Reached on BIP | 32.5% [31.9%] | 31.9% [31.8%] |

The two seed sets move in opposite directions; nothing moves past noise.

## 5. Reproduce

The fit table: a rigid spinless bounce (e_n = 0.5/(1 + 0.03|c_n|), μ = 0.55, rolling cap 2/7 of the tangential speed) with each loss law, the same as `ground::bounce` with no tilt. The game bound: apply the patch, build `sim-cli` with `--no-default-features`, run `BB_DIRT_TREND=1 sim-cli games --n 300 --seed 0` and `--seed 1000`.
