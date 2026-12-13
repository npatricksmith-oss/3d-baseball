# The runner's catch read carries over from look to look (2026-12-13)

Thread "Fix runner catch guess on fly balls". Main `9e6c347`. Follows the [last-moment-catches note](2026-12-13-last-moment-catches.md) (§4: the catch score swings look to look; outfield fly double-offs low).

## 1. Result

- Cause of the swings: each catch look drew the runner's read errors afresh (`runner_ball_errors`, a new `RunnerPerception` sub-index per look). His read's σ already shrinks as 1/√(1 + view/`RUNNER_READ_TAU_S`), which is the σ of an average over all his viewing, but the error itself did not carry over. So on the same ball a look could read 0.74, the next 0.16, the next 0.74 (last-moment note §2).
- Fix (`running_read_errors`, no new constant): on a ball on its first flight, his error on a new look is the error he carried, weighed by the viewing behind it (τ + view then), plus the new viewing's own draw, weighed by the viewing since, over all his viewing. Each axis stays at unit σ, so his σ and his doubts (the eight read points) are as before; only the look-to-look pattern changes. Successive looks 0.5 s apart now share 80-90% of their error.
- Score swings fall by a third to a half; calibration is unchanged (table §2).
- Outfield double-offs on liners rise 7 → 12 in 1,200 games (per runner 0.6% → 1.0%; MLB 0.97%). On flies they stay near none (1 → 0; MLB about 8 for the same games, 0.29% per runner). The fly gap is not from the swings (§3).

## 2. Before and after

`examples/catch_look_probe.rs` (new; one line per catch look, with the ball's outcome), seeds 0 and 1000 × 600 games, 0-1 out, fair balls in the air, runners on base. Liner = launch 10-25°, fly = 25°+. "Flips" = runners whose score crosses between the go (≤ 0.2), hold and tag-up (≥ 0.8) bands two or more times. Before = main `9e6c347` with the trace only.

| | Liners before | Liners after | Flies before | Flies after |
|---|---|---|---|---|
| Mean change of score, look to look | 0.118 / 0.117 | 0.096 / 0.093 | 0.072 / 0.073 | 0.046 / 0.046 |
| Changes over 0.3 | 14.2% / 13.9% | 10.0% / 9.4% | 7.1% / 6.9% | 3.0% / 3.0% |
| Runners with 2+ flips | 20.5% / 21.1% | 13.8% / 14.3% | 30.0% / 30.0% | 20.9% / 19.8% |
| Brier, first look | .171 / .155 | .171 / .155 | .072 / .080 | .073 / .079 |
| Brier, later looks | .058 / .056 | .055 / .054 | .033 / .034 | .032 / .033 |
| Doubled off, outfield catches | 7 + 0 of 1,157 | 10 + 2 of 1,157 | 1 + 0 of 3,968 | 0 + 0 of 3,977 |

Calibration (all looks, caught share by score band) is the same before and after, for example flies read 0.05-0.2 caught 19-20%, 0.2-0.5 caught 51-54%, 0.5-0.8 caught 82-84%. Some swing stays: the fielders' seen motion changes between looks, his position (and line of sight) changes, and the seen spin axis sharpens.

## 3. Why fly double-offs are rare

MLB 2024 (Retrosheet, `analysis/retrosheet/doubled_off.py`, listed per play): of the 17 runners doubled off on outfield flies with the runner not going on the pitch, 10 were from first, 5 from second, 2 from third; 11 with one out; by the scorer's depth 8 deep or extra deep (4 of them in the right-centre gap), 6 shallow, 3 unmarked.

In the sim, 100 of 1,994 outfield-caught fly runner-balls (seed set 0) had a look reading 0.2 or less (a go); none was doubled off. A fly gives him about ten looks; one that reads higher pulls him back to a hold he can get back from, and on a deep fly he has time to. With the error carried over, a misread now lasts longer but still shrinks with his viewing (the σ law), so by the catch he reads it right.

What the sim lacks is a misjudgment that does not average away. The fielders' own reads have one (`TRACK_BIAS_FRAC` 0.6 of the snapshot σ, persistent through the play; agent-models §5.1), fitted to fielders' catch rates. The runner's read has none. Adding it would make him less sure throughout and needs his doubts refitted with it; the size has no source for a runner judging another man's catch (Oudejans et al. 1996, JEP:HPP 22(4) 879-891, show that observers who do not run judge catchability worse, but give no size we can use). Not built; listed as the next lead. The gap is about 7 plays in 1,200 games.

## 4. Files

- `sim/crates/bb_game/src/live.rs`: `running_read_errors`; `SeenLook::{err, err_view}`; `ContactLook::err`; `observe_ball`; catch-look trace (`trace_catch_look`).
- `sim/crates/bb_game/src/live/runner_trace.rs`: `CatchLook`, `take_catch_looks`.
- `sim/crates/bb_game/examples/catch_look_probe.rs`.
