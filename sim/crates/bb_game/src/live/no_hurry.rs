//! A man with a job off the ball and time in hand does not sprint there and stop dead
//! (agent-models §5.7, "No hurry"; issue #151; docs/calibration/2026-12-26-no-hurry.md).
//!
//! Under a ball in the air the men who go to a base, a cutoff spot or a backup spot often have
//! seconds to spare. They run no faster than gets them there [`SPARE_S`] before the ball comes
//! down, and slow down at [`EASE_MPS2`], not at the hardest braking they have.
use super::*;

/// How hard a man slows down who has time, m/s² [E, bounded by a source]: studies of team-sport
/// matches count a deceleration above 2.5 as high intensity (Harper, Carling & Kiely 2019,
/// *Sports Medicine* 49, 1923–1947), and a man in no hurry has no reason for one. The hardest
/// is [`BRAKE`].
pub(super) const EASE_MPS2: f64 = 2.5;
/// He means to be on his spot this long before the ball comes down by his own read, s [E].
const SPARE_S: f64 = 1.0;
/// However much time he has, he goes at a trot and waits there, m/s [E].
const TROT_MPS: f64 = JOG_IN_MPS;

/// After stepping on a force bag he keeps his heading and eases to rest. Integrate
/// only the moving part of the last tick so he stops v²/(2a) from the touch.
pub(super) fn run_on_step(pos: Vec3, vel: Vec3) -> (Vec3, Vec3) {
    let speed = vel.norm();
    if speed == 0.0 {
        return (pos, Vec3::ZERO);
    }
    let next = vel * ((speed - EASE_MPS2 * DT).max(0.0) / speed);
    let elapsed = DT.min(speed / EASE_MPS2);
    (pos + (vel + next) * (0.5 * elapsed), next)
}

impl Sim<'_> {
    /// A force can end the play mid-stride. Finish just the carrier and the ball in
    /// his hand with the same step, without advancing the game or emitting facts.
    pub(super) fn record_run_on(&mut self) {
        let Ball::Held { by } = self.ball else { return };
        let fd = &self.f[by];
        if fd.carry_stride != holder::CarryStride::RunOn {
            return;
        }
        let hand = self.ball_at(self.t).0 - fd.pos;
        let (mut t, mut pos, mut vel) = (self.t, fd.pos, fd.vel);
        while vel != Vec3::ZERO {
            (pos, vel) = run_on_step(pos, vel);
            t += DT;
            self.out.actors[by].1.push((t, pos));
            self.out.ball_track.push((t, pos + hand));
        }
    }

    /// How long fielder `i` has before the play can need him at his spot, s: until a ball on
    /// its first flight off the bat comes down, by his own latest read of it; for ever while a
    /// teammate holds the ball and every runner left stands on a base, all in plain sight.
    /// `None`: it may need him now.
    pub(super) fn time_in_hand(&self, i: usize) -> Option<f64> {
        // The man behind the ball is not needed there once it is fielded.
        if self.is_behind_ball(i) && !matches!(self.ball, Ball::Free { .. }) {
            return Some(f64::INFINITY);
        }
        match self.ball {
            Ball::Held { by } if by == i => {
                (i >= 6 && !self.f[i].dove && self.nobody_on()).then_some(f64::INFINITY)
            }
            Ball::Held { .. } => self.r.iter().all(at_rest).then_some(f64::INFINITY),
            // Nobody on: the throw is only bringing the ball in.
            Ball::Thrown { receiver, .. } => {
                (receiver != i && self.nobody_on()).then_some(f64::INFINITY)
            }
            Ball::Free { .. } => {
                self.off_bat()?;
                let fd = &self.f[i];
                let read = fd
                    .belief
                    .as_ref()
                    .filter(|_| fd.read_ball == self.ball_gen)?;
                // Down, or against the wall or over it.
                let down = read
                    .first_bounce()
                    .map(|b| b.0)
                    .into_iter()
                    .chain(read.walls.first().map(|w| w.0))
                    .fold(read.t_end(), f64::min);
                Some(down - self.t).filter(|&left| left > 0.0)
            }
        }
    }

    fn nobody_on(&self) -> bool {
        self.r.iter().all(|r| r.out || r.scored)
    }

    /// Outfielder `by` has caught a fly on the run and nobody is on base: he runs on, slowing
    /// down easily, and throws the ball in once his feet are under him.
    pub(super) fn runs_on(&mut self, by: usize) -> bool {
        let free = by >= 6 && !self.f[by].dove && self.nobody_on();
        let fd = &mut self.f[by];
        if !free || fd.vel.norm() <= throwing::PLANT_FREE_MPS {
            return false;
        }
        if fd.role == Role::Chase {
            go_idle(fd);
            fd.target = easy_stop(fd);
        }
        true
    }
}

/// Whether a runner is out of the play or stands on a base, as anyone can see.
fn at_rest(r: &Runner) -> bool {
    let bases = r.s / BASE_L;
    r.out
        || r.scored
        || (r.v == 0.0
            && r.overrun == OverrunPhase::None
            && r.slide.is_none()
            && (bases - bases.round()).abs() < 1e-6)
}

/// Where a man comes to rest who stops with no hurry.
pub(super) fn easy_stop(fd: &Fielder) -> Vec3 {
    let p = fd.pos + fd.vel * (fd.vel.norm() / (2.0 * EASE_MPS2));
    Vec3::new(p.x, p.y, 0.0)
}

/// The movement step of a man with no hurry to his spot; `None` if he has no time to lose: to
/// stop there easily would take him longer than he has. A man with no job goes on slowing down
/// as he began, also once the play is in a hurry. Never for a man who goes for the ball.
pub(super) fn easy_step(fd: &Fielder) -> Option<(Vec3, Vec3)> {
    if fd.role == Role::Chase {
        return None;
    }
    let d = m::hypot(fd.target.x - fd.pos.x, fd.target.y - fd.pos.y);
    let v = fd.vel.norm();
    // The braking that stops him on the spot from here, m/s².
    let need = v * v / (2.0 * d.max(1e-6));
    let slower = (v - need.min(BRAKE) * DT).max(0.0);
    let pulling_up = fd.role == Role::Idle && need >= 0.9 * EASE_MPS2;
    let want = match fd.in_hand {
        _ if pulling_up => slower,
        Some(left) if m::sqrt(2.0 * d / EASE_MPS2) <= left => {
            if need >= EASE_MPS2 {
                slower
            } else {
                pace(d, left - SPARE_S, fd.a.speed)
                    .min(m::sqrt(2.0 * EASE_MPS2 * d))
                    .max(v - EASE_MPS2 * DT)
            }
        }
        _ => return None,
    };
    Some(step_within(
        fd.pos,
        fd.vel,
        fd.target,
        &fd.a,
        true,
        0.0,
        f64::INFINITY,
        want,
    ))
}

/// The steady speed that, with an easy stop at the end, covers `d` in `t`: d/v + v/(2·EASE) = t.
/// At least a trot and at most `top`, which is also his speed when even that is too slow.
fn pace(d: f64, t: f64, top: f64) -> f64 {
    let slack = t * t - 2.0 * d / EASE_MPS2;
    if t <= 0.0 || slack < 0.0 {
        return top;
    }
    let v = if t.is_finite() {
        EASE_MPS2 * (t - m::sqrt(slack))
    } else {
        0.0
    };
    v.max(TROT_MPS).min(top)
}
