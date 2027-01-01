//! A throw to first that gets away from the first baseman (issue #133, agent-models §6.2, "The
//! overthrow"). The batter who has run through the bag looks for the ball, and goes on to second
//! from where he is if he believes he makes it.
use super::*;

/// He runs straight at second from where he turned until he is this near it, m; from there on
/// he is on the base path like any runner. Half the way: a runner who turns back does it before.
const OFF_LINE_M: f64 = 0.5 * BASE_L;
/// Off the base path his path coordinate stays at least this far past first, m: he is off the bag.
const OFF_BAG_M: f64 = 0.01;

/// One tick of a man running at `target` over open ground, from `pos` and `vel`: his heading
/// turns by at most `a_lat` over his speed, and he speeds up by the runner's law. Slow and
/// facing away he plants and stops first (the fielders' rule, agent-models §5.3). `stop`: he
/// comes to a halt on `target`.
fn open_run_step(
    pos: Vec3,
    vel: Vec3,
    target: Vec3,
    legs: (f64, f64),
    a_lat: f64,
    brake: f64,
    stop: bool,
) -> (Vec3, Vec3) {
    let (vmax, tau) = legs;
    let to = Vec3::new(target.x - pos.x, target.y - pos.y, 0.0);
    let d = to.norm();
    if d < 1e-9 {
        return (target, if stop { Vec3::ZERO } else { vel });
    }
    let dir = to * (1.0 / d);
    let speed = vel.norm();
    let cos = if speed > 1e-6 {
        vel.dot(dir) / speed
    } else {
        1.0
    };
    let v1 = if cos < STOP_REVERSE_COS && speed <= STOP_REVERSE_MPS {
        vel * ((speed - brake * DT).max(0.0) / speed)
    } else {
        // Turning a spot he cannot come round to at this speed takes a slower turn (§5.3).
        let sin = if cos >= 0.0 {
            m::sqrt((1.0 - cos * cos).max(0.0))
        } else {
            1.0
        };
        let mut want = if sin > 1e-6 {
            m::sqrt(a_lat * d / (2.0 * sin))
        } else {
            f64::INFINITY
        };
        if stop {
            want = want.min(m::sqrt(2.0 * brake * d));
        }
        let along = bb_agents::running::accel_speed(DT, speed, vmax, tau);
        let v = if along <= want {
            along
        } else {
            want.max(speed - brake * DT).min(along)
        };
        let heading = if speed > 1e-6 {
            vel * (1.0 / speed)
        } else {
            dir
        };
        let across = dir - heading * cos.clamp(-1.0, 1.0);
        let n = across.norm();
        let turn = a_lat * DT / speed.max(1e-6);
        // Facing dead away he turns to his left, toward the field.
        let side = if n > 1e-9 {
            across * (1.0 / n)
        } else {
            Vec3::new(-heading.y, heading.x, 0.0)
        };
        let angle = m::atan2(n, cos);
        if angle <= turn {
            dir * v
        } else {
            (heading * m::cos(turn) + side * m::sin(turn)) * v
        }
    };
    if stop && v1.dot(dir) * DT >= d {
        return (target, Vec3::ZERO);
    }
    (pos + v1 * DT, v1)
}

/// How long [`open_run_step`] takes to bring him to `target`.
fn open_run_time(
    mut pos: Vec3,
    mut vel: Vec3,
    target: Vec3,
    legs: (f64, f64),
    a_lat: f64,
    brake: f64,
    stop: bool,
) -> f64 {
    let mut t = 0.0;
    while t < 15.0 {
        let (p, v) = open_run_step(pos, vel, target, legs, a_lat, brake, stop);
        let to = Vec3::new(target.x - pos.x, target.y - pos.y, 0.0);
        let step = p - pos;
        // At the bag, or through it on this tick.
        if (p - target).norm() < 1e-6 || step.norm() >= to.norm() && step.dot(to) > 0.0 {
            return t + DT;
        }
        (pos, vel) = (p, v);
        t += DT;
    }
    t
}

impl Sim<'_> {
    /// His sideways grip turning at speed, m/s²: less on damp base paths.
    fn open_run_grip(&self) -> (f64, f64) {
        let brake = runner_brake(self.inp.field);
        (RUNNER_A_LAT * brake / BRAKE, brake)
    }

    /// Off the base path between first and second, his own time from here to base `b` (first
    /// or second). `None` for a runner on the path.
    pub(super) fn open_time_to(&self, k: usize, b: u8) -> Option<f64> {
        let r = &self.r[k];
        let (pos, vel) = r.off_line?;
        let (a_lat, brake) = self.open_run_grip();
        Some(open_run_time(
            pos,
            vel,
            base_pos(b),
            (r.vmax, r.tau),
            a_lat,
            brake,
            b == 1,
        ))
    }

    /// Off the base path between first and second, whether a tag cannot put him out: he is on
    /// the bag at first, or he has not yet turned far enough to have tried for second and the
    /// rules still protect his run through the bag (rules-spec §5.5). His path coordinate does
    /// not show it: it is near first while he is metres down the line. `None` on the path.
    pub(super) fn safe_off_line(&self, r: &Runner) -> Option<bool> {
        let (pos, _) = r.off_line?;
        let protected = matches!(&self.st.play, PlayState::Live(lp)
            if lp.runners.iter().any(|x| x.runner == r.id && x.overrun == bb_rules::Overrun::Protected));
        Some(protected || (pos - base_pos(1)).norm() < ON_BAG_TAG_M)
    }

    /// Past first on his run through the bag, the batter looks for a ball that has got loose:
    /// `RUNNER_CONTACT_REACT_S` after it did (`schedule_loose_look`), and again as he pulls up,
    /// where coaching has him look over his right shoulder for an overthrow. He looks too when he
    /// sees a rundown begin ahead of him (§6.4). He goes for second
    /// from where he is, at the speed he has, by the rule of every other base (§6.3).
    pub(super) fn overrun_look(&mut self, k: usize) {
        let loose = self.r[k]
            .loose_look_at
            .is_some_and(|at| self.t + 1e-9 >= at)
            && matches!(self.ball, Ball::Free { .. });
        let rundown = self.new_rundown_ahead(k);
        if !(loose || rundown) || self.r[k].over_m <= 0.0 {
            return;
        }
        // A runner ahead still holding second leaves him nothing to decide: he keeps watching.
        if self.awaiting_call(k) || self.base_uncleared_ahead(k, 2) {
            return;
        }
        if rundown {
            self.see_rundown_ahead(k);
        }
        let from = self.runner_pos(&self.r[k]);
        let line = base_pos(1) * (1.0 / base_pos(1).norm());
        let r = &mut self.r[k];
        r.loose_look_at = None;
        r.looked = (self.out.secured.len(), self.out.released.len());
        r.decisions += 1;
        let n = r.decisions;
        let vel = line
            * if r.overrun == OverrunPhase::Out {
                r.v
            } else {
                -r.v
            };
        let r = &self.r[k];
        let (a_lat, brake) = self.open_run_grip();
        let t_run = open_run_time(from, vel, base_pos(2), (r.vmax, r.tau), a_lat, brake, false);
        let mine = self.t + t_run;
        let t_ball = self.ball_time_to(k, 2, 2 * n + 1, mine) + self.race_tag_s(k, 1);
        let draw = rng(
            self.inp.seed,
            self.inp.play,
            r.id,
            Purpose::RunnerPerception,
            2 * n,
        )
        .truncated_normal(4.0);
        let adv = self
            .inp
            .advance
            .for_decision(r.start, 2, self.runner_outs(k));
        let go = adv.goes(
            t_ball - mine + RUNNER_TIMING_SIGMA_S * draw,
            &self.advance_values(k, 1, mine),
        );
        let r = &mut self.r[k];
        r.last_timing_draw = draw;
        if go {
            r.overrun = OverrunPhase::None;
            r.over_m = 0.0;
            r.goal = 2;
            r.s = BASE_L + OFF_BAG_M;
            (r.direction, r.v) = (1.0, 0.0);
            r.moving_since = self.t;
            r.off_line = Some((from, vel));
        }
    }

    /// One tick of a runner going to second from past first, or back to first from there. His
    /// path coordinate is his distance short of second, so the others see how far he has to go.
    pub(super) fn step_off_line(&mut self, k: usize) {
        let (a_lat, brake) = self.open_run_grip();
        let r = &mut self.r[k];
        let Some((pos, vel)) = r.off_line else { return };
        r.dive_to = None;
        let back = r.goal <= 1;
        let target = base_pos(if back { 1 } else { 2 });
        let (pos, vel) = open_run_step(pos, vel, target, (r.vmax, r.tau), a_lat, brake, back);
        if back && (pos - target).norm() < 1e-6 {
            r.off_line = None;
            (r.s, r.v, r.direction) = (BASE_L, 0.0, -1.0);
            let id = r.id;
            if r.start == 0
                && let Some(pair) = &mut self.bodies
            {
                pair.finish_turn_back();
                if self.measuring_runner() {
                    // Only the next shoe sweep can award the return.
                    return;
                }
            }
            self.r[k].last_base = 1;
            self.emit(Input::BaseTouched {
                t: self.t,
                agent: id,
                base: 1,
                holding_ball: false,
            });
            return;
        }
        let to = base_pos(2) - pos;
        let d = to.norm();
        let toward = vel.dot(to) / d;
        r.s = (2.0 * BASE_L - d).max(BASE_L + OFF_BAG_M);
        (r.v, r.direction) = (toward.abs(), if toward < 0.0 { -1.0 } else { 1.0 });
        r.off_line = Some((pos, vel));
        if !back && d <= OFF_LINE_M {
            // On the straight line to the bag from here, drawn off the path by less and less.
            r.blend = Some((r.s, 2.0 * BASE_L, pos - runner_path_pos(r.start, r.s)));
            r.off_line = None;
        }
    }
}
