//! Drive the existing fixed-length chains from the live feet and a perceived
//! target. Coordinates are in the field axes relative to first, metres.
use super::geometry::{self, GloveFrame, LEAN_DEG, PITCH_DEG, WRIST_DEG};
use super::locomotion::{OPEN_STEP, Stance};
use super::{Pose, Side, Skeleton};
use bb_math::{
    Vec3, m,
    units::{DEG, G},
};

/// Estimated maximum joint speeds [E]. A new target never resets these.
const TRUNK_RATE: f64 = 155.0 * DEG;
const KNEE_TURN_RATE: f64 = 300. * DEG;
const HIP_ROLL_RATE: f64 = 240. * DEG;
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

/// How the hand presents the glove. Unit vectors at right angles.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hold {
    /// Out of the open front of the glove.
    pub face: Vec3,
    /// From the heel toward the fingertips.
    pub fingers: Vec3,
}

/// The weight of his free choice of roll against the line of the
/// forearm [E]. It decides only when the palm is square to the forearm.
const FREE_ROLL: f64 = 0.25;
/// Leather may brush the dirt. Lift a buried glove this far clear.
const SKIM: f64 = 0.001;
/// On a low ball he lays the glove back like a ramp, fingertips to the
/// dirt, as far as this before he gives up any height [E].
const LAY_BACK: f64 = 60. * DEG;

#[derive(Clone, Copy)]
struct Arm {
    upper: Vec3,
    forearm: Vec3,
    face: Vec3,
    fingers: Vec3,
}

/// The fingers continue the forearm as far as the wrist allows. With the
/// palm square to the forearm the roll is free. He then points them away
/// from his belt: up for a high ball, down for a low one and along the
/// reach on a wide one [E].
fn point_fingers(forearm: Vec3, face: Vec3, away: Vec3) -> Vec3 {
    let wanted = forearm.reject(face) + away.reject(face).normalized() * FREE_ROLL;
    for v in [wanted, Vec3::Z.reject(face), Vec3::Y.reject(face)] {
        if v.norm_sq() > 1e-12 {
            return v.normalized();
        }
    }
    Vec3::X.reject(face).normalized()
}

fn square(fingers: Vec3, face: Vec3, otherwise: Vec3) -> Vec3 {
    let v = fingers.reject(face);
    if v.norm_sq() > 1e-12 {
        v.normalized()
    } else {
        point_fingers(otherwise, face, otherwise)
    }
}

#[derive(Clone, Default)]
pub(crate) struct Reach {
    lean: f64,
    pitch: f64,
    arm: Option<Arm>,
    knee_turn: [f64; 2],
    swivel: f64,
    knee_room: [f64; 2],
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
            fingers: rotate(self.fingers),
        }
    }

    fn swivel(s: Side, pocket: Vec3, face: Vec3, angle: f64, away: Vec3) -> Self {
        let axis = (pocket - s.shoulder).normalized();
        let upper = (s.elbow - s.shoulder).rotate(axis, angle);
        let forearm = (pocket - (s.shoulder + upper)).normalized();
        let face = toward(forearm, face, WRIST_DEG * DEG);
        Self {
            upper: upper.normalized(),
            forearm,
            face,
            fingers: point_fingers(forearm, face, away),
        }
    }

    fn desired(pose: &Pose, aim: Vec3, away: Vec3) -> Self {
        let s = pose.receiving;
        let forearm = (s.wrist - s.elbow).normalized();
        let face = toward(forearm, aim, WRIST_DEG * DEG);
        Self {
            upper: (s.elbow - s.shoulder).normalized(),
            forearm,
            face,
            fingers: point_fingers(forearm, face, away),
        }
    }

    /// Move the shoulder, then flex and swivel the elbow. Transport the
    /// hand with each joint before spending any wrist rotation.
    fn follow(self, goal: Self, dt: f64) -> Self {
        let (axis, angle) = turn(self.upper, goal.upper, SHOULDER_RATE * dt);
        let upper = self.upper.rotate(axis, angle);
        let carried = self.forearm.rotate(axis, angle);
        let face = self.face.rotate(axis, angle);
        let fingers = self.fingers.rotate(axis, angle);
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
        let face = toward(forearm, face, WRIST_DEG * DEG);
        // The forearm rolls the fingers at the same limited rate.
        let fingers = toward(rotate(fingers).normalized(), goal.fingers, WRIST_RATE * dt);
        Self {
            upper: upper.normalized(),
            forearm,
            face,
            fingers: square(fingers, face, goal.fingers),
        }
    }
}

// Rotate the bent leg about its two fixed endpoints. A nearly
// straight leg has very little scope to move the knee this way.
fn turn_knee(leg: Side, angle: f64) -> Vec3 {
    let axis = (leg.hip - leg.ankle).normalized();
    leg.ankle + (leg.knee - leg.ankle).rotate(axis, angle)
}

impl Skeleton {
    // The pocket centre and the height of the lowest leather above the dirt.
    fn glove_gap(&self, shoulder: Vec3, arm: Arm, closed: bool) -> Option<(Vec3, f64)> {
        let elbow = shoulder + arm.upper * self.arm.upper;
        let pocket = elbow + arm.forearm * (self.arm.lower + self.wrist_to_pocket);
        let glove = GloveFrame::new(pocket, arm.face, arm.fingers, self.side)?;
        Some((pocket, glove.clearance(self.glove, closed)))
    }

    // The dirt is solid. A player who plans his reach first lays the glove
    // back, which keeps the pocket low. Then raise the pocket until all of
    // the leather is on or above the dirt. Keep both arm bones and the
    // side of the elbow. None if the glove is already clear.
    fn off_the_dirt(&self, shoulder: Vec3, mut arm: Arm, closed: bool, plan: bool) -> Option<Arm> {
        let (_, mut best) = self.glove_gap(shoulder, arm, closed)?;
        if best >= 0. {
            return None;
        }
        if plan {
            let square_on = arm;
            for step in 1..=12 {
                let angle = LAY_BACK * f64::from(step) / 12.;
                let (sin, cos) = (m::sin(angle), m::cos(angle));
                let face = square_on.face * cos - square_on.fingers * sin;
                let face = toward(square_on.forearm, face, WRIST_DEG * DEG);
                let fingers = square_on.fingers * cos + square_on.face * sin;
                let laid = Arm {
                    face,
                    fingers: square(fingers, face, square_on.forearm),
                    ..square_on
                };
                let Some((_, gap)) = self.glove_gap(shoulder, laid, closed) else {
                    continue;
                };
                if gap > best {
                    (arm, best) = (laid, gap);
                    if best >= 0. {
                        break;
                    }
                }
            }
        }
        for _ in 0..6 {
            let Some((pocket, gap)) = self.glove_gap(shoulder, arm, closed) else {
                break;
            };
            if gap >= 0. {
                break;
            }
            let elbow = shoulder + arm.upper * self.arm.upper;
            let target = pocket + Vec3::Z * (SKIM - gap);
            let (elbow, pocket) = self.gloved_arm.bend(shoulder, target, elbow - shoulder);
            let forearm = (pocket - elbow).normalized();
            let face = toward(forearm, arm.face, WRIST_DEG * DEG);
            arm = Arm {
                upper: (elbow - shoulder).normalized(),
                forearm,
                face,
                fingers: square(arm.fingers, face, forearm),
            };
        }
        Some(arm)
    }

    // Allow a small rotation at the hip over the supported foot [E].
    // Prefer the smallest correction. Do not ask the knee to cross
    // the midline to make room for the arm.
    fn make_room(&self, leg: Side, shoulder: Vec3, arm: Arm, outside: Vec3, pelvis: Vec3) -> f64 {
        let room = 0.020 * self.height;
        let mut best = self.leg_gap(shoulder, arm, leg);
        if best >= room {
            return 0.;
        }
        let mut chosen = 0.;
        let inside = ((leg.knee - pelvis).dot(outside)).min(geometry::THIGH_RADIUS * self.height);
        for degrees in [5., -5., 10., -10., 15., -15., 20., -20.] {
            let angle = degrees * DEG * self.side;
            let knee = turn_knee(leg, angle);
            if (knee - pelvis).dot(outside) < inside {
                continue;
            }
            let gap = self.leg_gap(shoulder, arm, Side { knee, ..leg });
            if gap > best + 1e-8 {
                chosen = angle;
                best = gap;
                if best >= room {
                    break;
                }
            }
        }
        chosen
    }

    // A bent arm can reach the same pocket with different positions
    // of the elbow. Choose a lane from the current stance and intended
    // reach. The rate-limited arm follows this goal over the next tick.
    fn clear_knees(&self, pose: &Pose, pocket: Vec3, goal: Arm, face: Vec3) -> f64 {
        let mut chosen = 0.;
        let room = 0.015 * self.height; // margin for the moving knee [E]
        let mut best = self.leg_clearance(pose, goal);
        if best >= room {
            return chosen;
        }
        let s = pose.receiving;

        // Try small changes first. This swivel preserves the shoulder,
        // pocket and elbow flexion. The usable range is estimated [E].
        for degrees in [15., -15., 30., -30., 45., -45., 60., -60.] {
            let angle = self.side * degrees * DEG;
            let other = Arm::swivel(s, pocket, face, angle, goal.fingers);
            let gap = self.leg_clearance(pose, other);
            if gap > best {
                best = gap;
                chosen = angle;
                if best >= room {
                    break;
                }
            }
        }
        chosen
    }

    // Both legs matter on a backhand. Clearing the lead knee alone
    // can put the forearm through the opposite thigh.
    fn leg_clearance(&self, pose: &Pose, arm: Arm) -> f64 {
        self.leg_gap(pose.receiving.shoulder, arm, pose.receiving)
            .min(self.leg_gap(pose.receiving.shoulder, arm, pose.throwing))
    }
    fn leg_gap(&self, shoulder: Vec3, arm: Arm, s: Side) -> f64 {
        let elbow = shoulder + arm.upper * self.arm.upper;
        let wrist = elbow + arm.forearm * self.arm.lower;
        let gap = |a, b, r: f64, c, d, s: f64| {
            let (p, q) = geometry::closest_on_limbs(a, b, c, d);
            (q - p).norm() - (r + s) * self.height
        };
        let distance = |a, b, r| {
            gap(a, b, r, s.knee, s.hip, geometry::THIGH_RADIUS).min(gap(
                a,
                b,
                r,
                s.ankle,
                s.knee,
                geometry::SHIN_RADIUS,
            ))
        };
        distance(elbow, wrist, geometry::FOREARM_RADIUS).min(distance(
            shoulder,
            elbow,
            geometry::UPPER_ARM_RADIUS,
        ))
    }

    /// With the hips bent at this angle, turn the gloved shoulder
    /// toward the target. The shoulder starts to one side of the spine.
    /// Use the same axes as receive_at. Only the actual pose can touch.
    fn shoulder_line(&self, feet: Stance, target: Vec3, pitch: f64) -> (f64, Vec3) {
        let d = target - feet.pelvis;
        let side = feet.forward.cross(Vec3::Z) * self.side;
        let trunk = Vec3::Z * m::cos(pitch) + feet.forward * m::sin(pitch);
        let length = self.spine - super::geometry::SHOULDER_DROP * self.height;
        let half = super::geometry::SHOULDER_HALF * self.height;
        let lean = (m::atan2(d.dot(side), d.dot(trunk)) - m::atan2(half, length))
            .clamp(-LEAN_DEG * DEG, LEAN_DEG * DEG);
        let up = trunk * m::cos(lean) + side * m::sin(lean);
        let across = side * m::cos(lean) - trunk * m::sin(lean);
        (lean, feet.pelvis + up * length + across * half)
    }

    fn overhead(&self, feet: Stance, target: Vec3) -> (f64, f64, Vec3) {
        let d = target - feet.pelvis;
        let pitch = m::atan2(d.dot(feet.forward), d.z).clamp(0., PITCH_DEG * DEG);
        let (lean, shoulder) = self.shoulder_line(feet, target, pitch);
        (pitch, lean, shoulder)
    }

    /// Plan from the estimated line across first. Allow for the offset of
    /// the gloved shoulder and leave flexion available for a late correction.
    /// These margins are choices [E], never a test of whether he catches it.
    /// Returns the desired hip position and reach ahead of the chest.
    pub(crate) fn receive_plan(&self, estimate: Vec3, facing: Vec3) -> (Vec3, f64) {
        let lateral = facing.cross(Vec3::Z) * self.side;
        let h = self.height;
        let side = estimate.dot(lateral);
        let high = (estimate.z - 0.76 * h).max(0.);
        let low = (0.52 * h - estimate.z).max(0.);
        let arm = self.gloved_arm.max;
        let vertical = high.max(low).min(arm);
        let room = m::sqrt((arm * arm - vertical * vertical).max(0.));
        let shoulder = super::geometry::SHOULDER_HALF * h;
        // Move early enough to get the gloved shoulder behind a wide
        // ball. Allow a lean either way, including across the body.
        let width = 0.56 * room + 0.095 * h;
        // With a low glove there is little arm left to spend across the
        // body. Bring the shoulder nearer the line before bending over.
        let sink = ((low / h - 0.15) / 0.30).clamp(0., 1.);
        let width = width * (1. - sink) + 0.05 * h * sink;
        let step = side - side.clamp(shoulder - width, shoulder + width);
        let across = (side - step - shoulder).abs();
        let ahead = (0.36 * h - 0.62 * high - 0.28 * across).clamp(0.08 * h, 0.36 * h);
        let ahead = ahead * (1. - sink) + 0.305 * h * sink;
        (lateral * step, ahead)
    }
}

/// A two-foot vertical jump from rest [E]. Commit to a takeoff speed
/// from the estimated height and arrival time. Later looks can move
/// the arm, never the apex or the landing.
#[derive(Clone, Copy)]
pub(crate) struct Jump {
    feet: Stance,
    takeoff: f64,
    rise: f64,
}

impl Jump {
    const LOAD: f64 = 0.18;

    pub(crate) fn plan(
        body: &Skeleton,
        feet: Stance,
        target: Vec3,
        remaining: f64,
        now: f64,
    ) -> Option<Self> {
        if !feet.left.planted || !feet.right.planted || feet.pelvis.z < 0.4 * body.height {
            return None;
        }
        if target.z < 1.08 * body.height {
            return None;
        }
        // Height alone overstates his reach. Budget the part of the arm
        // needed in front and across, even with a well aligned shoulder.
        let (_, _, shoulder) = body.overhead(feet, target);
        let offset = target - shoulder;
        let vertical_sq = body.gloved_arm.max.powi(2) - offset.reject(Vec3::Z).norm_sq();
        if vertical_sq <= 0. {
            return None; // A vertical jump cannot close this sideways gap.
        }
        let need = offset.z - m::sqrt(vertical_sq);
        if need <= 0. {
            return None;
        }
        // Keep enough spare reach to adjust to a sideways miss
        // instead of aiming to catch at full extension [E].
        let lift = (need + 0.09 * body.height).min(0.20 * body.height);
        let rise = m::sqrt(2. * lift / G);
        if remaining > Self::LOAD + rise + 0.12 || remaining <= Self::LOAD {
            return None;
        }
        Some(Self {
            feet,
            // Hold a short set before the dip if both feet are ready early.
            takeoff: now + (remaining - rise).max(Self::LOAD),
            rise,
        })
    }

    pub(crate) fn stance(self, now: f64) -> Option<Stance> {
        let t = now - self.takeoff;
        let after = t - 2. * self.rise;
        if after >= Self::LOAD {
            return None;
        }
        let mut feet = self.feet;
        if t > 0. && after < 0. {
            let z = 0.5 * G * t * (-after);
            feet.pelvis.z += z;
            for foot in [&mut feet.left, &mut feet.right] {
                foot.sole.z += z;
                foot.planted = false;
                foot.load = 0.;
            }
        } else {
            // Dip before pushing off and absorb the same vertical
            // impulse on landing. Match vertical velocity at both ends.
            let u = (after.max(-t) / Self::LOAD).clamp(0., 1.);
            feet.pelvis.z -= G * self.rise * Self::LOAD * u * (1. - u).powi(2);
        }
        Some(feet)
    }
}

impl Reach {
    /// `closed` once the glove has shut on the ball. Its folded leather
    /// then has a different outside.
    pub(crate) fn advance(
        &mut self,
        body: &Skeleton,
        feet: Stance,
        aim: Option<Aim>,
        closed: bool,
        dt: f64,
    ) -> Option<(Pose, Hold)> {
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
        // Hinge over the hips to keep the mitt ahead of a bent knee.
        // Use height above the dirt here. Sinking the hips must not
        // cancel the bend just as the hand is going down for the pick.
        let pitch = (0.14 + (offset.dot(forward) - 0.30) * 0.8 + (0.64 - request.z / h) * 1.65)
            .clamp(0., PITCH_DEG * DEG);
        let lean = ((offset.dot(right) * body.side - super::geometry::SHOULDER_HALF) * 1.45)
            .clamp(-LEAN_DEG * DEG, LEAN_DEG * DEG);
        // Blend out of the ordinary reach as he straightens. These
        // are desired angles only. The original rate limits still apply.
        let (pitch, lean) = if request.z > h {
            let (high_pitch, high_lean, _) = body.overhead(feet, request);
            let weight = ((request.z / h - 1.) / 0.08).min(1.);
            (
                pitch + weight * (high_pitch - pitch),
                lean + weight * (high_lean - lean),
            )
        } else if request.z < 0.30 * h && offset.dot(forward) > 0. {
            // Over a bent knee, drop the glove shoulder toward the
            // pick instead of trying to do all the work with the arm.
            let (low_lean, _) = body.shoulder_line(feet, request, pitch);
            let weight = ((0.30 - request.z / h) / 0.20).min(1.);
            (pitch, lean + weight * (low_lean - lean))
        } else {
            (pitch, lean)
        };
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
        // The hip turns the knee toward the actual toe, even when the
        // shoe fell short of the intended angle. Keep both chain ends
        // fixed and unwind over several ticks on the return to first.
        for (i, (leg, foot, sign)) in [
            (&mut pose.throwing, rear, -body.side),
            (&mut pose.receiving, lead, body.side),
        ]
        .into_iter()
        .enumerate()
        {
            let angle = &mut self.knee_turn[i];
            let low = aim.is_some_and(|a| a.target.z < 0.30 * h);
            let wanted = if low || (*angle > 0. && foot.planted) {
                m::atan2(foot.forward.dot(right) * sign, foot.forward.dot(forward))
                    .clamp(0., OPEN_STEP)
            } else {
                0.
            };
            let step = KNEE_TURN_RATE * dt;
            *angle += (wanted - *angle).clamp(-step, step);
            if *angle > 0. {
                let pole = forward.rotate(Vec3::Z, -sign * *angle);
                leg.knee = body.leg.bend(leg.hip, leg.ankle, pole).0;
            }
        }
        // Keep the previous arm in the torso frame. Turning and leaning
        // carry it with the shoulders before any new joint rotation.
        let up = (pose.neck - feet.pelvis).normalized();
        let lateral = (pose.receiving.shoulder - pose.throwing.shoulder).normalized() * body.side;
        let ahead = up.cross(lateral);
        // Carry the bare arm low and outside the throwing shoulder.
        // Keep this bend in the torso frame as he turns into a backhand.
        let bare = &mut pose.throwing;
        let outside = -lateral * body.side;
        let rest = bare.shoulder + (outside * 0.11 + ahead * 0.06 - up * 0.25) * h;
        (bare.elbow, bare.wrist) = body.arm.bend(bare.shoulder, rest, outside - ahead);
        // Keep the receiving elbow behind the mitt on an overhand
        // reach. The forearm can otherwise get to a high throw first.
        let glove = &mut pose.receiving;
        let pole = outside * -0.35 - Vec3::Z * 0.55 - aim.map_or(forward, |a| a.face);
        let (elbow, pocket) = body.gloved_arm.bend(glove.shoulder, request, pole);
        glove.elbow = elbow;
        glove.wrist = elbow + (pocket - elbow).normalized() * body.arm.lower;
        let face = aim.map_or(forward, |a| a.face);
        let away = pocket - (feet.pelvis + up * (0.08 * h));
        let mut goal = Arm::desired(&pose, face, away);
        let low = aim.is_some() && request.z < 0.60 * h;
        // First open the space under the glove, then bend the arm
        // around the knees as they actually are on this tick.
        let shoulder = pose.receiving.shoulder;
        let [rear_room, lead_room] = &mut self.knee_room;
        for (leg, angle, sign) in [
            (&mut pose.throwing, rear_room, -body.side),
            (&mut pose.receiving, lead_room, body.side),
        ] {
            let wanted = if low {
                body.make_room(*leg, shoulder, goal, right * sign, feet.pelvis)
            } else {
                0.
            };
            let limit = HIP_ROLL_RATE * dt;
            *angle += (wanted - *angle).clamp(-limit, limit);
            if *angle != 0. {
                leg.knee = turn_knee(*leg, *angle);
            }
        }
        // Do not change the requested bend from one side of the knee
        // to the other in a single tick on a small revision of the read.
        let wanted = if low {
            body.clear_knees(&pose, pocket, goal, face)
        } else {
            0.
        };
        let limit = SHOULDER_RATE * dt;
        self.swivel += (wanted - self.swivel).clamp(-limit, limit);
        if self.swivel != 0. {
            goal = Arm::swivel(pose.receiving, pocket, face, self.swivel, away);
        }
        // He does not ask for a place that would bury the leather. The
        // carried arm can still arrive low, and then the dirt stops it.
        let torso = |v: Vec3| Vec3::new(v.dot(lateral), v.dot(ahead), v.dot(up));
        let goal = body
            .off_the_dirt(shoulder, goal, closed, true)
            .unwrap_or(goal)
            .transform(torso);
        let carried = self.arm.map_or(goal, |old| old.follow(goal, dt));
        let mut arm = carried.transform(|v| lateral * v.x + ahead * v.y + up * v.z);
        self.arm = Some(match body.off_the_dirt(shoulder, arm, closed, false) {
            Some(stopped) => {
                arm = stopped;
                stopped.transform(torso)
            }
            None => carried,
        });
        let s = &mut pose.receiving;
        s.elbow = s.shoulder + arm.upper * body.arm.upper;
        s.wrist = s.elbow + arm.forearm * body.arm.lower;
        pose.pocket = s.wrist + arm.forearm * body.wrist_to_pocket;
        Some((
            pose,
            Hold {
                face: arm.face,
                fingers: arm.fingers,
            },
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::body::locomotion::Locomotion;
    use bb_observe::Hand;

    #[test]
    fn a_jump_requires_support_and_costs_the_touch_until_landing() {
        let body = Skeleton::new(1.9, 1., Hand::Left).unwrap();
        let set = Locomotion::new(body, Vec3::ZERO, -Vec3::X).stance();
        let mut moving = set;
        moving.left.planted = false;
        assert!(Jump::plan(&body, moving, Vec3::Z * 2.5, 0.4, 0.).is_none());
        assert!(Jump::plan(&body, set, Vec3::Z * 1.5, 0.4, 0.).is_none());
        assert!(Jump::plan(&body, set, Vec3::Z * 2.5, 0.1, 0.).is_none());
        let jump = Jump::plan(&body, set, Vec3::Z * 2.5, 0.4, 0.).unwrap();
        let top = jump.takeoff + jump.rise;
        let apex = jump.stance(top).unwrap();
        let landed = jump.stance(top + jump.rise + 0.01).unwrap();
        assert!(jump.stance(jump.takeoff / 2.).unwrap().pelvis.z < set.pelvis.z);
        for (f, g) in [(apex.left, landed.left), (apex.right, landed.right)] {
            assert!(!f.planted && f.load == 0. && g.planted);
            assert!(super::super::geometry::bag_gap(f.sole, f.forward, body.sole_length) > 0.);
            assert_eq!(
                super::super::geometry::bag_gap(g.sole, g.forward, body.sole_length),
                0.
            );
        }
        let z = |t| jump.stance(t).unwrap().pelvis.z;
        let dt = 1. / 60.;
        let accel = (z(top + dt) - 2. * z(top) + z(top - dt)) / (dt * dt);
        assert!((accel + G).abs() < 1e-8);
    }

    #[test]
    fn a_high_backhand_can_require_lift_at_the_same_height_as_a_standing_catch() {
        for hand in [Hand::Left, Hand::Right] {
            let body = Skeleton::new(1.9, 1., hand).unwrap();
            let set = Locomotion::new(body, Vec3::ZERO, -Vec3::X).stance();
            let high = Vec3::Z * 2.16 - Vec3::X * 0.18;
            let side = body.lateral();
            // The same set, read time and height. A bigger sideways
            // component takes away some of the vertical reach.
            assert!(Jump::plan(&body, set, high, 0.4, 0.).is_none());
            let jump = Jump::plan(&body, set, high - side * 0.6, 0.4, 0.).unwrap();
            assert!(jump.stance(0.4).unwrap().pelvis.z > set.pelvis.z);
            assert!(Jump::plan(&body, set, high - side * 1.5, 0.4, 0.).is_none());
        }
    }

    #[test]
    fn hinge_and_lean_preserve_the_shoulders_on_a_low_pick_and_a_high_reach() {
        for hand in [Hand::Left, Hand::Right] {
            let body = Skeleton::new(1.89, 1., hand).unwrap();
            for z in [0.14, 2.2] {
                let mut gait = Locomotion::new(body, Vec3::ZERO, -Vec3::X);
                let mut reach = Reach::default();
                let aim = Aim {
                    target: Vec3::Z * z + body.lateral() * 0.30 - Vec3::X * 0.46,
                    face: -Vec3::X,
                };
                gait.set_reach_target(Some(aim.target));
                let mut aligned = false;
                for _ in 0..45 {
                    let feet = gait.advance(1. / 60., Vec3::ZERO, Vec3::ZERO, -Vec3::X);
                    let (pose, _) = reach.advance(&body, feet, Some(aim), false, 1. / 60.).unwrap();
                    let span = pose.receiving.shoulder - pose.throwing.shoulder;
                    let half = body.height * super::super::geometry::SHOULDER_HALF;
                    assert!((span.norm() - 2. * half).abs() < 1e-9);
                    let (lean, shoulder) = body.shoulder_line(feet, aim.target, reach.pitch);
                    if (reach.lean - lean).abs() < 1e-9 {
                        aligned = true;
                        assert!((pose.receiving.shoulder - shoulder).norm() < 1e-9);
                    }
                }
                assert!(aligned);
            }
        }
    }

    #[test]
    fn a_low_reach_can_clear_a_thigh_without_moving_the_desired_pocket() {
        for hand in [Hand::Right, Hand::Left] {
            let h = 1.88;
            let body = Skeleton::new(h, 1., hand).unwrap();
            let forward = -Vec3::X;
            let mut feet = Locomotion::new(body, Vec3::ZERO, forward).stance();
            feet.pelvis = Vec3::Z * (0.31 * h);
            let mut cleared = false;
            for (depth, lateral) in (4..=8).flat_map(|d| (-6..=6).map(move |l| (d, l))) {
                let target = (forward * (depth as f64 * 0.04)
                    + Vec3::Y * (lateral as f64 * 0.04)
                    + Vec3::Z * 0.13)
                    * h;
                let aim = Aim {
                    target,
                    face: forward,
                };
                let mut reach = Reach::default();
                let mut last = None;
                for _ in 0..60 {
                    let (p, _) = reach.advance(&body, feet, Some(aim), false, 1. / 60.).unwrap();
                    if let Some(old) = last {
                        let arm = reach.arm.unwrap();
                        assert!(arm.upper.dot(old) >= m::cos(SHOULDER_RATE / 60.) - 1e-10);
                    }
                    last = Some(reach.arm.unwrap().upper);
                    let s = p.receiving;
                    assert!(((s.shoulder - s.elbow).norm() - body.arm.upper).abs() < 1e-9);
                    assert!(((s.elbow - s.wrist).norm() - body.arm.lower).abs() < 1e-9);
                }
                let (p, _) = reach.advance(&body, feet, Some(aim), false, 1. / 60.).unwrap();
                let s = p.receiving;
                let outside = (p.throwing.shoulder - s.shoulder).normalized();
                let pole = outside * -0.35 - Vec3::Z * 0.55 - forward;
                let (elbow, pocket) = body.gloved_arm.bend(s.shoulder, target, pole);
                assert!((p.pocket - pocket).norm() < 1e-8);
                let natural = Arm {
                    upper: (elbow - s.shoulder).normalized(),
                    forearm: (pocket - elbow).normalized(),
                    face: forward,
                };
                // Compare with the knee positions before he made
                // space. The legs alone can clear the original reach.
                let mut unadjusted = p;
                for leg in [&mut unadjusted.receiving, &mut unadjusted.throwing] {
                    leg.knee = body.leg.bend(leg.hip, leg.ankle, forward).0;
                }
                let gap = body.leg_clearance(&unadjusted, natural);
                let actual = body.leg_clearance(&p, Arm::desired(&p, forward));
                assert!(actual + 1e-8 >= body.leg_clearance(&p, natural));
                assert!(actual + 1e-8 >= gap.min(0.));
                if gap < 0. && actual > 0. {
                    cleared = true;
                }
            }
            assert!(cleared);
        }
    }

    #[test]
    fn a_change_of_line_unwinds_the_knee_and_elbow_without_skipping_a_step() {
        let dt = 1. / 60.;
        for hand in [Hand::Left, Hand::Right] {
            let body = Skeleton::new(1.95, 1., hand).unwrap();
            let mut feet = Locomotion::new(body, Vec3::ZERO, -Vec3::X).stance();
            feet.pelvis.z = 0.31 * body.height;
            let mut reach = Reach::default();
            let mut moved = false;
            let mut swivelled = false;
            for depth in [0.2, 0.3] {
                for offset in -6..=6 {
                    let aim = Aim {
                        target: Vec3::new(-depth, offset as f64 * 0.04, 0.13) * body.height,
                        face: -Vec3::X,
                    };
                    for tick in 0..42 {
                        let prior = reach.knee_room;
                        let elbow = reach.swivel;
                        let (p, _) = reach
                            .advance(&body, feet, (tick < 24).then_some(aim), false, dt)
                            .unwrap();
                        for (old, new) in prior.into_iter().zip(reach.knee_room) {
                            assert!((new - old).abs() <= HIP_ROLL_RATE * dt + 1e-9);
                            assert!(new.abs() <= 20. * DEG + 1e-9);
                            moved |= new.abs() > 1e-6;
                        }
                        assert!((reach.swivel - elbow).abs() <= SHOULDER_RATE * dt + 1e-9);
                        swivelled |= reach.swivel.abs() > 1e-6;
                        for leg in [p.receiving, p.throwing] {
                            assert!(((leg.hip - leg.knee).norm() - body.leg.upper).abs() < 1e-9);
                            assert!(((leg.ankle - leg.knee).norm() - body.leg.lower).abs() < 1e-9);
                            assert!(leg.sole == feet.left.sole || leg.sole == feet.right.sole);
                        }
                    }
                    assert_eq!(reach.knee_room, [0.; 2]);
                    assert_eq!(reach.swivel, 0.);
                }
            }
            assert!(moved && swivelled);
        }
    }

    #[test]
    fn a_backhand_opens_the_knee_without_moving_the_ankle_or_popping_on_recovery() {
        let dt = 1. / 60.;
        for hand in [Hand::Right, Hand::Left] {
            let h = 1.9;
            let body = Skeleton::new(h, 1., hand).unwrap();
            let forward = -Vec3::X;
            let outside = -body.lateral();
            let mut s = Locomotion::new(body, Vec3::ZERO, forward).stance();
            s.pelvis = Vec3::Z * (0.29 * h);
            let aim = Aim {
                target: (forward * 0.28 + outside * 0.13 + Vec3::Z * 0.14) * h,
                face: forward,
            };
            let mut reach = Reach::default();
            let mut last = None;
            for tick in 0..24 {
                let foot = if body.side < 0. {
                    &mut s.right
                } else {
                    &mut s.left
                };
                foot.planted = false;
                foot.sole = (forward * 0.055 + outside * 0.23 + Vec3::Z * 0.065) * h;
                let low = tick < 12;
                let wanted = if low { OPEN_STEP } else { 0. };
                let heading = forward.rotate(Vec3::Z, body.side * wanted);
                foot.forward = toward(foot.forward, heading, 720. * DEG * dt);
                let ankle = foot.sole + Vec3::Z * (super::super::geometry::ANKLE_HEIGHT * h);
                let prior = reach.knee_turn[0];
                let (pose, _) = reach.advance(&body, s, low.then_some(aim), false, dt).unwrap();
                let angle = reach.knee_turn[0];
                assert!((angle - prior).abs() <= KNEE_TURN_RATE * dt + 1e-9);
                let leg = pose.throwing;
                assert!((leg.ankle - ankle).norm() < 1e-9);
                assert!(((leg.hip - leg.knee).norm() - body.leg.upper).abs() < 1e-9);
                assert!(((leg.ankle - leg.knee).norm() - body.leg.lower).abs() < 1e-9);
                if let Some(knee) = last {
                    assert!((leg.knee - knee).norm() < 0.05 * h);
                }
                last = Some(leg.knee);
                if tick == 11 || tick == 23 {
                    assert!((angle - wanted).abs() < 1e-9);
                }
            }
        }
    }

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
                let (pose, hold) = reach.advance(&body, feet, Some(aim), false, dt).unwrap();
                let normal = hold.face;
                assert!(hold.fingers.dot(normal).abs() < 1e-9);
                assert!((hold.fingers.norm() - 1.).abs() < 1e-9);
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
