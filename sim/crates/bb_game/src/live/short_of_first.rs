//! The batter on a fly ball with a runner still on first (agent-models §6.2, "The turn at
//! first"). Until the ball is caught or comes down the runner has the base. A batter who runs
//! through it runs into him, and one who goes past him is out (OBR 5.09(b)(9)). So he pulls up
//! just short of the bag, and goes on when the runner has to leave it.
use super::*;

/// The runner has the bag while he is this near to it, m [E]: a step or two of a lead.
const ON_FIRST_M: f64 = 2.5;
/// The nearest to the bag that he still pulls up, m [E]: any nearer and he touches the man on
/// it, so he runs through as before.
pub(super) const LEAST_SHORT_M: f64 = 0.8;

impl Sim<'_> {
    /// Where the batter-runner `k` pulls up short of first, base-path distance: `TURN_CLEAR_M`
    /// before it, or where his legs can stop him. `None` when he may run on: the ball is down,
    /// nobody is on the bag, or the man there is on his way to second.
    pub(super) fn short_of_first(&self, k: usize) -> Option<f64> {
        let r = &self.r[k];
        if r.start != 0 || r.s >= BASE_L || r.overrun != OverrunPhase::None || self.no_catch_read()
        {
            return None;
        }
        let taken = self.r.iter().any(|o| {
            o.id != r.id
                && o.start == 1
                && !o.scored
                && !self.runner_sees_out(k, o)
                && (o.s - BASE_L).abs() < ON_FIRST_M
                && o.direction * o.v <= SEEN_MOVING_MPS
        });
        // At a last slow step he is where he stops.
        let plant = if r.v <= APPROACH_MIN_MPS {
            r.s
        } else {
            self.plant_s(k)
        };
        let stop = (BASE_L - TURN_CLEAR_M).max(plant);
        (taken && stop <= BASE_L - LEAST_SHORT_M).then_some(stop)
    }
}
