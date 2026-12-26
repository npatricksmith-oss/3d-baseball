//! The path a runner runs round a base (agent-models §6.2, "Rounding a base"): how wide he
//! goes, where he is on it, how fast he may take it, and how long a run round the bases takes.
use super::*;

/// How hard a runner turns round a base when he has the room to choose, m/s² [E, fitted]: he
/// goes as wide as it takes to keep his top speed `v` at this sideways acceleration, a circle
/// of radius v²/`EASY_A_LAT` (Nathan, 2026-12-26: at full speed the curve goes out so that he
/// keeps his speed). Fitted to Statcast's 2016 league averages (MLB.com): home to third 12.01 s
/// less home to first 4.6 s = 7.41 s, for a run that rounds first and second.
const EASY_A_LAT: f64 = 5.1;
/// The widest circle he takes round a base, m: it takes him 3.8 m outside the line, the widest
/// that any of 15 college players went on the way from home to second (Imawaka, Yanaka &
/// Tsunoda 2025, *Japan J. Phys. Educ.* 70:91–102, figure 3; mean 2.9 m past first). A faster
/// runner turns harder, up to `RUNNER_A_LAT`.
const WIDEST_RADIUS_M: f64 = 13.0;
/// The circle of a runner who comes round his goal base only to look, with the next base out of
/// the question, m: 2.2 m outside the line (the players' mean before first was 2.1 m), the
/// path of every runner before 2026-12-26.
const LOOK_RADIUS_M: f64 = 7.5;
/// He changes to a wider circle only for at least this much more radius, m [E, numerical].
const WIDER_BY_M: f64 = 0.25;
/// The least radius of the bend that takes him out from the line, m [E, unsourced].
const SWING_RADIUS_M: f64 = 12.0;

/// How wide a circle a runner with top speed `v_max` wants round a base, m.
pub(super) fn easy_radius(v_max: f64) -> f64 {
    (v_max * v_max / EASY_A_LAT).clamp(TIGHT_TURN_RADIUS_M, WIDEST_RADIUS_M)
}

/// How wide a circle he wants round his goal base, which he will leave only if he likes what he
/// sees there: `may_go` unless the next base is out of the question.
pub(super) fn goal_radius(v_max: f64, may_go: bool) -> f64 {
    let easy = easy_radius(v_max);
    if may_go {
        easy
    } else {
        easy.min(LOOK_RADIUS_M)
    }
}

/// Where a runner is and which way he heads, in a bag's frame: `x` along the line into the
/// bag, `y` along the line out of it, the bag at the origin. `heading` is from `x` toward `y`
/// (negative: away from the diamond), and `u` is his path coordinate from the bag.
#[derive(Clone, Copy, Debug)]
pub(super) struct Pose {
    pub u: f64,
    pub x: f64,
    pub y: f64,
    pub heading: f64,
}

/// Half of a path round a bag, up to the bag: from a pose he bends out (radius `swing_r`),
/// runs straight, and comes round to the bag on a circle of radius `r`, half turned when he
/// crosses it.
#[derive(Clone, Copy, Debug)]
struct Leg {
    from: Pose,
    r: f64,
    swing_r: f64,
    /// His heading on the straight.
    out: f64,
    bend: f64,
    straight: f64,
    arc: f64,
}

/// Why there is no path from a pose.
#[derive(Clone, Copy, Debug)]
enum NoLeg {
    /// He still comes round the bag before, and heads too far out: a moment later there is.
    NotYet,
    /// Too close to the bag, or too fast for the turn that is left.
    NoRoom,
}

impl Leg {
    /// The leg from `from`, on a circle of radius `want` or the widest there is room for.
    fn new(from: Pose, want: f64, swing_r: f64) -> Result<Leg, NoLeg> {
        let rt = core::f64::consts::SQRT_2;
        // The centres of the bend out (`c`) and of the circle through the bag (−r/√2, r/√2) are
        // √(straight² + (swing_r + r)²) apart. That gives straight² = room − r·cost.
        let c = (
            from.x + swing_r * m::sin(from.heading),
            from.y - swing_r * m::cos(from.heading),
        );
        let room = c.0 * c.0 + c.1 * c.1 - swing_r * swing_r;
        let cost = 2.0 * swing_r - rt * (c.0 - c.1);
        let r = if room - want * cost >= 0.0 {
            want
        } else {
            room / cost
        };
        if from.x >= 0.0 || r < TIGHT_TURN_RADIUS_M {
            return Err(NoLeg::NoRoom);
        }
        let straight = m::sqrt((room - r * cost).max(0.0));
        let (dx, dy) = (-r / rt - c.0, r / rt - c.1);
        let out = m::atan2(dy, dx) - m::atan2(swing_r + r, straight);
        if out > from.heading + 1e-9 {
            return Err(NoLeg::NotYet);
        }
        let bend = swing_r * (from.heading - out).max(0.0);
        let arc = r * (core::f64::consts::FRAC_PI_4 - out);
        Ok(Leg {
            from,
            r,
            swing_r,
            out,
            bend,
            straight,
            arc,
        })
    }

    /// Metres he runs on it.
    fn len(&self) -> f64 {
        self.bend + self.straight + self.arc
    }

    /// Metres run for each metre of his coordinate: the same all along the leg.
    fn lam(&self) -> f64 {
        self.len() / -self.from.u
    }

    /// Where he is at coordinate `u` (from the leg's start to the bag at 0).
    fn at(&self, u: f64) -> Pose {
        let l = ((u - self.from.u) * self.lam()).clamp(0.0, self.len());
        let (f, big, r) = (self.from, self.swing_r, self.r);
        if l > self.bend + self.straight {
            let c = r * core::f64::consts::FRAC_1_SQRT_2;
            let h = self.out + (l - self.bend - self.straight) / r;
            return Pose {
                u,
                x: -c + r * m::sin(h),
                y: c - r * m::cos(h),
                heading: h,
            };
        }
        let h = f.heading - l.min(self.bend) / big;
        let on = (l - self.bend).max(0.0);
        Pose {
            u,
            x: f.x + big * (m::sin(f.heading) - m::sin(h)) + on * m::cos(h),
            y: f.y - big * (m::cos(f.heading) - m::cos(h)) + on * m::sin(h),
            heading: h,
        }
    }
}

/// The path a runner runs round base `bag`. The way out is a leg run backward, mirrored in the
/// bisector of the corner, from the next base.
#[derive(Clone, Copy, Debug)]
pub(super) struct RoundPath {
    pub bag: u8,
    into: Leg,
    out: Leg,
}

impl RoundPath {
    /// The path round `bag` from pose `from` for a runner at `v` m/s with top speed `v_max`: on
    /// a circle of radius `want`, or the widest he still has room for.
    fn plan(bag: u8, from: Pose, want: f64, v: f64, v_max: f64) -> Result<RoundPath, NoLeg> {
        let swing_r = SWING_RADIUS_M.max(v_max * v_max / RUNNER_A_LAT);
        let into = Leg::new(from, want, swing_r)?;
        // Slow enough for the circle by its start?
        let room = into.bend + into.straight;
        if v * v > RUNNER_A_LAT * into.r + 2.0 * BRAKE * room {
            return Err(NoLeg::NoRoom);
        }
        let next = Pose {
            u: -BASE_L,
            x: -BASE_L,
            y: 0.0,
            heading: 0.0,
        };
        Ok(RoundPath {
            bag,
            into,
            out: Leg::new(next, into.r, swing_r)?,
        })
    }

    /// The path round `bag` from the line between the bases, `u` from the bag and `off` metres
    /// outside the line.
    pub(super) fn from_line(
        bag: u8,
        u: f64,
        off: f64,
        want: f64,
        v: f64,
        v_max: f64,
    ) -> Option<RoundPath> {
        Self::plan(
            bag,
            Pose {
                u,
                x: u,
                y: -off,
                heading: 0.0,
            },
            want,
            v,
            v_max,
        )
        .ok()
    }

    /// Coming off this path at coordinate `u` past its bag to round the next one too.
    fn onto_next(&self, u: f64, want: f64, v: f64, v_max: f64) -> Result<RoundPath, NoLeg> {
        let p = self.pose(u);
        let from = Pose {
            u: u - BASE_L,
            x: p.y - BASE_L,
            y: -p.x,
            heading: p.heading - core::f64::consts::FRAC_PI_2,
        };
        Self::plan(self.bag + 1, from, want, v, v_max)
    }

    /// [`Self::onto_next`], once he has come round far enough and while there is room.
    pub(super) fn next(&self, u: f64, want: f64, v: f64, v_max: f64) -> Option<RoundPath> {
        if u < 0.0 || self.bag >= 3 {
            return None;
        }
        self.onto_next(u, want, v, v_max).ok()
    }

    /// Before the bag, on a narrower circle than `want`: a wider path from where he is, if there
    /// is room for one.
    pub(super) fn wider(&self, u: f64, want: f64, v: f64, v_max: f64) -> Option<RoundPath> {
        if u >= 0.0 || self.into.r >= want {
            return None;
        }
        let p = Self::plan(self.bag, self.into.at(u), want, v, v_max).ok()?;
        (p.into.r > self.into.r + WIDER_BY_M).then_some(p)
    }

    /// The radius of the circle through the bag, m.
    pub(super) fn radius(&self) -> f64 {
        self.into.r
    }

    /// The most speed he can carry round the bag, m/s.
    pub(super) fn bag_speed(&self) -> f64 {
        m::sqrt(RUNNER_A_LAT * self.into.r)
    }

    /// Whether he is on the circle through the bag at coordinate `u`.
    pub(super) fn on_circle(&self, u: f64) -> bool {
        let d = self.dist(u);
        d > -self.into.arc && d < self.out.arc
    }

    /// Metres he runs for each metre of his coordinate at `u`.
    pub(super) fn lam(&self, u: f64) -> f64 {
        if u < 0.0 {
            self.into.lam()
        } else {
            self.out.lam()
        }
    }

    /// How far he has run past the bag at coordinate `u`, m (negative: how far he has to it).
    fn dist(&self, u: f64) -> f64 {
        u * self.lam(u)
    }

    /// Metres he runs from coordinate `u0` forward to `u1`.
    pub(super) fn run_len(&self, u0: f64, u1: f64) -> f64 {
        (self.dist(u1) - self.dist(u0)).max(0.0)
    }

    /// Where he is and heads at coordinate `u`, in the bag's frame.
    fn pose(&self, u: f64) -> Pose {
        if u <= 0.0 {
            return self.into.at(u);
        }
        let q = self.out.at(-u);
        Pose {
            u,
            x: -q.y,
            y: -q.x,
            heading: core::f64::consts::FRAC_PI_2 - q.heading,
        }
    }

    /// Where a runner at path coordinate `s` from home is on the field.
    pub(super) fn pos(&self, s: f64) -> Vec3 {
        let p = self.pose(s - self.bag as f64 * BASE_L);
        let bag = base_pos(self.bag);
        let din = (bag - base_pos(self.bag - 1)).normalized();
        let dout = (base_pos(self.bag + 1) - bag).normalized();
        bag + din * p.x + dout * p.y
    }

    /// The most speed he may have at coordinate `u` and still take the circle ahead of him (or
    /// under him) within `RUNNER_A_LAT`, braking at no more than `BRAKE` (agent-models §5.3, the
    /// turn law), m/s; infinite once it is behind him. The bends out and back never bind: their
    /// radius is made for his top speed.
    pub(super) fn cap(&self, u: f64) -> f64 {
        let d = self.dist(u);
        if d >= self.out.arc {
            return f64::INFINITY;
        }
        let before = (-self.into.arc - d).max(0.0);
        m::sqrt(RUNNER_A_LAT * self.into.r + 2.0 * BRAKE * before)
    }
}

/// How long a runner at path coordinate `s`, moving forward at `v0` (negative: away), with top
/// speed `v_max` and time constant `tau`, takes to reach coordinate `to`, rounding each bag in
/// between, s (agent-models §6.2): the law his legs run in `move_runners`. He takes each path
/// from where he is if there is room, and turns tight at the bag if not. `path`: the one he is
/// on now (`Runner::round`).
pub(super) fn run_time_rounding(
    s: f64,
    to: f64,
    v0: f64,
    v_max: f64,
    tau: f64,
    path: Option<RoundPath>,
) -> f64 {
    let mut run = Run {
        at: s,
        v: v0,
        t: 0.0,
        v_max,
        tau,
        path,
    };
    if v0 < 0.0 {
        // Stop first (as `runner_dist_from`), giving ground.
        run.t = -v0 / BRAKE;
        run.at -= v0 * v0 / (2.0 * BRAKE);
        run.v = 0.0;
        run.path = None;
    }
    run.v = run.v.min(v_max);
    for b in 1..=3u8 {
        let bs = b as f64 * BASE_L;
        if bs <= run.at + 1e-6 || bs >= to - 1e-6 {
            continue;
        }
        if run.path.is_none_or(|p| p.bag != b) {
            run.take_path_round(b);
        }
        run.go(bs, run.path.is_none_or(|p| p.bag != b));
    }
    run.go(to, false);
    run.t
}

/// A runner's run as [`run_time_rounding`] plays it.
struct Run {
    at: f64,
    v: f64,
    t: f64,
    v_max: f64,
    tau: f64,
    path: Option<RoundPath>,
}

impl Run {
    /// He takes the path round bag `b` as soon as he can (`Sim::path_round`).
    fn take_path_round(&mut self, b: u8) {
        let (bs, want) = (b as f64 * BASE_L, easy_radius(self.v_max));
        let Some(prev) = self.path else {
            if b == 1 && self.at < BOX_EXIT_M {
                self.go(BOX_EXIT_M, false);
            }
            self.path = RoundPath::from_line(b, self.at - bs, 0.0, want, self.v, self.v_max);
            return;
        };
        let u = |s: f64| s - (bs - BASE_L);
        let plan = |s: f64| prev.onto_next(u(s), want, self.v, self.v_max);
        if matches!(plan(self.at), Err(NoLeg::NotYet)) {
            // Still coming round the bag before: from where he heads right for it.
            let (mut lo, mut hi) = (self.at, bs - BASE_L + prev.out.arc / prev.out.lam());
            for _ in 0..30 {
                let mid = 0.5 * (lo + hi);
                if matches!(plan(mid), Err(NoLeg::NotYet)) {
                    lo = mid
                } else {
                    hi = mid
                }
            }
            self.go(hi, false);
        }
        self.path = prev
            .onto_next(u(self.at), want, self.v, self.v_max)
            .ok()
            .or(Some(prev));
    }

    /// Runs on to coordinate `to`, on his path if he has one, to the tight turn's speed there
    /// if `tight`. By the speed law where nothing holds him, else by his legs' own ticks.
    fn go(&mut self, to: f64, tight: bool) {
        while self.at < to {
            let lam = |at: f64, p: &Option<RoundPath>| {
                p.map_or(1.0, |p| p.lam(at - p.bag as f64 * BASE_L))
            };
            let l = lam(self.at, &self.path);
            let cap = |at: f64| {
                let path = self
                    .path
                    .map_or(f64::INFINITY, |p| p.cap(at - p.bag as f64 * BASE_L));
                if tight {
                    path.min(tight_cap(at - to))
                } else {
                    path
                }
            };
            // The bag of his path is a change of leg.
            let stop = self
                .path
                .map(|p| p.bag as f64 * BASE_L)
                .filter(|&bs| bs > self.at + 1e-9)
                .map_or(to, |bs| bs.min(to));
            let held = if tight {
                tight_turn_speed()
            } else {
                self.path.map_or(f64::INFINITY, |p| p.bag_speed())
            };
            if held >= self.v_max || cap(self.at).is_infinite() {
                let d = (stop - self.at) * l;
                let dt = runner_time_from(d, self.v, self.v_max, self.tau);
                self.v = bb_agents::running::accel_speed(dt, self.v, self.v_max, self.tau);
                (self.at, self.t) = (stop, self.t + dt);
                continue;
            }
            let mut nv = bb_agents::running::accel_speed(DT, self.v, self.v_max, self.tau);
            // Held to the turn from where the tick ends too, so that he never enters it faster.
            let most = cap(self.at).min(cap(self.at + nv * DT / l));
            if nv > most {
                nv = most.max(self.v - BRAKE * DT).min(nv);
            }
            let step = nv * DT / l;
            let part = ((to - self.at) / step).min(1.0);
            self.at = if part < 1.0 { to } else { self.at + step };
            self.t += DT * part;
            self.v = nv;
        }
    }
}

#[cfg(test)]
#[path = "tests/round_path_tests.rs"]
mod tests;
