//! Coming into a base (issue #119, agent-models §6.2, "Coming into a base"). A runner going to
//! second or third to stop there does not stop dead on the bag from a sprint. With nothing on
//! him he brakes onto it on his feet. Otherwise he runs in, takes his look where he must leave
//! his feet, and slides if he stays. A runner going home runs across the plate, and slides
//! across it when the play there is close (#135).
use super::*;

/// Coming into second or third to stop there (agent-models §6.2, "Coming into a base"). He
/// comes in standing, braking onto the bag, when by his own read the ball cannot be at the
/// base, with the tag when there is no force, until this long after he is planted on it,
/// s [E, unsourced]. On anything closer he runs in and slides.
pub(super) const STAND_IN_S: f64 = 0.5;
/// He gives up the base after it, and so may come in standing, if his chance there by the
/// look his next decision will use is under this [E, unsourced]. Above it he runs in to his
/// looks as before.
pub(super) const STAND_NO_GO_P: f64 = 0.2;
/// He leaves his feet at most this long before a run-through would reach the bag, s [E] (the
/// close force's gate, `throwing::sliding_into_second`: about 3.4 m at full speed; coaching
/// starts a feet-first slide 10 to 12 feet out; a slower man later, `slide_lead_m`)...
pub(super) const SLIDE_LEAD_S: f64 = 0.42;
/// ...going forward at least this fast, m/s [E] (the same gate). Slower, he stays on his feet.
pub(super) const SLIDE_MIN_MPS: f64 = 5.0;
/// Sliding, his body loses speed at this rate, m/s² [E, fitted, #805]: from 8 m/s the slide then
/// costs 0.10 s against running through. College players lost 0.09 s in the last 10 m, feet
/// first (Ficklin, Dapena & Brunfeldt 2016). The bodies of 14 MLB men who stopped 0.3 to 0.5 s
/// after the touch agree (docs/calibration/2026-12-27-past-the-base.md). It was 6, and the
/// slide cost 0.02 s.
pub(super) const SLIDE_DECEL: f64 = 9.0;
/// He leaves his feet late enough to touch the base at this speed or more, m/s [E].
pub(super) const SLIDE_TOUCH_MPS: f64 = 3.0;
/// How far ahead of his path coordinate his leading foot is in the slide, m [E]: the lead a
/// dive's hand has (`DIVE_REACH_M`).
pub const SLIDE_REACH_M: f64 = DIVE_REACH_M;
/// From his stop on the bag until he is up on it and can go again, s [E, unsourced: a pop-up
/// slide; a dive back takes `DIVE_BACK_UP_S`].
pub const SLIDE_UP_S: f64 = 0.6;

/// How far short of the base a man at speed `v` leaves his feet, m (agent-models §6.2, "Coming
/// into a base").
pub(super) fn slide_lead_m(v: f64) -> f64 {
    (SLIDE_LEAD_S * v).min(
        SLIDE_REACH_M + (v * v - SLIDE_TOUCH_MPS * SLIDE_TOUCH_MPS).max(0.0) / (2.0 * SLIDE_DECEL),
    )
}

/// How much later than a run through it a slide from speed `v` touches the base, s. Runners and
/// the coach at third count it when they decide to go (#805): where the play is close, he slides.
pub(super) fn slide_cost_s(v: f64) -> f64 {
    let lead = slide_lead_m(v);
    let touch = m::sqrt((v * v - 2.0 * SLIDE_DECEL * (lead - SLIDE_REACH_M)).max(0.0));
    ((v - touch) / SLIDE_DECEL - lead / v).max(0.0)
}

/// How a runner comes into the base he will stop on (agent-models §6.2, "Coming into a base").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ComeIn {
    /// Nothing is on him and the base after it is out of the question (or he has looked,
    /// stays, and is too slow to slide): he brakes onto the bag on his feet.
    Stand,
    /// The ball is out beyond the infield and he can round the bag a few steps and be back
    /// before it: he decides on the bag and, staying, stops on his turn past it (§6.2, "The
    /// turn at second and third").
    Turn,
    /// A play may be made on him, or he may yet go on: he runs in, looks where he must
    /// leave his feet, and slides if he stays. At home: nothing is on him, and he runs
    /// across the plate.
    RunIn,
    /// At home: the ball could be there with him, and he slides (§6.2, "Sliding home").
    Slide,
}

/// The way a runner from third is going as he crosses home, past which there is no base path.
pub(super) fn past_home_dir() -> Vec3 {
    let (third, home) = (base_pos(3), base_pos(4));
    (home - third) * (1.0 / (home - third).norm())
}

/// A runner's feet-first slide into the base ahead, from the moment he leaves his feet.
#[derive(Clone, Copy, Debug)]
pub(super) struct SlideIn {
    pub(super) base: u8,
    /// He chose to stay with his look before leaving his feet (a runner ahead not yet clear
    /// of the next base left him no choice to make: he looks when he is up).
    pub(super) looked: bool,
    /// When his foot touched the bag, once it has.
    pub(super) t_touch: Option<f64>,
    /// When his body stopped on the bag, once it has.
    pub(super) t_stop: Option<f64>,
    /// How far past home plate his body has slid, m (0 at a bag, which stops him).
    pub(super) past_m: f64,
    /// His record in `LiveOutput::runner_slides`, made as he leaves his feet.
    pub(super) rec: usize,
}

/// One runner's slide into a base, for the timeline (agent-models §6.2, "Coming into a
/// base"), recorded as he leaves his feet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RunnerSlide {
    pub agent: AgentId,
    pub base: u8,
    /// He left his feet: when, and where he was.
    pub t_leave: f64,
    pub from: Vec3,
    /// His foot touched the bag (infinite if he was put out or the play ended first).
    pub t_touch: f64,
    /// His body stopped: on the bag, past home plate, or where he was put out or the play
    /// ended. (At home it is known at the touch: he slides on to a stop, play or no play.)
    pub t_end: f64,
    pub at_end: Vec3,
    /// He is up: `SLIDE_UP_S` after the end.
    pub t_up: f64,
    /// He goes in head first (`past_base`). Known only in a recorded play.
    pub head_first: bool,
}

impl Sim<'_> {
    /// How far runner `r` has left to run to his goal base ahead, m: along the line, or
    /// along his path round the bag if he is on it.
    pub(super) fn run_to_goal_m(r: &Runner) -> f64 {
        let u = r.s - r.goal as f64 * BASE_L;
        match r.round {
            Some(p) if p.bag == r.goal => p.run_len(u, 0.0),
            Some(p) if p.bag + 1 == r.goal => p.run_len(r.s - p.bag as f64 * BASE_L, BASE_L),
            _ => -u,
        }
    }

    /// Whether runner `k` is running forward to second or third on his feet, short of it (in
    /// a rundown too, breaking for the base ahead): the state in which he chooses how to come
    /// into it.
    pub(super) fn coming_to_goal(&self, k: usize) -> bool {
        (2..=3).contains(&self.r[k].goal) && self.running_in(k)
    }

    /// Whether runner `k` is running forward to his goal on his feet, short of it and past the
    /// base before it.
    fn running_in(&self, k: usize) -> bool {
        let r = &self.r[k];
        let g = r.goal;
        g >= 1
            && !(r.out
                || r.scored
                || r.hold_s.is_some()
                || r.turn_s.is_some()
                || r.tag_up
                || r.retouch
                || r.waiting
                || r.reading_contact)
            && r.overrun == OverrunPhase::None
            && r.dive.is_none()
            && r.dive_to.is_none()
            && r.direction > 0.0
            && r.s < g as f64 * BASE_L - 1e-6
            && r.s > (g - 1) as f64 * BASE_L - 1e-6
    }

    /// Runner `k`, running forward to second or third, chooses how he comes into it
    /// (agent-models §6.2, "Coming into a base"), where a standing stop must begin and again
    /// whenever the play shows him something new (a ball secured or thrown). He comes in
    /// standing, braking onto the bag, if three things hold by his own read: he has the room
    /// to stop, the ball cannot be at this base (with the tag, when no force is on him) until
    /// `STAND_IN_S` after he could be planted on it, and the base after it is out of the
    /// question (`gives_up_next`). If not he runs in, and looks where he must leave his feet
    /// (`runner_look_before_slide`). He reads the play with the look his next decision will
    /// use, so the choice takes no draw of its own.
    pub(super) fn runner_come_in(&mut self, k: usize) {
        if self.r[k].goal == 4 {
            self.runner_come_home(k);
            return;
        }
        if !self.coming_to_goal(k) || self.r[k].rundown.is_some() {
            self.r[k].come_in = None;
            return;
        }
        let r = &self.r[k];
        let g = r.goal;
        let seen = (self.out.secured.len(), self.out.released.len());
        // A turn he chose ends when he sees a runner ahead stop on the next base: he has nowhere
        // to turn to, and he chooses again while he can still brake or slide.
        let turn_shut =
            r.come_in.is_some_and(|c| c.1 == ComeIn::Turn) && self.base_stood_on_ahead(k, g + 1);
        if r.come_in.is_some_and(|c| c.0 == g && c.2 == seen) && !turn_shut {
            return;
        }
        // At a walk there is nothing to choose: he steps onto the bag.
        if r.come_in.is_none_or(|c| c.0 != g) && r.v <= APPROACH_MIN_MPS {
            self.r[k].come_in = None;
            return;
        }
        let brake = runner_brake(self.inp.field);
        let d = Self::run_to_goal_m(r);
        let stop_m = r.v * r.v / (2.0 * brake);
        // Not yet where a standing stop must begin (two ticks to spare): nothing to choose.
        if r.come_in.is_none_or(|c| c.0 != g) && d > stop_m + 2.0 * r.v * DT {
            self.r[k].come_in = None;
            return;
        }
        let room = d + 0.05 >= stop_m;
        let looked = r.slide_look.is_some_and(|l| l.0 == g);
        // Is anything on him? His braked arrival against his read of the ball.
        let quiet = room && {
            let t_stand = run_time_to_stop(d, r.v, r.vmax, r.tau, brake);
            let forced_here = g == r.start + 1 && self.runner_forced(k, k);
            let tag_s = if forced_here {
                0.0
            } else {
                self.inp.tag_up.typical_tag_s + tag_extra_at(g)
            };
            let t_ball =
                self.ball_time_to(k, g, 2 * (r.decisions + 1) + 1, self.t + t_stand) + tag_s;
            t_ball - (self.t + t_stand) >= STAND_IN_S
        };
        let choice = if !looked && self.takes_turn(k, d) {
            // Room to round it and come back: he sees the play from past the bag.
            ComeIn::Turn
        } else if room && looked && r.v < SLIDE_MIN_MPS {
            // Past his look and staying, too slow to slide: he brakes onto the bag.
            ComeIn::Stand
        } else if !looked && quiet && self.gives_up_next(k) {
            // Nothing on him, and nowhere to go on to.
            ComeIn::Stand
        } else {
            // A play may be made on him, he may yet go on, or he has no room left to stop.
            ComeIn::RunIn
        };
        self.r[k].come_in = Some((g, choice, seen));
    }

    /// Runner `k`, running home, chooses to slide or to run across the plate (agent-models
    /// §6.2, "Sliding home"), where he must leave his feet (`slide_lead_m`) and again whenever
    /// the play shows him something new (a ball secured or thrown). He slides if by his read
    /// the ball could be at the plate before him or less than `STAND_IN_S` after him: he does
    /// not count on the time the tag takes ("when in doubt slide"). Nobody can play on him
    /// while the batted ball is still in the air. The read is the look his next decision
    /// would use, so the choice takes no draw of its own.
    fn runner_come_home(&mut self, k: usize) {
        let r = &self.r[k];
        let d = Self::run_to_goal_m(r);
        if !self.running_in(k)
            || r.v < SLIDE_MIN_MPS
            || d > slide_lead_m(r.v) + DT * r.v
            || self.ball_still_up()
        {
            self.r[k].come_in = None;
            return;
        }
        let seen = (self.out.secured.len(), self.out.released.len());
        if r.come_in.is_some_and(|c| c.0 == 4 && c.2 == seen) {
            return;
        }
        let t_home = self.t + d / r.v;
        let t_ball = match self.ball {
            // In a fielder's hands: straight from him, thrown or carried, whomever he may
            // play on.
            Ball::Held { by } => {
                let (look, arm) = (self.observe_holder(by), self.arm_read(k, by));
                let (release, flight) = self.held_throw_read(by, look, 4, arm);
                let carried = run_time(look.pos.norm(), TYPICAL_RUNNER_SPEED, RUNNER_TAU);
                (release + flight).min(self.t + carried)
            }
            _ => self.ball_time_to(k, 4, 2 * (r.decisions + 1) + 1, t_home),
        };
        let choice = if t_ball - t_home < STAND_IN_S {
            ComeIn::Slide
        } else {
            ComeIn::RunIn
        };
        self.r[k].come_in = Some((4, choice, seen));
    }

    /// Whether runner `k`, `d` m short of second or third, takes a turn past it (agent-models
    /// §6.2, "The turn at second and third"), as the batter-runner does at first: the ball he
    /// sees is out beyond the infield and not on its way to this base (the same test as for
    /// rounding it), no runner ahead stands on the next base or slides into it, and by his
    /// read, from the speed he will cross the bag at, he is back on it before the ball and a
    /// tag.
    pub(super) fn takes_turn(&self, k: usize, d: f64) -> bool {
        let r = &self.r[k];
        let g = r.goal;
        let p = self.ball_at(self.t).0;
        // One who slides into the next base stays there, as he can see.
        let slid_ahead = self
            .r
            .iter()
            .any(|o| o.id != r.id && o.start > r.start && o.slide.is_some_and(|s| s.base == g + 1));
        if m::hypot(p.x, p.y) <= INFIELD_BREAK_R || slid_ahead || self.base_stood_on_ahead(k, g + 1)
        {
            return false;
        }
        let thrown_to = match self.ball {
            Ball::Thrown { .. } if g == 3 => {
                Some(self.thrown_read(k, 2 * (r.decisions + 1) + 1).dest)
            }
            Ball::Thrown { to_base, .. } => Some(to_base),
            _ => None,
        };
        if thrown_to == Some(g) {
            return false;
        }
        let v_bag = r.v.min(tight_turn_speed());
        let t_bag = self.t + 2.0 * d / (r.v + v_bag);
        self.turn_depth(k, g, t_bag, v_bag, r.decisions + 1)
            .is_some()
    }

    /// Whether runner `k` gives up the base after his goal, by the look his next decision will
    /// use (agent-models §6.2, "Coming into a base"). A runner ahead standing on it holds it.
    /// His chance there is under `STAND_NO_GO_P`: it is out of the question. Or the batted
    /// ball is still in the air and he would not go on, by this read or because a runner
    /// ahead has not cleared it: no play can be made on him before the ball comes down, so
    /// he does not slide. He looks again when he is planted.
    pub(super) fn gives_up_next(&self, k: usize) -> bool {
        let r = &self.r[k];
        let next = r.goal + 1;
        // A runner ahead standing on it holds it. One still on his way to it or through it
        // may yet clear it: that is not giving it up.
        if self.base_stood_on_ahead(k, next) {
            return true;
        }
        let t_run = run_time_rounding(r.s, next as f64 * BASE_L, r.v, r.vmax, r.tau, r.round)
            + slide_cost_s(r.vmax);
        let t_ball = self.ball_time_to(k, next, 2 * (r.decisions + 1) + 1, self.t + t_run)
            + self.inp.tag_up.typical_tag_s
            + tag_extra_at(next);
        let adv = self
            .inp
            .advance
            .for_decision(r.start, next, self.runner_outs(k));
        let margin = t_ball - (self.t + t_run);
        adv.p_safe(margin) < STAND_NO_GO_P
            || (self.ball_still_up()
                && (self.base_uncleared_ahead(k, next)
                    || !adv.goes(margin, &self.advance_values(k, r.goal, self.t + t_run))))
    }

    /// Running in to second or third, the runner takes his look on arriving at the last place
    /// from which he can still stop the way he will, not on the bag (agent-models §6.2, "Coming
    /// into a base"): fast enough to slide, where he must leave his feet, `slide_lead_m` short
    /// of it; slower, where a standing stop must begin. From there he can still go on round
    /// the bag. Staying, he slides, or brakes onto the bag. Deciding on the bag, he stopped
    /// dead on it from a run. A runner ahead not yet clear of the next base leaves him nothing
    /// to decide: he looks when he is up, or planted. In a rundown he does not slow: too slow
    /// to slide, he runs onto the bag as before.
    pub(super) fn runner_look_before_slide(&mut self, k: usize) {
        if self.r[k].slide_look.is_some_and(|l| l.0 != self.r[k].goal) {
            self.r[k].slide_look = None;
        }
        if !self.coming_to_goal(k) {
            return;
        }
        let r = &self.r[k];
        let g = r.goal;
        if r.slide_look.is_some() || r.come_in.is_some_and(|c| c.0 == g && c.1 != ComeIn::RunIn) {
            return;
        }
        // One tick to spare before the take-off; two before the brake point (`runner_come_in`).
        let within = if r.v >= SLIDE_MIN_MPS {
            slide_lead_m(r.v) + DT * r.v
        } else if r.v > APPROACH_MIN_MPS && r.rundown.is_none() {
            r.v * r.v / (2.0 * runner_brake(self.inp.field)) + 2.0 * r.v * DT
        } else {
            return;
        };
        let d = Self::run_to_goal_m(r);
        if d > within {
            return;
        }
        // Not yet asked how he comes in (`runner_come_in`, later this tick), and he will turn.
        if r.come_in.is_none_or(|c| c.0 != g) && r.rundown.is_none() && self.takes_turn(k, d) {
            return;
        }
        let decides = !self.base_uncleared_ahead(k, g + 1);
        self.r[k].slide_look = Some((g, decides));
        if decides {
            self.runner_decide(k, g);
        }
    }

    /// Runner `k` leaves his feet to slide into his goal (agent-models §6.2, "Coming into a
    /// base"): recorded from this moment.
    pub(super) fn start_slide(&mut self, k: usize) {
        let rec = self.out.runner_slides.len();
        let at = self.runner_pos(&self.r[k]);
        let r = &mut self.r[k];
        let looked = r.slide_look.is_some_and(|l| l.0 == r.goal && l.1);
        r.slide = Some(SlideIn {
            base: r.goal,
            looked,
            t_touch: None,
            t_stop: None,
            past_m: 0.0,
            rec,
        });
        r.come_in = None;
        r.dive_to = None;
        self.out.runner_slides.push(RunnerSlide {
            agent: r.id,
            base: r.goal,
            t_leave: self.t,
            from: at,
            t_touch: f64::INFINITY,
            t_end: f64::INFINITY,
            at_end: at,
            t_up: f64::INFINITY,
            head_first: false,
        });
    }

    /// One tick of runner `k`'s slide into the base ahead (agent-models §6.2, "Coming into a
    /// base"): his body loses speed at `SLIDE_DECEL`, his leading foot `SLIDE_REACH_M` ahead of
    /// it touches the bag, his body comes on to the bag and stops there, and he is up
    /// `SLIDE_UP_S` later. From the touch he is on the base. He makes no decision until he is
    /// up, standing on the bag at rest; that is his look on arriving.
    ///
    /// At home nothing stops him: he slides on past the plate at the same rate, and he is done.
    pub(super) fn step_slide(&mut self, k: usize) {
        let Some(sl) = self.r[k].slide else { return };
        if sl.base == 4 && sl.t_touch.is_some() {
            self.slide_past_home(k);
            return;
        }
        let bs = sl.base as f64 * BASE_L;
        let now = self.t;
        if let Some(t_stop) = sl.t_stop {
            if now + 1e-9 < t_stop + SLIDE_UP_S {
                return;
            }
            let r = &mut self.r[k];
            r.slide = None;
            r.come_in = None;
            r.v = 0.0;
            r.set_start = None;
            r.turned_back = None;
            r.early_look = None;
            r.slide_look = None;
            // He looked before he left his feet. If a runner ahead left him no choice then,
            // this is his look on arriving. Anything new since is a new look from the base.
            if !sl.looked && r.goal == sl.base && !self.awaiting_call(k) {
                self.runner_decide(k, sl.base);
            }
            return;
        }
        let r = &mut self.r[k];
        // (A slide never stops short of the bag: he keeps the speed to reach it.)
        let v = (r.v - SLIDE_DECEL * DT).max(1.0);
        let lam = match r.round {
            Some(p) if p.bag == sl.base || p.bag + 1 == sl.base => {
                p.lam(r.s - p.bag as f64 * BASE_L)
            }
            _ => 1.0,
        };
        let prev = r.s;
        r.s = (prev + v * DT / lam).min(bs);
        r.v = v;
        r.direction = 1.0;
        if let Some((from, target, _)) = r.blend
            && (target - r.s) * (target - from) <= 1e-12
        {
            r.blend = None;
        }
        let (id, touch_now) = (r.id, sl.t_touch.is_none() && r.s + SLIDE_REACH_M >= bs);
        if touch_now {
            r.last_base = sl.base;
            r.turns = 0;
            if let Some(x) = r.slide.as_mut() {
                x.t_touch = Some(now);
            }
            self.out.runner_slides[sl.rec].t_touch = now;
            if sl.base == 4 {
                // The run is in, and where he comes to rest is settled.
                r.scored = true;
                let past = (r.v * r.v / (2.0 * SLIDE_DECEL) - (bs - r.s)).max(0.0);
                let t_end = now + r.v / SLIDE_DECEL;
                let rec = &mut self.out.runner_slides[sl.rec];
                (rec.t_end, rec.t_up) = (t_end, t_end + SLIDE_UP_S);
                rec.at_end = base_pos(4) + past_home_dir() * past;
            }
            self.emit(Input::BaseTouched {
                t: now,
                agent: id,
                base: sl.base,
                holding_ball: false,
            });
            if self.done || self.r[k].out {
                return;
            }
        }
        let r = &mut self.r[k];
        if sl.base < 4 && r.s >= bs {
            // His body is on the bag: it stops him.
            r.v = 0.0;
            r.round = None;
            r.blend = None;
            if let Some(x) = r.slide.as_mut() {
                x.t_stop = Some(now);
            }
            let at = self.runner_pos(&self.r[k]);
            let rec = &mut self.out.runner_slides[sl.rec];
            (rec.t_end, rec.at_end, rec.t_up) = (now, at, now + SLIDE_UP_S);
        }
    }

    /// One tick of a runner's slide on over the plate after his foot has touched it.
    fn slide_past_home(&mut self, k: usize) {
        let r = &mut self.r[k];
        if !r.scored {
            // Sent back after a catch: he is up, and on his way.
            (r.slide, r.v) = (None, 0.0);
            return;
        }
        let v = (r.v - SLIDE_DECEL * DT).max(0.0);
        let step = 0.5 * (r.v + v) * DT;
        let to_home = (4.0 * BASE_L - r.s).max(0.0).min(step);
        r.s += to_home;
        r.v = v;
        if let Some(x) = r.slide.as_mut() {
            x.past_m += step - to_home;
        }
    }

    /// A slide that ends before his body is on the bag (put out, or the play over): his record
    /// ends at `t` where he is.
    pub(super) fn end_slide_short(&mut self, k: usize, t: f64) {
        let Some(sl) = self.r[k].slide.filter(|s| s.t_stop.is_none()) else {
            return;
        };
        let at = self.runner_pos(&self.r[k]);
        let rec = &mut self.out.runner_slides[sl.rec];
        if rec.t_end.is_finite() {
            return;
        }
        (rec.t_end, rec.at_end, rec.t_up) = (t, at, t + SLIDE_UP_S);
    }
}
