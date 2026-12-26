//! The infield fly (rules-spec §5.9): when an umpire calls it, and what the players do with the
//! call. The rules engine decides whether the bases and the outs allow it, and puts the batter
//! out if the ball is fair.
use super::*;

/// A fly leaves the bat at this angle or more: a lower one is a line drive, on which there is no
/// infield fly (OBR Definitions). The scorer's line between the two.
const FLY_MIN_RAD: f64 = 25.0 * core::f64::consts::PI / 180.0;
/// Ordinary effort: an infielder who has to cover the ground left to the ball faster than this,
/// on average from the top of its flight, is running hard for it, m/s [E]. It parts the flies the
/// game's infielders catch from those its outfielders take, as MLB's calls do
/// (docs/calibration/2026-12-26-infield-fly.md).
const ORDINARY_MPS: f64 = 4.5;
/// He is there with the ball this close to him, at this height, m.
const THERE_M: f64 = 1.0;
const CATCH_HEIGHT_M: f64 = 1.8;

impl Sim<'_> {
    /// The umpires judge a fly once, at the top of its flight.
    pub(super) fn judge_infield_fly(&mut self) {
        if self.infield_fly_judged || !bb_rules::infield_fly_situation(self.st) {
            return;
        }
        let Ball::Free { path, .. } = &self.ball else {
            return;
        };
        if self.no_catch_at.is_some() || path.at(self.t).1.z > 0.0 {
            return;
        }
        self.infield_fly_judged = true;
        let v = path.at(self.inp.t_contact).1;
        if self.ball_gen > 0 || v.z.atan2(m::hypot(v.x, v.y)) < FLY_MIN_RAD {
            return;
        }
        let Some(needed) = self.infielder_pace(path) else {
            return;
        };
        if needed <= ORDINARY_MPS {
            let t = self.t;
            self.emit(Input::InfieldFlyJudged { t });
            self.infield_fly_at = Some(t);
        }
    }

    /// How fast the best placed infielder has to go from here to be under the ball as it comes
    /// down, m/s on average. `None` for a ball that will come down foul.
    fn infielder_pace(&self, path: &BallPath) -> Option<f64> {
        let down = (0..)
            .map(|k| self.t + k as f64 * 0.02)
            .take_while(|&t| t <= path.t_end())
            .find(|&t| path.at(t).0.z <= CATCH_HEIGHT_M)?;
        let spot = path.at(down).0;
        if spot.y < spot.x.abs() {
            return None;
        }
        let left = (down - self.t).max(DT);
        self.f[..6]
            .iter()
            .map(|fd| (m::hypot(fd.pos.x - spot.x, fd.pos.y - spot.y) - THERE_M).max(0.0) / left)
            .min_by(f64::total_cmp)
    }

    /// The players have heard the call: the batter is as good as out, and nobody is forced.
    pub(super) fn infield_fly_heard(&self) -> bool {
        self.infield_fly_at
            .is_some_and(|t| self.t + 1e-9 >= t + RUNNER_CATCH_CALL_REACT_S)
    }
}
