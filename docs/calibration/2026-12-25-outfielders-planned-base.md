# The base an outfielder plans for as he comes to the ball (2026-12-25, #140, #156)

**Result.** While he runs to a ball on the ground, an outfielder picks the base he will throw to and lines his run up for it. He now picks the base he then throws to on 75% of balls; before, on 55%. Runs do not change (3.69 → 3.70 [3.69 → 3.68] a team-game): he seldom has time in hand to use the better plan.

Issue #140 is the list of what the [approach note](2026-11-20-approach.md) §7 left open. Issue #156 is one item of it, from the [home-tag review](../reviews/2026-12-01-opus-home-tag-review.md) P3-5.

## 1. What was wrong

A trace compared the base of an outfielder's last plan before he had the ball with the base of his first throw (average fielders, main `152e7fb`, seeds 0–59, 616 throws). They agreed on 339. The plan (`outfield_round_base`) had four faults:

| Fault | What he did |
| --- | --- |
| No tag | He planned for home or third on a runner he would not have had time to tag |
| No direction | He planned a throw ahead of a runner who was going back to his base |
| One throw only | From the wall no base is in reach of one throw, so he found no play and planned for second. The throw goes through a relay man |
| No cutoff man | With no play he planned for second. The throw goes to the cutoff man (owner Q76), who is often lined up for third or home |

The last two are most of the difference.

## 2. The change

The plan now reckons as the throw itself does (agent-models §5.2, §5.6):

- the tag counts, 0.25 s and 0.30 s more at home, unless the runner is forced there;
- a runner who is visibly going back is not the lead runner;
- the throw's time is the quicker of one throw and a relay (`read_throw_time`);
- with no play, the base is the one the cutoff man he would hit is lined up for (`no_play_cutoff`), else second.

There is no new parameter. The plan and the throw agree on 463 of the same 616.

## 3. What it does in games

`examples/of_take_probe.rs`, 300 games, seed 0 [1000]:

| Measure | Before | After |
| --- | --- | --- |
| Balls outfielders took on the ground | 3,043 [2,960] | 3,041 [2,947] |
| Pickup to release, all throws | 1.126 s [1.135 s] | 1.129 s [1.138 s] |
| Pickup to release, throws that reached third or home | 0.998 s [1.004 s] | 0.993 s [0.987 s] |
| Speed across the line of his throw at the pickup | 3.59 m/s [3.64 m/s] | 3.60 m/s [3.65 m/s] |

The plan changes little because an outfielder reaches most balls with 0.1–0.2 s in hand (approach note §6), too little to change his run.

Runners' extra bases before and after are in PR #815.

## 4. The rest of #140

| Item | State |
| --- | --- |
| Outfield pickup to release went 1.05 → 1.12 s | Throws to third now take 1.03 s, and to third or home 1.00 s. MLB video: 1.01 s on throws to third ([video note](2026-12-02-of-throw-video.md) §1, 5–7 clips). Nothing to change |
| First to third too often (36% against 32%) | No longer true: 28.7% after [the ball on the ground](2026-12-25-ball-on-the-ground.md) (PR #803), MLB 31.7% |
| Pop-up hits rose, cause not found | Overtaken: the fielders' read of a pop-up is corrected ([pop-up spin](2026-12-25-pop-up-spin.md), PR #804). Pop-up hits are now .002 [.000], *under* MLB's .02 |
| Runner's direction and tag in the planned base | Done here |
| Two tests partly repeat their own formula | Done: they now check the sourced figures (Wagner's 1.07 m/s of throw for each m/s of run-up, and the worked 1.78 m/s of drift) |
| The typical-spin test quotes old probe figures | Done: the table was refitted on 2026-12-10, and the old figures are out of the comment |

## 5. Lead

An outfielder who runs down a ball that dies as he comes (1–3 m/s) does not allow for its slowing. It is rare: 28 pickups in 300 games were of a ball going away at 1–5 m/s, and he was moving more than 3 m/s faster than the ball on one of them.
