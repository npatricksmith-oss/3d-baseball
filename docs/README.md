# 3D Baseball design guides

Start with the [owner's decision on physical play](../PLAN.md#0-purpose). The [architecture](../PLAN.md#2-architecture) separates what runs today from what the player model still needs to do. The [roadmap](../PLAN.md#14-roadmap) shows how to verify the change on a throw to first.

## Follow one play

| Question | Guide |
| --- | --- |
| What does the player see, decide and try? | [Decisions and skills](agent-models.md) |
| How should his body move the bat, glove or ball? | [Rust player model](../PLAN.md#0-purpose) · [Throwing mechanics](baseball-throw.md) |
| How does a wide throw pull a foot off first? | [Rust first-base experiment](first-base.md) · [Play inspector](play-inspector.md) |
| What do we know about reach, joint limits and strength? | [Body research and source limitations](research/body/README.md) |
| How does the ball travel, collide or bounce? | [World physics](physics-spec.md) |
| When does control of the ball or a base touch count? | [Rules](rules-spec.md#55-tags-and-touching-bases) |
| What information survives the play? | [Recordings](data-formats.md#53-tracks) · [Statistics](stats-engine-spec.md) |
| How does the viewer show it? | [Playback](threejs-spec.md) · [Visual skeleton and equipment](player-visuals.md) · [Replay limitations](../threejs/README.md#replay-boundaries) |

## Work on the game

- **Play and manage** — [Launcher](threejs-launcher.md), [league and front office](league-spec.md), [game controls](../threejs/README.md).
- **Check a change** — [Contributor workflow](../AGENTS.md), [Rust checks](rust-testing.md), [calibration](calibration-targets.md), [performance and game comparisons](metrics-ledger.md).
- **Find current work** — [GitHub Issues](https://github.com/npatricksmith-oss/3d-baseball/issues) tracks priorities and open decisions. Dated studies and the original milestones explain earlier versions. Unreal work is paused.

## A test for any proposed design

Imagine the same fly ball with two different center fielders. One reads it early and gets his glove under it. The other takes a false step and arrives late. **Can the ball fall untouched in front of the second fielder?** Trace the difference from the read to the first step, the route, the reach and the position of the glove as the ball passes. A design that guarantees both catches before either player moves fails this test.
