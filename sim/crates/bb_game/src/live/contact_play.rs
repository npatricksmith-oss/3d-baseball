//! The runner on third on a ball hit on the ground with fewer than two out: the contact play
//! (agent-models §6.3, "The contact play"; #490, #910;
//! docs/calibration/2026-12-26-infield-in.md §5).
//!
//! What he does was settled with the third-base coach before the pitch, by the outs and by
//! where the infield stands. With the play on he goes as soon as he sees the ball go down off
//! the bat, wherever it goes: he may be out at home, but the infielder must make a good throw.
//! With the infield in and the play off he waits until the ball is through.
use super::*;
use crate::tactics::Infield;
use bb_agents::running::AdvanceParams;

/// How often the play is on with the infield in, by the outs, for a runner on third alone, with
/// one on second too, and with one on first [E, fitted to how often big-league runners go on a
/// ground ball to an infielder, 2023-24: with one out 53%, 74% and 62%, and as often on a ball
/// to one infielder as to another].
const INFIELD_IN: [[f64; 3]; 2] = [[0.13, 0.27, 0.70], [0.50, 0.75, 0.75]];
/// The same with the infield back, when its throw goes to first: on a ball the pitcher may take,
/// and on any other [E, fitted likewise: he is out at home on 22% of the first, and goes on 87%
/// of the others]. On the pitcher's ball big-league runners often go later, on his throw.
const INFIELD_BACK: [f64; 2] = [0.25, 0.75];
/// Draw key for whether the play is on.
const CONTACT_PLAY_SUB: u32 = 497;
/// A ball this far from home is through an infield that is in, m (its men stand 28 to 33 m
/// away, `tactics::IN_DEPTH_FT`).
const THROUGH_M: f64 = 36.0;
/// A ball that goes by this close to the pitcher is his, as the runner sees it, m [E: a step
/// and an arm].
const PITCHERS_BALL_M: f64 = 1.5;

impl Sim<'_> {
    /// What the runner on third does by the contact play on the ball now on its way: go, stay
    /// for now, or (`None`) judge the race himself. `contact`: the path he read off the bat.
    pub(super) fn contact_play(&self, k: usize, contact: Option<&BallPath>) -> Option<bool> {
        let r = &self.r[k];
        if r.start != 3
            || self.runner_outs(k) >= 2
            || self.runner_forced(k, k)
            || self.out.first_handling.is_some()
            || !matches!(self.ball, Ball::Free { .. })
        {
            return None;
        }
        // Down off the bat: on the ground already, or he sees it coming down well short of the
        // infielders.
        let (at, v) = self.ball_at(self.t);
        let down = self.no_catch_at.is_some()
            || contact
                .and_then(BallPath::first_bounce)
                .is_some_and(|(_, x, y)| m::hypot(x, y) < BASE_L);
        if !down || m::hypot(at.x, at.y) > THROUGH_M {
            return None;
        }
        let on = |b: usize| self.st.bases[b].is_some();
        let infield_in = matches!(
            self.inp.runner_start.field.infield,
            Infield::In | Infield::Corners | Infield::Bunt
        );
        let share = if infield_in {
            let state = if on(0) { 2 } else { usize::from(on(1)) };
            INFIELD_IN[usize::from(self.runner_outs(k))][state]
        } else {
            INFIELD_BACK[usize::from(!self.pitchers_ball(at, v))]
        };
        let draw = crate::running::choice(self.inp.seed, self.inp.play, r.id, CONTACT_PLAY_SUB);
        // A bold club has it on more often, a careful one less (its runners' caution, §6.1).
        let bolder = AdvanceParams::default().caution_z - self.inp.advance.caution_z;
        let odds = share / (1.0 - share) * m::exp(1.7 * bolder);
        if draw < odds / (1.0 + odds) {
            Some(true)
        } else {
            infield_in.then_some(false)
        }
    }

    /// Whether a ball at `at` with velocity `v` goes by within the pitcher's reach.
    fn pitchers_ball(&self, at: Vec3, v: Vec3) -> bool {
        let to = self.f[0].pos - at;
        let speed = m::hypot(v.x, v.y);
        speed > 0.0
            && to.x * v.x + to.y * v.y > 0.0
            && (to.x * v.y - to.y * v.x).abs() / speed < PITCHERS_BALL_M
    }
}
