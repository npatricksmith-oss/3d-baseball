//! How a runner comes round a base (agent-models §6.2, "Rounding a base"): when he swings out
//! for his turn, and whether the batter-runner takes first at the speed of his path (#651).
use super::*;

/// The last place on his way to a base where a runner chooses to swing out for it, m before the
/// bag: where the swing of the narrower path of 2026-12-08 began.
const LAST_SWING_LOOK_M: f64 = 15.3;
/// How far he runs between two such looks, m [E].
const SWING_LOOK_M: f64 = 2.0;

impl Sim<'_> {
    /// Whether runner `k`, on his way to his goal, swings out for it by his own read: the ball
    /// is not out beyond the infield yet, but he sees that it will be picked up there. Before,
    /// he ran straight at the bag on such a ball and braked for a square turn. He looks on
    /// his way (`swing_look`): the batter goes out into foul ground well before first (Nathan,
    /// 2026-12-26).
    pub(super) fn swings_out(&self, k: usize) -> bool {
        let r = &self.r[k];
        if !(1..=3).contains(&r.goal)
            || r.round.is_some_and(|p| p.bag == r.goal)
            || r.direction < 0.0
            || !self.swing_look(k)
        {
            return false;
        }
        if !matches!(self.ball, Ball::Free { .. }) {
            return self.play_at_third_or_home(k);
        }
        // The look his next decision will use: this choice takes no draw of its own.
        let pred = self.runner_predict(k, 2 * (r.decisions + 1) + 1);
        self.believed_field_intercept(&pred)
            .is_none_or(|(_, p)| m::hypot(p.x, p.y) > INFIELD_BREAK_R)
    }

    /// How wide a circle runner `k` wants round his goal base if he takes his path round it now
    /// (`rounds`), m: as wide as his speed asks if by his own read he may go on past it (Nathan,
    /// 2026-12-26: the batter goes out wide when he plans to take second), else the narrow one of
    /// a man who only comes round to look. On the narrow one he asks again at each of his looks
    /// on the way (`swing_look`).
    pub(super) fn goal_radius(&self, k: usize, rounds: bool) -> f64 {
        let r = &self.r[k];
        let asks = r.round.is_none_or(|p| p.bag < r.goal) || self.swing_look(k);
        let may_go = rounds && asks && self.coming_to_round(k) && !self.gives_up_next(k);
        round_path::goal_radius(r.vmax, may_go)
    }

    /// Whether runner `k` looks this tick whether to swing out for his goal: every `SWING_LOOK_M`
    /// of his way, the last time `LAST_SWING_LOOK_M` before the bag.
    fn swing_look(&self, k: usize) -> bool {
        let r = &self.r[k];
        let (u, step) = (r.s - r.goal as f64 * BASE_L, r.v * DT);
        let look = |u: f64| ((u + LAST_SWING_LOOK_M) / SWING_LOOK_M).ceil();
        u - step <= -LAST_SWING_LOOK_M && look(u) != look(u - step)
    }

    /// Whether runner `k` is on his way forward to first, second or third as his goal, past the
    /// base before it.
    fn coming_to_round(&self, k: usize) -> bool {
        let r = &self.r[k];
        (1..=3).contains(&r.goal)
            && r.direction > 0.0
            && r.v > 0.0
            && r.s > (r.goal - 1) as f64 * BASE_L
            && r.s < r.goal as f64 * BASE_L
    }

    /// Whether the batter-runner, coming to first, sees the play go to a runner at third or home
    /// (a throw he reads as going there, a throw taken there, or a rundown between the two), and
    /// believes, with his caution, that the ball cannot come back to first before him. He then
    /// has nothing to run through the bag for, and rounds it (agent-models §6.2, the turn; #134).
    pub(super) fn play_at_third_or_home(&self, k: usize) -> bool {
        let r = &self.r[k];
        if r.start != 0 || r.goal != 1 {
            return false;
        }
        let sub = 2 * (r.decisions + 1) + 1;
        let there = match &self.ball {
            Ball::Free { .. } => false,
            Ball::Thrown { .. } => self.thrown_read(k, sub).dest >= 3,
            Ball::Held { by } => {
                let f = &self.f[*by];
                self.r.iter().any(|o| o.rundown == Some(3))
                    || f.catch_received_throw
                        && (3..=4).any(|b| (f.pos - base_pos(b)).norm() <= RECEIVE_REACH)
            }
        };
        if !there {
            return false;
        }
        let at = self.t + runner_time_from(BASE_L - r.s, r.direction * r.v, r.vmax, r.tau);
        let adv = &self.inp.advance;
        (self.ball_time_to(k, 1, sub, at) - at) / adv.sigma_race_s - adv.caution_z >= 0.0
    }

    /// Whether the batter-runner, on his path round first, comes through it at the path's
    /// speed instead of slowing to the tight turn's. He chooses once, where slowing would
    /// have to start: from that speed he must have a turn he gets back from before the ball,
    /// by his own read and with his caution (`turn_depth`).
    pub(super) fn hard_turn(&mut self, k: usize) -> bool {
        let r = &self.r[k];
        let u = r.s - BASE_L;
        let Some(path) = r.round.filter(|p| p.bag == 1) else {
            return false;
        };
        if r.start != 0 || r.goal != 1 || u >= 0.0 {
            return false;
        }
        if let Some(hard) = r.hard_turn {
            return hard;
        }
        let vt = tight_turn_speed();
        let d = path.run_len(u, 0.0);
        if d > (r.v * r.v - vt * vt) / (2.0 * BRAKE) + 2.0 * r.v * DT {
            return false;
        }
        let v = r.v.min(path.bag_speed());
        let t_bag = self.t + 2.0 * d / (r.v + v);
        let hard = self.turn_depth(k, 1, t_bag, v, r.decisions + 1).is_some();
        self.r[k].hard_turn = Some(hard);
        hard
    }
}
