//! Static estimates for a pose, in the same coordinates as its joints.

use super::{Pose, Side};
use bb_math::Vec3;

// de Leva (1996), male Table 4, in docs/research/body/4-segment-parameters.md.
// Each term is a segment's center times its fraction of total body mass.
// The skeleton omits fingers and toes. Use the wrist for the hand and
// halfway from the sole center to the ankle for the foot [E].
fn limb_moment(s: Side) -> Vec3 {
    // The upper arm's center is 57.72% of the way from shoulder to elbow.
    const UPPER_ARM_CENTER: f64 = 5772.0 / 10_000.0;
    s.shoulder.lerp(s.elbow, UPPER_ARM_CENTER) * 0.0271
        + s.elbow.lerp(s.wrist, 0.4574) * 0.0162
        + s.wrist * 0.0061
        + s.hip.lerp(s.knee, 0.4095) * 0.1416
        + s.knee.lerp(s.ankle, 0.4459) * 0.0433
        + s.sole.lerp(s.ankle, 0.5) * 0.0137
}

impl Pose {
    /// Estimated whole-body center of mass, excluding equipment and the ball.
    pub fn center_of_mass(&self) -> Vec3 {
        let hips = self.throwing.hip.lerp(self.receiving.hip, 0.5);
        // The table's cervicale-to-mid-hip trunk matches our neck and hips.
        // The pose's head point already approximates the head center.
        self.head * 0.0694
            + self.neck.lerp(hips, 0.5138) * 0.4346
            + limb_moment(self.throwing)
            + limb_moment(self.receiving)
    }

    /// Share of weight on the receiving foot at rest with both feet planted.
    /// This projection ignores acceleration and any sideways tipping moment.
    /// It gives no evidence of actual contact with the ground or a base.
    pub fn lead_load(&self) -> f64 {
        projected_load(
            self.center_of_mass(),
            self.throwing.sole,
            self.receiving.sole,
        )
    }
}

fn projected_load(center: Vec3, rear: Vec3, lead: Vec3) -> f64 {
    // Vertical reactions have horizontal moment arms even on a raised bag.
    let span = (lead - rear).reject(Vec3::Z);
    if span.norm_sq() < 1e-12 {
        // Equal split when the two support points are indistinguishable.
        return 0.5;
    }
    ((center - rear).dot(span) / span.norm_sq()).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::body::Skeleton;
    use bb_math::units::DEG;
    use bb_observe::Hand;

    #[test]
    fn moving_and_mirroring_the_stance_preserve_the_weight_split() {
        let stance = |hand, origin: Vec3, lean| {
            let body = Skeleton::new(1.85, 1.0, hand).unwrap();
            let y = body.lateral();
            body.receive(
                origin + Vec3::Z * 0.0762,
                origin + y - Vec3::X * 0.1,
                lean,
                origin + y * 1.8 + Vec3::new(-0.4, 0.0, 1.3),
            )
            .unwrap()
        };
        let lean = 25.0 * DEG;
        let left = stance(Hand::Left, Vec3::ZERO, lean);
        let c = left.center_of_mass();
        assert!(c.z > 0.0 && c.z < left.head.z);
        let offset = Vec3::new(19.0, -17.0, 0.0);
        let moved = stance(Hand::Left, offset, lean);
        let mirrored = stance(Hand::Right, Vec3::ZERO, lean);
        assert!((moved.center_of_mass() - c - offset).norm() < 1e-9);
        assert!((mirrored.center_of_mass() - Vec3::new(c.x, -c.y, c.z)).norm() < 1e-9);
        for pose in [moved, mirrored] {
            assert!((pose.lead_load() - left.lead_load()).abs() < 1e-9);
        }
        assert!(left.lead_load() > stance(Hand::Left, Vec3::ZERO, 0.0).lead_load());
    }

    #[test]
    fn load_uses_horizontal_leverage_and_stays_bounded_at_the_edges() {
        let rear = Vec3::new(2.0, 1.0, 0.08);
        let lead = Vec3::new(3.0, 2.0, 0.0);
        // A quarter of the way across, plus a perpendicular offset.
        let center = Vec3::new(2.5, 1.0, 1.0);
        assert_eq!(projected_load(center, rear, lead), 0.25);
        assert_eq!(projected_load(center, lead, rear), 0.75);
        assert_eq!(projected_load(center - Vec3::X, rear, lead), 0.0);
        assert_eq!(projected_load(center + Vec3::Y * 2.0, rear, lead), 1.0);
        assert_eq!(projected_load(center, rear, rear + Vec3::Z), 0.5);
    }
}
