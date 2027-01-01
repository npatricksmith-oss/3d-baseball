//! A force or swipe can end the race while the batter is still sprinting.
//! Keep the live gait and velocity, including when the third out ends play
//! on that very tick. Later shoe contacts are motion, never new rules facts.
use super::{
    Fielder, Frame, Pair, Sim,
    geometry::{BAG_AXIS, HALF_BAG, SHOE_WIDTH},
};
use crate::live::{
    BASE_L, BOX_EXIT_M, Ball, DT, JOG_IN_MPS, OVERRUN_DECEL, RUNNER_A_LAT,
    RUNNER_CATCH_CALL_REACT_S, Runner, no_hurry, step_toward,
};
use bb_math::{Vec3, m};

// About two shoulder widths between centres in the lane [E].
const ROOM: f64 = 0.75;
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
        self.lane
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

    pub(super) fn stride_target(&self, root: Vec3) -> Vec3 {
        let lane = self.lane.filter(|p| BASE_L + root.dot(BAG_AXIS) >= p.from);
        BAG_AXIS.cross(Vec3::Z) * lane.map_or(0.11, |p| p.width.max(0.11))
    }
}

#[derive(Clone, Copy)]
pub(super) struct Finish {
    at: f64,
    speed: f64,
    clear: Vec3,
}

impl Finish {
    pub(super) fn new(at: f64, speed: f64, fd: &Fielder, origin: Vec3) -> Self {
        let foul = BAG_AXIS.cross(Vec3::Z);
        let stop = no_hurry::easy_stop(fd);
        let across = (stop - origin).dot(foul);
        let clear = if across > ROOM * 0.5 {
            stop + foul * (ROOM - across).max(0.)
        } else {
            stop - foul * (ROOM + across).max(0.)
        };
        Self { at, speed, clear }
    }

    fn step_clear(self, fd: &Fielder, t: f64) -> Option<(Vec3, Vec3)> {
        (t >= self.at + fd.a.reaction)
            .then(|| step_toward(fd.pos, fd.vel, self.clear, &fd.a, true, 0., f64::INFINITY))
    }

    // In the footage for #246 every visible runner went through or just
    // past the bag. With time to react to the play he can ease to a jog
    // and give the holder room. Use only the preceding tick's positions.
    pub(super) fn step(&mut self, last: &Frame, r: &Runner, dt: f64, path: Option<Lane>) -> Vec3 {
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
        // Bear off gradually toward foul ground, unless the receiver is
        // already on that side. Turning still costs lateral acceleration.
        let across = last.receiver_root.dot(foul);
        let lane = if across > ROOM * 0.5 {
            0.
        } else {
            (across + ROOM).max(0.)
        };
        let slope = if !reacted {
            path.map_or(0., |p| p.path((BASE_L - left).min(BASE_L)).1)
        } else if left > 0. {
            ((lane - last.runner_root.dot(foul)) / left.max(1.)).clamp(0., 0.24)
        } else {
            0.4
        };
        let v = last.runner_velocity;
        let heading = m::atan2(v.dot(foul), v.dot(BAG_AXIS));
        let turn = RUNNER_A_LAT * dt / speed.max(1.);
        let angle = heading + (m::atan2(slope, 1.) - heading).clamp(-turn, turn);
        last.runner_root + (BAG_AXIS * m::cos(angle) + foul * m::sin(angle)) * distance
    }
}

impl Sim<'_> {
    pub(in crate::live) fn first_step_clear(&self, t: f64) -> Option<(Vec3, Vec3)> {
        let run = self.bodies.as_ref()?.run_through?;
        if !self.initial_possession() || !matches!(self.ball, Ball::Held { by: 2 }) {
            return None;
        }
        run.step_clear(&self.f[2], t)
    }

    pub(in crate::live) fn finish_first_run(&mut self) {
        let Some(run) = self.bodies.as_ref().and_then(|pair| pair.run_through) else {
            return;
        };
        if !self.initial_possession() || !matches!(self.ball, Ball::Held { by: 2 }) {
            return;
        }
        // The receiver brakes and steps away from the lane after he
        // reacts. Keep his actual momentum and finish a jump first.
        let origin = self.bodies.as_ref().unwrap().track.origin;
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
                (fd.pos, fd.vel) = run
                    .step_clear(fd, t)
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
                assert!((0. ..=EDGE + 1e-9).contains(&offset));
                let lateral = vmax * vmax * (slope - previous) / ds;
                assert!(lateral.abs() < RUNNER_A_LAT + 1e-7);
                length += ds * m::hypot(1., slope);
                previous = slope;
            }
            assert!(length > BASE_L - p.from);
        }
    }
}
