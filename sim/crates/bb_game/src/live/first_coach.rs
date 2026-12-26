//! The first-base coach's sign to the batter-runner on a ball hit to the third-base side of
//! the shortstop (agent-models §6.3). It is made from what he sees, and recorded for the
//! viewer. The runner still decides at the bag by his own look: nothing here reaches him.
use super::*;

/// Where on the way to first he gives his one sign, m: the 45-foot mark. Later than that "it
/// will make for a very difficult turn" (Polk, First Base Coach Guidelines).
const SIGN_AT_M: f64 = 45.0 * 0.3048;
/// The shortstop's place among the nine.
const SS: usize = 5;

/// Both arms up (`go` false): round the bag and find the ball. An arm in circles (`go`): try
/// for second. No sign at all means run through the bag.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FirstSign {
    pub at: f64,
    pub runner: AgentId,
    pub go: bool,
    /// What the batter-runner chose at the bag: when, whether he went for second, and his
    /// margin there by his own read, s. `None` when he was not safe at first to choose.
    pub choice: Option<(f64, bool, f64)>,
}

/// What the first-base coach has done on this play.
#[derive(Clone, Copy, Debug, Default)]
pub struct FirstCoach {
    /// He has had his look, whether or not he gave a sign.
    looked: bool,
    pub sign: Option<FirstSign>,
}

impl Sim<'_> {
    /// His one look, as the batter-runner comes to the 45-foot mark. Recording only.
    pub(super) fn first_coach_look(&mut self) {
        if !self.inp.record || self.out.first_coach.looked {
            return;
        }
        let Some(k) = self.r.iter().position(|r| r.start == 0) else {
            return;
        };
        let r = &self.r[k];
        if r.out || r.s < SIGN_AT_M {
            return;
        }
        let runner = r.id;
        let go = self.first_advice(k);
        self.out.first_coach = FirstCoach {
            looked: true,
            sign: go.map(|go| FirstSign {
                at: self.t,
                runner,
                go,
                choice: None,
            }),
        };
    }

    /// The batter-runner's own look at the bag, kept beside the sign he was given.
    pub(super) fn first_coach_answer(&mut self, k: usize, go: bool, margin: f64) {
        let (t, id) = (self.t, self.r[k].id);
        if let Some(sign) = &mut self.out.first_coach.sign
            && sign.runner == id
            && sign.choice.is_none()
        {
            sign.choice = Some((t, go, margin));
        }
    }

    /// His read of the ball for batter-runner `k`: go for second, only round the bag, or no sign.
    /// Like the third-base coach he knows typical legs and arms, never a plan or a rating.
    pub(super) fn first_advice(&self, k: usize) -> Option<bool> {
        let r = &self.r[k];
        let mut g = rng(
            self.inp.seed,
            self.inp.play,
            r.id,
            Purpose::FirstCoach,
            (self.t / DT).round() as u32,
        );
        let errors = core::array::from_fn(|_| g.truncated_normal(4.0));
        // The box the viewer draws: 15 ft foul and 2 m toward home.
        let from = base_pos(1) + Vec3::new(4.572 - 2.0, -4.572 - 2.0, 0.0) / m::sqrt(2.0);
        let deep = |p: Vec3| m::hypot(p.x, p.y) > INFIELD_BREAK_R;
        // Left of the shortstop's place as seen from home, and fair.
        let ss = self.home[SS];
        let his = |p: Vec3| p.x * ss.y < ss.x * p.y && p.x > -p.y;
        // When the ball could be at second, and whether it looks like being caught first.
        let (ball, caught) = match &self.ball {
            Ball::Held { by } => {
                let look = self.observe_holder(*by);
                if !deep(look.pos) || !his(look.pos) {
                    return None;
                }
                let arm = FielderAttrs::average(*by).arm;
                let (release, flight) = self.held_throw_read(*by, look, 2, arm);
                (release + flight, false)
            }
            Ball::Thrown { .. } => {
                let (p, v) = self.throw_observation_from(from, errors);
                if !deep(p) || !his(p) {
                    return None;
                }
                (self.project_runner_throw(p, v, None).time_to(2), false)
            }
            Ball::Free { .. } => {
                let pred = self
                    .ball_look_from(from, errors)
                    .project(self.inp.field, [0.0; 4]);
                let up = self.believed_pickup(&pred);
                if !deep(up.at) || !his(up.at) {
                    return None;
                }
                let down = pred
                    .first_bounce()
                    .map(|b| b.0)
                    .into_iter()
                    .chain(pred.walls.first().map(|w| w.0))
                    .fold(pred.t_end(), f64::min);
                let (release, flight) = self.loose_throw_read(up, 2);
                (
                    release + flight,
                    self.public_contact_since().is_some() && up.t < down,
                )
            }
        };
        let home = self.t + runner_eta_to(r.s, 2, r.direction * r.v);
        // A runner ahead who may still want second keeps the batter at first.
        let blocked = self.r.iter().any(|o| {
            o.start > 0
                && !o.out
                && !o.scored
                && o.s <= 2.0 * BASE_L + 0.5
                && o.s + (o.direction * o.v).max(0.0).powi(2) / (2.0 * BRAKE) <= 2.0 * BASE_L + 0.5
        });
        let margin = ball + self.inp.tag_up.typical_tag_s + tag_extra_at(2) - home
            + RUNNER_TIMING_SIGMA_S * g.truncated_normal(4.0);
        let adv = self.inp.advance.for_decision(0, 2, self.st.outs);
        Some(!caught && !blocked && adv.goes(margin, &self.advance_values(k, 1, home)))
    }
}
