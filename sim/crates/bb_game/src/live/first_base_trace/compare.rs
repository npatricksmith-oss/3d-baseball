//! A counterfactual receive. Only the launch and the receiver's first look enter
//! the motion solver. Read the game's facts separately, after the attempt.
use super::Attempt;
use crate::game::PitchStep;
use crate::live::first_base::{Contact, Facts, Play, Setup, Trial};
use crate::live::{BASE_L, DT};
use crate::play::base_pos;
use bb_agents::running::{accel_motion, accel_time};
use bb_rules::{Input, ReleaseKind};

/// Dimensions the live agents don't carry. The receiver's height and hand come
/// from the actual defender. Exhibition callers supply these from the roster.
#[derive(Clone, Copy, Debug)]
pub struct Dimensions {
    pub runner_height: f64,
    pub runner_mass: f64,
    pub fielder_mass: f64,
}

impl Default for Dimensions {
    fn default() -> Self {
        let defaults = Trial::default();
        Self {
            runner_height: defaults.runner_height,
            runner_mass: defaults.runner_mass,
            fielder_mass: defaults.fielder_mass,
        }
    }
}

pub struct Evaluation {
    pub trial: Trial,
    pub play: Play,
    /// Sensitivity check only. Same instant, motion limits and estimated spin,
    /// replacing the first perceived position and velocity with an exact sample.
    pub accurate_look: Result<Facts, &'static str>,
}

impl Attempt {
    /// Classify by the starting situation, never by who later made the play.
    pub fn initial_race(&self) -> Result<&super::RunnerSnapshot, &'static str> {
        if self.relay {
            return Err("relay");
        }
        if self.ordinal != 1 {
            return Err("subsequent throw");
        }
        if self.other_runners != 0 {
            return Err("other runners");
        }
        if !self.fair_grounder {
            return Err("not a fair grounded ball");
        }
        if self.receiver & 0x7f != 3 {
            return Err("another fielder covering");
        }
        let r = self.runner.as_ref().ok_or("missing batter-runner")?;
        if !r.forced || r.touched_first || r.scored || r.out || r.s >= BASE_L {
            return Err("no initial race to first");
        }
        Ok(r)
    }

    /// The drill additionally requires a set receiver and straight sprint.
    pub fn evaluate(&self, dims: Dimensions) -> Result<Evaluation, &'static str> {
        let r = self.initial_race()?;
        if !self.set_at_release() {
            return Err("receiver still approaching");
        }
        let read = self.read.as_ref().ok_or("no airborne read")?;
        if r.speed <= 0.0 || r.lane < -1e-6 || r.lane > 0.55 {
            return Err("runner outside straight approach");
        }

        // The drill uses one constant sprint speed. Match the time predicted
        // from the runner's progress, speed and acceleration at release. Never
        // use his eventual touch (often absent when the game awards an out).
        // holder_act releases before move_runners advances the elapsed tick.
        // Project that tick too, using only the pre-step snapshot.
        let (step, speed) = accel_motion(DT, r.speed, r.vmax, r.tau);
        let remaining = BASE_L - r.s - step;
        if remaining <= 0. {
            return Err("runner already arriving");
        }
        let eta = accel_time(remaining, speed, r.vmax, r.tau);
        let bag = base_pos(1);
        let mut flight = self.path.clone();
        for knot in &mut flight.knots {
            knot.s.r -= bag;
            knot.t -= self.t;
        }
        flight.apex_t -= self.t;
        let when = read.t - self.t;
        let mut seen = read.seen;
        seen.r -= bag;
        let (p, v) = flight.at(when);
        // Lateral offset is for the inspector only. Direction, velocity, spin
        // and the field remain in the original sim axes.
        let side = self.player.throws.arm_side();
        let (mut lo, mut hi) = (0., flight.last().t);
        for _ in 0..36 {
            let mid = (lo + hi) * 0.5;
            if flight.at(mid).0.x < 0. {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let mut trial = Trial {
            setup: Setup::Straddle,
            player: self.player,
            runner_height: dims.runner_height,
            runner_mass: dims.runner_mass,
            fielder_mass: dims.fielder_mass,
            runner_speed: remaining / eta,
            runner_distance: remaining,
            runner_lane: r.lane.max(0.),
            speed: self.ball.v.norm(),
            wide: side * flight.at(hi).0.y,
            read_error: side * (p.y - seen.r.y),
            ..Trial::default()
        };
        trial.player.reaction = when;
        let play = trial.run_with_flight(&self.env, &self.field, flight.clone(), seen)?;
        let accurate_look = trial
            .run_with_flight(
                &self.env,
                &self.field,
                flight,
                bb_physics::BallState { r: p, v, ..seen },
            )
            .map(|control| control.facts);
        Ok(Evaluation {
            trial,
            play,
            accurate_look,
        })
    }
}

/// Evidence for this throw alone, in seconds from its release. A later throw,
/// an out stretching for second, and an absent runner touch prove nothing here.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GameEvidence {
    pub control: Option<f64>,
    pub force: Option<f64>,
    pub tag: Option<f64>,
    pub runner: Option<f64>,
    pub out: Option<bool>,
}

impl GameEvidence {
    pub fn for_throw(a: &Attempt, step: &PitchStep) -> Option<Self> {
        if step.play != a.play || step.batter != a.batter {
            return None;
        }
        let release = |f: &&Input| {
            matches!(
                f,
                Input::BallReleasedFromGlove {
                    kind: ReleaseKind::Throw,
                    ..
                }
            )
        };
        let mut facts = step.facts.iter();
        let start = facts
            .by_ref()
            .filter(release)
            .nth(a.ordinal.checked_sub(1)?)?;
        if !matches!(start, Input::BallReleasedFromGlove { fielder, t, .. } if *fielder == a.thrower && *t >= a.t)
        {
            return None;
        }
        let mut game = Self::default();
        for fact in facts.take_while(|f| !release(f)) {
            match *fact {
                Input::GloveSecured { t, fielder, .. } if fielder == a.receiver => {
                    game.control.get_or_insert(t - a.t);
                }
                Input::BaseTouched {
                    t,
                    agent,
                    base: 1,
                    holding_ball: true,
                } if agent == a.receiver => {
                    game.force.get_or_insert(t - a.t);
                }
                Input::TagContact {
                    t,
                    fielder,
                    runner,
                    holding_ball: true,
                } if fielder == a.receiver && runner == a.batter => {
                    game.tag.get_or_insert(t - a.t);
                }
                Input::BaseTouched {
                    t,
                    agent,
                    base: 1,
                    holding_ball: false,
                } if agent == a.batter => {
                    game.runner.get_or_insert(t - a.t);
                    game.out.get_or_insert(false);
                }
                _ => continue,
            }
            // Calls record the time of the deciding fact, before the signal.
            if game.out.is_none()
                && step.calls.iter().any(|c| {
                    c.runner == a.batter
                        && c.base == 1
                        && [game.force, game.tag].contains(&Some(c.t_out - a.t))
                })
            {
                game.out = Some(true);
            }
        }
        Some(game)
    }
}

/// What happened in the physical attempt, irrespective of the game's call.
pub fn reason(f: &Facts) -> &'static str {
    match f.contact {
        Contact::Miss if f.ball_part.is_some() => "throw hit runner",
        Contact::Miss => "missed glove",
        Contact::Rim => "rim deflection",
        Contact::Pocket
            if f.tag
                .is_some_and(|t| f.defender_touch.is_none_or(|d| t < d)) =>
        {
            "held tag"
        }
        Contact::Pocket if f.out && f.control == f.defender_touch => "secured on first",
        Contact::Pocket if f.out => "touched first after control",
        Contact::Pocket if f.control.is_some_and(|t| t >= f.runner_touch) => "runner beat control",
        Contact::Pocket if f.swipe.is_some() => "swipe did not beat runner",
        Contact::Pocket if f.defender_touch.is_some() => "runner beat return to first",
        Contact::Pocket => "secured off first without tag",
    }
}
