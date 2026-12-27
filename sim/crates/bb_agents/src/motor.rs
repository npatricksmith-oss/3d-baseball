//! Execution: intended motor commands plus execution noise (agent-models §1.1, §1.3, §2.3).
//!
//! `Executed*` values go only to `bb_game`, which hands them to the world. Decision code must
//! never read them; an agent learns its own error only by observing the result.

use bb_math::KeyedRng;
use bb_physics::BallState;
use bb_physics::pitch::{PitchShape, launch};

use crate::bunt;
use crate::pitcher::IntendedRelease;

/// Truncation of all execution and perception noise, in σ (agent-models §1.3).
pub const TRUNC_SIGMA: f64 = 4.0;

/// Execution noise scales for a pitch release (agent-models §2.3). All [E] except `angle`,
/// which comes from `Command`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReleaseNoise {
    /// Release-direction σ per axis (yaw and elevation), rad: σ_cmd·command_mult·factors.
    pub angle: f64,
    /// Release-speed σ, m/s.
    pub speed: f64,
    /// Relative spin-rate σ.
    pub spin_rate_rel: f64,
    /// Spin-axis σ, degrees.
    pub spin_axis_deg: f64,
    /// Release-point σ in x and z, m.
    pub point: f64,
}

/// How often a pitch gets away from him, how much larger his miss then is, and how much
/// smaller his other misses are [S]. A real pitcher's misses have longer tails than one normal
/// spread: of 276,050 pitches of 2024 (MLB Stats API) 1.9% crossed more than 2 ft to the side of
/// the middle of the plate, 1.1% above 4.5 ft, and 1.0% would have crossed below the ground. With
/// one spread ours were 0.3, 0.3 and 0.1% (`dirt_pitches`,
/// `analysis/statcast/pitches_that_get_away.py`). The three keep the spread of all his pitches
/// together as `Command` gives it: 0.9 * 0.81^2 + 0.1 * (0.81 * 2.5)^2 = 1.
pub const MISFIRE_SHARE: f64 = 0.1;
pub const MISFIRE_SIZE: f64 = 2.5;
pub const USUAL_MISS: f64 = 0.81;

impl ReleaseNoise {
    /// Noise for a pitcher with base command σ (rad) on a pitch, with the combined
    /// global/fatigue/composure factor `k` (1 = none).
    pub fn new(command: f64, command_mult: f64, k: f64) -> Self {
        Self { angle: command * command_mult * k, speed: 0.45, spin_rate_rel: 0.02, spin_axis_deg: 3.0, point: 0.02 }
    }
}

/// The physical release handed to the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ExecutedRelease {
    pub state: BallState,
    pub shape: PitchShape,
    pub yaw: f64,
    pub elev: f64,
}

/// Apply release noise. Draw order is fixed (yaw, elev, speed, spin rate, spin axis,
/// point x, point z, misfire) and must never change: it is part of the replay contract.
pub fn execute_release(intended: &IntendedRelease, noise: &ReleaseNoise, rng: &mut KeyedRng) -> ExecutedRelease {
    let mut z = || rng.truncated_normal(TRUNC_SIGMA);
    let (across, up) = (z(), z());
    let mut shape = intended.shape;
    shape.speed += noise.speed * z();
    shape.spin_rate *= 1.0 + noise.spin_rate_rel * z();
    shape.spin_axis_deg += noise.spin_axis_deg * z();
    let mut r = intended.r;
    r.x += noise.point * z();
    r.z += noise.point * z();
    let size = if rng.uniform() < MISFIRE_SHARE {
        MISFIRE_SIZE
    } else {
        1.0
    };
    let miss = noise.angle * USUAL_MISS * size;
    let (yaw, elev) = (intended.yaw + miss * across, intended.elev + miss * up);
    ExecutedRelease { state: launch(r, &shape, yaw, elev), shape, yaw, elev }
}

use crate::swing::{BatterAttrs, IntendedSwing, Placement, Swing, apply_placement};

/// Swing execution noise σ (agent-models §3.6, §10).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SwingNoise {
    pub v_offset: f64,
    /// Plane tilt σ per meter of δ_v σ (fixed ratio [E]): rad/m.
    pub tilt_per_m: f64,
    pub reach: f64,
    pub timing: f64,
    /// Relative σ of the swing's speed (its effort) against `BatSpeed`.
    pub effort: f64,
}

impl SwingNoise {
    /// From the batter's attributes with two combined factors (global × composure;
    /// agent-models §3.6): `k_miss` scales the placement and timing σ (δ_v, α, δ_r, t₀),
    /// `k_effort` the effort σ alone.
    pub fn new(b: &BatterAttrs, k_miss: f64, k_effort: f64) -> Self {
        Self {
            v_offset: b.bat_control * k_miss,
            tilt_per_m: PLANE_TILT_PER_M,
            reach: REACH_PER_BAT_CONTROL * b.bat_control * k_miss,
            timing: b.timing * k_miss,
            effort: EFFORT_SIGMA * k_effort,
        }
    }
}

/// Plane-tilt σ (rad) per meter of δ_v σ [E] (agent-models §3.6): 1.0° at grade 50 (δ_v σ
/// 1.2 cm), an engineering estimate.
pub const PLANE_TILT_PER_M: f64 = 1.5;
/// Reach σ δ_r as a fraction of δ_v σ (`BatControl`) [E] (agent-models §3.6).
pub const REACH_PER_BAT_CONTROL: f64 = 0.7;

/// Relative σ of a swing's sweet-spot speed about the batter's `BatSpeed` [E] (agent-models
/// §3.6): Statcast's within-batter SD of bat speed on competitive swings met within 3 in of the
/// batter's own mean depth and over the middle of the plate, 3.2 mph at 71.7 (2025 sample).
pub const EFFORT_SIGMA: f64 = 0.045;

/// The executed swing handed to the world. Draw order (δ_v, α, δ_r, t) is part of the
/// replay contract; the effort is drawn from its own stream (`Purpose::SwingEffort`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ExecutedSwing {
    pub swing: Swing,
    pub placement: Placement,
}

pub fn execute_swing(intended: &IntendedSwing, noise: &SwingNoise, rng: &mut KeyedRng, effort_rng: &mut KeyedRng) -> ExecutedSwing {
    let mut z = || rng.truncated_normal(TRUNC_SIGMA);
    let v_offset = noise.v_offset * z();
    let plane_tilt = noise.v_offset * noise.tilt_per_m * z();
    let reach = noise.reach * z();
    let t_shift = noise.timing * z();
    let effort = noise.effort * effort_rng.truncated_normal(TRUNC_SIGMA);
    let placement = Placement { plane_tilt, v_offset, reach, t_shift, effort };
    ExecutedSwing { swing: apply_placement(intended, &placement), placement }
}

/// How far off a batter holds the bat on one bunt (agent-models §3.9). It grows with his `BatControl`, and
/// `k_miss` scales it as in [`SwingNoise`].
pub fn execute_bunt(b: &BatterAttrs, k_miss: f64, rng: &mut KeyedRng) -> bunt::Hold {
    let hands = b.bat_control * k_miss / BatterAttrs::average_rhb().bat_control;
    bunt::Hold {
        height: bunt::HOLD_SIGMA_M * hands * rng.truncated_normal(TRUNC_SIGMA),
        turn: bunt::TURN_SIGMA_RAD * hands * rng.truncated_normal(TRUNC_SIGMA),
    }
}

/// Execution noise of a throw (agent-models §5.5).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThrowNoise {
    /// Direction σ about the vertical, rad: `ArmAccuracy` times the hurry and balance factors.
    pub direction: f64,
    /// Relative release-speed σ [E].
    pub speed_rel: f64,
    /// Chance that the throw slips: a bad grip or a bad step sends it off [`Self::SLIP_SPREAD`]
    /// times as far.
    pub slip: f64,
}

impl ThrowNoise {
    pub const SPEED_REL: f64 = 0.03;
    /// How much the speed an infielder or outfielder means to throw at varies from throw to
    /// throw, relative σ [S]. A man's throws of one length to first spread 5.5–6.6% about their
    /// mean and outfielders' throws for an out 5–8% (Statcast 2024;
    /// docs/calibration/2026-12-24-throw-speeds.md): with `SPEED_REL` on top this makes 6%. He
    /// aims for the speed he means, so a softer throw goes higher and not short.
    pub const FIELDER_PACE_REL: f64 = 0.052;
    /// How much farther a throw that slips is off, in every direction [E].
    pub const SLIP_SPREAD: f64 = 4.0;
    pub fn new(direction: f64) -> Self {
        Self {
            direction,
            speed_rel: Self::SPEED_REL,
            slip: 0.0,
        }
    }
    pub fn with_slip(self, slip: f64) -> Self {
        Self { slip, ..self }
    }
}

/// The throw as it left the hand: release speed, and the error of its horizontal direction.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ExecutedThrow {
    pub speed: f64,
    pub yaw_err: f64,
    /// Up (positive) or down from the angle he meant, rad.
    pub pitch_err: f64,
}

/// How far a throw is off up or down for how far it is off to the side. Statcast 2024 (20,386
/// throws of infielders to first): the heights at the bag spread by 0.6 m on a 35 m throw, of
/// which the 3% of speed gives about 0.3 m; the rest is 0.7 of the spread to the side.
pub const PITCH_PER_YAW: f64 = 0.7;

/// Apply throw noise to an intended release speed. Draw order (speed, direction) is part of
/// the replay contract.
pub fn execute_throw(speed: f64, noise: &ThrowNoise, rng: &mut KeyedRng) -> ExecutedThrow {
    let speed = speed * (1.0 + noise.speed_rel * rng.truncated_normal(TRUNC_SIGMA));
    let yaw_err = noise.direction * rng.truncated_normal(TRUNC_SIGMA);
    let pitch_err = PITCH_PER_YAW * noise.direction * rng.truncated_normal(TRUNC_SIGMA);
    // A man whose throws never slip draws nothing here.
    let slipped = noise.slip > 0.0 && rng.uniform() < noise.slip;
    let off = if slipped {
        ThrowNoise::SLIP_SPREAD
    } else {
        1.0
    };
    let (yaw_err, pitch_err) = (off * yaw_err, off * pitch_err);
    ExecutedThrow {
        speed,
        yaw_err,
        pitch_err,
    }
}
