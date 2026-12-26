//! The arm slot of a throw (agent-models §5.5, "Arm slot"): how high an infielder lets the ball
//! go, and the spin that slot gives it. The lower his hand, the more the spin axis leans: the
//! ball runs toward his arm side and drops more, and he aims off by as much.
use super::*;

/// How high an infielder lets a throw go that he makes over `SLOT_REF_M` from where he stood, as
/// a share of his height [S: Savant's First Base Receiving service, 2024, throws to first;
/// docs/calibration/2026-12-26-arm-slot.md]: second, third, short.
const SLOT_SECOND: f64 = 0.833;
const SLOT_THIRD: f64 = 0.864;
const SLOT_SHORT: f64 = 0.832;
const SLOT_REF_M: f64 = 30.0;
/// A longer throw he lets go higher, m for each m [S].
const SLOT_PER_THROW_M: f64 = 0.0117;
/// After a run to his right he throws from higher (he plants and throws over the top), after one
/// to his left from lower (across his body), m for each m of the run [S].
const SLOT_PER_RUN_M: f64 = 0.024;
/// The runs and lengths the two slopes hold for, m.
const SLOT_RUN_MAX_M: f64 = 10.0;
const SLOT_THROW_M: (f64, f64) = (15.0, 45.0);
/// From throw to throw one man's height differs by this σ, m [S].
const SLOT_SIGMA_M: f64 = 0.2;
/// No lower and no higher than this share of his height [S: the 1st and 99th percentile].
const SLOT_RANGE: (f64, f64) = (0.45, 1.15);
/// The spin of an infielder's throw, rpm, and how far its axis leans from backspin (0) to
/// sidespin (90), degrees: at `LEAN_REF_Z` m, and less for each m higher. The three give the
/// curve and the drop of MLB's throws at each release height [S, the same paths].
const SLOT_SPIN_RPM: f64 = 1100.0;
const LEAN_REF_DEG: f64 = 56.0;
const LEAN_REF_Z: f64 = 1.6;
const LEAN_DEG_PER_M: f64 = 65.0;
const LEAN_RANGE_DEG: (f64, f64) = (40.0, 95.0);
/// A short throw he only flicks: it gets its whole spin from this length, m, and hardly any at
/// the first [S].
const FLICK_M: (f64, f64) = (17.0, 27.0);
const FLICK_SPIN: f64 = 0.1;

/// The longer an infielder's throw across to first, the lower he aims it, as a bounce can be
/// caught and a high throw cannot: nothing up to the first length, m, then `LONG_LOWER` m for each
/// m more, up to the second length [S: how many of MLB's throws come in high and low at each
/// length, 2024; docs/calibration/2026-12-26-arm-slot.md §5].
const LONG_FROM_M: (f64, f64) = (34.0, 42.0);
const LONG_LOWER: f64 = 0.06;
/// From this length, m, he throws some of them on one long hop: `HOP_SHARE` more of them for each
/// m, up to half. A man in a hurry does it as from `HOP_HURRY_M` m farther away [S: the share of
/// MLB's throws that bounce 4.6 m or more before the bag, by length and by how close the play is].
const HOP_FROM_M: f64 = 40.5;
const HOP_SHARE: f64 = 0.065;
const HOP_SHARE_MAX: f64 = 0.5;
const HOP_HURRY_M: f64 = 1.5;
/// The sub-index of the draw for it, clear of those of the throws themselves.
const HOP_DRAW: u32 = 3000;

/// How much lower than usual he aims a throw of `len` m to first, m.
pub(super) fn long_lower_m(len: f64) -> f64 {
    LONG_LOWER * (len.min(LONG_FROM_M.1) - LONG_FROM_M.0).max(0.0)
}

/// How many of his throws of `len` m to first at `hurry` he means to bounce.
pub(super) fn hop_share(len: f64, hurry: f64) -> f64 {
    (HOP_SHARE * (len + HOP_HURRY_M * hurry - HOP_FROM_M)).clamp(0.0, HOP_SHARE_MAX)
}

impl Sim<'_> {
    /// Whether infielder `by` throws a ball he fielded on the ground to first on one long hop,
    /// from `len` m at `hurry`.
    pub(super) fn hops_it_to_first(&self, by: usize, len: f64, hurry: f64) -> bool {
        let fd = &self.f[by];
        let sub = HOP_DRAW + fd.throws;
        let mut r = rng(
            self.inp.seed,
            self.inp.play,
            fd.id,
            Purpose::ThrowExecution,
            sub,
        );
        self.off_the_ground(by) && r.uniform() < hop_share(len, hurry)
    }
}

/// The spin of a throw going `v`, let go `z` m up by an arm on side `arm` (1 right, -1 left),
/// `len` m from where it is going.
pub(super) fn slot_spin(v: Vec3, z: f64, len: f64, arm: f64) -> Vec3 {
    let lean = (LEAN_REF_DEG - LEAN_DEG_PER_M * (z - LEAN_REF_Z))
        .clamp(LEAN_RANGE_DEG.0, LEAN_RANGE_DEG.1)
        .to_radians();
    let share = ((len - FLICK_M.0) / (FLICK_M.1 - FLICK_M.0)).clamp(FLICK_SPIN, 1.0);
    let back = Vec3::new(v.x, v.y, 0.0).normalized().cross(Vec3::Z);
    // (Spin about straight down pushes the ball to the right of its way.)
    (back * m::cos(lean) - Vec3::Z * (arm * m::sin(lean)))
        * bb_math::units::rpm_to_radps(SLOT_SPIN_RPM * share)
}

/// `s0` turned and tilted so that with its own spin it passes the point `aim` (`aim.z` high)
/// instead of where straight backspin would take it; `spin` gives the spin of a throw going `v`.
pub(super) fn aim_with_spin(
    env: &FlightEnv,
    s0: BallState,
    aim: Vec3,
    spin: impl Fn(Vec3) -> Vec3,
) -> BallState {
    let line = Vec3::new(aim.x - s0.r.x, aim.y - s0.r.y, 0.0);
    let d = line.norm();
    let u = line.normalized();
    let right = u.cross(Vec3::Z);
    let speed = s0.v.norm();
    let mut elev = m::asin((s0.v.z / speed).clamp(-1.0, 1.0));
    let mut yaw = 0.0;
    let state = |yaw: f64, elev: f64| {
        let dir = u.rotate(Vec3::Z, yaw);
        let v = dir * (speed * m::cos(elev)) + Vec3::Z * (speed * m::sin(elev));
        BallState {
            r: s0.r,
            v,
            w: spin(v),
        }
    };
    for _ in 0..3 {
        let path = fly_throw(env, state(yaw, elev), 0.0, 2.0 * d / speed + 1.0);
        let Some(at) = path.knots.windows(2).find_map(|k| {
            let (a, b) = ((k[0].s.r - s0.r).dot(u), (k[1].s.r - s0.r).dot(u));
            (a < d && b >= d).then(|| k[0].s.r + (k[1].s.r - k[0].s.r) * ((d - a) / (b - a)))
        }) else {
            // It comes down short of there: a little higher.
            elev = (elev + 0.02).min(THROW_MAX_ELEV);
            continue;
        };
        yaw += (at - s0.r).dot(right) / d;
        elev = (elev + (aim.z - at.z) / d).min(THROW_MAX_ELEV);
    }
    state(yaw, elev)
}

impl Sim<'_> {
    /// Whether fielder `by` throws as the infielders whose throws were measured. (The catcher and
    /// the outfielders throw over the top; no source has their spin.)
    pub(super) fn has_slot(by: usize) -> bool {
        by == 0 || (2..=5).contains(&by)
    }

    /// How high infielder `by`, who fielded a ground ball, lets a throw of `len` m go on average.
    pub(super) fn slot_z(&self, by: usize, len: f64) -> f64 {
        let fd = &self.f[by];
        let share = match by {
            3 => SLOT_SECOND,
            4 => SLOT_THIRD,
            _ => SLOT_SHORT,
        };
        // To his right as he faces the plate, from where he stood at the pitch.
        let run = fd.pos - fd.stood;
        let right = Vec3::new(-fd.stood.x, -fd.stood.y, 0.0)
            .normalized()
            .cross(Vec3::Z);
        let arm = if fd.a.throws == bb_observe::Hand::Right {
            1.0
        } else {
            -1.0
        };
        let run = (arm * run.dot(right)).clamp(-SLOT_RUN_MAX_M, SLOT_RUN_MAX_M);
        let len = len.clamp(SLOT_THROW_M.0, SLOT_THROW_M.1);
        share * fd.a.height + SLOT_PER_THROW_M * (len - SLOT_REF_M) + SLOT_PER_RUN_M * run
    }

    /// The same for the throw he now makes: no two alike.
    pub(super) fn slot_z_now(&self, by: usize, len: f64) -> f64 {
        let fd = &self.f[by];
        let mut r = rng(
            self.inp.seed,
            self.inp.play,
            fd.id,
            Purpose::ThrowExecution,
            SLOT_DRAW + fd.throws,
        );
        (self.slot_z(by, len) + SLOT_SIGMA_M * r.truncated_normal(TRUNC_SIGMA))
            .clamp(SLOT_RANGE.0 * fd.a.height, SLOT_RANGE.1 * fd.a.height)
    }

    /// The spin anyone who watches expects of the throw in the air when he sees it going `v`: he
    /// saw who threw it and how high he let it go, and knows how such a throw runs.
    pub(super) fn expected_spin(&self, v: Vec3) -> Vec3 {
        let level = typical_throw_spin(v);
        let Ball::Thrown { path, aim, .. } = &self.ball else {
            return level;
        };
        let Some(by) = self
            .out
            .released
            .last()
            .and_then(|x| self.f.iter().position(|f| f.id == x.1))
        else {
            return level;
        };
        if !Self::has_slot(by) {
            return level;
        }
        let from = path.first().s.r;
        let arm = if self.f[by].a.throws == bb_observe::Hand::Right {
            1.0
        } else {
            -1.0
        };
        slot_spin(
            v,
            from.z - self.f[by].pos.z,
            m::hypot(aim.x - from.x, aim.y - from.y),
            arm,
        )
    }
}
/// The sub-index of the draws for release heights, clear of those of the throws themselves.
const SLOT_DRAW: u32 = 1000;
