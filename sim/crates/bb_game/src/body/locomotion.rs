//! Continuous footwork on the live player's path. Positions are in metres
//! relative to first, with world axes. The path supplies the ground point
//! under the hips. Only a swinging shoe can change its position or heading.
//! The stride clock advances from the current speed, never a time of arrival.

use super::{Pose, Side, Skeleton, geometry};
use bb_math::{Vec3, m, units::DEG};
use std::f64::consts::TAU;

// Maximum toe-out on the lead step into a low pick [E].
pub(super) const OPEN_STEP: f64 = 35. * DEG;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Foot {
    pub sole: Vec3,
    pub forward: Vec3,
    pub planted: bool,
    /// Estimated share of support. Both zero while airborne.
    pub load: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stance {
    pub left: Foot,
    pub right: Foot,
    pub pelvis: Vec3,
    pub forward: Vec3,
}

#[derive(Clone, Copy, Debug)]
struct Swing {
    from_z: f64,
    elapsed: f64,
    duration: f64,
}

#[derive(Clone, Debug)]
pub struct Locomotion {
    body: Skeleton,
    stance: Stance,
    velocity: Vec3,
    phase: f64,
    swings: [Option<Swing>; 2],
    plant_target: Option<Vec3>,
    recovering: bool,
    reach_target: Option<Vec3>,
    stride_target: Option<Vec3>,
    crouch: f64,
    /// The fastest he runs with his knees fully bent for a low ball, m/s.
    /// None: the bend shrinks with any speed.
    scoop_mps: Option<f64>,
    brake: f64,
    pump: f64,
}

fn turn(from: Vec3, toward: Vec3, limit: f64) -> Vec3 {
    if toward.norm_sq() < 1e-12 {
        return from;
    }
    let angle = m::atan2(from.cross(toward).z, from.dot(toward));
    from.rotate(Vec3::Z, angle.clamp(-limit, limit))
        .normalized()
}

fn bounded(delta: Vec3, max: f64) -> Vec3 {
    if delta.norm_sq() > max * max {
        delta.normalized() * max
    } else {
        delta
    }
}

// Ease away from and back into ground contact. The flatter middle keeps
// the shoe near its hip even when the whole player is moving quickly.
fn travel(u: f64) -> f64 {
    let q = u * (1.0 - u);
    u * u * (3.0 - 2.0 * u) + 4.0 * q * q * (1.0 - 2.0 * u)
}

impl Locomotion {
    pub fn new(body: Skeleton, root: Vec3, forward: Vec3) -> Self {
        let forward = turn(-Vec3::X, forward.reject(Vec3::Z), TAU);
        let right = forward.cross(Vec3::Z);
        let foot = |side: f64| {
            let mut sole = root.reject(Vec3::Z) + right * (side * 0.09 * body.height);
            sole.z = geometry::support_height(sole, forward, body.sole_length);
            Foot {
                sole,
                forward,
                planted: true,
                load: 0.5,
            }
        };
        let mut gait = Self {
            body,
            stance: Stance {
                left: foot(-1.0),
                right: foot(1.0),
                pelvis: root,
                forward,
            },
            velocity: Vec3::ZERO,
            phase: 0.5,
            swings: [None; 2],
            plant_target: None,
            recovering: false,
            reach_target: None,
            stride_target: None,
            crouch: 0.0,
            scoop_mps: None,
            brake: 0.0,
            pump: 0.0,
        };
        gait.balance(root, 0.0);
        gait
    }

    pub fn stance(&self) -> Stance {
        self.stance
    }

    /// Aim the throwing-side sole at this point on an upcoming short step.
    /// A new request cannot move a plant or pull the foot across the body.
    pub fn set_plant_target(&mut self, target: Option<Vec3>) {
        self.plant_target = target.map(|p| p.reject(Vec3::Z));
        self.recovering = false;
    }

    /// On the way back there's no lead foot to reserve for a stretch.
    /// Step with whichever shoe is free. A swipe can turn his shoulders
    /// without changing the destination of that step.
    pub(crate) fn return_to_bag(&mut self) {
        self.plant_target = Some(Vec3::ZERO);
        self.recovering = true;
    }

    /// While braking into a receive, step toward the requested pocket
    /// with the glove-side foot. The other foot still has to support him.
    /// Let him bend his knees fully for a low ball at up to `mps`, less
    /// above it and not at all in a full sprint: a scoop on the run.
    pub fn set_scoop(&mut self, mps: f64) {
        self.scoop_mps = Some(mps);
    }

    /// The share of the full knee bend he has at `speed`, m/s.
    pub fn bend_share(scoop_mps: Option<f64>, speed: f64) -> f64 {
        let full = scoop_mps.unwrap_or(0.0);
        1.0 - ((speed - full) / (9.0 - full)).clamp(0.0, 1.0)
    }

    pub fn set_reach_target(&mut self, target: Option<Vec3>) {
        self.reach_target = target;
    }

    /// Let the runner adjust cadence to approach a visible landmark.
    /// Either foot may get there, or he may stride right over it.
    pub fn set_stride_target(&mut self, target: Option<Vec3>) {
        self.stride_target = target.map(|p| p.reject(Vec3::Z));
    }

    /// Advance a live tick. Velocity sets stride length and braking, while
    /// facing may differ from the direction of travel during a shuffle.
    pub fn advance(&mut self, dt: f64, root: Vec3, velocity: Vec3, facing: Vec3) -> Stance {
        if dt <= 0.0 {
            return self.stance;
        }
        let root = root.reject(Vec3::Z);
        let velocity = velocity.reject(Vec3::Z);
        let speed = velocity.norm();
        let h = self.body.height;
        let sprint = (speed / 9.0).min(1.0);
        let decel = (self.velocity.norm() - speed) / dt;
        self.brake += ((decel / 10.0).clamp(0.0, 1.0) - self.brake).clamp(-5.0 * dt, 8.0 * dt);
        self.velocity = velocity;

        // A sprint needs the hips facing down the path. In the final
        // braking steps he can turn to face the throw while moving sideways.
        let heading = turn(
            turn(self.stance.forward, facing.reject(Vec3::Z), TAU),
            velocity,
            ((speed - 2.0) * 0.8).clamp(0.0, TAU),
        );
        let mut forward = turn(self.stance.forward, heading, 360.0 * DEG * dt);
        // A planted shoe must be picked up and turned before the hips
        // can rotate more than 60 degrees away from its toes.
        for foot in [self.stance.left, self.stance.right] {
            if foot.planted && foot.forward.dot(forward) < 0.5 {
                forward = self.stance.forward;
            }
        }
        self.stance.forward = forward;
        let right = forward.cross(Vec3::Z);
        // Estimated cycle times in seconds. Shorten stance at speed so the
        // planted shoe travels at most 34% of stature relative to the hips.
        let cycle = (0.82 - 0.065 * speed.min(4.0) - 0.024 * (speed - 4.0).clamp(0.0, 7.0))
            * m::sqrt(h / 1.89);
        let duty = (0.34 * h / (speed.max(0.01) * cycle)).min(0.58);
        let period = cycle / self.cadence(root, cycle, duty);
        let step = dt / period;
        let moving = speed > 0.12;
        let mut active = moving;
        for (i, sign) in [-1.0, 1.0].into_iter().enumerate() {
            let supported = if i == 0 {
                self.stance.right.planted
            } else {
                self.stance.left.planted
            };
            let foot = if i == 0 {
                &mut self.stance.left
            } else {
                &mut self.stance.right
            };
            let hip = root + right * (sign * geometry::HIP_HALF * h);
            let lane = right * (sign * (0.09 - 0.036 * sprint) * h);
            // On a backhand the throwing foot may have to stride away.
            // Try to leave the nearer shoe at first.
            let pivot = if self
                .plant_target
                .is_some_and(|p| (p - root).dot(right) * self.body.side > 0.07 * h)
            {
                self.body.side
            } else {
                -self.body.side
            };
            let target = if sign == pivot || self.recovering {
                self.plant_target
            } else {
                None
            };
            let destination = |ahead: Vec3| {
                let center = root + ahead;
                let natural = center + lane;
                if sign != pivot
                    && !self.recovering
                    && speed < 2.
                    && let Some(aim) = self.reach_target
                    && aim.z < 1.08 * h
                {
                    // From the hip, take a short lead step toward the
                    // estimate [E]. Open to the glove side when needed.
                    // A backhand must not pull this shoe across the pivot.
                    let to = (aim - natural).reject(Vec3::Z);
                    let open = (to.dot(right) * sign).max(0.);
                    // Open the knee to give the low pocket a lane.
                    let low = (0.45 - aim.z / h).clamp(0., 0.30);
                    let lead = forward * to.dot(forward).max(0.) * (1. - 2. * low)
                        + right * (open.max(low * h) * sign);
                    let under_hip = center + right * (sign * geometry::HIP_HALF * h);
                    return under_hip + bounded(natural + lead - under_hip, 0.20 * h);
                }
                let Some(aim) = target.or(self.stride_target) else {
                    return natural;
                };
                // Aim half a shoe inside the two nearest edges [E]. The
                // normal limits on step length, lift and speed still apply.
                let aim = if self.recovering {
                    let axis = geometry::BAG_AXIS;
                    let edge = geometry::HALF_BAG - 0.5 * geometry::SHOE_WIDTH;
                    let along = |v: Vec3| v * natural.dot(v).clamp(-edge, edge);
                    along(axis) + along(axis.cross(Vec3::Z))
                } else {
                    aim
                };
                let delta = aim - natural;
                // On the way back, aim the nearer shoe at first as
                // soon as the next plant can reach the edge of the bag.
                let range = if target.is_some() { 0.38 } else { 0.24 };
                if delta.norm_sq() > (range * h).powi(2) {
                    return natural;
                }
                let reach = if target.is_some() { 0.25 } else { 0.068 };
                let wanted = natural + bounded(delta, reach * h);
                let side = (wanted - center).dot(right) * sign;
                // Place the supporting foot with room for a small
                // shift in the hips. Aiming at the absolute minimum
                // stance width forces another step on the next read.
                let spacing = if target.is_some() { 0.065 } else { 0.04 };
                wanted + right * (sign * (spacing * h - side).max(0.0))
            };
            let phase = (self.phase + 0.5 * i as f64).fract();
            let lag = (foot.sole - hip).reject(Vec3::Z);
            // The pivot can stay on first through a wider split than
            // a running step. Both knees still have to reach the hips.
            let excursion = if target.is_some() { 0.29 } else { 0.22 };
            let within_reach = lag.norm() <= excursion * h + 1e-9
                && (foot.sole - root).dot(right) * sign + 1e-9 >= 0.04 * h;
            // When the low mitt is coming down inside the lead shoe,
            // open the toe to give the bent knee room to turn out.
            // A glove outside the shoe needs the opposite lane clear.
            let toe = if sign != pivot
                && !self.recovering
                && let Some(aim) = self.reach_target
                && aim.z < 0.30 * h
                && (aim - root).dot(forward) > 0.
            {
                let low = ((0.30 - aim.z / h) / 0.125).min(1.);
                let across = (foot.sole - aim).dot(right) * sign;
                let inside = (0.5 + across / geometry::SHOE_WIDTH).clamp(0., 1.);
                forward.rotate(Vec3::Z, -sign * OPEN_STEP * low * inside)
            } else {
                forward
            };
            let reset = (foot.sole - destination(Vec3::ZERO)).reject(Vec3::Z).norm() > 0.075 * h
                || foot.forward.dot(toe) < 0.86;
            active |= reset || !foot.planted;
            if foot.planted {
                // A shuffle can finish with the pivot already on first.
                // Keep its load while the lead shoe steps to the throw.
                let holding = target.is_some()
                    && foot.forward.dot(forward) >= 0.86
                    && geometry::bag_gap(foot.sole, foot.forward, self.body.sole_length) <= 1e-9;
                let overhead = self.reach_target.is_some_and(|p| p.z >= 1.08 * h);
                let setting = (target.is_some() || overhead) && speed < 2. && supported && reset;
                let due = (setting || phase >= duty && (moving || reset)) && !holding;
                // Wait for the support shoe on a shuffle. Sprinting and
                // a root already leaving leg reach can require flight.
                if within_reach && (!due || (speed < 2. && !supported)) {
                    continue;
                }
                self.swings[i] = Some(Swing {
                    from_z: foot.sole.z,
                    elapsed: 0.0,
                    // A shuffle at the bag can start at any point in
                    // the running cycle. A correction is a short step
                    // even if the previous stride had just begun.
                    duration: if self.plant_target.is_some() && speed < 2. {
                        0.22
                    } else {
                        (1.0 - phase).max(0.24)
                    },
                });
                foot.planted = false;
            }
            let swing = self.swings[i].as_mut().unwrap();
            let prev = (swing.elapsed / swing.duration).min(1.0);
            swing.elapsed += step;
            let u = (swing.elapsed / swing.duration).min(1.0);
            // Re-evaluate the remaining portion of the step from this
            // tick's motion. The speed cap limits late changes of mind.
            // Keep the *signed* remainder through the last partial tick.
            // Otherwise a toe nearly at rest lurches forward on landing.
            let remaining = (swing.duration - swing.elapsed) * period;
            let goal = destination(velocity * (remaining + 0.5 * duty * cycle));
            let previous = travel(prev);
            let progress = travel(u);
            let fraction = if previous >= 1.0 {
                1.0
            } else {
                ((progress - previous) / (1.0 - previous)).clamp(0.0, 1.0)
            };
            let shift = (goal - foot.sole).reject(Vec3::Z) * fraction;
            let next = lag + bounded(shift, (5.5 + 1.6 * speed) * dt);
            let mut sole = hip + bounded(next, excursion * h);
            // In a shuffle the trailing leg must not sweep through the
            // support leg, even if the player abruptly changes direction.
            let side = (sole - root).dot(right) * sign;
            sole += right * (sign * (0.04 * h - side).max(0.0));
            let heading = turn(foot.forward, toe, 720.0 * DEG * dt);
            let floor = geometry::support_height(sole, heading, self.body.sole_length);
            let landing = geometry::support_height(goal, toe, self.body.sole_length);
            let arch = 4.0 * u * (1.0 - u);
            let lift = h * (0.05 + 0.10 * sprint) * arch * arch;
            let grade = swing.from_z + (landing - swing.from_z) * progress;
            let desired = if u >= 1.0 {
                floor
            } else {
                (grade + lift).max(floor)
            };
            let dz = (2.0 + 1.5 * sprint) * dt;
            sole.z = desired.clamp(foot.sole.z - dz, foot.sole.z + dz);
            if sole.z < floor && within_reach {
                // Lift clear of the vertical edge before advancing the toe.
                foot.sole.z = sole.z;
                continue;
            }
            sole.z = sole.z.max(floor);
            foot.forward = heading;
            foot.sole = sole;
            if u >= 1.0 && sole.z == floor {
                foot.planted = true;
                self.swings[i] = None;
            }
        }
        if active {
            self.phase = (self.phase + step).fract();
        }
        let swing = -m::sin(TAU * (self.phase - duty * 0.5)) * (speed / 3.5).min(1.0);
        self.pump += (swing - self.pump).clamp(-16.0 * dt, 16.0 * dt);
        // Bend for a low reach and straighten the knees overhead.
        // Less range in a sprint. The stance and both leg lengths
        // still limit hip height in balance(). Rates and ranges [E].
        let depth = self.reach_target.map_or(0., |aim| {
            let bend = (0.49 * h - aim.z).clamp(0., 0.24 * h);
            let rise = (aim.z - 0.98 * h).clamp(0., 0.06 * h);
            (bend - rise) * Self::bend_share(self.scoop_mps, speed)
        });
        let step = 0.85 * h * dt;
        self.crouch += (depth - self.crouch).clamp(-step, step);
        self.balance(root, sprint);
        self.stance
    }

    fn cadence(&self, root: Vec3, cycle: f64, duty: f64) -> f64 {
        let Some(target) = self.stride_target else {
            return 1.0;
        };
        let speed = self.velocity.norm();
        if speed < 2.0 {
            return 1.0;
        }
        let distance = target - root;
        let direction = self.velocity / speed;
        let cycles = distance.dot(direction) / (speed * cycle) - duty * 0.5;
        if !(0.08..1.8).contains(&cycles) || distance.reject(direction).norm() > 0.5 {
            return 1.0;
        }
        let nearest = ((self.phase + cycles) * 2.0).round() * 0.5 - self.phase;
        if nearest > 0.0 {
            (nearest / cycles).clamp(0.85, 1.15)
        } else {
            1.0
        }
    }

    fn balance(&mut self, root: Vec3, sprint: f64) {
        let s = &mut self.stance;
        let h = self.body.height;
        let right = s.forward.cross(Vec3::Z);
        // Project weight onto the support line. In flight and on a single
        // stance leg the horizontal motion still comes from the live path.
        let span = (s.right.sole - s.left.sole).reject(Vec3::Z);
        let share = ((root - s.left.sole).dot(span) / span.norm_sq().max(1e-9)).clamp(0.0, 1.0);
        (s.left.load, s.right.load) = match (s.left.planted, s.right.planted) {
            (true, true) => (1.0 - share, share),
            (true, false) => (1.0, 0.0),
            (false, true) => (0.0, 1.0),
            (false, false) => (0.0, 0.0),
        };
        let bob = 0.008 * sprint * m::cos(2.0 * TAU * self.phase);
        let mut z = h * (0.48 - bob - 0.035 * self.brake) - self.crouch;
        // At 0.29h horizontal reach the longest leg still gives at
        // least 0.39h of vertical room. Even a 0.15h swing over the
        // raised bag can bend the other knee into that interval.
        let mut low = 0.0_f64;
        let mut high = f64::INFINITY;
        for (foot, sign) in [(s.left, -1.0), (s.right, 1.0)] {
            let hip = root + right * (sign * geometry::HIP_HALF * h);
            let ankle = foot.sole + Vec3::Z * (geometry::ANKLE_HEIGHT * h);
            let d2 = (ankle - hip).reject(Vec3::Z).norm_sq();
            let reach = |r: f64| ankle.z + m::sqrt((r * r - d2).max(0.0));
            low = low.max(reach(self.body.leg.min));
            high = high.min(reach(self.body.leg.max));
        }
        z = z.clamp(low, high);
        s.pelvis = root.reject(Vec3::Z) + Vec3::Z * z;
    }

    /// The runner has no glove. `receiving` is his non-throwing side and
    /// the otherwise unused pocket ends at that wrist.
    pub fn runner_pose(&self) -> Pose {
        let s = self.stance;
        let body = self.body;
        let h = body.height;
        let pitch = (13.0 * (self.velocity.norm() / 9.0).min(1.0) - 5.0 * self.brake) * DEG;
        let right = s.forward.cross(Vec3::Z);
        let up = Vec3::Z * m::cos(pitch) + s.forward * m::sin(pitch);
        let across = right.rotate(up, 0.10 * self.pump);
        let ahead = up.cross(across);
        let neck = s.pelvis + up * body.spine;
        let side = |sign: f64| {
            let sole = if sign > 0.0 {
                s.right.sole
            } else {
                s.left.sole
            };
            let ankle = sole + Vec3::Z * (geometry::ANKLE_HEIGHT * h);
            let hip = s.pelvis + right * (sign * geometry::HIP_HALF * h);
            let (knee, _) = body.leg.bend(hip, ankle, s.forward);
            let shoulder = neck - up * (geometry::SHOULDER_DROP * h)
                + across * (sign * geometry::SHOULDER_HALF * h);
            let angle = self.pump * sign * 44.0 * DEG;
            let flex = (85.0 + self.pump * sign * 15.0) * DEG;
            let dir = |a| ahead * m::sin(a) - up * m::cos(a);
            let elbow = shoulder + dir(angle) * body.arm.upper;
            let wrist = elbow + dir(angle + flex) * body.arm.lower;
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
        let receiving = side(body.side);
        Pose {
            throwing: side(-body.side),
            receiving,
            neck,
            head: neck + up * (geometry::HEAD_OFFSET * h),
            pocket: receiving.wrist,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bb_observe::Hand;

    const DT: f64 = 1.0 / 60.0;

    fn measure(gait: &mut Locomotion, root: Vec3, velocity: Vec3, facing: Vec3) -> Stance {
        let previous = gait.stance();
        let s = gait.advance(DT, root, velocity, facing);
        let body = gait.body;
        assert!(s.forward.dot(previous.forward) >= m::cos(360. * DEG * DT) - 1e-10);
        assert!(
            (s.right.sole - s.left.sole).dot(s.forward.cross(Vec3::Z)) >= 0.08 * body.height - 1e-9
        );
        assert!((s.pelvis.reject(Vec3::Z) - root).norm() < 1e-9);
        let support = if s.left.planted || s.right.planted {
            1.
        } else {
            0.
        };
        assert_eq!(s.left.load + s.right.load, support);
        for (old, new) in [(previous.left, s.left), (previous.right, s.right)] {
            if old.planted && new.planted {
                assert_eq!(old.sole, new.sole);
                assert_eq!(old.forward, new.forward);
            }
            let ground = geometry::support_height(new.sole, new.forward, body.sole_length);
            assert!(new.sole.z >= ground);
            if new.planted {
                assert_eq!(new.sole.z, ground);
                assert!(new.forward.dot(s.forward) >= 0.5 - 1e-9);
            } else {
                assert_eq!(new.load, 0.);
            }
        }
        let pose = gait.runner_pose();
        let (left, right) = if body.side < 0. {
            (pose.receiving, pose.throwing)
        } else {
            (pose.throwing, pose.receiving)
        };
        assert_eq!(left.sole, s.left.sole);
        assert_eq!(right.sole, s.right.sole);
        for limb in [left, right] {
            for (bone, length) in [
                (limb.hip - limb.knee, body.leg.upper),
                (limb.knee - limb.ankle, body.leg.lower),
                (limb.shoulder - limb.elbow, body.arm.upper),
                (limb.elbow - limb.wrist, body.arm.lower),
                (pose.neck - s.pelvis, body.spine),
            ] {
                assert!((bone.norm() - length).abs() < 1e-9);
            }
        }
        s
    }

    #[test]
    fn a_stationary_reach_needs_a_swing_before_the_lead_shoe_can_plant() {
        for hand in [Hand::Right, Hand::Left] {
            let body = Skeleton::new(1.87, 1., hand).unwrap();
            let root = Vec3::ZERO;
            let mut gait = Locomotion::new(body, root, -Vec3::X);
            gait.set_plant_target(Some(root));
            let feet = |s: Stance| {
                if body.side < 0. {
                    (s.right, s.left)
                } else {
                    (s.left, s.right)
                }
            };
            let (pivot, lead) = feet(gait.stance());
            // A waist-high throw calls for a stride straight ahead.
            gait.set_reach_target(Some(-Vec3::X * 0.65 + Vec3::Z * 0.95));
            let mut lifted = false;
            for _ in 0..90 {
                let (rear, front) = feet(measure(&mut gait, root, Vec3::ZERO, -Vec3::X));
                assert!(rear.planted);
                assert_eq!(pivot.sole, rear.sole);
                if !front.planted {
                    lifted = true;
                }
                if !lifted {
                    assert_eq!(front.sole, lead.sole);
                }
            }
            let (_, front) = feet(gait.stance());
            assert!(lifted && front.planted);
            assert!(front.sole.x < lead.sole.x - 0.2);
            assert!(geometry::bag_gap(front.sole, front.forward, body.sole_length) > 0.);
        }
    }

    #[test]
    fn a_low_reach_steps_forward_and_outside_the_glove_lane() {
        for hand in [Hand::Right, Hand::Left] {
            let body = Skeleton::new(1.87, 1., hand).unwrap();
            let root = Vec3::ZERO;
            let mut gait = Locomotion::new(body, root, -Vec3::X);
            gait.set_plant_target(Some(root));
            let feet = |s: Stance| {
                if body.side < 0. {
                    (s.right, s.left)
                } else {
                    (s.left, s.right)
                }
            };
            let (pivot, lead) = feet(gait.stance());
            gait.set_reach_target(Some(-Vec3::X * 0.65 + Vec3::Z * geometry::RIM));
            let mut lifted = false;
            for _ in 0..90 {
                let (rear, front) = feet(measure(&mut gait, root, Vec3::ZERO, -Vec3::X));
                assert!(rear.planted);
                assert_eq!(rear.sole, pivot.sole);
                lifted |= !front.planted;
            }
            let (_, front) = feet(gait.stance());
            let step = front.sole - lead.sole;
            assert!(lifted && front.planted);
            assert!(step.x < 0. && step.y * body.side > 0.2);
            assert!(geometry::bag_gap(front.sole, front.forward, body.sole_length) > 0.);
        }
    }

    #[test]
    fn a_low_pick_opens_only_the_free_toe_and_the_step_back_closes_it() {
        for hand in [Hand::Right, Hand::Left] {
            let body = Skeleton::new(1.87, 1., hand).unwrap();
            let root = Vec3::Y * 2.;
            let forward = -Vec3::X;
            let mut gait = Locomotion::new(body, root, forward);
            let lead = |s: Stance| if body.side < 0. { s.left } else { s.right };
            let mut last = forward;
            for low in [true, false] {
                gait.set_reach_target(
                    low.then_some(root + forward * 0.5 + Vec3::Z * geometry::RIM),
                );
                for _ in 0..90 {
                    let s = measure(&mut gait, root, Vec3::ZERO, forward);
                    let toe = lead(s).forward;
                    assert!(last.dot(toe) >= m::cos(720. * DEG * DT) - 1e-9);
                    last = toe;
                }
                assert!(lead(gait.stance()).planted);
                let target = if low { OPEN_STEP } else { 0. };
                assert!(last.dot(forward.rotate(Vec3::Z, -body.side * target)) > 1. - 1e-9);
            }
        }
    }

    #[test]
    fn a_small_weight_shift_need_not_lift_the_pivot() {
        for hand in [Hand::Left, Hand::Right] {
            let body = Skeleton::new(1.88, 1., hand).unwrap();
            let forward = geometry::BAG_AXIS;
            let root = -forward * 0.44;
            let mut gait = Locomotion::new(body, root, forward);
            let pivot = |s: Stance| if body.side < 0. { s.right } else { s.left };
            gait.set_plant_target(Some(Vec3::ZERO));
            for _ in 0..45 {
                measure(&mut gait, root, Vec3::ZERO, forward);
            }
            let start = pivot(gait.stance());
            assert!(start.planted);
            assert_eq!(
                geometry::bag_gap(start.sole, start.forward, body.sole_length),
                0.
            );
            let velocity = forward.cross(Vec3::Z) * (-body.side * 0.09);
            for i in 1..=12 {
                let next = root + velocity * (i as f64 * DT);
                let foot = pivot(measure(&mut gait, next, velocity, forward));
                assert!(foot.planted);
                assert_eq!(foot.sole, start.sole);
            }
        }
    }

    #[test]
    fn straightening_for_a_high_throw_takes_time_and_keeps_both_feet_down() {
        for hand in [Hand::Left, Hand::Right] {
            let body = Skeleton::new(1.88, 1., hand).unwrap();
            let mut gait = Locomotion::new(body, Vec3::ZERO, -Vec3::X);
            let start = gait.stance();
            gait.set_reach_target(Some(Vec3::Z * 2.4));
            let mut z = start.pelvis.z;
            for _ in 0..20 {
                let s = measure(&mut gait, Vec3::ZERO, Vec3::ZERO, -Vec3::X);
                assert!(s.left.planted && s.right.planted);
                assert!((s.pelvis.z - z).abs() <= 0.85 * body.height * DT + 1e-9);
                z = s.pelvis.z;
            }
            assert!(z > start.pelvis.z + 0.05);
        }
    }

    #[test]
    fn either_foot_can_lead_the_return_while_the_glove_goes_elsewhere() {
        let forward = geometry::BAG_AXIS;
        let right = forward.cross(Vec3::Z);
        for hand in [Hand::Right, Hand::Left] {
            for sign in [-1., 1.] {
                let body = Skeleton::new(1.88, 1., hand).unwrap();
                let root = -forward * 0.60 + right * (0.17 * sign);
                let mut gait = Locomotion::new(body, root, forward);
                gait.return_to_bag();
                gait.set_reach_target(Some(root - forward + Vec3::Z));
                let mut lifted = false;
                let near = |s: Stance| if sign > 0. { s.left } else { s.right };
                let start = near(gait.stance());
                let gap = |f: Foot| geometry::bag_gap(f.sole, f.forward, body.sole_length);
                assert!(gap(start) > 0.);
                for _ in 0..30 {
                    let s = measure(&mut gait, root, Vec3::ZERO, forward);
                    assert!(s.left.planted || s.right.planted);
                    lifted |= !near(s).planted;
                }
                assert!(lifted);
                assert!(gap(near(gait.stance())) < gap(start));
            }
        }
    }

    #[test]
    fn a_plant_request_needs_time_and_reach_and_leaves_the_support_shoe_fixed() {
        let forward = geometry::BAG_AXIS;
        for hand in [Hand::Right, Hand::Left] {
            let body = Skeleton::new(1.88, 1., hand).unwrap();
            let (mut touches, mut misses) = (0, 0);
            for distance in [0.44, 0.50, 0.56, 0.75, 1.0] {
                let root = -forward * distance;
                let mut gait = Locomotion::new(body, root, forward);
                let feet = |s: Stance| {
                    if body.side < 0. {
                        (s.right, s.left)
                    } else {
                        (s.left, s.right)
                    }
                };
                let (start, support) = feet(gait.stance());
                let gap = |f: Foot| geometry::bag_gap(f.sole, f.forward, body.sole_length);
                assert!(gap(start) > 0.);
                gait.set_plant_target(Some(
                    -forward * 0.15 - forward.cross(Vec3::Z) * (body.side * 0.15),
                ));
                let mut lifted = false;
                for _ in 0..90 {
                    let (step, anchor) = feet(measure(&mut gait, root, Vec3::ZERO, forward));
                    assert!(anchor.planted);
                    assert_eq!(anchor.sole, support.sole);
                    lifted |= !step.planted;
                }
                let (end, _) = feet(gait.stance());
                assert!(end.planted);
                if gap(end) == 0. {
                    assert!(lifted);
                    touches += 1;
                } else {
                    misses += 1;
                }
            }
            assert!(touches > 0 && misses > 0);
        }
    }

    #[test]
    fn accelerating_runner_alternates_plants_and_flight_over_first() {
        let forward = geometry::BAG_AXIS;
        let mut touches = 0;
        for h in [1.5, 1.89, 2.2] {
            for limit in [6.5_f64, 8.0, 9.5, 11.] {
                let body = Skeleton::new(h, 1.0, Hand::Right).unwrap();
                let mut root = -forward * 27.43;
                let mut gait = Locomotion::new(body, root, forward);
                gait.set_stride_target(Some(forward.cross(Vec3::Z) * 0.12));
                let mut plants = Vec::new();
                let mut airborne = false;
                let mut pump = [false; 2];
                let mut speed = 0.0_f64;
                let mut touched = false;
                while root.dot(forward) < 3. {
                    speed = (speed + 7.0 * DT).min(limit);
                    let velocity = forward * speed;
                    root += velocity * DT;
                    let old = gait.stance();
                    let s = measure(&mut gait, root, velocity, forward);
                    let pose = gait.runner_pose();
                    airborne |= !s.left.planted && !s.right.planted;
                    let arm = (pose.throwing.elbow - pose.throwing.shoulder).dot(forward);
                    pump[0] |= arm < -0.1;
                    pump[1] |= arm > 0.1;
                    for (i, (a, b)) in [(old.left, s.left), (old.right, s.right)]
                        .into_iter()
                        .enumerate()
                    {
                        if !a.planted && b.planted {
                            plants.push(i);
                            touched |= geometry::bag_gap(b.sole, b.forward, body.sole_length) == 0.;
                        }
                    }
                }
                touches += usize::from(touched);
                assert!(airborne && pump == [true, true]);
                assert!(
                    plants.len() > 8 && plants.windows(2).all(|pair| pair[0] != pair[1]),
                    "h={h} speed={limit}: {plants:?}"
                );
            }
        }
        assert!(touches > 0);
    }

    #[test]
    fn sideways_braking_turn_and_stop_preserve_support_and_joint_limits() {
        for hand in [Hand::Left, Hand::Right] {
            let body = Skeleton::new(1.85, 1., hand).unwrap();
            let mut root = -Vec3::Y * 4.;
            let mut gait = Locomotion::new(body, root, Vec3::Y);
            gait.set_plant_target(Some(-Vec3::Y * body.side * 0.2));
            for i in 0..180 {
                let velocity = Vec3::Y * (8.0 - i as f64 * DT * 8.).max(0.);
                root += velocity * DT;
                measure(&mut gait, root, velocity, -Vec3::X);
            }
            let stopped = gait.stance();
            assert!(stopped.left.planted && stopped.right.planted);
            assert!(stopped.forward.dot(-Vec3::X) > 0.999);
            for _ in 0..60 {
                assert_eq!(measure(&mut gait, root, Vec3::ZERO, -Vec3::X), stopped);
            }
            let mut misses = 0;
            for heading in [Vec3::Y, -Vec3::Y, Vec3::X, Vec3::ZERO] {
                for _ in 0..40 {
                    let velocity = heading * 7.0;
                    root += velocity * DT;
                    let s = measure(&mut gait, root, velocity, heading);
                    if root.norm() > 1. && (s.left.planted || s.right.planted) {
                        for shoe in [s.left, s.right] {
                            assert!(
                                geometry::bag_gap(shoe.sole, shoe.forward, body.sole_length) > 0.
                            );
                        }
                        misses += 1;
                    }
                }
            }
            assert!(misses > 0);
        }
    }
}
