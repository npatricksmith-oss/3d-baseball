# Why the fielders did what they did: five of the owner's plays, seed 58186 (2026-11-30)

> **Corrected by its [review](../reviews/2026-11-30-sonnet-fielding-diagnosis-review.md):** the one-out pivots were left out of §2's counts (about 21 double plays in 300 games, not 10), and in §1 the throw goes direct because the route test picks the quicker ball to second (through the relay man is about 0.45 s slower), not only because he is 13 m off the line.

Branch `work/fielding-diagnosis`, diagnosis only: no sim code changed. The owner saved these plays on 2026-11-30 (`saved-plays/seed58186-play{58,73,86,89,97}-*.toml`) on the swing build `821e293`, merged into main as `702faed`. All five reproduce on `702faed` fact for fact and choice for choice (`examples/trace_play.rs -- 58186 <play>`, `examples/throw_choices_play.rs -- 58186 <plays>`). On the earlier main `f9da8a3` they do not: the swing change alters the pitch sequence, though the fielding code is the same.

Code references are to `702faed`. Specs: [agent-models §5.5](../agent-models.md#55-transfer-and-throw), [§5.6](../agent-models.md#56-throw-decision), [§5.7](../agent-models.md#57-defensive-coordination).

**How the counts were made.** A throwaway worktree at `702faed` added logging hooks (no change to any decision) at the no-play return throw, the pivot man's option table, every infield throw's backups and every infielder who stops chasing. It ran 300 games, seeds 0–299, single-threaded, 71,471 pitches and 22,088 balls in play. The hook patch, the runner and the analysis script are kept under `sim/target/codex-probes/fd/` (`probe-main.patch`, `fd_count.rs`, `analyse.py`, `count300-summary.txt`); they are not in the repository. Each count below is for both teams together over 300 games.

## Ranked by how much it matters

| # | Play | What is wrong | How often (300 games) | Changes outcomes? |
|---|---|---|---|---|
| 1 | 58, 73 | With no play, the outfielder throws 60–80 m straight to second, past the relay man, who is lined up toward third | 3,055 throws over 60 m (10 a game); a runner took the next base during 317 of them (about 1 a game) | Yes: extra bases (play 73: a double became a triple) |
| 2 | 89 | The pivot man at second does not throw to first when his own estimate gives him less than a 30% chance | 47 held pivots with an estimated chance of 5–30% or more (worth about 10 double plays); 207 pivots thrown | Yes, slightly: about 10 more double plays in 300 games, while double plays are already high (12.3%, MLB 9.8%) |
| 3 | 89 | Backups on an infield throw to second with a runner on first: the pitcher stands on the mound, nobody backs up first, the right fielder is sent behind the shortstop | 784 such throws: pitcher idle until the throw on 442 (56%); nobody behind first on 376 (48%); right fielder behind second on 23 (3%) | Rarely (only a throw past its man) |
| 4 | 97 | No "run the ball in": an infielder with no play standing just beyond the infield dirt throws to second | 530 throws (1.8 a game): shortstop 219, second baseman 152, first baseman 82, third baseman 74 | No; looks wrong |
| 5 | 86 | An infielder stops dead when his read puts the ball just past his dive | 119 cases of quitting at least 0.3 s before the ball passes within 6 m of him and goes through (0.4 a game) | Rarely; looks wrong |

## 1. Plays 58 and 73: the throw past the relay man

**What happened.** Play 58, bottom of the 2nd, two out, runner on third: a ball off the left-field wall in the corner. The run scores; the left fielder takes the ball at (−45.6, 105.3) m at 5.45 s. The shortstop is the relay man, lined up toward **third**: 45 m out from the left fielder and 0.2 m off the line to third, 13.4 m off the line to second. The batter is going into second standing up (there at 7.98 s). At 6.47 s the left fielder throws **82 m on the fly and bounce straight to second**; the second baseman takes it at 9.30 s. Play 73, top of the 3rd, two out, nobody on: a ground ball past the left fielder to (−37.6, 112.2) m. The shortstop is the relay man toward third, 45.5 m out and 12.6 m off the line to second. The left fielder throws 82 m straight to second (released 7.49 s, caught 10.39 s). The batter, arriving at second at 7.97 s, sees the long throw and goes on, and has third at 11.32 s: **the throw turned a double into a triple.**

**The cause in the code.** Both are the holder's no-play branch. His option table (`holder_options`) has only the batter going to second, with no chance (play 58: runner there at 7.98 s, ball at 9.62 s; play 73: 7.98 s against 10.66 s), so no option passes `RACE_MIN_P` (`live.rs:9085`). An outfielder beyond the infield dirt then "gets the ball back to second base, the quicker way" (`live.rs:9105–9106`, `throw_race(by, 2)`). The route through a cutoff man (`live/holder.rs:55`) takes only a man lined up for second (`men_in_throw`), or failing that a man with a cutoff job for another base standing within `CUT_LINE_M` = 5 m of the line to second (`lined_in_throw(.., any_base = true)`, `live.rs:9298`, `CUT_LINE_M` at `live.rs:273`). The relay man is 13 m off that line, so there is no route through him (`via` = ∞) and the throw goes direct. The relay man lines up toward third on every deep ball (`relay_base`, `live.rs:5585`: `on(1) || deep → 3`).

**Was the cutoff man positioned right?** Yes, by the convention built (agent-models §5.7): on a ball to the corner that gets past the outfielder he lines up for third, at the relay spot (45 m from the thrower, `RELAY_OF_THROW_M`), exactly on the line. That is the standard "possible triple" alignment. What is wrong is the throw.

**Should the outfielder have hit him?** Yes, as the owner says. With no play, a real outfielder throws to the relay man in front of him. Here that is a 45 m throw, about 1.3 s, instead of 80 m and 2.8–2.9 s. The relay man then holds the runner: from short left he is about 1.3 s from third, and no runner standing on second goes.

**Proposed fix (owner's word on play 73 settles the rule).** In the no-play branch, when a man is out on a cutoff or relay job for any base, stands between the holder and the infield and is well short of the base (more than 10 m out, as `men_in_throw` already requires), the holder throws to him, not to second. He takes it as a relay (`relay_s`) and becomes the holder, with his own option table, so a runner who breaks gives him a play. The man then needs something to do with no play: at 55–60 m from home he is outside the dirt and would "return to second" in turn. With fix 4 he jogs it in; until then a short toss to second is acceptable. Spec: agent-models §5.5 "The route" and §5.7 "With no play he gets the ball to second the quicker way". Lining the relay man up again for second once the batter is seen stopping there is not needed if the throw goes to him anyway.

**How often.** In 300 games there were 6,552 no-play return throws by outfielders. Of them, 4,016 went direct to second past a man out on a cutoff for another base (3,055 of those longer than 60 m), and on 320 a runner left a base during the throw and took the next one. Direct returns with nobody out between, or with the cutoff man lined up for second (a throw through him to second, correct), numbered 2,536, with 18 such advances. A runner taking the next base was about 10% of the long throws past the relay man and under 1% of the rest. (The 320 include runners who were already on their way, as in play 73; the count does not separate them.)

## 2. Play 89: no double-play throw from second

**What happened.** Bottom of the 3rd, one out, runner on first. A ground ball up the middle; the shortstop takes it at (−8.6, 40.2) m at 2.16 s, 1.70 s after contact, and feeds the second baseman (released 2.83 s). The second baseman catches it 0.75 m from the bag at 3.11 s and touches second at 3.14 s: force out. He does not throw to first. The batter reaches first at 4.68 s (4.22 s home to first).

**The cause in the code.** At the touch his own estimate of the throw to first (`holder_options`, the pivot set-up `pivot_s` = 0.80 s at grade 50, `bb_agents/src/throwing.rs:228`) has the ball at first at 4.755 s against the runner at 4.679 s, 0.08 s late. That is Φ(−0.076/0.12) = 0.27, under `RACE_MIN_P` = 0.3 (`live.rs:906`, filtered at `live.rs:9085`). With no option over the gate and the holder inside the dirt, he holds (`live.rs:9107`). He is still drifting toward third from his crossing of the bag, so each tick his estimate falls (0.27 → 0.18 by 3.56 s). A tick before the touch the same throw read 0.375, but the force at second came first.

**What a real player does.** He turns it: a bang-bang play at first, 0.08 s by his own read, costs nothing to try with no other runner on base. The 0.3 gate stands in for the error-risk term that §5.6 describes and the game does not have. The SS's feed also matters. Fielding the ball 9.9 m from the bag and moving toward it, he took 0.67 s from glove to release (his full set-up with a turn, a little hurried). A real shortstop there flips it underhand in about 0.3–0.4 s (the owner's first comment on this play), and 0.3 s more would have made it a likely double play. The game has no flip or short toss.

**Proposed fixes.**
- (a) **A throw he has chosen stands through his set-up.** He should not drop it because his estimate drifts below 0.3 while he waits out the pivot (13 of the 93 held pivots had a chance of 0.3 or more at the touch). Not an owner's call: it removes a flip-flop no player makes. agent-models §5.6, "Re-evaluate while holding".
- (b) **Proposal (owner's call): a lower gate for a throw that risks nothing.** When the only runner left is the one the throw is for and no other runner can advance on a miss, throw if the chance is over about 0.1 rather than 0.3. The cleaner fix is the error-risk term §5.6 already names, but it is not built. agent-models §5.6.
- (c) **Proposal (owner's call): a flip/short-toss feed.** For a feed of under about 12 m, a set-up of about 0.35 s and a slower ball, instead of the full throw set-up. agent-models §5.5 set-up time; goes with TASKS §3's double-play items (the pivot model's (a) and (b)).

**How often.** 300 pivots at second with fewer than two out in 300 games: 207 thrown to first, 93 held. Of the held, 48 had under a 5% chance by his own read (correctly held), and 45 had 5–30% (15 at 5–10%, 6 at 10–20%, 11 at 20–30%) or dropped from 0.3 or more while he set up (13). The sum of their best chances is 9.7, about 10 more double plays in 300 games, or 0.03 a game. Double plays are already 12.3% against MLB's 9.8% (ledger §5); (b) and (c) push them up and should be measured together with TASKS §3's first-baseman double plays (35.9% against 21.5%).

## 3. Play 89: who backs up what

**What happened.** At the first call (0.71 s) the shortstop, left fielder and centre fielder all go for the ball; the right fielder is the only free outfielder. The table sends him **behind the fielder** (from (44, 77) to (−16, 73), a 60 m run across the outfield). Nobody is left for **behind second**, and the catcher stays home, so nobody backs up **first**. The pitcher has no job (Idle) and stands on the mound until the shortstop's throw (2.83 s). Then `back_up_throw` sends the nearest free man, the pitcher, behind second on the throw's line, to (13, 41). The owner: the right fielder should come straight in behind second (the throw from the shortstop goes toward right field), and the pitcher should back up first.

**The cause in the code.** `backup_job` (`live.rs:6597`):
- Behind the fielder goes to the nearest free outfielder first (`live.rs:6603`). Outfielders charging the grounder are not free, so the one left is used here.
- The infield table is behind first `[C, RF]` (`live.rs:6634`) and behind second with a runner on first `[CF, far side]` (`live.rs:6636`). The pitcher is in neither list.
- At the release, `back_up_throw` (`live.rs:6672`) hands the throw's backup to whoever is nearest and free: here the pitcher.

**Proposed fix.** On an infield ball:
- An outfielder already going for the ball is the man behind the fielder; no other outfielder is sent there.
- Behind second: the far-side outfielder first (the right fielder on a ball to the left side, the left fielder on a ball to the right side), then the centre fielder.
- Behind first, with a runner on first and the catcher at home: the pitcher. With the bases empty the catcher keeps the job.
- Each man gets his job at the first call, so the pitcher does not stand and wait.

The owner's comments on play 89 give the assignments. The table in agent-models §5.7 ("Backups", the "Infield" row) changes with it.

**How often.** 784 infield throws to second with a runner on first in 300 games. Before the throw the pitcher was idle on 442 (56%), chasing on 113, backing up on 145 and covering first on 75. Behind first: nobody on 376 (48%), the right fielder on 406. Behind second: the pitcher on 338 (43%), the left fielder on 256, the centre fielder on 70, the right fielder on 23 (3%). (A man listed behind second on a ball to the right side, the left fielder, is the far-side man and right.)

## 4. Play 97: no "run it in"

**What happened.** Top of the 4th, one out, nobody on. A slow roller to the right side stops at (20.3, 44.3) m; the second baseman picks it up at 4.58 s. The batter is on first at 4.66 s (an infield hit). With nobody else on and no play, the second baseman throws 21 m to the shortstop at second (5.16 s).

**The cause in the code.** The game has no "no play, walk the ball in" action. A holder with no play who stands at or beyond `INFIELD_R` (47.4 m, the edge of the dirt) throws to second (`live.rs:9105`); one inside it stands where he is. The play ends only when the holder is inside the dirt and every runner has stopped (`settled`, `live.rs:9475–9484`). The second baseman was at 48.9 m, 1.5 m onto the grass, so he threw. Two metres closer he would have stood still holding the ball, which is also not what the owner describes. (This also explains TASKS's untraced "infield hits with no throw rose 257 → 338": the holders inside 47.4 m who stand and end the play.)

**Proposed fix (owner's call on the details).** A new no-play action for an infielder, or any holder within about 55 m [E] of home: he jogs the ball toward the mound at a jog [E]. He re-reads his option table every tick as now, so a runner who breaks gives him a play, and the play ends by the existing `settled` rule once he is inside the dirt. Handing it to the pitcher is optional. Outfielders keep the throw in (to the cutoff man, fix 1). The relay man of fix 1 also needs this. Spec: agent-models §5.6 (a third no-play outcome beside "return" and "hold") and §5.7.

**How often.** 530 no-play throws by infielders in 300 games (1.8 a game): shortstop 219, second baseman 152, first baseman 82, third baseman 74, catcher 1, pitcher 2. None let a runner advance.

## 5. Play 86: the second baseman gives up

**What happened.** Bottom of the 3rd, one out, nobody on. A hard ground ball through the right side, first bounce at (15.6, 33.0) m at 1.38 s, about 27 m/s along the ground. The second baseman starts at (15, 43). The ball passes 6.0 m from him, nearest at about 1.64 s.
- **First call (0.69 s, 0.25 s after contact).** His read has the first bounce 3 m deeper, at (16.0, 38.7), so he thinks he takes it on the short hop at (17, 41) at 1.60 s. He goes.
- **His jump went the wrong way.** His pre-contact jump had already moved him the wrong way (−3.2, +1.1, toward second; agent-models §5.10).
- **Re-read (0.91 s).** The bounce is now at (16.7, 35.8). No standing or diving intercept remains before the ball is in the outfield (`scan_from`, `live.rs:4354`, dive reach `dive_extra` = 1.2 m past standing reach). His best is (54, 100) at 10.45 s.
- **He stops (0.99 s).** The right fielder, known to be going, gets there first (`decide`, `live.rs:4886`). He stops where he stands, then goes out as the cutoff man to second.

**Is that what a real player does?** By the game's physics he could not get there: he needed about 4 m more in the 0.65 s left, and the movement law gives him about 2 m. But a real second baseman does not stop dead with the ball going by 6 m to his glove side: he goes hard at it and dives, or at least takes his steps toward it, and only then peels off. The decision is right; the look is wrong.

**Proposed fix (owner's call).** "Keep after it" for an infielder:
- **When.** The ball is on the ground and still coming toward his line. His dive falls short by under about 2 m [E]. He has no more urgent job (no force base to take).
- **What he does.** He keeps running at the ball's line and dives as it passes; the dive's chance of a glove on it is low but real.
- **What it costs.** He reaches his cutoff spot later.

A separate, smaller point: his jump went the wrong way (§5.10, the swing read), worth a look in the anticipation work. Spec: agent-models §5.2–§5.3 and the dive rules of §5.4. The infield counterpart of the outfielder's ground-ball dive.

**How often.** In 300 games an infielder stopped chasing, with nobody's call heard, on 3,258 balls. On 256 of them the ball then went through to an outfielder after passing within 6 m of him (112 within 4 m, 66 within 3 m), most of them as it went by. Like play 86, stopping at least 0.3 s before the ball passed (time he could have spent going at it): 119 (0.4 a game), 56 of them within 0.6 s of contact. Only 10 of the 119 passed within 4 m, so the outcome rarely changes.

## What is waiting on the owner

- Fix 1 (hit the cutoff man with no play): the owner's comment on play 73 decides it. The relay man's next step depends on fix 4.
- Fix 2 (b), the lower gate for a pivot throw that risks nothing, and (c), the flip feed: proposals.
- Fix 3: the owner's comments give the assignments; it changes the backup table in §5.7.
- Fix 4: a jog-in action; proposal for the distance and who uses it.
- Fix 5: "keep after it" for infielders. *Ruled and built 2026-12-22 (#158): [note](2026-12-22-keep-after-it.md).*
