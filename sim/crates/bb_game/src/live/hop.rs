//! The hop a man takes a ball on (agent-models §5.4, "The hop";
//! docs/calibration/2026-12-26-fielding-techniques.md).
//!
//! A ball never comes off the ground quite true. His glove goes where a true hop would have
//! gone, until his eyes have caught up with the real one. So a ball met just off the ground has
//! had no room to go astray, one met long after its bounce he has seen, and the hop in between
//! is the hard one. Coaches say the same: "long hop or short hop, never the in-between hop".
use super::*;
use bb_math::units::G;
use bb_physics::ground::{Segment, bounce_on, grade_at};

/// Where a man meets a ball on the ground, m in front of his body's middle [E]: bent over with
/// his hands out in front, where he sees ball and glove together, and not so far out that he
/// loses his balance.
const FRONT_M: f64 = 0.55;
/// The farthest out in front that he can take it so, m [E]: a little short of his reach at the
/// ground (`FLOOR_REACH`).
const FRONT_MAX_M: f64 = 0.75;
/// The glove's error of average hands (`FielderAttrs::hands`), m.
const HANDS_50: f64 = 0.0165;

/// How much of a hop a man with `hands` has not caught up with `age` s after the bounce: for
/// average hands the same share of a ball's new path that a catcher misses (`VIEW_NEED_S`).
fn unseen(hands: f64, age: f64) -> f64 {
    hands / HANDS_50 * phi((VIEW_NEED_S - age) / VIEW_SPREAD_S)
}

/// The last ground touch on `path` by `t`: the ball as it came down, and as it came off.
fn last_hop(path: &BallPath, t: f64) -> Option<(f64, BallState, Vec3)> {
    let mut found = None;
    for pair in path.segments.windows(2) {
        let Segment::Flight {
            tr,
            end: SegmentEnd::Ground,
        } = &pair[0]
        else {
            continue;
        };
        let down = tr.last();
        if down.t > t {
            break;
        }
        let off = match &pair[1] {
            Segment::Flight { tr, .. } => tr.first().s.v,
            Segment::Roll { v0, .. } => *v0,
        };
        found = Some((down.t, down.s, off));
    }
    found
}

/// How far a ball that comes off the ground at `v` has gone after `age` s.
fn hopped(v: Vec3, age: f64) -> Vec3 {
    let z = (v.z * age - 0.5 * G * age * age).max(0.0);
    Vec3::new(v.x * age, v.y * age, z)
}

impl Sim<'_> {
    /// How far from the ball fielder `i`'s glove goes because the hop was not true, m (across the
    /// ball's path: level, then up).
    pub(super) fn bad_hop(&self, i: usize) -> [f64; 2] {
        let Ball::Free { path, .. } = &self.ball else {
            return [0.0; 2];
        };
        let Some((at, down, off)) = last_hop(path, self.t) else {
            return [0.0; 2];
        };
        let age = self.t - at;
        let share = unseen(self.f[i].a.hands, age);
        if share < 1e-3 {
            return [0.0; 2];
        }
        let field = self.inp.field;
        let ground = field.surface_at(down.r.x, down.r.y);
        let slope = grade_at(field, down);
        let fair_hop = bounce_on(self.inp.env, down, &ground, (0.0, 0.0), slope);
        let astray = hopped(fair_hop.v, age) - hopped(off, age);
        let (b, bv) = self.ball_at(self.t);
        let (_, _, level, up) = sight_frame(b, b + bv);
        [astray.dot(level) * share, astray.dot(up) * share]
    }

    /// The spread up and down of the hops that fielder `i` may get if he takes the ball at `t` by
    /// his read `path`, m: he knows how rough the ground is, not what the next hop will do.
    pub(super) fn hop_spread(&self, i: usize, path: &BallPath, t: f64) -> f64 {
        let last =
            |v: &[(f64, f64, f64)], from: f64| v.iter().rfind(|x| x.0 > from && x.0 <= t).copied();
        let seen = match &self.ball {
            Ball::Free { path, .. } => path.bounces.iter().rfind(|x| x.0 <= self.t).copied(),
            _ => None,
        };
        let Some((at, x, y)) = last(&path.bounces, self.t + 1e-9).or(seen) else {
            return 0.0;
        };
        let age = t - at;
        let share = unseen(self.f[i].a.hands, age);
        if share < 1e-3 {
            return 0.0;
        }
        let ground = self.inp.field.surface_at(x, y);
        let v = path.at(t).1;
        ground.roughness * (1.0 + ground.e_ref) * m::hypot(v.x, v.y) * age * share
    }

    /// Whether fielder `i` takes a ball on the ground now, as near as he can to its place in
    /// front of him (`Some(true)`), or lets it come on (`Some(false)`). `None`: it does not come
    /// at him from in front, and he takes it where it passes closest to him.
    pub(super) fn takes_in_front(&self, i: usize) -> Option<bool> {
        let fd = &self.f[i];
        let (b, bv) = self.ball_at(self.t);
        let rel = Vec3::new(bv.x - fd.vel.x, bv.y - fd.vel.y, 0.0);
        let closing = rel.norm();
        if closing < LUNGE_MIN_MPS || m::hypot(bv.x, bv.y) < LUNGE_MIN_MPS {
            return None;
        }
        let u = rel * (1.0 / closing);
        let to_him = Vec3::new(fd.pos.x - b.x, fd.pos.y - b.y, 0.0);
        let front = to_him.dot(u);
        let side = (to_him - u * front).norm();
        // How far out in front he can still get his glove this far to the side.
        let far = m::sqrt((FRONT_MAX_M * FRONT_MAX_M - side * side).max(0.0));
        if front <= 0.0 {
            return None;
        }
        let place = FRONT_M.min(far);
        let next = front - closing * DT;
        Some(front <= far && (front - place).abs() <= (next - place).abs())
    }
}
