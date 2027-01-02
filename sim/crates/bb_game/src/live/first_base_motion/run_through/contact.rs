//! Exchange momentum when two body surfaces have actually met. The
//! run-out uses the same 13 pairs of endpoints per man as the ball sweep.
use super::{Frame, Profile};
use crate::{
    body::geometry::closest_on_limbs,
    live::first_base::impact::{Bone, bones, contact_share},
};
use bb_math::Vec3;

// Increment of relative ground velocity from one pair of contacting
// capsules. Use only horizontal motion here. A separating
// pair never gets a second push just for being close together.
fn check(runner: Bone, fielder: Bone, relative: Vec3) -> Vec3 {
    let (p, q) = closest_on_limbs(runner.0, runner.1, fielder.0, fielder.1);
    let separation = p - q;
    if separation.norm_sq() > (runner.2 + fielder.2).powi(2) {
        return Vec3::ZERO;
    }
    let normal = separation.normalized().reject(Vec3::Z);
    let closing = (-relative.dot(normal)).max(0.);
    normal * (1.05 * closing * contact_share(runner.3).min(contact_share(fielder.3)))
}

// Both players use the *same* tick and the same impulse. Count only the
// strongest check on a tick, since the thigh, hip and torso capsules
// overlap on each player. Do not charge a shoulder hit three times.
pub(in crate::live::first_base_motion) fn impulse(
    frame: &Frame,
    [runner, receiver]: [Profile; 2],
) -> Vec3 {
    if !runner.mass.is_finite()
        || !receiver.mass.is_finite()
        || runner.mass <= 0.
        || receiver.mass <= 0.
    {
        return Vec3::ZERO;
    }
    let Some(pose) = frame.receiver_pose.as_ref() else {
        return Vec3::ZERO;
    };
    // In the flight phase of an ordinary stride the two players
    // can still exchange momentum. The caller defers this only for
    // a planned vertical jump with a fixed takeoff point.
    if (frame.runner_root - frame.receiver_root).norm_sq()
        > (runner.height + receiver.height).powi(2)
    {
        return Vec3::ZERO;
    }
    let relative = frame.runner_velocity - frame.receiver_velocity;
    let mut best = Vec3::ZERO;
    let fielding = bones(pose, receiver.height);
    for r in bones(&frame.runner_pose, runner.height) {
        for &f in &fielding {
            let change = check(r, f, relative);
            if change.norm_sq() > best.norm_sq() {
                best = change;
            }
        }
    }
    best / (runner.mass.recip() + receiver.mass.recip())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_closing_contact_checks_the_stride_and_a_brush_costs_less() {
        let bone = |x, part| Bone(Vec3::X * x, Vec3::X * x + Vec3::Z, 0.1, part);
        let receiver = bone(0., "Torso");
        let run = Vec3::X * 7. + Vec3::Y * 0.5;
        let hit = check(bone(-0.19, "Shoulder"), receiver, run);
        let brush = check(bone(-0.19, "Forearm"), receiver, run);
        assert!(hit.x < brush.x && brush.x < 0.);
        assert_eq!(hit.y, 0.);
        assert_eq!(hit.z, 0.);
        assert_eq!(check(bone(-0.201, "Shoulder"), receiver, run), Vec3::ZERO);
        assert_eq!(check(bone(-0.19, "Shoulder"), receiver, -run), Vec3::ZERO);
    }
}
