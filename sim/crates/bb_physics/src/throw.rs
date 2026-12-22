//! Thrown balls (agent-models §5.5): a ballistic solve with drag and typical throw backspin.
//!
//! A throw is the same ball under the same aerodynamics as a batted one (physics-spec §4);
//! The aim solver works along +Y. Rotate the air into that frame before solving, then
//! fly the actual throw in park coordinates.

use crate::flight::{BallState, Crossing, FlightEnv, Trajectory, fly};
use bb_math::units::rpm_to_radps;
use bb_math::{Vec3, m};

/// Typical throw backspin, rpm [E] (agent-models §5.5).
pub const THROW_SPIN_RPM: f64 = 1500.0;
/// Integration step for throws, s. Throws last at most a few seconds; at 10 ms the RK4
/// position error is far below a millimetre.
pub const THROW_DT: f64 = 0.01;
/// Steepest launch the solve considers, rad [E]: past about 35° a drag-affected throw gains
/// little range and hangs in the air, which no fielder chooses.
pub const THROW_MAX_ELEV: f64 = 35.0 * core::f64::consts::PI / 180.0;
const THROW_MIN_ELEV: f64 = -30.0 * core::f64::consts::PI / 180.0;
/// Angle step of the solve's search for its bracket, rad. A throw whose height at the target
/// peaks above chest height for less than this span of angles may be missed: such a throw
/// is at the very limit of the arm anyway.
const SCAN_STEP: f64 = 5.0 * core::f64::consts::PI / 180.0;
/// How far below the vacuum answer the search starts, rad.
const VACUUM_MARGIN: f64 = 6.0 * core::f64::consts::PI / 180.0;
/// The aim solve stops within this height of the target, m: far inside a glove.
const SOLVE_TOL_M: f64 = 0.01;
/// The aim solve's integration step, s. It only has to find the launch angle; the thrown
/// ball itself flies at `THROW_DT`. At 20 ms RK4 is still well under a millimetre off.
const SOLVE_DT: f64 = 0.02;

/// The launch state of a throw released at `r0` along the horizontal unit direction `dir`
/// at `speed` (m/s) and elevation `elev` (rad), with backspin about `dir × Z`.
pub fn throw_state(r0: Vec3, dir: Vec3, speed: f64, elev: f64) -> BallState {
    let d = Vec3::new(dir.x, dir.y, 0.0).normalized();
    let v = d * (speed * m::cos(elev)) + Vec3::new(0.0, 0.0, speed * m::sin(elev));
    // Backspin: a ball moving +Y with backspin spins about +X (physics-spec §1.3).
    let w = d.cross(Vec3::Z) * rpm_to_radps(THROW_SPIN_RPM);
    BallState { r: r0, v, w }
}

/// Fly a throw until it reaches the ground (ball centre at radius height) or `t_max` passes.
pub fn fly_throw(env: &FlightEnv, s0: BallState, t0: f64, t_max: f64) -> Trajectory {
    fly(env, s0, t0, THROW_DT, &[Crossing::ZBelow(env.ball.radius)], t_max)
}

/// A throw in flight inside the park: until it reaches the ground (`stop` 0) or the boundary
/// of the playing field (`stop` 1: a wall to carom off or leave over, physics-spec §9.5).
pub fn fly_throw_in(env: &FlightEnv, field: &crate::ground::Field, s0: BallState, t0: f64, t_max: f64) -> Trajectory {
    let r = env.ball.radius;
    fly(
        env,
        s0,
        t0,
        THROW_DT,
        &[
            if field.legacy_hops {
                Crossing::ZBelow(r)
            } else {
                field.turf(r)
            },
            Crossing::Boundary { field: *field, r },
        ],
        t_max,
    )
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThrowSolution {
    /// Launch elevation, rad.
    pub elev: f64,
    /// Time from release until the ball is above the target, s.
    pub t_flight: f64,
}

/// Express wind in the aim solver's frame. Local +Y points toward the receiver,
/// local +X to the thrower's right. Keep crosswind for airspeed and drag.
pub fn throw_frame(env: &FlightEnv, line: Vec3) -> FlightEnv {
    let forward = Vec3::new(line.x, line.y, 0.0).normalized();
    let right = forward.cross(Vec3::Z);
    let wind = Vec3::new(env.wind.dot(right), env.wind.dot(forward), env.wind.z);
    FlightEnv { wind, ..*env }
}

/// Height (m) of a throw at horizontal distance `d` from its release, or, when it lands
/// short, the ball radius minus the shortfall, so the result keeps rising with elevation.
fn height_at(env: &FlightEnv, z0: f64, speed: f64, elev: f64, d: f64) -> (f64, f64) {
    let s0 = throw_state(Vec3::new(0.0, 0.0, z0), Vec3::Y, speed, elev);
    let tr = fly(env, s0, 0.0, SOLVE_DT, &[Crossing::YAbove(d), Crossing::ZBelow(env.ball.radius)], 30.0);
    let end = tr.last();
    match tr.stop {
        Some(0) => (end.s.r.z, end.t),
        _ => (env.ball.radius - (d - end.s.r.y).max(0.0), f64::INFINITY),
    }
}

/// The flatter launch elevation that carries a throw from release height `z0` to height `zt`
/// at horizontal distance `d`, released at `speed`. `None` when no elevation up to
/// `THROW_MAX_ELEV` gets there on the fly.
pub fn solve_throw(env: &FlightEnv, z0: f64, zt: f64, d: f64, speed: f64) -> Option<ThrowSolution> {
    if !(d > 0.0 && speed > 0.0) {
        return None;
    }
    let (mut lo, mut hi) = (THROW_MIN_ELEV, THROW_MAX_ELEV);
    let (mut f_lo, _) = height_at(env, z0, speed, lo, d);
    f_lo -= zt;
    if f_lo >= 0.0 {
        // Even the steepest downward throw arrives high: the target is under the hand.
        let (_, t) = height_at(env, z0, speed, lo, d);
        return Some(ThrowSolution { elev: lo, t_flight: t });
    }
    // With drag and backspin the height at the target rises with elevation only up to a
    // peak, which can be below the steepest angle allowed. Step up from the flattest angle
    // to the first one that gets there, so the bracket holds the flatter root.
    let (mut f_hi, mut t_hi) = (f64::NEG_INFINITY, f64::INFINITY);
    let mut a = lo;
    // Start the search a little below the vacuum answer, which drag and lift move by a few
    // degrees at most; if that start already reaches the target, the flatter root lies
    // between the flattest angle and it.
    let g = bb_math::units::G;
    let k = g * d * d / (2.0 * speed * speed);
    let disc = d * d - 4.0 * k * (k + zt - z0);
    if disc >= 0.0 {
        let start = (m::atan2(d - m::sqrt(disc), 2.0 * k) - VACUUM_MARGIN).max(lo);
        if start > lo {
            let (h, t) = height_at(env, z0, speed, start, d);
            if h - zt >= 0.0 {
                (hi, f_hi, t_hi) = (start, h - zt, t);
                a = hi;
            } else {
                (a, lo, f_lo) = (start, start, h - zt);
            }
        }
    }
    while f_hi < 0.0 && a < hi {
        let next = (a + SCAN_STEP).min(hi);
        let (h, t) = height_at(env, z0, speed, next, d);
        if h - zt >= 0.0 {
            (lo, hi, f_hi, t_hi) = (a, next, h - zt, t);
            break;
        }
        (a, f_lo) = (next, h - zt);
    }
    if f_hi < 0.0 {
        return None;
    }
    if f_hi == 0.0 {
        return Some(ThrowSolution { elev: hi, t_flight: t_hi });
    }
    // Illinois regula falsi on the bracket.
    let mut side = 0i8;
    for _ in 0..60 {
        let x = (lo * f_hi - hi * f_lo) / (f_hi - f_lo);
        let (fx, t) = height_at(env, z0, speed, x, d);
        let fx = fx - zt;
        if fx.abs() < SOLVE_TOL_M || hi - lo < 1e-9 {
            return Some(ThrowSolution { elev: x, t_flight: t });
        }
        if fx > 0.0 {
            hi = x;
            f_hi = fx;
            if side == 1 {
                f_lo *= 0.5;
            }
            side = 1;
        } else {
            lo = x;
            f_lo = fx;
            if side == -1 {
                f_hi *= 0.5;
            }
            side = -1;
        }
    }
    let x = 0.5 * (lo + hi);
    let (_, t) = height_at(env, z0, speed, x, d);
    Some(ThrowSolution { elev: x, t_flight: t })
}

/// The launch elevation of a throw of length `d` at `speed` that must pass the cutoff man
/// `d_cut` out from the release no higher than `cut_z` (agent-models §5.5): the plain aim
/// (chest height at the target) when that passes him low enough, else the flatter angle that
/// passes him at `cut_z`. `None` when neither carries that far on the fly.
pub fn cut_elev(env: &FlightEnv, z0: f64, zt: f64, cut_z: f64, d: f64, d_cut: f64, speed: f64) -> Option<f64> {
    let plain = solve_throw(env, z0, zt, d, speed).map(|s| s.elev);
    if d_cut <= 0.0 || d_cut >= d {
        return plain;
    }
    let low = solve_throw(env, z0, cut_z, d_cut, speed).map(|s| s.elev);
    match (plain, low) {
        (Some(p), Some(l)) => Some(p.min(l)),
        (None, l) => l,
        (p, None) => p,
    }
}

/// How long the cuttable throw of [`cut_elev`] takes to go `d` metres along its line, at any
/// height (on the fly, on a hop or rolling), over `field`'s ground thrown toward home from
/// straight-away centre; infinite if it stops short.
pub fn cut_throw_time(env: &FlightEnv, field: &crate::ground::Field, z0: f64, zt: f64, cut_z: f64, d: f64, d_cut: f64, speed: f64) -> f64 {
    cut_throw_time_along(env, field, Vec3::new(0.0, d, 0.0), Vec3::ZERO, z0, zt, cut_z, d_cut, speed)
}

/// [`cut_throw_time`] for a throw from ground point `from` to ground point `to` (any line):
/// the time until the ball has gone the whole way along it, at any height.
pub fn cut_throw_time_along(env: &FlightEnv, field: &crate::ground::Field, from: Vec3, to: Vec3, z0: f64, zt: f64, cut_z: f64, d_cut: f64, speed: f64) -> f64 {
    let dir = Vec3::new(to.x - from.x, to.y - from.y, 0.0);
    let d = dir.norm();
    if d < 1e-9 {
        return 0.0;
    }
    let u = dir * (1.0 / d);
    let Some(elev) = cut_elev(&throw_frame(env, u), z0, zt, cut_z, d, d_cut, speed) else { return f64::INFINITY };
    let s0 = throw_state(Vec3::new(from.x, from.y, z0), u, speed, elev);
    let path = crate::ground::batted_path_dt(env, field, s0, 0.0, THROW_DT, |_, _| (0.0, 0.0));
    let (end, step) = (path.t_end(), 0.002);
    let mut t = 0.0;
    while t <= end {
        let p = path.at(t).0;
        if (p.x - from.x) * u.x + (p.y - from.y) * u.y >= d {
            return t;
        }
        t += step;
    }
    f64::INFINITY
}

/// Flight time of a throw over horizontal distance, tabulated by release speed: a fielder's
/// working knowledge of how long his throws take (a belief, built once for a reference
/// atmosphere; agent-models §5.6). Throws leave the hand at `z0` and arrive at `zt`.
#[derive(Clone, Debug)]
pub struct ThrowTable {
    speeds: Vec<f64>,
    dists: Vec<f64>,
    /// `t[i][j]`: speed i, distance j; infinite where the throw cannot carry on the fly.
    t: Vec<Vec<f64>>,
}

impl ThrowTable {
    /// Release speeds 20–48 m/s and distances 0–130 m.
    pub fn build(env: &FlightEnv, z0: f64, zt: f64) -> Self {
        let speeds: Vec<f64> = (0..=14).map(|i| 20.0 + 2.0 * i as f64).collect();
        let dists: Vec<f64> = (0..=26).map(|j| 5.0 * j as f64).collect();
        let t = speeds
            .iter()
            .map(|&v| dists.iter().map(|&d| if d == 0.0 { 0.0 } else { solve_throw(env, z0, zt, d, v).map(|s| s.t_flight).unwrap_or(f64::INFINITY) }).collect())
            .collect();
        Self { speeds, dists, t }
    }

    /// Believed flight time at release speed `v` over horizontal distance `d` (bilinear
    /// interpolation, clamped to the table's speeds); infinite past the throw's reach.
    pub fn time(&self, v: f64, d: f64) -> f64 {
        if !(v.is_finite() && d.is_finite()) {
            return f64::INFINITY;
        }
        let d = d.max(0.0);
        let (dn, vn) = (self.dists.len(), self.speeds.len());
        if d > self.dists[dn - 1] {
            return f64::INFINITY;
        }
        let v = v.clamp(self.speeds[0], self.speeds[vn - 1]);
        let fi = (v - self.speeds[0]) / (self.speeds[1] - self.speeds[0]);
        let fj = d / (self.dists[1] - self.dists[0]);
        let (i, j) = ((fi as usize).min(vn - 2), (fj as usize).min(dn - 2));
        let (a, b) = (fi - i as f64, fj - j as f64);
        // A neighbour with no weight never enters the arithmetic; between two cells where
        // either is out of reach the result is out of reach (conservative near the limit).
        let lerp = |x0: f64, x1: f64, w: f64| {
            if w <= 0.0 {
                x0
            } else if w >= 1.0 {
                x1
            } else if x0.is_finite() && x1.is_finite() {
                x0 + (x1 - x0) * w
            } else {
                f64::INFINITY
            }
        };
        let row = |i: usize| lerp(self.t[i][j], self.t[i][j + 1], b);
        lerp(row(i), row(i + 1), a)
    }

    /// The cuttable throw (agent-models §5.5, the catch sets up the throw): with a cutoff man
    /// lined up `cut_spot(d)` metres short of the base on a throw of length `d`, a throw from
    /// the outfield must pass him no higher than `cut_z` (his head) so that he can take it. It
    /// is the plain throw when that already passes low enough; otherwise it is launched to pass
    /// him at `cut_z` and comes down short, then skips and rolls on to the base on `field`'s
    /// ground. Tabulated as the time until the ball has gone `d` metres along its line, at any
    /// height; infinite if it never gets there. Thrown toward home from straight-away centre,
    /// a reference line (a belief, like [`ThrowTable::build`]).
    pub fn build_cut(env: &FlightEnv, field: &crate::ground::Field, z0: f64, zt: f64, cut_z: f64, cut_spot: impl Fn(f64) -> f64) -> Self {
        Self::build_cut_to(env, field, z0, zt, cut_z, cut_spot, Vec3::ZERO, Vec3::Y)
    }

    /// [`ThrowTable::build_cut`] for throws to the ground point `to` along the line from
    /// `to + dir·d` (any base, any representative direction; `dir` horizontal, from the base
    /// out toward the thrower).
    pub fn build_cut_to(env: &FlightEnv, field: &crate::ground::Field, z0: f64, zt: f64, cut_z: f64, cut_spot: impl Fn(f64) -> f64, to: Vec3, dir: Vec3) -> Self {
        let speeds: Vec<f64> = (0..=14).map(|i| 20.0 + 2.0 * i as f64).collect();
        let dists: Vec<f64> = (0..=26).map(|j| 5.0 * j as f64).collect();
        let u = Vec3::new(dir.x, dir.y, 0.0).normalized();
        let t = speeds
            .iter()
            .map(|&v| dists.iter().map(|&d| if d == 0.0 { 0.0 } else { cut_throw_time_along(env, field, to + u * d, to, z0, zt, cut_z, d - cut_spot(d), v) }).collect())
            .collect();
        Self { speeds, dists, t }
    }

    /// Longest distance (m) a throw at speed `v` carries on the fly, to the table's 5 m grid.
    pub fn reach(&self, v: f64) -> f64 {
        let i = ((v.clamp(self.speeds[0], *self.speeds.last().unwrap()) - self.speeds[0]) / (self.speeds[1] - self.speeds[0])).floor() as usize;
        let row = &self.t[i.min(self.speeds.len() - 1)];
        let j = row.iter().rposition(|t| t.is_finite()).unwrap_or(0);
        self.dists[j]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vacuum() -> FlightEnv {
        FlightEnv::new(0.0)
    }

    /// The cuttable throw (agent-models §5.5): it passes the cutoff man no higher than `cut_z`
    /// (checked by flying it), it is never quicker to the base than the plain throw (a lower
    /// launch with the same speed only loses time to the ground), and where the plain throw
    /// already passes low it is the plain throw.
    #[test]
    fn opposing_throws_reach_chest_height_at_the_predicted_times() {
        let env = FlightEnv { wind: Vec3::Y * 6.0, ..FlightEnv::default_env() };
        let check = |dir: Vec3| {
            let aim = solve_throw(&throw_frame(&env, dir), 1.8, 1.3, 75.0, 38.0).unwrap();
            let start = throw_state(Vec3::Z * 1.8, dir, 38.0, aim.elev);
            let flight = fly_throw(&env, start, 0.0, 6.0);
            let (at, _) = flight.at(aim.t_flight);
            assert!((at.dot(dir) - 75.0).abs() < 0.01);
            assert!((at.z - 1.3).abs() < 0.011);
            aim.t_flight
        };
        assert!(check(-Vec3::Y) > check(Vec3::Y));
    }

    #[test]
    fn a_cuttable_throw_passes_the_cutoff_man_low_and_is_no_quicker() {
        let env = FlightEnv::default_env();
        let field = crate::ground::Field::default();
        for (d, v) in [(70.0, 38.0), (85.0, 40.0), (90.0, 37.0)] {
            let dc = d - 30.0;
            let el = cut_elev(&env, 1.8, 1.3, 2.0, d, dc, v).unwrap();
            let tr = fly_throw(&env, throw_state(Vec3::new(0.0, 0.0, 1.8), Vec3::Y, v, el), 0.0, 6.0);
            let h = tr.knots.iter().find(|k| k.s.r.y >= dc).map(|k| k.s.r.z).unwrap();
            assert!(h <= 2.0 + 0.02, "{d} m at {v} m/s passes the cutoff man {h:.2} m up");
            let plain = solve_throw(&env, 1.8, 1.3, d, v).unwrap().t_flight;
            let cut = cut_throw_time(&env, &field, 1.8, 1.3, 2.0, d, dc, v);
            assert!(cut.is_finite() && cut >= plain - 0.01, "{d} m: cuttable {cut:.2} s, plain {plain:.2} s");
        }
        // 35 m at 40 m/s with the cutoff man 4 m short of the base: the plain throw, coming down
        // to chest height there, already passes him low.
        let (d, dc, v) = (35.0, 31.0, 40.0);
        assert_eq!(cut_elev(&env, 1.8, 1.3, 2.0, d, dc, v), solve_throw(&env, 1.8, 1.3, d, v).map(|s| s.elev));
    }

    #[test]
    fn vacuum_solve_matches_the_parabola() {
        // No air: z(x) = z0 + x·tanθ − g x² / (2 v² cos²θ). For v = 30 m/s, d = 40 m, z0 = 1.8,
        // zt = 1.3 the flatter root is θ = atan(T) with T solving
        // (g d²/2v²) T² − d T + (g d²/2v² + zt − z0) = 0.
        let (v, d, z0, zt, g) = (30.0, 40.0, 1.8, 1.3, bb_math::units::G);
        let a = g * d * d / (2.0 * v * v);
        let tan = (d - (d * d - 4.0 * a * (a + zt - z0)).sqrt()) / (2.0 * a);
        let th = tan.atan();
        let s = solve_throw(&vacuum(), z0, zt, d, v).unwrap();
        assert!((s.elev - th).abs() < 5e-4, "{} vs {}", s.elev, th);
        assert!((s.t_flight - d / (v * th.cos())).abs() < 2e-3);
    }

    #[test]
    fn drag_slows_a_long_throw_and_the_solution_hits_its_target() {
        let env = FlightEnv::default_env();
        let (v, d) = (34.0, 70.0);
        let s = solve_throw(&env, 1.8, 1.3, d, v).unwrap();
        let s_vac = solve_throw(&vacuum(), 1.8, 1.3, d, v).unwrap();
        // Drag costs a 70 m throw several tenths of a second (backspin lift means it need not
        // launch higher than in a vacuum).
        assert!(s.t_flight > s_vac.t_flight + 0.2, "{} vs {}", s.t_flight, s_vac.t_flight);
        // Fly the solved launch in an arbitrary direction: it passes the target point.
        let dir = Vec3::new(-0.6, 0.8, 0.0);
        let tr = fly_throw(&env, throw_state(Vec3::new(5.0, 10.0, 1.8), dir, v, s.elev), 0.0, 10.0);
        let (p, _) = tr.at(s.t_flight);
        let want = Vec3::new(5.0, 10.0, 1.3) + dir * d;
        assert!((p - want).norm() < 0.03, "{p:?} vs {want:?}");
    }

    // Codex review 2026-11-12 #2: with drag and backspin the height at the target peaks
    // below 35°, so the steepest angle falling short does not mean the throw is out of reach.
    // Reference: the independent Python oracle (analysis/oracle/bbphys.py, 1 ms step) puts
    // the flatter chest-height root for 44 m/s over 122 m at 29.784088°, arriving 5.168754 s.
    #[test]
    fn a_long_throw_whose_height_peaks_below_the_steepest_angle_is_solved() {
        let env = FlightEnv::default_env();
        let s = solve_throw(&env, 1.8, 1.3, 122.0, 44.0).expect("reachable");
        assert!((s.elev.to_degrees() - 29.784088).abs() < 0.05, "{}", s.elev.to_degrees());
        assert!((s.t_flight - 5.168754).abs() < 0.01, "{}", s.t_flight);
    }

    // Codex review 2026-11-12 #4: the table's fastest arm at its longest distance, and
    // invalid input.
    #[test]
    fn the_table_edges_are_finite_where_the_throw_carries() {
        let env = FlightEnv::default_env();
        let tab = ThrowTable::build(&env, 1.8, 1.3);
        let direct = solve_throw(&env, 1.8, 1.3, 125.0, 48.0).unwrap().t_flight;
        assert!((tab.time(48.0, 125.0) - direct).abs() < 1e-9);
        assert!(tab.time(48.0, 127.0).is_finite());
        assert!(tab.time(30.0, f64::NAN).is_infinite() && tab.time(f64::NAN, 30.0).is_infinite());
    }

    #[test]
    fn throw_spin_is_backspin() {
        let s = throw_state(Vec3::ZERO, Vec3::Y, 30.0, 0.0);
        assert!(s.w.x > 0.0 && s.w.y.abs() < 1e-12 && s.w.z.abs() < 1e-12);
        // Backspin lifts: the same throw without spin drops further.
        let env = FlightEnv::default_env();
        let spun = fly_throw(&env, BallState { r: Vec3::new(0.0, 0.0, 1.8), ..s }, 0.0, 1.0).at(0.5).0.z;
        let flat = fly_throw(&env, BallState { r: Vec3::new(0.0, 0.0, 1.8), w: Vec3::ZERO, ..s }, 0.0, 1.0).at(0.5).0.z;
        assert!(spun > flat + 0.03, "{spun} vs {flat}");
    }

    #[test]
    fn out_of_reach_is_none_and_the_table_agrees_with_the_solve() {
        let env = FlightEnv::default_env();
        assert!(solve_throw(&env, 1.8, 1.3, 125.0, 26.0).is_none());
        let tab = ThrowTable::build(&env, 1.8, 1.3);
        assert!(tab.time(26.0, 125.0).is_infinite());
        for &(v, d) in &[(33.0, 37.0), (37.0, 61.0), (41.0, 83.0)] {
            let direct = solve_throw(&env, 1.8, 1.3, d, v).unwrap().t_flight;
            assert!((tab.time(v, d) - direct).abs() < 0.02, "v {v} d {d}: {} vs {direct}", tab.time(v, d));
        }
        assert!(tab.reach(30.0) < tab.reach(40.0));
    }
}
