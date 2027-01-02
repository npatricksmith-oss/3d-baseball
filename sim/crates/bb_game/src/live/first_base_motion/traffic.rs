//! Approach, brace and recover on the line to first. Only the last
//! physical frame is needed, whether the game is recorded or not.
use super::{Frame, Pair, Pose, Sim, geometry, run_through};
use crate::live::{BASE_L, DT, OverrunPhase, RUNNER_A_LAT, RUNNER_CATCH_CALL_REACT_S, Runner};
use bb_math::{Vec3, units::DEG};
use geometry::BAG_AXIS;

#[derive(Default, Clone)]
pub(super) struct Traffic {
    tilt: f64,
    displacement: f64,
    speed: f64,
    pub(super) checked_on_return: bool,
}

impl Traffic {
    pub(super) fn offset(&self) -> Vec3 {
        BAG_AXIS.cross(Vec3::Z) * self.displacement
    }

    // Only the impact can add a lateral impulse. Recover toward the
    // running line with bounded acceleration and without snapping back.
    fn recover(&mut self, change: f64) {
        self.speed += change;
        self.displacement += self.speed * DT;
        let accel = -12. * self.speed - 36. * self.displacement; // damped return [E]
        self.speed += accel.clamp(-RUNNER_A_LAT, RUNNER_A_LAT) * DT;
    }

    // Lean the shoulders out of a tight pass. The legs and support
    // are unchanged. Carry the head and both arms with the trunk.
    pub(super) fn brace(&mut self, runner: &mut Pose, last: Option<&Frame>, dt: f64) {
        let wanted = last.map_or(0., |f| {
            let offset = f.receiver_root - f.runner_root;
            let ahead = offset.dot(BAG_AXIS);
            let side = run_through::pass_side(f);
            let width = offset.dot(BAG_AXIS.cross(Vec3::Z)).abs();
            let near = ((3. - ahead) / 1.5).clamp(0., 1.) * ((ahead + 1.2) / 0.7).clamp(0., 1.);
            side * 12. * DEG * near * ((0.80 - width) / 0.4).clamp(0., 1.)
        });
        let turn = 120. * DEG * dt;
        self.tilt += (wanted - self.tilt).clamp(-turn, turn);
        self.carry(runner);
    }

    fn carry(&self, runner: &mut Pose) {
        if self.tilt == 0. {
            return;
        }
        let pivot = runner.throwing.hip.lerp(runner.receiving.hip, 0.5);
        let lean = |p: Vec3| pivot + (p - pivot).rotate(BAG_AXIS, self.tilt);
        for arm in [&mut runner.throwing, &mut runner.receiving] {
            // When the shoulder dips the pumping forearm can brush
            // the rising thigh. Let that arm hang slightly farther
            // out, taking up a fifth of the roll at the shoulder [E].
            let outward = (arm.hip - pivot).normalized();
            let down = outward.dot(BAG_AXIS.cross(Vec3::Z)) * self.tilt.signum();
            let roll = -0.2 * self.tilt * down.max(0.);
            let shoulder = lean(arm.shoulder);
            let carry = |p| shoulder + (lean(p) - shoulder).rotate(BAG_AXIS, roll);
            arm.elbow = carry(arm.elbow);
            arm.wrist = carry(arm.wrist);
            arm.shoulder = shoulder;
        }
        runner.head = lean(runner.head);
        runner.neck = lean(runner.neck);
        runner.pocket = runner.receiving.wrist;
    }
}

impl Pair {
    // The free turn carries the entire world-space offset. Once he
    // stops at bag centre neither the old lane nor a check applies.
    pub(in crate::live) fn finish_turn_back(&mut self) {
        self.lane = None;
        self.traffic.displacement = 0.;
        self.traffic.speed = 0.;
    }

    // A wide pick can bring the hips across the chalk even when the
    // ball is still in fair ground. If a runner is closing on the same
    // spot, take that step parallel to the line and reach across it.
    pub(super) fn leave_room(&self, step: Vec3, target: Vec3, time: f64) -> Vec3 {
        let Some(last) = self.track.last else {
            return step;
        };
        let fair = Vec3::Z.cross(BAG_AXIS);
        let pace = last.runner_velocity.dot(BAG_AXIS);
        let along = (step - last.runner_root).dot(BAG_AXIS);
        if self.lane.is_none()
            || pace <= 0.
            || along <= 0.
            || target.dot(fair) < 0.
            || step.dot(BAG_AXIS) >= 0.
            || target.z >= self.body.height()
        {
            return step;
        }
        let left = along / pace - time.max(0.);
        let urgency = ((0.65 - left) / 0.25).clamp(0., 1.);
        // Aim for the fair edge. The step still costs time and a
        // fielder who has already crossed the line must brake first.
        step + fair * ((geometry::HALF_BAG - step.dot(fair)).max(0.) * urgency)
    }

    pub(super) fn bracing(&self, last: &Frame) -> bool {
        self.saw_runner
            .is_some_and(|t| last.t >= t + RUNNER_CATCH_CALL_REACT_S)
    }
}

// Approach with the near hip above the fair edge when the runner
// is closing on the same patch of dirt. The shoe still has to land.
fn beside_first(h: f64) -> Vec3 {
    Vec3::Z.cross(BAG_AXIS) * (geometry::HALF_BAG + geometry::HIP_HALF * h)
}

fn return_line(spot: Vec3, runner: Vec3, velocity: Vec3, height: f64) -> Vec3 {
    let fair = Vec3::Z.cross(BAG_AXIS);
    let pace = velocity.dot(BAG_AXIS);
    let lead = (spot - runner).dot(BAG_AXIS);
    if pace <= 1. || lead <= 0. || spot.dot(BAG_AXIS) >= 0. || runner.dot(fair) >= 0. {
        return Vec3::ZERO;
    }
    // On a wide catch with very little warning, crossing in front
    // of him would put us directly in his way. Stay on this side.
    let time = lead / pace;
    if spot.dot(fair) < -geometry::HALF_BAG && time < 0.30 {
        return Vec3::ZERO;
    }
    // Allow roughly a stride to shift the aim as the margin shrinks [E].
    beside_first(height) * ((0.90 - time) / 0.30).clamp(0., 1.)
}

impl Runner {
    // A runner who reverses an open-field turn still has a world-space
    // velocity. His path coordinate can stay beyond first until he stops.
    pub(super) fn returning_to_first(&self) -> bool {
        self.goal == 1 && (self.overrun == OverrunPhase::Back || self.off_line.is_some())
    }
}

impl Sim<'_> {
    pub(in crate::live) fn first_return_line(&self) -> Vec3 {
        let Some(last) = self.bodies.as_ref().and_then(|pair| pair.track.last) else {
            return Vec3::ZERO;
        };
        return_line(
            last.receiver_root,
            last.runner_root,
            last.runner_velocity,
            self.f[2].a.height,
        )
    }

    // If a teammate is handling the ball, leave space for the
    // batter coming back after his overrun. Keep covering first.
    pub(in crate::live) fn cover_returning_runner(&mut self) {
        let bag = crate::live::base_pos(1);
        if self.measuring_runner()
            && self.f[2].role == crate::live::Role::Cover(1)
            && self.f[2].target == bag
            && matches!(self.ball, crate::live::Ball::Held { by } if by != 2)
            && self
                .r
                .iter()
                .any(|r| r.start == 0 && !r.out && r.overrun == OverrunPhase::Back)
        {
            self.f[2].target = bag + beside_first(self.f[2].a.height);
        }
    }

    // Take the impulse at the start of the following step. The
    // batter's normal speed belongs to his base path. Keep the
    // sideways part separately and include it in every position query.
    pub(in crate::live) fn first_contact_step(&mut self) {
        let measuring = self.measuring_runner();
        let Some(pair) = self.bodies.as_deref_mut() else {
            return;
        };
        if pair.run_through.is_some() {
            return;
        }
        let mut across = 0.;
        if measuring
            && pair.jump.is_none()
            && let Some(last) = &pair.track.last
            && let Some(r) = self.r.iter_mut().find(|r| {
                r.start == 0
                    && !r.out
                    && (r.returning_to_first()
                        || (r.goal == 1 && (r.s < BASE_L || r.overrun == OverrunPhase::Out))
                        || (r.goal == 2 && r.off_line.is_some()))
            })
        {
            let hit = pair.track.body_impulse(last);
            if hit != Vec3::ZERO {
                self.f[2].vel -= hit / pair.track.receiver.mass;
                if r.returning_to_first() {
                    pair.traffic.checked_on_return = true;
                }
                let dv = hit / pair.track.runner.mass;
                if let Some((_, velocity)) = &mut r.off_line {
                    // The open-field turn already carries both components.
                    *velocity += dv;
                } else {
                    // Speed is positive in both phases. On the walk
                    // back it reduces the distance beyond the bag.
                    let heading = if r.overrun == OverrunPhase::Back {
                        -BAG_AXIS
                    } else {
                        BAG_AXIS
                    };
                    r.v = (r.v + dv.dot(heading)).max(0.);
                    across = dv.dot(BAG_AXIS.cross(Vec3::Z));
                }
            }
        }
        pair.traffic.recover(across);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::body::{Skeleton, locomotion::Locomotion};
    use bb_observe::Hand;

    #[test]
    fn aim_beside_the_runner_only_when_the_paths_converge() {
        let fair = Vec3::Z.cross(BAG_AXIS);
        let v = BAG_AXIS * 8.;
        let run = -BAG_AXIS * 3. - fair * 0.16;
        let step = -BAG_AXIS * 0.5;
        let line = return_line(step, run, v, 1.85);
        assert!(line.dot(fair) > geometry::HALF_BAG);
        assert!(line.dot(BAG_AXIS).abs() < 1e-9);
        for (spot, runner, pace) in [
            (step, run, -v),
            (-step, run, v),
            (step, run - v, v),
            (step, run + fair, v),
            (step - fair, run * 0.6, v),
        ] {
            assert_eq!(return_line(spot, runner, pace, 1.85), Vec3::ZERO);
        }
    }

    #[test]
    fn a_lateral_check_takes_time_to_absorb() {
        for side in [-1., 1.] {
            let mut lane = Traffic::default();
            lane.recover(side * 1.6);
            let foul = BAG_AXIS.cross(Vec3::Z);
            assert!((lane.offset().dot(foul) - side * 1.6 * DT).abs() < 1e-10);
            for _ in 0..240 {
                let v = lane.speed;
                lane.recover(0.);
                assert!((lane.speed - v).abs() <= RUNNER_A_LAT * DT + 1e-10);
                assert!(lane.offset().dot(BAG_AXIS).abs() < 1e-9);
            }
            assert!(lane.offset().norm() < 1e-6);
            assert!(lane.speed.abs() < 1e-6);
        }
    }

    #[test]
    fn the_low_shoulder_leaves_room_for_the_pumping_arm_on_both_sides() {
        for hand in [Hand::Left, Hand::Right] {
            for h in [1.55, 1.85, 2.1] {
                let body = Skeleton::new(h, 1., hand).unwrap();
                let mut root = -BAG_AXIS * 14.;
                let mut gait = Locomotion::new(body, root, BAG_AXIS);
                for _ in 0..120 {
                    let velocity = BAG_AXIS * 9.;
                    root += velocity * DT;
                    gait.advance(DT, root, velocity, velocity);
                    for tilt in [-12. * DEG, 12. * DEG] {
                        let mut pose = gait.runner_pose();
                        Traffic {
                            tilt,
                            ..Default::default()
                        }
                        .carry(&mut pose);
                        for arm in [pose.receiving, pose.throwing] {
                            for leg in [pose.receiving, pose.throwing] {
                                let (p, q) = geometry::closest_on_limbs(
                                    arm.elbow, arm.wrist, leg.hip, leg.knee,
                                );
                                let r = (geometry::FOREARM_RADIUS + geometry::THIGH_RADIUS) * h;
                                assert!((p - q).norm() >= r);
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn coming_out_of_a_lean_keeps_the_stride_and_both_arm_lengths() {
        for hand in [Hand::Right, Hand::Left] {
            let body = Skeleton::new(1.86, 1., hand).unwrap();
            let gait = Locomotion::new(body, Vec3::ZERO, BAG_AXIS);
            let p = gait.runner_pose();
            let mut traffic = Traffic {
                tilt: 12. * DEG,
                ..Default::default()
            };
            for _ in 0..8 {
                let mut q = p;
                let prior = traffic.tilt;
                traffic.brace(&mut q, None, DT);
                assert!((prior - traffic.tilt).abs() <= 120. * DEG * DT + 1e-8);
                for (a, b) in [(p.receiving, q.receiving), (p.throwing, q.throwing)] {
                    assert_eq!(a.hip, b.hip);
                    assert_eq!(a.knee, b.knee);
                    assert_eq!(a.sole, b.sole);
                    for (before, after) in [
                        (a.shoulder - a.elbow, b.shoulder - b.elbow),
                        (a.wrist - a.elbow, b.wrist - b.elbow),
                    ] {
                        assert!((before.norm() - after.norm()).abs() < 1e-9);
                    }
                }
            }
            assert_eq!(traffic.tilt, 0.);
        }
    }
}
