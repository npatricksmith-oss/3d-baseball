//! Throws for a tag (agent-models §5.5, "Low for a tag"): a fielder throws low to a base where
//! the runner must be tagged, and the tag comes as soon as the glove can get from the catch to
//! the runner.
use super::*;
use crate::play::THROWN_TAG_EXTRA_S;
use crate::steal::{
    STEAL_THROW_Z, TAG_DIRT_EXTRA_S, TAG_FLOOR_S, TAG_SWEEP_S_PER_M, TYPICAL_TAG_APPLY_S,
};

/// A ball that has come up off the ground for less than this he cannot follow to where it goes
/// (a trained fielder's reaction): he picks it blind, s [E].
pub(super) const SHORT_HOP_S: f64 = crate::play::IF_REACTION_S;
/// An outfielder's throw for a tag at least this long he brings in on one long hop, m [E]: over
/// 50 m a throw meant to arrive low on the fly comes in over the man's waist or as a short hop
/// half the time (docs/calibration/2026-12-26-low-throws-for-tags.md).
const LONG_HOP_FROM_M: f64 = 50.0;
/// ... coming down this far before the bag, m [E]: far enough that a throw which carries a
/// little more or less than he meant is still no short hop.
pub(super) const LONG_HOP_OUT_M: f64 = 6.0;
/// What the hop costs a throw of 60 m, s; it goes with the square of the length [E, from the same
/// flights, again since the ground takes a fixed speed at each bounce (2026-12-27): 0.06 s at 52 m,
/// 0.11 s at 75 m and 0.17 s at 88 m, the mean of third and home].
const LONG_HOP_COST_60_M_S: f64 = 0.07;
/// The tag goes down on the runner's foot or hand at the front of the bag: this far from its
/// middle toward him, and this high, m (as on a steal, `steal::race`).
const TAG_POINT_OUT_M: f64 = 0.2;
const TAG_POINT_Z: f64 = 0.1;

/// How much longer a throw of `d` m to a base takes because it comes in on one long hop, as
/// anyone on the field believes it, s. (The time of a throw through a cutoff man has its hop in
/// it already.)
pub(super) fn long_hop_cost_s(d: f64, cut: Cut) -> f64 {
    if cut != Cut::No || d < LONG_HOP_FROM_M {
        0.0
    } else {
        LONG_HOP_COST_60_M_S * (d / 60.0).powi(2)
    }
}

impl Sim<'_> {
    /// Whether a runner at or near base `b` can be put out there only with a tag: nobody is
    /// forced to it or has to touch it again, and a runner off his base has it next to him, on
    /// his way or behind him.
    pub(super) fn tag_play_at(&self, b: u8) -> bool {
        let bag = b as f64 * BASE_L;
        let live = |r: &&Runner| !r.out && !r.scored;
        // (A runner who left too soon on a catch is out when his base is touched. One who tagged
        // up and then left has to be tagged.)
        let retouch = (0..self.r.len()).any(|k| self.r[k].start == b && self.owes_retouch(k));
        !self.force_pending_at(b)
            && !retouch
            && self.r.iter().filter(live).any(|r| {
                let off = (Self::touch_s(r) - bag).abs();
                (ON_BAG_TAG_M..BASE_L).contains(&off) && r.overrun == OverrunPhase::None
            })
    }

    /// How high a throw to base `b` is meant to arrive there, m.
    pub(super) fn bag_aim_z(&self, b: u8) -> f64 {
        if (1..=4).contains(&b) && self.tag_play_at(b) {
            STEAL_THROW_Z
        } else if b == 1 {
            FIRST_AIM_Z
        } else {
            THROW_CATCH_Z
        }
    }

    /// How far before base `b` fielder `by` means a throw of `d` m to come down: one long hop
    /// ("a good one-hop throw. No short hops": Hill, Infield System Training Manual), or `None`
    /// for a throw that is to arrive on the fly.
    pub(super) fn long_hop_m(&self, by: usize, b: u8, d: f64) -> Option<f64> {
        (by >= 6 && d >= LONG_HOP_FROM_M && self.tag_play_at(b)).then_some(LONG_HOP_OUT_M)
    }

    /// Whether the man waiting at a base for a throw and a runner to tag stays there for it: he
    /// believes it passes the bag within his reach, on the fly or on the hop, and lets it come
    /// to him rather than go out to meet it.
    pub(super) fn waits_to_tag(&self) -> bool {
        let Ball::Thrown {
            path,
            read_err,
            receiver,
            to_base,
            relay: false,
            ..
        } = &self.ball
        else {
            return false;
        };
        let hand = path.first();
        if self.t < hand.t + self.f[*receiver].a.reaction
            || !(2..=4).contains(to_base)
            || !self.tag_play_at(*to_base)
        {
            return false;
        }
        let (seen, errors) = self.throw_look(*receiver, *read_err, hand.t);
        let read = self.bag_read(base_pos(*to_base), hand.s.r, seen, errors);
        m::hypot(read.side.x, read.side.y) <= BAG_REACH_FRAC * RECEIVE_REACH
            && read.z <= bag_throw::JUMP_CATCH_Z
    }

    /// From securing the ball to the earliest tag fielder `by` can put on runner `r`, s. A throw
    /// he brings down from where he caught it, as on a steal (`steal::TAG_SWEEP_S_PER_M`); a
    /// ball he fielded he has in front of him: `tag_apply_s`.
    pub(super) fn catch_to_tag_s(&self, by: usize, r: &Runner) -> f64 {
        let fd = &self.f[by];
        let Some((_, at)) = self.taken.filter(|_| fd.catch_received_throw) else {
            return fd.a.tag_apply_s;
        };
        let bag = base_pos((Self::touch_s(r) / BASE_L).round().clamp(1.0, 4.0) as u8);
        let toward = self.runner_pos(r) - bag;
        let tag = bag
            + Vec3::new(toward.x, toward.y, 0.0).normalized() * TAG_POINT_OUT_M
            + Vec3::Z * TAG_POINT_Z;
        // (Away from a bag the runner comes to him: his glove only goes down.)
        let glove = if (fd.pos - bag).norm() < RECEIVE_REACH {
            (at - tag).norm()
        } else {
            (at.z - TAG_POINT_Z).abs()
        };
        let hop = if self.short_hop {
            TAG_DIRT_EXTRA_S
        } else {
            0.0
        };
        // What a tag at home takes longer already has the average miss of a throw in it.
        let counted = if r.goal == 4 && r.rundown.is_none() {
            THROWN_TAG_EXTRA_S
        } else {
            0.0
        };
        TAG_FLOOR_S * fd.a.tag_apply_s / TYPICAL_TAG_APPLY_S
            + TAG_SWEEP_S_PER_M * glove.min(fd.a.throw_choice.tag_reach_m)
            + hop
            - counted
    }
}
