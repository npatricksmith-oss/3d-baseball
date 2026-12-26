//! The first baseman goes back to first for the return throw of a double play he started
//! (issue #159; agent-models §5.7, "The first baseman and first base"). Once he had gone for the
//! ball, first was the pitcher's for the rest of the play, so the pitcher took nearly every
//! return throw. MLB 2022–2026, of the return throws one of the two took: the first baseman took
//! 59%, 80% when he fielded the ball within 2 m of his bag and 36% from 8 m or more
//! (docs/calibration/2026-12-26-first-base-double-plays.md).
use super::*;

const B1: usize = 2;
const B2ND: u8 = 2;

impl Sim<'_> {
    /// His throw to second is on its way, or the pivot man there has it, and the force at first
    /// is still on: he goes back to his bag if he will be there before the man he knows is
    /// covering it, as he judges both runs from where they are and how they move. The other man
    /// leaves the bag to him when he knows it (`cover_after_chasers`: the first baseman is first
    /// in that base's order).
    pub(super) fn back_to_first(&mut self) {
        // (`Chase`: a man who fielded the ball keeps that job after his throw.)
        if !matches!(self.f[B1].role, Role::Chase | Role::Idle | Role::Backup)
            || !self
                .out
                .released
                .last()
                .is_some_and(|r| r.1 == self.f[B1].id)
            || !self.force_pending_at(1)
        {
            return;
        }
        let to_second = match self.ball {
            Ball::Thrown { to_base, relay, .. } => to_base == B2ND && !relay,
            Ball::Held { by } => self.f[by].pivot || self.f[by].pivot_wait_bag,
            Ball::Free { .. } => false,
        };
        if !to_second {
            return;
        }
        // When each could take a throw there, going flat out.
        let there = |i: usize| self.cover_reach(i, 1, self.t, RECEIVE_REACH).0;
        let mine = there(B1);
        if (0..9).any(|i| i != B1 && self.seen(B1, i).0 == Role::Cover(1) && there(i) <= mine) {
            return;
        }
        self.f[B1].role = Role::Cover(1);
        self.f[B1].backs = None;
        self.f[B1].target = base_pos(1);
    }
}
