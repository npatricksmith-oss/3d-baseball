//! The pitcher with a ball hit back to him and time in hand (issue #258, agent-models §5.6,
//! "The comebacker"). He does not throw as soon as the first baseman can take the ball. He holds
//! it while the batter is still far from first, and mostly he jogs toward the bag meanwhile and
//! tosses the ball from close in.
use super::holder::HolderOption;
use super::*;

/// He lets the ball go in time for it to beat the batter to first by this much, s: the middle of
/// 18 hard-hit balls fielded by MLB pitchers with time in hand, from 2024 video, is 1.1 s for
/// all of them and 1.0 s for the batters who ran it out
/// (docs/calibration/2026-12-26-pitcher-comebacker.md) [S].
const TOSS_AHEAD_S: f64 = 1.0;
/// The share of these plays on which he goes toward first: 14 of the 20 with no runner on third
/// to look at (the same note) [S]. The others wait near the mound with a step or two.
const CLOSE_IN_P: f64 = 0.7;
/// His pace on the way, m/s: about 8 m in 2.4 s from a stand (the same note, by eye) [E].
const CLOSE_IN_MPS: f64 = 4.5;
/// This near the bag he tosses it as soon as his man is ready, m (the same note, by eye) [E].
const TOSS_FROM_M: f64 = 10.0;
/// Sub-index of the draw for whether he goes, in the pitcher's own `Purpose::AgentPolicy`
/// stream of the play ([`DELIVERY_SUB`] is the other; his looks at runners start at 10).
const CLOSE_IN_SUB: u32 = 5;

impl Sim<'_> {
    /// Whether fielder `by`, about to throw for the out `o`, is a pitcher with a grounder and
    /// time in hand: the batter's out at first is the play, and it ends the inning or nobody else
    /// is on base, so that holding the ball gives nothing away.
    fn comebacker(&self, by: usize, o: &HolderOption) -> bool {
        o.force && !o.carry && self.hit_back(by, o.base)
    }

    /// What everyone can see of that: the pitcher has fielded a batted ball on his feet, and the
    /// batter at first is the only play that matters.
    fn hit_back(&self, by: usize, b: u8) -> bool {
        let fd = &self.f[by];
        let others = self.r.iter().any(|r| r.start > 0 && !r.out && !r.scored);
        by == 0
            && b == 1
            && !fd.catch_received_throw
            && !fd.took_diving
            && (self.st.outs == 2 || !others)
    }

    /// When the man going to base `b` expects the throw there while `by` holds the ball, and when
    /// `by` knows that he expects it: as `by` would throw it once set (`feed_seen`), so that he
    /// crosses the bag if he is late for it. Not at all while `by` visibly carries the ball there
    /// himself, nor while it is a ball hit back to the pitcher with time in hand: the pitcher
    /// waits for him, and he stops on the bag.
    pub(super) fn feed_expected(&self, by: usize, b: u8) -> f64 {
        if self.carrying_seen(by, b) {
            return f64::INFINITY;
        }
        let feed = self.feed_seen(by, b);
        let batter = self.r.iter().find(|r| r.start == 0 && !r.out && !r.scored);
        let waits = self.hit_back(by, b)
            && batter.is_some_and(|r| self.t + runner_eta_to(r.s, 1, r.v) - feed > TOSS_AHEAD_S);
        if waits { f64::INFINITY } else { feed }
    }

    /// He still has time to hold the ball for the out `o`: thrown now, it would beat the batter
    /// by more than [`TOSS_AHEAD_S`]. Close in he holds it no longer.
    pub(super) fn holds_comebacker(&self, by: usize, o: &HolderOption) -> bool {
        self.comebacker(by, o)
            && o.runner_at - o.ball_at > TOSS_AHEAD_S
            && !(self.f[by].closes_in == Some(true) && o.distance <= TOSS_FROM_M)
    }

    /// How fast he goes toward first with the ball, if he goes. He makes up his mind once, the
    /// first time he sees that he has the time, and then keeps going until he lets the ball go.
    pub(super) fn close_in(&mut self, by: usize, o: &HolderOption) -> Option<f64> {
        if self.f[by].closes_in.is_none() && self.holds_comebacker(by, o) {
            let id = self.f[by].id;
            let mut draw = rng(
                self.inp.seed,
                self.inp.play,
                id,
                Purpose::AgentPolicy,
                CLOSE_IN_SUB,
            );
            self.f[by].closes_in = Some(draw.uniform() < CLOSE_IN_P);
        }
        (self.f[by].closes_in == Some(true) && self.comebacker(by, o)).then_some(CLOSE_IN_MPS)
    }
}
