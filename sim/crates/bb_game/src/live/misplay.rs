//! Balls a glove did not hold, noted for the scorer (rules-spec §10.1–10.3, issue #331). Facts
//! only: written as they happen and read by nobody in the play.
use super::*;

/// How long before the ball a fielder must have been there for the chance to count as one he
/// was ready for, s [E] (rules-spec §10.1, "ordinary effort").
const IN_PLACE_S: f64 = 0.2;

/// Where each runner still on the bases was going: (his id, base), id 0 for none.
pub type RunnerGoals = [(AgentId, u8); 4];
pub const NO_GOALS: RunnerGoals = [(0, 0); 4];

/// A ball a fielder's glove got to, or should have, and did not hold.
#[derive(Clone, Copy, Debug)]
pub struct ScorerMuffFact {
    pub t: f64,
    pub fielder: AgentId,
    /// The ball, and how fast it came.
    pub at: Vec3,
    pub speed: f64,
    /// How far his glove had to go for it, in arm's lengths (a low ball counts as farther).
    pub reach_frac: f64,
    /// Stretched out, diving or on the ground.
    pub off_feet: bool,
    /// [`IN_PLACE_S`] before, the spot where the ball came was within his arm's length already.
    pub in_place: bool,
    /// It met his glove; else it went by.
    pub touched: bool,
    /// A batted ball that had not come down: a catch would have been an out.
    pub in_flight: bool,
    /// A throw that had not touched the ground.
    pub throw_in_air: bool,
    pub goals: RunnerGoals,
}

impl Sim<'_> {
    pub(super) fn runner_goals(&self) -> RunnerGoals {
        let mut goals = NO_GOALS;
        let live = self.r.iter().filter(|r| !r.out && !r.scored);
        for (slot, r) in goals.iter_mut().zip(live) {
            *slot = (r.id, r.goal);
        }
        goals
    }

    /// Fielder `i` did not hold the ball at `b.0`, coming at `b.1`.
    pub(super) fn note_muff(
        &mut self,
        i: usize,
        b: (Vec3, Vec3),
        reach_frac: f64,
        off_feet: bool,
        touched: bool,
    ) {
        let now = (self.t, self.ball_still_up() && self.no_catch_at.is_none());
        self.note_muff_at(i, b, reach_frac, off_feet, touched, now);
    }

    /// [`Sim::note_muff`] for a ball whose own measured time and state are
    /// known: `when` is (the time it was at `b.0`, whether it was in flight).
    pub(super) fn note_muff_at(
        &mut self,
        i: usize,
        (at, v): (Vec3, Vec3),
        reach_frac: f64,
        off_feet: bool,
        touched: bool,
        (t, in_flight): (f64, bool),
    ) {
        let fd = &self.f[i];
        let before = fd.pos - fd.vel * IN_PLACE_S;
        let fact = ScorerMuffFact {
            t,
            fielder: fd.id,
            at,
            speed: v.norm(),
            reach_frac,
            off_feet,
            in_place: m::hypot(at.x - before.x, at.y - before.y) <= REACH,
            touched,
            in_flight,
            throw_in_air: matches!(self.ball, Ball::Thrown { .. }),
            goals: self.runner_goals(),
        };
        self.out.scorer_muffs.push(fact);
    }
}
