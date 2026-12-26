# How high a fielder lets a throw go

**Every fielder let the ball go 1.80 m above the ground, whoever he was. Now an infielder who fields a ground ball lets it go lower, an outfielder higher, and each man by his own body height. Game results do not change.**

## What is measured

| Thrower | Release height, share of standing height | Source |
| :--- | ---: | :--- |
| Infielder, ground ball, throw to first | 0.838 ± 0.035 | 16 college players, 1.72 m, [Miyanishi & Endo 2015](https://ojs.ub.uni-konstanz.de/cpa/article/view/6602) |
| The same, by level | high school 0.83 ± 0.07, college 0.84 ± 0.04 | [Miyanishi & Sakurai 2011](https://ojs.ub.uni-konstanz.de/cpa/article/view/4841) |
| Catcher, throw to second | 0.949 ± 0.049 | 13 college players, 1.74 m, Miyanishi & Endo 2015 |
| Outfielder, ground ball, 60 m throw home | 1.79 ± 0.09 m by men of 1.733 m, so about 1.03 | 8 college players, [Umeno et al. 2024](https://se4e2b17a7d2cd790.jimcontent.com/download/version/1755651737/module/12593493198/name/29_%E9%87%8E%E7%90%83%E3%81%AE%E5%A4%96%E9%87%8E%E6%89%8B%E3%81%AB%E3%81%8A%E3%81%91%E3%82%8B%E9%80%81%E7%90%83%E5%8B%95%E4%BD%9C%E3%81%AE%E7%89%B9%E5%BE%B4%EF%BD%9E%E6%8A%95%E7%90%83%E3%81%A8%E9%80%81%E7%90%83%E5%8B%95%E4%BD%9C%E3%81%AE%E6%AF%94%E8%BC%83%EF%BD%9E.pdf) (in Japanese, Table 1) |

All the throwers were college players in Japan at full effort. No source was found for major leaguers, for relay men, for the pivot at second, or for throws on the run.

A look by eye at major-league clips puts an infielder's hand at 1.6 to 1.7 m. The measured share gives 1.55 m for a man of 1.84 m, which is a little lower. The measurement is used.

## The change

`FielderAttrs::release_z` is the share above times the man's height (`Attr::Height` in the league, the position's mean for the game's average players).

| Thrower | Share | Average player |
| :--- | ---: | ---: |
| Pitcher or infielder, after a ground ball | 0.84 | shortstop 1.55 m |
| Catcher | 0.95 | 1.75 m |
| Outfielder | 1.03 | center fielder 1.91 m |
| Pitcher or infielder who took a throw or a ball in the air | 0.973 | shortstop 1.79 m |

- The last row is not measured. He does not bend for the ball, so he keeps the old height: 1.80 m for a man of 1.85 m.
- The pitcher's share after a ground ball is the infielder's. It is not measured.
- An infielder on the run and an outfielder's soft throw use the same shares. They are not measured either.
- An underhand flip still leaves at 0.9 m.
- Players still judge the time of a throw from 1.80 m. The height moves the flight by less than 0.01 s from 10 to 60 m (`nobody_need_time_a_throw_by_its_release_height`).

## Result

300 games per set, average players. Before is PR #919.

| Measure | Seed 0 | Seed 1000 |
| :--- | ---: | ---: |
| Runs a team-game | 4.45 → 4.46 | 4.51 → 4.54 |
| Ground-ball hits | .244 → .244 | .235 → .235 |
| Steals that succeed | 80.4% → 81.0% | 81.6% → 82.3% |
| Catch to glove at second on a steal | 1.915 s → 1.916 s | 1.915 s → 1.914 s |

**Viewer.** On all 80 overhand throws of two games, the throwing hand is on the ball at release. `field-carry.test.js` also puts very short bodies in the place of the real thrower; it now checks the hand only when a man of that height could make the throw.

**The body on a low throw.** The viewer took the hand down by bending the elbow: 45° to 60° at release on infielders' throws in the tested plays, and then the arm went straight after the ball had left. Now he sits into his legs (`fielding-body.js`, `SIT`), as an infielder does, and the elbow is at 37° to 42°. A high throw does not change. On every throw the hand now starts its small correction toward the ball 0.055 s before release, not 0.07 s, so that the elbow does not open early on a high one.
