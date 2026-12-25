# Where players place a ball they see against the field (2026-12-25, #142)

**Result.** Runners and the third-base coach now judge how far away a ball on the ground is by where it lies on the field, as fielders have done since 2026-11-24. An outfielder who first looks after a ground ball has bounced now also has it in its true direction; before, he placed it a median 3.5 m to the side. A ball in the air off a wall is placed by the wall. Games change little: runs per team-game 4.45 → 4.44 [4.39 → 4.37].

Issue #142 is the list of what the [depth-read note](2026-11-24-depth-read.md) §7 left open. Spec: agent-models §5.1 (*The depth of a ball seen on the ground*) and §6.3 (*The ball on the ground*). Code: `live/ground_cue.rs`.

## 1. What was wrong

Measured on main `79905b3`, average fielders, 40 games.

**Runners and the coach.** After a ball has been down, a runner placed it by his direct look (agent-models §6.3) and, near a fielder, by the ball beside that fielder (#128). The median σ of where he put a rolling ball along his line of sight, on 2,052 looks (a temporary trace), by its distance from him:

| Distance | Before | After |
| --- | --- | --- |
| under 20 m | 0.7 m | 0.1 m |
| 20–40 m | 1.4 m | 0.35 m |
| 40–60 m | 2.1 m | 1.0 m |
| 60–80 m | 1.7 m | 1.4 m |
| 80 m and more | 1.1 m | 1.0 m |

Far balls change little because a fielder is mostly near them, and that read was already good.

**Outfielders with no track.** The cue of 2026-11-24 corrected the depth only. An outfielder who first looks after the first bounce, chasing the ball, more than 30 m from it (about 16,000 reads, ten a second):

| Error of his read | Before, median (90th percentile) | After |
| --- | --- | --- |
| Along his line of sight | 1.7 m (5.2 m) | 1.7 m (5.0 m) |
| To the side | 3.5 m (10 m) | 0.07 m (0.3 m) |

Nobody sees a ball on the grass ten metres to the side of where it is. This fault was not in the issue; the measurement found it.

**A ball in the air off a wall.** A wall ends every fielder's track, and there was no cue until the next bounce. The runner's σ was 1.2 m (about two looks a game).

## 2. The change

The one parameter is the σ of the angle at which a man sees the ball against the field, 3′ at grade 50, unchanged (`GROUND_DECL_SIGMA_RAD`; the cue is from [Ooi, Wu & He 2001](https://doi.org/10.1038/35102562), the size is [E]).

- **Runners and the coach** have the cue on a ball that has been down: 3′ below their eyes and to the side, from its last bounce when it is on a hop. It is weighed with their other two reads by precision. Their catch reads (the first flight) do not change.
- **To the side** the same angle counts for everybody who has the cue.
- **Off a wall**, until the ball next touches the ground: a man knows where the wall is, so 3′ of angle moves the point where the ball struck by d·3′/cos φ, φ the angle between his line of sight and straight at the wall. His velocity read runs it on from there.

No random draw is added.

## 3. The rest of the issue

| Item (depth-read note §7) | State |
| --- | --- |
| The runners' reads of a ball on the ground | Done |
| A ball off the wall in the air | Done |
| The receiver's read of a throw on the hop | Already so: a throw that comes down is a new ball that starts on the ground, and the cue covers that |
| The cue in the looks of a fielder with a track | Tried, left out (§4) |
| The doubt that a fielder's call weighs | Tried, left out (§4) |
| Eye-height bob | Tried, left out (§4) |

## 4. One part at a time

The same 12,113 major-league batted balls (Savant, 1–20 May and 1–20 June 2024, every second one, bunts left out), played by the game's fielders with a runner on first and one out (`examples/mlb_bip_replay.rs 1 1`). Each ball has the same random draws in every version, so each difference is the change's.

| Version | Batter reached | Doubles | Runner from first to third or home | Runner from first put out | Outfield pickup |
| --- | --- | --- | --- | --- | --- |
| Main | 4,305 | 462 | 1,627 | 2,753 | |
| Runners and the coach | 4,309 | 459 | 1,596 | 2,748 | same |
| Fielders, to the side | 4,309 | 463 | 1,620 | 2,765 | 0.003 s sooner |
| Off a wall (fielders) | 4,305 | 462 | 1,626 | 2,754 | same |
| The cue in a track's looks | 4,319 | 466 | 1,606 | 2,736 | 0.001 s sooner |
| The call's doubt | 4,305 | 462 | 1,627 | 2,753 | same, not one ball changes |

- **Kept:** the first three. They cost nothing and take away reads no real player has.
- **The cue in a track's looks:** a fielder with a track is already a median 0.2–0.6 m off after the bounce. With the cue he is 0.03–0.2 m off, and he gets to the ball no sooner.
- **The call's doubt:** it applies only to a catch in the air by a man with no track.
- **Eye-height bob:** the body's centre rises and falls about 7.8 cm in each step at 4.9 m/s (ten elite men, [Tsai et al. 2004](https://ojs.ub.uni-konstanz.de/cpa/article/view/1308/1229)), a σ of 2.8 cm. Added to the cue as if he did not notice it and it lasted the whole play, the most it can do, batters reach on 4,314 balls instead of 4,330 and outfielders pick balls up at the same time. A real one changes sign several times a second.
- **Runners go to third a little less** (1,596 against 1,627, 2%): with a noisy look a runner sometimes went on a ball he thought farther from the fielder than it was. The game already sends too few runners from first to third (28.7%, MLB 31.7%), so this takes away a wrong reason to go. The missing ones have another cause.

## 5. Games

The standard run, 300 games per set, seeds 0 and [1000]. Before is main with PR #810 and PR #828.

| Measure | Before | After |
| --- | --- | --- |
| Runs per team-game | 4.45 [4.39] | 4.44 [4.37] |
| Reached on balls in play | 31.1% [30.4%] | 31.1% [30.4%] |
| Ground-ball hits | .269 [.270] | .272 [.269] |
| Fly-ball hits | .113 [.104] | .110 [.106] |

All of it is inside the spread between two sets of games. No rules warnings.

`examples/ground_range_probe.rs` gives the fielders' part of §1: `-- <first seed> <games>` (10 games take 15 s).
