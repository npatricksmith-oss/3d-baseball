//! Drive the existing fixed-length chains from the live feet and a perceived
//! target. Coordinates are in the field axes relative to first, metres.
use super::geometry::{LEAN_DEG, PITCH_DEG, WRIST_DEG};
use super::locomotion::Stance;
use super::{Pose, Side, Skeleton};
use bb_math::{Vec3, m, units::DEG};

/// Estimated maximum joint speeds [E]. A new target never resets these.
const TRUNK_RATE: f64 = 155.0 * DEG;
const SHOULDER_RATE: f64 = 540.0 * DEG;
const ELBOW_RATE: f64 = 1000.0 * DEG;
const WRIST_RATE: f64 = 540.0 * DEG;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aim {
    /// Pocket centre requested by the player, after motor error.
    pub target: Vec3,
    /// The direction from which he expects the ball.
    pub face: Vec3,
}

#[derive(Clone, Copy)]
struct Arm {
    upper: Vec3,
    forearm: Vec3,
    face: Vec3,
}

#[derive(Clone, Default)]
pub(crate) struct Reach {
    lean: f64,
    pitch: f64,
    arm: Option<Arm>,
}

// Axis of the shortest turn, including a deterministic bend direction for
// a reversal. Both arguments are unit vectors.
fn turn(from: Vec3, to: Vec3, limit: f64) -> (Vec3, f64) {
    let cross = from.cross(to);
    let angle = m::atan2(cross.norm(), from.dot(to));
    let axis = if cross.norm_sq() > 1e-20 {
        cross.normalized()
    } else if from.z.abs() < 0.9 {
        from.cross(Vec3::Z).normalized()
    } else {
        from.cross(Vec3::Y).normalized()
    };
    (axis, angle.min(limit))
}

fn toward(from: Vec3, to: Vec3, limit: f64) -> Vec3 {
    let (axis, angle) = turn(from, to, limit);
    from.rotate(axis, angle)
}

impl Arm {
    fn transform(self, rotate: impl Fn(Vec3) -> Vec3) -> Self {
        Self {
            upper: rotate(self.upper),
            forearm: rotate(self.forearm),
            face: rotate(self.face),
        }
    }

    fn desired(pose: &Pose, aim: Vec3) -> Self {
        let s = pose.receiving;
        let forearm = (s.wrist - s.elbow).normalized();
        Self {
            upper: (s.elbow - s.shoulder).normalized(),
            forearm,
            face: toward(forearm, aim, WRIST_DEG * DEG),
        }
    }

    /// Move the shoulder, then flex and swivel the elbow. Transport the
    /// hand with each joint before spending any wrist rotation.
    fn follow(self, goal: Self, dt: f64) -> Self {
        let (axis, angle) = turn(self.upper, goal.upper, SHOULDER_RATE * dt);
        let upper = self.upper.rotate(axis, angle);
        let carried = self.forearm.rotate(axis, angle);
        let face = self.face.rotate(axis, angle);
        let flex = |a: Vec3, b| m::atan2(a.cross(b).norm(), a.dot(b));
        let change = flex(goal.upper, goal.forearm) - flex(upper, carried);
        let budget = ELBOW_RATE * dt;
        let bend = change.clamp(-budget, budget);
        let pole = upper.cross(carried).normalized();
        let (align, by) = turn(goal.upper, upper, std::f64::consts::PI);
        let desired = goal.forearm.rotate(align, by);
        let plane = desired.reject(upper).normalized();
        let current = carried.reject(upper).normalized();
        let swivel = m::atan2(upper.dot(current.cross(plane)), current.dot(plane));
        let left = budget - bend.abs();
        let twist = swivel.clamp(-left, left);
        let rotate = |v: Vec3| v.rotate(pole, bend).rotate(upper, twist);
        let forearm = rotate(carried).normalized();
        let face = toward(rotate(face), goal.face, WRIST_RATE * dt);
        Self {
            upper: upper.normalized(),
            forearm,
            face: toward(forearm, face, WRIST_DEG * DEG),
        }
    }
}

impl Skeleton {
    /// Plan from the estimated line across first. Allow for the offset of
    /// the gloved shoulder and leave flexion available for a late correction.
    /// These margins are choices [E], never a test of whether he catches it.
    /// Returns the desired hip position and reach ahead of the chest.
    pub(crate) fn receive_plan(&self, estimate: Vec3, facing: Vec3) -> (Vec3, f64) {
        let lateral = facing.cross(Vec3::Z) * self.side;
        let h = self.height;
        let side = estimate.dot(lateral);
        let high = (estimate.z - 0.78 * h).max(0.);
        let low = (0.56 * h - estimate.z).max(0.);
        let arm = self.gloved_arm.max;
        let vertical = high.max(low).min(arm);
        let room = m::sqrt((arm * arm - vertical * vertical).max(0.));
        let shoulder = super::geometry::SHOULDER_HALF * h;
        let width = 0.66 * room;
        let reach = (shoulder + 0.10 * h + width).min(0.50 * h);
        let backhand = (width - shoulder).max(0.);
        let step = side - side.clamp(-backhand, reach);
        let ahead =
            (0.30 * h - 0.25 * vertical - 0.15 * (side - shoulder).abs()).clamp(0.17 * h, 0.30 * h);
        (lateral * step, ahead)
    }
}

impl Reach {
    pub(crate) fn advance(
        &mut self,
        body: &Skeleton,
        feet: Stance,
        aim: Option<Aim>,
        dt: f64,
    ) -> Option<(Pose, Vec3)> {
        let forward = feet.forward;
        let right = forward.cross(Vec3::Z);
        // The existing stance solver faces -X with +Y to its right.
        let local = |p: Vec3| Vec3::new(-forward.dot(p), right.dot(p), p.z);
        let world = |p: Vec3| right * p.y - forward * p.x + Vec3::Z * p.z;
        let (rear, lead) = if body.side < 0. {
            (feet.right, feet.left)
        } else {
            (feet.left, feet.right)
        };
        let h = body.height;
        let ready = feet.pelvis + forward * (0.30 * h) + Vec3::Z * (0.16 * h);
        let request = aim.map_or(ready, |a| a.target);
        let offset = (request - feet.pelvis) / h;
        let balance = if feet.left.planted || feet.right.planted {
            1.
        } else {
            0.4
        };
        let pitch = (0.14 + (offset.dot(forward) - 0.30) * 0.8 - (offset.z - 0.16) * 0.9)
            .clamp(0., PITCH_DEG * DEG);
        let lean = (offset.dot(right) * body.side * 0.85).clamp(0., LEAN_DEG * DEG);
        let step = TRUNK_RATE * balance * dt;
        self.pitch += (pitch - self.pitch).clamp(-step, step);
        self.lean += (lean - self.lean).clamp(-step, step);
        let p = body.receive_at(
            local(rear.sole),
            local(lead.sole),
            self.lean,
            self.pitch,
            local(request),
            local(feet.pelvis),
        )?;
        let side = |s: Side| Side {
            sole: world(s.sole),
            ankle: world(s.ankle),
            knee: world(s.knee),
            hip: world(s.hip),
            shoulder: world(s.shoulder),
            elbow: world(s.elbow),
            wrist: world(s.wrist),
        };
        let mut pose = Pose {
            throwing: side(p.throwing),
            receiving: side(p.receiving),
            neck: world(p.neck),
            head: world(p.head),
            pocket: world(p.pocket),
        };
        // Keep the previous arm in the torso frame. Turning and leaning
        // carry it with the shoulders before any new joint rotation.
        let up = (pose.neck - feet.pelvis).normalized();
        let lateral = (pose.receiving.shoulder - pose.throwing.shoulder).normalized() * body.side;
        let ahead = up.cross(lateral);
        let goal = Arm::desired(&pose, aim.map_or(forward, |a| a.face))
            .transform(|v| Vec3::new(v.dot(lateral), v.dot(ahead), v.dot(up)));
        let arm = self.arm.map_or(goal, |old| old.follow(goal, dt));
        self.arm = Some(arm);
        let arm = arm.transform(|v| lateral * v.x + ahead * v.y + up * v.z);
        let s = &mut pose.receiving;
        s.elbow = s.shoulder + arm.upper * body.arm.upper;
        s.wrist = s.elbow + arm.forearm * body.arm.lower;
        pose.pocket = s.wrist + arm.forearm * body.wrist_to_pocket;
        Some((pose, arm.face))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::body::locomotion::Locomotion;
    use bb_observe::Hand;

    #[test]
    fn a_reversal_takes_time_and_cannot_lengthen_the_mitt_or_break_a_joint() {
        let dt = 1. / 60.;
        for hand in [Hand::Left, Hand::Right] {
            let body = Skeleton::new(1.9, 1., hand).unwrap();
            let feet = Locomotion::new(body, Vec3::ZERO, -Vec3::X).stance();
            let mut reach = Reach::default();
            let mut past = None;
            for i in 0..90 {
                let sign = if i < 45 { 1. } else { -1. };
                let aim = Aim {
                    target: Vec3::new(-2., sign * 2., 1. + sign),
                    face: Vec3::Y * sign,
                };
                let (pose, normal) = reach.advance(&body, feet, Some(aim), dt).unwrap();
                let arm = reach.arm.unwrap();
                let angle = |a: Vec3, b: Vec3| m::atan2(a.cross(b).norm(), a.dot(b));
                if let Some(previous) = past {
                    assert!(angle(arm.upper, previous) <= SHOULDER_RATE * dt + 1e-8);
                }
                past = Some(arm.upper);
                let s = pose.receiving;
                assert!((pose.pocket - aim.target).norm() > 0.1);
                assert!(((pose.pocket - s.wrist).norm() - body.wrist_to_pocket).abs() < 1e-8);
                let bend = angle(s.elbow - s.shoulder, s.wrist - s.elbow);
                let [lo, hi] = crate::body::geometry::ELBOW_DEG;
                assert!(bend >= lo * DEG - 1e-8 && bend <= hi * DEG + 1e-8);
                assert!(angle(s.wrist - s.elbow, normal) <= WRIST_DEG * DEG + 1e-8);
            }
        }
    }
}

#[cfg(test)]
mod receive_plan_tests {
    use super::*;
    use crate::body::locomotion::Locomotion;
    use bb_observe::Hand;

    #[test]
    fn a_low_read_lowers_the_hips_and_a_wide_one_requires_a_step() {
        for hand in [Hand::Left, Hand::Right] {
            let body = Skeleton::new(1.9, 1., hand).unwrap();
            let facing = -Vec3::X;
            let belt = Vec3::Z * 1.1;
            assert_eq!(body.receive_plan(belt, facing).0, Vec3::ZERO);
            let wide = body.lateral() * 1.3;
            let glove_side = body.receive_plan(belt + wide, facing).0;
            let backhand = body.receive_plan(belt - wide, facing).0;
            assert!(glove_side.dot(wide) > 0.);
            assert!(backhand.dot(wide) < 0. && backhand.norm() > glove_side.norm());
            let mut gait = Locomotion::new(body, Vec3::ZERO, facing);
            let start = gait.stance().pelvis.z;
            gait.set_reach_target(Some(facing * 0.4 + Vec3::Z * 0.4));
            let dt = 1. / 60.;
            let first = gait.advance(dt, Vec3::ZERO, Vec3::ZERO, facing).pelvis.z;
            assert!(first < start && first > start - 0.03);
            for _ in 0..30 {
                gait.advance(dt, Vec3::ZERO, Vec3::ZERO, facing);
            }
            assert!(gait.stance().pelvis.z < first);
        }
    }
}
