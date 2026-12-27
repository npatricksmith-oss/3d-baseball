//! A ball in the air that a man at full run can only get by going down for it (agent-models
//! §5.3, "Going down for a fly"; issue #146; docs/calibration/2026-12-25-fly-dives.md).
//!
//! The lean past his arm's length that a fielder has on his feet ([`STRETCH`]) is measured with
//! the feet planted, and so is his reach to the ground. A running man has neither: he takes
//! what comes to him within his arm's length and above his hanging hands. For the rest he
//! leaves his feet. An outfielder also lays out for a ball that he thinks will come down a
//! little short of his glove, when his chance of it is worth the risk.
use super::keep_after::Pass;
use super::*;

/// Faster than this he is on the run, with no foot planted to lean or bend from, m/s [E]: the
/// speed that the push of a dive gives a man who stands ([`DIVE`] in [`DIVE_LUNGE_S`]).
const ON_THE_RUN_MPS: f64 = DIVE / DIVE_LUNGE_S;
/// How low a running man's hands hang, m [E, sourced]: the fingertips of a man who stands
/// upright are 0.377 of his height above the ground (Drillis & Contini 1966), so 0.70 m at
/// 1.86 m. For a ball below them he has to get his body down.
const HANGING_HAND_Z: f64 = 0.70;
/// How far off an outfielder's read of where a fly comes down is along any one line, m of σ for
/// each second still to go [E, measured in the game]: his knowledge of how good his reads are.
/// The nearest outfielder's error on 1,514 routine flies (`fly_misses`, seeds 0-299): 0.2-0.3 m
/// at 0.5 s before it lands, 0.3-0.6 at 1 s, 0.5-1.9 at 2 s.
const FLY_SIGMA_MPS: f64 = 0.5;
/// The least chance of a clean catch for which an outfielder leaves his feet for a ball in the
/// air [E]. A catch turns a single (0.46 runs) into an out (-0.27). A miss lets the ball by him:
/// at worst a double (0.75) or a triple (1.03) in place of the single. The two are equal at a
/// chance of 0.28 to 0.44 (run values 1974-1990, Tango, tangotiger.net/archives). The check is
/// that he then holds about as many of the balls he dives for as the average right fielder, 54%
/// (Sports Info Solutions, 2025-04-16).
pub(super) const FLY_DIVE_MIN_P: f64 = 0.35;

/// Whether a man running at `vel` must go down to take a fly at height `z`, though it is within
/// his arm's length.
pub(super) fn below_his_hands(vel: Vec3, z: f64) -> bool {
    on_the_run(vel) && z < HANGING_HAND_Z
}

/// Whether he has no foot planted to stretch from.
pub(super) fn on_the_run(vel: Vec3) -> bool {
    m::hypot(vel.x, vel.y) > ON_THE_RUN_MPS
}

impl Sim<'_> {
    /// How the fly on `path` comes down past outfielder `i`: he runs at it and lays out. Only
    /// what is left of its flight, low enough to dive for.
    fn fly_pass(&self, i: usize, path: &BallPath) -> Option<Pass> {
        const STEP: f64 = 0.03;
        let (fd, start) = self.planning_state(i);
        let since = fd.must_dive_since.min(start);
        let wall = path.walls.first().map_or(f64::INFINITY, |w| w.0);
        let down = path.first_bounce()?.0.min(wall);
        let mut best: Option<Pass> = None;
        // Back from where it comes down, as long as it is low enough.
        let mut t = down - 1e-6;
        while t > start {
            let (b, _) = path.at(t);
            if b.z > DIVE_MAX_Z {
                break;
            }
            if beyond_reach_over_wall(self.inp.field, b) <= 0.0 {
                let lunge_s = (t - since).clamp(0.0, DIVE_LUNGE_S);
                let short = dive_reach::planned_gap(self.inp.field, &fd, b, t - start, lunge_s);
                if best.is_none_or(|p| short < p.short) {
                    let at = Vec3::new(b.x, b.y, 0.0);
                    best = Some(Pass { t, at, short });
                }
            }
            t -= STEP;
        }
        best
    }

    /// The chance outfielder `i` gives himself of a clean catch if he lays out for the ball at
    /// `pass`: that his glove gets there, by how far off his reads usually are, and that he
    /// then holds it, by his own hands with his arm stretched out.
    fn fly_dive_chance(&self, i: usize, pass: &Pass, path: &BallPath) -> f64 {
        let gets_there = phi(-pass.short / (FLY_SIGMA_MPS * (pass.t - self.t)).max(1e-6));
        let view = self.expected_view(path, pass.t);
        gets_there * glove_within(POCKET, self.f[i].a.hands, view, REACH)
    }

    /// The fly outfielder `i` keeps running flat out for though his read has him no catch on his
    /// feet: he gives himself chance enough with a dive.
    pub(super) fn fly_shot(&self, i: usize) -> Option<Pass> {
        let fd = &self.f[i];
        if i < 6 || !self.ball_still_up() || fd.read_ball != self.ball_gen || fd.dove {
            return None;
        }
        let pred = fd.belief.as_ref()?;
        let down = pred.first_bounce()?.0;
        if self.t >= down || fd.t_int < down {
            return None;
        }
        self.fly_pass(i, pred)
            .filter(|p| self.fly_dive_chance(i, p, pred) >= FLY_DIVE_MIN_P)
    }

    /// Outfielder `i`, going for a fly, decides to lay out for it, with the lunge's time or less
    /// to go.
    pub(super) fn commits_to_fly(&self, i: usize) -> bool {
        self.fly_shot(i)
            .is_some_and(|p| p.t - self.t <= DIVE_LUNGE_S)
    }
}

/// The chance that a glove placed with his hands' error in a dive `h` m from his body is within
/// `r` of a ball he has watched for `view` s.
pub(super) fn glove_within(r: f64, hands: f64, view: f64, h: f64) -> f64 {
    let sg = hands * glove_sigma_mult(view, h, Take::Dive);
    1.0 - m::exp(-0.5 * (r / sg) * (r / sg))
}
