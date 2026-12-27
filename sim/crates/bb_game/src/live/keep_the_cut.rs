//! One man keeps the cutoff or relay job on a ball (agent-models §5.7, #161): the men do not
//! trade it each time the spot where the ball will be fielded moves.
use super::*;

impl Sim<'_> {
    /// As `known_first_out`; `None` also for a man who is known to be going for the ball.
    pub(super) fn first_out(&self, j: usize, b: Option<u8>) -> Option<f64> {
        if self.known_job(j).0 == Role::Chase {
            return None;
        }
        self.known_first_out(j, b)
    }

    /// The deep ball's relay man (agent-models §5.7) for a ball fielded at `from` thrown toward
    /// base `b`: the man who has the job on this ball (`settle_relay_man`); before that, the
    /// middle infielder whose spot before the pitch is nearer the relay spot.
    pub(super) fn deep_relay_man(&self, from: Vec3, b: u8) -> usize {
        if self.relay_man.0 == self.ball_gen + 1 {
            return self.relay_man.1;
        }
        let spot = Self::relay_spot(from, b, true);
        let way = |j: usize| (self.home[j] - spot).norm();
        if way(5) <= way(3) { 5 } else { 3 }
    }

    /// Settles who has the relay job once, when a ball that is down turns deep, from what
    /// everyone sees: the middle infielder already known to be out on a cutoff if he is nearer
    /// the relay spot than his partner now, else the man of `deep_relay_man`. He has it for this
    /// ball, wherever it rolls and wherever the throw goes.
    pub(super) fn settle_relay_man(&mut self) {
        let Some((_, from, b)) = self.deep_cut_point() else {
            return;
        };
        if self.relay_man.0 == self.ball_gen + 1 {
            return;
        }
        let spot = Self::relay_spot(from, b, true);
        let way = |j: usize| (self.f[j].pos - spot).norm();
        let out = |j: &usize| matches!(self.known_job(*j).0, Role::Relay(_));
        let already = [5, 3].into_iter().find(|j| out(j) && way(*j) < way(8 - *j));
        let man = already.unwrap_or_else(|| self.deep_relay_man(from, b));
        self.relay_man = (self.ball_gen + 1, man);
    }
}
