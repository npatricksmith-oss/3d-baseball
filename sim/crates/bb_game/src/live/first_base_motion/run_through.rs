//! A force or swipe can end the race while the batter is still sprinting.
//! Keep the live gait and velocity, including when the third out ends play
//! on that very tick. Later shoe contacts are motion, never new rules facts.
pub(super) mod contact;

use super::{
    Fielder, Frame, Pair, Profile, Sim, Track,
    geometry::{BAG_AXIS, HALF_BAG, HIP_HALF, SHOE_WIDTH, SHOULDER_HALF},
};
use crate::live::{
    BASE_L, BOX_EXIT_M, BRAKE, Ball, DT, JOG_IN_MPS, OVERRUN_DECEL, RUNNER_A_LAT,
    RUNNER_CATCH_CALL_REACT_S, Runner, no_hurry, step_toward,
};
use bb_math::{Vec3, m};

// Leave half a cleat inside the foul edge. Either foot can still reach.
const EDGE: f64 = HALF_BAG - SHOE_WIDTH * 0.5;
// Distance to join the usual path if he continues to second [E].
const JOIN_SECOND_M: f64 = 4.;

#[derive(Clone, Copy)]
pub(super) struct Lane {
    from: f64,
    width: f64,
}

impl Lane {
    // Commit to the outside when the covering man is visible near
    // the bag on the inside. Allow a reaction interval even at full
    // speed. A late look leaves less room for the change of line.
    fn approach(s: f64, vmax: f64, covering: Vec3, height: f64) -> Option<Self> {
        if covering.norm() > height || covering.dot(BAG_AXIS.cross(Vec3::Z)) > EDGE * 0.5 {
            return None;
        }
        let from = s + vmax * RUNNER_CATCH_CALL_REACT_S;
        if from >= BASE_L {
            return None;
        }
        // The cubic has zero slope at both ends and peak curvature
        // 6 * width / length². Limit the turn at top speed [E].
        let time = (BASE_L - from) / vmax;
        let width = EDGE.min(RUNNER_A_LAT * time * time / 6.);
        Some(Self { from, width })
    }

    // Lateral position and slope by distance along the base line.
    // Overrunning first holds the line (s == BASE_L). If he goes
    // on to second he runs off that extra distance on the next leg.
    fn path(self, s: f64) -> (f64, f64) {
        let (start, length) = if s <= BASE_L {
            (self.from, BASE_L - self.from)
        } else {
            (BASE_L + JOIN_SECOND_M, -JOIN_SECOND_M)
        };
        let u = ((s - start) / length).clamp(0., 1.);
        (
            self.width * u * u * (3. - 2. * u),
            self.width * 6. * u * (1. - u) / length,
        )
    }
}

impl Pair {
    pub(super) fn see_cover(&mut self, r: &Runner, covering: Vec3) {
        // Notice one another on approach [E], before either knows
        // who will get there first. A late arrival gives less warning.
        if self.saw_runner.is_none()
            && let Some(last) = self.track.last.as_ref()
            && last.receiver_root.norm_sq() < (3. * self.track.receiver.height).powi(2)
            && last.runner_root.norm_sq() < (4. * self.track.runner.height).powi(2)
        {
            self.saw_runner = Some(last.t);
        }
        if self.lane.is_none()
            && r.s > BOX_EXIT_M
            && r.goal == 1
            && !r.out
            && r.blend.is_none()
            && r.round.is_none()
        {
            self.lane = Lane::approach(r.s, r.vmax, covering, self.track.receiver.height);
        }
    }

    pub(in crate::live) fn lane_offset(&self, s: f64) -> Vec3 {
        self.traffic.offset()
            + self
                .lane
                .map_or(Vec3::ZERO, |p| BAG_AXIS.cross(Vec3::Z) * p.path(s).0)
    }

    pub(in crate::live) fn lane_metric(&self, s: f64) -> f64 {
        let Some(path) = self.lane else { return 1. };
        let slope = path.path(s).1;
        if s <= BASE_L {
            m::hypot(1., slope)
        } else {
            1. - slope
        }
    }

    // He chose to go on only at first. Use the same open-field
    // turn as a runner who changes his mind after overrunning
    // the bag. Preserve the actual position, heading and speed.
    pub(in crate::live) fn carry_into_turn(&self, runner: &mut Runner, past: f64) {
        // Keep the rest of the crossing step. Coming to the centre
        // and no farther would lose part of a tick at sprint speed.
        // Include the sideways movement from any contact on this step.
        let end = self.lane_offset(BASE_L) + BAG_AXIS * past;
        let velocity = self
            .track
            .last
            .map_or(BAG_AXIS * runner.v, |f| (end - f.runner_root) / DT);
        runner.off_line = Some((self.track.origin + end, velocity));
    }

    pub(super) fn stride_target(&self, root: Vec3) -> Vec3 {
        let lane = self.lane.filter(|p| BASE_L + root.dot(BAG_AXIS) >= p.from);
        BAG_AXIS.cross(Vec3::Z) * lane.map_or(0.11, |p| p.width.max(0.11))
    }
}

impl Track {
    /// Ground impulse on the runner at a sampled contact, in N·s.
    /// The fielder receives its opposite on the same tick.
    pub(in crate::live) fn body_impulse(&self, frame: &Frame) -> Vec3 {
        contact::impulse(frame, [self.runner, self.receiver])
    }
}

// Predict the remaining drift under braking. A receiver still crossing
// the lane may need to carry on through, rather than turn into the runner.
fn drift(pos: Vec3, v: Vec3) -> Vec3 {
    pos + v * (v.norm() / (2. * BRAKE))
}

// +1 means pass on the foul side of the fielder. Estimate from the
// current headings alone. Decide once for the run-out so that a small
// correction by either player cannot have both switching sides.
pub(super) fn pass_side(frame: &Frame) -> f64 {
    let foul = BAG_AXIS.cross(Vec3::Z);
    let to = frame.receiver_root - frame.runner_root;
    let closing = (frame.runner_velocity - frame.receiver_velocity).dot(BAG_AXIS);
    let time = (to.dot(BAG_AXIS) / closing.max(1.)).clamp(0., RUNNER_CATCH_CALL_REACT_S);
    let carrier = frame.receiver_root
        + frame.receiver_velocity * time.min(frame.receiver_velocity.norm() / (2. * BRAKE));
    let runner = frame.runner_root + frame.runner_velocity * time;
    if (runner - carrier).dot(foul) >= 0. {
        1.
    } else {
        -1.
    }
}

#[derive(Clone, Copy)]
pub(super) struct Finish {
    at: f64,
    speed: f64,
    clear: Vec3,
    seen: f64,
    side: f64,
    players: [Profile; 2],
}

impl Finish {
    pub(super) fn new(
        at: f64,
        speed: f64,
        fd: &Fielder,
        frame: &Frame,
        track: &Track,
        saw_runner: Option<f64>,
    ) -> Self {
        let side = pass_side(frame);
        let away = BAG_AXIS.cross(Vec3::Z) * -side;
        // Give the runner room for his full stride on either side of
        // first. Do not ask a carrier already clear to come back.
        let stop = drift(fd.pos, fd.vel);
        let room = 0.4 * fd.a.height;
        let clear = stop + away * (room - (stop - track.origin).dot(away)).max(0.);
        Self {
            at,
            speed,
            clear,
            seen: saw_runner.unwrap_or(at),
            side,
            players: [track.runner, track.receiver],
        }
    }

    fn step_clear(&self, fd: &Fielder, t: f64, track: &Track) -> Option<(Vec3, Vec3)> {
        let hit = track.body_impulse(track.last.as_ref()?);
        let (pos, vel) = if t >= self.seen + fd.a.reaction {
            let step = step_toward(fd.pos, fd.vel, self.clear, &fd.a, true, 0., f64::INFINITY);
            // The ordinary fielder step settles to the target within
            // a few centimetres. Here he can stop short without a snap.
            if step.1 == Vec3::ZERO {
                no_hurry::run_on_step(fd.pos, fd.vel)
            } else {
                step
            }
        } else if hit != Vec3::ZERO {
            no_hurry::run_on_step(fd.pos, fd.vel)
        } else {
            return None;
        };
        if hit == Vec3::ZERO {
            return Some((pos, vel));
        }
        let change = hit / self.players[1].mass;
        Some((pos - change * DT, vel - change))
    }

    fn slope(&self, last: &Frame, left: f64, path: Option<Lane>) -> f64 {
        let foul = BAG_AXIS.cross(Vec3::Z);
        let lead = (last.receiver_root - last.runner_root).dot(BAG_AXIS);
        let [runner, receiver] = self.players;
        let usual = if left > 0. {
            path.map_or(0., |p| p.path(BASE_L - left).1)
        } else {
            0.4
        };
        // With a full reaction interval to see the other man he can
        // start getting out of the way even before he hears the call.
        if last.t < self.seen + RUNNER_CATCH_CALL_REACT_S
            || lead > 2. * runner.height
            || lead < -0.5 * runner.height
        {
            return usual;
        }
        // Leave room for the two shoulders and swinging arms [E]. Until
        // he can react to the out he still wants a shoe within reach.
        let room = (SHOULDER_HALF + 0.08) * (runner.height + receiver.height);
        let carrier = drift(last.receiver_root, last.receiver_velocity).dot(foul);
        let mut target = carrier + self.side * room;
        if left > 0. && last.t < self.at + RUNNER_CATCH_CALL_REACT_S {
            let reach = HALF_BAG + HIP_HALF * runner.height + 0.5 * SHOE_WIDTH;
            target = target.clamp(-reach, reach);
        }
        let delta = (target - last.runner_root.dot(foul)) * self.side;
        // A quick, shallow cut. He may already have left himself too
        // little distance to complete it, even at full lateral effort.
        let slope = (2. * delta / lead.max(0.5 * runner.height)).clamp(0., 0.45);
        self.side * slope.max(usual * self.side)
    }

    // In the footage for #246 every visible runner went through or just
    // past the bag. With time to react to the play he can ease to a jog
    // and give the holder room. Use only the preceding tick's positions.
    pub(super) fn step(
        &mut self,
        last: &Frame,
        r: &Runner,
        dt: f64,
        path: Option<Lane>,
        hit: Vec3,
    ) -> Vec3 {
        let foul = BAG_AXIS.cross(Vec3::Z);
        let left = -last.runner_root.dot(BAG_AXIS);
        let speed = self.speed;
        let reacted = last.t >= self.at + RUNNER_CATCH_CALL_REACT_S;
        let distance = if left <= 0. {
            self.speed = (speed - OVERRUN_DECEL * dt).max(0.);
            (speed + self.speed) * 0.5 * dt.min(speed / OVERRUN_DECEL)
        } else if reacted && speed > JOG_IN_MPS {
            self.speed = (speed - no_hurry::EASE_MPS2 * dt).max(JOG_IN_MPS);
            (speed + self.speed) * 0.5 * dt
        } else {
            let limit = if reacted {
                r.vmax.min(JOG_IN_MPS)
            } else {
                r.vmax
            };
            let (ds, next) = bb_agents::running::accel_motion(dt, speed, limit, r.tau);
            self.speed = next;
            ds
        };
        let slope = self.slope(last, left, path);
        let v = last.runner_velocity;
        let heading = m::atan2(v.dot(foul), v.dot(BAG_AXIS));
        let turn = RUNNER_A_LAT * dt / speed.max(self.speed).max(1.);
        let angle = heading + (m::atan2(slope, 1.) - heading).clamp(-turn, turn);
        let direction = BAG_AXIS * m::cos(angle) + foul * m::sin(angle);
        // Only an actual collision can change velocity beyond what the
        // legs supply. Add it at the start of the step to both roots.
        if hit == Vec3::ZERO {
            return last.runner_root + direction * distance;
        }
        let change = hit / self.players[0].mass;
        self.speed = (direction * self.speed + change).norm();
        // If knocked forward, regain balance there instead of
        // doubling back to stand on the original mark.
        let velocity = last.receiver_velocity - hit / self.players[1].mass;
        let carry =
            drift(last.receiver_root, velocity) - drift(last.receiver_root, last.receiver_velocity);
        self.clear += BAG_AXIS * carry.dot(BAG_AXIS);
        last.runner_root + direction * distance + change * dt
    }
}

impl Sim<'_> {
    pub(in crate::live) fn first_step_clear(&self, t: f64) -> Option<(Vec3, Vec3)> {
        let pair = self.bodies.as_ref()?;
        // After a check on either return, let the receiver brake
        // where he is. The ordinary settle step would erase a small
        // impulse or snap him straight back to his covering mark.
        let fd = &self.f[2];
        if pair.traffic.checked_on_return
            && self.measuring_runner()
            && self.r[0].returning_to_first()
            && (fd.pos - fd.target).norm() < 0.05
            && fd.vel.norm() < crate::live::SETTLE_V
        {
            return Some(no_hurry::run_on_step(fd.pos, fd.vel));
        }
        let run = pair.run_through.as_ref()?;
        if !self.initial_possession() || !matches!(self.ball, Ball::Held { by: 2 }) {
            return None;
        }
        run.step_clear(&self.f[2], t, &pair.track)
    }

    pub(in crate::live) fn finish_first_run(&mut self) {
        let Some(pair) = self
            .bodies
            .as_ref()
            .filter(|pair| pair.run_through.is_some())
        else {
            return;
        };
        if !self.initial_possession() || !matches!(self.ball, Ball::Held { by: 2 }) {
            return;
        }
        // The receiver brakes and steps away from the lane after he
        // reacts. Keep his actual momentum and finish a jump first.
        let origin = pair.track.origin;
        let mut t = self.t;
        while t < self.t + 8. {
            let pair = self.bodies.as_ref().unwrap();
            let f = pair.track.last.unwrap();
            let fd = &mut self.f[2];
            if f.runner_velocity == Vec3::ZERO
                && f.runner.left.planted
                && f.runner.right.planted
                && fd.vel == Vec3::ZERO
                && f.receiver.left.planted
                && f.receiver.right.planted
            {
                break;
            }
            if pair.jump.is_none() {
                (fd.pos, fd.vel) = pair
                    .run_through
                    .as_ref()
                    .unwrap()
                    .step_clear(fd, t, &pair.track)
                    .unwrap_or_else(|| no_hurry::run_on_step(fd.pos, fd.vel));
            }
            t += DT;
            self.advance_pair(t);
        }
        if !self.inp.record {
            return;
        }
        // Keep the ordinary viewer's tracks aligned through the handoff.
        let track = &self.bodies.as_ref().unwrap().track;
        let through = self.out.actors[9].1.last().map(|p| p.0);
        for f in track
            .frames
            .iter()
            .filter(|f| through.is_none_or(|at| f.t > at))
        {
            self.out.actors[9].1.push((f.t, f.runner_root + origin));
            if f.t > self.t {
                self.out.actors[2].1.push((f.t, f.receiver_root + origin));
                self.out.ball_track.push((f.t, f.ball + origin));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_approaching_runner_has_to_see_the_cover_and_have_time_to_steer() {
        let vmax = 9.;
        let lane = |left: f64, defender| Lane::approach(BASE_L - left, vmax, defender, 1.9);
        assert!(lane(8., BAG_AXIS * 3.).is_none());
        assert!(lane(8., BAG_AXIS.cross(Vec3::Z) * 0.4).is_none());
        assert!(lane(2., Vec3::ZERO).is_none());
        let early = lane(8., Vec3::ZERO).unwrap();
        let late = lane(3., Vec3::ZERO).unwrap();
        assert!(late.width > 0. && late.width < early.width);
        assert_eq!(early.width, EDGE);
        for p in [early, late] {
            assert_eq!(p.path(p.from), (0., 0.));
            assert_eq!(p.path(BASE_L), (p.width, 0.));
            assert_eq!(p.path(BASE_L + JOIN_SECOND_M), (0., 0.));
            let mut previous = 0.;
            let ds = (BASE_L - p.from) / 60.;
            let mut length = 0.;
            for i in 1..=60 {
                let (offset, slope) = p.path(p.from + i as f64 * ds);
                assert!((0. ..=p.width + 1e-9).contains(&offset));
                let lateral = vmax * vmax * (slope - previous) / ds;
                assert!(lateral.abs() < RUNNER_A_LAT + 1e-7);
                length += ds * m::hypot(1., slope);
                previous = slope;
            }
            assert!(length > BASE_L - p.from);
        }
    }

    #[test]
    fn the_outside_line_leaves_both_shoes_a_chance_on_the_bag() {
        use crate::body::{Skeleton, geometry::bag_gap, locomotion::Locomotion};
        use bb_observe::Hand;
        let forward = BAG_AXIS;
        let foul = forward.cross(Vec3::Z);
        for height in [1.55, 1.85, 2.1] {
            let body = Skeleton::new(height, 1., Hand::Right).unwrap();
            let mut contacts = [0, 0];
            // Vary the stride on the approach. The next plant can
            // fall on either side, and he can still miss the bag.
            for trial in 0..40 {
                let speed = 7. + 0.1 * trial as f64;
                let path = Lane::approach(BASE_L - 12., speed, Vec3::ZERO, 1.85).unwrap();
                let mut root = -forward * 12.;
                let mut gait = Locomotion::new(body, root, forward);
                let mut left = 12.;
                while left > -0.8 {
                    let slope = path.path(BASE_L - left).1;
                    left -= DT * speed / m::hypot(1., slope);
                    let width = path.path(BASE_L - left.max(0.)).0;
                    let next = -forward * left + foul * width;
                    let v = (next - root) / DT;
                    gait.set_stride_target(Some(foul * path.width));
                    let stance = gait.advance(DT, next, v, v);
                    for (n, shoe) in contacts.iter_mut().zip([stance.left, stance.right]) {
                        if shoe.planted
                            && bag_gap(shoe.sole, shoe.forward, body.sole_length()) == 0.
                        {
                            *n += 1;
                        }
                    }
                    root = next;
                }
            }
            assert!(contacts.iter().all(|&n| n > 0), "{height} m, {contacts:?}");
        }
    }

    // Keep the same measured bones and two planted stances. Slide the
    // *starting marks* for the trials, never a foot during a trial.
    fn encounter(left: f64, width: f64) -> (Finish, Frame) {
        use crate::body::{Skeleton, locomotion::Locomotion};
        use bb_observe::Hand;
        let body = Skeleton::new(1.8, 1., Hand::Right).unwrap();
        let runner_root = -BAG_AXIS * left + BAG_AXIS.cross(Vec3::Z) * width;
        let runner = Locomotion::new(body, runner_root, BAG_AXIS);
        let receiver = Locomotion::new(body, Vec3::ZERO, BAG_AXIS);
        let profile = |id, mass| Profile {
            id,
            player_id: None,
            height: 1.8,
            mass,
            arm_scale: 1.,
            throws: Hand::Right,
            glove: None,
        };
        let frame = Frame {
            t: 4.,
            receiver_root: Vec3::ZERO,
            receiver_velocity: Vec3::ZERO,
            runner_root,
            runner_velocity: BAG_AXIS * 8.,
            receiver: receiver.stance(),
            runner: runner.stance(),
            receiver_pose: Some(receiver.runner_pose()),
            runner_pose: runner.runner_pose(),
            glove_normal: None,
            glove_fingers: None,
            look: None,
            steering: None,
            ball: Vec3::ZERO,
            held: true,
            in_pocket: true,
            airborne_throw: None,
        };
        let run = Finish {
            at: frame.t,
            speed: frame.runner_velocity.norm(),
            clear: Vec3::ZERO,
            seen: frame.t - RUNNER_CATCH_CALL_REACT_S,
            side: pass_side(&frame),
            players: [profile(1, 80.), profile(2, 100.)],
        };
        (run, frame)
    }

    #[test]
    fn a_runner_who_saw_the_danger_can_cut_away_on_either_side() {
        for side in [-1., 1.] {
            let (mut run, f) = encounter(1.6, 0.18 * side);
            assert_eq!(run.side, side);
            assert!(run.slope(&f, 1.6, None) * side > 0.);
            assert_eq!(contact::impulse(&f, run.players), Vec3::ZERO);
            run.seen += DT;
            assert_eq!(run.slope(&f, 1.6, None), 0.);
            let (clear, f) = encounter(1.6, 0.9 * side);
            assert_eq!(clear.slope(&f, 1.6, None), 0.);
        }
    }

    #[test]
    fn a_body_check_transfers_momentum_in_proportion_to_mass() {
        let (mut run, f) = encounter(0.25, 0.);
        let hit = contact::impulse(&f, run.players);
        assert!(hit.dot(BAG_AXIS) < 0.);
        let mut between_steps = f;
        between_steps.receiver.left.planted = false;
        between_steps.receiver.right.planted = false;
        assert_eq!(contact::impulse(&between_steps, run.players), hit);
        let [r, c] = run.players;
        let dv = hit / r.mass;
        let push = -hit / c.mass;
        assert!(dv.norm() > push.norm());
        assert!((dv * r.mass + push * c.mass).norm() < 1e-10);
        assert!((f.runner_velocity + dv - push).norm() < f.runner_velocity.norm());
        for p in &mut run.players {
            p.mass *= 2.;
        }
        assert_eq!(contact::impulse(&f, run.players), hit * 2.);
        run.players[1].mass = 0.;
        assert_eq!(contact::impulse(&f, run.players), Vec3::ZERO);
    }
}
