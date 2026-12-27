//! The first baseman leaves a ground ball to the second baseman (Nathan's saved play 3647/19,
//! #152; agent-models §5.7, "The first baseman and first base"). He goes for every ground ball on
//! his side that he can reach, unless it is close enough to the second baseman that he expects
//! that man to field it and throw to first, where he himself should then be.
use super::*;

const B1: usize = 2;
const B2: usize = 3;
/// A ball this close to him he takes himself, whoever else could, m [E]: about a step and his
/// reach. MLB 2024 first basemen field 82% to 89% of the ground balls within 10 ft of them, and
/// 65% from 10 to 15 ft to their right (Savant's outs-above-average plays; the note).
const OWN_BALL_M: f64 = 3.0;

/// The second baseman must have this much time in hand, s [E]: about the spread of an infielder's
/// read of when a ground ball gets to him, one second before it does. Without it the first
/// baseman left balls that he had himself to a man who came up a step short.
const HIS_SPARE_S: f64 = 0.2;

impl Sim<'_> {
    /// By the first baseman's own read, the second baseman fields this ground ball on his feet
    /// with [`HIS_SPARE_S`] in hand, and his throw beats the batter to first with [`SAFE_MARGIN_S`] to spare. He judges the
    /// second baseman from where that man is and how he moves, at his known speed, exchange and
    /// arm, and the batter as a typical runner going as he is seen to go. Not a second baseman
    /// known to have left the ball or to be on another job.
    pub(super) fn second_baseman_has_it(&self) -> bool {
        let fd = &self.f[B1];
        let Some(pred) = fd.belief.as_ref() else {
            return false;
        };
        if m::hypot(fd.int_pt.x - fd.pos.x, fd.int_pt.y - fd.pos.y) < OWN_BALL_M {
            return false;
        }
        let (chasing, _, this_ball) = self.known(B2);
        let busy = match self.known_job(B2).0 {
            Role::Relay(_) => true,
            Role::Cover(b) => b != 2,
            _ => false,
        };
        if busy || (this_ball && !chasing) {
            return false;
        }
        let him = &self.f[B2];
        let start = self.t.max(self.inp.t_contact + him.a.reaction) + HIS_SPARE_S;
        let Some((t, p)) = self.scan_from(him, start, pred).0 else {
            return false;
        };
        let Some(batter) = self.r.iter().find(|r| r.start == 0 && !r.out && !r.scored) else {
            return false;
        };
        let arm = THROW_EFFORT * him.a.arm * infield_share(B2, p, 1);
        let ball_at = t + him.a.transfer + throw_time(arm, (base_pos(1) - p).norm());
        m::hypot(p.x, p.y) < INFIELD_BREAK_R
            && ball_at + SAFE_MARGIN_S <= self.t + runner_eta_to(batter.s, 1, batter.v)
    }
}
