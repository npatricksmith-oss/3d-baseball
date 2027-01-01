//! One man to a bag (agent-models §5.7, #161, #163). The bases are dealt when the ball is called
//! and when men hear of each other's jobs while it is loose. While a throw is in the air or a man
//! holds the ball nobody dealt them again, so two men who had taken the same bag both stood on it.
use super::*;

/// He counts a man as there before him only when that man is this much sooner, s [E]; with less
/// between them the tables say whose bag it is. Small beside the time a man takes to hear a call.
const LEVEL_S: f64 = 0.05;

impl Sim<'_> {
    /// Each tick of a throw or of a held ball: a man on his way to a bag who knows that a
    /// teammate is covering it too, and sees that this man gets there first, leaves it to him.
    /// He goes to the open base or the backup job his own working of the tables gives him, else
    /// he pulls up. The man with the ball and the man a throw is coming to keep what they do.
    pub(super) fn one_to_a_bag(&mut self) {
        let keeps = match self.ball {
            Ball::Free { .. } => return,
            Ball::Held { by } => by,
            Ball::Thrown { receiver, .. } => receiver,
        };
        for i in (0..9).filter(|&i| i != keeps) {
            let Role::Cover(b) = self.f[i].role else {
                continue;
            };
            // A man whom the deep ball sends out as the relay man leaves the bag he is still
            // seen on (the double cut).
            let goes_out = self.deep_cut_by_convention(i).unwrap_or([None; 2]);
            let lead = (0..9)
                .filter(|&j| j != i && self.seen(i, j).0 == Role::Cover(b))
                .filter(|&j| !goes_out.contains(&Some(j)))
                .map(|j| self.sooner_there(j, i, b))
                .fold(f64::NEG_INFINITY, f64::max);
            let mine = self.cover_after_chasers(i);
            if lead < -LEVEL_S || (lead <= LEVEL_S && mine == Some(b)) {
                continue;
            }
            go_idle(&mut self.f[i]);
            if let Some(open) = mine.filter(|&o| o != b) {
                self.f[i].role = Role::Cover(open);
                self.f[i].target = base_pos(open);
            }
        }
    }

    /// How much sooner fielder `j` is on base `b` than fielder `i`, s, as both work it out from
    /// where they are and how they move.
    pub(super) fn sooner_there(&self, j: usize, i: usize, b: u8) -> f64 {
        let there = |k: usize| self.cover_reach(k, b, self.t, RECEIVE_REACH).0;
        there(i) - there(j)
    }
}
