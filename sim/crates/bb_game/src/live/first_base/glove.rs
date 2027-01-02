//! The hand carries the pocket centre. The wrist presents a circular opening
//! there, with a front side facing the approaching ball.
use super::super::GLOVE_E_N;
use super::{Contact, Motion, POCKET, Pose, RIM, Skeleton, Trajectory, ease, first_true};
use bb_math::{Vec3, m, units::DEG};

// Drill estimates [E]. The hand can turn the open face a little past
// perpendicular to the forearm on a long reach.
const MAX_BEND: f64 = crate::body::geometry::WRIST_DEG * DEG;
const TURN_RATE: f64 = 540.0 * DEG;
const VELOCITY_DT: f64 = 1e-5;

pub(super) struct Glove {
    reaction: f64,
    ready: Vec3,
    axis: Vec3,
    angle: f64,
}

impl Glove {
    pub(super) fn new(
        body: Skeleton,
        reaction: f64,
        perceived_velocity: Vec3,
        glove_angle: f64,
    ) -> Option<Self> {
        if !(-90.0 * DEG..=90.0 * DEG).contains(&glove_angle)
            || !perceived_velocity.norm_sq().is_finite()
            || perceived_velocity.x <= 0.0
        {
            return None;
        }
        let ready = (-Vec3::X).rotate(Vec3::Y, -25.0 * DEG);
        let incoming = -perceived_velocity.normalized();
        // Positive error turns the opening toward the player's glove side.
        let side = body.lateral().reject(incoming).normalized();
        let aim = incoming * m::cos(glove_angle) + side * m::sin(glove_angle);
        let turn = ready.cross(aim);
        Some(Self {
            reaction,
            ready,
            axis: turn.normalized(),
            angle: m::atan2(turn.norm(), ready.dot(aim)),
        })
    }

    pub(super) fn normal(&self, pose: &Pose, t: f64) -> Vec3 {
        // The maximum slope of ease is 1.5. Even a perfect read cannot
        // turn the wrist instantaneously. The hand itself can still move.
        let duration = (1.5 * self.angle / TURN_RATE).max(0.12);
        let fraction = ease((t - self.reaction) / duration);
        let aim = self.ready.rotate(self.axis, self.angle * fraction);
        let forearm = (pose.receiving.wrist - pose.receiving.elbow).normalized();
        let limit = m::cos(MAX_BEND);
        let alignment = aim.dot(forearm);
        if alignment >= limit {
            return aim;
        }
        // Near opposite directions, projecting the aim alone would flip
        // the palm as the forearm passes through it. Prefer a bend toward
        // the thrower, fading in from zero at the wrist limit [E].
        let excess = (limit - alignment) / (1.0 + limit);
        let mut bend = (aim - Vec3::X * (excess * excess)).reject(forearm);
        if bend.norm_sq() < 1e-12 {
            bend = self.ready.reject(forearm);
            if bend.norm_sq() < 1e-12 {
                bend = Vec3::Y.reject(forearm);
            }
        }
        forearm * limit + bend.normalized() * m::sin(MAX_BEND)
    }

    /// Velocity at the point of impact. A disk's normal determines its
    /// angular velocity up to a spin around that normal, taken as zero [E].
    fn surface_velocity(&self, motion: &Motion, t: f64, p: Vec3) -> Option<Vec3> {
        let (a, b) = (motion.pose(t - VELOCITY_DT)?, motion.pose(t)?);
        let n = self.normal(&b, t);
        let old = self.normal(&a, t - VELOCITY_DT);
        let omega = old.cross(n) / VELOCITY_DT;
        Some((b.pocket - a.pocket) / VELOCITY_DT + omega.cross(p - b.pocket))
    }

    /// Search around the finite disk with an extra radius on each side
    /// for measuring close misses in the plane of the opening. In this
    /// drill the throw advances past the hand in X. The signed distance to
    /// the *tilted* face need not be monotone, particularly when edge-on.
    pub(super) fn crossing(
        &self,
        motion: &Motion,
        flight: &Trajectory,
    ) -> Option<(f64, f64, Contact)> {
        let offset = |t: f64| Some(flight.at(t).0 - motion.pose(t)?.pocket);
        // A clamped sample at takeoff or landing is not a crossing. The
        // drill follows the ball from in front of the mitt through its X.
        if self.reaction < flight.first().t
            || self.reaction >= flight.last().t
            || offset(self.reaction)?.x > -RIM
            || offset(flight.last().t)?.x < 0.
        {
            return None;
        }
        let at_x = |x| {
            first_true(self.reaction, flight.last().t, |t| {
                offset(t).is_some_and(|d| d.x >= x)
            })
        };
        let depth = |t| {
            let pose = motion.pose(t)?;
            Some((flight.at(t).0 - pose.pocket).dot(self.normal(&pose, t)))
        };
        let (start, end) = (at_x(-2.0 * RIM), at_x(2.0 * RIM));
        let mut a = start;
        let mut before = depth(a)?;
        let mut miss = None;
        for i in 1..=16 {
            let b = start + (end - start) * (f64::from(i) / 16.0);
            let after = depth(b)?;
            if before > 0.0 && after <= 0.0 {
                let t = first_true(a, b, |t| depth(t).is_some_and(|d| d <= 0.0));
                let (p, v) = flight.at(t);
                let pose = motion.pose(t)?;
                let radius = (p - pose.pocket).norm();
                let relative = v - self.surface_velocity(motion, t, p)?;
                let contact = classify(p - pose.pocket, relative, self.normal(&pose, t));
                if contact != Contact::Miss {
                    return Some((t, radius, contact));
                }
                miss = Some((t, radius, contact));
            }
            a = b;
            before = after;
        }
        // A ball can pass an edge-on glove without crossing the plane
        // anywhere nearby. Keep a diagnostic sample at the hand's X.
        if miss.is_some() {
            return miss;
        }
        let t = at_x(0.0);
        Some((t, offset(t)?.norm(), Contact::Miss))
    }

    pub(super) fn deflect(&self, motion: &Motion, t: f64, p: Vec3, v: Vec3) -> Option<Vec3> {
        let pose = motion.pose(t)?;
        let n = self.normal(&pose, t);
        let surface = self.surface_velocity(motion, t, p)?;
        Some(surface + rim_velocity(v - surface, n, p - pose.pocket))
    }
}

pub(in crate::live) fn classify(offset: Vec3, velocity: Vec3, normal: Vec3) -> Contact {
    let radius = offset.norm();
    if velocity.dot(normal) >= -1e-8 || radius > RIM {
        Contact::Miss
    } else if radius <= POCKET {
        Contact::Pocket
    } else if velocity.dot(lip_normal(normal, offset)) < -1e-8 {
        Contact::Rim
    } else {
        // A ball can cross the face while moving away from the curved lip.
        Contact::Miss
    }
}

// Same curvature and restitution as live::glove_deflection, with the
// rounded lip oriented relative to the glove face on an oblique strike.
fn lip_normal(face: Vec3, offset: Vec3) -> Vec3 {
    let sin = ((offset.norm() - POCKET) / (RIM - POCKET)).clamp(0.0, 1.0);
    face * m::sqrt(1.0 - sin * sin) + offset.reject(face).normalized() * sin
}

pub(in crate::live) fn rim_velocity(v: Vec3, face: Vec3, offset: Vec3) -> Vec3 {
    let normal = lip_normal(face, offset);
    v - normal * ((1.0 + GLOVE_E_N) * v.dot(normal).min(0.0))
}

#[cfg(test)]
mod tests;
