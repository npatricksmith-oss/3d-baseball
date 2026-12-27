//! The jump throw (agent-models §5.5, "Jump throw";
//! docs/calibration/2026-12-26-jump-throw.md).
//!
//! An infielder who takes the ball deep, running away from his base, has no time to stop and
//! plant. He runs on, takes off from his glove-side foot and throws from the air: from high, with
//! less behind it.
use super::*;

/// He jumps only for a long throw, m: 16 of 17 jump throws of 2024 were 35 m or longer [S:
/// Savant's First Base Receiving, the plays MLB's own clips call a jump throw].
const JUMP_FROM_M: f64 = 35.0;
/// And only with next to no time: this hurried or more [E].
const JUMP_HURRY: f64 = 0.9;
/// From the ball in his glove to the release he takes this long: a stride or two and the take-off
/// [E, read off film: 0.75 to 0.9 s on seven MLB plays].
const JUMP_S: f64 = 0.82;
/// The share of his arm that is left in the air, against the 0.95 of a man off balance who has a
/// foot down [S: the same 17 throws, 0.87 of what each man throws over that length].
const JUMP_ARM: f64 = 0.87;
/// How high he lets it go, as a share of his height, its spread [S: the same], and the range [S
/// the low end; E the high end: on film the hand is no more than a little above the cap, so the
/// few throws measured from 2.6 to 3.1 m are taken for errors of the measurement].
const JUMP_RELEASE: f64 = 1.29;
const JUMP_RELEASE_SIGMA: f64 = 0.15;
const JUMP_RELEASE_RANGE: (f64, f64) = (1.05, 1.37);
/// He throws to the ground this far in front of the bag, m: half of the throws let go from so high
/// came in on a bounce or a scoop, and only one in 20 high [S: Savant, 73 throws of 38 m or more by
/// shortstops and third basemen, let go above 2.2 m].
pub(super) const JUMP_HOP_M: f64 = 2.4;
/// The sub-index of the draw for it, clear of those of the throws themselves.
const JUMP_RELEASE_DRAW: u32 = 2000;

/// Whether a man going `vel` runs off so fast from the `line` to his target, not nearer to it, that
/// he must stop and plant before he can throw.
fn runs_off(vel: Vec3, line: Vec3) -> bool {
    vel.x * line.x + vel.y * line.y < 0.0
        && throwing::off_line_mps(vel, line) > throwing::PLANT_FREE_MPS
}

impl Sim<'_> {
    /// Whether infielder `by` can only get the ball to `tgt` soon by a jump: he fielded a ground
    /// ball far from there, running away from it.
    fn jump_spot(&self, by: usize, tgt: Vec3) -> bool {
        let fd = &self.f[by];
        let line = tgt - fd.pos;
        (2..6).contains(&by)
            && self.off_the_ground(by)
            && !fd.took_diving
            && !self.took_bare_handed(by)
            && m::hypot(line.x, line.y) >= JUMP_FROM_M
            && runs_off(fd.catch_vel, line)
    }

    /// Whether he throws to `tgt` in a jump if he lets go now at `hurry`: from such a spot, and
    /// still running.
    pub(super) fn jumps(&self, by: usize, tgt: Vec3, hurry: f64) -> bool {
        let fd = &self.f[by];
        hurry >= JUMP_HURRY && self.jump_spot(by, tgt) && runs_off(fd.vel, tgt - fd.pos)
    }

    /// His set-up `su` for a throw to `tgt`: where only a jump is quick, no sooner than a jump, and
    /// with all his speed off the line still in it, as he does not brake for it.
    pub(super) fn jump_set_up(&self, by: usize, tgt: Vec3, su: SetUp) -> SetUp {
        if !self.jump_spot(by, tgt) {
            return su;
        }
        SetUp {
            earliest_s: su.earliest_s.max(JUMP_S).min(su.set_s),
            drift_mps: f64::INFINITY,
            ..su
        }
    }

    /// How fast he runs on into a jump throw to base `b`, m/s; `None` for a man who can stop and
    /// plant and still be in time, or gains nothing by a jump. `margins` as in
    /// [`Self::throws_on_the_run`].
    pub(super) fn runs_into_jump(
        &self,
        by: usize,
        b: u8,
        margins: Option<(f64, f64)>,
    ) -> Option<f64> {
        let (now, set) = margins?;
        // Only when he is too late with his feet set. A close play he throws off balance.
        let late = set < 0.0 && now > set + HURRY_GAIN_MIN_S;
        (late && self.jump_spot(by, base_pos(b))).then(|| self.f[by].vel.norm())
    }

    /// His release speed in a jump, from the speed `v` he would have for the same throw with his
    /// feet down.
    pub(super) fn jump_speed(&self, by: usize, tgt: Vec3, v: f64) -> f64 {
        v.min(self.held_to_share(by, tgt, f64::INFINITY) * JUMP_ARM)
    }

    /// How high he lets go in a jump, m.
    pub(super) fn jump_release_z(&self, by: usize) -> f64 {
        let fd = &self.f[by];
        let mut r = rng(
            self.inp.seed,
            self.inp.play,
            fd.id,
            Purpose::ThrowExecution,
            JUMP_RELEASE_DRAW + fd.throws,
        );
        let share = JUMP_RELEASE + JUMP_RELEASE_SIGMA * r.truncated_normal(TRUNC_SIGMA);
        share.clamp(JUMP_RELEASE_RANGE.0, JUMP_RELEASE_RANGE.1) * fd.a.height
    }
}
