//! First contact of a free throw with the two live players. Joints and the
//! pocket travel along their chords. Cleats turn about their sole centres.
//! The ball follows the physics trajectory, including its curvature.
//! A pocket entry starts closure. It does not establish possession.

pub use super::first_base::CLOSE_S;
use super::first_base::{
    Contact,
    ball_body::BODY_E_N,
    glove,
    impact::{Bone, bones},
};
use super::first_base_motion::Frame;
use crate::body::{
    Pose, geometry,
    locomotion::{Foot, Stance},
};
use bb_math::{Vec3, m};
use bb_physics::Trajectory;
use std::ops::{Add, Mul};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Pocket,
    Rim,
    Receiver,
    Runner,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    /// Seconds on the live play clock.
    pub t: f64,
    pub kind: Kind,
    /// Ball centre in world coordinates at contact.
    pub point: Vec3,
    /// Post-impact velocity, or the carrying surface's velocity on entry.
    pub velocity: Vec3,
    pub incoming: Vec3,
    /// Incoming angular velocity in rad/s. A frictionless rebound applies
    /// no torque to the ball, so it keeps this spin on its loose flight.
    pub spin: Vec3,
}

fn fraction(a: &Frame, b: &Frame, t: f64) -> f64 {
    if b.t <= a.t {
        0.
    } else {
        ((t - a.t) / (b.t - a.t)).clamp(0., 1.)
    }
}

/// Pocket centre relative to first, on the same path used for contact.
/// Carrying a ball requires two valid receiver poses.
pub fn glove_at(a: &Frame, b: &Frame, t: f64) -> Vec3 {
    let pocket = |f: &Frame| f.receiver_pose.expect("missing carrying pose").pocket;
    pocket(a).lerp(pocket(b), fraction(a, b, t))
}

// Subdivide a Bézier curve at its midpoint by de Casteljau's algorithm.
// A segment lies inside the convex hull of its control points. This lets
// us reject clear intervals without skipping a hit between two clear ends.
fn split<T, const N: usize>(mut controls: [T; N]) -> ([T; N], [T; N])
where
    T: Copy + Add<Output = T> + Mul<f64, Output = T>,
{
    let mut left = controls;
    let mut right = controls;
    for i in 1..N {
        for j in 0..N - i {
            controls[j] = (controls[j] + controls[j + 1]) * 0.5;
        }
        left[i] = controls[0];
        right[N - 1 - i] = controls[N - 1 - i];
    }
    (left, right)
}

// Relative to a linearly moving feature, the cubic remains cubic.
type Curve = [Vec3; 4];
fn line(a: Vec3, b: Vec3) -> Curve {
    [a, a.lerp(b, 1. / 3.), a.lerp(b, 2. / 3.), b]
}

// A moving convex shape. Its vertices are interpolated over the interval.
// Capsules use their axis here and add their radius to the ball's radius.
trait Shape: Copy {
    fn at(self, b: Self, u: f64) -> Self;
    fn nearest(self, point: Vec3) -> Vec3;
    fn extent(self, axis: Vec3) -> f64;
    /// Upper bound on a vertex's departure from its chord.
    fn curvature(self, _b: Self) -> f64 {
        0.
    }
    /// Track the same material point, not the projection of a moving ball.
    fn displacement(self, b: Self, u: f64, point: Vec3) -> Vec3;
}

fn along(a: Vec3, b: Vec3, point: Vec3) -> f64 {
    let axis = b - a;
    ((point - a).dot(axis) / axis.norm_sq().max(1e-20)).clamp(0., 1.)
}

impl Shape for Bone {
    fn at(self, b: Self, u: f64) -> Self {
        Bone(self.0.lerp(b.0, u), self.1.lerp(b.1, u), self.2, self.3)
    }
    fn nearest(self, p: Vec3) -> Vec3 {
        self.0.lerp(self.1, along(self.0, self.1, p))
    }
    fn extent(self, n: Vec3) -> f64 {
        n.dot(self.0).max(n.dot(self.1))
    }
    fn displacement(self, b: Self, u: f64, p: Vec3) -> Vec3 {
        let at = self.at(b, u);
        (b.0 - self.0).lerp(b.1 - self.1, along(at.0, at.1, p))
    }
}

#[derive(Clone, Copy)]
pub(super) struct Cleat {
    sole: Vec3,
    toe: Vec3,
    length: f64,
}

impl Cleat {
    pub(super) fn new(foot: Foot, length: f64) -> Self {
        Self {
            sole: foot.sole,
            toe: foot.forward,
            length,
        }
    }

    fn turn(self, b: Self) -> f64 {
        m::atan2(self.toe.cross(b.toe).z, self.toe.dot(b.toe))
    }

    pub(super) fn outline(self) -> [Vec3; 8] {
        let left = Vec3::Z.cross(self.toe);
        geometry::CLEAT.map(|[x, y]| {
            self.sole + self.toe * (self.length * x) + left * (geometry::SHOE_WIDTH * y)
        })
    }
}

impl Shape for Cleat {
    fn at(self, b: Self, u: f64) -> Self {
        Self {
            sole: self.sole.lerp(b.sole, u),
            toe: self.toe.rotate(Vec3::Z, self.turn(b) * u),
            ..self
        }
    }

    fn nearest(self, p: Vec3) -> Vec3 {
        let vertices = self.outline();
        let mut inside = true;
        let mut best = vertices[0];
        for (i, a) in vertices.iter().copied().enumerate() {
            let b = vertices[(i + 1) % vertices.len()];
            inside &= (b - a).cross(p - a).z >= 0.;
            let edge = a.lerp(b, along(a, b, p));
            if (edge - p).norm_sq() < (best - p).norm_sq() {
                best = edge;
            }
        }
        let mut near = if inside { p } else { best };
        near.z = p.z.clamp(self.sole.z, self.sole.z + geometry::SHOE_HEIGHT);
        near
    }

    fn extent(self, n: Vec3) -> f64 {
        self.outline()
            .into_iter()
            .map(|p| p.dot(n))
            .fold(f64::NEG_INFINITY, f64::max)
            + geometry::SHOE_HEIGHT * n.z.max(0.)
    }

    fn displacement(self, b: Self, u: f64, p: Vec3) -> Vec3 {
        let arm = p - self.sole.lerp(b.sole, u);
        b.sole - self.sole + Vec3::Z.cross(arm) * self.turn(b)
    }

    fn curvature(self, b: Self) -> f64 {
        // Linear interpolation error is at most max |second derivative|/8.
        let angle = self.turn(b);
        0.5 * (self.length + geometry::SHOE_WIDTH) * angle * angle / 8.
    }
}

// Find first entry. A separating plane at the start is sufficient to rule
// out this interval if every ball control point clears the corresponding
// interpolated support plane. Otherwise search the earlier half first.
fn entry<S: Shape>(ball: Curve, a: S, b: S, radius: f64, depth: u8) -> Option<f64> {
    let d = ball[0] - a.nearest(ball[0]);
    let distance = d.norm();
    if distance <= radius + 1e-10 {
        return Some(0.);
    }
    let n = d / distance;
    let pad = a.curvature(b);
    let lo = a.extent(n) + radius + pad;
    let hi = b.extent(n) + radius + pad;
    if ball
        .iter()
        .enumerate()
        .all(|(i, p)| p.dot(n) > lo + (hi - lo) * (i as f64 / 3.))
    {
        return None;
    }
    if depth == 0 {
        return ((ball[3] - b.nearest(ball[3])).norm() <= radius + 1e-10).then_some(1.);
    }
    let (l, r) = split(ball);
    let mid = a.at(b, 0.5);
    entry(l, a, mid, radius, depth - 1)
        .map(|u| u * 0.5)
        .or_else(|| entry(r, mid, b, radius, depth - 1).map(|u| 0.5 + u * 0.5))
}

/// Linear sphere sweep for a closed glove against the same body capsules.
/// Return a fraction of the interval, including zero for initial overlap.
pub(super) fn capsule_hit(centres: [Vec3; 2], a: Bone, b: Bone, radius: f64) -> Option<f64> {
    entry(line(centres[0], centres[1]), a, b, radius + a.2, 32)
}

pub(super) fn cleat_hit(
    centres: [Vec3; 2],
    a: Foot,
    b: Foot,
    length: f64,
    radius: f64,
) -> Option<f64> {
    entry(
        line(centres[0], centres[1]),
        Cleat::new(a, length),
        Cleat::new(b, length),
        radius,
        32,
    )
}

// Signed distance to the moving opening, before normalizing the face.
// A cubic displacement dotted with a linear normal is a quartic. Its
// control points retain all crossings, including turns through edge-on.
fn depths(d: Curve, n: Vec3, m: Vec3) -> [f64; 5] {
    [
        d[0].dot(n),
        (d[0].dot(m) + 3. * d[1].dot(n)) * 0.25,
        (d[1].dot(m) + d[2].dot(n)) * 0.5,
        (3. * d[2].dot(m) + d[3].dot(n)) * 0.25,
        d[3].dot(m),
    ]
}

fn crossing(
    d: [f64; 5],
    lo: f64,
    hi: f64,
    depth: u8,
    classify: &impl Fn(f64) -> Option<Hit>,
) -> Option<Hit> {
    if d.iter().all(|&x| x > 0.) || d.iter().all(|&x| x < 0.) || d.windows(2).all(|p| p[0] <= p[1])
    {
        return None;
    }
    if depth == 0 {
        return if d[0] >= 0. && d[4] <= 0. {
            classify(if d[0] == 0. { lo } else { hi })
        } else {
            None
        };
    }
    let (a, b) = split(d);
    let mid = 0.5 * (lo + hi);
    crossing(a, lo, mid, depth - 1, classify).or_else(|| crossing(b, mid, hi, depth - 1, classify))
}

struct Interval<'a> {
    flight: &'a Trajectory,
    origin: Vec3,
    radius: f64,
    start: f64,
    end: f64,
    /// Fractions of the complete player tick at the two flight endpoints.
    from: f64,
    to: f64,
    tick: f64,
    ball: Curve,
    spin: [Vec3; 2],
}

impl Interval<'_> {
    fn time(&self, u: f64) -> f64 {
        self.start + u * (self.end - self.start)
    }

    fn glove(&self, a: &Frame, b: &Frame) -> Option<Hit> {
        let (p, q) = (a.receiver_pose?.pocket, b.receiver_pose?.pocket);
        let (n, m) = (a.glove_normal?, b.glove_normal?);
        self.opening((a.t, b.t), (p, q), (n, m))
    }

    /// The same opening for any glove. Times are the two body samples.
    fn opening(
        &self,
        (ta, tb): (f64, f64),
        (p, q): (Vec3, Vec3),
        (n, m): (Vec3, Vec3),
    ) -> Option<Hit> {
        let fraction = |t: f64| ((t - ta) / (tb - ta)).clamp(0., 1.);
        let centre = line(p.lerp(q, self.from), p.lerp(q, self.to));
        let offset = std::array::from_fn(|i| self.ball[i] - centre[i]);
        let mut depth = depths(offset, n.lerp(m, self.from), n.lerp(m, self.to));
        // World-to-local subtraction can leave a coincident end point a
        // few femtometres from the plane. Preserve that boundary crossing.
        for i in [0, 4] {
            if depth[i].abs() < 1e-12 {
                depth[i] = 0.;
            }
        }
        crossing(depth, 0., 1., 32, &|u| {
            let t = self.time(u);
            let (point, incoming) = self.flight.at(t);
            let raw = n.lerp(m, fraction(t));
            if raw.norm_sq() < 1e-12 {
                return None;
            }
            let face = raw.normalized();
            let offset = point - self.origin - p.lerp(q, fraction(t));
            // Transport the lip by the rotation of the face. Spin about
            // the face normal is unobserved and taken as zero.
            let omega = raw.cross(m - n) / (raw.norm_sq() * (tb - ta));
            let surface = (q - p) / (tb - ta) + omega.cross(offset);
            let relative = incoming - surface;
            let (kind, velocity) = match glove::classify(offset, relative, face) {
                Contact::Pocket => (Kind::Pocket, surface),
                Contact::Rim => (
                    Kind::Rim,
                    surface + glove::rim_velocity(relative, face, offset),
                ),
                Contact::Miss => return None,
            };
            Some(Hit {
                t,
                kind,
                point,
                incoming,
                spin: self.spin[0].lerp(self.spin[1], u),
                velocity,
            })
        })
    }

    fn solid<S: Shape>(&self, a: S, b: S, radius: f64, kind: Kind, best: &mut Option<Hit>) {
        let (start, end) = (a.at(b, self.from), a.at(b, self.to));
        let Some(u) = entry(self.ball, start, end, self.radius + radius, 32) else {
            return;
        };
        let t = self.time(u);
        if best.is_some_and(|hit| hit.t <= t) {
            return;
        }
        let (point, incoming) = self.flight.at(t);
        let centre = point - self.origin;
        let phase = self.from + u * (self.to - self.from);
        let near = a.at(b, phase).nearest(centre);
        let normal = (centre - near).normalized();
        // A flight knot can lie only a few ulps from the frame boundary.
        // Compute surface speed over the full body tick, even on that sliver.
        let surface = a.displacement(b, phase, near) / self.tick;
        let closing = (surface - incoming).dot(normal);
        if closing <= 0. {
            return;
        }
        *best = Some(Hit {
            t,
            kind,
            point,
            incoming,
            spin: self.spin[0].lerp(self.spin[1], u),
            velocity: incoming + normal * ((1. + BODY_E_N) * closing),
        });
    }

    fn body(&self, from: (&Pose, Stance), to: (&Pose, Stance), kind: Kind, best: &mut Option<Hit>) {
        let (p, a) = from;
        let (q, b) = to;
        // The thigh is a fixed-length segment even during a full sprint.
        let h =
            (p.throwing.hip - p.throwing.knee).norm() * geometry::STATURE_MM / geometry::THIGH_MM;
        // Even a straight arm from a tilted trunk or a leg plus the toe
        // spans less than one stature from the pelvis. Reject a whole body
        // only if every control point clears this moving support plane.
        let hips = |p: &Pose| p.throwing.hip.lerp(p.receiving.hip, 0.5);
        let mid = |u| hips(p).lerp(hips(q), u);
        let centres = line(mid(self.from), mid(self.to));
        let axis = (self.ball[0] - centres[0]).normalized();
        if self
            .ball
            .iter()
            .zip(centres)
            .all(|(point, centre)| (*point - centre).dot(axis) > h + self.radius)
        {
            return;
        }
        for (start, end) in bones(p, h).into_iter().zip(bones(q, h)) {
            self.solid(start, end, start.2, kind, best);
        }
        let length = h * geometry::SOLE_MM / geometry::STATURE_MM;
        for (start, end) in [(a.left, b.left), (a.right, b.right)] {
            if self.ball.iter().all(|ball| {
                ball.z > start.sole.z.max(end.sole.z) + geometry::SHOE_HEIGHT + self.radius
            }) {
                continue;
            }
            self.solid(
                Cleat::new(start, length),
                Cleat::new(end, length),
                0.,
                kind,
                best,
            );
        }
    }
}

/// The first incoming contact between adjacent player frames. Only flight
/// knots in the overlap are considered. A clamped endpoint is never swept.
pub fn sweep(
    previous: &Frame,
    current: &Frame,
    flight: &Trajectory,
    origin: Vec3,
    ball_radius: f64,
) -> Option<Hit> {
    if current.t <= previous.t || flight.knots.len() < 2 {
        return None;
    }
    let first = flight
        .knots
        .partition_point(|k| k.t <= previous.t)
        .saturating_sub(1);
    for knots in flight.knots[first..].windows(2) {
        let start = previous.t.max(knots[0].t);
        let end = current.t.min(knots[1].t);
        if start >= current.t {
            break;
        }
        if start >= end {
            continue;
        }
        let (p, v) = flight.at(start);
        let (q, w) = flight.at(end);
        // Hermite to Bézier on this exact subinterval, translated once.
        let (p, q) = (p - origin, q - origin);
        let third = (end - start) / 3.;
        let spin = |t| {
            let u = (t - knots[0].t) / (knots[1].t - knots[0].t);
            knots[0].s.w.lerp(knots[1].s.w, u)
        };
        let step = Interval {
            flight,
            origin,
            radius: ball_radius,
            start,
            end,
            from: fraction(previous, current, start),
            to: fraction(previous, current, end),
            tick: current.t - previous.t,
            ball: [p, p + v * third, q - w * third, q],
            spin: [spin(start), spin(end)],
        };
        let mut best = step.glove(previous, current);
        if let (Some(a), Some(b)) = (&previous.receiver_pose, &current.receiver_pose) {
            step.body(
                (a, previous.receiver),
                (b, current.receiver),
                Kind::Receiver,
                &mut best,
            );
        }
        step.body(
            (&previous.runner_pose, previous.runner),
            (&current.runner_pose, current.runner),
            Kind::Runner,
            &mut best,
        );
        if best.is_some() {
            return best;
        }
    }
    None
}

/// One gloved player at a live tick, relative to the sweep's origin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gloved {
    pub t: f64,
    pub pose: Pose,
    pub stance: Stance,
    pub glove_normal: Vec3,
}

/// [`sweep`] for one gloved player and no runner, for a fly or any other
/// free flight. The opening, the capsules and the cleats are the same.
/// Without `body`, only the glove's opening is tested.
pub fn sweep_gloved(
    previous: &Gloved,
    current: &Gloved,
    flight: &Trajectory,
    origin: Vec3,
    ball_radius: f64,
    body: bool,
) -> Option<Hit> {
    if current.t <= previous.t || flight.knots.len() < 2 {
        return None;
    }
    let tick = current.t - previous.t;
    let phase = |t: f64| ((t - previous.t) / tick).clamp(0., 1.);
    let first = flight
        .knots
        .partition_point(|k| k.t <= previous.t)
        .saturating_sub(1);
    for knots in flight.knots[first..].windows(2) {
        let start = previous.t.max(knots[0].t);
        let end = current.t.min(knots[1].t);
        if start >= current.t {
            break;
        }
        if start >= end {
            continue;
        }
        let (p, v) = flight.at(start);
        let (q, w) = flight.at(end);
        let (p, q) = (p - origin, q - origin);
        let third = (end - start) / 3.;
        let spin = |t| {
            let u = (t - knots[0].t) / (knots[1].t - knots[0].t);
            knots[0].s.w.lerp(knots[1].s.w, u)
        };
        let step = Interval {
            flight,
            origin,
            radius: ball_radius,
            start,
            end,
            from: phase(start),
            to: phase(end),
            tick,
            ball: [p, p + v * third, q - w * third, q],
            spin: [spin(start), spin(end)],
        };
        let mut best = step.opening(
            (previous.t, current.t),
            (previous.pose.pocket, current.pose.pocket),
            (previous.glove_normal, current.glove_normal),
        );
        if body {
            step.body(
                (&previous.pose, previous.stance),
                (&current.pose, current.stance),
                Kind::Receiver,
                &mut best,
            );
        }
        if best.is_some() {
            return best;
        }
    }
    None
}

/// Dimensions and shortest gaps for the same capsules and cleats used by
/// the sweeps. Distances to the exterior are zero inside either solid.
pub fn surfaces(pose: &Pose, height: f64) -> [(&'static str, f64); 13] {
    bones(pose, height).map(|b| (b.3, b.2))
}

pub fn body_gap(pose: &Pose, stance: Stance, height: f64, point: Vec3, radius: f64) -> f64 {
    let length = height * geometry::SOLE_MM / geometry::STATURE_MM;
    let limbs = bones(pose, height)
        .into_iter()
        .map(|b| (point - b.nearest(point)).norm() - b.2);
    let feet =
        [stance.left, stance.right].map(|f| (point - Cleat::new(f, length).nearest(point)).norm());
    (limbs.chain(feet).fold(f64::INFINITY, f64::min) - radius).max(0.)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::body::{Skeleton, locomotion::Locomotion};
    use bb_observe::Hand;
    use bb_physics::BallState;

    const ORIGIN: Vec3 = Vec3::new(19.4, 19.4, 0.);
    const DT: f64 = 1. / 60.;
    const TIME: f64 = 3.;
    const BALL: f64 = 0.0366;

    fn frame(t: f64, height: f64, hand: Hand, root: Vec3, runner_root: Vec3) -> Frame {
        let body = Skeleton::new(height, 1., hand).unwrap();
        let receiver = Locomotion::new(body, root, -Vec3::X).stance();
        let (rear, lead) = if hand == Hand::Right {
            (receiver.right, receiver.left)
        } else {
            (receiver.left, receiver.right)
        };
        let target = root + (-Vec3::X * 0.29 + body.lateral() * 0.10 + Vec3::Z * 0.70) * height;
        let pose = body
            .receive_at(rear.sole, lead.sole, 0., 0., target, receiver.pelvis)
            .unwrap();
        let runner = Locomotion::new(body, runner_root, -Vec3::X);
        Frame {
            t,
            receiver_root: root,
            runner_root,
            receiver_velocity: Vec3::ZERO,
            runner_velocity: Vec3::ZERO,
            receiver,
            receiver_pose: Some(pose),
            glove_normal: Some(-Vec3::X),
            runner: runner.stance(),
            runner_pose: runner.runner_pose(),
            look: None,
            steering: None,
            ball: Vec3::ZERO,
            held: false,
            in_pocket: false,
            airborne_throw: Some(1),
        }
    }

    fn path(at_midpoint: Vec3, v: Vec3, start: f64, end: f64) -> Trajectory {
        let knot = |t| {
            Trajectory::single(
                t,
                BallState {
                    r: ORIGIN + at_midpoint + v * (t - TIME),
                    v,
                    w: Vec3::ZERO,
                },
            )
        };
        knot(start).join(knot(end))
    }

    fn pair(h: f64, hand: Hand, motion: Vec3) -> (Frame, Frame) {
        let sample = |dt| frame(TIME + dt, h, hand, motion * dt, Vec3::Y * 4.);
        (sample(-DT / 2.), sample(DT / 2.))
    }

    #[test]
    fn moving_opening_catches_only_front_entries_and_never_extrapolates() {
        for h in [1.5, 1.86, 2.2] {
            for hand in [Hand::Left, Hand::Right] {
                let motion = Vec3::new(-2., 1., 0.);
                let (a, b) = pair(h, hand, motion);
                let ball = glove_at(&a, &b, TIME) + Vec3::Y * 0.03;
                let velocity = Vec3::X * 44.;
                let flight = path(ball, velocity, a.t, b.t);
                let hit = sweep(&a, &b, &flight, ORIGIN, BALL).unwrap();
                assert_eq!(hit.kind, Kind::Pocket);
                assert!((hit.t - TIME).abs() < 1e-9);
                assert!((hit.velocity - motion).norm() < 1e-8);
                assert!((hit.point - ORIGIN - ball).norm() < 1e-8);
                assert!(hit.t + CLOSE_S > b.t);
                for miss in [
                    path(ball, velocity, a.t, TIME - 0.0002),
                    path(ball, -velocity, TIME - 0.0002, b.t),
                    path(ball + Vec3::Z * 0.2, velocity, a.t, TIME + 0.0002),
                ] {
                    assert_eq!(sweep(&a, &b, &miss, ORIGIN, BALL), None);
                }
            }
        }
    }

    #[test]
    fn a_curved_throw_can_clear_the_pocket_even_when_its_chord_would_enter() {
        let (mut a, mut b) = pair(1.89, Hand::Left, Vec3::ZERO);
        let pocket = glove_at(&a, &b, TIME);
        let sample = |t: f64| {
            let dt = t - TIME;
            let above = geometry::POCKET + 0.0001 - 4.9 * dt * dt;
            let r = ORIGIN + pocket + Vec3::new(36. * dt, 0., above);
            let v = Vec3::new(36., 0., -9.8 * dt);
            Trajectory::single(
                t,
                BallState {
                    r,
                    v,
                    w: Vec3::ZERO,
                },
            )
        };
        let flight = sample(a.t).join(sample(b.t));
        assert!(flight.first().s.r.z - pocket.z < geometry::POCKET);
        // Clip the segment at the live frames and exactly at the crossing.
        a.t += 0.001;
        b.t = TIME;
        let hit = sweep(&a, &b, &flight, ORIGIN, BALL).unwrap();
        assert_eq!(hit.kind, Kind::Rim);
        assert!((hit.t - TIME).abs() < 1e-9);
        assert!((hit.point.z - pocket.z - geometry::POCKET - 0.0001).abs() < 1e-9);
    }

    #[test]
    fn rotating_rim_reflects_in_the_moving_surface_frame() {
        let motion = Vec3::X * 3.;
        let (mut a, mut b) = pair(1.85, Hand::Left, motion);
        a.glove_normal = Some((-Vec3::X).rotate(Vec3::Z, -0.08));
        b.glove_normal = Some((-Vec3::X).rotate(Vec3::Z, 0.08));
        let offset = Vec3::Y * 0.09;
        let ball = glove_at(&a, &b, TIME) + offset;
        let mut flight = path(ball, Vec3::X * 36., a.t, b.t);
        flight.knots[0].s.w = Vec3::new(2., -84., 18.);
        flight.knots[1].s.w = Vec3::new(2., -82., 16.);
        let hit = sweep(&a, &b, &flight, ORIGIN, BALL).unwrap();
        assert_eq!(hit.kind, Kind::Rim);
        assert!((hit.spin - Vec3::new(2., -83., 17.)).norm() < 1e-8);
        assert!((hit.t - TIME).abs() < 1e-9);
        let lip = -Vec3::X * m::sqrt(0.75) + Vec3::Y * 0.5;
        let surface = motion + Vec3::Z.cross(offset) * (2. * m::tan(0.08) / DT);
        let before = hit.incoming - surface;
        let after = hit.velocity - surface;
        assert!((after.dot(lip) + super::super::GLOVE_E_N * before.dot(lip)).abs() < 1e-7);
        assert!((after - before).reject(lip).norm() < 1e-7);
    }

    #[test]
    fn a_turning_face_can_pass_through_the_ball_twice_in_a_tick() {
        let (mut a, mut b) = pair(1.88, Hand::Right, Vec3::ZERO);
        a.glove_normal = Some((-Vec3::X).rotate(Vec3::Z, 0.08));
        b.glove_normal = Some((-Vec3::X).rotate(Vec3::Z, -0.08));
        let ball = glove_at(&a, &b, TIME) + Vec3::X * 0.001;
        let flight = path(ball, Vec3::Y * 24., a.t, b.t);
        for f in [a, b] {
            let offset = flight.at(f.t).0 - ORIGIN - f.receiver_pose.unwrap().pocket;
            assert!(offset.dot(f.glove_normal.unwrap()) > 0.);
        }
        let hit = sweep(&a, &b, &flight, ORIGIN, BALL).unwrap();
        assert_eq!(hit.kind, Kind::Pocket);
        assert!(a.t < hit.t && hit.t < TIME);
    }

    #[test]
    fn first_moving_body_preempts_a_later_glove_crossing() {
        let h = 1.85;
        let (a, b) = pair(h, Hand::Right, Vec3::ZERO);
        let pocket = glove_at(&a, &b, TIME);
        let v = Vec3::X * 48.;
        let flight = path(pocket, v, a.t, b.t + DT);
        let run = Vec3::X * 3.;
        let sample = |t: f64| {
            let root = pocket.reject(Vec3::Z) - Vec3::X * 0.35 + run * (t - TIME);
            frame(t, h, Hand::Right, Vec3::ZERO, root)
        };
        let hit = sweep(
            &sample(TIME - DT),
            &sample(b.t),
            &path(pocket, v, TIME - DT, b.t),
            ORIGIN,
            BALL,
        )
        .unwrap();
        assert_eq!(hit.kind, Kind::Runner);
        let advance = (0.35 + 0.085 * h + BALL) / (v.x - run.x);
        assert!((TIME - hit.t - advance).abs() < 1e-9);
        assert!((hit.velocity.x - run.x + BODY_E_N * (v.x - run.x)).abs() < 1e-7);
        assert_eq!(
            sweep(&a, &b, &flight, ORIGIN, BALL).unwrap().kind,
            Kind::Pocket
        );
        let reverse = path(Vec3::Z * (0.70 * h), -v, a.t, b.t);
        assert_eq!(
            sweep(&a, &b, &reverse, ORIGIN, BALL).unwrap().kind,
            Kind::Receiver
        );
    }

    #[test]
    fn a_brief_graze_on_a_capsule_or_cleat_survives_clear_endpoints() {
        let leg = Bone(Vec3::ZERO, Vec3::Z, 0.06, "Shin");
        let at = Vec3::Z * 0.25;
        assert_eq!(capsule_hit([at, at + Vec3::X], leg, leg, BALL), Some(0.));
        for (dy, expected) in [(-1e-6, true), (1e-6, false)] {
            let start = at - Vec3::X * 0.43 + Vec3::Y * (leg.2 + BALL + dy);
            assert_eq!(
                capsule_hit([start, start + Vec3::X], leg, leg, BALL).is_some(),
                expected
            );
        }
        let foot = Foot {
            sole: Vec3::ZERO,
            forward: Vec3::X,
            planted: true,
            load: 1.,
        };
        let edge = Vec3::X * 0.14 + Vec3::Z * 0.05;
        let u = cleat_hit([edge - Vec3::Y, edge + Vec3::Y], foot, foot, 0.28, BALL).unwrap();
        assert!(0.4 < u && u < 0.5);
    }
}
