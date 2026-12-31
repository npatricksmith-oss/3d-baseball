//! Wide throws to first, isolated from live play until the body model is
//! validated. The field is in sim axes translated so first is at the origin.
//! Times are seconds after the throw leaves the hand.
mod ruling;

use super::{
    POCKET, RIM, THROW_CATCH_Z, THROW_RELEASE_Z, glove_deflection, stretch_at_height,
    stretch_extent,
};
use crate::body::{Pose, Skeleton};
use crate::play::{FielderAttrs, base_pos};
use bb_math::{Vec3, m, units::DEG};
use bb_physics::ground::{BallPath, Field, batted_path_dt};
use bb_physics::throw::{THROW_DT, fly_throw, solve_throw, throw_frame, throw_state};
use bb_physics::{BallState, FlightEnv, Trajectory};

pub const POCKET_RADIUS: f64 = POCKET;
pub const RIM_RADIUS: f64 = RIM;
pub const BAG_TOP: f64 = 0.0762;
const HALF_BAG: f64 = 0.4572 / 2.0;
const SHOE_WIDTH: f64 = 0.105;
const RUNNER_SHOE: f64 = 0.28;
const THROW_DISTANCE: f64 = 36.0;
/// Pocket faces the thrower. Aim to receive just in front of the bag.
const RECEIVE_X: f64 = -0.40;
/// Estimated time between entering the pocket and control.
const CLOSE_S: f64 = 0.025;

/// Sweep a narrow slice of the game: one fair grounder, overhand throw
/// from across the diamond, no tag, no other runners or fielders.
#[derive(Clone, Copy, Debug)]
pub struct Trial {
    pub player: FielderAttrs,
    pub arm_scale: f64,
    /// Distance to the glove side of first at the plane of the bag, m.
    pub wide: f64,
    pub speed: f64,
    /// How far the read underestimates the throw on the glove side, m.
    pub read_error: f64,
    /// Remaining distance of the batter-runner's last approach at release.
    pub runner_distance: f64,
    pub runner_speed: f64,
}

impl Default for Trial {
    fn default() -> Self {
        Self {
            player: FielderAttrs {
                throws: bb_observe::Hand::Left,
                ..FielderAttrs::average(2)
            },
            arm_scale: 1.0,
            wide: 1.95,
            speed: 36.0,
            read_error: 0.0,
            runner_distance: 9.25,
            runner_speed: 8.2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Contact {
    Pocket,
    Rim,
    Miss,
}

#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub t: f64,
    pub pose: Pose,
    pub ball: Vec3,
    pub runner: Vec3,
    pub on_bag: bool,
    pub held: bool,
}

/// The non-visual result. Recording or sampling poses cannot affect it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Facts {
    pub contact: Contact,
    pub crossing: f64,
    pub pocket_error: f64,
    pub control: Option<f64>,
    pub leave: Option<f64>,
    pub back: Option<f64>,
    pub defender_touch: Option<f64>,
    pub runner_touch: f64,
    pub out: bool,
    /// Shortest distance from either sole to the bag when the glove closes.
    pub foot_gap: Option<f64>,
    /// Original stretch estimate at the crossing. Does not feed the play.
    pub within_stretch: bool,
}

pub struct Play {
    pub facts: Facts,
    motion: Motion,
    flight: Trajectory,
    loose: Option<BallPath>,
    runner: Approach,
}

// Experimental footwork timings [E]. Move one foot at a time. The first
// step reaches sideways, a shuffle brings the pivot foot off the bag, and
// the last step opens the stance again. Durations bound travel speeds.
const STEP_S: f64 = 0.40;
const SHUFFLE_S: f64 = 0.38;
const READY_S: f64 = 0.06;

fn ease(x: f64) -> f64 {
    let u = x.clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

fn step_sole(a: Vec3, b: Vec3, u: f64) -> Vec3 {
    if u <= 0.0 || a == b {
        return a;
    }
    if u >= 1.0 {
        return b;
    }
    // Lift first, clear the side of the raised bag, then put the sole down.
    let mut p = a.lerp(b, ease((u - 0.12) / 0.76));
    let high = a.z.max(b.z) + 0.10;
    p.z = if u < 0.5 {
        a.z + (high - a.z) * ease(2.0 * u)
    } else {
        b.z + (high - b.z) * ease(2.0 - 2.0 * u)
    };
    p
}

// Both shoes are aligned to the sides of the diamond. The runner points
// toward first, the receiver toward the throw and his glove side.
fn bag_gap(p: Vec3, length: f64, along_home: bool) -> f64 {
    let (a, b) = if along_home {
        (length, SHOE_WIDTH)
    } else {
        (SHOE_WIDTH, length)
    };
    let k = core::f64::consts::FRAC_1_SQRT_2;
    Vec3::new(
        ((p.x + p.y).abs() * k - (HALF_BAG + 0.5 * a)).max(0.0),
        ((p.y - p.x).abs() * k - (HALF_BAG + 0.5 * b)).max(0.0),
        (p.z - BAG_TOP).max(0.0),
    )
    .norm()
}

struct Motion {
    body: Skeleton,
    target: Vec3,
    // Reachable pocket positions after the first plant, shuffle and final step.
    reach: [Vec3; 3],
    reaction: f64,
    /// Lateral displacement of the pivot foot after the first step.
    shuffle: f64,
    /// Start the return only after control has been established.
    recover: Option<f64>,
}

impl Motion {
    fn new(body: Skeleton, target: Vec3, reaction: f64) -> Option<Self> {
        let mut motion = Self {
            body,
            target,
            reach: [target; 3],
            reaction,
            shuffle: 0.0,
            recover: None,
        };
        // First try a full plant with the observed throw. If the pocket is
        // short, take a shuffle. No actual flight or runner time is available.
        motion.reach[0] = motion.pose(reaction + STEP_S)?.pocket;
        let short = (target - motion.reach[0]).dot(body.lateral());
        if short > POCKET {
            motion.shuffle = (short + 0.12).clamp(0.35 * body.height(), 0.56 * body.height());
            let gathered = reaction + STEP_S + SHUFFLE_S;
            motion.reach[1] = motion.pose(gathered)?.pocket;
            motion.reach[2] = motion.pose(gathered + STEP_S)?.pocket;
        }
        Some(motion)
    }

    fn pose(&self, t: f64) -> Option<Pose> {
        let h = self.body.height();
        let y = self.body.lateral();
        let time = self.recover.map_or(t, |start| {
            if t <= start {
                t
            } else {
                (start - self.reaction).min(2.0 * STEP_S + SHUFFLE_S) + self.reaction - (t - start)
            }
        }) - self.reaction;
        let reach = |d: f64| ((self.target.dot(y) - d - 0.34 * h) / (0.65 * h)).clamp(0.0, 1.0);
        // Keep the inside of the bag for the pivot and the outside for the runner.
        let pivot = -Vec3::X * 0.145 + y * 0.10;
        let rear0 = pivot + Vec3::Z * BAG_TOP;
        let lead = |d| y * (d + h * (0.29 + 0.45 * reach(d))) - Vec3::X * 0.19;
        let lead0 = y * (0.29 * h) - Vec3::X * 0.19;
        let a = time / STEP_S;
        let b = (time - STEP_S) / SHUFFLE_S;
        let c = (time - STEP_S - SHUFFLE_S) / STEP_S;
        let (rear, lead_foot) = if self.shuffle == 0.0 || b <= 0.0 {
            (rear0, step_sole(lead0, lead(0.0), a))
        } else {
            let rear = step_sole(rear0, pivot + y * self.shuffle, b);
            (rear, step_sole(lead(0.0), lead(self.shuffle), c))
        };
        let lean = 30.0 * DEG * ease(a) * reach(self.shuffle * ease(c));
        let ready = y * (0.28 * h) + Vec3::new(-0.46, 0.0, 0.69 * h);
        // Aim for the reachable pocket at each plant. Aiming immediately
        // at a distant target would snap the elbow straight in mid-step.
        let [first, gathered, last] = self.reach;
        let aim = if self.shuffle == 0.0 || b <= 0.0 {
            ready.lerp(first, ease(a))
        } else if c <= 0.0 {
            first.lerp(gathered, ease(b))
        } else {
            gathered.lerp(last, ease(c))
        };
        self.body.receive(rear, lead_foot, lean, aim)
    }

    fn gap(&self, pose: &Pose) -> f64 {
        let along = self.body.lateral().y < 0.0;
        [pose.throwing.sole, pose.receiving.sole]
            .into_iter()
            .map(|p| bag_gap(p, self.body.sole_length(), along))
            .fold(f64::INFINITY, f64::min)
    }

    fn on_bag(&self, pose: &Pose) -> bool {
        self.gap(pose) == 0.0
    }
}

struct Approach {
    distance: f64,
    speed: f64,
}

impl Approach {
    /// A single reaching stride, not a second full skeleton. The shoe
    /// descends onto the outside half of the bag, plants, then lifts.
    fn shoe(&self, t: f64) -> Vec3 {
        let dt = t - self.distance / self.speed;
        let axis = (Vec3::X + Vec3::Y).normalized();
        let across = (Vec3::X - Vec3::Y).normalized();
        let moving = if dt < 0.0 { dt } else { (dt - 0.085).max(0.0) };
        let along = self.speed * moving * ease(moving.abs() / 0.09);
        let lift = 0.14 * ease(moving.abs() / 0.085);
        axis * along + across * 0.13 + Vec3::Z * (BAG_TOP + lift)
    }
}

/// Refine a bracketed crossing without rounding the race to a frame or
/// to a 10 ms throw integration step.
fn first_true(mut lo: f64, mut hi: f64, test: impl Fn(f64) -> bool) -> f64 {
    for _ in 0..36 {
        let mid = 0.5 * (lo + hi);
        if test(mid) {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    hi
}

impl Trial {
    /// The lab models chest-high throws reaching the plane of first on
    /// the fly. Reject inputs outside the supported exercise.
    pub fn run(self) -> Option<Play> {
        let body = Skeleton::new(self.player.height, self.arm_scale, self.player.throws)?;
        if !(0.0..=5.0).contains(&self.wide)
            || !(20.0..=42.0).contains(&self.speed)
            || !(-0.5..=0.5).contains(&self.read_error)
            || !(0.1..=0.65).contains(&self.player.reaction)
            || !(4.0..=11.0).contains(&self.runner_speed)
            || !(0.5..=4.0).contains(&(self.runner_distance / self.runner_speed))
        {
            return None;
        }
        let env = FlightEnv::default_env();
        let from = Vec3::new(-THROW_DISTANCE, 0.0, THROW_RELEASE_Z);
        let line = Vec3::X * THROW_DISTANCE + body.lateral() * self.wide;
        let launch = solve_throw(
            &throw_frame(&env, line),
            from.z,
            THROW_CATCH_Z,
            line.norm(),
            self.speed,
        )?;
        let state = throw_state(from, line, self.speed, launch.elev);
        let flight = fly_throw(&env, state, 0.0, 5.0);

        // One look after reaction. Extrapolate from a perceived sample,
        // never from the future knots of the true trajectory.
        let read = self.player.reaction;
        let (r, v) = flight.at(read);
        let seen = BallState {
            r: r - body.lateral() * self.read_error,
            v,
            w: state.w,
        };
        let predicted = fly_throw(&env, seen, read, 5.0);
        let arrival = first_true(read, predicted.last().t, |t| {
            predicted.at(t).0.x >= RECEIVE_X
        });
        let mut motion = Motion::new(body, predicted.at(arrival).0, read)?;

        // The receiving face is perpendicular to X for this cross-diamond
        // drill. The ball crosses it once. Score the transverse offset in
        // that plane, including motion of the pocket between flight knots.
        let crossing = first_true(read, flight.last().t, |t| {
            motion
                .pose(t)
                .is_some_and(|p| flight.at(t).0.x >= p.pocket.x)
        });
        let pose = motion.pose(crossing)?;
        let (p, v) = flight.at(crossing);
        if (p.x - pose.pocket.x).abs() > 1e-6 {
            return None;
        }
        let pocket_error = (p - pose.pocket).norm();
        let contact = if pocket_error <= POCKET {
            Contact::Pocket
        } else if pocket_error <= RIM {
            Contact::Rim
        } else {
            Contact::Miss
        };
        let control = (contact == Contact::Pocket).then_some(crossing + CLOSE_S);
        if let Some(t) = control {
            motion.recover = Some(t + READY_S);
        }
        // Follow loose balls over the real infield through the runner's
        // touch. Keep the original release on a miss, including its spin.
        let loose = if contact == Contact::Pocket {
            None
        } else {
            let (mut free, start) = if contact == Contact::Rim {
                // Resolve the live game's rim collision in the moving glove's
                // frame. Its error axes are transverse to the incoming ball.
                let glove_v = (pose.pocket - motion.pose(crossing - 1e-5)?.pocket) / 1e-5;
                let relative = v - glove_v;
                let along = relative.normalized();
                let level = Vec3::Z.cross(along).normalized();
                let error = pose.pocket - p;
                let deflected = glove_deflection(
                    relative,
                    error.dot(level),
                    error.dot(along.cross(level)),
                    pocket_error,
                );
                (
                    BallState {
                        r: p,
                        v: glove_v + deflected,
                        w: state.w,
                    },
                    crossing,
                )
            } else {
                (state, 0.0)
            };
            free.r += base_pos(1);
            Some(batted_path_dt(
                &env,
                &Field::default(),
                free,
                start,
                THROW_DT,
                |_, _| (0.0, 0.0),
            ))
        };
        let runner = Approach {
            distance: self.runner_distance,
            speed: self.runner_speed,
        };
        // The sole is strictly above the top until the start of the plant.
        let runner_touch = runner.distance / runner.speed;
        if bag_gap(runner.shoe(runner_touch), RUNNER_SHOE, true) > 0.0 {
            return None;
        }
        let (leave, back) = motion.bag_contacts()?;
        let foot_gap = match control {
            Some(t) => Some(motion.gap(&motion.pose(t)?)),
            None => None,
        };
        let defender_touch = control.and_then(|t| {
            if foot_gap == Some(0.0) {
                Some(t)
            } else {
                back.filter(|at| *at >= t)
            }
        });
        let out = ruling::force_out(runner_touch, defender_touch);
        let facts = Facts {
            contact,
            crossing,
            pocket_error,
            control,
            leave,
            back,
            defender_touch,
            runner_touch,
            out,
            within_stretch: m::hypot(p.x, p.y)
                <= stretch_at_height(stretch_extent(crossing - read), p.z),
            foot_gap,
        };
        Some(Play {
            facts,
            motion,
            flight,
            loose,
            runner,
        })
    }
}

impl Motion {
    /// Find actual sole contact changes. This drill has one pivot-foot
    /// step away and at most one return. The foot stays up for a full
    /// shuffle, much longer than the bracketing interval.
    fn bag_contacts(&self) -> Option<(Option<f64>, Option<f64>)> {
        let mut leave = None;
        let mut back = None;
        let mut on = true;
        let end = self.recover.unwrap_or(self.reaction) + 2.0 * STEP_S + SHUFFLE_S;
        let mut t = 0.0;
        while t <= end {
            let next = self.on_bag(&self.pose(t)?);
            if next != on {
                let at = first_true(t - 0.005, t, |s| {
                    self.pose(s).is_some_and(|p| self.on_bag(&p) == next)
                });
                if next {
                    back = Some(at);
                } else {
                    leave = Some(at);
                }
                on = next;
            }
            t += 0.005;
        }
        Some((leave, back))
    }
}

impl Play {
    /// Include both arrivals, even when the ball gets past the glove.
    pub fn end(&self) -> f64 {
        let last = self
            .facts
            .back
            .or(self.facts.control)
            .unwrap_or(self.facts.crossing);
        self.facts.runner_touch.max(last) + 0.17
    }

    /// Deterministic, seekable sample. No inputs from the score or the ruling.
    pub fn frame(&self, t: f64) -> Option<Frame> {
        if !(0.0..=self.end()).contains(&t) {
            return None;
        }
        let pose = self.motion.pose(t)?;
        let on_bag = self.motion.on_bag(&pose);
        let held = self.facts.control.is_some_and(|c| t >= c);
        let ball = if t < self.facts.crossing {
            self.flight.at(t).0
        } else if let Some(loose) = &self.loose {
            loose.at(t).0 - base_pos(1)
        } else {
            // From first pocket contact the retained ball settles in the
            // glove. Only the end of that interval counts as control.
            let entry = self.facts.crossing;
            let offset = self.flight.at(entry).0 - self.motion.pose(entry)?.pocket;
            pose.pocket + offset * (1.0 - ease((t - entry) / CLOSE_S))
        };
        Some(Frame {
            t,
            pose,
            ball,
            runner: self.runner.shoe(t),
            on_bag,
            held,
        })
    }
}

#[cfg(test)]
mod tests;
