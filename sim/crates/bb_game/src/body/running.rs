//! Running through first. The stride clock measures time relative to the
//! left plant. A collision can interrupt that clock and displace either sole.
use super::{BAG_TOP, Pose, Side, Skeleton, geometry};
use bb_math::{Vec3, m, units::DEG};
use std::f64::consts::{FRAC_1_SQRT_2 as K, TAU};

const ALONG: Vec3 = Vec3::new(K, K, 0.);
const OUT: Vec3 = Vec3::new(K, -K, 0.);

struct Gait {
    effort: f64,
    cycle: f64,
    stance: f64,
}

impl Gait {
    // Estimates [E]. Taller runners take longer strides. Ground contact
    // shortens at speed so the stance leg can still reach at push-off.
    fn new(height: f64, speed: f64) -> Self {
        let scale = height / 1.89;
        let effort = (speed - 4.0) / 7.0;
        Self {
            effort,
            cycle: (0.56 - 0.17 * effort) * m::sqrt(scale),
            stance: (0.132 - 0.067 * effort) * scale,
        }
    }
}

fn ease(u: f64) -> f64 {
    u * u * (3.0 - 2.0 * u)
}

impl Skeleton {
    /// Inside (left) shoe on the outside half of first at dt=0. The right
    /// shoe stays farther outside. Return the soles in [left, right] order.
    pub(crate) fn running_soles(&self, dt: f64, speed: f64) -> [Vec3; 2] {
        let Gait {
            effort,
            cycle,
            stance,
        } = Gait::new(self.height, speed);
        let step = |offset: f64, lane| {
            let plant = (dt / cycle - offset).floor() + offset;
            let u = ((dt - plant * cycle - stance) / (cycle - stance)).clamp(0.0, 1.0);
            // Move off the trailing plant early enough for the heel to tuck.
            // Flatten the middle of the velocity curve, retaining zero
            // velocity on each plant. d(travel)/dp = 2q(7-20q) <= 1.225.
            let skew = 0.35 * (1.0 - effort) * (1.0 - effort) + 0.10 * effort;
            let p = u + skew * u * (1.0 - u);
            let q = p * (1.0 - p);
            let travel = ease(p) + 4.0 * q * q * (1.0 - 2.0 * p);
            let along = speed * cycle * (plant + travel);
            let grade = if plant == -1.0 {
                BAG_TOP * travel
            } else if plant == 0.0 {
                BAG_TOP * (1.0 - travel)
            } else {
                0.0
            };
            let lift =
                self.height * (0.11 + 0.055 * effort) * ease((u / 0.435).min((1.0 - u) / 0.565));
            ALONG * along + OUT * lane + Vec3::Z * (grade + lift)
        };
        [step(0.0, 0.13), step(0.5, 0.13 + 0.108 * self.height)]
    }

    /// Keep the runner connected to the actual soles, including a checked
    /// stride. `lean` is an additional world-space trunk tilt in radians.
    pub(crate) fn running_pose(
        &self,
        dt: f64,
        speed: f64,
        soles: [Vec3; 2],
        lean: Vec3,
    ) -> Option<Pose> {
        self.running_step(dt, speed, soles, lean, 0., 0.)
    }

    /// During a check, gather the arms and bring the hips over the feet
    /// as the runner braces. Both soles remain independent constraints.
    pub(crate) fn running_step(
        &self,
        dt: f64,
        speed: f64,
        soles: [Vec3; 2],
        lean: Vec3,
        brace: f64,
        carry: f64,
    ) -> Option<Pose> {
        let h = self.height;
        let Gait {
            effort,
            cycle,
            stance,
        } = Gait::new(h, speed);
        let mid = dt - stance * 0.5;
        let phase = TAU * mid / cycle;
        let half_hips = OUT * (geometry::HIP_HALF * h);
        let ankle = |sole| sole + Vec3::Z * (geometry::ANKLE_HEIGHT * h);
        let targets = [ankle(soles[0]) + half_hips, ankle(soles[1]) - half_hips];

        // Advance the hips between the foot lanes. Allow a displaced shoe
        // to check the pelvis in either direction before solving the knees.
        let lane = OUT * soles[0].lerp(soles[1], 0.5).dot(OUT);
        let mut min_x = f64::NEG_INFINITY;
        let mut max_x = f64::INFINITY;
        for foot in targets {
            let reach = h * 0.44;
            let lateral = (foot - lane).dot(OUT);
            if lateral.abs() > reach {
                return None;
            }
            let span = m::sqrt(reach * reach - lateral * lateral);
            min_x = min_x.max(foot.dot(ALONG) - span);
            max_x = max_x.min(foot.dot(ALONG) + span);
        }
        if min_x > max_x {
            return None;
        }
        let stride = (dt - 0.485 * stance) * speed;
        let support = soles[0].lerp(soles[1], 0.5).dot(ALONG);
        // Momentum at the check moves the pelvis relative to a planted
        // shoe. Keep this transfer within the stance leg's reach.
        // With room, let the hips advance under the trunk as it tips
        // back. A blocked leg instead checks the hip above it. The two
        // lever arms are estimates in fractions of the runner's height.
        let shift = (support - stride) * brace * (1. - 0.25 * carry);
        let lever = 0.055 * (1. - carry) - 0.158 * carry;
        let along = stride + shift + lean.dot(ALONG) * lever * h;
        let mut hips = lane + ALONG * along.clamp(min_x, max_x);

        // A small vertical cycle plus the raised plant. Round the transition
        // at full leg reach to keep a bent knee approaching the limit.
        let grade = BAG_TOP * ease((1.0 - 2.0 * mid.abs() / cycle).max(0.0));
        let mut z = h * (0.48 - 0.008 * m::cos(2.0 * phase)) + grade;
        let mut bottom = 0.0_f64;
        let mut top = f64::INFINITY;
        for foot in targets {
            let d2 = (foot - hips).reject(Vec3::Z).norm_sq();
            let height = |r: f64| foot.z + m::sqrt((r * r - d2).max(0.0));
            let upper = height(self.leg.max);
            top = top.min(upper);
            bottom = bottom.max(height(self.leg.min));
            z = 0.5 * (z + upper - m::hypot(z - upper, 0.06 * h));
        }
        if bottom > top {
            return None;
        }
        hips.z = z.max(bottom);

        // The forward arm opposes the forward leg. Swing from the shoulder,
        // flex the elbow and turn the shoulder line around the pitched spine.
        let swing = -m::sin(phase) * (1. - 0.20 * brace);
        let tilt = lean.reject(Vec3::Z) + ALONG * ((8.0 + 5.0 * effort) * DEG);
        let up = Vec3::Z.rotate(Vec3::Z.cross(tilt).normalized(), tilt.norm());
        let across = OUT.reject(up).normalized().rotate(up, 0.10 * swing);
        let ahead = up.cross(across);
        let neck = hips + up * self.spine;
        let side = |sole, sign: f64| {
            let hip = hips + half_hips * sign;
            let ankle = ankle(sole);
            let (knee, _) = self.leg.bend(hip, ankle, ALONG);
            let shoulder = neck - up * (geometry::SHOULDER_DROP * h)
                + across * (geometry::SHOULDER_HALF * h * sign);
            let rotation = swing * sign;
            // A checked runner drops the forward arm to brace as the chest
            // tips back. Keep the hand from swinging up into the receiver.
            let guard = lean.dot(ALONG).min(0.) * rotation.max(0.) * sign.max(0.);
            let angle = (36.0 + 12.0 * effort) * rotation * DEG + 1.9 * guard;
            // Fold the inside forearm toward the chest when bracing.
            // The hand lags the rocking trunk until the runner braces.
            let flexion = (85.0 + 15.0 * rotation + 33.0 * (-sign).max(0.) * brace) * DEG
                + 1.35 * lean.dot(ALONG).min(0.) * (1. - brace);
            let arm = |a| ahead * m::sin(a) - up * m::cos(a);
            let elbow = shoulder + arm(angle) * self.arm.upper;
            // Turn the inside forearm toward the sternum to guard the chest.
            // Leave less room for this turn at either end of the swing.
            let tuck =
                (-sign).max(0.) * (-lean.dot(ALONG)).clamp(0., 0.45) * (1. - rotation * rotation);
            let forearm = arm(angle + flexion).rotate(arm(angle), tuck);
            let wrist = elbow + forearm * self.arm.lower;
            Side {
                sole,
                ankle,
                knee,
                hip,
                shoulder,
                elbow,
                wrist,
            }
        };
        let left = side(soles[0], -1.0);
        Some(Pose {
            throwing: side(soles[1], 1.0),
            receiving: left,
            neck,
            head: neck + up * (geometry::HEAD_OFFSET * h),
            // No mitt on the runner. The hand ends at the wrist.
            pocket: left.wrist,
        })
    }
}

#[cfg(test)]
mod tests;
