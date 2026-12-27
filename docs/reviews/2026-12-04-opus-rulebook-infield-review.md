# Review: the rule-book infield and the rolling law at surface edges

Reviewer: Opus, a separate cloud thread that wrote none of the change. Date 2026-12-04. Read-only: no game code changed, nothing committed on the branch.

Range: branch `claude/project-thread-3kgz8s`, `3c1736b..d40e16f` (main is `3c1736b`). This includes the rolling-law switch from `claude/project-thread-4dvwhr` (merged in at `c0284ce`, `17c1195`), which had no review before. Brief: `REVIEW-rulebook-infield.md`.

## Result

The change is mostly correct and keeps the invariants. One P2 item breaks the rule the change sets out to follow: between home and first, the dirt still goes 3 ft into fair ground, but OBR 2.01(b) says the grass line there is 18 to 24 in from the line. The spec text says 2 ft, and the code has a 2-ft constant, but the 3-ft base path covers it, so the constant does nothing. The test does not look at the band where the two differ. There is a second P2 item: agent-models §5.1 still says that the world keeps a roll's first surface and that the edge switch "is not built". There are also some P3 items. Nothing here needs an owner ruling.

- **Rules kept.** All new math goes through `bb_math::m` (`m::exp`, `m::ln`, `m::hypot`). No new random draws. No `HashMap`. `DRAG_GRASS`, `ROLL_PROBE_M` and the layout values are named constants. The fielder's use of the surface map is not a leak: the layout of dirt and grass is a fixed fact of the park that a fielder can see, and the law he uses (μ_r·g by surface) was already the world's law before this change (agent-models §5.1). What he can still get wrong, he learns as â, as before.
- **Claims checked.** The standard run on `3c1736b` and `d40e16f` (both seed sets, cloud, `--no-default-features` build) gives the ledger's numbers to the last digit: runs 2.80 → 2.70 [2.62 → 2.73], GB hit .245 → .231 [.230 → .223].
- **Run-to-run noise.** Runs: the two seed sets move in opposite directions, and the pooled mean is 2.71 → 2.715. That is no change. GB hit: both seed sets fall, pooled .2375 → .227 (−0.0105). The binomial error of one set of about 9,000 ground balls is about .004, so the fall is about 2.4 times its error. It is probably a real, small fall, and it is in the direction the physics expects: a grounder that crosses the infield grass (μ_r 0.28, not 0.22) is slower, so the infielders get to more of them. The ledger calls the whole change "within run-to-run noise". That is true for runs, but not quite for ground-ball hits. GB hit is now about 1 point further below MLB's .24. See P3-1.
- **Speed.** Wall time for 300 games, run one after the other on an idle 4-CPU machine: seed 0 86.9 → 90.1 s (+4%), seed 1000 83.5 → 91.6 s (+10%). The laptop's 85.8 → 125.1 s was machine noise. A real cost of about 4–10% remains. One `roll_from` call takes about 24 µs (it was about 1 µs before), because each segment now samples the path at least 64 times for the wall and at least 64 times for the surface edge.
- **Tests.** `cargo test --workspace` on `d40e16f`: 611 passed, 1 failed, 4 ignored. The failure is `live::tests::the_typical_spin_belief_follows_the_contact_model`, as the brief says (see "Item 5" below).

## Findings

### P2-1. Home to first: the dirt goes 3 ft into fair ground, but OBR 2.01(b) says 18–24 in

OBR 2.01(b) (2025 PDF p. 2-3): "The grass line of the infield dirt in fair territory along the first base line between home and first base shall be no less than 18 inches and no more than 24 inches from the first base line." This is one of the only two grass lines that the rule makes mandatory.

`Field::dirt_at` makes every base path 3 ft each side of its line (`PATH_HALF_M`), and it returns dirt for the path before it looks at the inner grass. So the inner grass line `w > GRASS_IN_1B_M` (2 ft) never takes effect: from 2 ft to 3 ft inside the home-to-first line, the sim has dirt where the rule says grass. Probe (`dirt_at` at 45 ft up the line): 1.0, 1.5, 2.0, 2.5 and 2.9 ft inside are all dirt; 3.1 ft is grass. The spec (physics-spec §9.1 "Reference layout") and the `GRASS_IN_1B_M` comment both say 2 ft, so the code does not do what the spec says.

The test `infield_surfaces_follow_the_rule_book` does not find this. It checks 2.5 ft on the foul side (dirt, correct) and 3.5 ft inside (grass), but no point from 2 to 3 ft inside.

Effect on games: small (a band 1 ft wide along 90 ft of line; bunts and slow rollers down the first-base line). But the change is called rule-book conformity, and this is the one rule line about the infield that is mandatory apart from the 95-ft arc.

Fix: on the home-to-first path, allow the fair side only to `GRASS_IN_1B_M` (the home circle and the cut about first stay dirt). For example, replace `w.abs() <= PATH_HALF_M && on(u)` with `(-PATH_HALF_M..=GRASS_IN_1B_M).contains(&w) && on(u)`. Add `!line1b(45.0, 2.5)` to the test (2.5 ft inside: grass, from the rule's 24-in maximum). The client draws this band as dirt too (`BbPark.cpp`, `PathHalf` on all four lines); change it there also, when a laptop session can build the client.

### P2-2. agent-models §5.1 still describes the old rolling law

agent-models §5.1, "Rolling" (line 446 on the branch), says: the fielder's estimate rolls "set where he believes it began to roll: slowing at μ_r·g of the surface there, or, if it would roll into the wall, at the even rate that stops it there. (The world keeps a roll's first surface for the whole roll; physics-spec §9.2's switch at the dirt–grass edge is not built.)" The branch changes both halves: the world now switches law at each edge, and the fielder's filter step (`Track::roll_to`) now uses the surface under his estimate and does not foresee the wall stop. The same paragraph also says that an earlier version "with the surface under his estimate" failed (error²/σ² 13 at 2 s). That failure was because the world kept the first surface. It no longer does, so the note should say why the same idea now works. The `track_gate` paragraph (line 448) also gives "the surface the world kept" as a cause of let-goes.

AGENTS.md invariant 7: the spec changes in the same change as the code. Fix: rewrite the paragraph for the new law. If the let-go counts (801 in games 0–199) are quoted as current, measure them again, because they may change.

### P3-1. Ground-ball hits fell by about 1 point, and the ledger calls it noise

See "Run-to-run noise" above. Write in the ledger row that GB hit fell in both seed sets (pooled −0.010, about 2.4 binomial errors), that the cause is probably the grass on the diamond (slower grounders), and that it moves GB hit away from MLB's .24.

### P3-2. The fielder's filter and his read disagree about a ball that rolls into the wall

`roll_to` (the filter step) no longer foresees the wall stop; the doc comment says so. But `fly_estimate` (his read) calls `roll_from`, which still stops the ball at the wall with an even extra slowing. The world also uses that even extra slowing over the last segment. So on a ball that rolls to the wall, the filter sees a ball that slows more than its law, and learns a negative â along the roll. The read then applies that â on top of the wall stop in `roll_from`. That counts the wall twice, and the read can put the ball at rest short of the wall. Before the change, the filter and the read both used the wall-adjusted slowing, so they agreed. I did not measure how often this happens or how far off the read is. Suggest: a probe of reads on balls that roll to the wall (for example the gap doubles in seeds 0–99), before and after. If it matters, let the filter step use the same wall-adjusted law as the read.

### P3-3. A surface edge inside a finite-difference step can make the filter's speed doubt jump

`roll_to` builds its Jacobian by central differences with a 1e-4 m step in position, over a 0.1 s step (`AGENT_DT`). If the estimate is within 1e-4 m of a dirt–grass edge, the plus and minus states roll on different surfaces. The speed change differs by (0.28 − 0.22)·g·0.1 ≈ 0.06 m/s, so the Jacobian gets d(speed)/d(position) ≈ 300 /s. With a position variance of 0.01 m², the speed variance then grows by about 900 (m/s)² for that step. A step lands this close to an edge only about once in 10,000 crossings, and the next look corrects it, so it is rare. Suggest: evaluate the surface once at the unperturbed state for all perturbed rolls in a step.

### P3-4. The sampling comment and the 16-segment cap

- `first_exit` samples at equal steps of time, not of path. With constant slowing the first steps are 2 × `ROLL_PROBE_M` = 0.6 m of path, not 0.3 m. That is still less than a base path's 1.83 m, so a full crossing cannot be missed. Probe (18,832 rolls over the infield, 3–38 m/s, all directions; each compared with a 0.2 ms march with the surface under the ball): the largest difference in the resting point is 7 cm. Fix the comment ("at most twice `ROLL_PROBE_M`").
- The loop stops after 16 segments with no rest segment, so a ball still moving at the 16th edge would freeze. In the probe the most segments were 11 (one roll), and none reached 16. Suggest: after the loop, push a final roll on the last surface to rest, so that the path always ends at rest.
- The wall branch with drag: the bisection finds the constant extra slowing that stops the ball at the wall under `decel + drag·v`. I checked the bounds: with drag the reach is less than v²/2a, so `hi2` is a valid upper bound. It is correct, and drag is 0 now in any case.

### P3-5. `DRAG_GRASS` refers to a spec section that does not have it

`Surface::drag` and `DRAG_GRASS` say "physics-spec §9.2", but §9.2 does not name a speed-dependent rolling drag. It is off (0), so this changes nothing in a game. Add one line to §9.2 (the form μ_r·g + drag·v, the parameter, off, and the reason, from note §7), or point the comments to the note.

### P3-6. Foul ground at first and third: the sim and the client differ

The sim makes a full 13-ft dirt circle about first and third, so dirt goes up to 13 ft into foul ground there. The client (`BbPark.cpp`) draws dirt in foul ground only to 3 ft past the line (the path), and only inside the 95-ft arc. Diagram 1 shows the 13-ft cut only on the inner side. The rule leaves this to the club, so neither is wrong, but the ground a fielder sees and the ground the ball rolls on should be the same. Pick one, and make both the same. Also: the client draws its whole layout from its own constants and uses `dirt_radius_m` only to save and load plays (`BbSavePlay.cpp`). So the meaning change in the FFI is safe. The client's layout matches the sim's elsewhere (home circle at 8.5 in, mound at 59 ft, arc about 60.75 ft, cuts about the bag corners).

### P3-7. The out-of-play test now depends on one seed in 3,000

`a_ball_gone_out_of_play_short_of_the_bag_does_not_pass_it` now scans 3,000 seeds at 40 m/s, and the case occurs on one of them. Any later change to the bounce noise or the ground can take that one seed away, and then the test fails for a reason that has nothing to do with what it checks. Suggest: set the ball (speed, angle, bounce tilt) so that the case happens without a seed search, or assert that the case is found and print how many seeds gave it, so that the next person sees that the test has become fragile.

## Items in the brief

1. **Layout against Diagram 1.** u (along the first-base line) and w (along the third-base line) are correct for the sim frame (+X toward first). The base-cut centers are the bag corners at (±63.64 ft, 63.64 ft) and (0, 127.28 ft), the same as `base_pos`. The home circle center at 8.5 in is the middle of the plate (17 in deep). The mound at 59 ft with a 9-ft radius, and the arc of 95 ft about 60.75 ft, match Diagrams 1 and 3 and OBR 2.01(a). The 1B line is the line that gets the 18–24 in, but the code does not apply it (P2-1). Foul ground behind and around home: the rule says nothing, and Diagram 1 shows only the 26-ft circle. Grass there is a fair choice. The test is independent of the constants: its points come from the rule book's feet (for example, the arc meets the foul line at about 127.7 ft, which I worked out separately), but it misses the P2-1 band.
2. **Rolling law.** A narrow strip cannot be missed (P3-4). The 16-segment cap was not reached (P3-4). The wall branch is correct with drag (P3-4). Belief: no leak (Result). Cost: 4–10% (Result).
3. **FFI.** Safe; the client does not draw from `dirt_radius_m` (P3-6).
4. **Re-pinned tests.**
   - Cut tables 0.02 → 0.03 s (home) and 0.04 s (relay): the test still rejects the plain table (its error is 0.038 s or more, above 0.03). The relay bound has less room, but the plain throw does not reach at all, so the test keeps its point. Acceptable.
   - Out-of-play bouncer: keeps its point but is fragile (P3-7).
   - `throw_choices` seed 9 play 9 at 2°: this changes only the premise (the center fielder fields it), and the test asserts the premise. Seed 51001 play 66 margin > 0.25 s (it is 0.29): it still checks "a force with time to spare". Acceptable.
5. **Spin-belief test.** It fails on the carry-miss check, not the spin check: "LA 25°, 85 mph (n 58): the belief carries +3.14 m against the truth" (bound 3.0 m). The test takes the first flight of each batted ball in games 100–147. The first flight is set at contact, and this branch does not change contact or flight. It changes only what happens on the ground. So the change can move the test only by changing which balls are hit (different outs and hits change later at-bats). That is sample movement: a median of 58 balls that moves 0.14 m past a 3-m bound. It is not a surface effect. The test is now fragile on both main and the branch. Suggest: make the bound or the sample larger (more games), rather than re-pin to this sample.

## What I did not check

- The method in note §11 (MLB fielding depth at the same launch angle, and timed grounders). It was low priority, and no code depends on it.
- The `runner_timing` claim (first to third 22.0% → 23.3%, 600 games). I did not run it.
- How the game looks. The cloud has no Unreal Engine.

## Verification

- Full tests on `d40e16f` (worktree, cloud, 4 CPUs): `cargo test --workspace` (stopped at the failing `bb_game` lib binary: 332 passed, 1 failed, 4 ignored), then `cargo test --workspace --no-fail-fast --exclude bb_game --exclude bb_agents --exclude bb_cli --exclude bb_ffi` and `cargo test -p bb_game --test '*'`. In all: 611 passed, 1 failed, 4 ignored.
- Standard run: `sim-cli games --n 300 --seed {0,1000}` on `3c1736b` and `d40e16f`, built with `--no-default-features` in separate target dirs, run one after the other with nothing else running.
- Probe (a separate crate on `bb_physics`, not committed): `dirt_at` along the home-to-first line; 18,832 rolls from a grid over the infield, compared with a 0.2 ms march; segment counts; time per `roll_from` call.
- Rule text: 2025 OBR PDF (https://mktg.mlbstatic.com/mlb/official-information/2025-official-baseball-rules.pdf), Rule 2.01 (pp. 2-3) and Appendix 1 Diagram 1 (PDF page 172), read as an image at 300 dpi.

## Resolution

Coordinator thread, 2026-12-04 (branch `claude/project-thread-3kgz8s`).

- **P2-1 fixed.** Home to first: the fair side of the path stops at `GRASS_IN_1B_M` (2 ft), as OBR 2.01(b) says. Test points added at 1.4 ft (dirt), 2.1 and 2.5 ft (grass) inside the line. The client still draws 3 ft there (laptop-only; with P3-6).
- **P2-2 fixed.** agent-models §5.1 "Rolling" rewritten for the law that changes at each edge (filter step: surface under his estimate, no wall stop; read: `roll_from`), the "built first" note says why the old failure no longer applies, the gate's causes updated, and the let-go counts marked as measured before this change.
- **P3-1 fixed.** Ledger row says GB hit fell in both seed sets (pooled −0.010, ~2.4 errors), probably real, away from MLB.
- **P3-4 fixed.** Sampling comment corrected; after the 16-segment cap the roll ends at rest on the last surface.
- **P3-5 fixed.** physics-spec §9.2 names the rolling drag (form, parameter, off, why) and the built edge switch.
- **P3-7 partly.** The test prints how many seeds give the case and its comment says what to do if none does. Setting the ball without a seed search: deferred.
- **Deferred (TASKS §5):** P3-2 (filter vs read at the wall: measure first), P3-3 (edge inside the Jacobian step; rare), P3-6 (foul-ground cuts at first and third, sim vs client; client needs the laptop).
- **The deferred points, closed 2026-12-27 (#174):** P3-2 is gone, because a ball that rolls to the wall now comes off it in the world and in his read (2026-12-09). P3-3 is fixed: the ground is read once for each step. P3-6 is gone for the Three.js game: the dirt circles at first and third now end at the foul line in the world (`Field::dirt_at`) and in the picture (`threejs/field.js`). P3-7 is fixed: one seed in 40 gives the case. The spin-belief test uses the median's 99% interval.
- **Item 5 (spin-belief test):** not changed here; the batter thread finds it passes on its branch (1784 vs 1955). Refit the table after the batter merge or add seeds: owner's choice.
- Re-review skipped: small, test-covered fixes (CLAUDE.md "Pace").
