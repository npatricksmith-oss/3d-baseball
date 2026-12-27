//! One man keeps the cutoff or relay job on a ball (agent-models §5.7, #161): the men do not
//! trade it each time the spot where the ball will be fielded moves.
use super::*;

/// How much nearer the relay spot his partner must be before he takes the job over from a man
/// already out on it, m [E]: about a second of running, more than the time the men need to
/// hear of a change and turn.
const TAKE_OVER_M: f64 = 8.0;

impl Sim<'_> {
    /// As `known_first_out`; `None` also for a man who is known to be going for the ball.
    pub(super) fn first_out(&self, j: usize, b: Option<u8>) -> Option<f64> {
        if self.known_job(j).0 == Role::Chase {
            return None;
        }
        self.known_first_out(j, b)
    }

    /// The deep ball's relay man (agent-models §5.7): the middle infielder who is nearer the
    /// relay spot for a ball fielded at `from` thrown toward base `b`. The one of the two known
    /// to have gone out first on this ball, on any cutoff, keeps the job, unless his partner is
    /// now nearer the spot by more than `TAKE_OVER_M` (a shortstop out for third on a ball that
    /// goes past the right fielder).
    pub(super) fn deep_relay_man(&self, from: Vec3, b: u8) -> usize {
        let spot = Self::relay_spot(from, b, true);
        let way = |j: usize| (self.f[j].pos - spot).norm();
        let out = match (self.first_out(5, None), self.first_out(3, None)) {
            (Some(s), Some(o)) => {
                if o < s {
                    3
                } else {
                    5
                }
            }
            (Some(_), None) => 5,
            (None, Some(_)) => 3,
            (None, None) => {
                return if way(5) <= way(3) { 5 } else { 3 };
            }
        };
        if way(8 - out) + TAKE_OVER_M < way(out) {
            8 - out
        } else {
            out
        }
    }
}
