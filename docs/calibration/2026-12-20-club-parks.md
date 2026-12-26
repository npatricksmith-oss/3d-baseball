# Club park validation and Denver doubles

> **2026-12-26:** the 0.85 to 1.20 limit is removed, and Denver has [normal walls](2026-12-26-denver-walls.md) again. The Denver numbers below are for the tall walls.

[Home clubs and dimensions](../park-visuals.md#30-parks) · [League test](../league-spec.md#21-teams-and-parks) · [Historical measurements](2026-12-17-park-factors.md)

**The full 31,000-game comparison is complete. Nathan accepted Denver’s result on December 20 in [PR #84](https://github.com/npatricksmith-oss/3d-baseball/pull/84).** Denver averaged 6.202 doubles per game versus 2.710 at Cedar Hollow. Its run factor of 1.229 is the only point estimate outside the 0.85–1.20 band. The approximate 95% interval of 1.176–1.281 includes the upper limit. No wall dimensions, player decisions or altitude settings were changed to bring that number down.

For the original #200 check, 29 of 30 club estimates fall inside 0.85–1.15.
Denver alone falls outside. These figures describe the build used for this
study. Changing the displayed skyline and park does not change those games.

## Matched results for all 30 clubs

We played seeds 0–999 once per field, including the reference. All 31,000 park and seed pairs were unique and complete, with 31,000 distinct digests and no rules warnings. [How the runs were combined](#sample-integrity) explains the versions and independent checks.

The matched comparison uses average players with the same seeded bat speeds at every site. Each field gets its local elevation in still, dry 70 °F air at 50% humidity. Counts combine both teams and include extra innings. Official box scores supply hits, doubles, triples and home runs. Non-HR hits include doubles and triples. Foul outs count caught foul balls. A league season with its actual schedule, players and weather can give different results.

Each ± is one standard error (SE), paired by seed. A factor is the park mean divided by the Cedar Hollow mean for the same statistic. For counts X at the park, Y at Cedar Hollow and factor F, the SE is the sample standard deviation of X − F × Y divided by √n and by the mean of Y. Differences use the standard deviation of within-seed differences divided by √n. Roughly 1.96 SE on either side gives a pointwise 95% interval. These intervals share one reference and do not give simultaneous 95% coverage over all parks. Earlier dimension trials used some of these seeds.

| ID | Park | R/G | HR/G | Non-HR H/G | 2B/G | 3B/G | Foul outs/G | Run factor ± SE | HR factor ± SE | Δ 2B/G ± SE |
|---:|:---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 255 | Cedar Hollow | 6.856 | 1.811 | 12.185 | 2.710 | 0.057 | 1.934 | 1.000 ± 0.000 | 1.000 ± 0.000 | +0.000 ± 0.000 |
| 0 | Charles Bend Park | 7.259 | 2.044 | 12.525 | 2.662 | 0.042 | 1.511 | 1.059 ± 0.017 | 1.129 ± 0.025 | -0.048 ± 0.056 |
| 1 | Harlem Yard Park | 7.072 | 1.930 | 12.364 | 2.548 | 0.052 | 1.615 | 1.032 ± 0.015 | 1.066 ± 0.021 | -0.162 ± 0.050 |
| 2 | Lakeshore Yard | 7.005 | 1.783 | 12.787 | 2.899 | 0.060 | 1.903 | 1.022 ± 0.018 | 0.985 ± 0.025 | +0.189 ± 0.061 |
| 3 | Patapsco Yard | 7.306 | 2.123 | 12.379 | 2.532 | 0.042 | 1.825 | 1.066 ± 0.016 | 1.172 ± 0.024 | -0.178 ± 0.049 |
| 4 | Garrison Channel Park | 7.109 | 1.941 | 12.246 | 2.647 | 0.051 | 1.979 | 1.037 ± 0.009 | 1.072 ± 0.013 | -0.063 ± 0.028 |
| 5 | Stockyards Field | 7.016 | 1.822 | 12.599 | 2.900 | 0.071 | 2.048 | 1.023 ± 0.022 | 1.006 ± 0.028 | +0.190 ± 0.072 |
| 6 | Cuyahoga Yards | 7.746 | 2.349 | 12.579 | 2.584 | 0.055 | 1.650 | 1.130 ± 0.023 | 1.297 ± 0.035 | -0.126 ± 0.070 |
| 7 | Ironworks Field | 6.580 | 1.357 | 12.796 | 3.069 | 0.100 | 2.064 | 0.960 ± 0.020 | 0.749 ± 0.023 | +0.359 ± 0.074 |
| 8 | Fountain Bluff Park | 6.340 | 1.030 | 13.138 | 3.673 | 0.116 | 2.099 | 0.925 ± 0.020 | 0.569 ± 0.021 | +0.963 ± 0.081 |
| 9 | Northgate Field | 7.523 | 2.173 | 12.491 | 2.887 | 0.040 | 1.794 | 1.097 ± 0.022 | 1.200 ± 0.033 | +0.177 ± 0.077 |
| 10 | Sunbird Field | 6.499 | 1.410 | 12.557 | 3.107 | 0.063 | 2.075 | 0.948 ± 0.018 | 0.779 ± 0.022 | +0.397 ± 0.062 |
| 11 | Gusher Park | 6.456 | 1.433 | 12.527 | 2.868 | 0.070 | 1.697 | 0.942 ± 0.015 | 0.791 ± 0.018 | +0.158 ± 0.054 |
| 12 | Trinity Range Field | 6.892 | 1.701 | 12.649 | 3.050 | 0.080 | 2.025 | 1.005 ± 0.020 | 0.939 ± 0.027 | +0.340 ± 0.067 |
| 13 | Foghorn Field | 6.510 | 1.498 | 12.376 | 2.921 | 0.069 | 1.929 | 0.950 ± 0.013 | 0.827 ± 0.018 | +0.211 ± 0.047 |
| 14 | Estuary Field | 6.005 | 1.129 | 12.388 | 3.142 | 0.092 | 2.553 | 0.876 ± 0.013 | 0.623 ± 0.017 | +0.432 ± 0.055 |
| 15 | Liberty Row Park | 7.677 | 2.402 | 12.295 | 2.414 | 0.041 | 1.611 | 1.120 ± 0.018 | 1.326 ± 0.028 | -0.296 ± 0.053 |
| 16 | Bridgeview Park | 7.284 | 2.151 | 12.277 | 2.452 | 0.049 | 1.628 | 1.062 ± 0.017 | 1.188 ± 0.026 | -0.258 ± 0.052 |
| 17 | Peachtree Yards | 7.418 | 1.952 | 13.022 | 3.072 | 0.063 | 1.782 | 1.082 ± 0.023 | 1.078 ± 0.031 | +0.362 ± 0.076 |
| 18 | Marshals Landing Park | 7.368 | 2.110 | 12.303 | 2.703 | 0.048 | 2.259 | 1.075 ± 0.016 | 1.165 ± 0.024 | -0.007 ± 0.049 |
| 19 | Biscayne Palms Park | 6.880 | 1.804 | 12.347 | 2.739 | 0.065 | 1.949 | 1.004 ± 0.011 | 0.996 ± 0.015 | +0.029 ± 0.035 |
| 20 | Gale Harbor Park | 6.809 | 1.649 | 12.648 | 3.061 | 0.074 | 1.944 | 0.993 ± 0.021 | 0.911 ± 0.027 | +0.351 ± 0.071 |
| 21 | Riverbend Ballpark | 7.497 | 1.967 | 12.762 | 2.826 | 0.050 | 1.782 | 1.093 ± 0.022 | 1.086 ± 0.030 | +0.116 ± 0.070 |
| 22 | Three Rivers Yard | 7.507 | 2.069 | 12.653 | 2.778 | 0.050 | 1.874 | 1.095 ± 0.023 | 1.142 ± 0.032 | +0.068 ± 0.074 |
| 23 | Gateway Brickyard Park | 7.553 | 2.296 | 12.393 | 2.701 | 0.050 | 2.166 | 1.102 ± 0.022 | 1.268 ± 0.035 | -0.009 ± 0.069 |
| 24 | Kinnickinnic Yard Park | 7.085 | 1.787 | 12.606 | 3.026 | 0.075 | 1.955 | 1.033 ± 0.021 | 0.987 ± 0.027 | +0.316 ± 0.072 |
| 25 | Bunker Rim Park | 6.296 | 1.218 | 12.758 | 3.263 | 0.067 | 2.345 | 0.918 ± 0.018 | 0.673 ± 0.021 | +0.553 ± 0.069 |
| 26 | Saguaro Yard | 6.501 | 1.134 | 13.199 | 3.606 | 0.151 | 2.046 | 0.948 ± 0.021 | 0.626 ± 0.022 | +0.896 ± 0.078 |
| 27 | Platte Terrace Field | 8.424 | 1.086 | 15.625 | 6.202 | 0.252 | 2.531 | 1.229 ± 0.027 | 0.600 ± 0.022 | +3.492 ± 0.099 |
| 28 | Embarcadero Yard | 6.411 | 1.332 | 12.480 | 3.127 | 0.076 | 2.361 | 0.935 ± 0.016 | 0.736 ± 0.020 | +0.417 ± 0.061 |
| 29 | China Basin Yard | 5.985 | 1.005 | 12.641 | 3.180 | 0.088 | 2.072 | 0.873 ± 0.014 | 0.555 ± 0.016 | +0.470 ± 0.053 |

An equal mix of the 30 clubs gave 7.000 runs per game versus 6.856 at Cedar Hollow, a factor of 1.021 ± 0.012. We averaged the 30 results within each seed before comparing with the reference. The same set averaged 1.723 home runs and 3.021 doubles per club-park game.

- The other 29 run factors ranged from 0.873 (San Francisco) to 1.130 (Cleveland). Cleveland had 1.761 ± 0.145 more runs per game than San Francisco, a clear separation in this sample even without Denver. Close rankings are uncertain.
- The pointwise run-factor intervals for 27 clubs fit entirely inside the band. Oakland (0.8498–0.9020) and San Francisco (0.8458–0.9002) touch or cross the lower limit. Denver overlaps the upper limit. This sample cannot certify the band for all clubs.
- Denver’s 3.492 ± 0.099 extra doubles per game give an approximate 95% interval of 3.299–3.685. Oakland recorded 1.042 ± 0.055 more foul outs per game than Boston. Their foul ground differs, along with the rest of the field.

## Sample integrity

The large run uses the corrected turf physics from `1c16f004` throughout. The first 32 seeds ran on that revision. The remaining seeds and all six Denver controls used `b29d86fb`, which added the old-save replay path with the earlier rule disabled for new games. The entire regular-game overlap of 1,015 rows and the 71 independent repeat rows matched. The first 276 control summaries and their associated play records also matched the resumed control run. The earlier **pre-fix** pilot was excluded.

The first machine contributed 26,350 rows, seeds 0–849. Three Cloud machines each used an exact detached `b29d86fb` checkout with Rust 1.99.1, the locked release profile and default features. Their data commits were read as files only. Executable hashes varied across build paths. Each machine separately matched both seed 800 digests (Denver and Cedar Hollow) to the coordinator. Each supplied 1,550 unique games with the same column names and correct park IDs, elevations and seed range. All CSV checksums matched the manifests.

| Seeds | Data source | CSV SHA-256 |
|:---|:---|:---|
| 0–849 | Coordinator, sorted | `040402062a4516204abc5567a98501cb529478a52df2cd6bc22ac80dc3081a4d` |
| 850–899 | `3d5a9313` | `51e6d113d07cda96f6eaa538209936b8db4c763bdec3b2bbf988e1583d9df302` |
| 900–949 | `85700137` | `1ad06d7ad8b9c4ee9dcae307ee41737fbd209ef508230ed8d9368a848b98865a` |
| 950–999 | `9dfc7e8c` | `cfbf409e4e094ff59b4efb6d18602524fb4606ea589de2f197faa59d62ee3bad` |

We stopped the first machine’s park worker at the first complete flush covering its assigned seeds. All 13 extra complete rows matched the second machine exactly and were set aside. The 56-byte unfinished row matched a single row prefix and was excluded. The combined CSV has one header, LF endings and numeric seed then park ordering. Its SHA-256 is `32f0743287db23ac5845e382f81124fd688223a212dfb36d928edd29871df98d`. The raw data, manifests and controls stay outside the PR.

The later slide and coaching work in #91 can alter outcomes. Its integration checks are separate from these results. The estimated park factors apply to the named study build and should be revisited after material gameplay changes.

## Why Denver produces doubles

In 200 games per condition, Denver produced 1,266 doubles and Cedar Hollow 557. The difference was **3.545 ± 0.220 doubles per game**. The order of the changes matters. Raising Cedar Hollow to 5,280 ft added 0.695 ± 0.192. Raising the full Denver layout to 5,280 ft added 2.560 ± 0.217. The difference between those effects was 1.865 ± 0.254. Thin air and a tall, deep fence reinforce one another.

We recorded six conditions for every seed from 0 through 199. These 1,200 complete games had no rules warnings. The two real parks repeat 400 games of the full comparison with recording enabled. Only the other four conditions are additional games. Each condition kept the same player setup, fielding code, surface and calm weather. Distances run from left to centre to right. All dimensions are in feet.

| Case | Elevation | Outfield | Height | Backstop / side / start of taper | R/G | HR/G | 2B/G | Foul outs/G |
|:---|---:|:---|---:|:---|---:|---:|---:|---:|
| Cedar | 15 | 330/400/330 | 8 | 60/50/100 | 6.955 | 1.860 | 2.785 | 2.000 |
| High | 5,280 | 330/400/330 | 8 | 60/50/100 | 11.795 | 4.585 | 3.480 | 1.700 |
| Deep | 5,280 | 341/425/341 | 8 | 60/50/100 | 9.670 | 2.730 | 4.710 | 1.670 |
| Tall | 5,280 | 341/425/341 | 29.5 | 60/50/100 | 8.655 | 1.080 | 6.295 | 1.685 |
| Denver | 5,280 | 341/425/341 | 29.5 | 80/65/270 | 8.475 | 1.050 | 6.330 | 2.515 |
| Low | 15 | 341/425/341 | 29.5 | 80/65/270 | 4.815 | 0.120 | 3.770 | 3.205 |

At altitude the full layout added **2.850 ± 0.203** doubles per game over High while home runs fell by 3.535. Moving the fence back added 1.230 ± 0.173 doubles. Raising it added 1.585 ± 0.130. Changing the foul ground added 0.035 ± 0.145, too small to distinguish from noise. At 15 ft, changing the entire layout added 0.985 ± 0.150.

### What the ball and fielders did

The diagnostic follows every scorer-awarded double and reconciles counts to both official box scores each game. It classifies actual fair outfield fence touches up to the first secure glove, including any deflections. “Air” means the fence came before any ground touch. “Other” means no qualifying fence touch. Separately, the last four columns follow **all** balls whose free first flight projected a carom with the centre of the ball in fair territory. The final column is a subset of those projections. These counts are for 200 games per row.

| Case | Air 2B | Bounced then fence 2B | Other 2B | Projected caroms | Caught | Reached fence | Scored 2B |
|:---|---:|---:|---:|---:|---:|---:|---:|
| Cedar | 33 | 414 | 110 | 129 | 88 | 41 | 31 |
| High | 58 | 549 | 89 | 186 | 101 | 85 | 58 |
| Deep | 92 | 731 | 119 | 144 | 40 | 104 | 92 |
| Tall | 388 | 743 | 128 | 451 | 40 | 411 | 388 |
| Denver | 384 | 686 | 196 | 463 | 52 | 411 | 384 |
| Low | 124 | 365 | 265 | 185 | 46 | 139 | 124 |

- Fence plays account for 623 of the 709 extra doubles versus Cedar (88%). There were 351 additional air doubles, 272 additional bounced doubles off the fence and 86 additional doubles elsewhere. At altitude the largest increase from moving the fence back was in bounced doubles (+182). Raising the wall then mostly added air doubles (+296).
- Fielders caught 52 of the 463 projected Denver caroms. Of the 411 that reached the wall, 384 became doubles. All 384 had a recorded pickup, first release and batter arrival at second. Nine involved a deflection. Median pickup was 386 ft from home, 0.428 s after wall impact. Median first release was 6.425 s after contact and median arrival at second was 8.667 s. The 686 bounced fence doubles had a median pickup depth of 397 ft. A long return throw remains even after a quick pickup. No scoring mismatch or missing pickup explained the surplus.
- Two Cedar air doubles fall outside the projection count. On seed 4, pitch 53, a glove changed a would-be bounce into a carom. On seed 62, pitch 246, the ball centre was just outside the line at the first wall touch, then inside it at the second. The projection uses only the first touch. These categories describe paths, separate from the umpire’s fair/foul ruling.
- For a flight-only comparison we launched each of the same 1,266 Denver doubles again with the exact contact position, velocity and spin, stopping at the ground or boundary before defense. At 5,280 ft, 458 cleared Cedar’s 8 ft fence, 298 cleared an 8 ft fence at Denver’s depth and zero cleared the actual 29.5 ft wall. All 298 blocked by height were actual air doubles. At 15 ft, 224 cleared Cedar and zero cleared Denver. A projected clearance can still be caught. These counts describe the selected Denver contacts and cannot be added to the home-run column.

Games can diverge after the first changed play even with identical seeds. The paired games estimate the total effect in play. Fixed launches isolate free flight. The catch and pickup data describe what the same defense did with these opportunities. They do not establish an optimal starting depth or prove that every route or relay is correct. No player decisions were changed.

### Four Denver plays

These are examples from the recorded sample. The park tests select events across whole games. The identifiers below only locate footage. Times start at bat contact. Depth is the distance from home to first secure possession. A positive spray angle points to right field.

| Seed / pitch | Exit mph | Launch / spray | Events in seconds |
|:---|---:|:---|:---|
| 0 / 21 | 101.8 | 30.3° / +24.3° | The ball struck the fence on the fly at 4.467. Right field secured it at 365 ft at 4.717, released at 5.833 and the batter reached second at 8.667. At 5,280 ft this exact launch cleared both 8 ft fences in free flight. The 29.5 ft wall held it. At 15 ft it stayed in both parks. |
| 1 / 52 | 92.4 | 22.6° / +27.1° | Ground at 3.348, fence at 4.841, right field at 355 ft at 5.350, release at 6.450, second at 8.500. None of the five flights cleared a fence. |
| 2 / 48 | 89.8 | 22.0° / −27.3° | Ground at 3.101, left field at 341 ft at 4.667 without wall contact, release at 6.450, second at 8.667. The scorer credited a double. |
| 5 / 286 | 99.6 | 37.9° / −14.7° | A projected carom became an out when left field caught it at 400 ft at 5.950. Counting projected wall paths as actual wall hits would include this catch. |

## Defects found during validation

**Turf.** Three games in the first 736-game pilot timed out after glove deflections. All three were singles, on seed 14, pitch 100 at fields 5, 7 and 23. The closest the ball came to a boundary was 14.65 m. At the end it was about 519 m underground. Vertical speeds of 0.00144–0.00335 m/s from the turf let the ball rise and land again within 1 ms, before the first interior sample. The crossing detector required a sample strictly above the turf. It missed the return and continued integrating a falling ball.

`1c16f004` uses upward motion at the surface to bracket that return in the first interval, for live flights and fielders’ projections. A short-hop regression failed on the earlier build and passed with the correction. All 46 physics tests passed. The same 736 games on the corrected build had no warnings. The three flagged games kept their doubles totals. Across the pilot, 213 logs, 22 run totals and 20 doubles totals changed. The projection change can affect fielding even when the live ball never fell through. The final sample excludes the entire earlier pilot. No park dimensions, physical coefficients or player decisions were adjusted.

**Replay.** A 30-club save created on `a059cb19` (league seed 4, one day) opened and verified after the turf change, but its first replay diverged. `1bf2683c` selects the original hop rule only for an unnamed league replay, together with Cedar Hollow and the recorded weather. This retains the old behavior, including its limitations, for historical games. A new day in the same save uses corrected hops and home fields. The SQLite schema stays the same.

Both opens verified every log and checked the box-score weather for every major and farm game. The 30 old logs kept their state digest prefix `f9e99e871733c8eb`. After advancing, closing and reloading, all 60 logs verified (`fa63c7d48aaeecd9`), with 30 unnamed and 30 named fields. All 15 old and all 15 new major-league replays reproduced the original game digests, including the change from an unnamed game to Boston ID 0. A separate league test checks all 30 home IDs in both major and farm jobs, including wet fields.

**Three.js.** The fixed backdrop was 13.8 m behind home even at Denver, where the simulated backstop is 24.384 m away. The old seating outline could cut across foul ground. Each export now carries the 11 foul panels and the viewer places the stands behind them. Older exports retain the fixed backdrop and can still use a single outfield height.

The Rust exporter checks 385 outfield samples and 384 chord midpoints per field against the simulation, within 1 mm in distance and 0.1 mm in height, plus the foul panels and openings. A recorded-play test checks every first fence contact or clearance in nine games across Boston, Denver and San Francisco, requires both outcomes and compares logs with recording off. Node constructs the actual Three.js meshes for all 31 exports and checks the faces, top band, dugout gaps, roofs and seats. These checks compare vertices directly. A separate whole-game Denver export (seed 7, 261 pitches) matched all 26 first-inning pitches and the park from the inning export. The exporter rejected a missing ID and 30, and the game CLI accepted 27 and rejected 30.

After integrating League Hub #89, the league and exhibition paths share the same park exporter. We opened copies of both saves as Boston’s visiting opponent. The old home game exported Cedar Hollow ID 255 with 352 actions. The newer home game exported Charles Bend ID 0 with 243 actions. Both retained the home weather at 45 ft, both replayed to the saved score and both exported the entire boundary.

## Integration checks

The Cloud checkout started from `a059cb19` and retained the complete draft `f82dbd29`. The first combined check used `fd92e99b` including League Hub `8ace95e1`. The [metrics ledger](../metrics-ledger.md#2026-12-20-club-parks-and-short-hops-pr-84) compares the 300-game reference sets. All 300 Cedar Hollow digests shared with the first set matched. We used release CLI builds without the optional Rerun viewer. Workspace tests used default features.

| Check on the League Hub integration | Result |
|:---|:---|
| Locked Rust workspace, no fail-fast | 966 passed, 0 failed, 7 ignored |
| Locked examples | Three.js replay 9 passed, throw-choice probe 2 passed, league replay 7 passed |
| Rust quality against `8ace95e1` | No per-file increases. Formatting line changes 66,787 → 66,654. Compiler and Clippy warnings 269 → 269. |
| Longer checks | Denver 1 passed separately. Weather report 1 passed separately with no rules warnings across rain, calm and both wind directions. The other five ignored tests cover two deferred popup cases, teammate information isolation, tag-up races and trades, outside the changes. |
| Three.js | Production build passed with Vite’s chunk size warning. All 231 Node tests, 60 Python launcher tests and 15 league endpoint tests passed. |
| League Hub in headless Chromium | The first run timed out waiting for replay under load. The same check passed after the workspace tests finished. It checked all 500 actions of Boston at Oakland against the box, the final score, stale retry, busy recovery, exhibition, replay and reload. |

We also rendered each field in headless Chromium WebGL with the production Three.js field builder. At 20 pixels per metre the camera looked horizontally at the rail along bearings −42.19°, −22.5°, 0°, 22.5° and 42.19°. Four of 155 first readings missed an assumed half-pixel limit by less than 0.01 pixel. WebGL reported four subpixel bits. Half a pixel plus half a raster step allows 0.53125 pixel. All 310 readings at the original height and a quarter-pixel offset met that bound (maximum 0.518 pixel). This checks raster visibility separately from the millimetre-scale geometry checks.

### Integration with slide and coaching changes

The final simulator includes main `9fa6a8ff`. The local integration `ffe1ea14` has the same simulator and viewer sources as PR head `1423f550`. Both Rust and changelog workflows passed on that head. All 9 replay, 2 throw-choice and 7 league example tests passed locally. Rust quality against that main revision had no per-file increases (66,706 → 66,573 formatting lines and 269 → 269 warnings). The [current reference comparison](../metrics-ledger.md#2026-12-20-club-parks-on-current-main-pr-84-including-91) kept the player logic identical on both sides. Runs per team-game moved from 3.56 to 3.53 and stayed at 3.39 in the second set. The earlier single timeout cleared. The second set remains below 3.5.

A separate day-one league from `9fa6a8ff` verified on the integrated build. All 15 old and 15 new major-league games replayed with matching digests. After a new day and reload, all 60 logs verified (state prefix `692d6b743f38b755`). Boston’s old and new park IDs remained distinct. The Denver whole-game and inning comparison passed again.

## Reproduction

For the original park comparison use simulator revision `b29d86fb` and the report script from this PR. Later player behavior, including #91, can change individual games. Run from the repository root with Rust 1.99.1 and Python 3.12. Both simulator calls can take hours. The long test records one JSON object per qualifying play and one summary per game. Its cases exist only in the diagnostic.

```sh
(cd sim && cargo run --release --locked -p bb_game --example park_factors -- 1000 --csv 0) > parks.csv
(cd sim && cargo test --release --locked -p bb_game --lib denver_doubles -- --ignored --nocapture) > denver.log
python3 analysis/park_report.py parks.csv denver.log
```

The CSV arguments give a seed count and starting seed. The report requires each park and seed exactly once, verifies the elevations against the catalogue and checks all six conditions per control seed. The 400 games in common matched on digests, runs, homers, doubles and foul outs. Repeat a recorded game visually from `threejs/` with `npm run export -- 0 --park 27 --whole-game` and `npx vite`. Replace 0 with the desired seed.
