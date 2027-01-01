//! First contact and the two players' balance response in the receiving drill.
//! All positions come from the simulation clocks, independently of playback.
mod shin;

use super::{Motion, Pose, SHOE_WIDTH, first_true};
use crate::body::geometry;
use bb_math::Vec3;
use std::f64::consts::FRAC_1_SQRT_2 as K;

pub(super) const ALONG: Vec3 = Vec3::new(K, K, 0.);
pub(super) const ACROSS: Vec3 = Vec3::new(K, -K, 0.);
pub(super) const HEIGHT: f64 = crate::body::geometry::SHOE_HEIGHT;
const EPS: f64 = 1e-8;

#[derive(Clone, Copy, Debug)]
pub(super) struct Response {
    pub at: f64,
    duration: f64,
    braking: f64,
    tilt: Vec3,
    pub pause: f64,
}

impl Response {
    // A short impulse checks the stride immediately. Regain the intended
    // cadence under constant acceleration, with no jump in position.
    pub fn clock(self, t: f64) -> f64 {
        if t <= self.at {
            return t;
        }
        if t <= self.at + self.pause {
            return self.at;
        }
        let elapsed = t - self.at - self.pause;
        let d = elapsed.min(self.duration);
        self.at + elapsed - self.braking * d * (1. - 0.5 * d / self.duration)
    }

    pub fn time(self, step: f64) -> f64 {
        if step <= self.at {
            return step;
        }
        first_true(step, step + self.duration + self.pause, |t| {
            self.clock(t) >= step
        })
    }

    pub fn recovered(self) -> f64 {
        self.at + self.duration + self.pause
    }

    pub fn phase(self, t: f64) -> Option<&'static str> {
        if t < self.at || t >= self.recovered() {
            None
        } else if t - self.at < (self.duration + self.pause) / 3. {
            Some("Knocked off balance")
        } else {
            Some("Recovering")
        }
    }

    // Deflection with a finite settling time. Peak early in the
    // recovery interval and finish with zero added angular velocity.
    pub fn lean(self, t: f64) -> Vec3 {
        let rise = (self.duration * 0.22).min(0.070);
        let u = ((t - self.at) / rise).clamp(0., 1.);
        let down = super::ease((self.recovered() - t) / (self.duration + self.pause - rise));
        self.tilt * (u * (2. - u) * down)
    }

    // Rotate the entire upper body and attached mitt around the hips.
    // A planted leg never translates in response to this rotation.
    pub fn apply(self, t: f64, mut p: Pose) -> Pose {
        let lean = self.lean(t);
        let angle = lean.norm();
        if angle == 0. {
            return p;
        }
        let axis = Vec3::Z.cross(lean).normalized();
        let pivot = p.throwing.hip.lerp(p.receiving.hip, 0.5);
        let rotate = |point: Vec3| pivot + (point - pivot).rotate(axis, angle);
        for s in [&mut p.throwing, &mut p.receiving] {
            s.shoulder = rotate(s.shoulder);
            s.elbow = rotate(s.elbow);
            s.wrist = rotate(s.wrist);
        }
        p.neck = rotate(p.neck);
        p.head = rotate(p.head);
        p.pocket = rotate(p.pocket);
        p
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Hit {
    pub at: f64,
    pub point: Vec3,
    pub normal: Vec3, // from receiver toward runner
    pub kind: &'static str,
    pub impulse: f64,
    pub runner: Response,
    pub fielder: Response,
}

#[derive(Clone, Copy)]
struct Surface {
    gap: f64,
    point: Vec3,
    normal: Vec3,
    kind: &'static str,
}

// A short capsule between two joints. Radii are drill estimates [E].
#[derive(Clone, Copy)]
pub(in crate::live) struct Bone(pub Vec3, pub Vec3, pub f64, pub &'static str);

/// Estimated share of body mass involved in a hit [E]. Use the
/// same estimate in the live game and the receiving drill.
pub(in crate::live) fn contact_share(part: &str) -> f64 {
    match part {
        "Cleats" => 0.10,
        "Lower leg" | "Forearm" => 0.18,
        "Thigh" | "Upper arm" => 0.28,
        _ => 0.52,
    }
}

pub(in crate::live) fn bones(p: &Pose, h: f64) -> [Bone; 13] {
    let (a, b) = (p.throwing, p.receiving);
    let hips = a.hip.lerp(b.hip, 0.5);
    let shoulders = a.shoulder.lerp(b.shoulder, 0.5);
    [
        Bone(p.head, p.neck, 0.057 * h, "Head"),
        Bone(a.shoulder, b.shoulder, 0.054 * h, "Shoulder"),
        Bone(hips, shoulders, 0.085 * h, "Torso"),
        Bone(a.hip, b.hip, 0.064 * h, "Hip"),
        Bone(a.hip, a.knee, geometry::THIGH_RADIUS * h, "Thigh"),
        Bone(b.hip, b.knee, geometry::THIGH_RADIUS * h, "Thigh"),
        Bone(a.knee, a.ankle, geometry::SHIN_RADIUS * h, "Lower leg"),
        Bone(b.knee, b.ankle, geometry::SHIN_RADIUS * h, "Lower leg"),
        Bone(
            a.shoulder,
            a.elbow,
            geometry::UPPER_ARM_RADIUS * h,
            "Upper arm",
        ),
        Bone(
            b.shoulder,
            b.elbow,
            geometry::UPPER_ARM_RADIUS * h,
            "Upper arm",
        ),
        Bone(a.elbow, a.wrist, geometry::FOREARM_RADIUS * h, "Forearm"),
        Bone(b.elbow, b.wrist, geometry::FOREARM_RADIUS * h, "Forearm"),
        Bone(p.neck, shoulders, 0.045 * h, "Neck"),
    ]
}

fn between(a: Bone, b: Bone) -> Surface {
    let (p, q) = geometry::closest_on_limbs(a.0, a.1, b.0, b.1);
    let normal = (q - p).normalized();
    Surface {
        gap: (q - p).norm() - (a.2 + b.2),
        point: p + normal * a.2,
        normal,
        kind: a.3,
    }
}

// Both shoe boxes align with the diamond. Keep the height of the actual
// contact patch as well as the separating axis.
fn shoes(a: Vec3, b: Vec3, extents: [f64; 2], length: f64) -> Surface {
    let mut gap = f64::NEG_INFINITY;
    let mut normal = Vec3::ZERO;
    let mut point = b + Vec3::Z * (HEIGHT * 0.5);
    for (axis, l, r) in [
        (ALONG, extents[0], length),
        (ACROSS, extents[1], SHOE_WIDTH),
        (Vec3::Z, HEIGHT, HEIGHT),
    ] {
        let d = (b - a).dot(axis);
        let sep = d.abs() - (l + r) * 0.5;
        if sep > gap {
            gap = sep;
            normal = axis * d.signum();
        }
        let lo = (-r * 0.5).max(-d - l * 0.5);
        let hi = (r * 0.5).min(-d + l * 0.5);
        point += axis * (0.5 * (lo + hi));
    }
    Surface {
        gap,
        normal,
        point,
        kind: "Cleats",
    }
}

pub(super) fn footprint(m: &Motion) -> [f64; 2] {
    let length = m.body.sole_length();
    if m.body.lateral().y < 0. {
        [length, SHOE_WIDTH]
    } else {
        [SHOE_WIDTH, length]
    }
}

fn nearest(m: &Motion, r: &super::runner::Approach, t: f64) -> Option<Surface> {
    let a = m.pose(t)?;
    let b = r.pose(t)?;
    let ext = footprint(m);
    let l = r.body.sole_length();
    let mut best = shoes(a.throwing.sole, b.receiving.sole, ext, l);
    for x in [a.throwing.sole, a.receiving.sole] {
        for y in [b.throwing.sole, b.receiving.sole] {
            let contact = shoes(x, y, ext, l);
            if contact.gap < best.gap {
                best = contact;
            }
        }
    }
    let runner = bones(&b, r.body.height());
    let fielder = bones(&a, m.body.height());
    for (limbs, shoes, dims, runner_shoe) in [
        (
            &fielder,
            [b.throwing.sole, b.receiving.sole],
            [l, SHOE_WIDTH],
            true,
        ),
        (&runner, [a.throwing.sole, a.receiving.sole], ext, false),
    ] {
        for &leg in limbs.iter().filter(|bone| bone.3 == "Lower leg") {
            for sole in shoes {
                let contact = shin::nearest_shin(leg, sole, dims, runner_shoe);
                if contact.gap < best.gap {
                    best = contact;
                }
            }
        }
    }
    for f in fielder {
        for &s in &runner {
            let near = between(f, s);
            if near.gap < best.gap {
                best = near;
            }
        }
    }
    Some(best)
}

pub(super) fn separation(m: &Motion, r: &super::runner::Approach, t: f64) -> Option<f64> {
    Some(nearest(m, r, t)?.gap)
}
impl Hit {
    // Sweep independently of the replay rate. Bodies only share the
    // approach corridor in the last few metres. Slow down the search as
    // separation shrinks, then refine any bracketed crossing.
    pub fn find(m: &Motion, r: &super::runner::Approach, masses: [f64; 2]) -> Option<Option<Self>> {
        let end = r.scheduled;
        let mut t = (end - 5. / r.speed).max(0.);
        let mut previous = t;
        loop {
            let mut surface = nearest(m, r, t)?;
            if surface.gap <= EPS {
                if surface.gap < 0. {
                    t = first_true(previous, t, |x| {
                        nearest(m, r, x).is_some_and(|s| s.gap <= 0.)
                    });
                    surface = nearest(m, r, t)?;
                }
                let before = nearest(m, r, t - 0.0001)?;
                let closing = ((before.gap - surface.gap) / 0.0001).max(0.);
                let support = m.support(t);
                let braced = support.rear_planted && support.lead_planted;
                return Some(Some(Self::resolve(t, surface, closing, masses, braced)));
            }
            if t >= end {
                return Some(None);
            }
            previous = t;
            t = (t + (surface.gap / 60.).clamp(0.00001, 0.015)).min(end);
        }
    }

    fn resolve(at: f64, s: Surface, closing: f64, masses: [f64; 2], braced: bool) -> Self {
        // Reduced mass and a near-inelastic normal impact. A shoe or
        // forearm involves less of the player than a shoulder check [E].
        let share = contact_share(s.kind);
        let [mr, mf] = masses;
        let impulse = 1.05 * share * closing / (mr.recip() + mf.recip());
        let response = |mass: f64, sign: f64, planted: bool| {
            let dv = impulse / mass;
            let support = if planted { 0.7 } else { 1. };
            let severity = (support * dv / 2.1).min(1.);
            let horizontal = s.normal.reject(Vec3::Z);
            let direction = (horizontal + ACROSS * 0.3 - ALONG * 0.4).normalized() * sign;
            let tilt = if sign > 0. {
                direction * (0.32 * severity) - ALONG * (0.24 * (dv / 0.45).min(1.))
            } else {
                direction * (0.34 * severity)
            };
            let duration = 0.19 + 0.34 * severity;
            Response {
                at,
                duration,
                pause: 0.,
                braking: 0.88 * severity,
                tilt,
            }
        };
        Self {
            at,
            point: s.point,
            normal: s.normal,
            kind: s.kind,
            impulse,
            runner: response(mr, 1., false),
            fielder: response(mf, -1., braced),
        }
    }
}

#[cfg(test)]
mod tests;
