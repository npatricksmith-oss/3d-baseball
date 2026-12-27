//! A throw to a base that nobody there holds, on a steal, a pickoff or an uncaught third strike
//! (agent-models §4 "A throw that gets away", issue #873): who runs the ball down, and which
//! runners go on. The live play has its own loose balls (`live.rs`).
//!
//! In MLB in 2023 and 2024 an error by the thrower went with 4.2% of the steals of second, 5.1%
//! of the steals of third, 0.9% of the pitchers' throws to first and 6% of those to second. The
//! runner took one more base on 250 of 253 of the catchers' throws to second, and on 97 of 140
//! of the pitchers' throws to first; on the others he took two
//! (`analysis/retrosheet/errors_by_kind.py`).

use crate::play::{FielderAttrs, THROWN_TAG_EXTRA_S, base_pos, run_dist, run_time};
use bb_agents::running::{accel_dist, accel_time};
use bb_math::{Vec3, m};
use bb_physics::ground::{BallPath, SegmentEnd};
use bb_rules::AgentId;

/// Base path, m (90 ft).
pub(crate) const BASE_L: f64 = 27.432;
/// A man running up to a loose ball has it when it is this close to him over the ground, m [E].
const PICKUP_M: f64 = 0.6;
/// A runner sees the ball go by, hears his coach and starts this long after, s [E].
const SEE_S: f64 = 0.45;
/// He goes only if he is sure of the base: he must have this much to spare, s [E]. In MLB one
/// runner in 400 is put out on such a ball, so a throw to stop him is not played.
const SURE_S: f64 = 0.5;
/// A turn at a base on the way to the next one, s [E].
const TURN_S: f64 = 0.25;
/// A runner who slid into his base is up and can run this long after his touch, s [E].
pub(crate) const GET_UP_S: f64 = 0.7;
/// The throw after him leaves at this share of the arm and loses speed on the way [E].
const ARM_SHARE: f64 = 0.85;
/// Steps of the search for where a man meets the ball, s.
const STEP_S: f64 = 0.05;

/// A fielder who can go after the ball: where he is at `from`, when he starts to run.
#[derive(Clone, Copy, Debug)]
pub struct Chaser {
    pub id: AgentId,
    pub spot: Vec3,
    pub from: f64,
    pub attrs: FielderAttrs,
}

/// The ball is in somebody's hand again.
#[derive(Clone, Debug, PartialEq)]
pub struct PickedUp {
    pub by: AgentId,
    pub t: f64,
    pub at: Vec3,
    /// When it went by the base.
    pub t_past: f64,
    pub arm: f64,
    pub transfer: f64,
    pub tag_s: f64,
    /// His run to it: (t, position).
    pub track: Vec<(f64, Vec3)>,
}

/// How a man runs to `to`, where he arrives at `end` or waits.
fn run_to(c: &Chaser, to: Vec3, end: f64) -> Vec<(f64, Vec3)> {
    let way = Vec3::new(to.x - c.spot.x, to.y - c.spot.y, 0.0);
    let (d, dir) = (way.norm(), way.normalized());
    let mut track = vec![(c.from, c.spot)];
    let mut t = c.from + STEP_S;
    while t < end - 1e-9 && track.len() < crate::live::MAX_TRACK_SAMPLES {
        let gone = run_dist(t - c.from, c.attrs.speed, c.attrs.tau_a).min(d);
        track.push((t, c.spot + dir * gone));
        t += STEP_S;
    }
    let gone = run_dist(end - c.from, c.attrs.speed, c.attrs.tau_a).min(d);
    if end > c.from {
        track.push((end, c.spot + dir * gone));
    }
    track
}

/// Who gets first to a ball that has gone by a base at `t_past`, or `None` when it leaves the
/// field before that.
pub fn run_down(path: &BallPath, t_past: f64, men: &[Chaser]) -> Option<PickedUp> {
    let leaves = matches!(path.end(), SegmentEnd::OverFence { .. });
    let last = path.t_end();
    let meets = |c: &Chaser| {
        let gets = |t: f64, p: Vec3| {
            let d = m::hypot(p.x - c.spot.x, p.y - c.spot.y) - PICKUP_M;
            c.from + run_time(d, c.attrs.speed, c.attrs.tau_a) <= t
        };
        let mut t = t_past + STEP_S;
        while t < last {
            let (p, _) = path.at(t);
            if p.z < crate::live::CATCH_MAX_Z && gets(t, p) {
                return Some((t, p));
            }
            t += STEP_S;
        }
        if leaves {
            return None;
        }
        // It lies still, and he walks up to it.
        let (p, _) = path.at(last);
        let d = m::hypot(p.x - c.spot.x, p.y - c.spot.y) - PICKUP_M;
        Some((
            last.max(c.from + run_time(d, c.attrs.speed, c.attrs.tau_a)),
            p,
        ))
    };
    let (c, (t, at)) = men
        .iter()
        .filter_map(|c| meets(c).map(|x| (c, x)))
        .min_by(|a, b| a.1.0.total_cmp(&b.1.0))?;
    Some(PickedUp {
        by: c.id,
        t,
        at,
        t_past,
        arm: c.attrs.arm,
        transfer: c.attrs.transfer,
        tag_s: c.attrs.tag_apply_s + THROWN_TAG_EXTRA_S,
        track: run_to(c, at, t),
    })
}

impl PickedUp {
    /// When a throw from there can have a tag down at `base`.
    fn tag_at(&self, base: u8) -> f64 {
        let to = base_pos(base) - self.at;
        self.t + self.transfer + m::hypot(to.x, to.y) / (ARM_SHARE * self.arm) + self.tag_s
    }
}

/// A runner on a base as the ball gets away.
#[derive(Clone, Copy, Debug)]
pub struct OnBase {
    pub id: AgentId,
    pub base: u8,
    /// How far off his base he already is on the way to the next, m.
    pub lead: f64,
    /// He can run from then on (he may have to get up from his slide first).
    pub ready: f64,
    pub speed: f64,
    pub tau: f64,
}

/// A runner takes more bases on a ball that got away.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Onward {
    pub runner: AgentId,
    pub from: u8,
    pub to: u8,
    /// How far off his base he starts, m.
    pub lead: f64,
    pub start: f64,
    pub speed: f64,
    pub tau: f64,
}

/// Who goes on, and how far: each man as far as he is sure of, the one in front first, and
/// nobody onto another man's base. `runners` stand on different bases, in any order.
pub fn onward(ball: &PickedUp, runners: &[OnBase]) -> Vec<Onward> {
    let mut men = runners.to_vec();
    men.sort_by_key(|r| core::cmp::Reverse(r.base));
    let mut free_to = 4;
    let mut moves = Vec::new();
    for r in men {
        let start = r.ready.max(ball.t_past + SEE_S);
        let sure = |to: &u8| {
            let legs = (to - r.base) as f64;
            start
                + accel_time(legs * BASE_L - r.lead, 0.0, r.speed, r.tau)
                + (legs - 1.0) * TURN_S
                + SURE_S
                <= ball.tag_at(*to)
        };
        let to = (r.base + 1..=free_to)
            .take_while(sure)
            .last()
            .unwrap_or(r.base);
        if to > r.base {
            moves.push(Onward {
                runner: r.id,
                from: r.base,
                to,
                lead: r.lead,
                start,
                speed: r.speed,
                tau: r.tau,
            });
        }
        // Behind a man who scored the way is free to home.
        free_to = if to == 4 { 4 } else { to - 1 };
    }
    moves
}

/// The same, as the rules take it.
pub fn moves(onward: &[Onward]) -> Vec<(AgentId, u8)> {
    onward.iter().map(|o| (o.runner, o.to)).collect()
}

impl Onward {
    /// Who he is, the base he reaches, and when. He runs straight at it from his own base.
    pub fn reached(&self) -> (AgentId, u8, f64) {
        let way = (self.to - self.from) as f64 * BASE_L - self.lead;
        let t = self.start + accel_time(way, 0.0, self.speed, self.tau);
        (self.runner, self.to, t)
    }

    /// Go on from the end of what he did before: `track` is cut where he starts to run.
    pub fn extend(&self, track: &mut Vec<(f64, Vec3)>) {
        let here = match track.iter().position(|k| k.0 > self.start) {
            Some(0) | None => track.last().map_or(base_pos(self.from), |k| k.1),
            Some(i) => {
                let ((t0, a), (t1, b)) = (track[i - 1], track[i]);
                track.truncate(i);
                a + (b - a) * ((self.start - t0) / (t1 - t0))
            }
        };
        track.push((self.start, here));
        let mut leg_start = here;
        let mut done = 0.0;
        let mut t = self.start;
        for base in self.from + 1..=self.to {
            let bag = base_pos(base);
            let leg = (bag - leg_start).norm();
            loop {
                t += STEP_S;
                let gone = accel_dist(t - self.start, 0.0, self.speed, self.tau) - done;
                if gone >= leg || track.len() >= crate::live::MAX_TRACK_SAMPLES {
                    break;
                }
                track.push((t, leg_start + (bag - leg_start) * (gone / leg)));
            }
            done += leg;
            t = self.start + accel_time(done, 0.0, self.speed, self.tau);
            track.push((t, bag));
            leg_start = bag;
        }
        // He stands there.
        track.push((t + 0.6, leg_start));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picked(at: Vec3, t: f64) -> PickedUp {
        PickedUp {
            by: 0x188,
            t,
            at,
            t_past: 2.0,
            arm: 38.0,
            transfer: 0.9,
            tag_s: 0.37,
            track: Vec::new(),
        }
    }

    fn on(id: u16, base: u8) -> OnBase {
        OnBase {
            id,
            base,
            lead: 0.0,
            ready: 2.5,
            speed: 8.2,
            tau: bb_agents::running::LEAGUE_TAU_S,
        }
    }

    #[test]
    fn a_runner_goes_on_only_when_the_ball_is_far_enough_away() {
        let near = picked(base_pos(2) + Vec3::new(0.0, 4.0, 0.0), 3.0);
        assert!(onward(&near, &[on(3, 2)]).is_empty());
        let far = picked(base_pos(2) + Vec3::new(5.0, 40.0, 0.0), 6.0);
        let go = onward(&far, &[on(3, 2)]);
        assert_eq!((go.len(), go[0].from, go[0].to), (1, 2, 3));
    }

    #[test]
    fn nobody_runs_onto_another_mans_base() {
        // The ball lies beside third: the man there stays, and the man on first gets no farther
        // than second.
        let ball = picked(base_pos(4) + Vec3::new(0.0, 3.0, 0.0), 9.0);
        let go = onward(&ball, &[on(3, 1), on(4, 3)]);
        for x in &go {
            assert!(x.to > x.from);
        }
        let mut ends: Vec<u8> = [(3, 1), (4, 3)]
            .iter()
            .map(|&(id, base)| go.iter().find(|x| x.runner == id).map_or(base, |x| x.to))
            .filter(|&b| b < 4)
            .collect();
        let n = ends.len();
        ends.dedup();
        assert_eq!(ends.len(), n, "{go:?}");
    }

    #[test]
    fn his_run_joins_what_he_did_before_and_ends_on_the_base() {
        let bag = base_pos(1);
        let mut track = vec![
            (0.0, bag),
            (1.0, bag),
            (3.0, bag + Vec3::new(-2.0, 2.0, 0.0)),
        ];
        let go = Onward {
            runner: 3,
            from: 1,
            to: 3,
            lead: 0.0,
            start: 2.0,
            speed: 8.2,
            tau: 0.8,
        };
        go.extend(&mut track);
        assert!((track.last().unwrap().1 - base_pos(3)).norm() < 1e-9);
        for w in track.windows(2) {
            let dt = w[1].0 - w[0].0;
            assert!(
                dt >= 0.0 && (w[1].1 - w[0].1).norm() <= 8.2 * dt + 1e-6,
                "{w:?}"
            );
        }
    }
}
