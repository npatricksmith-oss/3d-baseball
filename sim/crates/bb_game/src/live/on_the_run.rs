//! The throw on the run (agent-models §5.5, "On the run";
//! docs/calibration/2026-12-26-throw-on-the-run.md).
//!
//! An infielder who has charged a slow ball and has no time to get set does not brake. He runs on
//! through the pickup, lets the ball go off one foot, and slows down after that.
use super::*;

/// He throws on the run only if he picked the ball up at this speed or more, m/s [E]: the speed
/// from which he takes a dying ball with his bare hand.
pub(super) const RUN_MPS: f64 = 3.0;

impl Sim<'_> {
    /// How fast infielder `by` goes on through his pickup, m/s, for a throw to base `b` that he
    /// lets go on the run; `None` for a man who has the time to plant his feet, or was not
    /// running. `margins`: by how much he believes the throw beats the runner, let go now and
    /// once he is set, s.
    pub(super) fn throws_on_the_run(
        &self,
        by: usize,
        b: u8,
        margins: Option<(f64, f64)>,
    ) -> Option<f64> {
        let (now, set) = margins?;
        let fd = &self.f[by];
        let hurries = self.took_bare_handed(by)
            || set < SAFE_MARGIN_S && now > set + HURRY_GAIN_MIN_S;
        let runs = fd.catch_vel.norm() >= RUN_MPS && fd.vel.norm() > 0.0;
        // Away from the base he has to stop first.
        let to = base_pos(b) - fd.pos;
        (hurries
            && runs
            && self.steps_into_throw(by, base_pos(b))
            && throwing::away_mps(fd.catch_vel, to) <= throwing::PLANT_FREE_MPS)
            .then(|| fd.vel.norm())
    }
    /// Whether `by` took the ball he holds with his bare hand.
    pub(super) fn took_bare_handed(&self, by: usize) -> bool {
        self.out
            .bare_hands
            .last()
            .is_some_and(|&(at, id)| id == self.f[by].id && (at - self.secured_at).abs() < 1e-9)
    }
}
