# How far a dive on the run reaches (2026-12-22): no game change

Follow-up to [keeping after a ball](2026-12-22-keep-after-it.md) (#158), asked by the coordinator. Main `0d04006`.

## Result

- Two sources say that the game's dive on the run is too long. No source says how far a running man reaches for a low ball on his feet, and the game is too generous there also.
- A trial with only the dive corrected almost stops the dives: 3.1 → 0.5 a game. Real games have about 2 to 3 by our estimate. Ground-ball hits do not move toward MLB.
- So the game is not changed. The dive's reach is not the cause of the low number of ground-ball hits.

## Newest main

300 games per seed set, standard run: runs 3.34 [3.38], ground-ball hits .222 [.217], as in the row for PR #585. The merges after that measurement did not move the games.

Infielders' dives (`dive_probe`, 300 games from seed 1000), by their run just before:

| Run | Dives a game | Ball in the glove | Mean distance, body to ball |
|---|---|---|---|
| Under 4 m/s | 0.37 | 36% | 2.13 m |
| Running, ball within 30° of the run | 2.06 | 37% | 2.09 m |
| Running, 30–60° | 0.37 | 43% | 1.62 m |
| Running, more than 60° | 0.03 | 25% | 3.74 m |

About three dives in four are at a ball almost straight ahead of a running man. The game gives him his full run and up to 1.5 m more.

## Sources

| Direction | Measured | Source |
|---|---|---|
| Ahead | Head-first slide: hand 0.96 ± 0.09 m ahead of the centre of mass, which moves at 7.63 m/s against 8.42 m/s when he runs through. So the dive adds the arm, not speed | Ficklin, Dapena & Brunfeldt 2016, *J Sport Health Sci* 5:361, Table 1 ([PMC6188574](https://pmc.ncbi.nlm.nih.gov/articles/PMC6188574/)) |
| Across | Side-step on the run (in at 5.25 m/s): 2.13 ± 0.47 m/s sideways at toe-off in reaction to a defender, 2.36 ± 0.42 m/s when planned. A side-step, not a dive | Wheeler & Sayers 2010, *J Sports Sci Med* 9:445, Table 2 ([PMC3761717](https://pmc.ncbi.nlm.nih.gov/articles/PMC3761717/)) |
| From a stand | About 3 m/s for 0.5 s (kept) | Monteiro et al. 2022 ([reach-and-dive note §2](2026-12-07-reach-and-dive.md)) |

Not found: a measurement of a fielder's dive on the run, or of how far ahead of his body a running man takes a low ball without a dive. In Ficklin's runs through the base the reach was 0.48 ± 0.23 m, but those runners did not try to reach.

## The trial

Patch: [patches/2026-12-22-dive-on-the-run.patch](patches/2026-12-22-dive-on-the-run.patch). From a stand nothing changes. On the run the dive takes the place of the last strides: nothing extra ahead at 3 m/s or more, and 2.13 m/s across at 5.25 m/s. His plan, his decision to dive and the runner's estimate of him use the same rule.

| | Main | Trial |
|---|---|---|
| Dives a game | 3.1 | 0.5 |
| Dives with the ball in the glove | 38% | 8% |
| Runs, seed 0 [1000] | 3.34 [3.38] | 3.54 [3.29] |
| Ground-ball hits | .222 [.217] | .217 [.208] |
| Reached on BIP | 26.7% [26.9%] | 26.9% [26.4%] |

Why the dives stop: on his feet the game lets him take a ball 1.4 m from his body in any direction, also at full speed (`REACH` 1.0 + `STRETCH` 0.4). Both values come from men who stand. A real dive ahead reaches about 0.96 m. So in the trial a dive ahead gains him nothing.

Ground-ball hits did not rise when infielders got fewer balls by diving. Why they fell a little is not explained; it is near the size of run-to-run noise. The tests were not run on the trial.

## Open

*(Done 2026-12-25: both were corrected together, [infield-reach note](2026-12-25-infield-reach.md).)* Measure how far ahead of his body a running infielder takes a low ball on his feet, for example from MLB video. Then correct that reach and the dive together. One without the other makes the dives wrong.
