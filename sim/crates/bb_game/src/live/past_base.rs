//! Past the base and back (agent-models §6.2, "Past the base"). A runner who stops at second or
//! third does not end with his body on the middle of the bag. On his feet he steps on it and
//! his body goes on over that foot. Head first he slides on along the ground while a hand, his
//! body or a foot keeps the bag. Then he comes back to it.
//!
//! In the clips he is never seen to lose the bag as he does it, so for the rules, the tags and
//! every man's read of the play he is on it, and his path coordinate stays there. This is where
//! his body is in the recorded track. It is laid on when the play is over and changes nothing
//! in it.
use super::come_in::SLIDE_TOUCH_MPS;
use super::*;
use crate::running::choice;

/// How far the hips of a man who stops on his feet were past the middle of the base when they
/// stopped, m: nine MLB clips read against the 18-inch base (docs/calibration/2026-12-27-past-the-base.md).
const STAND_PAST_M: [f64; 9] = [0.05, 0.2, 0.2, 0.35, 0.4, 0.45, 0.45, 0.5, 0.5];
/// How far past the middle of the base the outstretched hand of a head-first slide stops, or
/// would with the arm still out: 0.9 m ahead of the hips of 19 men in the same note. One
/// whose hand stopped on the near half of the base counts as 0.
const HEAD_FIRST_PAST_M: [f64; 19] = [
    0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.05, 0.1, 0.2, 0.2, 0.4, 0.55, 0.55, 0.7, 0.75, 1.3, 1.4, 1.6,
    1.6,
];
/// He slides on for this long after the touch, s (0.3 to 0.5 in the same clips).
const SLIDE_ON_S: f64 = 0.45;
/// On his feet his body begins to go past the line of the base this far before it, m [E]. From
/// there his braking carries him over the base 0.3 to 0.4 s before he is at rest.
const CARRY_FROM_M: f64 = 3.0;
/// After his stop he begins to come back, and is back on the base, s: on his feet, and head
/// first, as he gets up (from the same clips; the end of the second is [E]).
const STAND_BACK_S: [f64; 2] = [0.8, 1.8];
const SLIDE_BACK_S: [f64; 2] = [0.45, 1.4];
/// The share of runners who go into second, third and home head first (Sports Info Solutions,
/// 2024; single players went from 0 to 88%). One man does it at a base all game, or not at all.
const HEAD_FIRST_SHARE: [f64; 3] = [0.3, 0.48, 0.38];
/// A slide shorter than this has no room to go head first, s; and a man who moves on again
/// sooner than this after it went feet first and popped up.
const HEAD_FIRST_ROOM_S: f64 = 0.3;
const POPS_UP_S: f64 = 1.2;
/// He has moved on once he is this far from where he stopped, m.
const MOVED_M: f64 = 0.2;

/// Sub-indices of the draws (`Purpose::AgentPolicy`): his habit, one a game, and how far past.
const HEAD_FIRST_SUB: u32 = 490;
const PAST_SUB: u32 = 491;
/// The play index of a draw made once a game.
const WHOLE_GAME: u32 = u32::MAX;

/// The value a share `q` of the way through the measured men, in order.
fn measured(men: &[f64], q: f64) -> f64 {
    let at = q.clamp(0.0, 1.0) * (men.len() - 1) as f64;
    let i = (at as usize).min(men.len() - 2);
    men[i] + (men[i + 1] - men[i]) * (at - i as f64)
}

/// How far past the base a head-first slide goes.
pub(crate) fn head_first_past_m(seed: u64, play: u32, id: AgentId) -> f64 {
    measured(&HEAD_FIRST_PAST_M, choice(seed, play, id, PAST_SUB))
}

/// How far a body that touches the base at `v` m/s has slid `since` seconds later, if it slides
/// `far` metres in all, m. He loses speed all the way from the speed he had.
pub(crate) fn slid_on_m(since: f64, v: f64, far: f64) -> f64 {
    if far <= 0.0 {
        return 0.0;
    }
    let power = (v * SLIDE_ON_S / far).clamp(1.3, 6.0);
    far * (1.0 - m::pow(1.0 - (since / SLIDE_ON_S).clamp(0.0, 1.0), power))
}

/// The share of the way back to the base that he still has to go, `since` seconds after his
/// head-first slide stopped.
pub(crate) fn still_past(since: f64) -> f64 {
    1.0 - smooth(since, SLIDE_BACK_S)
}

fn smooth(t: f64, [from, to]: [f64; 2]) -> f64 {
    let u = ((t - from) / (to - from)).clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

fn position(track: &[(f64, Vec3)], t: f64) -> Option<Vec3> {
    let i = track.partition_point(|s| s.0 < t);
    let (t1, p1) = *track.get(i)?;
    let Some(&(t0, p0)) = i.checked_sub(1).and_then(|j| track.get(j)) else {
        return Some(p1);
    };
    Some(p0 + (p1 - p0) * ((t - t0) / (t1 - t0)))
}

/// Lay every stop at second and third on the recorded tracks, and settle who went in head first.
pub(super) fn go_past(out: &mut LiveOutput, seed: u64, play: u32) {
    for s in &mut out.runner_slides {
        let Some((_, track)) = out.actors.iter().find(|a| a.0 == s.agent) else {
            continue;
        };
        let share = HEAD_FIRST_SHARE[(s.base - 2) as usize];
        s.head_first = s.t_touch.is_finite()
            && s.t_touch - s.t_leave >= HEAD_FIRST_ROOM_S
            && choice(seed, WHOLE_GAME, s.agent, HEAD_FIRST_SUB) < share
            && !track.iter().any(|&(t, p)| {
                t > s.t_end + 0.1
                    && t < s.t_end + POPS_UP_S
                    && (p - s.at_end).norm() > MOVED_M
                    && s.base < 4
            });
    }
    let slides = out
        .runner_slides
        .iter()
        .filter(|s| s.head_first && s.base < 4)
        .map(|s| (s.agent, s.base, s.t_touch, Some(s.t_end)));
    let stops = out
        .runner_stops
        .iter()
        .map(|&(t, id, base)| (id, base, t, None));
    for (id, base, t0, slid) in slides.chain(stops).collect::<Vec<_>>() {
        let Some((_, track)) = out.actors.iter_mut().find(|a| a.0 == id) else {
            continue;
        };
        let bag = base_pos(base);
        let Some(before) = position(track, t0 - 0.3) else {
            continue;
        };
        let along = (bag - before).normalized();
        let past = match slid {
            Some(_) => head_first_past_m(seed, play, id),
            None => measured(&STAND_PAST_M, choice(seed, play, id, PAST_SUB)),
        };
        // Up to his stop and from it, the nearer to the base the more of it: he comes in and goes
        // on to the next base, or back, on his own path.
        let at_touch = position(track, t0).map_or(0.0, |p| (bag - p).dot(along));
        for (t, p) in track.iter_mut() {
            let since = *t - t0;
            let near = (1.0 - (*p - bag).norm() / CARRY_FROM_M).max(0.0);
            let on = match slid {
                Some(_) if since < 0.0 => continue,
                // The same body all the way: from where it was at the touch to where it stops.
                Some(_) if since < SLIDE_ON_S => {
                    slid_on_m(since, SLIDE_TOUCH_MPS, at_touch + past) - at_touch
                        + (bag - *p).dot(along)
                }
                Some(stopped) => past * near * still_past(*t - stopped),
                None => past * near * (1.0 - smooth(since, STAND_BACK_S)),
            };
            *p = *p + along * on;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_draw_gives_the_measured_men() {
        for men in [&STAND_PAST_M[..], &HEAD_FIRST_PAST_M[..]] {
            assert!(men.windows(2).all(|w| w[0] <= w[1]));
            for (i, &m) in men.iter().enumerate() {
                assert!((measured(men, i as f64 / (men.len() - 1) as f64) - m).abs() < 1e-9);
            }
        }
    }

    #[test]
    fn he_slides_on_stops_and_comes_back() {
        for far in [0.2, 0.7, 1.6] {
            let steps: Vec<f64> = (0..=9)
                .map(|i| slid_on_m(0.05 * i as f64, 3.3, far))
                .collect();
            assert!(steps[0] == 0.0 && (steps[9] - far).abs() < 1e-9);
            assert!(
                steps.windows(3).all(|w| w[2] - w[1] < w[1] - w[0]),
                "he loses speed all the way: {steps:?}"
            );
        }
        assert!(still_past(0.4) == 1.0 && still_past(2.1) == 0.0);
    }
}
