# First-base receiving in live games

The question is how often a throw becomes an out, including when a runner beats a clean catch. No out rate or throw class goes into a player's decisions. The game records the movement first. A separate report compares the results.

## Results at `f54d8787`

The game got **4,535 outs on 4,898 throws (92.59%)**. MLB got **15,725 on 16,626 (94.58%)**. That leaves a gap of 1.99 percentage points. The receiver made 4,674 direct catches. Of those, 163 still left the runner safe. After a miss the defense recovered 24 outs.

| Throw | MLB outs | Game outs | Game direct catches |
| --- | ---: | ---: | ---: |
| All | 15,725/16,626 (94.58%) | 4,535/4,898 (92.59%) | 4,674/4,898 (95.43%) |
| On Target | 13,307/13,550 (98.21%) | 4,104/4,259 (96.36%) | 4,144/4,259 (97.30%) |
| High | 765/849 (90.11%) | 223/292 (76.37%) | 232/292 (79.45%) |
| Low | 417/479 (87.06%) | 67/92 (72.83%) | 77/92 (83.70%) |
| Wide | 719/909 (79.10%) | 79/145 (54.48%) | 131/145 (90.34%) |
| Scoop | 226/350 (64.57%) | 43/59 (72.88%) | 56/59 (94.92%) |
| Bounce | 291/489 (59.51%) | 19/51 (37.25%) | 34/51 (66.67%) |
| Beyond | — | 5/49 (10.20%) | 21/49 (42.86%) |

Keeping the game’s mix of throws and applying the MLB out rate for each class gives 96.14%. Applying the game’s rates to the MLB mix gives 90.14%. This comparison does not adjust for how much time the runner had left.

The game counted 5,747 physical attempts from all positions. Of those, 800 came from other positions. The table lists 49 throws outside the area separately. The All row covers the other six rows.

## What still costs outs

On 30 of the 163 catches where the runner was safe, he reached first by pocket entry. On another 17 he arrived during the 25 ms of closure. On 50 he arrived less than 0.2 s after control. On 66 he arrived at least 0.2 s after control. These times use the runner’s first measured shoe contact. The split at 0.2 s is for diagnosis. It has no effect on the play.

**Wide throws.** Of the 66 safe plays, 52 followed direct catches. On 31 of those, the first baseman had at least 0.2 s to get back or make a tag. That may still be too little time for the distance and direction he was moving. Watch these returns before changing how far the glove can reach.

**High throws.** The receiver failed to control 60 of 292 direct throws. On the 69 safe plays, 38 balls missed, 20 hit the rim, one hit the receiver and ten were caught. A jump still needs two planted feet and a stationary start.

**Routine throws.** Even the on-target class includes balls descending toward the dirt after they enter the 8 ft circle. Of the 155 safe plays, 59 were direct catches and 55 were rim strikes. Compare the ball height at the circle with the height when the mitt gets there.

## What changed

The first revision using the live read, deeper bend and first bounce (`95ac4945`) got 4,449 outs on 4,937 throws (90.12%). The wider stretch, earlier return and jump preparation (`350e245c`) got 4,521 on 4,914 (92.00%). The latest change gives the pivot room for a small shift of the hips and lets the player straighten his knees to reach overhead. High throws went from 201 outs on 291 to 223 on 292. Wide throws remained difficult.

Earlier outs can change the rest of an inning. As a cross-check, 4,700 releases appeared in both of the last two sets with the same seed, pitch, throwing position, class, height and lateral miss at the report’s precision. On that subset the new footwork gained 37 outs and lost four. In 917 cases it put the shoe on first at control where it had previously been off or the catch had failed. In 27 the reverse happened. Matching these fields cannot guarantee identical motion or remove selection effects. Use the full samples for the rates.

## Sample

- **MLB.** [Baseball Savant first-base receiving](https://baseballsavant.mlb.com/leaderboard/first-base-scoops-receiving), 2024 regular season. All 263 thrower downloads, bases empty, throws from second basemen, shortstops and third basemen. Include late throws. Use the published throw type and field-out flag. MLB records 15,725 outs in 16,626 opportunities. It doesn't supply an equivalent to the game's pocket-entry and closure test.
- **Game.** Two standard sets of 300 games with average players, using the optional physical rules. The initial measurements used the games command’s Rust functions with extra logging of event times. The regular CLI now includes the times in its report. Limit the comparison to the same three positions. The game measures the initial direct throw after a fair grounded ball with only a batter-runner. Include recovered outs and late throws. A direct catch requires a pocket entry followed by control. The game can record either a catch without an out or an out without a direct catch.
- **Limits.** The game and Savant have different players, parks, throw selection, runner margins and tracking methods. Savant sees throws that come near first. The game also reports throws outside the comparison. The two populations are close enough to locate weaknesses. A similar overall percentage alone cannot establish realistic fielding.

## Measuring a throw

[Statcast's explanation](https://tangotiger.com/index.php/site/article/statcast-1b-scoops-and-more) describes circles at 5 and 8 feet. The [game report](../../sim/crates/bb_cli/src/game_lab/first_base.rs) uses the flight before the first impact. At the 8 ft perimeter, measure ball height and project the lateral miss from the release point. Above 7 ft counts as high, below 1 ft as low, and a lateral miss over 5 ft in between as wide. A ball still in the air here may bounce later. Its class stays the same.

For a throw that hits the ground before this circle, use the distance from first at ground contact. A first bounce closer than 15 ft counts as a scoop, a more distant one as a bounce, provided the incoming throw is headed within 8 ft. In the 2024 data with release coordinates, the 435 scoops landed 8.00–14.99 ft from first and the 609 bounces landed 15.02 ft or farther away. Savant's exact handling of combinations like high and wide can differ. Treat game classes as estimates. The 15 m limit on playing a hop with the moving glove is a separate gameplay decision.

## Reproduce

Use a new folder for the reports. Each CSV contains one row per eligible release with the game seed, zero-based pitch, thrower's position, estimated class, height and signed lateral miss in metres, first player or mitt contact, direct control, bag contact at control and out at first. The columns `impact_s`, `control_s`, `runner_s`, `held_touch_s` and `tag_s` give the actual pitch-clock seconds. A blank means that event was absent. For example, an out can end the race before the runner touches. Reusing a CSV name fails. Combining overlapping samples also fails.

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
