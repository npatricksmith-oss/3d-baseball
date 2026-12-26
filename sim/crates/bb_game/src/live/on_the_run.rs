//! The throw on the run (agent-models §5.5, "On the run";
//! docs/calibration/2026-12-26-throw-on-the-run.md).
//!
//! An infielder who has charged a slow ball and has no time to get set does not brake. He runs on
//! through the pickup, lets the ball go off one foot, and slows down after that.
use super::*;

/// He throws on the run only if he picked the ball up at this speed or more, m/s [E]: the speed
/// from which he takes a dying ball with his bare hand.
pub(super) const RUN_MPS: f64 = 3.0;

/// He faces a place while he runs within 60° of the way to it [E].
const FACES_COS: f64 = 0.5;

/// How high he lets a ball from his bare hand go on the run, as a share of his height: he throws
/// from the bend he took it in [E, read off film: 0.95, 1.05, 1.15 and 1.4 m on four MLB plays].
const BARE_RELEASE: f64 = 0.62;
/// From throw to throw it differs by this σ, and it stays within this range [E, the same film].
const BARE_RELEASE_SIGMA: f64 = 0.08;
const BARE_RELEASE_RANGE: (f64, f64) = (0.5, 0.78);
/// The sub-index of the draw for it, clear of those of the throws themselves.
const BARE_RELEASE_DRAW: u32 = 1000;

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
        let hurries =
            self.took_bare_handed(by) || set < SAFE_MARGIN_S && now > set + HURRY_GAIN_MIN_S;
        let runs = fd.catch_vel.norm() >= RUN_MPS && fd.vel.norm() > 0.0;
        // Running in or toward the base he can: his body faces where he throws. Going away from
        // the base he has to stop and turn first.
        let to = base_pos(b) - fd.pos;
        let faces = [to, base_pos(4) - fd.pos].iter().any(|&way| {
            Vec3::new(way.x, way.y, 0.0).normalized().dot(fd.catch_vel)
                >= FACES_COS * fd.catch_vel.norm()
        });
        let clear = faces && throwing::away_mps(fd.catch_vel, to) <= 0.0;
        (hurries && runs && clear && self.steps_into_throw(by, base_pos(b))).then(|| fd.vel.norm())
    }

    /// Whether `by` took the ball he holds with his bare hand.
    pub(super) fn took_bare_handed(&self, by: usize) -> bool {
        self.out
            .bare_hands
            .last()
            .is_some_and(|&(at, id)| id == self.f[by].id && (at - self.secured_at).abs() < 1e-9)
    }

    /// How high `by`, who has the ball in his bare hand, lets it go if he throws now, m; `None`
    /// for a man who took it with his glove or has stopped.
    pub(super) fn bare_release_z(&self, by: usize) -> Option<f64> {
        let fd = &self.f[by];
        if !self.took_bare_handed(by) || fd.vel.norm() < RUN_MPS {
            return None;
        }
        let mut r = rng(
            self.inp.seed,
            self.inp.play,
            fd.id,
            Purpose::ThrowExecution,
            BARE_RELEASE_DRAW,
        );
        let share = BARE_RELEASE + BARE_RELEASE_SIGMA * r.truncated_normal(TRUNC_SIGMA);
        Some(share.clamp(BARE_RELEASE_RANGE.0, BARE_RELEASE_RANGE.1) * fd.a.height)
    }
}
