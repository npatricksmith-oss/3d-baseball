//! Wide throws to first, isolated from live play until the body model is
//! validated. The field is in sim axes translated so first is at the origin.
//! Times are seconds after the throw leaves the hand.
pub(super) mod ball_body;
mod footwork;
pub(super) mod glove;
pub(super) mod impact;
mod ruling;
mod runner;
mod tag;

use footwork::Motion;
pub use footwork::{Read, Support};
use glove::Glove;
use runner::Approach;

use super::{POCKET, RIM, THROW_CATCH_Z, THROW_RELEASE_Z, stretch_at_height, stretch_extent};
use crate::body::{Pose, Skeleton};
use crate::play::{FielderAttrs, base_pos};
use bb_math::{Vec3, m};
use bb_physics::ground::{
    BallPath, Field, WallContact, batted_path_dt, over_the_wall, wall_contact,
};
use bb_physics::throw::{THROW_DT, fly_throw, solve_throw, throw_frame, throw_state};
use bb_physics::{BallState, FlightEnv, Trajectory};

pub const POCKET_RADIUS: f64 = POCKET;
pub const RIM_RADIUS: f64 = RIM;
pub use crate::body::BAG_TOP;
use crate::body::geometry::{HALF_BAG, SHOE_WIDTH};

const THROW_DISTANCE: f64 = 36.0;
/// Reference plane for judging how wide a throw is, before stepping.
const RECEIVE_X: f64 = -0.40;
/// Estimated time between entering the pocket and control.
pub const CLOSE_S: f64 = 0.025;

/// Both ready positions precede the read. A receiver who sets a foot
/// early can stride directly, but has already chosen his pivot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Setup {
    Straddle,
    OnBag,
}

/// Sweep a narrow slice of the game: one fair grounder, overhand throw
/// from across the diamond, one receiver and one batter-runner.
#[derive(Clone, Copy, Debug)]
pub struct Trial {
    pub setup: Setup,
    pub player: FielderAttrs,
    pub arm_scale: f64,
    /// Distance to the glove side of first at the plane of the bag, m.
    pub wide: f64,
    pub speed: f64,
    /// How far the read underestimates the throw on the glove side, m.
    pub read_error: f64,
    /// Presentation error in radians toward the glove side. The hand still
    /// has to turn the opening and stay within the wrist's range.
    pub glove_angle: f64,
    /// Remaining distance of the batter-runner's last approach at release.
    pub runner_distance: f64,
    pub runner_speed: f64,
    pub runner_height: f64,
    pub runner_mass: f64,
    pub fielder_mass: f64,
    /// Extra distance toward foul territory on the approach, in metres.
    pub runner_lane: f64,
    /// Disable the safety read only for intentional collision comparisons.
    pub protect_lane: bool,
}

impl Default for Trial {
    fn default() -> Self {
        Self {
            setup: Setup::Straddle,
            player: FielderAttrs {
                throws: bb_observe::Hand::Left,
                ..FielderAttrs::average(2)
            },
            arm_scale: 1.0,
            wide: 1.95,
            speed: 36.0,
            read_error: 0.0,
            glove_angle: 0.0,
            runner_distance: 9.25,
            runner_speed: 8.2,
            runner_height: 1.89,
            runner_mass: 85.,
            fielder_mass: 92.,
            runner_lane: 0.46,
            protect_lane: true,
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
    pub glove_normal: Vec3,
    pub support: Support,
    pub ball: Vec3,
    pub runner: Vec3,
    pub runner_pose: Pose,
    pub runner_phase: &'static str,
    pub runner_left_planted: bool,
    pub runner_right_planted: bool,
    /// Additional trunk deflections in radians.
    pub runner_lean: f64,
    pub fielder_lean: f64,
    pub on_bag: bool,
    pub held: bool,
}

/// The non-visual result. Recording or sampling poses cannot affect it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Facts {
    pub read: Read,
    pub break_time: Option<f64>,
    pub swipe: Option<f64>,
    pub tag: Option<f64>,
    pub tag_point: Option<Vec3>,
    pub contact: Contact,
    /// Body part that intercepted the incoming ball, if any.
    pub ball_part: Option<&'static str>,
    pub crossing: f64,
    pub pocket_error: f64,
    pub control: Option<f64>,
    pub leave: Option<f64>,
    pub back: Option<f64>,
    pub defender_touch: Option<f64>,
    /// First player contact on the approach, in the same frame as the joints.
    pub runner_contact: Option<f64>,
    pub runner_contact_point: Option<Vec3>,
    pub contact_normal: Option<Vec3>,
    pub contact_kind: Option<&'static str>,
    pub impulse: Option<f64>,
    pub runner_recovery: Option<f64>,
    pub fielder_recovery: Option<f64>,
    pub runner_touch: f64,
    pub out: bool,
    /// Shortest distance from either sole to the bag when the glove closes.
    pub foot_gap: Option<f64>,
    /// Original stretch estimate at the crossing. Does not feed the play.
    pub within_stretch: bool,
}

/// End of the uncontested flight. A runner can intercept the ball before
/// a possible catch, or deflect an otherwise clean miss past the glove.
struct Reception {
    crossing: f64,
    pocket_error: f64,
    contact: Contact,
    control: Option<f64>,
    block: Option<ball_body::Block>,
}

impl Reception {
    fn find(
        glove: &Glove,
        flight: &Trajectory,
        motion: &Motion,
        runner: &Approach,
    ) -> Option<Self> {
        let (crossing, pocket_error, contact) = glove.crossing(motion, flight)?;
        let until = if contact == Contact::Miss {
            flight.last().t
        } else {
            crossing
        };
        if let Some(block) = ball_body::intersect(runner, flight, until) {
            let gap = (flight.at(block.at).0 - motion.pose(block.at)?.pocket).norm();
            return Some(Self {
                crossing: block.at,
                pocket_error: gap,
                contact: Contact::Miss,
                control: None,
                block: Some(block),
            });
        }
        let control = (contact == Contact::Pocket).then_some(crossing + CLOSE_S);
        Some(Self {
            crossing,
            pocket_error,
            contact,
            control,
            block: None,
        })
    }
}

pub struct Play {
    pub facts: Facts,
    motion: Motion,
    glove: Glove,
    flight: Trajectory,
    rebounds: Vec<(f64, Trajectory)>,
    loose: Option<BallPath>,
    runner: Approach,
}

fn ease(x: f64) -> f64 {
    let u = x.clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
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
    fn receiver(&self) -> Result<Skeleton, &'static str> {
        if !(0.1..=0.65).contains(&self.player.reaction) {
            return Err("read time outside drill");
        }
        if !(50.0..=150.0).contains(&self.runner_mass)
            || !(50.0..=150.0).contains(&self.fielder_mass)
        {
            return Err("mass outside drill");
        }
        if !(0.0..=0.55).contains(&self.runner_lane)
            || !(4.0..=11.0).contains(&self.runner_speed)
            || !(0.5..=4.0).contains(&(self.runner_distance / self.runner_speed))
        {
            return Err("runner approach outside drill");
        }
        Skeleton::new(self.player.height, self.arm_scale, self.player.throws)
            .ok_or("receiver dimensions outside drill")
    }

    /// The lab models chest-high throws reaching the plane of first on
    /// the fly. Reject inputs outside the supported exercise.
    pub fn run(self) -> Option<Play> {
        let body = self.receiver().ok()?;
        if !(0.0..=5.0).contains(&self.wide)
            || !(20.0..=42.0).contains(&self.speed)
            || !(-0.5..=0.5).contains(&self.read_error)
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
        self.resolve(&env, &Field::default(), body, flight, predicted)
    }

    /// Compare a set receiver's attempt against an actual throw. Both the
    /// released flight and his observation use sim axes relative to first.
    /// Times start at release and `player.reaction` is the time of `seen`.
    /// The lab's aim, speed and read error play no part in this attempt.
    ///
    /// The supplied flight must cover the uninterrupted throw to its first
    /// ground or wall contact (the stop codes of `fly_throw_in`). Unsupported
    /// plays are exclusions from the comparison, never recorded as misses.
    pub fn run_with_flight(
        self,
        env: &FlightEnv,
        field: &Field,
        flight: Trajectory,
        seen: BallState,
    ) -> Result<Play, &'static str> {
        let body = self.receiver()?;
        let read = self.player.reaction;
        let finite = |s: BallState| [s.r, s.v, s.w].iter().all(|v| v.norm_sq().is_finite());
        if flight.knots.len() < 2
            || flight.first().t != 0.
            || flight
                .knots
                .iter()
                .any(|k| !k.t.is_finite() || !finite(k.s))
            || flight.knots.windows(2).any(|pair| pair[1].t <= pair[0].t)
        {
            return Err("invalid flight");
        }
        // The stance faces -X. Oblique throws work provided the ball
        // advances through the receiving plane before it hits the ground.
        if flight.knots.iter().any(|k| k.s.v.x <= 0.) {
            return Err("unsupported throw direction");
        }
        if flight.last().s.r.x < 0. {
            return Err(match flight.stop {
                Some(0) => "short hop",
                _ => "flight ends before first",
            });
        }
        if read >= flight.last().t || flight.at(read).0.x >= RECEIVE_X {
            return Err("late look");
        }
        if !finite(seen) || seen.v.x <= 0. || seen.r.x >= RECEIVE_X || seen.r.z <= env.ball.radius {
            return Err("unsupported observation");
        }
        let predicted = fly_throw(env, seen, read, 5.0);
        if predicted.last().s.r.x < 0. {
            return Err("read falls short");
        }
        // A small cross-body adjustment is possible on a straight throw.
        // Beyond half a bag on his throwing side he needs a backhand [E].
        // Only his read determines the attempted route. A ball that actually
        // passes farther to that side can still get by him.
        let at = first_true(read, predicted.last().t, |t| {
            predicted.at(t).0.x >= RECEIVE_X
        });
        if predicted.at(at).0.dot(body.lateral()) < -HALF_BAG {
            return Err("backhand read");
        }
        self.resolve(env, field, body, flight, predicted)
            .ok_or("unsupported motion")
    }

    fn resolve(
        self,
        env: &FlightEnv,
        field: &Field,
        body: Skeleton,
        flight: Trajectory,
        predicted: Trajectory,
    ) -> Option<Play> {
        let read = self.player.reaction;
        let arrival = footwork::arrival(&body, &predicted, read, self.setup)?;
        let mut runner = Approach::new(&self)?;
        let (mut motion, arrival) = Motion::choose(body, &self, &predicted, arrival, &runner)?;
        let incoming = predicted.at(arrival).1;
        let glove = Glove::new(body, read, incoming, self.glove_angle)?;

        // Find the first shared instant on the unimpeded paths. If that
        // precedes the ball, both bodies react before testing the glove
        // again. A later collision can only affect the remaining steps.

        let mut reception = Reception::find(&glove, &flight, &motion, &runner)?;
        if motion.line.is_some() {
            motion.swipe_back(reception.control, &self.player, &runner)?;
        } else {
            motion.finish(reception.crossing, reception.control, &self.player)?;
        }
        motion.glove_contact = tag::Touch::find(&motion, &runner, reception.control);
        let hit = impact::Hit::find(&motion, &runner, [self.runner_mass, self.fielder_mass])?;
        if let Some(h) = hit {
            motion.glove_contact = None;
            motion.check(h.fielder, &self.player)?;
            runner.react(h, &motion);
            if h.at < reception.crossing
                || (reception.contact == Contact::Miss && reception.block.is_none())
            {
                reception = Reception::find(&glove, &flight, &motion, &runner)?;
            }
            motion.glove_contact = tag::Touch::find(&motion, &runner, reception.control);
        }
        let Reception {
            crossing,
            pocket_error,
            contact,
            control,
            block,
        } = reception;
        let (p, v) = flight.at(crossing);
        // A clean miss leaves the entire supplied flight intact. Start the
        // loose path at its end, or at the first real change of velocity.
        let mut rebounds = Vec::new();
        let loose = if contact == Contact::Pocket {
            None
        } else if contact == Contact::Miss && block.is_none() {
            let end = flight.last();
            Some(loose_path(env, field, end.s, end.t, flight.stop == Some(1)))
        } else {
            let mut start = crossing;
            let mut free = BallState {
                r: p,
                v: match block {
                    Some(b) => b.velocity,
                    None => glove.deflect(&motion, crossing, p, v)?,
                },
                w: spin_at(env, &flight, crossing),
            };
            if block.is_some() {
                // Follow the next adjacent surfaces for up to 100 ms. Use
                // a separate flight on each side of a velocity discontinuity.
                for _ in 0..4 {
                    let arc = fly_throw(env, free, start, (crossing + 0.10 - start).max(0.));
                    let Some(next) = ball_body::rebound(&runner, &arc) else {
                        break;
                    };
                    start = next.at;
                    free.r = arc.at(start).0;
                    free.v = next.velocity;
                    free.w = spin_at(env, &arc, start);
                    rebounds.push((start, arc));
                }
            }
            Some(loose_path(env, field, free, start, false))
        };
        let runner_touch = runner.touch();
        if bag_gap(
            runner.pose(runner_touch)?.receiving.sole,
            runner.body.sole_length(),
            true,
        ) > 0.0
        {
            return None;
        }
        let (tap, leave, back) = motion.bag_contacts();
        let foot_gap = match control {
            Some(t) => Some(motion.gap(&motion.pose(t)?)),
            None => None,
        };
        let defender_touch = control.and_then(|t| {
            if foot_gap == Some(0.0) {
                Some(t)
            } else {
                tap.into_iter().chain(back).find(|at| *at >= t)
            }
        });
        let tag = motion.glove_contact.as_ref().map(|hit| (hit.at, hit.point));
        let out = ruling::force_out(runner_touch, defender_touch)
            || ruling::tag_out(runner_touch, tag.map(|t| t.0));
        let facts = Facts {
            read: motion.read,
            break_time: motion.line,
            swipe: motion.swipe,
            tag: tag.map(|t| t.0),
            tag_point: tag.map(|t| t.1),
            contact,
            ball_part: block.map(|b| b.part),
            crossing,
            pocket_error,
            control,
            leave,
            back,
            defender_touch,
            runner_contact: hit.map(|h| h.at),
            runner_contact_point: hit.map(|h| h.point),
            contact_normal: hit.map(|h| h.normal),
            contact_kind: hit.map(|h| h.kind),
            impulse: hit.map(|h| h.impulse),
            runner_recovery: runner.recovery(),
            fielder_recovery: hit.map(|h| h.fielder.recovered().max(motion.end())),
            runner_touch,
            out,
            within_stretch: m::hypot(p.x, p.y)
                <= stretch_at_height(stretch_extent(crossing - read), p.z),
            foot_gap,
        };
        Some(Play {
            facts,
            motion,
            glove,
            flight,
            rebounds,
            loose,
            runner,
        })
    }
}

/// The flight interpolant returns position and velocity. Take spin from
/// the latest knot with the same fractional step as a flight event.
fn spin_at(env: &FlightEnv, flight: &Trajectory, t: f64) -> Vec3 {
    let i = flight.knots.partition_point(|k| k.t <= t);
    let k = flight.knots[i - 1];
    env.step(&k.s, t - k.t).w
}

fn loose_path(env: &FlightEnv, field: &Field, mut free: BallState, t: f64, wall: bool) -> BallPath {
    free.r += base_pos(1);
    if wall {
        match wall_contact(field, free, &env.ball).0 {
            WallContact::Carom(after) => free = after,
            WallContact::Out => return over_the_wall(env, field, free, t),
        }
    }
    batted_path_dt(env, field, free, t, THROW_DT, |_, _| (0.0, 0.0))
}

impl Play {
    /// Diagnostic only. Half the horizontal distance from release to
    /// the receiving plane, including the actual deceleration of the ball.
    pub fn halfway(&self) -> f64 {
        let release = self.flight.first().s.r;
        let to_glove = (self.flight.at(self.facts.crossing).0 - release).reject(Vec3::Z);
        first_true(0.0, self.facts.crossing, |t| {
            (self.flight.at(t).0 - release).dot(to_glove) >= to_glove.norm_sq() * 0.5
        })
    }

    /// Physical milestones for inspection. Omit steps beyond the recording.
    pub fn footwork_events(&self) -> impl Iterator<Item = (f64, &'static str)> + '_ {
        self.motion.events().filter(|(t, _)| *t <= self.end())
    }

    pub fn runner_events(&self) -> impl Iterator<Item = (f64, &'static str)> + '_ {
        self.runner.milestones().filter(|(t, _)| *t <= self.end())
    }

    /// Retain the exact times of any further bounces off the runner.
    pub fn rebound_times(&self) -> impl Iterator<Item = f64> + '_ {
        self.rebounds.iter().map(|(at, _)| *at)
    }

    /// Include both arrivals, even when the ball gets past the glove.
    pub fn end(&self) -> f64 {
        let last = self
            .facts
            .crossing
            .max(self.facts.control.unwrap_or_default())
            .max(self.facts.back.unwrap_or_default());
        self.facts
            .runner_touch
            .max(last)
            .max(self.motion.end())
            .max(self.facts.runner_recovery.unwrap_or_default())
            .max(self.facts.fielder_recovery.unwrap_or_default())
            + 0.17
    }

    /// Deterministic, seekable sample. No inputs from the score or the ruling.
    pub fn frame(&self, t: f64) -> Option<Frame> {
        if !(0.0..=self.end()).contains(&t) {
            return None;
        }
        let pose = self.motion.pose(t)?;
        let on_bag = self.motion.on_bag(&pose);
        let held = self.facts.control.is_some_and(|c| t >= c);
        let untouched = self.facts.contact == Contact::Miss && self.facts.ball_part.is_none();
        let ball = if t <= self.facts.crossing || (untouched && t <= self.flight.last().t) {
            self.flight.at(t).0
        } else if let Some((_, arc)) = self.rebounds.iter().find(|(end, _)| t < *end) {
            arc.at(t).0
        } else if let Some(loose) = &self.loose {
            loose.at(t).0 - base_pos(1)
        } else {
            // From first pocket contact the retained ball settles in the
            // glove. Only the end of that interval counts as control.
            let entry = self.facts.crossing;
            let offset = self.flight.at(entry).0 - self.motion.pose(entry)?.pocket;
            pose.pocket + offset * (1.0 - ease((t - entry) / CLOSE_S))
        };
        let runner_pose = self.runner.pose(t)?;
        Some(Frame {
            t,
            pose,
            glove_normal: self.glove.normal(&pose, t),
            support: self.motion.support(t),
            ball,
            runner: runner_pose.receiving.sole,
            runner_pose,
            runner_phase: self.runner.phase(t, &runner_pose),
            runner_left_planted: self.runner.planted(runner_pose.receiving.sole),
            runner_right_planted: self.runner.planted(runner_pose.throwing.sole),
            runner_lean: self.runner.lean(t).norm(),
            fielder_lean: self.motion.response.map_or(0., |r| r.lean(t).norm()),
            on_bag,
            held,
        })
    }
}

#[cfg(test)]
mod tests;
