//! An infielder keeps after a ball he might get (agent-models §5.3, "Keeping after a ball";
//! owner, 2026-12-22, issue #158: "he must dive if he thinks he might get it").
//!
//! His plan (`Sim::intercept_scan`) counts only a ball his own read has him reaching. Short of
//! that he used to stop dead as the ball went by. He knows his read can be wrong, so he weighs
//! how far short he expects to be against how far off his reads usually are, keeps running at
//! the ball's line while he gives himself a chance, and lays out as it passes. A ball he
//! believes hopeless he still leaves.
use super::*;

/// How far off an infielder's own estimate of [`Pass::short`] is, m of σ for each second still
/// to go before the ball passes him [E, measured in the game]: his knowledge of how good his
/// reads are. 50 games (seeds 5000–5049), every infielder's reads of balls passing within 3 m
/// of his full stretch with no play for him in the infield, his estimate against the same
/// estimate made on the ball's true path. Half the 16–84% spread: 0.19 m at 0.3–0.5 s to go,
/// 0.53 at 0.5–0.75, 0.99 at 0.75–1, 1.50 at 1–1.5, 2.15 at 1.5–3
/// (docs/calibration/2026-12-22-keep-after-it.md).
const PASS_SIGMA_MPS: f64 = 1.2;
/// The least chance of getting his glove to the ball for which he keeps after it, and lays out
/// [E]: "if he thinks he might get it". At half a second to go, about 0.5 m past his full
/// stretch.
const MIGHT_GET_P: f64 = 0.2;
/// Before the first hop a middle infielder already running gives his read this much room
/// for error [E], in standard deviations. Another step costs less than a missed dive.
const KEEP_RUNNING_SIGMAS: f64 = 2.0;

/// How a ball goes by a man who runs at it and lays out for it, by one read of its path.
#[derive(Clone, Copy, Debug)]
pub(super) struct Pass {
    /// When, and where on the ground, his glove comes nearest the ball at full stretch.
    pub t: f64,
    pub at: Vec3,
    /// How far short of it his glove is then, m (≤ 0: he gets there).
    pub short: f64,
}

impl Pass {
    /// Whether, `now`, he thinks he might get it.
    fn might_get(&self, now: f64) -> bool {
        phi(-self.short / (PASS_SIGMA_MPS * (self.t - now)).max(1e-6)) >= MIGHT_GET_P
    }
}

/// The men who keep after a ball: the first baseman to the shortstop, with the outfield behind
/// them. The pitcher is finishing his delivery and the catcher has the plate.
const fn keeps_after(i: usize) -> bool {
    2 <= i && i <= 5
}

impl Sim<'_> {
    /// How the ball on `path` goes by fielder `i` while it is in the infield: he runs at it from
    /// how he is moving now and lays out from now on (or since he first knew he must dive).
    /// `None` when no part of it is low enough to dive for, and fast enough not to be walked up
    /// to, in the infield.
    pub(super) fn pass_by(&self, i: usize, path: &BallPath) -> Option<Pass> {
        let (fd, start) = self.planning_state(i);
        self.pass_from(&fd, start, fd.must_dive_since.min(start), path)
    }

    /// [`Self::pass_by`] as a teammate judges it, on the teammate's read `pred`: from `j`'s
    /// visible position and velocity, at his known speed, laying out from now on or once his
    /// known reaction time is over (as [`Self::seen_intercept`]). When `j` himself knew that he
    /// must dive is his own affair and is not used.
    fn seen_pass(&self, j: usize, pred: &BallPath) -> Option<Pass> {
        let fd = &self.f[j];
        let start = self.t.max(self.inp.t_contact + fd.a.reaction);
        self.pass_from(fd, start, start, pred)
    }

    /// [`Self::pass_by`] for a body in state `fd` that can start at `start` and lays out from
    /// `since` on.
    fn pass_from(&self, fd: &Fielder, start: f64, since: f64, path: &BallPath) -> Option<Pass> {
        const STEP: f64 = 0.03;
        let mut best: Option<Pass> = None;
        let mut t = start + DT;
        while t <= path.t_end() {
            let (b, v) = path.at(t);
            if m::hypot(b.x, b.y) > INFIELD_BREAK_R || v.norm() <= LUNGE_MIN_MPS {
                break;
            }
            if b.z <= DIVE_MAX_Z && beyond_reach_over_wall(self.inp.field, b) <= 0.0 {
                let lunge_s = (t - since).clamp(0.0, DIVE_LUNGE_S);
                let short = dive_reach::planned_gap(self.inp.field, fd, b, t - start, lunge_s);
                if best.is_none_or(|p| short < p.short) {
                    best = Some(Pass {
                        t,
                        at: Vec3::new(b.x, b.y, 0.0),
                        short,
                    });
                }
            }
            t += STEP;
        }
        best
    }

    /// The ball infielder `i` keeps after (agent-models §5.3): by his own read of it he has no
    /// play in the infield (nor one on his feet as soon as he would be up from a dive), but he
    /// might get his glove to it as it passes. He leaves it to an
    /// infielder who by his own estimate fields it in the infield (and is not known to be on
    /// another job). With a force still to be made at second, the middle infielder with the
    /// worse chance leaves it to his partner and has the bag: he judges the two of them alike,
    /// by what can be seen of each.
    pub(super) fn long_shot(&self, i: usize) -> Option<Pass> {
        #[cfg(test)]
        if tests::NO_KEEP_AFTER.with(|c| c.get()) {
            return None;
        }
        if i >= 6 {
            return self.fly_shot(i);
        }
        let fd = &self.f[i];
        if !keeps_after(i)
            || !matches!(self.ball, Ball::Free { .. })
            || fd.read_ball != self.ball_gen
            || (fd.dove && self.t < fd.ready_at)
        {
            return None;
        }
        let inside = |p: Vec3| m::hypot(p.x, p.y) < INFIELD_BREAK_R;
        let pred = fd.belief.as_ref()?;
        let pass = self.pass_by(i, pred)?;
        if !pass.might_get(self.t) && !self.keeps_running(i, pred, pass) {
            return None;
        }
        if fd.t_int.is_finite() && (inside(fd.int_pt) || fd.t_int - pass.t <= DIVE_GETUP_S) {
            return None;
        }
        let free = |j: usize| !matches!(self.known(j), (false, _, true));
        if (0..6).any(|j| j != i && free(j) && inside(self.seen_intercept(j, pred).1)) {
            return None;
        }
        if (i == 3 || i == 5) && self.force_pending_at_second() && free(8 - i) {
            let mine = self.seen_pass(i, pred).map_or(f64::INFINITY, |p| p.short);
            let theirs = self.seen_pass(8 - i, pred);
            if theirs.is_some_and(|p| {
                p.might_get(self.t) && (p.short < mine || (p.short == mine && 8 - i < i))
            }) {
                return None;
            }
        }
        Some(pass)
    }

    /// A poor read just before the bounce can move his next intercept all the way to
    /// the wall. Stay on the ball's line until he sees the hop, while the miss is within
    /// his read error. Leave the usual decisions on a force, a new chase and a dive alone.
    fn keeps_running(&self, i: usize, pred: &BallPath, pass: Pass) -> bool {
        let left = pass.t - self.t;
        matches!(i, 3 | 5)
            && self.f[i].role == Role::Chase
            && self.ball_gen == 0
            && left > DIVE_LUNGE_S
            && pass.short <= KEEP_RUNNING_SIGMAS * PASS_SIGMA_MPS * left
            && self.ball_still_up()
            && pred.first_bounce().is_some_and(|(down, _, _)| {
                down < pass.t && down - self.inp.t_contact < GROUNDER_BOUNCE_S
            })
            && !self.force_pending_at_second()
    }

    /// Infielder `i`, going for the ball, decides to lay out for it (looked at every
    /// [`DIVE_READ_S`], with the lunge's time or less to go): no play for him on his feet in the
    /// infield by his read, nor one as soon as he would be up, and he might get his glove to it. Once decided he goes, wherever
    /// the ball then passes.
    pub(super) fn commits_to_dive(&self, i: usize) -> bool {
        let fd = &self.f[i];
        #[cfg(test)]
        if tests::NO_KEEP_AFTER.with(|c| c.get()) {
            return false;
        }
        if !keeps_after(i) || fd.dove || fd.read_ball != self.ball_gen {
            return false;
        }
        let Some(pred) = fd.belief.as_ref() else {
            return false;
        };
        let Some(pass) = self
            .pass_by(i, pred)
            .filter(|p| p.t - self.t <= DIVE_LUNGE_S && p.might_get(self.t))
        else {
            return false;
        };
        // On his feet: a play in the infield, or the ball run down by the time he would be up.
        !self.intercept_scan(i, pred).0.is_some_and(|(t, p)| {
            m::hypot(p.x, p.y) < INFIELD_BREAK_R || t - pass.t <= DIVE_GETUP_S
        })
    }

    /// An infielder keeping after a ball that he no longer thinks he might get, or that has
    /// gone by him, decides again what to do.
    pub(super) fn end_long_shots(&mut self) {
        for i in 2..9 {
            let fd = &self.f[i];
            if fd.role != Role::Chase || fd.after.is_none() || (fd.dove && self.t < fd.ready_at) {
                continue;
            }
            let gone = fd.after.is_some_and(|p| self.t > p.t + DT) && !fd.laying_out;
            if gone || (fd.read_at == self.t && !fd.laying_out && self.long_shot(i).is_none()) {
                self.f[i].after = None;
                let d = self.decide(i);
                self.apply(i, d);
            }
        }
    }

    /// Whether infielder `i`, decided on his dive, leaves his feet now: the ball, still low, is
    /// as near him as it will come, and his glove does not get there.
    pub(super) fn dives_short(&self, i: usize, b: Vec3) -> bool {
        let fd = &self.f[i];
        if !fd.laying_out
            || fd.role != Role::Chase
            || fd.dove
            || !matches!(self.ball, Ball::Free { .. })
            || !(0.0..=DIVE_MAX_Z).contains(&b.z)
        {
            return false;
        }
        // A fly he laid out for has come down in front of his glove.
        if i >= 6
            && matches!(&self.ball, Ball::Free { path, .. } if path.bounces.first().is_some_and(|x| x.0 <= self.t + DT))
        {
            return true;
        }
        let (bn, _) = self.ball_at(self.t + DT);
        let (pn, _) = fielder_step(fd, self.t, self.inp.t_contact);
        m::hypot(bn.x - pn.x, bn.y - pn.y) >= m::hypot(b.x - fd.pos.x, b.y - fd.pos.y)
    }

    /// He lays out at the ball at `b` and it goes by his glove: down until he is up, like any
    /// missed dive. Then he decides again: with an outfielder going for it, he is done.
    pub(super) fn dive_short(&mut self, i: usize, b: Vec3) {
        let fd = &mut self.f[i];
        let to = Vec3::new(b.x - fd.pos.x, b.y - fd.pos.y, 0.0);
        let at = fd.pos + to * ((REACH + DIVE) / to.norm().max(1e-9)).min(1.0);
        let land = lunge_land(self.inp.field, fd.pos, at);
        (fd.dove, fd.took_diving, fd.ready_at) = (true, false, self.t + DIVE_GETUP_S);
        fd.lunge = Some((self.t, fd.pos, land));
        fd.blocked_until = scramble_at(fd);
        (fd.after, fd.laying_out) = (None, false);
        self.out.dives.push((self.t, fd.id, fd.pos, land));
        let d = self.decide(i);
        self.apply(i, d);
    }
}
