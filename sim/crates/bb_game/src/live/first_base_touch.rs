//! Contact evidence between live body samples. Both frames use coordinates
//! relative to first. Times returned to the caller are on the pitch clock.
use super::first_base::impact::{Bone, bones};
use super::first_base_contact::{Cleat, capsule_hit, cleat_hit};
use super::first_base_motion::{Frame, Profile};
use crate::body::{
    geometry::{self, GloveFrame, LEATHER},
    locomotion::Foot,
};
use bb_math::{Vec3, m};

type Span = (f64, f64);

/// Restrict a fraction of the tick to where the linear displacement on one
/// separating axis is at most `limit`. A single instant is valid contact.
fn clip(span: &mut Span, start: f64, end: f64, limit: f64) -> bool {
    if start < end {
        span.1 = span.1.min((limit - start) / (end - start));
    } else if start > end {
        span.0 = span.0.max((limit - start) / (end - start));
    } else if start > limit {
        return false;
    }
    span.0 <= span.1
}

struct Sweep {
    start: Foot,
    end: Foot,
    length: f64,
    turn: f64,
}

impl Sweep {
    fn new(start: Foot, end: Foot, length: f64) -> Self {
        let turn = m::atan2(
            start.forward.cross(end.forward).z,
            start.forward.dot(end.forward),
        );
        Self {
            start,
            end,
            length,
            turn,
        }
    }

    fn foot(&self, spans: &mut Vec<Span>) {
        let (a, b) = (self.start.sole, self.end.sole);
        let mut span = (0., 1.);
        // First reject a pass above the top (and clip the moment of lift
        // or landing exactly). The vertical sides of the bag also count.
        if !clip(&mut span, a.z, b.z, geometry::BAG_TOP)
            || !clip(&mut span, -a.z, -b.z, geometry::SHOE_HEIGHT)
        {
            return;
        }
        let bound = 2. * geometry::HALF_BAG + 0.5 * (self.length + geometry::SHOE_WIDTH);
        if a.x.min(b.x) > bound
            || a.x.max(b.x) < -bound
            || a.y.min(b.y) > bound
            || a.y.max(b.y) < -bound
        {
            return;
        }
        self.horizontal(span, spans);
    }

    fn at(&self, u: f64) -> Foot {
        Foot {
            sole: self.start.sole.lerp(self.end.sole, u),
            forward: self.start.forward.rotate(Vec3::Z, self.turn * u),
            ..self.start
        }
    }

    /// The bag's four faces and every edge of the actual v1 cleat. With
    /// constant heading, clipping the translation on all these axes gives
    /// the complete interval, even if neither endpoint is on the bag.
    fn horizontal(&self, span: Span, spans: &mut Vec<Span>) {
        let (lo, hi) = span;
        let mid = 0.5 * (lo + hi);
        let offset = Foot {
            sole: Vec3::ZERO,
            ..self.at(mid)
        };
        let outline = Cleat::new(offset, self.length).outline();
        let along = geometry::BAG_AXIS;
        let across = Vec3::Z.cross(along);
        // While turning, any cleat vertex travels at most this far from
        // the midpoint orientation. Expand each plane by this bound to
        // rule out contact, shrink it to certify overlap through the tick.
        let radius = 0.5 * (self.length + geometry::SHOE_WIDTH);
        let pad = radius * self.turn.abs() * (hi - lo) * 0.5;
        let mut possible = span;
        let mut inside = true;
        let mut plane = |normal: Vec3, offset: f64| {
            let a = self.start.sole.dot(normal);
            let b = self.end.sole.dot(normal);
            // Same tolerance for a rotated edge as geometry::bag_gap.
            let limit = (geometry::HALF_BAG + 1e-12)
                * (normal.dot(along).abs() + normal.dot(across).abs())
                - offset;
            let worst = a + (b - a) * if b > a { hi } else { lo };
            inside &= worst <= limit - pad;
            clip(&mut possible, a, b, limit + pad)
        };
        for axis in [along, -along, across, -across] {
            let min = outline
                .iter()
                .map(|p| p.dot(axis))
                .fold(f64::INFINITY, f64::min);
            if !plane(axis, min) {
                return;
            }
        }
        for (i, &p) in outline.iter().enumerate() {
            let edge = outline[(i + 1) % outline.len()] - p;
            let inward = Vec3::Z.cross(edge).normalized();
            if !plane(inward, p.dot(inward)) {
                return;
            }
        }
        if pad == 0. || inside {
            spans.push(possible);
        } else if hi - lo < 1e-10 {
            // A bound alone is never evidence. Keep only witnessed contact
            // at a rotating edge, to within 1e-10 of a live tick.
            for u in [lo, mid, hi] {
                let p = self.at(u);
                if geometry::support_height(p.sole, p.forward, self.length) > 0. {
                    spans.push((u, u));
                }
            }
        } else {
            if possible.0 <= mid {
                self.horizontal((possible.0, possible.1.min(mid)), spans);
            }
            if possible.1 > mid {
                self.horizontal((possible.0.max(mid), possible.1), spans);
            }
        }
    }
}

/// Union of the closed intervals during which either cleat contacts first.
/// A swinging shoe can graze a side, and a planted one may be on the dirt.
pub fn intervals(a: &Frame, b: &Frame, profile: Profile, receiver: bool) -> Vec<(f64, f64)> {
    if b.t < a.t {
        return Vec::new();
    }
    let (s, t) = if receiver {
        (a.receiver, b.receiver)
    } else {
        (a.runner, b.runner)
    };
    let mut spans = Vec::new();
    for (start, end) in [(s.left, t.left), (s.right, t.right)] {
        let length = geometry::SOLE_MM * (profile.height / geometry::STATURE_MM);
        Sweep::new(start, end, length).foot(&mut spans);
    }
    spans.sort_by(|s, t| s.0.total_cmp(&t.0));
    let mut count = 0;
    for i in 0..spans.len() {
        let (lo, hi) = spans[i];
        if count > 0 && lo <= spans[count - 1].1 + 1e-10 {
            spans[count - 1].1 = spans[count - 1].1.max(hi);
        } else {
            spans[count] = spans[i];
            count += 1;
        }
    }
    spans.truncate(count);
    for (lo, hi) in &mut spans {
        *lo = a.t + *lo * (b.t - a.t);
        *hi = a.t + *hi * (b.t - a.t);
    }
    spans
}

/// The outside of the receiver's closed glove at one frame.
pub fn closed_leather(f: &Frame, receiver: Profile) -> Option<[(Vec3, f64); LEATHER]> {
    let glove = GloveFrame::new(
        f.receiver_pose?.pocket,
        f.glove_normal?,
        f.glove_fingers?,
        receiver.throws.arm_side(),
    )?;
    Some(glove.leather(receiver.glove?, true))
}

/// First contact of the closed mitt's leather with any of the runner's
/// moving body capsules. Each part of the leather travels along its
/// chord. The caller supplies the start of possession and checks release.
pub fn tag(a: &Frame, b: &Frame, from: f64, receiver: Profile) -> Option<f64> {
    if from > b.t || b.t < a.t {
        return None;
    }
    let (left, right) = (closed_leather(a, receiver)?, closed_leather(b, receiver)?);
    let start = from.max(a.t);
    let u = if b.t > a.t {
        (start - a.t) / (b.t - a.t)
    } else {
        0.
    };
    left.into_iter()
        .zip(right)
        .filter_map(|((p, radius), (q, _))| part_tag(a, b, u, [p.lerp(q, u), q], radius))
        .min_by(f64::total_cmp)
        .map(|fraction| start + fraction * (b.t - start))
}

// One sphere of the leather against the runner over the rest of the tick.
fn part_tag(a: &Frame, b: &Frame, u: f64, centres: [Vec3; 2], radius: f64) -> Option<f64> {
    // The runner's fixed thigh length gives his stature, independently
    // of his lean, arm reach and which foot is on the ground.
    let leg = a.runner_pose.throwing;
    let h = (leg.hip - leg.knee).norm() * geometry::STATURE_MM / geometry::THIGH_MM;
    let limbs = bones(&a.runner_pose, h)
        .into_iter()
        .zip(bones(&b.runner_pose, h))
        .filter_map(|(x, y)| {
            let first = Bone(x.0.lerp(y.0, u), x.1.lerp(y.1, u), x.2, x.3);
            capsule_hit(centres, first, y, radius)
        });
    let shoes = [
        (a.runner.left, b.runner.left),
        (a.runner.right, b.runner.right),
    ]
    .into_iter()
    .filter_map(|(x, y)| {
        let length = h * geometry::SOLE_MM / geometry::STATURE_MM;
        let first = Sweep::new(x, y, length).at(u);
        if centres[0].z.min(centres[1].z)
            > first.sole.z.max(y.sole.z) + geometry::SHOE_HEIGHT + radius
        {
            return None;
        }
        cleat_hit(centres, first, y, length, radius)
    });
    limbs.chain(shoes).min_by(f64::total_cmp)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::body::{
        Skeleton,
        geometry::{BAG_AXIS, BAG_TOP, GloveKind, HALF_BAG},
        locomotion::Locomotion,
    };
    use bb_observe::Hand;

    const PLAYER: Profile = Profile {
        id: 1,
        player_id: None,
        height: 1.83,
        throws: Hand::Right,
        arm_scale: 1.,
        mass: 88.,
        glove: Some(GloveKind::FirstBase),
    };
    const LENGTH: f64 = geometry::SOLE_MM * PLAYER.height / geometry::STATURE_MM;

    fn frame(t: f64, root: Vec3) -> Frame {
        let body = Skeleton::new(PLAYER.height, PLAYER.arm_scale, PLAYER.throws).unwrap();
        let gait = Locomotion::new(body, root, BAG_AXIS);
        Frame {
            t,
            receiver_root: root,
            receiver_velocity: Vec3::ZERO,
            runner_root: root,
            runner_velocity: Vec3::ZERO,
            receiver: gait.stance(),
            runner: gait.stance(),
            receiver_pose: Some(gait.runner_pose()),
            glove_normal: Some(-BAG_AXIS),
            glove_fingers: Some(Vec3::Z),
            runner_pose: gait.runner_pose(),
            look: None,
            steering: None,
            ball: Vec3::ZERO,
            held: true,
            in_pocket: false,
            airborne_throw: None,
        }
    }

    fn tick() -> (Frame, Frame) {
        let root = BAG_AXIS * 2.;
        (frame(4., root), frame(4.016, root))
    }

    #[test]
    fn lift_and_return_leave_a_gap_during_closure() {
        let (mut a, mut b) = tick();
        a.receiver.left.sole = Vec3::Z * BAG_TOP;
        b.receiver.left.sole = Vec3::Z * (BAG_TOP + 0.001);
        a.receiver.right.sole = b.receiver.left.sole;
        b.receiver.right.sole = a.receiver.left.sole;
        assert_eq!(intervals(&a, &b, PLAYER, true), [(a.t, a.t), (b.t, b.t)]);
        assert!(intervals(&a, &b, PLAYER, false).is_empty());
        b.receiver.left.sole = a.receiver.left.sole;
        assert_eq!(intervals(&a, &b, PLAYER, true), [(a.t, b.t)]);
    }

    #[test]
    fn two_clear_samples_can_hide_a_complete_crossing() {
        let (mut a, mut b) = tick();
        a.runner.left.sole = -BAG_AXIS + Vec3::Z * BAG_TOP;
        b.runner.left.sole = BAG_AXIS + Vec3::Z * BAG_TOP;
        let span = intervals(&a, &b, PLAYER, false);
        let extent = HALF_BAG + LENGTH * 0.5;
        let time = |distance| a.t + (b.t - a.t) * (1. + distance) * 0.5;
        assert_eq!(span.len(), 1);
        assert!((span[0].0 - time(-extent)).abs() < 1e-10);
        assert!((span[0].1 - time(extent)).abs() < 1e-10);
        a.runner.left.sole.z += 0.0001;
        b.runner.left.sole.z += 0.0001;
        assert!(intervals(&a, &b, PLAYER, false).is_empty());
    }

    #[test]
    fn the_rotating_toe_can_brush_then_clear_the_side() {
        let (mut a, mut b) = tick();
        let x = LENGTH * 0.5;
        let y = 0.28 * geometry::SHOE_WIDTH;
        let turn = m::atan2(y, x);
        let toe_radius = m::hypot(x, y);
        for (foot, angle) in [
            (&mut a.runner.left, turn - 0.09),
            (&mut b.runner.left, turn + 0.09),
        ] {
            foot.forward = BAG_AXIS.rotate(Vec3::Z, angle);
            foot.sole = -BAG_AXIS * (HALF_BAG + toe_radius - 0.0002);
            assert!(geometry::bag_gap(foot.sole, foot.forward, LENGTH) > 0.);
        }
        let span = intervals(&a, &b, PLAYER, false);
        assert_eq!(span.len(), 1);
        let mid = (a.t + b.t) * 0.5;
        assert!(a.t < span[0].0 && span[0].0 < mid);
        assert!(mid < span[0].1 && span[0].1 < b.t);
        a.runner.left.sole -= BAG_AXIS * 0.0003;
        b.runner.left.sole = a.runner.left.sole;
        assert!(intervals(&a, &b, PLAYER, false).is_empty());
    }

    #[test]
    fn a_moving_runner_can_pass_through_the_mitt_before_control() {
        let mut a = frame(3., -BAG_AXIS);
        let mut b = frame(3.016, BAG_AXIS);
        let head = a.runner_pose.head.lerp(b.runner_pose.head, 0.5);
        a.receiver_pose.as_mut().unwrap().pocket = head;
        b.receiver_pose.as_mut().unwrap().pocket = head;
        let mid = (a.t + b.t) * 0.5;
        let t = tag(&a, &b, a.t, PLAYER).unwrap();
        assert!(a.t < t && t < mid);
        assert_eq!(tag(&a, &b, mid, PLAYER), Some(mid));
        assert_eq!(tag(&a, &b, b.t, PLAYER), None);
        b.receiver_pose = None;
        assert_eq!(tag(&a, &b, a.t, PLAYER), None);
    }

    #[test]
    fn reaching_wrist_and_toe_are_both_tag_surfaces() {
        let (mut a, mut b) = tick();
        let arm = &mut b.runner_pose.throwing;
        let out = BAG_AXIS.cross(Vec3::Z);
        arm.wrist = arm.elbow + out * (arm.elbow - arm.wrist).norm();
        // The held ball is at the pocket centre, inside the leather.
        let pocket = arm.wrist + out * 0.03;
        a.receiver_pose.as_mut().unwrap().pocket = pocket;
        b.receiver_pose.as_mut().unwrap().pocket = pocket;
        let t = tag(&a, &b, a.t, PLAYER).unwrap();
        assert!(a.t < t && t < b.t);

        // Bring the heel of each glove up to the front edge of the toe.
        // The leather tags at contact and not from 0.1 mm away.
        for kind in GloveKind::ALL {
            let player = Profile {
                glove: Some(kind),
                ..PLAYER
            };
            for f in [&mut a, &mut b] {
                f.glove_normal = Some(Vec3::Z);
                f.glove_fingers = Some(BAG_AXIS);
                f.receiver_pose.as_mut().unwrap().pocket = Vec3::ZERO;
            }
            let heel = closed_leather(&a, player).unwrap()[5];
            let toe = a.runner.left.sole + BAG_AXIS * (0.5 * LENGTH);
            assert_eq!(a.runner.left.forward, BAG_AXIS);
            for gap in [0., 0.0001] {
                let centre = toe + BAG_AXIS * (heel.1 + gap) + Vec3::Z * 0.04;
                for f in [&mut a, &mut b] {
                    f.receiver_pose.as_mut().unwrap().pocket = centre - heel.0;
                }
                assert_eq!(tag(&a, &b, a.t, player), (gap == 0.).then_some(a.t));
            }
        }
        // A runner cannot be tagged by a hand that wears no glove.
        let bare = Profile {
            glove: None,
            ..PLAYER
        };
        assert_eq!(tag(&a, &b, a.t, bare), None);
    }
}
