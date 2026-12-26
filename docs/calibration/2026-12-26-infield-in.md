# The infield in, and the runner on third

**In short.** With a runner on third, our runners scored on nearly every ground ball they ran on, and
almost none was put out at home: 1 in 100 games, big leagues about 9 (#910, #490). There were three
causes. Our infield almost never came in. An infielder gave a run too little weight when he chose
his throw. And our runners went only when they were sure. All three now follow the big leagues, and
8 runners in 100 games are put out at home on such balls.

## What was counted

- **Big leagues.** Retrosheet event files for 2023 and 2024
  ([Chadwick mirror](https://github.com/chadwickbureau/retrosheet)),
  `analysis/retrosheet/third_on_grounders.py`, and
  [Statcast Search](https://baseballsavant.mlb.com/statcast_search),
  `analysis/statcast/infield_in.py`. Statcast calls an infield "Strategic" when it is in, or only the
  corners are.
- **Our game.** `cargo run --release --locked -p bb_league --example third_on_grounders -- 24 2 list every`.
  With `every`, each batter of 24 league games also bats in copies of the game with the four sets of
  men on base that have a runner on third, and with none and one out.

## 1. How often the infield is in

| Balls in play with a runner on third | None out | One out |
|:---|---:|---:|
| Third only | 66% | 77% |
| Second and third | 46% | 56% |
| First and third | 23% | 12% |
| Bases loaded | 27% | 13% |

12,696 balls. It comes in from the first inning on: a tied game in innings 1 to 3 has it in on 58% of
balls with first base open, in innings 7 and later on 96%. Ahead by two or more it stays back. Ours
came in only from the seventh inning and within one run, and only for a club with its own manager.
Now `bb_game::infield_in` has the shares by inning, lead, outs and men on base, and a manager's style
moves the odds. Clubs differ too: the real spread is about 1.7 times the odds.

## 2. Where they stand

Savant gives the place where the man responsible for a ground ball started, to 15 ft. Of 1,269 men
who were in, first basemen stood 93 ft from home, second basemen 109, third basemen 95 and shortstops
108. The game had them a metre inside the base paths, a guess.

## 3. What an out at home is worth

An infielder weighs each play by his chance of the out, squared, times what the out is worth
(agent-models §5.6). A run saved at home was worth 1.3 times an out at second [E]. The run expectancy
table gives more. The weight at home is now the square of the chance at which the throw home is worth
as much as the sure out at first, as for first base since 2026-12-24:

| | None out | One out |
|:---|---:|---:|
| Tag at home | 2.6 | 4.3 |
| Force at home | 2.2 | 2.6 |

## 4. The tag stays as it is

The tag at home takes 0.55 s (owner's Q86, for a throw from the outfield). A trial gave it the time of
a tag at the other bases, 0.37 s, on an infielder's short throw. Outs at home on balls to an infielder
went from 8.0 to 11.0 in 100 games, big leagues 8.9. Both are about as near, and no source measures the
tag, so 0.55 s stays for every throw home.

## 5. The contact play

Big-league runners do not wait to be sure. With one out and the infield in, a runner alone on third
goes on 53% of ground balls to an infielder, and as often on a ball to one infielder as to another (51
to 56%). So it is settled before the pitch. A coach has these choices: the runner goes on contact, he
goes on any ground ball that gets past the pitcher, or he makes sure that it goes through the infield.
On contact he goes as soon as the ball heads down off the bat, wherever it is hit; if he will be out,
he stops and stays in a rundown ([Baseball By The Yard](https://www.baseballbytheyard.com/the-contact-play/)).
With none out and the infield in, big-league runners mostly wait until the ball is through.

| Goes on a ground ball to an infielder, big leagues | None out | One out |
|:---|---:|---:|
| Infield in, third only | 18% | 53% |
| Infield in, second and third | 29% | 75% |
| Infield in, first and third | 72% | 60% |
| Infield back, third only | 82% | 87% |

The rule (`Sim::contact_play`, agent-models §6.3) has one draw for each play against a share by the
outs, the men on base and the infield. The shares are fitted to this table. With the infield back he
goes on 75%, and on 25% of the balls the pitcher may take; on the others he judges the race himself.
Once he has broken, only a throw makes him look again.

## The result

The runner on third on a ground ball to an infielder, percent who score, stay and are out at home:

| On base, outs | Big leagues | Before | After |
|:---|:---:|:---:|:---:|
| Third only, 0 | 41, 56, 3 | 68, 32, 1 | 38, 56, 6 |
| Third only, 1 | 47, 37, 16 | 68, 31, 1 | 52, 37, 11 |
| Second and third, 0 | 53, 41, 6 | 66, 34, 0 | 54, 38, 8 |
| Second and third, 1 | 64, 16, 20 | 67, 33, 0 | 68, 18, 14 |
| First and third, 0 | 78, 11, 10 | 64, 36, 0 | 69, 19, 11 |
| First and third, 1 | 48, 45, 7 | 42, 58, 0 | 47, 45, 9 |
| Bases loaded, 0 | 71, 1, 29 | 73, 2, 25 | 63, 2, 35 |
| Bases loaded, 1 | 50, 36, 14 | 44, 31, 25 | 41, 33, 26 |

About 500 balls a row in our game, 191 to 897 in the big leagues.

Runners put out on the bases in 100 games of both teams (`outs_on_bases`, 300 games from seed 5000,
beside `analysis/retrosheet/outs_on_bases.py` for 2023 and 2024):

| Ball first to an infielder | Big leagues | Before | After |
|:---|---:|---:|---:|
| Out at home | 8.9 | 1.0 | 8.0 |
| Out at third | 5.9 | 5.3 | 6.3 |
| Out at second | 4.5 | 3.3 | 4.3 |

## What is left

- **The pitcher** gets 12 of the 24 outs at home, about twice the big leagues' share. More of our ground
  balls go back to him, and he throws home where a big-league pitcher often takes the out at first.
- **Infield in, one out:** 13% are out at home with a runner on third only, big leagues 19%.
- **Bases loaded, one out:** ours throw home too often. Big-league infielders try for the double play.
- **Outs at home on balls to the outfield** did not change: 3.3 in 100 games, big leagues 7.8.
