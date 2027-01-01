# First-base receiving in live games

The question is how often a throw becomes an out, including when a runner beats a clean catch. No out rate or throw class goes into a player's decisions. The game records the movement first. A separate report compares the results.

| Throw | MLB outs | Game outs | Game direct catches |
| --- | ---: | ---: | ---: |
| All | 15,725/16,626 (94.58%) | 4,521/4,914 (92.00%) | 4,666/4,914 (94.95%) |
| On Target | 13,307/13,550 (98.21%) | 4,107/4,267 (96.25%) | 4,151/4,267 (97.28%) |
| High | 765/849 (90.11%) | 201/291 (69.07%) | 212/291 (72.85%) |
| Low | 417/479 (87.06%) | 68/93 (73.12%) | 76/93 (81.72%) |
| Wide | 719/909 (79.10%) | 82/149 (55.03%) | 134/149 (89.93%) |
| Scoop | 226/350 (64.57%) | 43/62 (69.35%) | 58/62 (93.55%) |
| Bounce | 291/489 (59.51%) | 20/52 (38.46%) | 35/52 (67.31%) |
| Beyond | — | 4/49 (8.16%) | 20/49 (40.82%) |

Keeping the game’s mix of throws and applying the MLB out rate for each class gives 96.10%. Applying the game’s rates to the MLB mix gives 89.68%. This comparison does not adjust for how much time the runner had left.

The game counted 5,765 physical attempts from all positions. Of those, 802 came from other positions. The table lists 49 throws outside the area separately. The All row covers the other six rows.

At `350e245c`, the game was 2.58 percentage points below MLB. The earlier version at `95ac4945` produced 4,449 outs on 4,937 throws (90.12%). These are whole games. A different out early on can change the rest of an inning and the throws that follow.

Of 393 safe plays, 171 followed a direct catch. The defense recovered 26 outs after a miss. Even though the direct catch rate was 94.95%, the out rate was 92.00%. Comparing catches with MLB outs would hide the gap.

**Where to look next.** On high throws the game missed 79 catches. On wide throws it caught 134 but turned only 82 into outs. Of the 67 safe plays on wide throws, 52 followed a direct catch. Inspect where the supporting foot was at control and whether there was still time for a tag. The 160 safe plays on throws classed as on target include 64 direct catches and 55 rim strikes. This group includes low, descending balls that are above 1 ft at the perimeter but closer to the dirt at the glove.

## Sample

- **MLB.** [Baseball Savant first-base receiving](https://baseballsavant.mlb.com/leaderboard/first-base-scoops-receiving), 2024 regular season. All 263 thrower downloads, bases empty, throws from second basemen, shortstops and third basemen. Include late throws. Use the published throw type and field-out flag. MLB records 15,725 outs in 16,626 opportunities. It doesn't supply an equivalent to the game's pocket-entry and closure test.
- **Game.** The two standard sets of 300 games with average players and physical rules enabled. The final measurement used the games command’s Rust functions in a local driver with the same player settings and seed formula. The commands below run those functions with the regular CLI. Limit the comparison to the same three positions. The game measures the initial direct throw after a fair grounded ball with only a batter-runner. Include recovered outs and late throws. A direct catch requires a pocket entry followed by control. The game can record either a catch without an out or an out without a direct catch.
- **Limits.** The game and Savant have different players, parks, throw selection, runner margins and tracking methods. Savant sees throws that come near first. The game also reports throws outside the comparison. The two populations are close enough to locate weaknesses. A similar overall percentage alone cannot establish realistic fielding.

## Measuring a throw

[Statcast's explanation](https://tangotiger.com/index.php/site/article/statcast-1b-scoops-and-more) describes circles at 5 and 8 feet. The [game report](../../sim/crates/bb_cli/src/game_lab/first_base.rs) uses the flight before the first impact. At the 8 ft perimeter, measure ball height and project the lateral miss from the release point. Above 7 ft counts as high, below 1 ft as low, and a lateral miss over 5 ft in between as wide. A ball still in the air here may bounce later. Its class stays the same.

For a throw that hits the ground before this circle, use the distance from first at ground contact. A first bounce closer than 15 ft counts as a scoop, a more distant one as a bounce, provided the incoming throw is headed within 8 ft. In the 2024 data with release coordinates, the 435 scoops landed 8.00–14.99 ft from first and the 609 bounces landed 15.02 ft or farther away. Savant's exact handling of combinations like high and wide can differ. Treat game classes as estimates. The 15 m limit on playing a hop with the moving glove is a separate gameplay decision.

## Reproduce

Use a new folder for the reports. Each CSV contains one row per eligible release with the game seed, zero-based pitch, thrower's position, estimated class, height and signed lateral miss in metres, first player or mitt contact, direct control, bag contact at control and out at first. Reusing a CSV name fails. Combining overlapping samples also fails.

```sh
work=$(mktemp -d)
(cd sim && cargo build --release --locked --no-default-features -p bb_cli --bin sim-cli)
for seed in 0 1000
do
  sim/target/release/sim-cli games --n 300 --seed "$seed" --physical-first-base \
    --first-base-csv "$work/$seed.csv"
done
python3 analysis/statcast/throws_to_first.py 2024 --cache "$work/savant" \
  --physical "$work/0.csv" "$work/1000.csv"
```

The [metrics ledger](../metrics-ledger.md#3-the-rows) tracks scoring in these games. The [replay check](../first-base.md#three-plays-to-watch) uses separate exhibitions with rosters. Do not add those throws to the 600-game comparison.
