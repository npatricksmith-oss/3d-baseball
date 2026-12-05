# Glove muffs: how often and why fielders drop balls they reach (2026-12-05)

Branch `claude/project-thread-ary20x`, from main `f3181d6`. Task (owner's "yes" to the next open item, from the [hard-liners note](2026-12-05-hard-liners-at-of.md) §6): outfielders muffed about 2.5% of hard liners they reached near their spot; MLB charged an error on 0.3%. The glove's settings (`hands` 1.8 cm, speed factor k_v) had no source. Find a source for how often and why fielders drop balls they reach, then fix the physical cause.

## 1. Result

- **Cause:** the sim's glove error grew with the ball's speed. Neither MLB data nor lab work supports that. What spoils a catch is too little time to see the ball's final path (López-Moliner et al. 2010). A fly or liner that an outfielder has watched for seconds should be no harder to glove than a slow fly.
- **Fix:** the glove's error now depends on how long the ball has been on its final path (off the bat, a glove or a hand, or since its last bounce), with the lab's shape. Two sizes are fitted to MLB 2024 error rates (§4).
- **Outfielders' misses on flies and liners they reach on their feet:** 2.27% → 0.35% of first attempts (MLB 0.21% muffs, flat with exit speed). Hard liners at an outfielder's spot (level or behind, within 6 m to his side, 85–105 mph): caught 94.5% → **96.6%** (MLB 97.2%).
- **Side effect, also a fix:** infielders taking throws dropped 2.3% of them (about 0.8 a game); now 0.25% (MLB at most 0.24%, §3.3). With fewer dropped throws, ground-ball hits fall .232 → .210 [.234 → .224] and runs 3.08 → **2.75** [2.87 → 2.69]. The run gap to MLB (about 4.4) was partly filled by dropped throws; it is now larger and plainer.

## 2. Sim on main: who misses, and when

Probe `examples/glove_muff_probe.rs` (300 games, seeds 0–299): every fielder's first glove attempt on each play, from a capture trace (`read_trace::Cap`, off in games). A "muff" is a miss of the pocket (agent-models §5.4).

| First attempts, on his feet | Attempts | Pocket missed (main) |
|---|---:|---:|
| Outfielders, ball in the air | 2,913 | 2.27% |
| — at 40–50 mph at the glove | 244 | 1.23% |
| — at 50–60 mph | 2,614 | 2.34% |
| — at 60+ mph | 49 | 4.08% |
| Infielders, ball in the air | 1,008 | 2.08% |
| Infielders, ground ball | 5,768 | 1.44% |
| Infielders, a throw | 10,916 | 2.32% |

The rate rose with the ball's speed because the code's σ did: `σ = hands · (1 + 0.25·v/40 + 0.3·reach + …)`. The spec (§5.4) had a speed term (0.5) and two more, lateness and short hop, that were never built.

## 3. Sources

### 3.1 MLB 2024: muffs do not rise with exit speed

Baseball Savant, 2024 regular season: all `field_error` events (1,112), and every fly ball, line drive and ground ball in half-month requests. Script `analysis/statcast/of_muff_by_speed.py`. An outfield muff is a fielding error charged to an outfielder on a fly or liner (all 67 were fielding, none throwing). The base is the outs an outfielder recorded on flies and liners (`hit_location` 7–9) plus those muffs.

| Exit speed | Liners: caught / muffed | Flies: caught / muffed | Both |
|---|---:|---:|---:|
| under 80 mph | 408 / 0 | 2,380 / 7 (0.29%) | 0.25% |
| 80–90 | 1,845 / 4 (0.22%) | 7,246 / 20 (0.28%) | 0.26% |
| 90–100 | 3,343 / 5 (0.15%) | 11,340 / 15 (0.13%) | 0.14% |
| 100+ | 2,304 / 8 (0.35%) | 2,636 / 8 (0.30%) | 0.32% |
| **All** | | | **0.21%** (67 of 31,580) |

A ball an outfielder reaches on his feet and drops is scored an error (OBR 9.12(a)(1), "ordinary effort"), so this is close to the physical rate on such balls. A ball that glances off the glove at full stretch is usually scored a hit, so it is not in these counts.

Infield ground balls: fielding errors (not throwing) charged to an infielder, 569, against 38,608 infield ground-ball outs: **1.45%**, rising a little with exit speed (1.22% under 80 mph, 1.43%, 1.61%, 1.75% at 100+). A hard ground ball gives the fielder less time after its last hop.

### 3.2 Lab: what a catcher needs is the last 0.2 s of the ball's path

López-Moliner, Brenner, Louw & Smeets (2010), "Catching a gently thrown ball", Exp. Brain Res. 206:409–417 (read in full). Four catchers, 3,449 throws, vision blocked for 250 ms at random moments. A cumulative Gaussian fit of catch quality against when vision came back before the catch: mean 186 ms, SD 111 ms (individual 165–212 and 94–153 ms). "Seeing the last 186 ms of the ball's flight is enough to ensure that the ball is caught well"; "if the ball is visible … for more than 200 ms before the catch", it is caught well. Their measure is catch quality (a drop counts as zero), not hand placement in cm. Carrying it into the glove's placement error is our step.

Other reading, for the "why": Cesqui, Russo, Lacquaniti & d'Avella (2016, PLoS One 11:e0158606): bare-handed catchers touched the ball in over 90% of trials but closed the hand on it in 2–85%; their failures were grasp timing. A glove's pocket does most of the grasping, which is why gloved catches fail so much less often; we found no study that measures gloved catching. Brenner & Smeets (2015, J. Vis.) and Brouwer, Brenner & Smeets (2002): with a moving target, timing errors become errors *along* its path; the glove's miss in the sim is measured across the path, so a faster ball does not by itself widen it.

### 3.3 Dropped throws

A first baseman who drops a good throw is charged a fielding error; Statcast then puts `hit_location` 3 on the play. In 2024 first basemen were charged 79 fielding errors on ground balls, fielding them and taking throws together, against more than 32,000 ground-ball outs with a throw by another infielder. So MLB receivers drop at most about 0.24% of throws. The sim's receivers missed the pocket on 2.32% of throws, at 30–35 m/s and with the speed term. With the change: 0.25%.

## 4. The change

`glove_sigma_mult` (live.rs), agent-models §5.4:

```
σ_g = hands · (1 + K_VIEW · Φ((0.186 s − t_view) / 0.111 s) + 0.3 · reach + extension terms)
```

`t_view`: how long the ball has been on its present path at the capture: since the bat, a glove or a hand, or its last ground or wall touch (`view_on`). A thrown ball: since it left the hand. The outfielder's dive decision uses his own read's path, as before.

- The shape (186 ms, 111 ms) is López-Moliner's.
- `hands` 1.8 → **1.65 cm** (grade 50, all positions), fitted so that outfielders' misses on flies and liners on their feet match MLB's 0.21%. Expected rate at 1.65 cm: 0.20%; measured in 300 games: 0.35% (10 of 2,885; sampling noise at this count is about ±0.1 point).
- `K_VIEW` **0.7**, fitted so that infielders' misses on ground balls on their feet stay near MLB's 1.45% infield fielding errors (expected 1.5%; measured 1.34%). This is the looser fit: a sim miss within the rim is often knocked down and thrown out.
- The short-hop term of the old spec is now part of the viewing time (a hop starts a new path). Nothing reads the ball's speed for the glove any more.
- The legacy `play::simulate_play` (used only by two examples) keeps the old form.

The fit was done offline from the probe's per-attempt dump (`BB_DUMP=1`): the expected miss rate exp(−r²/2σ²) over the same attempts for each pair of values.

Tests: `a_hard_liner_he_has_watched_is_no_harder_to_glove_than_a_routine_fly` (against the MLB 100+ mph liner rate and the lab's midpoint). Two dive tests were built on the speed term (a dive that looks worse a tick later because the ball speeds up; a read of the ball's speed). They now test the same rules through what still differs: his read of where the ball passes, and a decision once made.

## 5. In games

300 games each, `--seed 0` [`--seed 1000`], main `f3181d6` → `e9c45fa`:

| | Before | After |
|---|---|---|
| Runs per team-game | 3.08 [2.87] | 2.75 [2.69] |
| PA per team-game | 38.0 [37.4] | 37.1 [37.2] |
| K% / BB% | 22.6 / 11.0 [22.3 / 10.7] | 22.7 / 10.8 [22.5 / 10.7] |
| HR/PA | 2.01% [1.92%] | 1.94% [1.81%] |
| Reached on ball in play | 30.6% [30.8%] | 29.0% [29.9%] |
| Ground-ball hits | .232 [.234] | .210 [.224] |
| Line-drive hits | .671 [.653] | .648 [.653] |
| Fly-ball hits | .108 [.101] | .106 [.094] |
| Out of play after a throw, per game | 0.073 [0.097] | 0.037 [0.070] |

Glove attempts, first per fielder per play, seeds 0–299 (main → after): outfielders on flies and liners 2.27% → 0.35%; infielders on pop-ups and liners 2.08% → 0.30%; infielders on ground balls 1.44% → 1.34%; throws 2.32% → 0.25%; infield dives at ground balls past the rim (ball gets by) 11.0% → 5.1%.

The run drop comes mostly from throws no longer dropped at first base and from fewer outfield muffs. HR/PA moved by about one standard deviation of its sampling noise in each set (the games differ after the first changed play); nothing in the change touches the bat.

## 6. Open

- Runs are now 2.75 [2.69] against MLB's about 4.4. This change removed runs that came from unphysical drops; the missing runs are elsewhere (the open "find the lost runs" item).
- Stretches and dives (`K_EXTEND`, k_dive, k_reach) have no source. With the speed term gone and hands 1.65 cm they fail a little less often (infield dives at ground balls: 52.8% → 51.1% pocket missed). No MLB measure separates them, because a ball off the glove at full stretch is scored a hit.
- The infield ground-ball fit compares the sim's pocket misses with MLB's charged errors; a sim miss is not always a hit. A finer check would count the batters who reach because of a miss.
