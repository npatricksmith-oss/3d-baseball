//! The runners behind a runner caught in a rundown (agent-models §6.4, "The runners behind a
//! rundown"; issue #134). They see it begin, take the man in it to be as good as out when the
//! ball beats him to both bases, and go for the next base while the ball is busy with him.
use super::*;
use crate::play::FIELDER_TAU_S;

impl Sim<'_> {
    /// The nearest runner ahead of runner `k` who is in a rundown everyone sees.
    fn in_rundown_ahead(&self, k: usize) -> Option<usize> {
        let start = self.r[k].start;
        (0..self.r.len())
            .filter(|&j| {
                let o = &self.r[j];
                o.rundown.is_some() && o.start > start && !o.scored && !self.runner_sees_out(k, o)
            })
            .min_by_key(|&j| self.r[j].start)
    }

    /// Whether runner `k` saw a rundown begin ahead of him `RUNNER_CONTACT_REACT_S` ago or more
    /// and has not looked at it yet.
    pub(super) fn new_rundown_ahead(&self, k: usize) -> bool {
        self.in_rundown_ahead(k).is_some_and(|j| {
            let since = self.r[j].rundown_since;
            self.t + 1e-9 >= since + RUNNER_CONTACT_REACT_S
                && self.r[k].rundown_ahead.is_none_or(|(t0, _)| t0 != since)
        })
    }

    /// Runner `k` watches a rundown ahead of him: once he has seen it begin that is something
    /// new, and he decides again; at each look he judges whether the man in it is as good as
    /// out.
    pub(super) fn watch_rundown_ahead(&mut self, k: usize) {
        let Some(j) = self.in_rundown_ahead(k) else {
            self.r[k].rundown_ahead = None;
            return;
        };
        let new = self.new_rundown_ahead(k);
        let seen = (self.out.secured.len(), self.out.released.len());
        if self.r[k].overrun != OverrunPhase::None
            || !new && (self.r[k].rundown_ahead.is_none() || self.r[k].looked == seen)
        {
            return;
        }
        self.judge_rundown_ahead(k, j);
        if new {
            self.r[k].looked = (usize::MAX, usize::MAX);
        }
    }

    /// Runner `k` judges the rundown of runner `j` ahead of him, for the look he takes now.
    pub(super) fn judge_rundown_ahead(&mut self, k: usize, j: usize) {
        let sub = 2 * (self.r[k].decisions + 1) + 1;
        let trapped = match &self.ball {
            Ball::Held { by } => {
                let (look, arm) = (self.observe_holder(*by), self.arm_read(k, *by));
                self.trapped_chance(j, &|b| {
                    let (release, flight) = self.held_throw_read(*by, look, b, arm);
                    release + flight
                })
            }
            Ball::Thrown { .. } => {
                let read = self.thrown_read(k, sub);
                self.trapped_chance(j, &|b| read.time_to(b))
            }
            Ball::Free { .. } => 0.0,
        };
        self.r[k].rundown_ahead = Some((self.r[j].rundown_since, trapped > 0.5));
    }

    /// The rundown runner `k` has just seen begin, if he takes it in on his way past first.
    pub(super) fn see_rundown_ahead(&mut self, k: usize) {
        if let Some(j) = self.in_rundown_ahead(k) {
            self.judge_rundown_ahead(k, j);
        }
    }

    /// Whether runner `k` takes runner `o` ahead of him, in a rundown, to be as good as out: he
    /// leaves the base behind him to `k`.
    pub(super) fn as_good_as_out(&self, k: usize, o: &Runner) -> bool {
        o.rundown.is_some()
            && self.r[k]
                .rundown_ahead
                .is_some_and(|(t0, gone)| gone && t0 == o.rundown_since)
    }

    /// The chance, as anyone can see it, that runner `j` in a rundown reaches neither base: the
    /// smaller of the chances that the ball and the tag beat a typical runner there, from where
    /// he is and how he is moving. `ball(b)` is when the ball can be at base `b`. A base the man
    /// with the ball stands in the way of he cannot reach.
    fn trapped_chance(&self, j: usize, ball: &dyn Fn(u8) -> f64) -> f64 {
        let r = &self.r[j];
        let Some(lo) = r.rundown else { return 0.0 };
        let fwd = r.direction * r.v;
        let holder = self.holder_on_line(lo);
        let chance = |b: u8, v: f64| {
            let blocked = holder.is_some_and(|s| if b == lo { s < r.s } else { s > r.s });
            if blocked {
                return 1.0;
            }
            let there = self.t + runner_eta((b as f64 * BASE_L - r.s).abs(), v);
            let tag = self.inp.tag_up.typical_tag_s + tag_extra_at(b);
            phi((there - ball(b) - tag) / RACE_SIGMA_S)
        };
        chance(lo, -fwd).min(chance(lo + 1, fwd))
    }

    /// Where the man with the ball is along the base line from `lo` to the next base (path
    /// coordinate), if he stands between the two within `RUNDOWN_LANE_M` of it.
    fn holder_on_line(&self, lo: u8) -> Option<f64> {
        let Ball::Held { by } = self.ball else {
            return None;
        };
        let (a, b, p) = (base_pos(lo), base_pos(lo + 1), self.f[by].pos);
        let along = ((p.x - a.x) * (b.x - a.x) + (p.y - a.y) * (b.y - a.y)) / BASE_L;
        let off = ((p.x - a.x) * (b.y - a.y) - (p.y - a.y) * (b.x - a.x)).abs() / BASE_L;
        (off <= RUNDOWN_LANE_M && (0.0..=BASE_L).contains(&along))
            .then_some(lo as f64 * BASE_L + along)
    }

    /// When runner `k` believes the ball can be at base `b`, with a fielder holding it who is
    /// running down a runner ahead: only once that is over, by a throw from where it ends. The
    /// fielders give the rundown up for a play on him only when it is worth more to them by
    /// their own rule (§5.6), and then, or with no rundown, this is `None`. `direct(base)` is his
    /// belief of a throw straight to a base; `my_at` is when he would reach `b`.
    pub(super) fn after_rundown(
        &self,
        k: usize,
        b: u8,
        my_at: f64,
        direct: &dyn Fn(u8) -> f64,
    ) -> Option<f64> {
        let j = self.in_rundown_ahead(k)?;
        let Ball::Held { by } = self.ball else {
            return None;
        };
        let r = &self.r[j];
        let lo = r.rundown?;
        let p = self.trapped_chance(j, direct);
        // He runs from the ball: toward the base on the other side of him.
        let line = base_pos(lo + 1) - base_pos(lo);
        let holder = lo as f64 * BASE_L + (self.f[by].pos - base_pos(lo)).dot(line) / BASE_L;
        let (far, sign) = if holder <= r.s {
            (lo + 1, 1.0)
        } else {
            (lo, -1.0)
        };
        let outs = self.runner_outs(k);
        let tag = self.inp.tag_up.typical_tag_s + tag_extra_at(b);
        let on_me = phi((my_at - direct(b) - tag) / RACE_SIGMA_S);
        let mine = if on_me > RACE_MIN_P {
            on_me * on_me * out_weight_at(b, outs, false)
        } else {
            0.0
        };
        if p <= RACE_MIN_P || p * p * out_weight_at(far, outs, false) < mine {
            return None;
        }
        // It ends when the man with the ball catches him, or at the base he runs to.
        let away = sign * r.direction * r.v;
        let vel = sign * self.f[by].vel.dot(line) / BASE_L;
        let gap = sign * (r.s - holder);
        let to_far = (far as f64 * BASE_L - r.s).abs();
        let reach = throwing::ChoiceParams::default().tag_reach_m;
        let (mut t, mut ran) = (0.0, 0.0);
        while ran < to_far
            && gap + ran - run_dist_from(t, vel, TYPICAL_SPEED, FIELDER_TAU_S) > reach
        {
            t += DT;
            ran = runner_dist_from(t, away, TYPICAL_RUNNER_SPEED, RUNNER_TAU);
        }
        let at = path_pos(r.s + sign * ran.min(to_far));
        Some(self.t + t + busy_then_to(at, b))
    }

    /// [`Sim::after_rundown`] with a throw of the rundown in the air, by his `read` of it: the
    /// man who takes it has the runner coming at him, or runs him back the other way.
    pub(super) fn after_rundown_throw(&self, k: usize, b: u8, read: &ThrownRead) -> Option<f64> {
        let r = &self.r[self.in_rundown_ahead(k)?];
        let lo = r.rundown?;
        if read.dest != lo && read.dest != lo + 1 {
            return None;
        }
        let v = r.direction * r.v * if read.dest == lo { -1.0 } else { 1.0 };
        let (end, v) = if v > 0.0 {
            (read.dest, v)
        } else {
            (2 * lo + 1 - read.dest, -v)
        };
        let over = self.t + runner_eta((end as f64 * BASE_L - r.s).abs(), v);
        Some(read.t_arrive.max(over) + busy_then_to(base_pos(end), b))
    }
}

/// How soon the man who has just put a runner out at `at` can have the ball at base `b`: he
/// throws it there, or runs there with it if that is sooner.
fn busy_then_to(at: Vec3, b: u8) -> f64 {
    let d = (base_pos(b) - at).norm();
    (RELAY_READ_S + typical_throw_on_time(d, b)).min(run_time(d, TYPICAL_SPEED, FIELDER_TAU_S))
}
