# Review: a tag at home takes 0.55 s (owner Q86, PLAN D26)

Reviewer: Opus, independent cloud thread (wrote none of the change). Branch `claude/project-thread-i58wct`, commits `6f7a5c7..dfaf0b4` (brief written at `3c85993`; `dfaf0b4` came during the review and fixes P1-1). Brief: `REVIEW-home-tag.md`.

## Summary

The change does what Q86 asks. The world and every belief that times a race home add the same 0.30 s, no new randomness enters, and `bb_agents` is not touched. On a seed set the author did not use, the mechanism holds: second to home rises a lot and first to third does not move. On that seed set, second to home goes 4 points over MLB, so the size of the effect depends on the seed set. The doubles explanation (note §5) holds on my probe. At `3c85993`, six `bb_game` tests failed. `dfaf0b4` fixes them, and the test shifts keep what each test checks.

## Findings

### P1-1. Six tests failed on the reviewed commit (fixed in `dfaf0b4`)

At `3c85993`, `cargo test --workspace` stopped in `bb_game` with 6 failures in 321 tests: `a_tag_at_home_takes_longer_than_a_tag_at_third` ("at third inf s"), `a_runner_past_his_forced_base_races_the_tag`, `a_tag_needs_its_time`, `a_trailing_runner_expects_the_throw_to_go_to_the_play_ahead`, `with_one_out_the_holder_cuts_down_the_lead_runner`, `with_two_out_the_runner_from_second_is_sent_unless_clearly_beaten`. `a_runner_past_his_forced_base_races_the_tag` passes on `f1b8922`. The new test failed because the fixture never puts the runner out: a probe showed that the world emits `TagContact` at the correct time (0.250 s at third, 0.550 s at home), but `r.out` stays false.

`dfaf0b4`: `cargo test -p bb_game --no-fail-fast` gives 395 passed, 0 failed (all `bb_game` targets, examples built). I did not run the other crates at `dfaf0b4`; the author's full run was in progress.

Do the test shifts in `dfaf0b4` keep what each test checks? Yes:
- `a_runner_past_his_forced_base_races_the_tag`: now expects `typical_tag_s + HOME_TAG_EXTRA_S` for the race from third to home, and `typical_tag_s` elsewhere. That is the rule of D26.
- `tag_at_home` / `a_tag_needs_its_time`: the catcher's total tag stays 0.0 s and 0.3 s, so the hand calculation (last metre in 1/8 s) stays true. But `tag_at_home(0.0)` sets `tag_apply_s` to −0.30 s. That value is not physical. It works only because the world adds the two terms. See P3-4.
- `with_one_out_the_holder_cuts_down_the_lead_runner`: the runner from third moves from 8 m to 10.5 m out. At 7 m/s, 2.4 m is 0.34 s, so he is still a sure out against ball and tag, as the comment says.
- `with_two_out_..._sent_unless_clearly_beaten` (depth + extra) and `a_trailing_runner_expects_...` (place 0.4 + extra): each moves the runner by the extra, so his race against ball and tag is the same as before. Both still check the decision they claim to check.
- `a_tag_at_home_takes_longer_than_a_tag_at_third` now reads the first `TagContact`. It checks the world's tag time against the ruling (0.25 s at a bag, 0.55 s at home). It uses the constant, but it compares two bases, so it is not only a restatement. It does not check that beliefs agree with the world; the `race_tag_s` assertion covers one belief.

### P2-1. On seeds 1000–1299, second to home overshoots MLB; the ledger shows only seed 0

`runner_timing 300 1000` (my probe build; base `f1b8922` against the branch at `3c85993`; the sim code is the same as at `dfaf0b4`):

| | Before | After | MLB |
|---|---:|---:|---:|
| First to third on a single | 31.3% (360/1149) | 32.1% (373/1161) | 31.7% |
| Second to home on a single | 55.5% (320/577) | **65.6%** (383/584) | 61.7% |
| Corners sent, two out (LF / RF) | 74 / 73% | 92 / 82% | 91 / 93% |
| Corners sent, 0–1 out (LF / RF) | 50 / 39% | 56 / 51% | 52 / 56% |
| Center sent, two out / 0–1 out | 95 / 69% | 100 / 76% | 96 / 63% |
| First to home on a double | 52.1% (149/286) | 62.0% (184/297) | 38% |

The note's claim holds: time added only at home lifts second to home (+10 points here, +6.5 on seed 0) and leaves first to third (+0.8, within noise). But the seed 0 baseline (52.2%) and this one (55.5%) differ by 3 points. With the change, this set is 4 points over MLB, and center field with 0–1 out is 13 points over. Thus "closes most of second to home" is true on seed 0 only. On seed 1000 it overshoots. Recommendation: put the seed-1000 `runner_timing` numbers in the ledger row and the note §5, and give the result as "between 59% and 66% by seed set (MLB 61.7%)". No change to the value is needed: the mean of the two sets (62%) is on MLB.

### P3-1. The world adds the extra by the runner's goal, not by where the tag is

The world uses `r.goal == 4`. The beliefs use "the base raced for is 4". Thus, in principle, a runner going home and tagged near third (a grounder to the third baseman) gets the slow home tag, and a runner who turns back to third near the plate gets the quick one. My probe (seeds 1000–1299) found 13 tag chances inside the extra window. All 13 were within 5 m of home (11 by the catcher, 2 by the pitcher covering). 8 of the 13 runners were not tagged. No case was away from home, and no goal flip happened inside the window. The 13 tags of runners past third with goal 3 were all at third (runner 1.1 m past the bag, tagged by the third baseman or shortstop), and they correctly got no extra. So, today it does not matter. If it is to be exact, the extra can depend on where the tagger is (near the plate) and not on the runner's goal. Otherwise, add one line to agent-models §6.4 that says the extra goes by the runner's goal.

### P3-2. The test helper `quickest_home_with_tag` omits the extra

Its doc says "the world's quickest the ball can be at home with the tag on", but it adds only `tag_apply_s`. Now this is 0.3 s quick. Both tests that use it still pass with the extra added (probe): the runner who scores still wins by 0.74 s (`ball > mine + 0.2`), and the runner who stays is still beaten with the 0.5 s allowance by 0.49 s and 1.12 s. Recommendation: add `HOME_TAG_EXTRA_S` to the helper, and remove it in `a_runner_reads_a_throw_to_the_relay_man_...`, which subtracts the tag.

### P3-3. The one quote for a tag time is for a tag at home

D26 and agent-models §6.4 say "No measurement of a catcher's receive-and-tag was found". That is true, but the only quoted value, 0.25 s (low confidence, tag-up note §3 and §4), is a catcher's tag at home. The change sets home to 0.55 s and keeps 0.25 s at the bases, where there is no quote at all. This is a reasonable decision on outcome rates. The docs must say that it goes against the one (unverified) quote. Add one sentence to §6.4 and to the note §2.

### P3-4. A probe and a negative attribute are committed

- `sim/crates/bb_game/examples/zz_doubles.rs` (added in `dfaf0b4`) is a temporary probe. It has no doc header, does not follow the repo's format, and it has a dead `let _=base_pos(1);`. Remove it before the merge, or rename it, document it and run `cargo fmt` on it.
- `tag_at_home(tag_s)` sets `tag_apply_s = tag_s − 0.30`, which is −0.30 s for `tag_s` = 0. Prefer a fixture that sets the total some other way, or a comment that says the negative value is only for the test.

### P3-5. No tag in the outfielder's planned base (not changed; for the record)

`outfield_round_base` compares the runner with the ball at the base and has no tag at any base. It did not have one before the change, so the change keeps it consistent. With 0.55 s at home, the outfielder now plans for home a little more often than the race allows. Leave it as it is; consider it if the outfield throws home get a review.

## Answers to the brief

1. **World and beliefs agree?** Yes, at every site that times a tag at home: the world tag (`holder_act`), `race_tag_s`, tag-up worth and hopeless checks, the relook margins, `with_expected_play`, the throw effort, and the holder's carry and throw options (`holder.rs`). Forces correctly get no extra (`race_tag_s` returns 0 on a force home; the holder's `force` branch gives 0). The batter-runner (goal 1) is not affected. `outfield_round_base` has no tag (P3-5). The one difference (goal against place) is P3-1. The test helper is P3-2.
2. **Determinism and invariants.** No new RNG draw and no change in draw order. The extra is a constant (league knowledge). `bb_agents` is not in the diff. D1 holds.
3. **The headline mechanism.** It holds on seeds 1000–1299. The size is seed-dependent (P2-1).
4. **Doubles (note §5).** Confirmed on seeds 1000–1299. On scorer's doubles with a runner on first: 71% (203/286) before and 72% (214/297) after were fielded 95 m or more from home. Throws caught at home: 6 before, 3 after. The rise in runners scored (149 → 184) is almost all on the deep balls (136 → 163), with no throw home. Singles with a runner on first: 267 of 1149 were fielded 95 m or more out, and 429 at 80–95 m, so many balls at the wall are still singles. Runners from first scored on a single 22 → 38. The home tag changed no race that had a throw home in any measurable way: on the doubles, 3 of 6 runners with a throw home scored before, and 1 of 3 after.
5. **Tests.** See P1-1 (fixed) and P3-2.
6. **Docs.** P2-1 (ledger and note: only seed 0), P3-1 (§6.4: the extra goes by goal), P3-3 (the 0.25 s quote is for home). I found no other stale line in agent-models §6.3–§6.4. The ledger §1 line agrees with the row.

## Verification

- `cargo test --workspace` at `3c85993`: `bb_game` lib 315 passed, 6 failed (list in P1-1). Cargo stopped there.
- `cargo test -p bb_game --no-fail-fast` at `dfaf0b4` (after `touch` of `live.rs`): 395 passed, 0 failed.
- `cargo test -p bb_game --lib races_the_tag` at `f1b8922`: passes.
- `runner_timing 300 1000`, release, `f1b8922` and the branch, each with a temporary `PROBE1B` print (runner on first on a single or double: depth of the first catch, scored, out, a catch within 6 m of home after the first). The branch build also printed every in-reach tag tick on a runner with goal 4 (in the extra window, and when it lands) in `holder_act`. Prints only; the seed-0 digest check in `runner_timing` passed.
- Test probe (not committed): `quickest_home_with_tag` with the extra, margins printed in the two held-on-third tests.
- No source, test, spec or TASKS file was changed on the branch. Probes were in separate worktrees.

## Resolution

Author thread, 2026-12-01. Fixed on `claude/project-thread-i58wct` before the merge.

- **P1-1:** fixed in `dfaf0b4` (the review checked it). Full `cargo test --workspace --no-fail-fast` on `dfaf0b4`: 595 passed, 0 failed, 4 ignored.
- **P2-1:** fixed. The seed-1000 `runner_timing` figures are in the ledger row, the ledger §1 line and the note §5, and the result is given as "59–66% by seed set". The value stays 0.30 s, as the owner ruled; the spread is seed noise around MLB.
- **P3-1:** documented in agent-models §6.4 (by heading in the world, by base in the beliefs; none seen differing). Not changed.
- **P3-2:** fixed: `quickest_home_with_tag` adds `HOME_TAG_EXTRA_S`, and the relay test that subtracts the tag subtracts it too. The three tests that use it pass.
- **P3-3:** fixed: agent-models §6.4 and the note §2 say the change goes against the one quote (0.25 s for a catcher at home).
- **P3-4:** fixed: `zz_doubles.rs` removed; the `tag_at_home` comment says the −0.30 s is only for that fixture.
- **P3-5:** deferred (no change made it worse; noted in TASKS with the outfield-throw items). Done 2026-12-25 (#156, PR #815).
- No re-review: the fixes are tests, comments and docs, all covered by tests.
