//! The cutoff man goes to a throw that comes past him (agent-models §5.5, "Cut or let it
//! through"; #155). He used to stand on his spot until the ball had gone by, and a throw 1.5 m
//! to his side or just over his glove went on to a base where there was nobody to put out.
use super::*;

/// He steps no farther than this from where he stands to take a throw, m: the same distance
/// from the line at which a man still counts as in the throw (`CUT_LINE_M`).
const CUT_STEP_M: f64 = CUT_LINE_M;

impl Sim<'_> {
    /// Each man in the lane of a throw to a base behind him watches it and goes to where he
    /// believes he can take it, the way the man it is thrown to does (`receiver_read`): his own
    /// noisy look, after his reaction time and again every `RECEIVE_REPLAN_S`. Whether he then
    /// takes it or lets it go by he decides when it gets there (`should_cut`).
    pub(super) fn cutoff_men_step_to_the_throw(&mut self) {
        let Ball::Thrown {
            path,
            relay: false,
            receiver,
            ..
        } = &self.ball
        else {
            return;
        };
        let (released, receiver) = (path.first().t, *receiver);
        for i in (0..9).filter(|&i| i != receiver) {
            let look = |t: f64| ((t - released - self.f[i].a.reaction) / RECEIVE_REPLAN_S).floor();
            if look(self.t) < 0.0 || look(self.t) == look(self.t - DT) || !self.in_cut_lane(i) {
                continue;
            }
            let mut r = rng(
                self.inp.seed,
                self.inp.play,
                self.f[i].id,
                Purpose::FielderPerception,
                self.out.released.len() as u32,
            );
            let err = std::array::from_fn(|_| r.truncated_normal(4.0));
            let stand = stop_point(&self.f[i]);
            let (at, ..) = self.receiver_read(i, stand, err, released, true);
            if m::hypot(at.x - stand.x, at.y - stand.y) <= CUT_STEP_M {
                self.f[i].target = Vec3::new(at.x, at.y, 0.0);
            }
        }
    }
}
