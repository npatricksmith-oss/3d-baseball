# Damp baseballs in Denver

**The Rockies keep their baseballs in damper air than the other clubs, and a damp ball leaves the bat a little slower. The game used the same ball in every park. With this ball, home runs in Denver go from 1.32 to 1.08 ± 0.05 times normal and runs from 1.33 to 1.23 ± 0.04. Coors Field is at 1.05 and 1.25.**

## What was wrong

After [the outfielders moved back](2026-12-26-outfield-depth-by-park.md), Denver still had too many home runs. The fence is not the cause: it is as deep as Coors Field's or deeper, by the [traced outlines of the MLB parks](https://github.com/bdilday/GeomMLBStadiums).

Batted balls were the difference. In the game they left the bat 0.8 mph faster in Denver than in the other parks, because a pitch slows down less in thin air and is easier to hit square. At Coors Field they leave the bat at the same speed as in the Rockies' road games (88.5 and 88.6 mph, 25,456 balls in play, 2023 to 2025).

## Sources

- **Storage.** MLB's rule is 70 °F and 57% humidity. "The exception is the Coors Field humidor, set at 65% humidity" ([San Francisco Chronicle](https://www.sfchronicle.com/sports/shea/article/How-MLB-s-new-humidors-work-get-monitored-and-17172460.php), 2022-05-15). This is one newspaper report. Older articles give 50% for Coors Field, from before all clubs had humidors.
- **Bounce and weight.** Nathan, Smith, Faber and Russell measured major league balls after storage at different humidities ([Am. J. Phys. 79, 575, 2011](https://baseball.physics.illinois.edu/AJP-June2011.pdf), Figs. 3 and 4). The bounce (COR) is 0.574 − 0.122 × humidity. The weight rises by 3.8% from 33% to 97% humidity. They measured the bounce at 60 mph and assume the same decrease at the speed of a hit. So does the game.

## The change

`Park::ball_rh_pct` is 65 in Denver and 57 in the other parks. Before a game, `Conditions::prepare` gives the ball its weight (`BallParams::stored_at`) and the bat-ball collision its bounce (`ball::stored_cor_share`). In Denver the bounce falls by 1.9% and the weight rises by 0.5%. No number was fitted to Denver's results. Games in the other parks do not change, and neither do the two standard sets.

## Result

The same clubs and seeds as in the note above, 471 games in Denver against 471 in the other 29 parks.

| Times normal | Runs | Singles | Doubles | Triples | Home runs | Strikeouts |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: |
| Usual ball | 1.33 ± 0.04 | 1.02 | 1.41 ± 0.05 | 2.6 ± 0.3 | 1.32 ± 0.06 | 0.99 |
| **Damp ball** | **1.23 ± 0.04** | **1.07** | **1.31 ± 0.05** | 2.6 ± 0.3 | **1.08 ± 0.05** | 0.97 |
| Coors Field, [2023 to 2025](https://baseballsavant.mlb.com/leaderboard/statcast-park-factors?type=year&year=2025&batSide=&stat=index_wOBA&condition=All&rolling=3) | 1.25 | 1.16 | 1.20 | 2.01 | 1.05 | 0.90 |

Game by game, runs fall by 0.87 ± 0.25 and home runs by 0.62 ± 0.09. Balls in play leave the bat at 90.6 mph, against 90.8 in the other parks.

These games were played on main `2d34892a` with the deeper outfield, before PRs #972 and #974.

## What is still not like the major leagues

Denver has a few too many doubles and too few singles, and strikeouts fall less than at Coors Field. Runs and home runs agree inside the error of the test.
