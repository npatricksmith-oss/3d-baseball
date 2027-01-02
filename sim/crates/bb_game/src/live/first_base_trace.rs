//! Opt-in observations of live throws headed to first, including relay legs.
//! A release is counted even if the intended receiver never gets a look.
//! Positions use the game's world axes (metres), times the play clock (seconds).
//! The receiver sees only his noisy observation. The full free flight is for
//! testing what the moving players actually touch.

pub mod compare;

use super::{Ball, Sim, set_on_bag};
use crate::play::{FielderAttrs, base_pos};
use bb_math::Vec3;
use bb_physics::ground::Field;
use bb_physics::{BallState, FlightEnv, Trajectory};
use bb_rules::{AgentId, FairFoul, Half, Input, PlayState};
use std::cell::RefCell;

/// Batter-runner as he stands in the live simulation at release or read,
/// before the runner movement step of that tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RunnerSnapshot {
    /// Progress along the base path in metres from home.
    pub s: f64,
    pub pos: Vec3,
    /// Signed path speed, positive going forward.
    pub speed: f64,
    pub vmax: f64,
    pub tau: f64,
    /// Perpendicular distance from the line to first, positive in foul ground.
    pub lane: f64,
    pub out: bool,
    pub scored: bool,
    pub touched_first: bool,
    /// Force to first still pending at this instant.
    pub forced: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Read {
    pub t: f64,
    /// Observed position and velocity with the spin the receiver expects.
    pub seen: BallState,
    pub receiver_pos: Vec3,
    pub receiver_vel: Vec3,
    pub runner: Option<RunnerSnapshot>,
}

/// The game's estimate of where the throw will pass first, after weighting
/// the observation by typical throws. Diagnostics only, separate from Read.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Estimate {
    pub t: f64,
    pub side: Vec3,
    pub height: f64,
}

#[derive(Clone, Debug)]
pub struct Attempt {
    pub seed: u64,
    pub play: u32,
    pub inning: u8,
    pub half: Half,
    /// One-based among all throws on the play, including throws elsewhere.
    pub ordinal: usize,
    /// Release time.
    pub t: f64,
    pub thrower: AgentId,
    pub receiver: AgentId,
    pub relay: bool,
    pub aim: Vec3,
    pub ball: BallState,
    /// Unimpeded flight from release to ground or wall.
    pub path: Trajectory,
    pub env: FlightEnv,
    pub field: Field,
    pub player: FielderAttrs,
    pub receiver_pos: Vec3,
    pub receiver_vel: Vec3,
    pub batter: AgentId,
    pub runner: Option<RunnerSnapshot>,
    /// Runners on base at the pitch, regardless of subsequent advances or outs.
    pub other_runners: usize,
    /// Already fair and grounded without a catch. Includes a fly that landed.
    pub fair_grounder: bool,
    /// First actual read after the receiver's reaction delay, if he got one.
    pub read: Option<Read>,
    /// Force-play estimates used in the live positioning decision.
    pub estimates: Vec<Estimate>,
}

impl Attempt {
    /// Live stretch eligibility by position and speed at release. A sole
    /// touching the bag is a separate measurement.
    pub fn set_at_release(&self) -> bool {
        set_on_bag(self.receiver_pos, self.receiver_vel, base_pos(1))
    }
}

fn runner(sim: &Sim<'_>) -> Option<RunnerSnapshot> {
    let r = sim.r.iter().find(|r| r.start == 0)?;
    let pos = sim.runner_pos(r);
    let touched_first = sim.out.facts.iter().any(|f| {
        matches!(f, Input::BaseTouched { agent, base: 1, holding_ball: false, .. } if *agent == r.id)
    });
    let forced = matches!(&sim.st.play, PlayState::Live(lp) if lp.runners.iter().any(|x|
        x.runner == r.id && !x.out && x.forced_to == Some(1) && x.at < 1));
    Some(RunnerSnapshot {
        s: r.s,
        pos,
        speed: r.direction * r.v,
        vmax: r.vmax,
        tau: r.tau,
        lane: (pos.x - pos.y) * std::f64::consts::FRAC_1_SQRT_2,
        out: r.out,
        scored: r.scored,
        touched_first,
        forced,
    })
}

thread_local! {
    static RECORDS: RefCell<Option<Vec<Attempt>>> = const { RefCell::new(None) };
}

// Restore the enclosing scope on return or unwind.
struct Scope(Option<Vec<Attempt>>);

impl Drop for Scope {
    fn drop(&mut self) {
        RECORDS.set(self.0.take());
    }
}

/// Collect throws during a synchronous operation on this thread, independently
/// of replay recording. No changes to the simulation or random draws.
pub fn capture<T>(f: impl FnOnce() -> T) -> (T, Vec<Attempt>) {
    let _scope = Scope(RECORDS.replace(Some(Vec::new())));
    let result = f();
    (result, RECORDS.take().expect("active throw capture"))
}

/// Exclude the alternate play used to decide if sunlight hid a fly.
pub(super) fn without_capture<T>(f: impl FnOnce() -> T) -> T {
    let _scope = Scope(RECORDS.take());
    f()
}

pub(super) fn released(sim: &Sim<'_>, thrower: AgentId) {
    RECORDS.with_borrow_mut(|slot| {
        let Some(records) = slot else { return };
        let Ball::Thrown {
            path,
            receiver,
            aim,
            relay,
            to_base: 1,
            ..
        } = &sim.ball
        else {
            return;
        };
        let fd = &sim.f[*receiver];
        let fair_grounder = matches!(&sim.st.play, PlayState::Live(lp)
            if lp.fair == FairFoul::Fair && lp.grounded && !lp.caught);
        records.push(Attempt {
            seed: sim.inp.seed,
            play: sim.inp.play,
            inning: sim.st.inning,
            half: sim.st.half,
            ordinal: sim.out.released.len(),
            t: sim.t,
            thrower,
            receiver: fd.id,
            relay: *relay,
            aim: *aim,
            ball: path.first().s,
            path: path.clone(),
            env: *sim.inp.env,
            field: *sim.inp.field,
            player: fd.a,
            receiver_pos: fd.pos,
            receiver_vel: fd.vel,
            batter: sim.st.batter,
            runner: runner(sim),
            other_runners: sim.r.iter().filter(|r| r.start != 0).count(),
            fair_grounder,
            read: None,
            estimates: Vec::new(),
        });
    });
}

pub(super) fn estimated(sim: &Sim<'_>, read: &super::bag_throw::BagRead) {
    RECORDS.with_borrow_mut(|slot| {
        let Some(last) = slot.as_mut().and_then(|rows| rows.last_mut()) else {
            return;
        };
        if last.seed == sim.inp.seed
            && last.play == sim.inp.play
            && last.ordinal == sim.out.released.len()
        {
            last.estimates.push(Estimate {
                t: sim.t,
                side: read.side,
                height: read.z,
            });
        }
    });
}

pub(super) fn observed(sim: &Sim<'_>, i: usize, release: f64, r: Vec3, v: Vec3) {
    RECORDS.with_borrow_mut(|slot| {
        let Some(last) = slot.as_mut().and_then(|rows| rows.last_mut()) else {
            return;
        };
        let fd = &sim.f[i];
        if last.read.is_some()
            || last.seed != sim.inp.seed
            || last.play != sim.inp.play
            || last.ordinal != sim.out.released.len()
            || last.t != release
            || last.receiver != fd.id
        {
            return;
        }
        last.read = Some(Read {
            t: sim.t,
            seen: BallState {
                r,
                v,
                w: sim.expected_spin(v),
            },
            receiver_pos: fd.pos,
            receiver_vel: fd.vel,
            runner: runner(sim),
        });
    });
}
