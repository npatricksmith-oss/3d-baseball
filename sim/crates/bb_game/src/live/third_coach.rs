//! Third-base advice for discretionary advances home. Each look is independent of
//! the runner's perception. Only the binary signal crosses back to the runner.
use super::*;
use bb_agents::running::{AdvanceParams, AdvanceValues};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CoachAdvice {
    /// Game clock. The sign is visible on this look, with no separate animation delay.
    pub available_at: f64,
    pub go: bool,
    /// Diagnostic only. The runner never gets the coach's estimate.
    pub margin_s: f64,
}

/// Public playback evidence. The opt-in decision trace also has world-side
/// diagnostics, which must stay out of the recorded beliefs.
#[derive(Clone, Copy, Debug)]
pub struct HomeDecision {
    pub runner: AgentId,
    pub advice: CoachAdvice,
    pub margin_s: f64,
    pub own_go: bool,
    pub go: bool,
}

/// A sign can sway a close read by one perceived race spread [E]. A runner
/// whose own choice survives that much contrary evidence waves it off.
pub(super) fn listen(adv: AdvanceParams, values: &AdvanceValues, margin: f64, sign: bool) -> bool {
    let evidence = if sign { adv.sigma_race_s } else { -adv.sigma_race_s };
    adv.goes(margin + evidence, values)
}

impl Sim<'_> {
    pub(super) fn third_advice(&self, k: usize, adv: AdvanceParams) -> CoachAdvice {
        let r = &self.r[k];
        // Target id and observation tick, independent of the runner's private look count.
        let mut g = rng(
            self.inp.seed,
            self.inp.play,
            r.id,
            Purpose::ThirdCoach,
            (self.t / DT).round() as u32,
        );
        let errors = core::array::from_fn(|_| g.truncated_normal(4.0));
        // Same box as the viewer, 15 ft foul and 2 m toward home. Use visible
        // speed and progress with typical legs, never his plan or attributes.
        let from = base_pos(3) + Vec3::new(2.0 - 4.572, -2.0 - 4.572, 0.0) / m::sqrt(2.0);
        let home = self.t + runner_eta_to(r.s, 4, r.direction * r.v);
        let ball = match &self.ball {
            Ball::Thrown { .. } => {
                let (p, v) = self.throw_observation_from(from, errors);
                self.project_runner_throw(p, v, None).time_to(4)
            }
            Ball::Free { .. } => {
                let pred = self.ball_look_from(from, errors).project(self.inp.field, [0.0; 4]);
                let (at, pos) = self
                    .believed_field_intercept(&pred)
                    .unwrap_or_else(|| (pred.t_end() + 1.0, pred.at(pred.t_end()).0));
                at + typical_pickup_s(pos)
                    + typical_throw_time(m::hypot(pos.x, pos.y), self.cut_seen(None, pos, 4))
            }
            Ball::Held { by } => {
                let look = self.observe_holder(*by);
                let mean = FielderAttrs::average(*by);
                let release = look.release_time(self.t, 4, mean, self.f[*by].a.throws);
                release + read_throw_time(mean.arm, m::hypot(look.pos.x, look.pos.y), self.cut_seen(None, look.pos, 4))
            }
        };
        let margin_s = ball + self.inp.tag_up.typical_tag_s + tag_extra_at(4) - home + RUNNER_TIMING_SIGMA_S * g.truncated_normal(4.0);
        let go = adv.goes(margin_s, &self.advance_values(k, 3, home));
        CoachAdvice {
            available_at: self.t,
            go,
            margin_s,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_signs_can_sway_a_close_disagreement() {
        let a = AdvanceParams::default();
        let v = AdvanceValues {
            hold: 0.5,
            safe: 1.0,
            out: 0.0,
        };
        assert!(!a.goes(0.1, &v));
        assert!(listen(a, &v, 0.1, true));
        assert!(a.goes(0.3, &v));
        assert!(!listen(a, &v, 0.3, false));
    }

    #[test]
    fn runner_can_override_either_sign() {
        let a = AdvanceParams::default();
        let v = AdvanceValues {
            hold: 0.5,
            safe: 1.0,
            out: 0.0,
        };
        assert!(!listen(a, &v, -0.5, true));
        assert!(listen(a, &v, 0.8, false));
    }
}
