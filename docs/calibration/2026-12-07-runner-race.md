# The runner's race from a lead: break, speed-up and lead against Statcast (2026-12-07)

Branch `claude/project-thread-8o3w1n` from main `edeb66a`. Task: the next step of the [hurried-release note](2026-12-07-hurried-release.md) §5 (review P2-3): a runner on second is put out at third on 7% of hard ground balls to the first baseman (MLB 2024 0.3%), and the review asked whether his break from the shuffle or his speed-up is too slow. Also: a forced runner from first is put out at second on 41% of infield ground balls (MLB 49.6%). **No game change in this note.**

## 1. Result

- **Speed-up from rest is right.** Statcast's 2024 90-ft running splits (533 players) against the sim's runner at the same top speed: equal within 0.05 s at every mark from 5 ft to 90 ft (§2). `LEAGUE_TAU_S` 0.76 s stays; the 2026-11-15 note's "refit τ to the 90-ft splits" is done and needs no change.
- **The break is not late.** On ground balls with a runner on second (0–1 out, first open), the sim's runner turns from the shuffle into his run a median 0.30 s after contact on balls to the first baseman, 0.28–0.43 s by fielder (§3). The one traced play the review used (seed 79 play 325) is not typical. 0.25 s is the infielders' own reaction; a quicker break has no source.
- **The lead is close.** Statcast 2024 lead distances: the sim's mean lead at the release is 0.5 ft short off first and 0.7 ft short off second; its mean primary lead is 0.9 and 1.2 ft long; the two together put him 0.1–0.2 m short at the release (§4). Worth about 0.02 s in the race to third. Not changed.
- **So the 7% is on the throw side**, not the runner's: the first baseman's catch, turn and throw across, or his choice to throw there (§5).
- **The force at second is a two-out throw choice.** With 0–1 out the sim puts the forced runner from first out at second on 66.7% of infield ground balls, MLB 66.1%. With two out, 5.9% against MLB 23.5%: the sim's fielders take the batter at first where MLB fielders take the force at second (shortstop 9% vs 48%, third baseman 0% vs 27%). That is the whole 41% vs 49.6% gap (§6).

## 2. Speed-up from rest: Statcast 90-ft splits

`analysis/statcast/runner_start_and_leads.py` (Savant leaderboards read 2026-12-07). The 90-ft splits clock starts at the batter's first move toward first, not at contact: the split-90 time is about 0.4 s under the same players' home-to-first, and the gap follows Savant's `seconds_decoil` (correlation 0.98 over 533 players); each run is scaled to 90 ft (MLB glossary, "90-foot Running Splits"). So it is a 90-ft dash from a standing start: the sim's v = v_max(1 − e^(−t/τ)), τ 0.76 s, from rest. Seconds from the first move, MLB / sim at the group's mean sprint speed:

| Sprint speed, ft/s | 5 ft | 10 ft | 20 ft | 30 ft | 45 ft | 60 ft | 90 ft |
|---|---|---|---|---|---|---|---|
| 26–27 (106 players, mean 26.5) | 0.56 / 0.61 | 0.88 / 0.91 | 1.39 / 1.39 | 1.83 / 1.82 | 2.44 / 2.42 | 3.00 / 3.01 | 4.12 / 4.15 |
| 27–28 (156, mean 27.5) | 0.55 / 0.59 | 0.87 / 0.89 | 1.37 / 1.36 | 1.80 / 1.78 | 2.38 / 2.36 | 2.93 / 2.93 | 4.01 / 4.03 |
| 28–29 (131, mean 28.4) | 0.55 / 0.58 | 0.86 / 0.87 | 1.35 / 1.33 | 1.77 / 1.74 | 2.34 / 2.31 | 2.88 / 2.85 | 3.93 / 3.92 |

The sim is 0.03–0.05 s slow over the first 5 ft and within 0.03 s from 20 ft on. A runner in the shuffle at 3 m/s is on the same curve 0.35 s in, so his speed-up from the shuffle is this one.

## 3. When the runner on second breaks

`examples/r2_break_probe.rs` (`caught_probe` with one more line: first bounce and the first tick in which his goal is third), seed set 0, 300 games, runner on second, first open, 0–1 out, infield ground ball. Seconds after contact, medians:

| First fielder | Plays | First bounce | Break |
|---|---|---|---|
| Pitcher | 37 | 0.03 | 0.28 |
| First baseman | 47 | 0.05 | 0.30 (10–90%: 0.27–0.40) |
| Second baseman | 47 | 0.10 | 0.33 |
| Third baseman | 61 | 0.05 | 0.43 |
| Shortstop | 73 | 0.08 | 0.41 |

He looks at `RUNNER_CONTACT_REACT_S` (0.25 s), or 0.25 s after a bounce that comes before his look, and goes on the right side at once.

## 4. Leads

Savant basestealing leaderboard 2024, mean over runners weighted by their opportunities. The sim's mean is over every pitch with a runner on in 60 games (`examples/lead_mix.rs`, seed set 0), with its situational leads (big with two out and off first when not held, close late and for slow runners):

| | Primary, MLB / sim | At the release, MLB / sim |
|---|---|---|
| Off first | 10.36 / 11.22 ft | 13.62 / 13.16 ft |
| Off second | 13.14 / 14.30 ft | 16.94 / 16.24 ft |

The sim's normal lead equals the 2015 average primary lead, but its situational mix makes the mean about 1 ft longer; its shuffle gains 1.9 ft by the release, MLB's runners 3.3–3.8 ft. A fix would shorten the normal leads by about 1 ft and make the shuffle reach its speed at the release (gain 3.1 ft): the runner then stands 0.1–0.2 m farther off at the release and about 0.3 m farther at contact. Small; left for a later change with the shuffle's shape.

## 5. Runner on second, ball to the first baseman

600 games (`caught_probe`, sets 0 and 1000), 0–1 out, first open: advances 87.4%, stays 6.9%, put out ahead 5.7% (MLB 92.8 / 7.0 / 0.3). Four of the five outs come on balls the first baseman has within 1.2 s of contact (0.83–1.17 s); the runner goes on balls he has later. Candidates, none measured yet: the sim's first baseman's arm is the Savant leaderboard's displayed 79.3 mph (`ARM_MEAN_MPH`), but the 2023–2026 per-player means of first basemen's throws are 74.0–75.7 mph (`arm_1b`, players with 50+ throws, primary position first base; 2026: 75.7); his release after a turn to third; and whether MLB first basemen try this throw at all (Retrosheet 2024: one runner put out at third by a first baseman after a throw to him at first all season).

## 6. Forced runner from first, infield ground ball

Same 600 games against Retrosheet 2024 (`analysis/retrosheet/runners_on_bip.py`), put out at second / advanced / held (with two out "held" is mostly the batter out at first to end the inning):

| | MLB 2024 | Sim |
|---|---|---|
| 0–1 out | 66.1 / 33.0 / 0.7 | 66.7 / 30.0 / 3.1 |
| 2 out | 23.5 / 11.8 / 64.5 | 5.9 / 9.6 / 84.4 |
| 2 out, shortstop | 47.7 / 13.6 / 38.5 | 9.4 / 13.3 / 77.3 |
| 2 out, third baseman | 27.4 / 14.0 / 58.4 | 0 / 10.4 / 89.6 |
| 2 out, second baseman | 13.3 / 8.7 / 77.7 | 16.1 / 8.5 / 75.1 |

The runner is not slow (0–1 out matches). With two out the fielder chooses first where MLB fielders choose the force at second when they are near second or moving toward it. Also: the sim has about 50% more forced-runner chances per game than MLB (2,907 against 1,928 at 0–1 out per 600 games): more runners on first and more ground balls; not looked at here.

## 7. Why the fielders take first with two out

`examples/two_out_force_probe.rs` (150 games, seed set 0): with two out and a runner on first, an infielder's first choice and his own margins for the two outs. Every infielder believes both outs sure on most of these plays (shortstop 87 of 145), and then takes the batter at first 73 times out of 87. The cause is the rule for a tie: the value of an out is the square of its believed chance times its weight; with two out every out weighs the same and a chance saturates at 1 for a margin over about 0.5 s, so the two tie, and the tie goes to the larger margin, which is nearly always first (the batter is the farther runner from his base). The force at second's ball usually gets there sooner.

What MLB fielders do (Retrosheet 2024, `analysis/retrosheet/throw_choice_two_out.py`; first throw on an infield ground ball with a runner on first, two out; to first / force at second, with the error rate on each):

| Fielder | To first | Force at second |
|---|---|---|
| Second baseman | 1,020 (0.2% errors) | 177 (2.8%) |
| Third baseman | 603 (2.4%) | 321 (0.6%) |
| Shortstop | 527 (0.9%) | 654 (2.2%) |

(Counts the unassisted force, such as `6(1)`, as a force at second.)

A rule of "the out that comes sooner" when both are sure would give, on the same plays: shortstop 62% to second (MLB 55%), third baseman about 40% (35%), but second baseman 34% (15%), first baseman 17% (about 1%) and pitcher 12% (about 1%). The errors do not explain MLB's choice either: the shortstop's feed fails more often than his throw to first. So no rule found yet has a source; the choice needs the owner (Q115).

## 8. Where MLB fielders take second with two out, and the exchange time

By Retrosheet's hit location (two out, runner on first; share of first throws that go to second): shortstop deep (`G6D`, `G6+`) 77–79%, normal (`G6`) 60%, up the middle (`G6M`) 59%, in the hole (`G56`) 37%, shallow (`G6S`) 17%; third baseman in the hole 45%, at the line 24%, shallow 16–29%; second baseman near the bag (`G4M`) 58%, normal (`G4`) 24%, toward first (`G34`) 4%. So MLB fielders take second when the ball takes them toward it or deep, and first when they come in or move toward first.

**The exchange.** Statcast measured a second baseman's exchange (ball into the glove to the release) on plays where the batter was out and he had the assist, regular grounders and double-play pivots together: Major League average 1.2 s in 2016, the quickest of 68 second basemen 1.02 s (Pedroia), the slowest above 1.4 s ([MLB.com, Petriello, 2016-11-21](https://www.mlb.com/news/verlander-and-buxton-lead-2016-statcast-team-c209343802)); the quickest infielder in 2015 averaged 1.11 s (Goins; [MLB.com 2016 preview](https://www.mlb.com/news/2016-mlb-preview-30-statcast-stats-on-30-teams-c169652110)). The sim on the same plays (`exchange_probe`, 150 games): second baseman 0.78 s mean (0.68 median), shortstop 0.72, third baseman 0.73, first baseman 1.36, pitcher 0.82. **The sim's infielders let the ball go about 0.45 s sooner than the MLB average and sooner than the quickest MLB second baseman's season average.** Their set exchange, 0.65 s, is the quickest a player managed in the lab (Kita 2014), used as his ordinary exchange.

**Trial (not kept):** infielders' set exchange 1.2 s, the hurried floor kept at 0.565 s (`RUSH_MIN_FRAC` 0.47). Second baseman's game exchange then 1.26 s (MLB 1.2). 300 games, seed set 0, before → trial (MLB): runner on second put out at third on balls to the first baseman 4.3 → 0% (0.3); he stays 8.5 → 15.6% (7.0); two-out force at second 5.1 → 4.4% (23.5); 0–1-out force 67.3 → 61.3% (66.1); infield plays with two or more outs 7.1 → 2.0% of ground balls; runs 3.83 → 4.18; GB hit .276 → .298. Every pivot and relay scales with the set exchange, so double plays nearly vanish. So the whole slow-down is not the fix: the exchange needs its own figures by kind of play (a routine throw with time in hand, a hurried one, a pivot, a flip) before it can change.

## 9. MLB exchange timed from video, by kind of play (owner Q116 A)

Method: 2024 regular-season infield outs and double plays from Savant's pitch data, matched to MLB highlight clips (`analysis/video/find_if_clips.py`), frame strips at 1/30 s around the fielder (`analysis/video/multi.py`, clips 59.94 fps). Catch = first frame the ball is in the glove; release = first frame the arm is through with the ball gone. Each time is good to about ±0.05 s; a clip is skipped where the camera is too wide to see the glove. Highlight clips favour notable plays, so this is not a random sample.

| Kind | Clip (2024) | Catch → release (s) |
|---|---|---|
| Routine throw to first, 2 out | SS De La Cruz, 82 mph grounder behind second | 1.07 |
| Routine throw to first | 3B R. Lewis, 102 mph, charging | 0.95 |
| Routine throw to first | 3B Barger | 0.89 |
| Routine throw to first | SS Schuemann, 60 mph slow roller (hurried) | 0.57 |
| Routine throw to first | 3B Berti, 59 mph | 1.2 |
| Double-play pivot at second | 2024-04-11, SS Witt (feed Loftin 2B) | 0.40 |
| Double-play pivot at second | 2024-09-07 clip (low feed; catch 2.85–2.97) | 0.45–0.55 |
| Double-play pivot at second | 2024-07-19 clip | 0.42 |
| Double-play pivot at second | 2024-05-20 clip | 0.32 |
| Double-play pivot at second | clip D11 (receipt unclear) | about 0.6 |

Routine throws: mean 0.94 s, middle 0.95 s (n = 5; the quick one is a hurried slow roller). Pivots: middle about 0.45 s (n = 5). **The pivot catch is the weak point:** the ball is often hidden in the camera's pan, so the catch frame can be late; a second look at one clip moved it 0.1 s. Coaching sources give 0.7–0.9 s for a pro pivot and one unverified page gives 1.3–1.5 s from the catch at second to the ball at first (about 0.55–0.75 s to the release) ([baseballtips.com](https://baseballtips.com/infield-training-techniques/mastering-second-base-double-play-pivots-feeds/), [battingleadoff.com](https://battingleadoff.com/how-to-play-shortstop-in-baseball/)). So the pivot figure is not firm enough to change the game. The routine figure agrees with Statcast's 2016 average for second basemen (1.2 s, §8), which mixes pivots in and counts the whole assist.

The sim (`exchange_probe`, 150 games, mean / middle): fielded grounders, shortstop 0.72 / 0.67 s, third baseman 0.73 / 0.67, second baseman 0.78 / 0.68; pivots (ball received from a teammate), second baseman 0.73 / 0.70, shortstop 0.84 / 0.85.

**Result.** The two kinds are wrong in opposite directions: the sim's routine throw leaves about 0.25 s too soon, and its pivot about 0.3–0.4 s too late. Both come from one figure: the pivot clock is a fraction (0.7) of the set exchange, plus turn and footwork, so the trial in §8 that slowed the routine throw also slowed the pivot and lost the double plays. A fix needs the two set apart. The routine throw near 0.95 s has two sources (this video and Statcast 2016); the pivot has only five uncertain clips, so it stays where it is (0.7–0.85 s, inside the coaching range) until it is measured better.

## 10. Change built: the infielders' exchange with time in hand (Q117 card, recommended option)

**What changed.** An infielder now has two exchange figures. With time in hand he lets go 0.93 s after the catch before turn and footwork (`INFIELD_SET_TRANSFER_50_S`), from §9's video (0.95 s middle) and Statcast's 2016 second-base average (1.2 s, pivots included). His quickest with his usual footwork stays 0.65 s (`FielderAttrs::transfer_quick`, Kita 2014): a hurried throw still goes as early as 0.88 of it (0.572 s), and the pivot, relay, flip and a receiver's throw keep their times (they scaled with the old 0.65 s and still do). Outfielders are unchanged (0.85 s both).

**Found on the way.** A fielder feeding second with a double play on got set before he threw whenever the force at second was sure, so with the longer exchange double plays fell from 11.1 to 8.9% of chances. He now lets the feed go as soon as that gets it there sooner, as the effort rule already treated such a feed (full arm), and the man covering second times his approach to that quick feed. MLB fielders' feeds to second go wrong more often than their throws to first (§7), as a hurried feed would.

**Effect** (300 games each at seed sets 0 and 1000; the second figure is the other set):

| | Before | After (first build, before the review fixes below) | MLB |
|---|---|---|---|
| Runs / team-game | 3.83 [3.81] | 4.04 [4.06] | about 4.4 |
| GB hit | .276 [.276] | .289 [.294] | .245 |
| Double plays per opportunity | 11.1% | 11.0% | 9.8% |
| Second baseman's exchange, fielded, batter out at first (`dp_probe`) | — | 1.04 s | 1.2 s (2016) |
| Runner on second, ball to first baseman (0–1 out): advances / stays / out at third | 87.4 / 6.9 / 5.7 | 92.8 / 6.2 / 1.0 | 92.8 / 7.0 / 0.3 |
| Forced runner from first out at second, 0–1 out | 66.7% | 63.8% | 66.1% |
| The same, two out | 5.9% | 6.1% | 23.5% |

The first baseman's throw out at third is mostly gone: he held the ball for 0.65 s; he now holds it as MLB fielders do. The two-out force at second does not move: that is the throw choice (§7), not the exchange.

**After the review** (Opus, `docs/reviews/2026-12-07-opus-measured-exchange-review.md`). Two fixes. (1) A short feed's choice between an underhand flip and a snap compared the flip with his unhurried throw at 0.93 s, so he flipped nearly every feed inside 12 m (92% at 8–12 m, was 56%); it now compares it with his quick set throw (`set_quick`), as before. That was the real cause of the owner's saved play 51001-66 going to first; it throws to second again and its old test stands. (2) The double-play feed hurries only when the second out is one he would try (the value rule's gate), with a test. Final figures, 300 games each set (600 for the runner rows): runs 4.03 [4.01]; GB hit .287 [.296]; GB FC .057 [.061]; runner on second, ball to first baseman: out at third 1.1% (MLB 0.3), advances 92.0% (92.8); forced runner from first out at second, 0–1 out 64.4% (66.1), two out 5.8% (23.5); double plays per opportunity: see the ledger row.

**What the GB hit rise is** (review P2-3): mostly fewer fielder's choices, not more batters on base. Reached on BIP moves only 32.7 → 32.6% [32.0 → 32.7%]; GB FC falls .069 → .057 [.061]. Fewer lead runners are forced out at second (0–1 out 66.7 → 64.4%), so more of those plays are scored hits. Also moved: the scorer's reference fielder for hit or fielder's choice (rules-spec §10.2) now takes 0.93 s, closer to "ordinary effort"; a play with the ball held in the infield and every runner standing ends about 0.28 s later.

**Labels** (review P2-2, P2-4): 0.93 s is partly sourced and likely low (Statcast's 1.2 s mixes in the quicker pivots); pitchers, catchers and first basemen use it unmeasured. The runners' belief of a catch-to-throw (0.75 s) now sits between an infielder's hurried (0.57 s) and set (0.93 s) release; unsourced, in TASKS.

*Closed 2026-12-24 (#123):* the two-out choice and the runners' 0.75 s are settled in the [two-out force note](2026-12-24-two-out-force.md).
