//! The first baseman and batter-runner in the live tick. Positions are in
//! field axes, metres relative to first. Times are seconds on the pitch clock.
//! Only the history is optional. Neither player sees the recorded ball.
pub mod playback;

use super::{
    Fielder, Role, Sim, Take,
    bag_throw::{self, BagRead},
    base_pos, glove_placement, glove_sigma_mult,
};
pub use crate::body::receiver::Aim;
use crate::body::{
    Pose, Skeleton, geometry,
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
    body: Skeleton,
    reach: Reach,
    pub(super) jump: Option<Jump>,
    seed: u64,
    play: u32,
    placement: Option<(usize, (f64, f64))>,
    pending: Option<Look>,
    steering: Option<Look>,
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
        };
        let runner = Profile {
            arm_scale: 1.,
            id: batter.id,
            player_id: players.runner_player,
            height: players.runner_height,
            mass: players.runner_mass,
            throws: players.runner_throws,
        };
        // No separate wingspan measurement in the roster yet.
        let body = Skeleton::new(receiver.height, receiver.arm_scale, receiver.throws)?;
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
        let face = -read.velocity.normalized();
        let across = face.reject(Vec3::Z).normalized();
        // Reach in front of the chest along the estimated incoming line [E].
        // The arm solver may fall short. Never move the ball to this point.
        let offset = (fd.pos - self.track.origin - estimate).dot(across);
        let (step, depth) = self.body.receive_plan(estimate, across);
        // A ball about to strike the dirt at the usual reach is
        // difficult to pick. Meet it sooner, or let it come up to him.
        let depth = if let Some((landing, _)) = read.bounce {
            let to_hop = (landing - fd.pos + self.track.origin).dot(across);
            let h = fd.a.height;
            if to_hop < 0.32 * h {
                0.39 * h
            } else {
                0.26 * h
            }
        } else {
            depth
        };
        let ahead = (offset + depth).max(0.);
        let mut intercept = estimate + face * (ahead / face.dot(across).max(0.5));
        let mut face = face;
        if let Some((landing, up)) = read.bounce {
            let distance = (landing - intercept).dot(across);
            if distance > 0. {
                let dt = distance / (-up.dot(across)).max(1.);
                // See the ball up on the hop [E]. The feet are still
                // travelling to his read of the incoming line.
                intercept.z = landing.z + dt * (up.z - 0.5 * G * dt);
                face = -(up - Vec3::Z * (G * dt)).normalized();
            }
        }
        // Set the bottom of the open mitt near the dirt.
        intercept.z = intercept.z.max(geometry::RIM);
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
        let sigma = fd.a.hands
            * bag_throw::mitt(fd.id)
            * glove_sigma_mult(f64::INFINITY, read.side.norm(), Take::Standing);
        let target = intercept + (across.cross(Vec3::Z) * ex + Vec3::Z * ez) * sigma;
        self.pending = Some(Look {
            ordinal,
            estimate,
            aim: Aim { target, face },
            seconds_to_mitt: read.seconds_to_bag - ahead / (-read.velocity.dot(across)).max(1.),
        });
        self.track.reads += 1;
        let spot = self.track.origin + step;
        if intercept.z > 1.08 * fd.a.height {
            // Make small corrections with the glove and stay balanced
            // for a jump. Don't chase minor changes of the high read.
            if step.norm() < 0.17 * fd.a.height {
                return self.track.origin;
            }
            if (spot - fd.pos).norm() < 0.12 * fd.a.height && fd.vel == Vec3::ZERO {
                return fd.pos;
            }
        }
        spot
    }
}

impl Sim<'_> {
    /// Once per tick after the live footpaths advance, including an early
    /// end to a play. The first frame is at contact before a stride has elapsed.
    pub(super) fn advance_bodies(&mut self) {
        let Some(pair) = self.bodies.as_deref() else {
            return;
        };
        let Some(r) = self.r.iter().find(|r| r.start == 0) else {
            return;
        };
        let t = self.t;
        let origin = pair.track.origin;
        let runner_root = self.runner_pos(r) - origin;
        let (dt, runner_velocity) = match &pair.track.last {
            Some(last) if t <= last.t => return,
            Some(last) => (t - last.t, (runner_root - last.runner_root) / (t - last.t)),
            None => (0., Vec3::ZERO),
        };
        let ball = self.ball_at(t).0 - origin;
        let returning = matches!(self.ball, super::Ball::Held { by: 2 }) && self.playing_first(2);
        let pair = self.bodies.as_deref_mut().unwrap();
        let fd = &self.f[2];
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
            pair.steering = look
                .or(steering)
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
        let covering = fd.role == Role::Cover(1) || steering.is_some() || returning;
        pair.fielder
            .set_plant_target(covering.then_some(Vec3::ZERO));
        pair.fielder.set_reach_target(aim.map(|a| a.target));
        pair.runner.set_stride_target(
            (r.s < super::BASE_L && !r.out).then_some(geometry::BAG_AXIS.cross(Vec3::Z) * 0.11),
        );
        let planted = if pair.jump.is_some() {
            pair.fielder.stance()
        } else {
            pair.fielder.advance(dt, receiver_root, fd.vel, facing)
        };
        if pair.jump.is_none()
            && self.race.is_some()
            && fd.vel == Vec3::ZERO
            && let Some(read) = steering
        {
            pair.jump = Jump::plan(
                &pair.body,
                planted,
                read.aim.target.z,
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
        let (receiver_pose, glove_normal) =
            pair.reach.advance(&pair.body, receiver, aim, dt).unzip();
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
            glove_normal,
            runner_pose: pair.runner.runner_pose(),
            look,
            steering,
            ball,
            held: matches!(self.ball, super::Ball::Held { .. }),
            airborne_throw: matches!(self.ball, super::Ball::Thrown { .. })
                .then_some(self.out.released.len()),
        };
        if self.race.is_some()
            && let Some(last) = pair.track.last
        {
            let (receiver, runner) = (pair.track.receiver, pair.track.runner);
            self.resolve_first(&last, &mut frame, receiver, runner);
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
