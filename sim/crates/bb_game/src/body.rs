//! Fixed-length kinematics for the headless player experiment (PLAN D28).
//!
//! A target is a request. Only the returned joints and the attached pocket
//! describe what the player can touch. Coordinates are metres, +Z up.
//! This first stance faces -X. Mirroring the throwing side mirrors Y.
mod balance;
pub mod geometry;
pub mod locomotion;
pub(crate) mod receiver;
mod running;
pub use geometry::BAG_TOP;

use bb_math::{Vec3, m, units::DEG};
use bb_observe::Hand;

/// Standing dimensions, fixed from the start of a play. Segment lengths
/// scale de Leva's male sample by stature (an estimate). See the sources
/// and assumptions in docs/first-base.md.
#[derive(Clone, Copy, Debug)]
pub struct Skeleton {
    height: f64,
    side: f64,
    arm: Chain,
    leg: Chain,
    gloved_arm: Chain,
    spine: f64,
    wrist_to_pocket: f64,
    sole_length: f64,
    glove: geometry::GloveKind,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Side {
    pub sole: Vec3,
    pub ankle: Vec3,
    pub knee: Vec3,
    pub hip: Vec3,
    pub shoulder: Vec3,
    pub elbow: Vec3,
    pub wrist: Vec3,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub throwing: Side,
    pub receiving: Side,
    pub neck: Vec3,
    pub head: Vec3,
    pub pocket: Vec3,
}

/// A hinge with a flexion interval. Zero flexion is fully straight.
#[derive(Clone, Copy, Debug)]
struct Chain {
    upper: f64,
    lower: f64,
    min: f64,
    max: f64,
}

impl Chain {
    fn new(upper: f64, lower: f64, min_deg: f64, max_deg: f64) -> Self {
        let reach =
            |deg| m::sqrt(upper * upper + lower * lower + 2.0 * upper * lower * m::cos(deg * DEG));
        Self {
            upper,
            lower,
            min: reach(max_deg),
            max: reach(min_deg),
        }
    }

    /// Resolve the attainable end first, then place the hinge on the
    /// corresponding circle in the preferred bend direction.
    fn bend(self, start: Vec3, goal: Vec3, pole: Vec3) -> (Vec3, Vec3) {
        let delta = goal - start;
        let d = delta.norm().clamp(self.min, self.max);
        let axis = if delta.norm_sq() > 1e-18 {
            delta.normalized()
        } else {
            -Vec3::X
        };
        let along = (self.upper * self.upper - self.lower * self.lower + d * d) / (2.0 * d);
        let radius = m::sqrt((self.upper * self.upper - along * along).max(0.0));
        let mut bend = pole.reject(axis);
        if bend.norm_sq() < 1e-12 {
            bend = Vec3::Y.reject(axis);
            if bend.norm_sq() < 1e-12 {
                bend = Vec3::X.reject(axis);
            }
        }
        (
            start + axis * along + bend.normalized() * radius,
            start + axis * d,
        )
    }
}

impl Skeleton {
    /// `arm_scale` varies the arm bones independently of height. This study
    /// covers adult players in the roster's size range, not arbitrary rigs.
    pub fn new(height: f64, arm_scale: f64, throws: Hand) -> Option<Self> {
        if !(1.5..=2.2).contains(&height) || !(0.9..=1.1).contains(&arm_scale) {
            return None;
        }
        let s = height / geometry::STATURE_MM;
        let [elbow_min, elbow_max] = geometry::ELBOW_DEG;
        let [knee_min, knee_max] = geometry::KNEE_DEG;
        let arm = Chain::new(
            geometry::UPPER_ARM_MM * s * arm_scale,
            geometry::FOREARM_MM * s * arm_scale,
            elbow_min,
            elbow_max,
        );
        let wrist_to_pocket = geometry::WRIST_TO_POCKET;
        Some(Self {
            height,
            side: throws.arm_side(),
            arm,
            gloved_arm: Chain::new(arm.upper, arm.lower + wrist_to_pocket, elbow_min, elbow_max),
            leg: Chain::new(
                geometry::THIGH_MM * s,
                geometry::SHIN_MM * s,
                knee_min,
                knee_max,
            ),
            spine: geometry::SPINE_MM * s,
            wrist_to_pocket,
            sole_length: geometry::SOLE_MM * s,
            glove: geometry::GloveKind::Infield,
        })
    }

    /// Wear the glove of a fielding position. It does not change the
    /// arm. Only its leather has a different size.
    pub fn with_glove(mut self, glove: geometry::GloveKind) -> Self {
        self.glove = glove;
        self
    }

    pub fn glove(&self) -> geometry::GloveKind {
        self.glove
    }

    /// +1 with the glove on the right hand, -1 with it on the left.
    pub fn glove_side(&self) -> f64 {
        self.side
    }

    pub fn height(&self) -> f64 {
        self.height
    }

    pub fn sole_length(&self) -> f64 {
        self.sole_length
    }

    /// Unit vector toward the glove side of a player facing the throw.
    pub fn lateral(&self) -> Vec3 {
        Vec3::Y * self.side
    }

    /// Place both soles first. Lower the pelvis to respect the more
    /// extended leg. Reject impossible footwork instead of moving a plant.
    /// The glove sits beyond a neutral wrist on the forearm axis.
    pub fn receive(&self, rear: Vec3, lead: Vec3, lean: f64, target: Vec3) -> Option<Pose> {
        self.reach(rear, lead, lean, 0.0, target)
    }

    /// Let the mitt yield against an obstacle while keeping both arm
    /// segments and the wrist-to-pocket offset fixed.
    pub(crate) fn yield_glove(&self, pose: &mut Pose, target: Vec3) {
        let arm = &mut pose.receiving;
        let pole = -Vec3::Z + self.lateral() * 0.3;
        let (elbow, pocket) = self.gloved_arm.bend(arm.shoulder, target, pole);
        arm.elbow = elbow;
        arm.wrist = elbow + (pocket - elbow).normalized() * self.arm.lower;
        pose.pocket = pocket;
    }

    pub(crate) fn pocket_reach(&self) -> f64 {
        self.gloved_arm.max
    }

    pub(crate) fn reach(
        &self,
        rear: Vec3,
        lead: Vec3,
        lean: f64,
        forward: f64,
        target: Vec3,
    ) -> Option<Pose> {
        let mut pelvis = rear.lerp(lead, 0.53);
        pelvis.z = 0.49 * self.height;
        self.receive_at(rear, lead, lean, forward, target, pelvis)
    }

    /// Use a moving pelvis during a stride. Both legs still have to
    /// connect to their soles, even when one is in the air.
    pub(crate) fn receive_at(
        &self,
        rear: Vec3,
        lead: Vec3,
        lean: f64,
        forward: f64,
        target: Vec3,
        mut pelvis: Vec3,
    ) -> Option<Pose> {
        let h = self.height;
        let y = self.lateral();
        let tilt = lean.clamp(-geometry::LEAN_DEG * DEG, geometry::LEAN_DEG * DEG);
        // Pitch the trunk toward the thrower before leaning sideways.
        // Rotate both axes together so shoulder spacing stays constant.
        let pitch = forward.clamp(0.0, geometry::PITCH_DEG * DEG);
        let trunk = Vec3::Z * m::cos(pitch) - Vec3::X * m::sin(pitch);
        let up = trunk * m::cos(tilt) + y * m::sin(tilt);
        let across = y * m::cos(tilt) - trunk * m::sin(tilt);
        let ankle = |p: Vec3| p + Vec3::Z * (geometry::ANKLE_HEIGHT * h);
        let half_hips = y * (geometry::HIP_HALF * h);
        for (sole, offset) in [(rear, -half_hips), (lead, half_hips)] {
            let reach = (pelvis + offset - ankle(sole)).reject(Vec3::Z);
            let remaining = self.leg.max * self.leg.max - reach.norm_sq();
            if remaining < 0.0 {
                return None;
            }
            pelvis.z = pelvis.z.min(ankle(sole).z + m::sqrt(remaining));
        }
        let neck = pelvis + up * self.spine;
        let shoulder_mid = neck - up * (geometry::SHOULDER_DROP * h);
        let side = |sole, sign| -> Option<Side> {
            let hip = pelvis + half_hips * sign;
            let ankle = ankle(sole);
            let (knee, foot) = self.leg.bend(hip, ankle, -Vec3::X);
            if (foot - ankle).norm_sq() > 1e-16 {
                return None;
            }
            let shoulder = shoulder_mid + across * (sign * geometry::SHOULDER_HALF * h);
            let elbow_pole = -Vec3::Z + y * (sign * 0.3);
            let (elbow, wrist) = if sign > 0.0 {
                // Solve through the pocket, then locate the wrist along the same bone.
                let (elbow, pocket) = self.gloved_arm.bend(shoulder, target, elbow_pole);
                (
                    elbow,
                    elbow + (pocket - elbow).normalized() * self.arm.lower,
                )
            } else {
                let rest = shoulder - Vec3::X * (0.16 * h) - Vec3::Z * (0.20 * h);
                self.arm.bend(shoulder, rest, elbow_pole)
            };
            Some(Side {
                sole,
                ankle,
                knee,
                hip,
                shoulder,
                elbow,
                wrist,
            })
        };
        let throwing = side(rear, -1.0)?;
        let receiving = side(lead, 1.0)?;
        let forearm = (receiving.wrist - receiving.elbow).normalized();
        Some(Pose {
            throwing,
            receiving,
            neck,
            head: neck + up * (geometry::HEAD_OFFSET * h),
            pocket: receiving.wrist + forearm * self.wrist_to_pocket,
        })
    }
}

#[cfg(test)]
mod tests;
