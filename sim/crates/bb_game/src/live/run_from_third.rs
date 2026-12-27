//! The run from third on a hit (agent-models §5.7, #162). It scores without a play, so the men
//! line up for the next runner: with runners on first and third as with a runner on first alone,
//! the shortstop cuts the throw to third and the first baseman stays at first
//! (Defensive Situations and Strategies, "runner on first, or runners on first & third").
use super::*;

impl Sim<'_> {
    /// Runner `r` started on third and will score on this ball without a play, as `viewer` sees
    /// it: the ball has come down on a hit and he is on his way home; or it is still up and
    /// `viewer` judges it a single in front of the outfielders (`air_read`, an infielder's own
    /// judgment: seen from an outfielder, the runner counts until the ball is down). A runner who
    /// holds at third counts: the throw home is still to come.
    pub(super) fn scores_anyway(&self, r: &Runner, viewer: usize) -> bool {
        if r.start != 3 {
            return false;
        }
        if self.ball_still_up() {
            return viewer < 6 && self.air_read(viewer).is_some();
        }
        let going = r.direction * r.v > self.f[viewer].a.throw_choice.moving_mps;
        going && self.first_down_pt().is_some()
    }
}
