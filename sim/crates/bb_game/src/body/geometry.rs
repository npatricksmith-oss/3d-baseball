//! Physical player geometry, in metres unless specified. Record a snapshot
//! with the play. Bump VERSION for changes to shape or interpretation.
use bb_math::{Vec3, m};
use std::f64::consts::FRAC_1_SQRT_2 as K;

pub const VERSION: u16 = 1;

// de Leva reference dimensions (mm). Only the two arm bones scale with
// arm length independently of height.
pub const STATURE_MM: f64 = 1741.0;
pub const UPPER_ARM_MM: f64 = 281.7;
pub const FOREARM_MM: f64 = 268.9;
pub const THIGH_MM: f64 = 422.2;
pub const SHIN_MM: f64 = 434.0;
pub const SPINE_MM: f64 = 603.3;
pub const SOLE_MM: f64 = 258.1;

// Fractions of individual standing height [E]. The ankle is directly
// above the sole centre. Shoulder drop and head offset follow the spine.
pub const ANKLE_HEIGHT: f64 = 0.047;
pub const HIP_HALF: f64 = 0.054;
pub const SHOULDER_HALF: f64 = 0.105;
pub const SHOULDER_DROP: f64 = 0.04;
pub const HEAD_OFFSET: f64 = 0.075;

pub const ELBOW_DEG: [f64; 2] = [4., 145.];
pub const KNEE_DEG: [f64; 2] = [5., 135.];
pub const LEAN_DEG: f64 = 30.;
/// Maximum inclination of the whole trunk, including hip flexion on a scoop [E].
pub const PITCH_DEG: f64 = 55.;
/// The same for a man who bends to a ball on the grass: hips and spine
/// together bring his trunk close to level, as in a toe touch [E].
pub const DEEP_PITCH_DEG: f64 = 85.;
pub const WRIST_DEG: f64 = 105.;
pub const WRIST_TO_POCKET: f64 = 0.105;
pub const POCKET: f64 = 0.06;
pub const RIM: f64 = 0.12;

// Capsule radii as fractions of height [E], shared by the pose
// planner and the contact sweep.
pub(crate) const THIGH_RADIUS: f64 = 0.046;
pub(crate) const SHIN_RADIUS: f64 = 0.033;
pub(crate) const UPPER_ARM_RADIUS: f64 = 0.028;
pub(crate) const FOREARM_RADIUS: f64 = 0.023;

/// Closest points on the nonzero axes of two limb capsules.
pub(crate) fn closest_on_limbs(a0: Vec3, a1: Vec3, b0: Vec3, b1: Vec3) -> (Vec3, Vec3) {
    let (u, v, w) = (a1 - a0, b1 - b0, a0 - b0);
    let (uu, vv, uv, uw, vw) = (u.norm_sq(), v.norm_sq(), u.dot(v), u.dot(w), v.dot(w));
    let det = uu * vv - uv * uv;
    let s = if det > 1e-14 {
        ((uv * vw - vv * uw) / det).clamp(0., 1.)
    } else {
        0.
    };
    let t = ((uv * s + vw) / vv).clamp(0., 1.);
    let s = ((uv * t - uw) / uu).clamp(0., 1.);
    (a0 + u * s, b0 + v * t)
}

pub const SHOE_WIDTH: f64 = 0.105;
pub const SHOE_HEIGHT: f64 = 0.094;
/// Flat cleat prism [E], counterclockwise from the right edge of the heel.
/// Pairs are fractions of length toward the toe and width to the left.
pub const CLEAT: [[f64; 2]; 8] = [
    [-0.50, -0.25],
    [-0.41, -0.42],
    [0.30, -0.50],
    [0.50, -0.28],
    [0.50, 0.28],
    [0.30, 0.50],
    [-0.41, 0.42],
    [-0.50, 0.25],
];

/// Square, vertical sides and sharp edges, centred on first. One axis
/// points from home toward first. No decorative lip outside the footprint.
pub const HALF_BAG: f64 = 0.4572 / 2.;
pub const BAG_TOP: f64 = 0.0762;
pub const BAG_AXIS: Vec3 = Vec3::new(K, K, 0.);

fn bag_frame(p: Vec3) -> Vec3 {
    Vec3::new(p.dot(BAG_AXIS), p.dot(Vec3::Z.cross(BAG_AXIS)), 0.)
}

struct Footprint([Vec3; CLEAT.len()]);

impl Footprint {
    fn new(sole: Vec3, forward: Vec3, length: f64) -> Self {
        let centre = bag_frame(sole);
        let toe = bag_frame(forward).normalized();
        let left = Vec3::Z.cross(toe);
        Self(CLEAT.map(|[x, y]| centre + toe * (x * length) + left * (y * SHOE_WIDTH)))
    }

    fn edges(&self) -> impl Iterator<Item = (Vec3, Vec3)> + '_ {
        self.0
            .iter()
            .enumerate()
            .map(|(i, a)| (*a, self.0[(i + 1) % CLEAT.len()]))
    }

    // Separating axes of the bag and cleat. Count an exact edge touch
    // even after rotating into bag coordinates.
    fn overlaps(&self) -> bool {
        let half = HALF_BAG + 1e-12;
        for axis in [Vec3::X, -Vec3::X, Vec3::Y, -Vec3::Y] {
            if self.0.iter().all(|p| p.dot(axis) > half) {
                return false;
            }
        }
        self.edges().all(|(a, b)| {
            let inward = Vec3::Z.cross(b - a);
            a.dot(inward) <= half * (inward.x.abs() + inward.y.abs())
        })
    }

    // Once separated, the closest pair includes a vertex of at least
    // one polygon. Test both directions, including the clipped toe/heel.
    fn distance(&self) -> f64 {
        if self.overlaps() {
            return 0.;
        }
        let mut d2 = f64::INFINITY;
        for (a, b) in self.edges() {
            let dx = (a.x.abs() - HALF_BAG).max(0.);
            let dy = (a.y.abs() - HALF_BAG).max(0.);
            d2 = d2.min(dx * dx + dy * dy);
            let edge = b - a;
            for x in [-HALF_BAG, HALF_BAG] {
                for y in [-HALF_BAG, HALF_BAG] {
                    let to_corner = Vec3::new(x, y, 0.) - a;
                    let along = (to_corner.dot(edge) / edge.norm_sq()).clamp(0., 1.);
                    d2 = d2.min((to_corner - edge * along).norm_sq());
                }
            }
        }
        m::sqrt(d2)
    }
}

/// Highest support under a horizontal sole in world axes relative to first.
/// The nonzero XY direction points toward the toe. Ignores current height.
pub fn support_height(sole: Vec3, forward: Vec3, sole_length: f64) -> f64 {
    if sole.x.abs().max(sole.y.abs()) > 2. * HALF_BAG + (sole_length + SHOE_WIDTH) * 0.5 {
        return 0.;
    }
    if Footprint::new(sole, forward, sole_length).overlaps() {
        BAG_TOP
    } else {
        0.
    }
}

/// Euclidean distance from the oriented cleat to the bag, zero on contact.
pub fn bag_gap(sole: Vec3, forward: Vec3, sole_length: f64) -> f64 {
    let horizontal = Footprint::new(sole, forward, sole_length).distance();
    let vertical = (sole.z - BAG_TOP).max(-sole.z - SHOE_HEIGHT).max(0.);
    m::hypot(horizontal, vertical)
}
