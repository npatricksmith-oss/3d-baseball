//! Two outfielders who meet at a ball nobody has called (Nathan's saved play 3647/147, #152;
//! agent-models §5.7, "Two outfielders who meet"). Each is unsure that he gets there, so neither
//! calls it and both go. When they are about to run into each other, the one who gets there
//! later turns off and backs up the other.
use super::*;

/// Outfielders going for one ball in the air look to each other when, as they are running now,
/// they would meet within this long, s [E, unsourced]: from 7 m/s a man needs 1.5 s to stop, so
/// later than this he cannot keep clear, and earlier than this he may still be the only one
/// who gets there.
const GIVE_WAY_S: f64 = 1.0;

impl Sim<'_> {
    /// Outfielder `i`, going for a ball in the air he has not called, meets a teammate who gets
    /// there first: that teammate. From what everyone sees (where both are, how they move, the
    /// ball) and who is known to be going for it, so the two never both turn off.
    fn gives_way_to(&self, i: usize) -> Option<usize> {
        let fd = &self.f[i];
        if fd.role != Role::Chase || fd.call >= 2 || fd.dove {
            return None;
        }
        (6..9).filter(|&j| j != i).find(|&j| {
            let (to, dv) = (self.f[j].pos - fd.pos, self.f[j].vel - fd.vel);
            let d = m::hypot(to.x, to.y);
            let closing = -(to.x * dv.x + to.y * dv.y) / d.max(1e-9);
            matches!(self.known(j), (true, _, true))
                && closing > 0.0
                && d <= closing * GIVE_WAY_S
                && self.nearer_in_time(j, i)
        })
    }

    /// Outfielder `j` gets to the spot where the ball comes down sooner than `i`, as everyone
    /// works it out alike (`public_call_eta`); level men go by the call priority and then the
    /// lower position. Not `publicly_before`: when both can be there before the ball, or
    /// neither can, that puts them level however far apart they are.
    fn nearer_in_time(&self, j: usize, i: usize) -> bool {
        let key = |k: usize| {
            (
                self.public_call_eta(k),
                std::cmp::Reverse(CALL_PRIORITY[k]),
                k,
            )
        };
        key(j).partial_cmp(&key(i)) == Some(std::cmp::Ordering::Less)
    }

    /// Each tick an outfielder who gives way ([`Self::gives_way_to`]) leaves the ball for as long
    /// as it is in the air, and takes the backup job his own working of the tables gives him.
    pub(super) fn outfielders_give_way(&mut self) {
        if !self.ball_still_up() {
            return;
        }
        for i in 6..9 {
            if self.gives_way_to(i).is_some() {
                go_idle(&mut self.f[i]);
                self.f[i].gave_way = Some(self.ball_gen);
                self.take_own_job(i);
            }
        }
    }

    /// Fielder `i` has given this ball up to a teammate he was about to run into.
    pub(super) fn has_given_way(&self, i: usize) -> bool {
        self.f[i].gave_way == Some(self.ball_gen) && self.ball_still_up()
    }
}
