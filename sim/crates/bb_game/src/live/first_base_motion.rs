//! The first baseman and batter-runner in the live tick. Positions are in
//! field axes, metres relative to first. Times are seconds on the pitch clock.
//! Only the history is optional. Neither player sees the recorded ball.
pub mod playback;
mod run_through;
mod traffic;

use super::{
    Fielder, Role, Sim, Take,
    bag_throw::{self, BagRead},
    base_pos, glove_placement, glove_sigma_mult,
};
pub use crate::body::receiver::Aim;
use crate::body::{
    Pose, Skeleton,
    geometry::{self, GloveKind},
    locomotion::{Locomotion, Stance},
    receiver::{Jump, Reach},
};
use bb_math::{Vec3, units::G};
use bb_observe::Hand;
use bb_rules::AgentId;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Profile {
    pub id: AgentId,
    pub player_id: Option<u32>,
    pub height: f64,
    pub mass: f64,
    pub arm_scale: f64,
    pub throws: Hand,
    /// The glove he wears in the field. None for a runner.
    pub glove: Option<GloveKind>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// One-based among all releases this play.
    pub ordinal: usize,
    /// The player's weighted estimate at the bag, before motor error.
    pub estimate: Vec3,
    pub aim: Aim,
    pub seconds_to_mitt: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub t: f64,
    pub receiver_root: Vec3,
    pub receiver_velocity: Vec3,
    pub runner_root: Vec3,
    pub runner_velocity: Vec3,
    pub receiver: Stance,
    pub runner: Stance,
    /// A failed solve supplies no evidence of glove contact.
    pub receiver_pose: Option<Pose>,
    pub glove_normal: Option<Vec3>,
    /// From the heel of the glove toward its fingertips.
    pub glove_fingers: Option<Vec3>,
    pub runner_pose: Pose,
    /// A new observation at t, available for the next interval.
    pub look: Option<Look>,
    /// The observation driving the movement ending at t.
    pub steering: Option<Look>,
    pub ball: Vec3,
    /// Possession can start only after closure. A ball in a closing mitt is still unsecured.
    pub held: bool,
    pub in_pocket: bool,
    /// Which release the free ball belongs to while a throw is in flight.
    pub airborne_throw: Option<usize>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    pub race: Option<super::first_base_race::Evidence>,
    pub geometry_version: u16,
    pub ball_radius: f64,
    pub origin: Vec3,
    pub receiver: Profile,
    pub runner: Profile,
    pub ticks: usize,
    pub reads: usize,
    pub missing_poses: usize,
    pub last: Option<Frame>,
    /// Empty with recording off.
    pub frames: Vec<Frame>,
    /// Recorded flight knots in world space. Never read by a player or the rules.
    pub(super) flight: Vec<bb_physics::Knot>,
}

#[derive(Clone)]
pub(super) struct Pair {
    pub(super) track: Box<Track>,
    fielder: Locomotion,
    runner: Locomotion,
    lane: Option<run_through::Lane>,
    saw_runner: Option<f64>,
    traffic: traffic::Traffic,
    run_through: Option<run_through::Finish>,
    body: Skeleton,
    reach: Reach,
    pub(super) jump: Option<Jump>,
    seed: u64,
    play: u32,
    placement: Option<(usize, (f64, f64))>,
    pending: Option<Look>,
    steering: Option<Look>,
}

// A braking step can leave a rounding residue after subtracting
// the last velocity increment. Even a slow shuffle is still movement.
fn at_rest(v: Vec3) -> bool {
    v.norm_sq() < 1e-20
}

/// Set up on the infield edge for an ordinary throw. When the read
/// requires a lateral shuffle, spend the step on that correction
/// instead of also pulling him forward into the flight. A throw
/// overhead needs room to set both feet under the ball [E].
fn receive_spot(body: &Skeleton, estimate: Vec3, facing: Vec3, h: f64) -> (Vec3, f64) {
    let (lateral, depth) = body.receive_plan(estimate, facing);
    let reach = 0.29 * h; // maximum horizontal excursion of the pivot
    let shift = (1. - lateral.norm() / reach).max(0.);
    let rise = ((h - estimate.z) / (0.25 * h)).clamp(0., 1.);
    let ready = Vec3::Z.cross(geometry::BAG_AXIS) * (geometry::HALF_BAG * shift * rise);
    if ready == Vec3::ZERO {
        return (lateral, depth);
    }
    let (step, depth) = body.receive_plan(estimate - ready, facing);
    (ready + step, depth)
}

/// Choose a point on the *perceived* line. On a ball in the dirt
/// compare a long reach in front of the bounce with a shorter pick on
/// the rise. Prefer the air ball when the full opening fits above the
/// ground. The wrist and arm still have to get there in time.
fn pick_target(
    read: BagRead,
    toward: Vec3,
    offset: f64,
    height: f64,
    depth: f64,
) -> (Vec3, Vec3, f64) {
    let speed = (-read.velocity.dot(toward)).max(1.);
    let incoming = |ahead: f64| {
        let time = ahead / speed;
        let point = read.side + Vec3::Z * read.z - read.velocity * time;
        (
            point,
            -read.velocity.normalized(),
            read.seconds_to_bag - time,
        )
    };
    let (mut point, face, time) = if let Some((landing, up)) = read.bounce {
        let at = landing.dot(toward);
        // The longer reach goes out in front of the lead knee. The
        // shorter one keeps the hand under the bent shoulder [E].
        let long = (offset + 0.39 * height).max(0.);
        // On a clear rising hop keep reaching out in front of the
        // knee. Shorten only if the predicted rebound has not climbed
        // high enough to get the whole rim off the dirt.
        let rise_speed = up.z.max(0.);
        let rise = (2. * G * (geometry::RIM - landing.z).max(0.)).min(rise_speed * rise_speed);
        let wait = (rise_speed - bb_math::m::sqrt(rise_speed * rise_speed - rise)) / G;
        let ready = at - (-up.dot(toward)).max(1.) * wait;
        let short = ready
            .clamp(offset + 0.24 * height, offset + 0.305 * height)
            .max(0.);
        let before = incoming(long);
        let dt = (at - short) / (-up.dot(toward)).max(1.);
        let rise = up * dt - Vec3::Z * (0.5 * G * dt * dt);
        if dt <= 0. || (long > at && before.0.z >= (landing.z + rise.z).min(geometry::RIM)) {
            before
        } else {
            // Include the change of direction on his predicted rebound.
            // Preserve his weighted lateral read of the incoming throw.
            let point = read.side + toward * at + Vec3::Z * landing.z + rise;
            (
                point,
                -(up - Vec3::Z * (G * dt)).normalized(),
                read.seconds_to_bag - at / speed + dt,
            )
        }
    } else {
        incoming((offset + depth).max(0.))
    };
    point.z = point.z.max(geometry::RIM);
    (point, face, time)
}

impl Pair {
    pub(super) fn start(sim: &Sim<'_>) -> Option<Box<Self>> {
        let batter = sim.r.iter().find(|r| r.start == 0)?;
        let fd = &sim.f[2];
        let players = sim.inp.bodies;
        let receiver = Profile {
            arm_scale: 1.,
            id: fd.id,
            player_id: players.fielder_player,
            height: fd.a.height,
            mass: players.fielder_mass,
            throws: fd.a.throws,
            glove: Some(GloveKind::at(3)),
        };
        let runner = Profile {
            arm_scale: 1.,
            id: batter.id,
            player_id: players.runner_player,
            height: players.runner_height,
            mass: players.runner_mass,
            throws: players.runner_throws,
            glove: None,
        };
        // No separate wingspan measurement in the roster yet.
        let body = Skeleton::new(receiver.height, receiver.arm_scale, receiver.throws)?
            .with_glove(GloveKind::at(3));
        let running = Skeleton::new(runner.height, runner.arm_scale, runner.throws)?;
        let origin = base_pos(1);
        let track = Box::new(Track {
            race: None,
            geometry_version: geometry::VERSION,
            ball_radius: sim.inp.env.ball.radius,
            origin,
            receiver,
            runner,
            ticks: 0,
            reads: 0,
            missing_poses: 0,
            last: None,
            frames: Vec::new(),
            flight: Vec::new(),
        });
        Some(Box::new(Self {
            track,
            body,
            fielder: Locomotion::new(body, fd.pos - origin, -fd.pos),
            runner: Locomotion::new(running, sim.runner_pos(batter) - origin, geometry::BAG_AXIS),
            lane: None,
            saw_runner: None,
            traffic: traffic::Traffic::default(),
            run_through: None,
            reach: Reach::default(),
            jump: None,
            seed: sim.inp.seed,
            play: sim.inp.play,
            placement: None,
            pending: None,
            steering: None,
        }))
    }

    /// Called at the live decision point after reaction. This is the same
    /// observation that guides his feet. No path, result or trace is available.
    pub(super) fn observe(&mut self, ordinal: usize, fd: &Fielder, read: BagRead) -> Vec3 {
        let estimate = read.side + Vec3::Z * read.z;
        let across = -read.velocity.reject(Vec3::Z).normalized();
        let root = fd.pos - self.track.origin;
        let offset = (root - estimate).dot(across);
        let (step, depth) = receive_spot(&self.body, estimate, across, fd.a.height);
        let (intercept, face, seconds_to_mitt) =
            pick_target(read, across, offset, fd.a.height, depth);
        // A low throw can arrive well above his knees after a skip.
        // Step to the expected height and line at the hand, not to the
        // continuation of the incoming path under the dirt.
        let step = if read.bounce.is_some() {
            receive_spot(&self.body, intercept, across, fd.a.height).0
        } else {
            step
        };
        // One keyed placement per throw, held across all revisions of the
        // estimate. A new look never rolls a new pair of motor errors.
        let (ex, ez) = match self.placement {
            Some((key, error)) if key == ordinal => error,
            _ => {
                let error = glove_placement(self.seed, self.play, fd);
                self.placement = Some((ordinal, error));
                error
            }
        };
        // A shuffle can put him directly behind a throw well away
        // from the bag. Charge only the remaining reach across him.
        let across_body = (intercept - root).dot(across.cross(Vec3::Z)).abs();
        let sigma = fd.a.hands
            * bag_throw::mitt(fd.id)
            * glove_sigma_mult(f64::INFINITY, across_body, Take::Standing);
        let target = intercept + (across.cross(Vec3::Z) * ex + Vec3::Z * ez) * sigma;
        self.pending = Some(Look {
            ordinal,
            estimate,
            aim: Aim { target, face },
            seconds_to_mitt,
        });
        self.track.reads += 1;
        let step = self.leave_room(step, intercept, seconds_to_mitt);
        let spot = self.track.origin + step;
        if intercept.z > 1.08 * fd.a.height {
            // Make small corrections with the glove and stay balanced
            // for a jump. Don't chase minor changes of the high read.
            if (spot - fd.pos).norm() < 0.12 * fd.a.height && at_rest(fd.vel) {
                return fd.pos;
            }
            if step.norm() < 0.17 * fd.a.height {
                return self.track.origin;
            }
        }
        spot
    }
}

impl Sim<'_> {
    /// Once per tick after the live footpaths advance, including an early
    /// end to a play. The first frame is at contact before a stride has elapsed.
    pub(super) fn advance_bodies(&mut self) {
        self.advance_pair(self.t);
    }

    fn advance_pair(&mut self, t: f64) {
        let Some(pair) = self.bodies.as_deref() else {
            return;
        };
        let Some(r) = self.r.iter().find(|r| r.start == 0) else {
            return;
        };
        let origin = pair.track.origin;
        let mut runner_root = self.runner_pos(r) - origin;
        let last = pair.track.last;
        if last.is_some_and(|f| t <= f.t) {
            return;
        }
        let dt = last.map_or(0., |f| t - f.t);
        let ball = self.ball_at(t).0 - origin;
        let returning = matches!(self.ball, super::Ball::Held { by: 2 }) && self.playing_first(2);
        let closing = self.closing_mitt();
        let approaching = self.physical_flight() && !closing;
        let racing = self.measuring_runner() && !r.out;
        let pair = self.bodies.as_deref_mut().unwrap();
        let fd = &self.f[2];
        if let (Some(run), Some(prev)) = (&mut pair.run_through, last) {
            let hit = if pair.jump.is_none() {
                pair.track.body_impulse(&prev)
            } else {
                Vec3::ZERO
            };
            runner_root = run.step(&prev, r, dt, pair.lane, hit);
        } else if racing {
            pair.see_cover(r, fd.pos - origin);
        }
        let runner_velocity = last.map_or(Vec3::ZERO, |f| (runner_root - f.runner_root) / dt);
        let receiver_root = fd.pos - origin;
        let look = pair.pending.take();
        // Finish the elapsed reach before reacting to this tick's look.
        // A force can expire while the throw is still on its way. Keep
        // reaching for the last estimate until the end of that flight.
        let steering = pair.steering.take();
        if matches!(
            self.ball,
            super::Ball::Thrown {
                receiver: 2,
                to_base: 1,
                relay: false,
                ..
            }
        ) {
            // When he stops getting fresh reads, the last estimate
            // still ages. He can't save time for a later takeoff.
            pair.steering = look
                .or_else(|| {
                    steering.map(|mut last| {
                        last.seconds_to_mitt -= dt;
                        last
                    })
                })
                .filter(|l| l.ordinal == self.out.released.len());
        }
        // Watch the runner coming down the line while reaching for
        // the throw. Once the ball is secure he can start his swipe
        // at the approaching hip. Use only the last observed motion.
        // Turning and extending still take time [E].
        let swipe = pair
            .track
            .last
            .filter(|last| {
                returning
                    && last.in_pocket
                    && last.t >= self.secured_at
                    && (last.runner_root - last.receiver_root).norm() < 1.5 * fd.a.height
            })
            .map(|last| {
                let offset = last.runner_root - last.receiver_root;
                let v = last.runner_velocity;
                let lead = (-offset.dot(v) / v.norm_sq().max(1.)).clamp(0., fd.a.reaction);
                Aim {
                    target: last.runner.pelvis + v * lead,
                    face: offset.normalized(),
                }
            });
        let aim = swipe.or(steering.map(|l| l.aim));
        // Turn back toward the infield while covering. His own estimate
        // supplies a more specific direction only once he has reacted.
        let facing = match aim {
            Some(aim) => aim.face,
            None if fd.role == Role::Cover(1) => -Vec3::X,
            None => pair.fielder.stance().forward,
        };
        // A covering player tries to plant. Reaching the bag still requires
        // a step within his leg length. The runner aims for the foul half.
        let covering = pair.run_through.is_none()
            && (fd.role == Role::Cover(1) || steering.is_some() || returning);
        if covering && (returning || closing) {
            pair.fielder.return_to_bag();
        } else {
            pair.fielder
                .set_plant_target(covering.then_some(Vec3::ZERO));
        }
        pair.fielder.set_reach_target(aim.map(|a| a.target));
        let approaching_bag = if pair.run_through.is_some() {
            runner_root.dot(geometry::BAG_AXIS) < 0.
        } else {
            r.s < super::BASE_L && !r.out
        };
        let target = approaching_bag.then(|| pair.stride_target(runner_root));
        pair.runner.set_stride_target(target);
        let planted = if pair.jump.is_some() {
            pair.fielder.stance()
        } else {
            pair.fielder.advance(dt, receiver_root, fd.vel, facing)
        };
        if pair.jump.is_none()
            && approaching
            && at_rest(fd.vel)
            && let Some(read) = steering
        {
            pair.jump = Jump::plan(
                &pair.body,
                planted,
                read.aim.target,
                read.seconds_to_mitt - dt,
                t,
            );
        }
        let receiver = if let Some(stance) = pair.jump.and_then(|jump| jump.stance(t)) {
            stance
        } else {
            pair.jump = None;
            planted
        };
        let runner = pair
            .runner
            .advance(dt, runner_root, runner_velocity, runner_velocity);
        // The folded leather has a different outside from the open glove.
        let closed = last.is_some_and(|f| f.in_pocket);
        let (receiver_pose, hold) = pair
            .reach
            .advance(&pair.body, receiver, aim, closed, dt)
            .unzip();
        let mut runner_pose = pair.runner.runner_pose();
        let pass = last
            .as_ref()
            .filter(|f| (racing || pair.run_through.is_some()) && pair.bracing(f));
        pair.traffic.brace(&mut runner_pose, pass, dt);
        let mut frame = Frame {
            in_pocket: false,
            t,
            receiver_root,
            receiver_velocity: fd.vel,
            runner_root,
            runner_velocity,
            receiver,
            runner,
            receiver_pose,
            glove_normal: hold.map(|h| h.face),
            glove_fingers: hold.map(|h| h.fingers),
            runner_pose,
            look,
            steering,
            ball,
            held: matches!(self.ball, super::Ball::Held { .. }),
            airborne_throw: matches!(self.ball, super::Ball::Thrown { .. })
                .then_some(self.out.released.len()),
        };
        if t > self.t {
            // No more rules facts after the play ends. The same mitt
            // still holds the ball as the players come to rest.
            if let Some(pose) = frame.receiver_pose {
                frame.in_pocket = true;
                frame.ball = pose.pocket;
            }
        } else if self.race.is_some()
            && let Some(last) = pair.track.last
        {
            let (receiver, runner) = (pair.track.receiver, pair.track.runner);
            self.resolve_first(&last, &mut frame, receiver, runner);
            if racing
                && self.r[0].out
                && self.initial_possession()
                && let Some(at) = self.race.as_ref().and_then(|race| {
                    let e = race.evidence;
                    e.receiver_touch.or(e.tag)
                })
            {
                let pair = self.bodies.as_mut().unwrap();
                pair.run_through = Some(run_through::Finish::new(
                    at,
                    self.r[0].v,
                    &self.f[2],
                    &frame,
                    &pair.track,
                    pair.saw_runner,
                ));
            }
        }
        let track = &mut self.bodies.as_mut().unwrap().track;
        track.ticks += 1;
        track.missing_poses += usize::from(receiver_pose.is_none());
        track.last = Some(frame);
        if self.inp.record {
            track.frames.push(frame);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finishing_a_stop_can_leave_roundoff_but_a_shuffle_prevents_lift() {
        assert!(at_rest(Vec3::ZERO));
        assert!(at_rest(Vec3::new(f64::EPSILON, -f64::EPSILON, 0.)));
        assert!(!at_rest(Vec3::X * 0.001));
    }

    #[test]
    fn a_full_shuffle_goes_across_the_throw_without_a_step_into_it() {
        for hand in [Hand::Left, Hand::Right] {
            let h = 1.9;
            let body = Skeleton::new(h, 1., hand).unwrap();
            let toward = Vec3::Z.cross(geometry::BAG_AXIS);
            let ordinary = Vec3::Z * 1.1;
            let (ready, _) = receive_spot(&body, ordinary, toward, h);
            assert!((ready.dot(toward) - geometry::HALF_BAG).abs() < 1e-9);
            for side in [1., -1.] {
                let wide = ordinary + geometry::BAG_AXIS * (side * 1.8);
                let (step, _) = receive_spot(&body, wide, toward, h);
                assert!(step.dot(toward).abs() < 1e-9);
                assert!(step.dot(geometry::BAG_AXIS) * side > 0.);
            }
        }
    }

    #[test]
    fn he_reaches_in_front_on_a_rise_that_clears_the_rim() {
        let h = 1.85;
        let read = |up| BagRead {
            side: Vec3::ZERO,
            z: -0.26,
            velocity: Vec3::new(26., 0., -5.),
            bounce: Some((Vec3::new(-1.1, 0., 0.036), Vec3::new(16., 0., up))),
            seconds_to_bag: 0.20,
        };
        let (high, face, earlier) = pick_target(read(4.), -Vec3::X, 0., h, 0.5);
        let (low, _, later) = pick_target(read(1.), -Vec3::X, 0., h, 0.5);
        assert!(earlier < later && high.x < low.x);
        assert!(high.z > geometry::RIM && face.z < 0.);
        assert_eq!(low.z, geometry::RIM);
        let elapsed = (high.x + 1.1) / 16.;
        assert!((high.z - (0.036 + 4. * elapsed - 0.5 * G * elapsed * elapsed)).abs() < 1e-10);
    }

    #[test]
    fn the_pick_depends_on_the_seen_bounce_and_the_receivers_depth() {
        let read = BagRead {
            side: Vec3::ZERO,
            z: -0.08,
            velocity: Vec3::new(25., 0., -5.),
            bounce: Some((Vec3::new(-0.58, 0., 0.036), Vec3::new(17., 0.4, 3.))),
            seconds_to_bag: 0.15,
        };
        let toward = -Vec3::X;
        let (air, face, time) = pick_target(read, toward, 0.42, 1.9, 0.5);
        assert!(air.x < -0.58 && air.z > geometry::RIM && face.z > 0.);
        let (hop, face, later) = pick_target(read, toward, -0.34, 1.9, 0.5);
        assert!(hop.x > -0.58 && hop.y > 0. && face.z < 0.);
        assert!(later > time);
        // Neither option can put the middle of the glove in the dirt.
        let (low, _, _) = pick_target(read, toward, 0., 1.9, 0.5);
        assert_eq!(low.z, geometry::RIM);
    }
}
