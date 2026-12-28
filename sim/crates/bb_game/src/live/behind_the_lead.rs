//! A runner on his way to a base that the man ahead of him comes back to, with the ball still in
//! the air (agent-models §6.4, "The runner ahead"). The two read the fly for themselves: one
//! goes, the other tags up. While it is up nobody is forced off his base yet, so the base
//! belongs to the man ahead, and going past him is an out (OBR 5.06(b)(2), 5.09(b)(9)). The
//! runner behind waits partway, and goes on when the ball comes down or the base is free.
use super::*;

impl Sim<'_> {
    /// Whether the force on runner `j` counts, as runner `k` sees it: only once the ball is
    /// down. Caught, it is gone.
    pub(super) fn has_to_go(&self, k: usize, j: usize) -> bool {
        self.no_catch_at.is_some() && self.runner_forced(k, j)
    }

    /// Whether runner `k`, short of the base after his own, sees the man ahead on it or coming
    /// back to it while the ball is in the air.
    pub(super) fn lead_has_next_base(&self, k: usize) -> bool {
        let r = &self.r[k];
        let next = r.start + 1;
        r.start >= 1
            && next <= 3
            && r.s < next as f64 * BASE_L - 1e-6
            && self.no_catch_at.is_none()
            && self.base_held_ahead(k, next)
    }

    /// He pulls up `HOLD_SHORT_M` short of that base and keeps watching the ball
    /// (`fly_relook`). One too close to stop before the bag runs on. When the man ahead leaves
    /// the base he goes on, unless a look has given him another hold since. The ball coming down
    /// ends the hold as it ends any other.
    pub(super) fn wait_behind_lead(&mut self, k: usize) {
        let waiting = self.r[k].behind_lead.is_some() && self.r[k].behind_lead == self.r[k].hold_s;
        if !waiting {
            self.r[k].behind_lead = None;
        } else if self.no_catch_at.is_none() && !self.lead_has_next_base(k) {
            self.r[k].hold_s = None;
            self.r[k].behind_lead = None;
        }
        let r = &self.r[k];
        let next = r.start + 1;
        let bag = next as f64 * BASE_L;
        if r.tag_up
            || r.retouch
            || r.hold_s.is_some()
            || r.goal != next
            || !self.lead_has_next_base(k)
            || self.plant_s(k) >= bag
        {
            return;
        }
        let r = &mut self.r[k];
        r.hold_s = Some(bag - HOLD_SHORT_M);
        r.behind_lead = r.hold_s;
        r.hold_from = None;
        r.waiting = false;
        r.turned_back = None;
    }
}
