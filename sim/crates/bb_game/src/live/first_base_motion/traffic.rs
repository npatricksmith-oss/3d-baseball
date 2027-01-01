//! Approach, brace and recover on the line to first. Only the last
//! physical frame is needed, whether the game is recorded or not.
use super::{Frame, Pair, Pose, Sim, geometry, run_through};
use crate::live::{BASE_L, DT, RUNNER_A_LAT, RUNNER_CATCH_CALL_REACT_S};
use bb_math::{Vec3, units::DEG};
use geometry::BAG_AXIS;

#[derive(Default, Clone)]
pub(super) struct Traffic {
    tilt: f64,
    displacement: f64,
    speed: f64,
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
        if self.tilt == 0. {
            return;
        }
        let pivot = runner.throwing.hip.lerp(runner.receiving.hip, 0.5);
        let lean = |p: Vec3| pivot + (p - pivot).rotate(BAG_AXIS, self.tilt);
        for arm in [&mut runner.throwing, &mut runner.receiving] {
            arm.shoulder = lean(arm.shoulder);
            arm.elbow = lean(arm.elbow);
            arm.wrist = lean(arm.wrist);
        }
        runner.head = lean(runner.head);
        runner.neck = lean(runner.neck);
        runner.pocket = runner.receiving.wrist;
    }
}

impl Pair {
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

impl Sim<'_> {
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
            && let Some(r) = self
                .r
                .iter_mut()
                .find(|r| r.start == 0 && !r.out && r.goal == 1 && r.s < BASE_L)
        {
            let hit = pair.track.body_impulse(last);
            if hit != Vec3::ZERO {
                self.f[2].vel -= hit / pair.track.receiver.mass;
                let dv = hit / pair.track.runner.mass;
                r.v = (r.v + dv.dot(BAG_AXIS)).max(0.);
                across = dv.dot(BAG_AXIS.cross(Vec3::Z));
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
