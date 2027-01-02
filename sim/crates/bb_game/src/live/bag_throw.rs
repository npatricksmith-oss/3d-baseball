//! A throw to a man holding a base (agent-models §5.8, issue #908): when he leaves the bag for
//! it with a force there, and how he takes one that skips up to him.
use super::*;

/// How far to one side of its spot an infielder's throw typically passes, as a fraction of its
/// length: 1.3–1.4° for every kind of throw together (Statcast 2024, 20,386 throws to first).
const SIDE_MISS_FRAC: f64 = 0.024;
/// The same up and down at the bag: 0.6 m on a 35 m throw (the same throws).
const HEIGHT_MISS_FRAC: f64 = 0.017;
/// ... and at least this for the shortest throws, m [E].
const LEAST_MISS_M: f64 = 0.2;
/// The highest throw a man at a base takes, off his feet with one hand, m. In 2024 first
/// basemen held 99% of the throws that came in at 2.4 to 2.5 m, half at 3.0 m and a quarter of
/// the higher ones.
pub(crate) const JUMP_CATCH_Z: f64 = 2.75;
/// Off the bag he goes to have the throw at this share of his ordinary reach, with something to
/// spare for his misread [E].
const OFF_BAG_REACH: f64 = 0.7;
/// A throw that comes down farther than this from the bag he goes to meet, m [E].
const HOP_M: f64 = 6.0;
/// ... or, a long throw for a tag, which is meant to come in on a hop, farther than this, m [E].
pub(super) const LONG_HOP_M: f64 = 15.0;
/// ... and so he does one that is slower than this off the ground, m/s [E].
const HOP_MIN_MPS: f64 = 5.0;

/// Where a man holds his glove ready for a throw, m.
const CHEST_Z: f64 = 1.2;

/// A throw on its way along the ground to a man who keeps the bag.
#[derive(Clone, Copy, Debug)]
pub(super) struct Hop {
    pub receiver: usize,
    pub base: u8,
    /// When it came down.
    pub landed: f64,
}

/// Where a man on a bag believes a throw will pass it.
#[derive(Clone, Copy, Debug)]
pub(super) struct BagRead {
    /// To the side of the bag, across the throw.
    pub side: Vec3,
    /// Its height there.
    pub z: f64,
    /// Predicted velocity at first, from his noisy observation and expected spin.
    pub velocity: Vec3,
    /// Predicted point and outgoing velocity on the dirt. The player
    /// cannot see the actual slope error in a future rebound.
    pub bounce: Option<(Vec3, Vec3)>,
    pub seconds_to_bag: f64,
}

/// The first baseman's mitt is longer than an infielder's glove: 12.5 to 13 in. against 11.25 to
/// 11.75 in. (homerunsports.com/blogs/news/choosing-the-right-glove; Mizuno 12 to 13 and 11.25 to 12).
/// The ball may be this much farther from the middle of it for the same catch. On the ground it
/// gives him nothing: he misses as many ground balls as the others.
const FIRST_MITT: f64 = 11.5 / 13.0;

/// How the glove of `fielder` scales his error with a ball in the air.
pub(crate) fn mitt(fielder: AgentId) -> f64 {
    if fielder & 0x7f == 3 { FIRST_MITT } else { 1.0 }
}

/// What a man at a base does with a throw he gets to, on a steal or a pickoff.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OnThrow {
    Held,
    /// Off his glove, but in front of him.
    Dropped,
    Past,
}

/// The glove on a throw he takes on his feet: the model of every other catch
/// ([`glove_sigma_mult`]). He has seen it on its last way for `view` s, since it left the hand
/// or came off the ground, and it passes `side` m from the bag.
pub(crate) fn glove_on_throw(hands: f64, view: f64, side: f64, r: &mut KeyedRng) -> OnThrow {
    let sg = hands * glove_sigma_mult(view, side, Take::Standing);
    let d = sg * m::hypot(r.truncated_normal(4.0), r.truncated_normal(4.0));
    if d <= POCKET {
        OnThrow::Held
    } else if d <= RIM {
        OnThrow::Dropped
    } else {
        OnThrow::Past
    }
}

impl Sim<'_> {
    /// The read of the man who holds first for a force, once he has seen the throw's way.
    pub(super) fn first_base_read(&mut self) -> Option<BagRead> {
        let Ball::Thrown {
            path,
            read_err,
            receiver,
            to_base: 1,
            relay: false,
            ..
        } = &self.ball
        else {
            return None;
        };
        let hand = path.first();
        if self.t < hand.t + self.f[*receiver].a.reaction || !self.wants_bag_stretch(1) {
            return None;
        }
        let from = hand.s.r;
        let ((p, mut v), (sp, mut sv)) = self.throw_look(*receiver, *read_err, hand.t);
        if self.physical_flight() {
            // Compare the last tenth of a second of noisy positions to
            // the flight the player expected from his earlier look. A
            // consistent miss in direction shows up as drift [E].
            let w = self.expected_spin(v);
            let reads = &mut self.race.as_mut().unwrap().looks;
            while reads.front().is_some_and(|(t, _)| self.t - t > 0.10 + 1e-9) {
                reads.pop_front();
            }
            reads.push_back((self.t, BallState { r: p, v, w }));
            let (at, earlier) = reads[0];
            let age = self.t - at;
            if age >= 0.05 {
                let projected = fly_throw(self.inp.env, earlier, at, age + 0.01);
                if projected.last().t >= self.t {
                    let (expected, velocity) = projected.at(self.t);
                    let tracked = velocity + (p - expected) / age;
                    let gain = (age / 0.10).min(1.) * 0.85;
                    v = v.lerp(tracked, gain);
                    sv = m::hypot((1. - gain) * sv, gain * sp / age);
                }
            }
        }
        Some(self.bag_read(base_pos(1), from, (p, v), (sp, sv)))
    }

    /// Where the man at `bag` believes the throw he sees at `p`, moving at `v`, will pass it.
    /// `sp` and `sv` are the errors of his look across the throw; half of them up and down
    /// (`throw_look`). He weighs the look against where throws of this length mostly come.
    pub(super) fn bag_read(
        &self,
        bag: Vec3,
        from: Vec3,
        (p, v): (Vec3, Vec3),
        (sp, sv): (f64, f64),
    ) -> BagRead {
        let len = m::hypot(bag.x - from.x, bag.y - from.y);
        let vh = m::hypot(v.x, v.y).max(5.0);
        let u = Vec3::new(v.x, v.y, 0.0) * (1.0 / vh);
        let to = Vec3::new(bag.x - p.x, bag.y - p.y, 0.0);
        let side = u * to.dot(u) - to;
        let along = to.dot(u).max(0.0);
        let sd = m::hypot(sp, sv * along / vh);
        let weight = |spread: f64, sd: f64| {
            let usual = (spread * len).max(LEAST_MISS_M);
            usual * usual / (usual * usual + sd * sd)
        };
        let side = side * weight(SIDE_MISS_FRAC, sd);
        let w = self.expected_spin(v);
        let r = Vec3::new(p.x, p.y, p.z.max(self.inp.env.ball.radius));
        let pred = fly_throw(
            self.inp.env,
            BallState { r, v, w },
            self.t,
            along / vh + 0.5,
        );
        let at = pred.knots.iter().find(|k| (k.s.r - r).dot(u) >= along);
        // The legacy reach check takes the first sample beyond the
        // bag. For the moving mitt use the plane itself. On a descending
        // throw a full physics step can amount to several cm of height.
        let mut z = at.map_or(0., |k| k.s.r.z);
        let mut velocity = at.map_or(v, |k| k.s.v);
        let mut bounce = None;
        if self.physical_flight() {
            let k = at.unwrap_or_else(|| pred.last());
            let past = (k.s.r - r).dot(u) - along;
            let time = k.t - past / k.s.v.dot(u).max(1.);
            if at.is_some() {
                let (point, vel) = pred.at(time);
                z = point.z;
                velocity = vel;
            } else if pred.stop == Some(0) {
                // Preserve the incoming line too. The glove might meet
                // the ball out in front, before this predicted hop.
                velocity = k.s.v;
                z = k.s.r.z + velocity.z * (time - k.t);
                let surface = self.inp.field.surface_at(k.s.r.x, k.s.r.y);
                let up = bb_physics::ground::bounce(self.inp.env, k.s, &surface, (0., 0.));
                bounce = Some((k.s.r - bag, up.v));
            }
        }
        BagRead {
            side,
            velocity,
            bounce,
            seconds_to_bag: along / vh,
            z: FIRST_AIM_Z + (z - FIRST_AIM_Z) * weight(HEIGHT_MISS_FRAC, 0.5 * sd),
        }
    }

    /// Where the man who holds `bag` for a force stands for a throw he reads as `read`: on the
    /// bag as long as he believes he can reach the throw from it, else only as far off it as he
    /// must go. `None` when he believes it goes over him: he turns and runs it down.
    pub(super) fn bag_spot(&self, bag: Vec3, read: &BagRead) -> Option<Vec3> {
        let bag = Vec3::new(bag.x, bag.y, 0.0);
        if read.z > JUMP_CATCH_Z {
            return None;
        }
        let side = m::hypot(read.side.x, read.side.y);
        let reach = RECEIVE_REACH.max(stretch_at_height(
            RECEIVE_REACH + BAG_STRETCH_GAIN_M,
            read.z,
        ));
        if side <= reach {
            return Some(bag);
        }
        Some(bag + read.side * ((side - OFF_BAG_REACH * RECEIVE_REACH) / side))
    }

    /// The throw in the air has come down with state `s`: whether the man it was thrown to
    /// stays on his bag and takes it on the hop. He goes by the way it comes off the ground.
    pub(super) fn takes_on_the_hop(&self, s: BallState) -> Option<Hop> {
        let Ball::Thrown {
            receiver,
            to_base: base,
            relay: false,
            ..
        } = self.ball
        else {
            return None;
        };
        let tag = self.tag_play_at(base);
        if !(1..=4).contains(&base) || !(tag || self.force_pending_at(base)) {
            return None;
        }
        let farthest = if tag { LONG_HOP_M } else { HOP_M };
        let bag = base_pos(base);
        let on_bag = |p: Vec3| m::hypot(p.x - bag.x, p.y - bag.y) < BAG_TOUCH_M;
        let fd = &self.f[receiver];
        let (side, along) = passes(bag, s);
        let reach = RECEIVE_REACH + BAG_STRETCH_GAIN_M;
        (on_bag(fd.pos)
            && on_bag(fd.target)
            && side <= reach
            && (0.0..=farthest).contains(&along)
            && m::hypot(s.v.x, s.v.y) >= HOP_MIN_MPS)
            .then_some(Hop {
                receiver,
                base,
                landed: self.t,
            })
    }

    /// The hop is over once the ball has gone by the man or has all but stopped: everybody plays
    /// it as a loose ball then.
    pub(super) fn end_hop(&mut self) {
        let Some(hop) = self.hop else { return };
        let (r, v) = self.ball_at(self.t);
        let (_, along) = passes(
            self.f[hop.receiver].pos,
            BallState {
                r,
                v,
                w: Vec3::ZERO,
            },
        );
        if matches!(self.ball, Ball::Free { .. })
            && along >= -RECEIVE_REACH
            && m::hypot(v.x, v.y) >= LUNGE_MIN_MPS
        {
            return;
        }
        self.hop = None;
        if matches!(self.ball, Ball::Free { .. }) {
            self.ball_since = self.t;
            #[cfg(test)]
            iso_check(self, "new_ball_assign");
            self.assign();
        }
    }
}

/// How far out from his chest a man at `pos` has to put his glove for a throw at `b` moving at
/// `v`: across its path only. Meeting it farther out in front is no reach to the side.
pub(super) fn across_from_chest(pos: Vec3, b: Vec3, v: Vec3) -> f64 {
    let from = b - Vec3::new(pos.x, pos.y, CHEST_Z);
    let along = v.normalized();
    (from - along * from.dot(along)).norm()
}

/// How far to the side of `at` a ball in state `s` passes, and how far it still has to go.
fn passes(at: Vec3, s: BallState) -> (f64, f64) {
    let u = Vec3::new(s.v.x, s.v.y, 0.0).normalized();
    let to = Vec3::new(at.x - s.r.x, at.y - s.r.y, 0.0);
    ((to.x * u.y - to.y * u.x).abs(), to.dot(u))
}
