//! Physical player geometry, in metres unless specified. Record a snapshot
//! with the play. Bump VERSION for changes to shape or interpretation.
use bb_math::{Vec3, m};
use std::f64::consts::FRAC_1_SQRT_2 as K;

pub const VERSION: u16 = 2;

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
pub const WRIST_DEG: f64 = 105.;
pub const WRIST_TO_POCKET: f64 = 0.105;
/// The catch opening is still one circle for every glove [E].
pub const POCKET: f64 = 0.06;
pub const RIM: f64 = 0.12;

/// The five glove patterns. A fielder wears the one for his position.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GloveKind {
    Pitcher,
    Catcher,
    FirstBase,
    Infield,
    Outfield,
}

/// Outside dimensions of an open glove in metres [E]. The makers measure
/// a fielder's glove along the laid-flat palm leather from the index
/// fingertip to the heel, and a catcher's mitt around its edge. Official
/// Baseball Rules 3.04 to 3.06 limit a catcher's mitt to 38 in around and
/// 15.5 in top to bottom, and every other glove to 13 in long. Adult
/// sizes: infield 11 to 12.25 in, pitcher 11.5 to 12.5 in, outfield 12.5 to
/// 12.75 in, first base 12 to 13 in, catcher 32.5 to 34 in around.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GloveSize {
    /// The maker's size in inches. A circumference for the catcher.
    pub pattern_in: f64,
    /// Heel to fingertips in a straight line on the sewn glove.
    pub length: f64,
    /// Thumb edge to little-finger edge.
    pub width: f64,
    /// Thickness of a finger stall and of the rolled edge.
    pub finger: f64,
    /// How far the fingertips stand in front of the pocket centre.
    pub cup: f64,
    /// Back of the hand and the wrist strap behind the pocket centre.
    pub back: f64,
}

/// Part of the length below the pocket centre, toward the heel [E].
pub const GLOVE_HEEL: f64 = 0.40;
/// A sewn glove is shorter than its flat pattern [E].
const SEWN: f64 = 0.87 * 0.0254;
/// Leather wraps a ball of this radius when the glove closes.
const HELD_BALL: f64 = 0.037;
/// Spheres in one glove's leather envelope.
pub const LEATHER: usize = 8;

impl GloveKind {
    pub const ALL: [Self; 5] = [
        Self::Pitcher,
        Self::Catcher,
        Self::FirstBase,
        Self::Infield,
        Self::Outfield,
    ];

    /// Scorer's fielding position, 1 to 9.
    pub fn at(position: u8) -> Self {
        match position {
            1 => Self::Pitcher,
            2 => Self::Catcher,
            3 => Self::FirstBase,
            7..=9 => Self::Outfield,
            _ => Self::Infield,
        }
    }

    /// The name of the same pattern in the viewer.
    pub fn name(self) -> &'static str {
        match self {
            Self::Pitcher => "pitcher",
            Self::Catcher => "catcher",
            Self::FirstBase => "first",
            Self::Infield => "infield",
            Self::Outfield => "outfield",
        }
    }

    pub fn size(self) -> GloveSize {
        let fielder = |pattern_in: f64, width, finger, cup, back| GloveSize {
            pattern_in,
            length: pattern_in * SEWN,
            width,
            finger,
            cup,
            back,
        };
        match self {
            Self::Pitcher => fielder(12.0, 0.220, 0.036, 0.055, 0.088),
            // A round mitt. Take its height from the circle with the
            // same edge length, then allow for the cupped shape.
            Self::Catcher => GloveSize {
                pattern_in: 33.5,
                length: 33.5 / std::f64::consts::PI * 0.94 * 0.0254,
                width: 0.240,
                finger: 0.060,
                cup: 0.050,
                back: 0.095,
            },
            Self::FirstBase => fielder(12.75, 0.235, 0.044, 0.070, 0.090),
            Self::Infield => fielder(11.5, 0.215, 0.034, 0.055, 0.086),
            Self::Outfield => fielder(12.75, 0.220, 0.036, 0.068, 0.088),
        }
    }

    /// The outside of the leather as spheres in the glove's own axes:
    /// toward the ball, toward the thumb and toward the fingertips, from
    /// the pocket centre, then the radius. Open: three fingertips, the
    /// thumb, the little-finger edge, both heel corners and the back of
    /// the hand. Closed: two folded fingertips, the wrap around the held
    /// ball and the two edges that meet in front of it.
    pub fn leather(self, closed: bool) -> [[f64; 4]; LEATHER] {
        let GloveSize {
            length,
            width: w,
            finger,
            cup,
            back,
            ..
        } = self.size();
        let (top, heel) = ((1. - GLOVE_HEEL) * length, GLOVE_HEEL * length);
        let r = 0.5 * finger;
        let pad = 0.75 * finger;
        let hand = 0.5 * back;
        let tips = if closed {
            let front = cup + 0.25 * top - r;
            [
                [front, 0.10 * w, 0.80 * top - r, r],
                [front - 0.02 * w, -0.14 * w, 0.76 * top - r, r],
                [0., 0., 0., HELD_BALL + r],
                [HELD_BALL + r, 0.16 * w, 0.35 * top, r],
                [HELD_BALL + r, -0.16 * w, 0.35 * top, r],
            ]
        } else {
            [
                [cup - r, 0.24 * w, top - r, r],
                [cup - r, -0.06 * w, top - r, r],
                [0.85 * cup - r, -0.34 * w, 0.90 * top - r, r],
                [0.70 * cup - r, 0.5 * w - r, 0.40 * top, r],
                [0.50 * cup - r, r - 0.5 * w, 0.40 * top, r],
            ]
        };
        let [a, b, c, d, e] = tips;
        [
            a,
            b,
            c,
            d,
            e,
            [pad - back, 0.26 * w, pad - heel, pad],
            [pad - back, -0.26 * w, pad - heel, pad],
            [hand - back, 0., 0.15 * top, hand],
        ]
    }
}

/// Where the hand holds the glove. All three axes are unit vectors.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GloveFrame {
    pub pocket: Vec3,
    /// Out of the open front, toward the ball.
    pub face: Vec3,
    pub fingers: Vec3,
    pub thumb: Vec3,
}

impl GloveFrame {
    /// `side` is +1 for a glove on the right hand and -1 on the left.
    /// `fingers` need not be exactly perpendicular to the face.
    pub fn new(pocket: Vec3, face: Vec3, fingers: Vec3, side: f64) -> Option<Self> {
        let face = face.normalized();
        let fingers = fingers.reject(face);
        if !(face.norm_sq().is_finite() && fingers.norm_sq() > 1e-12) {
            return None;
        }
        let fingers = fingers.normalized();
        Some(Self {
            pocket,
            face,
            fingers,
            thumb: fingers.cross(face) * side,
        })
    }

    pub fn leather(&self, kind: GloveKind, closed: bool) -> [(Vec3, f64); LEATHER] {
        kind.leather(closed).map(|[front, thumb, fingers, radius]| {
            (
                self.pocket + self.face * front + self.thumb * thumb + self.fingers * fingers,
                radius,
            )
        })
    }

    /// Height of the lowest leather above the dirt. Negative inside it.
    pub fn clearance(&self, kind: GloveKind, closed: bool) -> f64 {
        self.leather(kind, closed)
            .into_iter()
            .map(|(centre, radius)| centre.z - radius)
            .fold(f64::INFINITY, f64::min)
    }
}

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

#[cfg(test)]
mod tests {
    use super::*;

    const INCH: f64 = 0.0254;

    fn extent(balls: &[[f64; 4]], axis: usize, sign: f64) -> f64 {
        balls
            .iter()
            .map(|b| sign * b[axis] + b[3])
            .fold(f64::NEG_INFINITY, f64::max)
    }

    #[test]
    fn every_glove_is_legal_and_its_leather_has_its_stated_size() {
        for kind in GloveKind::ALL {
            let size = kind.size();
            if kind == GloveKind::Catcher {
                assert!(size.pattern_in <= 38. && size.length <= 15.5 * INCH);
            } else {
                assert!(size.pattern_in <= 13.);
                // The sewn glove is shorter than its flat pattern.
                assert!(size.length < size.pattern_in * INCH);
                assert!(size.length > 0.8 * size.pattern_in * INCH);
            }
            let open = kind.leather(false);
            let close = |a: f64, b: f64| assert!((a - b).abs() < 1e-12, "{kind:?}: {a} vs {b}");
            close(extent(&open, 2, 1.), (1. - GLOVE_HEEL) * size.length);
            close(extent(&open, 2, -1.), GLOVE_HEEL * size.length);
            close(extent(&open, 1, 1.), 0.5 * size.width);
            close(extent(&open, 1, -1.), 0.5 * size.width);
            close(extent(&open, 0, 1.), size.cup);
            close(extent(&open, 0, -1.), size.back);
            // Shut on a ball it is no longer, it is narrower, and its
            // edges come round in front of the ball at the pocket centre.
            let closed = kind.leather(true);
            assert!(extent(&closed, 2, 1.) < extent(&open, 2, 1.));
            close(extent(&closed, 2, -1.), extent(&open, 2, -1.));
            assert!(extent(&closed, 1, 1.) < extent(&open, 1, 1.));
            assert!(extent(&closed, 1, -1.) < extent(&open, 1, -1.));
            assert!(extent(&closed, 0, 1.) > HELD_BALL + size.finger);
            assert!(closed.iter().any(|b| b[..3] == [0.; 3] && b[3] > HELD_BALL));
            for ball in open.iter().chain(&closed) {
                assert!(ball[3] > 0.);
            }
        }
        // Each position's pattern differs in the way the players use it.
        let length = |k: GloveKind| k.size().length;
        let infield = length(GloveKind::Infield);
        for kind in GloveKind::ALL {
            assert!(kind == GloveKind::Catcher || length(kind) >= infield);
        }
        assert!(length(GloveKind::Outfield) > length(GloveKind::Pitcher));
        assert!(length(GloveKind::FirstBase) > length(GloveKind::Pitcher));
        let padded = GloveKind::Catcher.size().finger;
        for kind in GloveKind::ALL {
            assert!(kind == GloveKind::Catcher || kind.size().finger < padded);
        }
        assert!(GloveKind::FirstBase.size().width > GloveKind::Outfield.size().width);
    }

    #[test]
    fn each_position_wears_its_own_pattern() {
        let kinds: Vec<_> = (1..=9).map(GloveKind::at).collect();
        assert_eq!(kinds[0], GloveKind::Pitcher);
        assert_eq!(kinds[1], GloveKind::Catcher);
        assert_eq!(kinds[2], GloveKind::FirstBase);
        assert!(kinds[3..6].iter().all(|&k| k == GloveKind::Infield));
        assert!(kinds[6..].iter().all(|&k| k == GloveKind::Outfield));
        let mut names: Vec<_> = GloveKind::ALL.iter().map(|k| k.name()).collect();
        names.dedup();
        assert_eq!(names.len(), GloveKind::ALL.len());
    }

    #[test]
    fn the_thumb_is_on_the_inside_and_the_lowest_leather_sets_the_clearance() {
        // He faces the thrower. His right is then along +Y.
        let face = -Vec3::X;
        let right = face.cross(Vec3::Z);
        assert_eq!(right, Vec3::Y);
        let pocket = Vec3::Z * 0.6;
        for kind in GloveKind::ALL {
            let size = kind.size();
            // A glove on the left hand, fingers up: the thumb is toward
            // the middle of his body. On the right hand it is mirrored.
            let left = GloveFrame::new(pocket, face, Vec3::Z, -1.).unwrap();
            let other = GloveFrame::new(pocket, face, Vec3::Z, 1.).unwrap();
            assert!((left.thumb - right).norm() < 1e-12);
            assert!((other.thumb + right).norm() < 1e-12);
            // Fingers up, the heel is lowest. Fingers down, the tips are.
            let heel = GLOVE_HEEL * size.length;
            assert!((left.clearance(kind, false) - (pocket.z - heel)).abs() < 1e-12);
            let down = GloveFrame::new(pocket, face, -Vec3::Z, -1.).unwrap();
            let top = size.length - heel;
            assert!((down.clearance(kind, false) - (pocket.z - top)).abs() < 1e-12);
            // The same pocket height buries a long glove and clears it
            // when the hand lays it back.
            let low = Vec3::Z * (top - 0.02);
            let buried = GloveFrame::new(low, face, -Vec3::Z, -1.).unwrap();
            assert!(buried.clearance(kind, false) < 0.);
            let ramp = (Vec3::Z + face).normalized();
            let laid = GloveFrame::new(low, ramp, face - Vec3::Z, -1.).unwrap();
            assert!(laid.clearance(kind, false) > 0.);
            // Fingers that lean out of the face plane are squared to it.
            let skew = GloveFrame::new(pocket, face, Vec3::Z + face * 0.3, -1.).unwrap();
            assert!((skew.fingers - Vec3::Z).norm() < 1e-12);
            assert!(GloveFrame::new(pocket, face, face, -1.).is_none());
        }
    }
}
