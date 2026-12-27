//! Field surfaces, wall contacts, bounces, and rolling (physics-spec §9, §11).
//! The field has a raised mound with infield dirt and grass, bounded by outfield and foul walls.

pub mod terrain;

use bb_math::units::{FT, G};
use bb_math::{Vec3, m};

use crate::BallState;
use crate::collision::{Body, Material, resolve, sphere_inv_inertia};
use crate::flight::{Crossing, DT_BATTED, FlightEnv, Trajectory, fly};

/// Surface parameters (physics-spec §9.1, all [E]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Surface {
    pub e_ref: f64,
    /// e_n = e_ref / (1 + k_s·|c_n|).
    pub k_s: f64,
    pub mu: f64,
    /// Rolling resistance (deceleration μ_r·g).
    pub mu_r: f64,
    /// σ of the bounce-normal tilt, rad.
    pub roughness: f64,
    /// Ploughing loss (physics-spec §9.2): the speed along the ground that a bounce takes from the
    /// ball after the rigid-body impulse, per m/s of its downward speed, for the turf or soil it
    /// digs into and must climb out of. Its spin loses the same share.
    pub plough: f64,
    /// The downward speeds, m/s, from which the ploughing loss starts and is full (§9.2).
    pub digs_at: [f64; 2],
    /// Rolling drag that grows with speed, 1/s (physics-spec §9.2): a rolling ball slows at
    /// μ_r·g + drag·v, for the turf it pushes through.
    pub drag: f64,
}

// Rolling resistance [E]. Dirt 0.22: set at M4 so a 25 m/s grounder rolls about 110 m with no
// air (physics-spec §9.1, metrics ledger §5). Grass 0.10 (2026-12-13; was 0.28, set the same
// way before the air's drag on a rolling ball existed): no measurement exists for a baseball on
// grass at game speed; slow-roll turf data give 0.05–0.15 (soccer ball on natural pitches,
// 0.45–1.5 m/s², Baker 1990, ASTM STP 1073; golf ball on a 10-ft Stimpmeter green: 1.83 m/s over 3.05 m, about 0.06), and
// the slowest MLB grounder timed from video (q19) fits about 0.06–0.10 (first-to-third note §16).
// With the air's drag a 25 m/s roll on open grass goes about 87 m (107 m until 2026-12-27).
// Ploughing [E], fitted to the major-league fields of Brosnan & McNitt's survey (Penn State
// 2005 report, Tables 1 and 9): a ball at 40.2 m/s striking at 25° leaves at 0.539 of its
// speed on their skinned infields (four fields) and at 0.430 on their turf (two fields)
// (physics-spec §9.2; until 2026-12-25 the means of every field surveyed, 0.562 and 0.479).
pub const DIRT: Surface = Surface {
    e_ref: 0.50,
    k_s: 0.03,
    mu: 0.55,
    mu_r: 0.22,
    roughness: 0.026,
    plough: PLOUGH_DIRT,
    digs_at: SOFT_DIGS_AT,
    drag: 0.0,
};
pub const GRASS: Surface = Surface {
    e_ref: 0.45,
    k_s: 0.03,
    mu: 0.45,
    mu_r: 0.10,
    roughness: 0.010,
    plough: PLOUGH_GRASS,
    digs_at: SOFT_DIGS_AT,
    drag: DRAG_GRASS,
};
pub const PLOUGH_DIRT: f64 = 0.29;
pub const PLOUGH_GRASS: f64 = 0.57;
/// The packed clay of the circle about home plate, where most ground balls strike first [E,
/// fitted]: the speed at which nine balls chopped down before the plate left it, on MLB video
/// (docs/calibration/2026-12-27-quick-ground-ball.md).
pub const PLOUGH_CLAY: f64 = 0.22;
/// Raked soil and turf give way to the ball only when it comes down hard, m/s of downward speed
/// [E, fitted] (physics-spec §9.2): below the first it leaves no mark and loses nothing, from the
/// second on the loss is the survey's in full (its balls came down at 13 to 23 m/s), and between
/// them it grows in a straight line. Fitted to the times of 24 ground balls to infielders and 20
/// to outfielders on MLB video, together with [`ROLL_CD`] (same note).
pub const SOFT_DIGS_AT: [f64; 2] = [4.0, 5.0];
/// The packed clay about home gives way later [E, fitted to the same 24].
pub const CLAY_DIGS_AT: [f64; 2] = [10.0, 20.0];
/// Grass rolling drag, 1/s [E] (physics-spec §9.2). 0 (off): a fit to MLB outfielders' video
/// pickup times failed, because hard grounders are fielded too soon after they reach the grass
/// for a drag to delay them without stopping slow ones (docs/calibration/
/// 2026-12-03-first-to-third-by-spray.md §7). Kept as a named parameter for a future source.
pub const DRAG_GRASS: f64 = 0.0;

/// Infield layout (OBR 2.01, Appendix 1 Diagram 1 and Diagram 3), m. Distance between bases.
pub const BASE_LINE_M: f64 = 90.0 * FT;
/// Center of the pitcher's plate from the rear point of home: its front edge at 60 ft 6 in,
/// the plate 6 in deep (OBR 2.02-2.03).
pub const PLATE_CENTER_M: f64 = 60.75 * FT;
/// The 26-ft circle about home plate, centered on the plate (17 in deep).
pub const HOME_CIRCLE_CENTER_M: f64 = 8.5 / 12.0 * FT;
pub const HOME_CIRCLE_R_M: f64 = 13.0 * FT;
/// The 18-ft mound circle, centered 59 ft from the rear point of home (Diagram 3).
pub const MOUND_CENTER_M: f64 = 59.0 * FT;
pub const MOUND_R_M: f64 = 9.0 * FT;
/// The infield grass is cut back in a 13-ft arc about each base (Diagram 1).
pub const BASE_CUT_R_M: f64 = 13.0 * FT;
/// Base paths: 6 ft wide, centered on the base lines (Diagram 1).
pub const PATH_HALF_M: f64 = 3.0 * FT;
/// The inner grass line: 3 ft inside the base lines (Diagram 1), and 18-24 in inside the line
/// from home to first (OBR 2.01(b); 2 ft taken).
pub const GRASS_IN_M: f64 = 3.0 * FT;
pub const GRASS_IN_1B_M: f64 = 2.0 * FT;

/// A simple park: fence distances down the lines and to center, wall height, infield dirt,
/// and the walls of foul territory (physics-spec §9.5).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Field {
    pub wet: bool,
    /// Only for re-simulating league games saved before club parks.
    pub legacy_hops: bool,
    pub fence_lf: f64,
    pub fence_cf: f64,
    pub fence_rf: f64,
    /// Left pole, centre and right pole, in metres.
    pub fence_heights: [f64; 3],
    /// The outer grass line of the infield dirt: a radius about the center of the pitcher's
    /// plate, m (OBR 2.01(a): 95 ft). The rest of the layout is [`Field::surface_at`].
    pub dirt_radius: f64,
    /// Wall padding restitution [E] (physics-spec §9.4).
    pub wall_e: f64,
    /// Wall padding friction μ [E] (physics-spec §9.4).
    pub wall_mu: f64,
    /// Home (rear apex) to the backstop, m (physics-spec §9.5, B).
    pub backstop_m: f64,
    /// The foul-territory walls stand this far off the foul lines, m (§9.5, C).
    pub foul_clear_m: f64,
    /// Distance along the line where the side wall starts closing in on the pole, m (s_T).
    pub foul_taper_m: f64,
    /// Height of the foul-territory walls (the front of the stands), m [E].
    pub foul_wall_height: f64,
    /// Height of the backstop screen, which covers the walls behind home (s < 0), m [E].
    pub backstop_height: f64,
    /// Each dugout opens in the side wall from this distance along the line... (m) [E]
    pub dugout_from_m: f64,
    /// ...to this one (m) [E].
    pub dugout_to_m: f64,
    /// Height of a dugout's roof above the field, m [E]: a ball under it goes into the dugout,
    /// one over it into the seats on the roof (both out of play).
    pub dugout_roof_m: f64,
    /// Restitution of the backstop and foul-territory walls [E] (§9.5).
    pub foul_wall_e: f64,
}

impl Default for Field {
    /// A symmetric reference park: 330 / 400 / 330 ft, 8-ft wall; backstop 60 ft, foul walls
    /// 50 ft off the lines closing in from 100 ft to the poles (physics-spec §9.5).
    fn default() -> Self {
        Self {
            wet: false,
            legacy_hops: false,
            fence_lf: 330.0 * FT,
            fence_cf: 400.0 * FT,
            fence_rf: 330.0 * FT,
            fence_heights: [8.0 * FT; 3],
            dirt_radius: 95.0 * FT,
            wall_e: 0.35,
            wall_mu: 0.5,
            backstop_m: 60.0 * FT,
            foul_clear_m: 50.0 * FT,
            foul_taper_m: 100.0 * FT,
            foul_wall_height: 4.0 * FT,
            backstop_height: 9.0,
            dugout_from_m: 20.0 * FT,
            dugout_to_m: 80.0 * FT,
            dugout_roof_m: 4.0 * FT,
            foul_wall_e: 0.35,
        }
    }
}

/// A piece of the playing-field boundary (physics-spec §9.5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WallKind {
    Fence,
    Backstop,
    /// The side wall parallel to a foul line (dugouts open in it).
    Side,
    /// The stands closing in from the side wall to the foul pole.
    Taper,
}

/// The nearest boundary piece to a point: which, its signed distance (positive inside the
/// field; the fence's is from its curve, the walls' from their planes), the inward horizontal
/// unit normal, and the point's distance along its foul line (s, from the rear apex of home).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WallAt {
    pub kind: WallKind,
    pub dist: f64,
    pub inward: Vec3,
    pub s: f64,
}

impl Field {
    /// Fence distance at spray angle θ (rad from +Y, + toward first base); quadratic through
    /// the three distances, extended into foul ground at the line value.
    pub fn fence_at(&self, theta: f64) -> f64 {
        self.interpolate(theta, [self.fence_lf, self.fence_cf, self.fence_rf])
    }

    pub fn fence_height_at(&self, theta: f64) -> f64 {
        self.interpolate(theta, self.fence_heights)
    }

    pub fn tallest_fence(&self) -> f64 {
        let [l, c, r] = self.fence_heights;
        l.max(c).max(r)
    }

    fn interpolate(&self, theta: f64, [left, center, right]: [f64; 3]) -> f64 {
        let s = (theta / core::f64::consts::FRAC_PI_4).clamp(-1.0, 1.0);
        let side = if s < 0.0 { left } else { right };
        center + (side - center) * s * s
    }
    /// The surface at a point (physics-spec §9.1, the reference layout): infield dirt or grass
    /// as OBR 2.01 and its Appendix 1, Diagrams 1 and 3, lay them out. Dirt: the 26-ft circle
    /// about home plate, the 18-ft mound circle centered 59 ft from the rear point of home, a
    /// 13-ft circle about each base, the base paths (3 ft each side of the base lines), and,
    /// in fair ground, the band between the inner grass and the outer grass line (a radius
    /// about the center of the pitcher's plate, OBR 2.01(a)). The inner grass stands 3 ft
    /// inside the base lines, and 2 ft inside the line from home to first (OBR 2.01(b): 18 to
    /// 24 inches). Grass everywhere else.
    pub fn surface_at(&self, x: f64, y: f64) -> Surface {
        let dirt = self.dirt_at(x, y);
        let mut s = if dirt { DIRT } else { GRASS };
        if dirt && m::hypot(x, y - HOME_CIRCLE_CENTER_M) < HOME_CIRCLE_R_M {
            (s.plough, s.digs_at) = (PLOUGH_CLAY, CLAY_DIGS_AT);
        }
        if self.wet {
            // Light rain [E]. Less sliding friction, softer impact and more
            // resistance once rolling, especially through wet blades of grass.
            s.mu *= if dirt { 0.78 } else { 0.70 };
            s.e_ref *= 0.90;
            s.mu_r *= if dirt { 1.12 } else { 1.30 };
        }
        s
    }
    /// Whether the point is on infield dirt (see [`Field::surface_at`]).
    pub fn dirt_at(&self, x: f64, y: f64) -> bool {
        // Most probes miss all five circles by many metres. Keep the exact distance
        // test inside each bounding square, including its edges.
        let near = |cx: f64, cy: f64, rad: f64| {
            let (dx, dy) = (x - cx, y - cy);
            dx.abs() <= rad && dy.abs() <= rad && m::hypot(dx, dy) < rad
        };
        let b = BASE_LINE_M / core::f64::consts::SQRT_2;
        if near(0.0, HOME_CIRCLE_CENTER_M, HOME_CIRCLE_R_M) || near(0.0, MOUND_CENTER_M, MOUND_R_M) {
            return true;
        }
        if !self.legacy_hops {
            let u = (y + x) / core::f64::consts::SQRT_2;
            let w = (y - x) / core::f64::consts::SQRT_2;
            if near(0.0, 2.0 * b, BASE_CUT_R_M)
                || (w >= 0.0 && near(b, b, BASE_CUT_R_M))
                || (u >= 0.0 && near(-b, b, BASE_CUT_R_M))
            {
                return true;
            }
            let inner = w > GRASS_IN_1B_M
                && u > GRASS_IN_M
                && u < BASE_LINE_M - GRASS_IN_M
                && w < BASE_LINE_M - GRASS_IN_M;
            return (!inner
                && u >= -PATH_HALF_M
                && w >= -PATH_HALF_M
                && m::hypot(x, y - PLATE_CENTER_M) <= self.dirt_radius)
                || self.warning_track(x, y);
        }
        // Preserve the surface map used by pre-park league logs.
        if near(b, b, BASE_CUT_R_M) || near(0.0, 2.0 * b, BASE_CUT_R_M) || near(-b, b, BASE_CUT_R_M) {
            return true;
        }
        // Along the first-base line (u) and the third-base line (w), m from home.
        let u = (y + x) / core::f64::consts::SQRT_2;
        let w = (y - x) / core::f64::consts::SQRT_2;
        let on = |a: f64| (-PATH_HALF_M..=BASE_LINE_M + PATH_HALF_M).contains(&a);
        // Home to first: the fair side of its path stops at the grass line (OBR 2.01(b)).
        let path = ((-PATH_HALF_M..=GRASS_IN_1B_M).contains(&w) && on(u))
            || (u.abs() <= PATH_HALF_M && on(w))
            || ((u - BASE_LINE_M).abs() <= PATH_HALF_M && on(w))
            || ((w - BASE_LINE_M).abs() <= PATH_HALF_M && on(u));
        if path {
            return true;
        }
        if !Field::fair(x, y) {
            return false;
        }
        let inner_grass = w > GRASS_IN_1B_M && u > GRASS_IN_M && u < BASE_LINE_M - GRASS_IN_M && w < BASE_LINE_M - GRASS_IN_M;
        !inner_grass && m::hypot(x, y - PLATE_CENTER_M) < self.dirt_radius
    }
    pub fn fair(x: f64, y: f64) -> bool {
        y >= x.abs()
    }

    /// Over fair territory in the air: any part of a ball of radius `r` is (rules-spec §5.2).
    pub fn fair_in_air(x: f64, y: f64, r: f64) -> bool {
        (y - x.abs()) / core::f64::consts::SQRT_2 >= -r
    }

    /// The wall piece is a dugout's opening.
    pub fn is_dugout(&self, w: &WallAt) -> bool {
        w.kind == WallKind::Side && w.s >= 0.0 && w.s >= self.dugout_from_m && w.s <= self.dugout_to_m
    }

    /// The height a ball of radius `r` that has gone over (or into) the wall `w` at height `z`
    /// comes down to: the seats at the wall's top; at a dugout, its floor if it went in under
    /// the roof, or the seats on the roof if it went over.
    pub fn landing_top(&self, w: &WallAt, z: f64, r: f64) -> f64 {
        if self.is_dugout(w) {
            if z >= self.dugout_roof_m + r { self.dugout_roof_m } else { 0.0 }
        } else {
            self.wall_top(w)
        }
    }

    /// Every boundary piece at (x, y) with its signed distance (positive inside), in the order
    /// fence, backstop, side wall, taper (physics-spec §9.5). The walls are those on the
    /// point's side of the field (x ≥ 0: first base).
    pub fn pieces(&self, x: f64, y: f64) -> [WallAt; 4] {
        self.pieces_for(x, y, 0.0, 0.0)
    }

    /// [`Field::pieces`] for something of radius `r_wall` against the walls and `r_fence`
    /// against the fence: each distance less the radius, and only then the fair-ground rule
    /// for the taper. A center on fair ground remains clear of the foul-territory wall.
    fn pieces_for(&self, x: f64, y: f64, r_wall: f64, r_fence: f64) -> [WallAt; 4] {
        let r2 = core::f64::consts::SQRT_2;
        let sg = if x < 0.0 { -1.0 } else { 1.0 };
        let xa = x.abs();
        let s = (xa + y) / r2;
        let c = (xa - y) / r2;
        let rho = m::hypot(x, y);
        let radial = Vec3::new(x, y, 0.0).normalized();
        let fence = WallAt { kind: WallKind::Fence, dist: self.fence_at(m::atan2(x, y)) - rho - r_fence, inward: -radial, s };
        let back = WallAt { kind: WallKind::Backstop, dist: y + self.backstop_m - r_wall, inward: Vec3::Y, s };
        let side = WallAt { kind: WallKind::Side, dist: self.foul_clear_m - c - r_wall, inward: Vec3::new(-sg, 1.0, 0.0) * (1.0 / r2), s };
        let s_pole = if x < 0.0 { self.fence_lf } else { self.fence_rf };
        let k = self.foul_clear_m / (s_pole - self.foul_taper_m);
        let norm = m::sqrt(1.0 + k * k);
        let taper_d = (k * (s_pole - s) - c) / norm - r_wall;
        // Inward in (s, c) is (−k, −1)/norm; s = (1, 1)/√2 and c = (1, −1)/√2 on this side.
        let inward = Vec3::new(sg * (-k - 1.0), -k + 1.0, 0.0) * (1.0 / (r2 * norm));
        // The walls bound foul territory only (§9.5): beyond the pole the taper's line would
        // cut into fair ground for a steep enough taper, so a point fair of the foul line is
        // never outside it (inside the union of the taper's half-plane and fair ground).
        let taper = if -c > taper_d {
            WallAt { kind: WallKind::Taper, dist: -c, inward: Vec3::new(-sg, 1.0, 0.0) * (1.0 / r2), s }
        } else {
            WallAt { kind: WallKind::Taper, dist: taper_d, inward, s }
        };
        [fence, back, side, taper]
    }

    /// A lower bound of the least distance [`Field::pieces_for`] gives at (x, y), at a fraction
    /// of its cost (no arctangent): the fence is taken at its nearest distance over the angles
    /// the point can have, the other pieces as they are, less a margin (1 µm) far above the
    /// rounding of either form. For a caller that needs the exact distance only near a wall: where this
    /// bound already answers its question, the exact value would answer it the same way.
    pub fn clearance_at_least(&self, x: f64, y: f64, r_wall: f64, r_fence: f64) -> f64 {
        let r2 = core::f64::consts::SQRT_2;
        let xa = x.abs();
        let s = (xa + y) / r2;
        let c = (xa - y) / r2;
        // The fence at this angle is no nearer than at the largest angle the point can have:
        // |θ| ≤ |x| / y (atan u ≤ u), so s² of `fence_at` is at most q.
        let side_fence = if x < 0.0 { self.fence_lf } else { self.fence_rf };
        let q = if y > 0.0 { let u = xa / (y * core::f64::consts::FRAC_PI_4); (u * u).min(1.0) } else { 1.0 };
        let fence_min = if side_fence < self.fence_cf { self.fence_cf + (side_fence - self.fence_cf) * q } else { self.fence_cf };
        let fence = fence_min - m::sqrt(x * x + y * y) - r_fence;
        let back = y + self.backstop_m - r_wall;
        let side = self.foul_clear_m - c - r_wall;
        let s_pole = if x < 0.0 { self.fence_lf } else { self.fence_rf };
        let k = self.foul_clear_m / (s_pole - self.foul_taper_m);
        let taper_d = (k * (s_pole - s) - c) / m::sqrt(1.0 + k * k) - r_wall;
        let taper = if -c > taper_d { -c } else { taper_d };
        fence.min(back).min(side).min(taper) - 1e-6
    }

    /// The boundary piece a ball of radius `r` centered at (x, y) is nearest to touching, and
    /// its clearance (≥ 0 inside the field). A ball meets a wall when its center comes within
    /// `r` of the plane. The outfield fence measures clearance from the ball's center to
    /// its curve (physics-spec §9.5).
    pub fn ball_clearance(&self, x: f64, y: f64, r: f64) -> WallAt {
        let mut best = WallAt { kind: WallKind::Fence, dist: f64::INFINITY, inward: Vec3::Y, s: 0.0 };
        for w in self.pieces_for(x, y, r, 0.0) {
            if w.dist < best.dist {
                best = w;
            }
        }
        best
    }

    /// The boundary piece nearest a body of radius `r` centered at (x, y) (every piece
    /// measured from its plane or curve, minus `r`), for keeping players inside the field.
    pub fn body_clearance(&self, x: f64, y: f64, r: f64) -> WallAt {
        let mut best = WallAt { kind: WallKind::Fence, dist: f64::INFINITY, inward: Vec3::Y, s: 0.0 };
        for w in self.pieces_for(x, y, r, r) {
            if w.dist < best.dist {
                best = w;
            }
        }
        best
    }

    /// `p` moved straight back inside the field until a body of radius `r` there is clear of
    /// every wall (unchanged if it already is).
    pub fn keep_inside(&self, p: Vec3, r: f64) -> Vec3 {
        let mut q = p;
        for _ in 0..4 {
            let w = self.body_clearance(q.x, q.y, r);
            if w.dist >= 0.0 {
                break;
            }
            q += w.inward * (-w.dist + 1e-6);
        }
        q
    }

    /// Height of a wall piece at distance `s` along its foul line: the backstop screen behind
    /// home, an opening (0) at a dugout, the stands wall elsewhere (physics-spec §9.5).
    pub fn wall_top(&self, w: &WallAt) -> f64 {
        match w.kind {
            WallKind::Fence => self.fence_height_at(m::atan2(-w.inward.x, -w.inward.y)),
            _ if w.s < 0.0 => self.backstop_height,
            WallKind::Side if self.is_dugout(w) => 0.0,
            _ => self.foul_wall_height,
        }
    }
}

/// A ball meeting the boundary of the playing field (physics-spec §9.5).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WallContact {
    /// Over the top of the wall, or into a dugout: the ball has left the field.
    Out,
    /// Below the top: it caroms off with this state (stepped back inside).
    Carom(BallState),
}

/// What happens to ball `ball` in state `s` that has just reached the boundary.
pub fn wall_contact(field: &Field, s: BallState, ball: &crate::ball::BallParams) -> (WallContact, WallAt) {
    let r = ball.radius;
    let w = field.ball_clearance(s.r.x, s.r.y, r);
    let top = field.wall_top(&w);
    if s.r.z >= top + r {
        return (WallContact::Out, w);
    }
    let e = if w.kind == WallKind::Fence { field.wall_e } else { field.foul_wall_e };
    let n = w.inward;
    // Step the ball back inside so it does not re-trigger (at the crossing the clearance is
    // zero to the event tolerance).
    let r_in = s.r + n * 0.01;
    // §8's solver against the immovable wall (physics-spec §9.4): the padding's restitution
    // and friction act on the ball's velocity and spin.
    let body = Body { inv_mass: 1.0 / ball.mass, inv_inertia: sphere_inv_inertia(ball.inertia()), v: s.v, w: s.w, r: n * -r };
    match resolve(body, Body::immovable(Vec3::ZERO), n, Material { e_n: e, e_t: 0.0, mu: field.wall_mu }) {
        Ok(out) => (WallContact::Carom(BallState { r: r_in, v: out.b1.v, w: out.b1.w }), w),
        // Moving out of the wall already (no impact): on as it is.
        Err(_) => (WallContact::Carom(BallState { r: r_in, ..s }), w),
    }
}

/// A roll that ends at the wall still moving (as [`roll_from`] leaves it): the ball's state
/// as it meets the wall, rolling without slipping, and the time; None for a roll that stops
/// short of it.
pub fn roll_into_wall(field: &Field, segs: &[Segment], r: f64) -> Option<(BallState, f64)> {
    let &Segment::Roll {
        t0,
        r0,
        v0,
        decel,
        drag,
        air,
        t_stop,
        ..
    } = segs.last()?
    else {
        return None;
    };
    let (d, sp) = roll_at(v0.norm(), decel, drag, air, t_stop - t0);
    let dir = v0.normalized();
    let p = r0 + dir * d;
    if sp <= REST_SPEED || field.ball_clearance(p.x, p.y, r).dist >= 1e-3 {
        return None;
    }
    let v = dir * sp;
    Some((BallState { r: Vec3::new(p.x, p.y, r), v, w: Vec3::Z.cross(v) * (1.0 / r) }, t_stop))
}

/// A ball that meets the wall again this soon after its last touch is held against it: the
/// padding takes its level motion and it drops at the wall, s [E, numerical: a ball sliding
/// along the curved fence otherwise met it again every few milliseconds, stepped back 1 cm
/// each time, until the path ran out of steps still moving (Opus wall-balls review P2-1)].
pub const WALL_HOLD_S: f64 = 0.05;

/// A carom off the wall at time `t` after the last touch at `last`: held against the wall
/// (no level motion, no spin) when the touches come within [`WALL_HOLD_S`].
fn carom_or_hold(mut ns: BallState, t: f64, last: f64) -> BallState {
    if t - last < WALL_HOLD_S {
        ns.v = Vec3::new(0.0, 0.0, ns.v.z.min(0.0));
        ns.w = Vec3::ZERO;
    }
    ns
}

/// A rolling ball from `r0` at level velocity `vh` at time `t` (as [`roll_from`], with the
/// learned `less`) and, if it reaches the wall still moving, its carom and the path on from
/// there with no bounce tilts: an observer's prediction with his own physics, which knows
/// the wall as the world's path does (Opus wall-balls review P1-1).
pub fn roll_path(env: &FlightEnv, field: &Field, r0: Vec3, vh: Vec3, less: f64, t: f64, dt: f64) -> BallPath {
    slide_path(env, field, r0, vh, 0.0, 0.0, less, t, dt)
}

/// [`roll_path`] of a ball the observer believes still slides for `slide` more seconds,
/// slowing at `decel` and the air's drag on a sliding ball ([`skid`]), before it rolls. As in
/// [`skid`], a slide that would leave the field is left out.
#[allow(clippy::too_many_arguments)]
pub fn slide_path(
    env: &FlightEnv,
    field: &Field,
    r0: Vec3,
    vh: Vec3,
    decel: f64,
    slide: f64,
    less: f64,
    t: f64,
    dt: f64,
) -> BallPath {
    let r = env.ball.radius;
    let (sp, dir) = (vh.norm(), vh.normalized());
    let mut segments = Vec::new();
    let (mut r0, mut vh, mut t) = (r0, vh, t);
    if slide > 0.0 {
        let air = slide_air(env);
        let (t_rest, at) = roll_motion(sp, decel, 0.0, air);
        let t_s = slide.min(t_rest);
        let (d, v) = at(t_s);
        if stays_in(field, r0, dir, d, r) {
            segments.push(Segment::Roll {
                raised: !field.legacy_hops,
                t0: t,
                r0,
                v0: vh,
                decel,
                drag: 0.0,
                air,
                t_stop: t + t_s,
            });
            (r0, vh, t) = (r0 + dir * d, dir * v, t + t_s);
        }
    }
    segments.extend(roll_from(field, r0, vh, less, t, r, roll_air(env)));
    let mut bounces = Vec::new();
    let mut walls = Vec::new();
    if let Some((st, tw)) = roll_into_wall(field, &segments, r)
        && let (WallContact::Carom(ns), _) = wall_contact(field, st, &env.ball)
    {
        walls.push((tw, st.r.x, st.r.y));
        let rest = believed_path(env, field, off_the_wall(ns, r), tw, dt, |_, _| (0.0, 0.0));
        segments.extend(rest.segments);
        bounces.extend(rest.bounces);
        walls.extend(rest.walls);
    }
    BallPath { segments, bounces, walls }
}

/// A ball off the wall (a carom state from [`wall_contact`]) set to go on from there: just
/// above the ground if it is down there, so that flight finds the ground.
fn off_the_wall(mut s: BallState, r: f64) -> BallState {
    s.r.z = s.r.z.max(r + 1e-3);
    if s.r.z <= r + 1e-3 && s.v.z.abs() < 1e-6 {
        s.v.z = -1e-3;
    }
    s
}

/// The path of a ball in state `s` at time `t` that has just gone over a wall or into a dugout
/// (see [`wall_contact`]): on into the seats or the dugout for a foul-territory wall, ending
/// at once at the fence. It ends `OverFence`.
pub fn over_the_wall(env: &FlightEnv, field: &Field, s: BallState, t: f64) -> BallPath {
    over_the_wall_dt(env, field, s, t, DT_BATTED)
}

/// [`over_the_wall`] with the flight's step `dt`: a believed path that starts beyond a wall
/// flies on at the believer's own step, as one that crosses the wall does.
fn over_the_wall_dt(env: &FlightEnv, field: &Field, s: BallState, t: f64, dt: f64) -> BallPath {
    let r = env.ball.radius;
    let w = field.ball_clearance(s.r.x, s.r.y, r);
    let fair = Field::fair_in_air(s.r.x, s.r.y, r);
    let tr = if w.kind == WallKind::Fence { Trajectory::single(t, s) } else { into_the_stands(env, s, t, dt, field.landing_top(&w, s.r.z, r)) };
    BallPath { segments: vec![Segment::Flight { tr, end: SegmentEnd::OverFence { fair } }], bounces: vec![], walls: vec![] }
}

/// The flight of a ball in state `s` at time `t` that has just cleared the outfield fence, on
/// to where it comes down at the field's level beyond it (nothing beyond the fence is
/// modelled). The ball is dead as it clears (physics-spec §9.5), so no play reads this: it
/// is the picture of a home run after the wall.
pub fn beyond_the_fence(env: &FlightEnv, s: BallState, t: f64) -> Trajectory {
    into_the_stands(env, s, t, DT_BATTED, 0.0)
}

/// Fly a ball that has left the field over a wall until it comes down into the seats (to
/// the wall top's height) or a dugout, or `t_max` passes.
fn into_the_stands(env: &FlightEnv, s: BallState, t: f64, dt: f64, top: f64) -> Trajectory {
    let floor = top.max(0.0) + env.ball.radius;
    // Already down there (it went in low, or rolled in): out where it is.
    if s.r.z <= floor {
        return Trajectory::single(t, s);
    }
    fly(env, s, t, dt, &[Crossing::ZBelow(floor)], 15.0)
}

/// What ended a flight segment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SegmentEnd {
    Ground,
    /// Cleared the fence in flight (`fair` decides home run vs foul out of play).
    OverFence { fair: bool },
    /// Hit the wall below its top.
    Wall,
    Rest,
    Timeout,
}

/// One phase of a batted ball's motion.
#[derive(Clone, Debug)]
pub enum Segment {
    Flight { tr: Trajectory, end: SegmentEnd },
    /// Rolling on the ground from `r0` with velocity `v0` (horizontal) at `t0`, slowing at
    /// `decel + drag·v` until rest at `t_stop` (or until the next segment takes over).
    Roll {
        raised: bool,
        t0: f64,
        r0: Vec3,
        v0: Vec3,
        decel: f64,
        drag: f64,
        air: f64,
        t_stop: f64,
    },
}

/// The world's full path of a batted ball until it rests, leaves the field, or times out.
#[derive(Clone, Debug)]
pub struct BallPath {
    pub segments: Vec<Segment>,
    /// Ground touches (time, x, y) in order.
    pub bounces: Vec<(f64, f64, f64)>,
    /// Wall touches (time, x, y) in order.
    pub walls: Vec<(f64, f64, f64)>,
}

impl BallPath {
    pub fn t_end(&self) -> f64 {
        match self.segments.last() {
            Some(Segment::Flight { tr, .. }) => tr.last().t,
            Some(Segment::Roll { t_stop, .. }) => *t_stop,
            None => 0.0,
        }
    }
    pub fn t_start(&self) -> f64 {
        match self.segments.first() {
            Some(Segment::Flight { tr, .. }) => tr.first().t,
            Some(Segment::Roll { t0, .. }) => *t0,
            None => 0.0,
        }
    }
    /// Ball position and velocity at time `t` (clamped to the path).
    pub fn at(&self, t: f64) -> (Vec3, Vec3) {
        for seg in &self.segments {
            match seg {
                Segment::Flight { tr, .. } => {
                    if t <= tr.last().t {
                        return tr.at(t);
                    }
                }
                Segment::Roll {
                    raised,
                    t0,
                    r0,
                    v0,
                    decel,
                    drag,
                    air,
                    t_stop,
                } => {
                    if t <= *t_stop {
                        let (s, v) = roll_at(v0.norm(), *decel, *drag, *air, (t - t0).max(0.0));
                        let dir = v0.normalized();
                        return terrain::rolling(*r0 + dir * s, dir * v, *raised);
                    }
                }
            }
        }
        match self.segments.last() {
            Some(Segment::Flight { tr, .. }) => (tr.last().s.r, tr.last().s.v),
            Some(Segment::Roll {
                raised,
                t0,
                r0,
                v0,
                decel,
                drag,
                air,
                t_stop,
            }) => {
                let (s, _) = roll_at(v0.norm(), *decel, *drag, *air, t_stop - t0);
                terrain::rolling(*r0 + v0.normalized() * s, Vec3::ZERO, *raised)
            }
            None => (Vec3::ZERO, Vec3::ZERO),
        }
    }
    pub fn first_bounce(&self) -> Option<(f64, f64, f64)> {
        self.bounces.first().copied()
    }
    pub fn end(&self) -> SegmentEnd {
        match self.segments.last() {
            Some(Segment::Flight { end, .. }) => *end,
            Some(Segment::Roll { .. }) => SegmentEnd::Rest,
            None => SegmentEnd::Timeout,
        }
    }
}

/// Bounce the ball off flat ground with the surface model; `tilt` is the roughness
/// perturbation of the normal (radians about x and y), drawn by the caller from the keyed
/// RNG (physics-spec §9.3, the only world-side randomness).
pub fn bounce(env: &FlightEnv, s: BallState, surf: &Surface, tilt: (f64, f64)) -> BallState {
    bounce_on(env, s, surf, tilt, Vec3::ZERO)
}

/// The slope of the ground a ball in state `s` lands on: the mound's, none off it
/// ([`terrain::grade_met`]).
pub fn grade_at(field: &Field, s: BallState) -> Vec3 {
    if field.legacy_hops {
        Vec3::ZERO
    } else {
        terrain::grade_met(s)
    }
}

/// [`bounce`] off ground with the slope `grade` ([`grade_at`]).
pub fn bounce_on(
    env: &FlightEnv,
    s: BallState,
    surf: &Surface,
    tilt: (f64, f64),
    grade: Vec3,
) -> BallState {
    let n = (Vec3::new(m::sin(tilt.0), m::sin(tilt.1), 1.0) - grade).normalized();
    let cn = s.v.dot(n).abs();
    let e_n = surf.e_ref / (1.0 + surf.k_s * cn);
    let ball = Body {
        inv_mass: 1.0 / env.ball.mass,
        inv_inertia: sphere_inv_inertia(env.ball.inertia()),
        v: s.v,
        w: s.w,
        r: n * -env.ball.radius,
    };
    match resolve(ball, Body::immovable(Vec3::ZERO), n, Material { e_n, e_t: 0.0, mu: surf.mu }) {
        Ok(out) => {
            // Ploughing (physics-spec §9.2): the tangential velocity and the spin lose the same
            // fraction, so a ball that left rolling still rolls.
            let along = (out.b1.v - n * out.b1.v.dot(n)).norm();
            let keep = (1.0 - surf.plough * dug(surf, cn) / along.max(1e-6)).clamp(0.0, 1.0);
            let vn = n * out.b1.v.dot(n);
            let v = vn + (out.b1.v - vn) * keep;
            BallState { r: Vec3::new(s.r.x, s.r.y, env.ball.radius), v, w: out.b1.w * keep }
        }
        Err(_) => s,
    }
}

/// Vertical speed below which a bounce turns into rolling, m/s [E] (physics-spec §9.2).
pub const ROLL_VZ: f64 = 0.6;
/// Step along a roll's path at which surface edges are looked for, m (a base path is 1.8 m wide).
pub const ROLL_PROBE_M: f64 = 0.3;
/// Below this speed a rolling ball is at rest, m/s.
pub const REST_SPEED: f64 = 0.05;

/// Air drag on a rolling ball, 1/m (physics-spec §9.2, "Air drag on a rolling ball"): a ball
/// rolling at `v` slows by `roll_air(env)·v²` from the air, on top of the surface's law. The
/// drag force ρ·A·C_D·v²/2 acts through the ball's center; the ground's friction must also
/// slow its spin to keep it rolling, so the ball slows at F/(m + I/r²) (5/7 of F/m for a solid
/// sphere, I = 0.4·m·r²). C_D is `ROLL_CD`.
pub fn roll_air(env: &FlightEnv) -> f64 {
    let b = &env.ball;
    let k = b.inertia() / (b.mass * b.radius * b.radius);
    env.rho * b.area() * ROLL_CD / (2.0 * b.mass * (1.0 + k))
}

/// Air drag on a sliding ball, 1/m: as [`roll_air`] without the spin's share (while it slips,
/// the ground's friction is fixed at μ·g and the drag slows the ball itself, F/m).
pub fn slide_air(env: &FlightEnv) -> f64 {
    let b = &env.ball;
    env.rho * b.area() * ROLL_CD / (2.0 * b.mass)
}

/// The part of a downward speed `cn` that counts for the ploughing loss of `surf`, m/s: none of
/// it up to the first speed of `digs_at`, all of it from the second (physics-spec §9.2).
fn dug(surf: &Surface, cn: f64) -> f64 {
    let [from, full] = surf.digs_at;
    cn * ((cn - from) / (full - from)).clamp(0.0, 1.0)
}

/// Drag coefficient of a baseball rolling on the ground [E] (physics-spec §9.2). No one has
/// measured it at a grounder's Reynolds number (0.7–1.7×10⁵). In free flight with rolling spin
/// it is about 0.45 (the flight model's own law at 20 m/s; a smooth sphere below the drag
/// crisis 0.44–0.52, Achenbach 1972; Kim, Choi, Park & Yoo 2014). Rolling on a plane raises it:
/// about 1 against 0.4 at 10³ < Re < 10⁴ (Nanayakkara et al. 2024, J. Fluid Mech. 984 A13).
/// The measured value is taken since 2026-12-27 (0.7 until then, fitted while the bounces took
/// too much from the ball: docs/calibration/2026-12-27-quick-ground-ball.md). It also stands for
/// any loss to the grass that grows with the square of the speed.
pub const ROLL_CD: f64 = 1.0;

/// Distance and speed after `dt` of a roll from speed `v0` slowing at `decel + drag·v +
/// air·v²` (physics-spec §9.2), clamped at rest. With both `drag` and `air` above zero, the
/// law needs `decel > drag²/(4·air)` (the world's `drag` is 0).
pub fn roll_at(v0: f64, decel: f64, drag: f64, air: f64, dt: f64) -> (f64, f64) {
    let (_, at) = roll_motion(v0, decel, drag, air);
    at(dt)
}

/// One surface, one set of coefficients. The probes and bisections along a roll
/// or slide all start at the same speed and clamp at the same stopping time.
fn roll_motion(v0: f64, decel: f64, drag: f64, air: f64) -> (f64, impl Fn(f64) -> (f64, f64)) {
    let law = (air > 0.0).then(|| air_law(v0, decel, drag, air));
    let stop = if v0 <= 0.0 {
        0.0
    } else if let Some((q, w, s, th0)) = law {
        (th0 - m::atan2(s, q)) / w
    } else if drag <= 0.0 {
        v0 / decel
    } else {
        m::ln(1.0 + drag * v0 / decel) / drag
    };
    let law = law.map(|(q, w, s, th0)| (q, w, s, th0, m::cos(th0)));
    let at = move |dt: f64| {
        let dt = dt.clamp(0.0, stop);
        if let Some((q, w, s, th0, cos0)) = law {
            let th = th0 - w * dt;
            return (m::ln(m::cos(th) / cos0) / air - s * dt, (q * m::tan(th) - s).max(0.0));
        }
        if drag <= 0.0 {
            return (v0 * dt - 0.5 * decel * dt * dt, (v0 - decel * dt).max(0.0));
        }
        let k = v0 + decel / drag;
        let e = m::exp(-drag * dt);
        (k * (1.0 - e) / drag - decel / drag * dt, (k * e - decel / drag).max(0.0))
    };
    (stop, at)
}

/// The law `decel + drag·v + air·v²` written for u = v + s (s = drag/(2·air)):
/// du/dt = −air·(u² + q²), so u = q·tan(θ0 − w·t) with w = air·q. Returns (q, w, s, θ0).
fn air_law(v0: f64, decel: f64, drag: f64, air: f64) -> (f64, f64, f64, f64) {
    let s = drag / (2.0 * air);
    // The tan form needs decel > drag²/(4·air); past it the law is c·(u² − p²) (review P3-1).
    debug_assert!(decel > air * s * s, "air_law: drag {drag} too large for decel {decel}, air {air}");
    let a = (decel - air * s * s).max(1e-12);
    let q = m::sqrt(a / air);
    let w = m::sqrt(a * air);
    (q, w, s, m::atan2(v0 + s, q))
}

/// Time for a roll from speed `v0` slowing at `decel + drag·v + air·v²` to come to rest, s.
pub fn roll_stop_time(v0: f64, decel: f64, drag: f64, air: f64) -> f64 {
    if v0 <= 0.0 {
        return 0.0;
    }
    roll_motion(v0, decel, drag, air).0
}

/// A ball rolling from `r0` (on the ground, radius `r`) at level velocity `vh` at time `t`:
/// its segments. It slows at μ_r·g + drag·v of the surface under it (physics-spec §9.2),
/// switching laws where it crosses from dirt to grass or back, less `less` (m/s², along it: a
/// fielder's learned correction to the law; 0 for the world), never below a tenth of the law's
/// constant part. A rolling ball that reaches the wall ends its last segment there, still
/// moving: [`batted_path`] caroms it (§9.4, [`roll_into_wall`]); a fielder's prediction from
/// this alone has it stop dead there. One rolling into a dugout leaves the field (§9.5).
pub fn roll_from(field: &Field, r0: Vec3, vh: Vec3, less: f64, t: f64, r: f64, air: f64) -> Vec<Segment> {
    let mut segs = Vec::new();
    let (mut r0, mut vh, mut t) = (r0, vh, t);
    for _ in 0..16 {
        let surf = field.surface_at(r0.x, r0.y);
        let law = surf.mu_r * G;
        let decel = (law - less).max(0.1 * law);
        let drag = surf.drag;
        let sp = vh.norm();
        let dir = vh.normalized();
        let (t_rest, at) = roll_motion(sp, decel, drag, air);
        let pos = |dt: f64| r0 + dir * at(dt).0;
        // (The cheap bound first: inside it, the exact clearance is positive too.)
        let beyond = |p: Vec3| field.clearance_at_least(p.x, p.y, r, 0.0) <= 0.0 && field.ball_clearance(p.x, p.y, r).dist < 0.0;
        let grass = |p: Vec3| !field.dirt_at(p.x, p.y);
        let on_grass = grass(r0);
        // Where it leaves this surface or the field, whichever is first: sampled at equal
        // steps of time, at most twice `ROLL_PROBE_M` of path apart (less than a base path's
        // width), then bisected.
        let reach = at(t_rest).0;
        // One pass finds both exits: each probe point is used for the wall and for the edge.
        // The pass ends at the first step where either is met; an exit that would be met only
        // at a later step is later than the one found, and the choice below does not need it.
        let bisect = |stop: &dyn Fn(Vec3) -> bool, lo: f64, hi: f64| -> f64 {
            let (mut lo, mut hi) = (lo, hi);
            for _ in 0..40 {
                let mid = 0.5 * (lo + hi);
                if stop(pos(mid)) { hi = mid } else { lo = mid }
            }
            hi
        };
        let (mut wall, mut edge) = (None, None);
        let n = ((reach / ROLL_PROBE_M).ceil() as usize).clamp(64, 2000);
        let mut prev = 0.0;
        for i in 1..=n {
            let dt = t_rest * i as f64 / n as f64;
            let p = pos(dt);
            let (at_wall, at_edge) = (beyond(p), grass(p) != on_grass);
            if at_wall {
                wall = Some(bisect(&|p| beyond(p), prev, dt));
            }
            if at_edge {
                edge = Some(bisect(&|p| grass(p) != on_grass, prev, dt));
            }
            if at_wall || at_edge {
                break;
            }
            prev = dt;
        }
        match (wall, edge) {
            (Some(hi), e) if e.is_none_or(|e| hi <= e) => {
                // Rolling into a dugout, it leaves the field (physics-spec §9.5).
                let lo = hi - 1e-9;
                let p = pos(lo);
                let w = field.ball_clearance(pos(hi).x, pos(hi).y, r);
                if field.wall_top(&w) <= 0.0 {
                    let v_in = dir * at(hi).1;
                    segs.push(Segment::Roll {
                        raised: !field.legacy_hops,
                        t0: t,
                        r0,
                        v0: vh,
                        decel,
                        drag,
                        air,
                        t_stop: t + hi,
                    });
                    segs.push(Segment::Flight {
                        tr: Trajectory::single(
                            t + hi,
                            BallState {
                                r: pos(hi),
                                v: v_in,
                                w: Vec3::ZERO,
                            },
                        ),
                        end: SegmentEnd::OverFence {
                            fair: Field::fair(p.x, p.y),
                        },
                    });
                    return segs;
                }
                // Roll on to the wall at its own law's speed: the caller caroms it there
                // (physics-spec §9.4; [`roll_into_wall`]).
                segs.push(Segment::Roll {
                    raised: !field.legacy_hops,
                    t0: t,
                    r0,
                    v0: vh,
                    decel,
                    drag,
                    air,
                    t_stop: t + lo,
                });
                return segs;
            }
            (_, Some(e)) => {
                // Onto the other surface: its law from there (§9.2, surface transitions).
                let (d, v) = at(e);
                segs.push(Segment::Roll {
                    raised: !field.legacy_hops,
                    t0: t,
                    r0,
                    v0: vh,
                    decel,
                    drag,
                    air,
                    t_stop: t + e,
                });
                r0 = r0 + dir * d;
                vh = dir * v;
                t += e;
                if v < REST_SPEED {
                    return segs;
                }
            }
            _ => {
                segs.push(Segment::Roll {
                    raised: !field.legacy_hops,
                    t0: t,
                    r0,
                    v0: vh,
                    decel,
                    drag,
                    air,
                    t_stop: t + t_rest,
                });
                return segs;
            }
        }
    }
    // More edges than any roll crosses (at most 11 seen over the infield, review 2026-12-04
    // P3-4): end at rest on the last surface, so that the path always ends at rest.
    let surf = field.surface_at(r0.x, r0.y);
    let law = surf.mu_r * G;
    let decel = (law - less).max(0.1 * law);
    segs.push(Segment::Roll {
        raised: !field.legacy_hops,
        t0: t,
        r0,
        v0: vh,
        decel,
        drag: surf.drag,
        air,
        t_stop: t + roll_stop_time(vh.norm(), decel, surf.drag, air),
    });
    segs
}

/// How long a ball at level speed `sp` slides on `surf` until its slip (> 0) is gone ([`skid`]).
pub fn slide_time(env: &FlightEnv, sp: f64, slip: f64, surf: &Surface) -> f64 {
    let k = env.ball.inertia() / (env.ball.mass * env.ball.radius * env.ball.radius);
    let decel = surf.mu * G;
    // The air slows the ball too (`slide_air`), not its spin: the slip ends sooner. Its end is
    // found by bisection (the slip falls monotonically), within the slide without air.
    let (t_rest, at) = roll_motion(sp, decel, 0.0, slide_air(env));
    let slip_at = |dt: f64| at(dt).1 - (sp - slip) - decel * dt / k;
    let t_max = (slip / ((1.0 + 1.0 / k) * decel)).min(t_rest);
    if slip_at(t_max) >= 0.0 {
        return t_max;
    }
    let (mut lo, mut hi) = (0.0, t_max);
    for _ in 0..60 {
        let mid = 0.5 * (lo + hi);
        if slip_at(mid) > 0.0 {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    hi
}

/// The slide of a ball that reaches the ground still slipping (physics-spec §9.2, "Skid to
/// roll"). Coulomb friction μ·g of the surface it lands on acts against the contact point's
/// slip; for a sphere with I = k·m·r² the slip falls at (1 + 1/k)·μ·g while the ball itself
/// slows at μ·g, so it ends rolling at v − slip/(1 + 1/k) (5/7 of the slip kept for k = 0.4).
/// Only the slip along the ball's path is used (a roll segment is straight; the sideways part,
/// from sidespin, is dropped as before), and only a ball spinning too slowly for its speed
/// slides here; one with more topspin than rolling needs starts rolling at once. The slide keeps
/// the friction of the surface it starts on. It returns None (roll at once) when the ball would
/// leave the field during the slide; the roll then handles the wall.
pub fn skid(field: &Field, env: &FlightEnv, r0: Vec3, vh: Vec3, w: Vec3, surf: &Surface, t: f64) -> Option<(Segment, Vec3, Vec3, f64)> {
    let sp = vh.norm();
    if sp <= REST_SPEED {
        return None;
    }
    let dir = vh / sp;
    let rad = env.ball.radius;
    // Contact point velocity: v + ω × (−r·ẑ).
    let contact = vh + w.cross(Vec3::new(0.0, 0.0, -rad));
    let slip = contact.dot(dir);
    if slip <= 1e-6 {
        return None;
    }
    let decel = surf.mu * G;
    let air = slide_air(env);
    let t_s = slide_time(env, sp, slip, surf);
    let (_, at) = roll_motion(sp, decel, 0.0, air);
    let (d, v) = at(t_s);
    // Stay in the field all the way along the slide.
    if !stays_in(field, r0, dir, d, rad) {
        return None;
    }
    let seg = Segment::Roll {
        raised: !field.legacy_hops,
        t0: t,
        r0,
        v0: vh,
        decel,
        drag: 0.0,
        air,
        t_stop: t + t_s,
    };
    Some((seg, r0 + dir * d, dir * v, t + t_s))
}

/// Whether a ball of radius `r` stays in the field all along `d` metres from `r0` along `dir`.
fn stays_in(field: &Field, r0: Vec3, dir: Vec3, d: f64, r: f64) -> bool {
    let n = ((d / ROLL_PROBE_M).ceil() as usize).max(1);
    (1..=n).all(|i| {
        let p = r0 + dir * (d * i as f64 / n as f64);
        field.ball_clearance(p.x, p.y, r).dist >= 0.0
    })
}

/// Fly a fair/foul batted ball over the field: flights, bounces, wall caroms, and the final
/// roll. `tilts` supplies one roughness tilt per bounce (index = bounce number).
pub fn batted_path(env: &FlightEnv, field: &Field, s0: BallState, t0: f64, tilts: impl FnMut(u32, &Surface) -> (f64, f64)) -> BallPath {
    batted_path_dt(env, field, s0, t0, DT_BATTED, tilts)
}

/// [`batted_path`] with an explicit flight step (agents' internal predictions use a coarser
/// step than the world).
pub fn batted_path_dt(env: &FlightEnv, field: &Field, s0: BallState, t0: f64, dt: f64, tilts: impl FnMut(u32, &Surface) -> (f64, f64)) -> BallPath {
    path_dt(env, field, s0, t0, dt, true, false, tilts)
}

/// A player's own prediction of a ball's path ([`batted_path_dt`] as he believes it goes): the
/// same physics, except that he does not foresee the slide of a ball that reaches the ground
/// still slipping (physics-spec §9.2, skid to roll). The slip cannot be seen; he expects the
/// ball to roll on at the speed he sees and corrects from his next looks, as before the slide
/// was built (agent-models §5.1). A fielder's track of a ball he
/// saw bounce has a belief of its spin, so it expects the slide ([`slide_path`]).
pub fn believed_path(env: &FlightEnv, field: &Field, s0: BallState, t0: f64, dt: f64, tilts: impl FnMut(u32, &Surface) -> (f64, f64)) -> BallPath {
    path_dt(env, field, s0, t0, dt, false, false, tilts)
}

/// [`believed_path`] with no roughness, stopped at the ball's first bounce: the same path up
/// to there, bit for bit, without the later bounces and the roll. For a caller that needs
/// only where the ball first comes down (`first_bounce`, or the path's end when it leaves
/// the field first); it costs a fraction of the whole path.
pub fn believed_path_to_first_bounce(env: &FlightEnv, field: &Field, s0: BallState, t0: f64, dt: f64) -> BallPath {
    path_dt(env, field, s0, t0, dt, false, true, |_, _| (0.0, 0.0))
}

fn path_dt(env: &FlightEnv, field: &Field, s0: BallState, t0: f64, dt: f64, slides: bool, to_first_bounce: bool, mut tilts: impl FnMut(u32, &Surface) -> (f64, f64)) -> BallPath {
    let mut segs = Vec::new();
    let mut bounces = Vec::new();
    let mut walls = Vec::new();
    let mut s = s0;
    let mut t = t0;
    let r = env.ball.radius;
    // A ball starting on the ground (a deflection, a short-hopped throw) bounces or rolls
    // from there; flight would never "cross" the ground it starts on.
    let floor = if field.legacy_hops {
        r
    } else {
        r + terrain::height(s.r.x, s.r.y)
    };
    if floor > r {
        s.r.z = s.r.z.max(floor);
    }
    if s.r.z <= floor + 1e-3 && s.v.z <= 0.0 {
        s.r.z = floor + 1e-3;
        if s.v.z.abs() < 1e-6 {
            s.v.z = -1e-3;
        }
    }
    // Starting outside the field (a ball knocked off a glove reaching over a wall): it is out
    // of play from there (Gemini play-area review P2-4).
    if field.ball_clearance(s.r.x, s.r.y, r).dist < 0.0 {
        return over_the_wall_dt(env, field, s, t, dt);
    }
    let mut last_wall = f64::NEG_INFINITY;
    for k in 0..40u32 {
        let fence = Crossing::Boundary { field: *field, r };
        let turf = field.turf(r);
        let tr = fly(env, s, t, dt, &[turf, fence], 15.0);
        let last = *tr.last();
        match tr.stop {
            Some(0) => {
                bounces.push((last.t, last.s.r.x, last.s.r.y));
                let surf = field.surface_at(last.s.r.x, last.s.r.y);
                segs.push(Segment::Flight { tr, end: SegmentEnd::Ground });
                if to_first_bounce {
                    return BallPath { segments: segs, bounces, walls };
                }
                let grade = grade_at(field, last.s);
                let mut nb = bounce_on(env, last.s, &surf, tilts(k, &surf), grade);
                if !field.legacy_hops {
                    nb.r.z = r + terrain::height(nb.r.x, nb.r.y);
                }
                t = last.t;
                if nb.v.z - grade.dot(nb.v) < ROLL_VZ {
                    // Roll (physics-spec §9.2): constrained to the surface, decelerating at μ_r·g,
                    // after the slide that brings a still-slipping ball to rolling.
                    let r0 = Vec3::new(nb.r.x, nb.r.y, r);
                    let mut vh = Vec3::new(nb.v.x, nb.v.y, 0.0);
                    let (mut r0, mut t_roll) = (r0, t);
                    if slides && let Some((seg, r1, v1, t1)) = skid(field, env, r0, vh, nb.w, &surf, t) {
                        segs.push(seg);
                        (r0, vh, t_roll) = (r1, v1, t1);
                    }
                    segs.extend(roll_from(field, r0, vh, 0.0, t_roll, r, roll_air(env)));
                    // A roll that ends at the wall still moving: it caroms off it (§9.4).
                    if let Some((st, tw)) = roll_into_wall(field, &segs, r)
                        && let (WallContact::Carom(ns), _) = wall_contact(field, st, &env.ball)
                    {
                        walls.push((tw, st.r.x, st.r.y));
                        s = off_the_wall(carom_or_hold(ns, tw, last_wall), r);
                        last_wall = tw;
                        t = tw;
                        continue;
                    }
                    return BallPath { segments: segs, bounces, walls };
                }
                s = nb;
            }
            Some(1) => {
                let p = last.s.r;
                match wall_contact(field, last.s, &env.ball) {
                    (WallContact::Out, w) => {
                        let fair = Field::fair_in_air(p.x, p.y, r);
                        // Over a foul-territory wall it flies on into the seats or the dugout;
                        // over the fence the path ends as it clears.
                        let tr = if w.kind == WallKind::Fence { tr } else { tr.join(into_the_stands(env, last.s, last.t, dt, field.landing_top(&w, p.z, r))) };
                        segs.push(Segment::Flight { tr, end: SegmentEnd::OverFence { fair } });
                        return BallPath { segments: segs, bounces, walls };
                    }
                    (WallContact::Carom(ns), _) => {
                        walls.push((last.t, p.x, p.y));
                        segs.push(Segment::Flight { tr, end: SegmentEnd::Wall });
                        s = carom_or_hold(ns, last.t, last_wall);
                        last_wall = last.t;
                        t = last.t;
                    }
                }
            }
            _ => {
                segs.push(Segment::Flight { tr, end: SegmentEnd::Timeout });
                return BallPath { segments: segs, bounces, walls };
            }
        }
    }
    BallPath { segments: segs, bounces, walls }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bb_math::units::{DEG, MPH, RPM};

    fn launch(ev_mph: f64, la_deg: f64, spray_deg: f64, rpm: f64) -> BallState {
        let v = ev_mph * MPH;
        let (la, sp) = (la_deg * DEG, spray_deg * DEG);
        let dir = Vec3::new(m::sin(sp) * m::cos(la), m::cos(sp) * m::cos(la), m::sin(la));
        let w = Vec3::new(m::cos(sp), -m::sin(sp), 0.0) * (rpm * RPM); // backspin about the horizontal ⟂
        BallState { r: Vec3::new(0.0, 0.5, 0.9), v: dir * v, w }
    }

    #[test]
    /// The cheap clearance bound is never above the exact clearance, for a ball and for a
    /// body, anywhere in and around the field; and it is close to it away from the fence.
    fn the_cheap_clearance_bound_is_a_lower_bound() {
        for f in [Field::default(), Field { fence_lf: 95.0, fence_rf: 128.0, fence_cf: 110.0, ..Field::default() }] {
            let mut tight = 0;
            for i in -80..=80 {
                for j in -20..=70 {
                    let (x, y) = (i as f64 * 1.93 + 0.011, j as f64 * 2.03 - 0.007);
                    for (rw, rf) in [(0.0366, 0.0), (0.45, 0.45)] {
                        let exact = f.pieces_for(x, y, rw, rf).iter().map(|w| w.dist).fold(f64::INFINITY, f64::min);
                        let bound = f.clearance_at_least(x, y, rw, rf);
                        assert!(bound < exact, "at ({x}, {y}): bound {bound}, exact {exact}");
                        tight += (exact - bound < 1e-5) as u32;
                    }
                }
            }
            assert!(tight > 5_000, "{tight}");
        }
    }

    #[test]
    /// The infield layout against OBR 2.01 and Appendix 1 (Diagrams 1 and 3), at points whose
    /// distances are worked out from the rule book's figures, not from the code's constants.
    fn infield_surfaces_follow_the_rule_book() {
        let f = Field::default();
        let at = |x_ft: f64, y_ft: f64| f.dirt_at(x_ft * FT, y_ft * FT);
        let line1b = |u_ft: f64, off_ft: f64| {
            // u along the first-base line, off toward the inside of the diamond (feet).
            let (a, b) = (u_ft / 2f64.sqrt(), off_ft / 2f64.sqrt());
            at(a - b, a + b)
        };
        // Straight at center: home circle (13 ft), infield grass, mound (59 ± 9 ft), infield
        // grass, the cut about second (127.3 − 13 = 114.3 ft), the skin to the outer grass line
        // (60.75 + 95 = 155.75 ft), outfield grass.
        assert!(at(0.0, 12.0) && !at(0.0, 14.5) && !at(0.0, 49.0) && at(0.0, 51.0) && at(0.0, 67.0) && !at(0.0, 69.0));
        assert!(!at(0.0, 113.0) && at(0.0, 116.0) && at(0.0, 155.0) && !at(0.0, 156.5));
        // Home to first: the base path (3 ft each side) and the grass 18-24 in inside the line.
        assert!(line1b(45.0, 0.0) && line1b(45.0, 1.4) && line1b(45.0, -2.5) && !line1b(45.0, 2.1) && !line1b(45.0, 2.5) && !line1b(45.0, 3.5) && !line1b(45.0, -4.0));
        // Past first along the line: skin until the outer grass line meets the foul line, which
        // a circle of 95 ft about (0, 60.75 ft) does at about 127 ft from home.
        assert!(line1b(110.0, 1.0) && line1b(125.0, 1.0) && !line1b(130.0, 1.0));
        // The diamond's inner grass ends 3 ft inside the line from first to second.
        let (fx, fy) = (90.0 / 2f64.sqrt(), 90.0 / 2f64.sqrt());
        let toward_2b = |d: f64, inward: f64| {
            // From first toward second by d ft, then inward (toward home's side) by `inward`.
            let (ux, uy) = (-1.0 / 2f64.sqrt(), 1.0 / 2f64.sqrt());
            let (nx, ny) = (-1.0 / 2f64.sqrt(), -1.0 / 2f64.sqrt());
            at(fx + ux * d + nx * inward, fy + uy * d + ny * inward)
        };
        assert!(toward_2b(45.0, 2.5) && !toward_2b(45.0, 4.0) && toward_2b(45.0, -10.0));
    }

    /// A ball rolling without slipping straight into the padding (physics-spec §9.4): its
    /// speed back out is the padding's restitution times its speed in, and its forward roll
    /// lifts it up the wall. For a solid sphere (I = 0.4·m·R²) with enough grip the contact
    /// stops slipping when the lift is k/(1+k) = 2/7 of its speed in (the rolling-sphere
    /// result, worked by hand from the impulse on the contact point, not from the solver).
    #[test]
    fn a_ball_rolling_into_the_wall_comes_back_and_climbs() {
        let f = Field::default();
        let r = crate::ball::BallParams::default().radius;
        let fence = f.fence_at(0.0);
        let v = 9.0;
        let s = BallState { r: Vec3::new(0.0, fence - r, r), v: Vec3::new(0.0, v, 0.0), w: Vec3::Z.cross(Vec3::new(0.0, v, 0.0)) * (1.0 / r) };
        let (c, w) = wall_contact(&f, s, &crate::ball::BallParams::default());
        assert_eq!(w.kind, WallKind::Fence);
        let WallContact::Carom(o) = c else { panic!("below the top: a carom") };
        // Straight at centre the fence's inward normal is −Y.
        assert!((o.v.y + f.wall_e * v).abs() < 1e-9, "back out at e·v: {:.4}", -o.v.y);
        assert!((o.v.z - v * 2.0 / 7.0).abs() < 1e-6, "lift {:.4} m/s, expected 2/7 of {v}", o.v.z);
        assert!(o.v.x.abs() < 1e-12);
        // μ(1+e) = 0.675 > 2/7: it grips, so the lift is the no-slip value, not the friction cap.
        assert!(f.wall_mu * (1.0 + f.wall_e) > 2.0 / 7.0);
    }

    /// A grounder rolled at the fence: it meets the wall when its own rolling law says (its
    /// distance from v·t − ½·μ_r·g·t², not slowed early to die there), touches it once, and comes
    /// to rest in front of it inside the field.
    #[test]
    fn a_grounder_meets_the_wall_on_its_rolling_law_and_rests_in_front_of_it() {
        // In a vacuum, so the surface's law alone (the air's share is tested on its own).
        let env = FlightEnv { rho: 0.0, ..FlightEnv::default_env() };
        let f = Field::default();
        let r = env.ball.radius;
        let fence = f.fence_at(0.0);
        let (y0, v0) = (fence - 20.0, 12.0);
        let p = batted_path(&env, &f, BallState { r: Vec3::new(0.0, y0, r), v: Vec3::new(0.0, v0, 0.0), w: Vec3::new(-v0 / r, 0.0, 0.0) }, 0.0, |_, _| (0.0, 0.0));
        assert_eq!(p.walls.len(), 1, "one wall touch: {:?}", p.walls);
        // On outfield grass the whole way: d = v0·t − ½·a·t², d = 20 m less the ball's radius.
        let a = GRASS.mu_r * G;
        let d = 20.0 - r;
        let t_law = (v0 - (v0 * v0 - 2.0 * a * d).sqrt()) / a;
        // The ball starts on the ground: its first touch is a tiny drop to the roll.
        assert!((p.walls[0].0 - t_law).abs() < 0.02, "meets the wall at {:.3} s, law {:.3} s", p.walls[0].0, t_law);
        assert_eq!(p.end(), SegmentEnd::Rest);
        let (rest, _) = p.at(p.t_end());
        let back = fence - rest.y;
        assert!(back > 0.05 && back < 5.0, "rests {back:.2} m in front of the wall");
    }

    /// A spinless ball sliding onto level ground: textbook rigid-body mechanics (a solid sphere,
    /// I = 2/5·m·r², under Coulomb friction) says it starts to roll at 5/7 of its speed after
    /// sliding for 2·v/(7·μ·g), whatever μ is. A ball already rolling does not slide.
    #[test]
    fn a_sliding_ball_rolls_at_five_sevenths_of_its_speed() {
        // In a vacuum: the air's drag acts through the center and changes the result (next test).
        let env = FlightEnv { rho: 0.0, ..FlightEnv::default_env() };
        let field = Field::default();
        let r0 = Vec3::new(0.0, 60.0, env.ball.radius);
        let v = Vec3::new(0.0, 20.0, 0.0);
        let surf = field.surface_at(r0.x, r0.y);
        let (seg, r1, v1, t1) = skid(&field, &env, r0, v, Vec3::ZERO, &surf, 1.0).expect("slides");
        assert!((v1.y - 20.0 * 5.0 / 7.0).abs() < 1e-9 && v1.x.abs() < 1e-12, "{v1:?}");
        let t_s = 2.0 * 20.0 / (7.0 * surf.mu * G);
        assert!((t1 - 1.0 - t_s).abs() < 1e-9);
        // Constant friction: the distance is the mean speed times the time.
        assert!((r1.y - 60.0 - 0.5 * (20.0 + v1.y) * t_s).abs() < 1e-9);
        assert!(matches!(seg, Segment::Roll { t0, .. } if t0 == 1.0));
        // Already rolling (ω = n̂ × v / r with n̂ = +z): no slide.
        let w_roll = Vec3::new(0.0, 0.0, 1.0).cross(v) / env.ball.radius;
        assert!(skid(&field, &env, r0, v, w_roll, &surf, 1.0).is_none());
    }

    /// The closed-form roll with the air's drag against a fine numerical integration of
    /// dv/dt = −(decel + drag·v + air·v²) (independent of the tan/ln solution).
    #[test]
    fn the_roll_with_air_matches_a_numerical_integration() {
        for (v0, decel, drag, air) in [(30.0, 2.75, 0.0, 0.0044), (12.0, 2.16, 0.0, 0.0044), (25.0, 2.75, 0.05, 0.0044)] {
            let (mut v, mut x, mut t, h) = (v0, 0.0, 0.0, 1e-6);
            let f = |v: f64| -(decel + drag * v + air * v * v);
            let mut at_1s = None;
            while v > 0.0 {
                let (k1, k2) = (f(v), f(v + 0.5 * h * f(v)));
                x += h * (v + 0.5 * h * k1);
                v += h * k2;
                t += h;
                if at_1s.is_none() && t >= 1.0 {
                    at_1s = Some((x, v));
                }
            }
            let t_stop = roll_stop_time(v0, decel, drag, air);
            assert!((t_stop - t).abs() < 1e-5, "stop {t_stop} vs {t}");
            let (d, ve) = roll_at(v0, decel, drag, air, 100.0);
            assert!((d - x).abs() < 1e-4 && ve == 0.0, "rest at {d} vs {x}");
            let (x1, v1) = at_1s.unwrap();
            let (d1, s1) = roll_at(v0, decel, drag, air, 1.0);
            assert!((d1 - x1).abs() < 1e-4 && (s1 - v1).abs() < 1e-4, "1 s: {d1} {s1} vs {x1} {v1}");
        }
    }

    /// A spinless ball sliding with the air's drag: integrated numerically (the ball slowed by
    /// μ·g and the drag, its spin sped up by μ·g/k), the slip ends at the time and speed the
    /// slide gives; the drag through the center leaves it below 5/7 of its speed.
    #[test]
    fn a_sliding_ball_with_air_matches_a_numerical_integration() {
        let env = FlightEnv::default_env();
        let field = Field::default();
        let r0 = Vec3::new(0.0, 60.0, env.ball.radius);
        let surf = field.surface_at(r0.x, r0.y);
        let (_, r1, v1, t1) = skid(&field, &env, r0, Vec3::new(0.0, 25.0, 0.0), Vec3::ZERO, &surf, 0.0).expect("slides");
        let c = env.rho * env.ball.area() * ROLL_CD / (2.0 * env.ball.mass);
        let k = env.ball.inertia() / (env.ball.mass * env.ball.radius * env.ball.radius);
        let (mut v, mut rw, mut x, mut t, h) = (25.0, 0.0, 0.0, 0.0, 1e-6);
        while v - rw > 0.0 {
            x += v * h;
            v -= (surf.mu * G + c * v * v) * h;
            rw += surf.mu * G / k * h;
            t += h;
        }
        assert!((t1 - t).abs() < 1e-4 && (v1.y - v).abs() < 1e-3 && (r1.y - 60.0 - x).abs() < 1e-3, "{t1} {} {} vs {t} {v} {x}", v1.y, r1.y - 60.0);
        assert!(v1.y < 25.0 * 5.0 / 7.0);
    }

    #[test]
    fn a13_rolling_stops_at_predicted_distance() {
        let env = FlightEnv::default_env();
        let p = BallPath {
            segments: vec![Segment::Roll {
                raised: true,
                t0: 1.0,
                r0: Vec3::new(0.0, 10.0, 0.037),
                v0: Vec3::new(0.0, 5.0, 0.0),
                decel: 0.09 * G,
                drag: 0.0,
                air: 0.0,
                t_stop: 1.0 + 5.0 / (0.09 * G),
            }],
            bounces: vec![],
            walls: vec![],
        };
        let (r_end, v_end) = p.at(100.0);
        let d = 25.0 / (2.0 * 0.09 * G);
        assert!((r_end.y - 10.0 - d).abs() < 1e-9 && v_end.norm() == 0.0);
        let _ = env;
    }

    #[test]
    fn bounce_dissipates_and_reverses_vertical() {
        let env = FlightEnv::default_env();
        let s = BallState { r: Vec3::new(0.0, 20.0, 0.037), v: Vec3::new(0.0, 30.0, -10.0), w: Vec3::ZERO };
        let b = bounce(&env, s, &GRASS, (0.0, 0.0));
        assert!(b.v.z > 0.0 && b.v.z < 10.0 * GRASS.e_ref);
        let ke = |s: &BallState| 0.5 * env.ball.mass * s.v.norm_sq() + 0.5 * env.ball.inertia() * s.w.norm_sq();
        assert!(ke(&b) < ke(&s));
        // Friction makes a skidding ball pick up topspin (ω_x < 0 for +Y motion).
        assert!(b.w.x < 0.0);
    }

    /// Speed after a first bounce over speed before, for a spinless ball at `v` m/s striking
    /// at `a` rad below the horizontal (the Pennbounce measure, physics-spec §9.2).
    fn pace(surf: &Surface, v: f64, a: f64) -> f64 {
        let env = FlightEnv::default_env();
        let s = BallState { r: Vec3::new(0.0, 0.0, env.ball.radius), v: Vec3::new(0.0, v * m::cos(a), -v * m::sin(a)), w: Vec3::ZERO };
        bounce(&env, s, surf, (0.0, 0.0)).v.norm() / v
    }

    /// The major-league fields of Brosnan & McNitt's 2005 survey (Penn State turfgrass report,
    /// Tables 1 and 9): at 40.2 m/s and 0.44 rad, their skinned infields return 0.539 of the
    /// speed (four fields) and their turf 0.430 (two fields).
    #[test]
    fn first_bounce_pace_matches_the_field_survey() {
        assert!((pace(&DIRT, 40.2, 0.44) - 0.539).abs() < 0.01, "dirt {}", pace(&DIRT, 40.2, 0.44));
        assert!((pace(&GRASS, 40.2, 0.44) - 0.430).abs() < 0.01, "grass {}", pace(&GRASS, 40.2, 0.44));
    }

    /// Not fitted: Brosnan, McNitt and Schlossberg 2007 (J. Testing and Evaluation 35(6),
    /// Table 3) measured a mean pace of 0.443 at 0.61 rad against 0.539 at 0.44 rad (four
    /// surfaces and both speeds pooled; the surface-by-angle term was not significant, Table 1),
    /// a ratio of 0.822. The ploughing fit at 0.44 rad gives 0.765 (physics-spec §9.2).
    #[test]
    fn steeper_bounce_loses_pace_as_measured() {
        let r = |s: &Surface| pace(s, 40.2, 0.61) / pace(s, 40.2, 0.44);
        let pooled = 0.5 * (r(&DIRT) + r(&GRASS));
        assert!((pooled - 0.822).abs() < 0.07, "pooled {pooled}");
    }

    /// Not fitted: Brosnan, McNitt and Schlossberg 2007 (Table 4, one field, 0.44 and 0.61 rad
    /// pooled) measured the pace at 40.2 m/s against that at 31.0 m/s: natural turf 0.355 ÷ 0.403
    /// = 0.881, skinned infield 0.564 ÷ 0.511 = 1.104, 0.99 in the mean. The model has no trend on
    /// either surface.
    #[test]
    fn pace_hardly_changes_with_speed_as_measured() {
        let r = |s: &Surface| {
            let p = |v: f64| pace(s, v, 0.44) + pace(s, v, 0.61);
            p(40.2) / p(31.0)
        };
        let mean = 0.5 * (r(&DIRT) + r(&GRASS));
        assert!((mean - 0.9925).abs() < 0.03, "mean {mean}");
    }

    /// The ball digs in only when it comes down hard, and later on the packed clay about home
    /// (physics-spec §9.2). The survey's own balls (13 to 23 m/s downward) lose what they did.
    #[test]
    fn a_skimming_ball_does_not_dig_in() {
        assert_eq!(dug(&DIRT, 3.5), 0.0);
        assert!(dug(&GRASS, 4.5) > 0.0 && dug(&GRASS, 4.5) < 4.5);
        assert!([8.0, 13.0, 23.0].iter().all(|&v| dug(&DIRT, v) == v));
        let field = Field::default();
        let clay = field.surface_at(0.5, 2.0);
        assert!(dug(&clay, 9.0) == 0.0 && dug(&clay, 25.0) == 25.0);
        assert_eq!(
            field.surface_at(0.0, 2.0f64.sqrt() * BASE_LINE_M).digs_at,
            SOFT_DIGS_AT
        );
        // A flat 40 m/s ball keeps more of its pace than the survey's steep one.
        assert!(pace(&GRASS, 40.2, 0.10) > pace(&GRASS, 40.2, 0.44) + 0.3);
    }

    /// The path of a ball hit straight out at `ev` mph, `la` degrees up, with `rpm` of topspin.
    fn chopped(ev: f64, la: f64, rpm: f64) -> BallPath {
        let a = la * bb_math::units::DEG;
        let v = Vec3::new(0.0, m::cos(a), m::sin(a)) * (ev * bb_math::units::MPH);
        let w = Vec3::new(-rpm * bb_math::units::RPM, 0.0, 0.0);
        let s = BallState {
            r: Vec3::new(0.0, 0.5, 0.8),
            v,
            w,
        };
        batted_path(
            &FlightEnv::default_env(),
            &Field::default(),
            s,
            0.0,
            |_, _| (0.0, 0.0),
        )
    }

    /// Nine MLB balls of 2024 chopped down at 46 to 66 degrees, timed on video from the
    /// first bounce before the plate to the second (docs/calibration/
    /// 2026-12-27-quick-ground-ball.md): exit speed, mph, launch, degrees, the topspin our bat
    /// gives there, rpm, and the speed over the ground, m/s. On average our ball goes as fast.
    #[test]
    fn a_chopped_ball_leaves_the_clay_as_fast_as_on_video() {
        let clips = [
            (78.3, -66.0, 6680.0, 10.2),
            (54.0, -57.0, 6260.0, 13.8),
            (48.5, -52.0, 6050.0, 11.6),
            (53.0, -57.0, 6260.0, 9.6),
            (69.6, -66.0, 6680.0, 10.1),
            (55.0, -46.0, 5800.0, 13.9),
            (67.4, -52.0, 6050.0, 14.4),
            (69.4, -56.0, 6220.0, 14.3),
            (77.0, -57.0, 6260.0, 11.8),
        ];
        let off: f64 = clips
            .iter()
            .map(|&(ev, la, rpm, seen)| {
                let hops = chopped(ev, la, rpm).bounces;
                (hops[1].2 - hops[0].2) / (hops[1].0 - hops[0].0) - seen
            })
            .sum::<f64>()
            / clips.len() as f64;
        assert!(off.abs() < 1.0, "{off:+.2} m/s on average");
    }

    /// Not fitted: four of those balls followed on over the infield grass (same note), the speed
    /// over the ground from half a second to a second after they came down on it. They go on at
    /// 5 to 6 m/s. A loss in proportion to the ball's own speed left them at 10.
    #[test]
    fn a_chopped_ball_goes_on_slowly_over_the_grass() {
        let clips = [
            (78.3, -66.0, 6680.0, 5.0),
            (54.0, -57.0, 6260.0, 6.2),
            (48.5, -52.0, 6050.0, 5.8),
            (53.0, -57.0, 6260.0, 4.8),
        ];
        let off: f64 = clips
            .iter()
            .map(|&(ev, la, rpm, seen)| {
                let path = chopped(ev, la, rpm);
                let t = path.bounces[1].0 + 0.5;
                (path.at(t + 0.5).0.y - path.at(t).0.y) / 0.5 - seen
            })
            .sum::<f64>()
            / clips.len() as f64;
        assert!(off.abs() < 2.0, "{off:+.2} m/s on average");
    }

    /// Foul territory inside the walls, by counting a fine grid of points that are inside the
    /// field and foul: physics-spec §9.5 gives 23,885 sq ft (its polygon, by the shoelace
    /// formula, for B = 60 ft, C = 50 ft, s_T = 100 ft, poles at 330 ft).
    #[test]
    fn foul_territory_area_matches_the_spec() {
        let f = Field::default();
        let h = 0.25; // ft
        let mut n = 0u64;
        let (nx, ny) = ((480.0 / h) as i64, (310.0 / h) as i64);
        for i in 0..nx {
            // Sample points off the cell centres, so none lies on a foul line or a wall.
            let x = -240.0 + (i as f64 + 0.37) * h;
            for j in 0..ny {
                let y = -70.0 + (j as f64 + 0.61) * h;
                if y < x.abs() && f.body_clearance(x * FT, y * FT, 0.0).dist >= 0.0 {
                    n += 1;
                }
            }
        }
        let area = n as f64 * h * h;
        // The count's own error on a 0.25 ft grid is a few tens of sq ft; one foot more or
        // less of wall clearance C moves the area by about 450.
        assert!((area - 23_885.0).abs() < 36.0, "foul territory {area:.0} sq ft");
    }

    /// The backstop is 60 ft behind the apex and meets the side walls at x = ±3.26 m
    /// (physics-spec §9.5: s = C − B√2 there, x = (s + C)/√2 = 10.71 ft).
    #[test]
    fn backstop_and_side_walls_meet_where_the_spec_says() {
        let f = Field::default();
        let w = f.body_clearance(0.0, -60.0 * FT, 0.0);
        assert_eq!(w.kind, WallKind::Backstop);
        assert!(w.dist.abs() < 1e-9);
        for sx in [-1.0, 1.0] {
            let p = f.pieces(sx * 10.7106 * FT, -60.0 * FT);
            assert!(p[1].dist.abs() < 1e-3 && p[2].dist.abs() < 1e-3, "{p:?}");
        }
        // 50 ft off the first-base line at 1B (s = 90 ft): on the side wall.
        let (s, c) = (90.0 * FT, 50.0 * FT);
        let (x, y) = ((s + c) / core::f64::consts::SQRT_2, (s - c) / core::f64::consts::SQRT_2);
        let w = f.body_clearance(x, y, 0.0);
        assert_eq!(w.kind, WallKind::Side);
        assert!(w.dist.abs() < 1e-9);
        // The taper reaches the line at the pole, 330 ft out: a point just foul there is out.
        let pole = 330.0 * FT / core::f64::consts::SQRT_2;
        assert!(f.body_clearance(pole - 1.0, pole - 0.5, 0.0).dist > 0.0, "fair side of the pole is in");
        assert!(f.body_clearance(pole + 0.5, pole - 1.5, 0.0).dist < 0.0, "behind the pole is out");
    }

    /// Wall heights by place (physics-spec §9.5): the screen behind home 9.0 m, a dugout
    /// opening (0) from 20 to 80 ft along the line, the stands wall 4 ft elsewhere.
    #[test]
    fn wall_tops_by_place() {
        let f = Field::default();
        let at = |s_ft: f64, c_ft: f64| {
            let (s, c) = (s_ft * FT, c_ft * FT);
            let (x, y) = ((s + c) / core::f64::consts::SQRT_2, (s - c) / core::f64::consts::SQRT_2);
            let w = f.body_clearance(x, y, 0.0);
            (w.kind, f.wall_top(&w))
        };
        assert_eq!(at(-20.0, 50.0), (WallKind::Side, 9.0));
        assert_eq!(at(10.0, 50.0), (WallKind::Side, 4.0 * FT));
        assert_eq!(at(50.0, 50.0), (WallKind::Side, 0.0));
        assert_eq!(at(95.0, 50.0), (WallKind::Side, 4.0 * FT));
        assert_eq!(at(200.0, 50.0 * 130.0 / 230.0), (WallKind::Taper, 4.0 * FT));
        let w = f.body_clearance(0.0, -60.0 * FT, 0.0);
        assert_eq!(f.wall_top(&w), 9.0);
    }

    /// A ball driven straight into the first-base stands wall below its top comes back with
    /// 0.35 of its normal speed (§9.5); with no spin, the padding's grip leaves it 5/7 of its
    /// speed along the wall (a solid sphere, I = 0.4·m·R², that stops slipping on the wall:
    /// Δv = v·k/(1+k), worked by hand; μ(1+e)·20 = 13.5 m/s of grip is enough); over the top
    /// it is out.
    #[test]
    fn stands_wall_carom_and_over_the_top() {
        let f = Field::default();
        let env = FlightEnv::default_env();
        let r = env.ball.radius;
        let n_out = Vec3::new(1.0, -1.0, 0.0).normalized(); // off the line into foul ground
        let along = Vec3::new(1.0, 1.0, 0.0).normalized();
        let (s, c) = (90.0 * FT, 50.0 * FT - r);
        let p = along * s + n_out * c + Vec3::new(0.0, 0.0, 0.6);
        let st = BallState { r: p, v: n_out * 20.0 + along * 5.0, w: Vec3::ZERO };
        let (hit, w) = wall_contact(&f, st, &env.ball);
        assert_eq!(w.kind, WallKind::Side);
        let WallContact::Carom(out) = hit else { panic!("below the 4-ft top it caroms") };
        assert!((out.v.dot(n_out) + 7.0).abs() < 1e-9 && (out.v.dot(along) - 5.0 * 5.0 / 7.0).abs() < 1e-9, "{:?}", out.v);
        let high = BallState { r: p + Vec3::new(0.0, 0.0, 4.0 * FT), ..st };
        assert_eq!(wall_contact(&f, high, &env.ball).0, WallContact::Out);
    }

    /// Batted balls against the walls, end to end.
    #[test]
    fn foul_balls_meet_the_walls() {
        let env = FlightEnv::default_env();
        let f = Field::default();
        // A high foul fly toward the first-base seats (spray 70°): over the 4-ft wall, then on
        // down into the seats (height of the wall top), foul.
        let pop = batted_path(&env, &f, launch(85.0, 55.0, 70.0, 2500.0), 0.0, |_, _| (0.0, 0.0));
        assert_eq!(pop.end(), SegmentEnd::OverFence { fair: false });
        let (p, _) = pop.at(pop.t_end());
        assert!(f.body_clearance(p.x, p.y, 0.0).dist < 0.0 && (p.z - (4.0 * FT + env.ball.radius)).abs() < 1e-6, "{p:?}");
        // A pop-up straight back over the backstop screen (9 m) is out; a liner into it is not.
        let back = batted_path(&env, &f, launch(80.0, 60.0, 180.0, 2000.0), 0.0, |_, _| (0.0, 0.0));
        assert_eq!(back.end(), SegmentEnd::OverFence { fair: false });
        let liner = batted_path(&env, &f, launch(70.0, 5.0, 180.0, 1500.0), 0.0, |_, _| (0.0, 0.0));
        assert!(!liner.walls.is_empty() && liner.walls[0].2 < -18.2, "{:?}", liner.walls);
        assert_ne!(liner.end(), SegmentEnd::OverFence { fair: false });
        // A grounder rolling foul toward the third-base dugout (spray −80°: 35° off the line,
        // it meets the wall 50 ft off the line 71 ft along it, inside the 20–80 ft opening).
        let gb = batted_path(&env, &f, launch(60.0, -8.0, -80.0, 0.0), 0.0, |_, _| (0.0, 0.0));
        assert_eq!(gb.end(), SegmentEnd::OverFence { fair: false }, "{:?}", gb.at(gb.t_end()));
    }

    /// The walls bound foul territory only (physics-spec §9.5): a ball (radius 0.036888 m) or a
    /// body (0.3 m) whose centre is on fair ground and inside the fence (the fence itself
    /// meets a ball at its centre and a body at its radius) touches no foul-territory wall,
    /// for the reference park and for one with a steep taper (stands 300 ft off the lines
    /// closing in over the last 30 ft before the poles). Plus the review's point: 5 cm in
    /// front of the fence and 2 cm fair of the line, a ball is clear of the taper.
    #[test]
    fn foul_walls_never_cut_fair_ground() {
        const BALL_R: f64 = 0.036888;
        const BODY_R: f64 = 0.3;
        let steep = Field { foul_clear_m: 300.0 * FT, foul_taper_m: 300.0 * FT, ..Field::default() };
        for f in [Field::default(), steep] {
            for i in 0..=400 {
                let th = (-45.0 + 0.225 * i as f64) * core::f64::consts::PI / 180.0;
                let fence = f.fence_at(th);
                for j in 1..=200 {
                    let rho = fence * j as f64 / 200.0;
                    let (x, y) = (rho * m::sin(th), rho * m::cos(th));
                    if y < x.abs() {
                        continue;
                    }
                    if rho < fence - 1e-6 {
                        let w = f.ball_clearance(x, y, BALL_R);
                        assert!(w.dist >= 0.0, "ball at fair ({x:.3}, {y:.3}) meets {w:?}");
                    }
                    if rho < fence - BODY_R - 1e-6 {
                        let w = f.body_clearance(x, y, BODY_R);
                        assert!(w.dist >= 0.0, "body at fair ({x:.3}, {y:.3}) meets {w:?}");
                    }
                }
            }
        }
        let f = Field::default();
        let (s, c) = (330.0 * FT - 0.05, -0.02);
        let (x, y) = ((s + c) / core::f64::consts::SQRT_2, (s - c) / core::f64::consts::SQRT_2);
        let w = f.ball_clearance(x, y, BALL_R);
        assert!(w.dist >= 0.0, "{w:?}");
        // 20 cm on along the line it is past the fence: it meets the fence, not the taper.
        let (x2, y2) = ((s + 0.2 + c) / core::f64::consts::SQRT_2, (s + 0.2 - c) / core::f64::consts::SQRT_2);
        let w = f.ball_clearance(x2, y2, BALL_R);
        assert!(w.dist < 0.0 && w.kind == WallKind::Fence, "{w:?}");
    }

    /// Into a dugout or over it (physics-spec §9.5, Gemini play-area review P2-1): a ball
    /// crossing the first-base dugout's opening (50 ft along the line) below the 4-ft roof
    /// comes down to the dugout floor (centre at the ball radius); one crossing 10 m up comes
    /// down onto the seats on the roof (centre at 4 ft plus the radius). Both are out of play.
    #[test]
    fn a_dugout_takes_low_balls_and_the_roof_takes_high_ones() {
        let env = FlightEnv::default_env();
        let f = Field::default();
        let r = env.ball.radius;
        let along = Vec3::new(1.0, 1.0, 0.0).normalized();
        let out = Vec3::new(1.0, -1.0, 0.0).normalized();
        for (z0, floor) in [(0.6, r), (10.0, 4.0 * FT + r)] {
            let p0 = along * (50.0 * FT) + out * (50.0 * FT - 1.0) + Vec3::new(0.0, 0.0, z0);
            let path = batted_path(&env, &f, BallState { r: p0, v: out * 15.0 + Vec3::new(0.0, 0.0, 1.0), w: Vec3::ZERO }, 0.0, |_, _| (0.0, 0.0));
            assert_eq!(path.end(), SegmentEnd::OverFence { fair: false });
            let (end, _) = path.at(path.t_end());
            assert!((end.z - floor).abs() < 1e-6, "from {z0} m it came down to {:.3} m, not {floor:.3}", end.z);
        }
    }

    /// A ball that starts outside the field (knocked off a glove reaching over the stands
    /// wall) is out of play at once, where it is (Gemini play-area review P2-4).
    #[test]
    fn a_ball_starting_beyond_a_wall_is_out_of_play() {
        let env = FlightEnv::default_env();
        let f = Field::default();
        let along = Vec3::new(1.0, 1.0, 0.0).normalized();
        let out = Vec3::new(1.0, -1.0, 0.0).normalized();
        let p0 = along * (95.0 * FT) + out * (50.0 * FT + 0.5) + Vec3::new(0.0, 0.0, 1.5);
        let path = batted_path(&env, &f, BallState { r: p0, v: out * -3.0 + Vec3::new(0.0, 0.0, -1.0), w: Vec3::ZERO }, 2.0, |_, _| (0.0, 0.0));
        assert_eq!(path.end(), SegmentEnd::OverFence { fair: false });
        assert!(path.bounces.is_empty() && path.walls.is_empty());
        let (start, _) = path.at(2.0);
        assert!((start - p0).norm() < 1e-9);
    }

    /// The playing field is convex (physics-spec §9.5: half-planes, the fence's curve, and
    /// the taper's half-plane joined to fair ground at the pole, which lies on the fence), so a
    /// straight roll that starts and stops inside never leaves it: checking where it stops is
    /// enough (answer to Gemini play-area review P2-4's mid-roll concern). Checked on chords
    /// between inside points across the whole field and densely near both poles.
    #[test]
    fn the_playing_field_is_convex() {
        let f = Field::default();
        let inside = |x: f64, y: f64| f.body_clearance(x, y, 0.0).dist >= 0.0;
        // A deterministic spread of points: a grid over the park, and a fine one at each pole.
        let mut pts = Vec::new();
        for i in 0..60 {
            for j in 0..60 {
                let (x, y) = (-110.0 + 220.0 * i as f64 / 59.0, -20.0 + 150.0 * j as f64 / 59.0);
                if inside(x, y) {
                    pts.push((x, y));
                }
            }
        }
        let pole = 330.0 * FT / core::f64::consts::SQRT_2;
        for sx in [-1.0, 1.0] {
            for i in 0..30 {
                for j in 0..30 {
                    let (x, y) = (sx * (pole - 6.0 + 7.0 * i as f64 / 29.0), pole - 6.0 + 7.0 * j as f64 / 29.0);
                    if inside(x, y) {
                        pts.push((x, y));
                    }
                }
            }
        }
        let mut chords = 0u64;
        for (a, pa) in pts.iter().enumerate().step_by(7) {
            for pb in pts.iter().skip(a + 1).step_by(5) {
                chords += 1;
                for k in 1..20 {
                    let u = k as f64 / 20.0;
                    let (x, y) = (pa.0 + (pb.0 - pa.0) * u, pa.1 + (pb.1 - pa.1) * u);
                    assert!(f.body_clearance(x, y, 0.0).dist >= -1e-9, "chord {pa:?}–{pb:?} leaves the field at ({x:.3}, {y:.3})");
                }
            }
        }
        assert!(chords > 10_000, "{chords} chords");
    }

    #[test]
    fn keep_inside_stops_a_body_short_of_the_wall() {
        let f = Field::default();
        let q = f.keep_inside(Vec3::new(0.0, -20.0, 0.0), 0.3);
        assert!((q.y - (-60.0 * FT + 0.3)).abs() < 1e-5 && q.x == 0.0, "{q:?}");
        let inside = Vec3::new(5.0, 30.0, 0.0);
        assert_eq!(f.keep_inside(inside, 0.3), inside);
    }

    #[test]
    fn homer_line_drive_grounder() {
        let env = FlightEnv::default_env();
        let f = Field::default();
        let hr = batted_path(&env, &f, launch(108.0, 28.0, 0.0, 2500.0), 0.0, |_, _| (0.0, 0.0));
        assert_eq!(hr.end(), SegmentEnd::OverFence { fair: true });
        let wall = batted_path(&env, &f, launch(100.0, 18.0, -30.0, 2000.0), 0.0, |_, _| (0.0, 0.0));
        assert!(wall.segments.iter().any(|s| matches!(s, Segment::Flight { end: SegmentEnd::Wall, .. })) || wall.end() == SegmentEnd::Rest);
        let gb = batted_path(&env, &f, launch(95.0, -5.0, 10.0, 0.0), 0.0, |_, _| (0.0, 0.0));
        assert_eq!(gb.end(), SegmentEnd::Rest);
        assert!(gb.bounces.len() >= 2);
        let (rest, _) = gb.at(1e9);
        assert!(rest.y > 30.0, "a 95 mph grounder rolls well into the outfield: {rest:?}");
    }
}
