//! Swing kinematics, v3 (PLAN D23, agent-models §3.6).
//!
//! A continuous per-batter 3D Stance -> Load -> Slot -> Contact -> Follow-Through kinematic
//! swing. Each batter carries a deterministic [`StanceStyle`] defining where his hands and
//! bat barrel sit in the static stance, how he loads into his 3D wrapped/elevated launch pose
//! (Fortenbaugh 2011 / Welch 1995 base), and where he finishes after contact.
//!
//! Inside the hitting zone the bat follows a contact-relative tilted plane matching Statcast
//! contact speed, attack angle, attack direction, tilt, and partial reach. Before the hitting
//! zone (`t_start .. t_join_pre`), smooth C² front-loaded shaping bends the knob and spherical
//! barrel orientation `(az, el)` from the batter's own 3D launch pose into the hitting plane
//! with speed-proportional travel scaling so slower batters never surge mid-swing. Past contact
//! (`t_ext_start .. follow_s`), two C¹ cubic Hermite segments carry the bat continuously through
//! a mid-extension knot (`follow_mid_s`, `follow_mid_elev`) to rest at the batter's finish pose.

use bb_math::units::DEG;
use bb_math::{KeyedRng, Vec3, m};
use bb_observe::Hand;
use bb_physics::bat::{BatProfile, MassProps};
use bb_physics::contact::{BatKinematics, BatPose};

/// Ratio of a bump's half-width at 10% of its peak to its Gaussian width: √(2 ln 10).
pub const START_WIDTHS: f64 = 2.145_966_026_289_347;
/// The swing time (start to contact) at which the template's time constants are authored, s.
pub const T_SWING_REF: f64 = 0.150;
/// σ of the swing's contact time t₀ at `Timing` grade 50, s [E] (agent-models §10). Fitted to
/// Statcast's intercept-depth spread by outcome (R13 F6: fair pulled 6.5 in, fair opposite 7.5,
/// foul 10.2, whiff 15.6) with the sourced time-to-arrival sense in place (plate-discipline note
/// §10; owner Q98). Was 6 ms, a lab interception anchor that left the sim's depth spread short.
pub const TIMING_SIGMA_50_S: f64 = 0.010;
/// Reference average batter speed for D23 travel scaling, m/s (71.6 mph).
pub const REF_BAT_SPEED_MPS: f64 = 32.0;
/// Reference pre-swing load duration from static stance to launch pose, s [E] (Q42).
pub const PRE_SWING_LOAD_S: f64 = 0.22;
/// Time after release when a taken pitch begins easing back from loaded pose to stance, s [E].
pub const TAKE_HOLD_END_S: f64 = 0.38;
/// Duration of the smooth return from loaded pose to stance on a take, s [E].
pub const TAKE_RETURN_S: f64 = 0.24;

// The numbers below were set by eye from one slow-motion clip of one hitter (2026-11-30,
// docs/research/swing/13-betts-clip-stance.md): a plausible look, not measured MLB values.
// They are [E] parameters; the formulas using them are in agent-models §3.6.

/// The way through the slot: on top of the launch blend the hands go out from the chest (toward
/// the plate) and drop, m, and the bat lags behind and stays steeper, rad. Each is multiplied by
/// `SLOT_BELL_NORM · u⁴(1−u)³` while the blend runs. Fitted to the hands and the bat of 33
/// professional hitters 110 to 40 ms before contact (Fortenbaugh 2011, Appendix E;
/// docs/calibration/2026-12-26-hand-path.md, #971).
pub const SLOT_CLEARANCE_M: f64 = 0.36;
pub const SLOT_DROP_M: f64 = 0.12;
pub const SLOT_LAG_RAD: f64 = 12.0 * DEG;
pub const SLOT_STEEP_RAD: f64 = 15.0 * DEG;
/// Normalises the slot bell `u⁴(1−u)³` to 1 at its peak (`u = 4/7`): `7⁷ / (4⁴·3³)`.
pub const SLOT_BELL_NORM: f64 = 823_543.0 / 6_912.0;
/// Mid-extension knob waypoint, as blends of the splice knob `k_e` and the finish knob [E]:
/// x = `K_E_X·k_e.x + F_X·knob_f.x`, y = `knob_f.y`, z = `K_E_Z·k_e.z + F_Z·knob_f.z + LIFT_M`.
/// The hands go most of the way to the finish by the knot, on a tight arc over the lead shoulder.
pub const EXT_WAYPOINT_K_E_X: f64 = 0.10;
pub const EXT_WAYPOINT_FINISH_X: f64 = 0.90;
pub const EXT_WAYPOINT_K_E_Z: f64 = 0.20;
pub const EXT_WAYPOINT_FINISH_Z: f64 = 0.80;
/// Extra height of the mid-extension waypoint, m [E].
pub const EXT_WAYPOINT_LIFT_M: f64 = 0.04;
/// The knot's knob velocity: this fraction of the straight-line speed from the splice to the
/// finish [E].
pub const EXT_WAYPOINT_SPEED_FRAC: f64 = 0.40;

// `StanceStyle::sample` ranges [E]: each quantity is the base value plus `*_SPREAD` times a
// draw in [-1, 1], clamped to `*_RANGE`. Draw order is part of the replay contract.
const STANCE_Z_SPREAD: f64 = 0.06;
const STANCE_Z_RANGE: (f64, f64) = (0.68, 0.80);
const STANCE_X_SPREAD: f64 = 0.05;
const STANCE_X_RANGE: (f64, f64) = (0.22, 0.32);
const STANCE_Y_SPREAD: f64 = 0.05;
const STANCE_Y_RANGE: (f64, f64) = (-0.31, -0.19);
const STANCE_ELEV_SPREAD: f64 = 16.0 * DEG;
const STANCE_ELEV_FROM_HANDS: f64 = 4.0 * DEG;
const STANCE_ELEV_RANGE: (f64, f64) = (44.0 * DEG, 76.0 * DEG);
const STANCE_AZIM_SPREAD: f64 = 30.0 * DEG;
const STANCE_AZIM_RANGE: (f64, f64) = (-210.0 * DEG, -148.0 * DEG);
const LAUNCH_Z_SPREAD: f64 = 0.05;
const LAUNCH_Z_RANGE: (f64, f64) = (0.68, 0.79);
const LAUNCH_X_SPREAD: f64 = 0.05;
const LAUNCH_X_RANGE: (f64, f64) = (0.20, 0.30);
const LAUNCH_Y_SPREAD: f64 = 0.05;
const LAUNCH_Y_RANGE: (f64, f64) = (-0.33, -0.21);
const LAUNCH_ELEV_SPREAD: f64 = 15.0 * DEG;
const LAUNCH_ELEV_FROM_HANDS: f64 = 4.0 * DEG;
const LAUNCH_ELEV_RANGE: (f64, f64) = (34.0 * DEG, 66.0 * DEG);
const LAUNCH_AZIM_SPREAD: f64 = 24.0 * DEG;
const LAUNCH_AZIM_RANGE: (f64, f64) = (-224.0 * DEG, -176.0 * DEG);
const FINISH_Z_SPREAD: f64 = 0.04;
const FINISH_Z_RANGE: (f64, f64) = (0.75, 0.86);
const FINISH_X_SPREAD: f64 = 0.04;
const FINISH_X_RANGE: (f64, f64) = (-0.20, -0.10);
const FINISH_Y_SPREAD: f64 = 0.05;
const FINISH_Y_RANGE: (f64, f64) = (0.18, 0.30);
const FINISH_ELEV_SPREAD: f64 = 20.0 * DEG;
const FINISH_ELEV_RANGE: (f64, f64) = (-26.0 * DEG, 16.0 * DEG);
const FINISH_AZIM_SPREAD: f64 = 22.0 * DEG;
const FINISH_AZIM_RANGE: (f64, f64) = (205.0 * DEG, 260.0 * DEG);

/// Per-batter stance, launch barrel setup, and follow-through finish style [E] (PLAN D23,
/// agent-models §3.6). Authored for a right-handed batter (+X toward plate from batter's
/// stance spot, +Y toward pitcher, +Z up); left-handed batters mirror X automatically.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StanceStyle {
    /// Static stance knob offset from batter pivot (x toward plate > 0, y toward pitcher), m.
    pub stance_knob_x: f64,
    pub stance_knob_y: f64,
    /// Static stance knob height as a fraction of batter height.
    pub stance_knob_z_frac: f64,
    /// Static stance barrel elevation above horizontal, rad.
    pub stance_elev: f64,
    /// Static stance barrel horizontal azimuth (Fortenbaugh convention: 0° = across plate,
    /// −90° = catcher, −180° = behind batter, −222° = wrapped behind head), rad.
    pub stance_azim: f64,
    /// Launch knob offset from batter pivot at `t_start` (includes stride/coil carry), m.
    pub launch_knob_x: f64,
    pub launch_knob_y: f64,
    /// Launch knob height as a fraction of batter height.
    pub launch_knob_z_frac: f64,
    /// Launch barrel elevation at `t_start`, rad.
    pub launch_elev: f64,
    /// Launch barrel azimuth at `t_start`, rad.
    pub launch_azim: f64,
    /// Follow-through finish knob offset from batter pivot, m.
    pub finish_knob_x: f64,
    pub finish_knob_y: f64,
    /// Follow-through finish knob height as a fraction of batter height.
    pub finish_knob_z_frac: f64,
    /// Follow-through finish barrel elevation, rad.
    pub finish_elev: f64,
    /// Follow-through finish barrel azimuth (unwrapped past contact), rad.
    pub finish_azim: f64,
    /// Follow-through duration after nominal contact `t_c`, s [E].
    pub follow_s: f64,
}

impl Default for StanceStyle {
    /// The base hitter's stance, launch and high-wrap finish, set by eye from one slow-motion
    /// clip of one hitter (2026-11-30, docs/research/swing/13-betts-clip-stance.md); the order
    /// of the motion follows Fortenbaugh (2011) / Welch (1995), but these numbers are not theirs
    /// and not measured MLB values. Hands sit at upper-chest height with room off the ribs in
    /// stance, gather subtly back during the pre-swing load (clearing the neck and helmet), and
    /// finish high over the lead shoulder.
    fn default() -> Self {
        Self {
            stance_knob_x: 0.27,
            stance_knob_y: -0.24,
            stance_knob_z_frac: 0.74,
            stance_elev: 58.0 * DEG,
            stance_azim: -186.0 * DEG,
            launch_knob_x: 0.25,
            launch_knob_y: -0.27,
            launch_knob_z_frac: 0.73,
            launch_elev: 50.0 * DEG,
            launch_azim: -214.0 * DEG,
            finish_knob_x: -0.15,
            finish_knob_y: 0.24,
            finish_knob_z_frac: 0.81,
            finish_elev: -10.0 * DEG,
            finish_azim: 235.0 * DEG,
            follow_s: 0.34,
        }
    }
}

impl StanceStyle {
    /// Deterministic per-player stance and finish variation drawn from `rng` (PLAN D23).
    /// Produces distinct, physically valid MLB setups (upright/high hands, low/compact,
    /// classic balanced, deep wrap, and varied follow-through heights) while keeping the
    /// hands behind the rear shoulder so the bat clears the batter's neck and helmet.
    pub fn sample(rng: &mut KeyedRng) -> Self {
        let base = Self::default();
        // Normalized draws in [-1, 1] via truncated normal / 2.5 clamped.
        let mut draw = || (rng.truncated_normal(2.5) / 2.5).clamp(-1.0, 1.0);
        let hand_z = draw();      // -1 low hands .. +1 high hands
        let barrel_el = draw();   // -1 flatter relaxed .. +1 upright steep
        let barrel_az = draw();   // -1 deeper wrap .. +1 tipped back toward catcher
        let hand_xy = draw();     // -1 deeper/closer .. +1 further toward plate
        let finish_hi = draw();   // -1 compact mid finish .. +1 high sweeping wrap

        let stance_knob_z_frac = (base.stance_knob_z_frac + STANCE_Z_SPREAD * hand_z).clamp(STANCE_Z_RANGE.0, STANCE_Z_RANGE.1);
        let stance_knob_x = (base.stance_knob_x + STANCE_X_SPREAD * hand_xy).clamp(STANCE_X_RANGE.0, STANCE_X_RANGE.1);
        let stance_knob_y = (base.stance_knob_y - STANCE_Y_SPREAD * hand_xy).clamp(STANCE_Y_RANGE.0, STANCE_Y_RANGE.1);
        let stance_elev = (base.stance_elev + STANCE_ELEV_SPREAD * barrel_el + STANCE_ELEV_FROM_HANDS * hand_z).clamp(STANCE_ELEV_RANGE.0, STANCE_ELEV_RANGE.1);
        let stance_azim = (base.stance_azim + STANCE_AZIM_SPREAD * barrel_az).clamp(STANCE_AZIM_RANGE.0, STANCE_AZIM_RANGE.1);

        // Launch pose retains a real share of the batter's own stance barrel height & wrap,
        // while keeping hands back behind the rear shoulder and inside Fortenbaugh's launch envelope.
        let launch_knob_z_frac = (base.launch_knob_z_frac + LAUNCH_Z_SPREAD * hand_z).clamp(LAUNCH_Z_RANGE.0, LAUNCH_Z_RANGE.1);
        let launch_knob_x = (base.launch_knob_x + LAUNCH_X_SPREAD * hand_xy).clamp(LAUNCH_X_RANGE.0, LAUNCH_X_RANGE.1);
        let launch_knob_y = (base.launch_knob_y - LAUNCH_Y_SPREAD * hand_xy).clamp(LAUNCH_Y_RANGE.0, LAUNCH_Y_RANGE.1);
        let launch_elev = (base.launch_elev + LAUNCH_ELEV_SPREAD * barrel_el + LAUNCH_ELEV_FROM_HANDS * hand_z).clamp(LAUNCH_ELEV_RANGE.0, LAUNCH_ELEV_RANGE.1);
        let launch_azim = (base.launch_azim + LAUNCH_AZIM_SPREAD * barrel_az).clamp(LAUNCH_AZIM_RANGE.0, LAUNCH_AZIM_RANGE.1);

        let finish_knob_z_frac = (base.finish_knob_z_frac + FINISH_Z_SPREAD * finish_hi).clamp(FINISH_Z_RANGE.0, FINISH_Z_RANGE.1);
        let finish_knob_x = (base.finish_knob_x - FINISH_X_SPREAD * finish_hi).clamp(FINISH_X_RANGE.0, FINISH_X_RANGE.1);
        let finish_knob_y = (base.finish_knob_y + FINISH_Y_SPREAD * finish_hi).clamp(FINISH_Y_RANGE.0, FINISH_Y_RANGE.1);
        let finish_elev = (base.finish_elev + FINISH_ELEV_SPREAD * finish_hi).clamp(FINISH_ELEV_RANGE.0, FINISH_ELEV_RANGE.1);
        let finish_azim = (base.finish_azim + FINISH_AZIM_SPREAD * finish_hi).clamp(FINISH_AZIM_RANGE.0, FINISH_AZIM_RANGE.1);

        Self {
            stance_knob_x,
            stance_knob_y,
            stance_knob_z_frac,
            stance_elev,
            stance_azim,
            launch_knob_x,
            launch_knob_y,
            launch_knob_z_frac,
            launch_elev,
            launch_azim,
            finish_knob_x,
            finish_knob_y,
            finish_knob_z_frac,
            finish_elev,
            finish_azim,
            follow_s: base.follow_s,
        }
    }
}

/// Physical batter attributes in internal units (agent-models §10).
#[derive(Clone, Debug, PartialEq)]
pub struct BatterAttrs {
    pub bats: Hand,
    /// Standing height, m.
    pub height: f64,
    /// Sweet-spot speed at the nominal contact instant, m/s (`BatSpeed`, §3.6).
    pub bat_speed: f64,
    /// Swing start (hands at 10% of their peak rate) to contact, s (`QuickHands`).
    pub t_swing: f64,
    /// σ of the vertical offset δ_v, m (`BatControl`).
    pub bat_control: f64,
    /// σ of the contact time, s (`Timing`).
    pub timing: f64,
    /// Mid-swing correction speed of the aim point, m/s (`Adjustability`).
    pub adjustability: f64,
    /// Per-batter stance, launch barrel setup, and follow-through style (PLAN D23).
    pub stance: StanceStyle,
}

impl BatterAttrs {
    pub fn average_rhb() -> Self {
        Self {
            bats: Hand::Right,
            height: 1.85,
            bat_speed: 32.0,
            t_swing: 0.150,
            bat_control: 0.012,
            timing: TIMING_SIGMA_50_S,
            adjustability: 0.6,
            stance: StanceStyle::default(),
        }
    }
}

/// Template geometry and timing [E] (agent-models §3.6), for a right-handed batter (mirrored
/// in x for left-handers). Angles in rad, lengths in m, times in s at T_swing = 0.150 s.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SwingTemplate {
    /// Stance reference (the batter's box): x from the plate's center line, y, and z as a
    /// fraction of height.
    pub pivot_x: f64,
    pub pivot_y: f64,
    pub pivot_z_frac: f64,
    /// Lateral position of the hand-arc center C, m (right-handed; mirrored).
    pub center_x: f64,
    /// Hand radius limits as fractions of height (hands in tight, arms fully extended).
    pub rho_min_frac: f64,
    pub rho_max_frac: f64,
    /// Partial reach adjustment g (agent-models §3.6 step 7) [E].
    pub reach_gain: f64,
    /// Hands' angular rate over the bat's at t_c (q).
    pub hand_rate_ratio: f64,
    /// In-plane lag θ − φ at t_c, rad (λ_c).
    pub lag_c: f64,
    /// Hands' bump width, bat's bump width, bat's peak offset from t_c (at T_SWING_REF).
    pub hand_width: f64,
    pub bat_width: f64,
    pub bat_peak: f64,
    /// Contact depth y_c(x) = y0 + k·x_inside (inside pitches met out front), m.
    pub contact_y0: f64,
    pub contact_k: f64,
    /// Attack angle at a middle-height aim, and its change per zone height, rad.
    pub attack_angle: f64,
    pub attack_angle_h: f64,
    /// Swing path tilt at a middle aim, per zone height, per m inside, rad.
    pub tilt: f64,
    pub tilt_h: f64,
    pub tilt_x: f64,
    /// Attack direction (pull-positive) at the plate's center line, and per m inside, rad.
    pub direction: f64,
    pub direction_x: f64,
    /// The batter's strike zone as fractions of height (normalizes the aim's height).
    pub zone_bottom_frac: f64,
    pub zone_top_frac: f64,
    /// Vertical offset of the aim point from the predicted ball center, m [E].
    pub aim_offset_z: f64,
    /// Mid-swing adjustment stops this long before the aim time, s [E].
    pub adj_cutoff_s: f64,
    /// The swing's phase rate may change by at most this fraction over the swing still to
    /// come after motor latency [E].
    pub adj_phase_frac: f64,
    /// A check swing can start only before this fraction of the swing's start-to-contact
    /// *time* [E].
    /// Time relative to `t_c` (at `T_SWING_REF`) where the 3D launch shaping finishes joining
    /// the hitting plane, s [E] (negative, inside the contact window).
    pub launch_join_s: f64,
    /// Time after `t_c` (at `T_SWING_REF`) where the post-contact follow-through splice begins, s [E].
    pub follow_start_s: f64,
    /// Time after `t_c` of the mid-extension knot (looked at in one clip; 125 ms), s [E].
    pub follow_mid_s: f64,
    /// Bat barrel elevation at the mid-extension knot, rad [E] (33°; it was 28° before 2026-11-30).
    pub follow_mid_elev: f64,
    /// Azimuth rate retention at the mid-extension knot as a fraction of the splice rate [E].
    pub follow_mid_rate_frac: f64,
    /// Maximum peak launch-blend speed as a fraction of effective `bat_speed` [E] (prevents
    /// mid-swing speed surges for slow batters or quick-hands swings from extreme stances).
    pub launch_speed_budget: f64,
    /// Unwrapped forward azimuth threshold for a checked swing to be ruled a swing, rad [E]
    /// (rules-spec §4.5: `0.0` = perpendicular to the home–pitcher line).
    pub check_swing_azim_rad: f64,
}

impl Default for SwingTemplate {
    fn default() -> Self {
        Self {
            pivot_x: -0.92,
            pivot_y: -0.05,
            pivot_z_frac: 0.60,
            center_x: -1.10,
            rho_min_frac: 0.15,
            rho_max_frac: 0.46,
            reach_gain: 0.6,
            hand_rate_ratio: 0.32,
            lag_c: 0.0,
            hand_width: 0.055,
            bat_width: 0.055,
            bat_peak: 0.008,
            contact_y0: 0.44,
            contact_k: 0.125,
            attack_angle: 8.0 * DEG,
            attack_angle_h: -8.7 * DEG,
            tilt: 32.0 * DEG,
            tilt_h: -9.9 * DEG,
            tilt_x: 11.0 * DEG,
            direction: 0.0,
            direction_x: 16.6 * DEG,
            zone_bottom_frac: 0.27,
            zone_top_frac: 0.535,
            aim_offset_z: -0.020,
            adj_cutoff_s: 0.150,
            adj_phase_frac: 0.10,
            launch_join_s: -0.020,
            follow_start_s: 0.022,
            follow_mid_s: 0.125,
            follow_mid_elev: 33.0 * DEG,
            follow_mid_rate_frac: 0.42,
            launch_speed_budget: 0.72,
            check_swing_azim_rad: 0.0,
        }
    }
}

impl SwingTemplate {
    pub fn side(bats: Hand) -> f64 {
        // RHB stands on the third-base side (−X); mirror for LHB.
        match bats {
            Hand::Right => 1.0,
            Hand::Left => -1.0,
        }
    }
    /// The stance reference point (batter's box), not the swing's center.
    pub fn pivot(&self, b: &BatterAttrs) -> Vec3 {
        Vec3::new(Self::side(b.bats) * self.pivot_x, self.pivot_y, self.pivot_z_frac * b.height)
    }
    /// Contact depth for a pitch at plate x (agent-models §3.6).
    pub fn contact_y(&self, b: &BatterAttrs, x: f64) -> f64 {
        self.contact_y0 + self.contact_k * self.x_inside(b, x)
    }
    /// Distance inside of the plate's center line (toward the batter), m.
    pub fn x_inside(&self, b: &BatterAttrs, x: f64) -> f64 {
        -Self::side(b.bats) * x
    }
    /// The aim's height in the batter's zone: 0 at the bottom, 1 at the top.
    pub fn zone_height(&self, b: &BatterAttrs, z: f64) -> f64 {
        let (lo, hi) = (self.zone_bottom_frac * b.height, self.zone_top_frac * b.height);
        (z - lo) / (hi - lo)
    }
    /// Planned attack angle at an aim point (rad).
    pub fn attack_angle_at(&self, b: &BatterAttrs, aim: Vec3) -> f64 {
        self.attack_angle + self.attack_angle_h * (self.zone_height(b, aim.z) - 0.5)
    }
    /// Planned swing path tilt at an aim point (rad), before the |α| < β guard.
    pub fn tilt_at(&self, b: &BatterAttrs, aim: Vec3) -> f64 {
        self.tilt + self.tilt_h * (self.zone_height(b, aim.z) - 0.5) + self.tilt_x * self.x_inside(b, aim.x)
    }
    /// Planned attack direction at an aim point (rad, pull-positive).
    pub fn direction_at(&self, b: &BatterAttrs, aim: Vec3) -> f64 {
        self.direction + self.direction_x * self.x_inside(b, aim.x)
    }
    /// The bat's vertical angle at contact for an aim point with the planned attack angle (rad,
    /// negative = barrel below the hands).
    pub fn bat_angle(&self, b: &BatterAttrs, aim: Vec3) -> f64 {
        let a = self.attack_angle_at(b, aim);
        let beta = guard_tilt(self.tilt_at(b, aim), a);
        -m::asin(m::sqrt((m::sin(beta) * m::sin(beta) - m::sin(a) * m::sin(a)).max(0.0)))
    }
    /// Counterfactual geometry (R13 check 4).
    pub fn with_bat_angle(&self, b: &BatterAttrs, aim: Vec3, angle: f64) -> Self {
        let a = self.attack_angle_at(b, aim);
        let beta = m::asin(m::sqrt(m::sin(angle) * m::sin(angle) + m::sin(a) * m::sin(a)).min(1.0));
        Self { tilt: self.tilt + beta - self.tilt_at(b, aim), ..*self }
    }
}

/// Convert Fortenbaugh spherical bat angles `(az, el)` and rates `(daz, del)` to unit axis and
/// exact twist-free angular velocity `ω = â × dâ/dt` (for `side = +1` RHB, `-1` LHB).
#[inline]
pub fn spherical_axis_omega(az: f64, el: f64, daz: f64, del: f64, side: f64) -> (Vec3, Vec3) {
    let (ce, se) = (m::cos(el), m::sin(el));
    let (ca, sa) = (m::cos(az), m::sin(az));
    let a = Vec3::new(side * ce * ca, ce * sa, se);
    let da = Vec3::new(side * (-se * ca * del - ce * sa * daz), -se * sa * del + ce * ca * daz, ce * del);
    (a, a.cross(da))
}

/// Convert a unit bat axis to Fortenbaugh spherical `(az, el)` in `[-π, π] × [-π/2, π/2]`.
#[inline]
pub fn axis_to_az_el(a: Vec3, side: f64) -> (f64, f64) {
    let el = m::asin(a.z.clamp(-1.0, 1.0));
    let az = m::atan2(a.y, side * a.x);
    (az, el)
}

/// C² quintic smoothstep on `[0, 1]`, returning `(s, ds/du)`.
#[inline]
fn smooth5(u: f64) -> (f64, f64) {
    let u = u.clamp(0.0, 1.0);
    let u2 = u * u;
    let u3 = u2 * u;
    (u3 * (10.0 - 15.0 * u + 6.0 * u2), 30.0 * u2 * (1.0 - 2.0 * u + u2))
}

/// Front-loaded C² launch decay on `[0, 1]`: `w(u) = (1 − u)³(1 + 3u)`, `dw/du = −12u(1 − u)²`.
/// Starts at 1 with zero slope, peaks unwind rate at `u = 1/3` (Fortenbaugh's initiation), and
/// reaches zero value, slope, and curvature at `u = 1`.
#[inline]
fn early_decay(u: f64) -> (f64, f64) {
    let u = u.clamp(0.0, 1.0);
    let om = 1.0 - u;
    (om * om * om * (1.0 + 3.0 * u), -12.0 * u * om * om)
}

/// Cubic Hermite interpolation on `[0, 1]`, returning `(p, dp/du)`.
#[inline]
fn hermite3(u: f64, p0: f64, v0: f64, p1: f64, v1: f64) -> (f64, f64) {
    let u = u.clamp(0.0, 1.0);
    let u2 = u * u;
    let u3 = u2 * u;
    let p = (2.0 * u3 - 3.0 * u2 + 1.0) * p0 + (u3 - 2.0 * u2 + u) * v0 + (-2.0 * u3 + 3.0 * u2) * p1 + (u3 - u2) * v1;
    let dp = (6.0 * u2 - 6.0 * u) * p0 + (3.0 * u2 - 4.0 * u + 1.0) * v0 + (-6.0 * u2 + 6.0 * u) * p1 + (3.0 * u2 - 2.0 * u) * v1;
    (p, dp)
}

#[inline]
fn hermite3_vec(u: f64, p0: Vec3, v0: Vec3, p1: Vec3, v1: Vec3) -> (Vec3, Vec3) {
    let (x, dx) = hermite3(u, p0.x, v0.x, p1.x, v1.x);
    let (y, dy) = hermite3(u, p0.y, v0.y, p1.y, v1.y);
    let (z, dz) = hermite3(u, p0.z, v0.z, p1.z, v1.z);
    (Vec3::new(x, y, z), Vec3::new(dx, dy, dz))
}

/// A batter's static stance bat pose `(knob, unit axis)` in world sim coordinates, standing at
/// `pivot_spot` (ground point `(pivot_x, pivot_y, 0)`).
pub fn stance_bat_pose(b: &BatterAttrs, pivot_spot: Vec3) -> (Vec3, Vec3) {
    let side = SwingTemplate::side(b.bats);
    let st = &b.stance;
    let knob = Vec3::new(pivot_spot.x + side * st.stance_knob_x, pivot_spot.y + st.stance_knob_y, st.stance_knob_z_frac * b.height);
    let (axis, _) = spherical_axis_omega(st.stance_azim, st.stance_elev, 0.0, 0.0, side);
    (knob, axis)
}

/// A batter's pre-swing load pose `(knob, unit axis)` at pitch time `t` (release = 0) on ANY
/// pitch (swing or take, Q42). Moves smoothly from static stance at `t = 0` to `(knob_l, az_l, el_l)`
/// by `t_load_end` using C² quintic smoothstep. When `take_return` is `Some((t_ret, dur))`,
/// eases back smoothly to static stance after the pitch passes.
/// Pre-swing load state `(knob, az_unwrapped, el)` from static stance toward `launch_target`.
pub fn load_bat_state(
    b: &BatterAttrs,
    pivot_spot: Vec3,
    launch_target: (Vec3, f64, f64),
    t: f64,
    t_load_end: f64,
    take_return: Option<(f64, f64)>,
) -> (Vec3, f64, f64) {
    let side = SwingTemplate::side(b.bats);
    let st = &b.stance;
    let k0 = Vec3::new(pivot_spot.x + side * st.stance_knob_x, pivot_spot.y + st.stance_knob_y, st.stance_knob_z_frac * b.height);
    let (k1, az1, el1) = launch_target;
    let u_in = if t_load_end > 1e-6 { (t / t_load_end).clamp(0.0, 1.0) } else { 1.0 };
    let (mut w, _) = smooth5(u_in);
    if let Some((t_ret, dur)) = take_return {
        if t > t_ret && dur > 1e-6 {
            let (r, _) = smooth5(((t - t_ret) / dur).clamp(0.0, 1.0));
            w *= 1.0 - r;
        }
    }
    let knob = k0 + (k1 - k0) * w;
    let az = st.stance_azim + (az1 - st.stance_azim) * w;
    let el = st.stance_elev + (el1 - st.stance_elev) * w;
    (knob, az, el)
}

pub fn load_bat_pose(
    b: &BatterAttrs,
    pivot_spot: Vec3,
    launch_target: (Vec3, f64, f64),
    t: f64,
    t_load_end: f64,
    take_return: Option<(f64, f64)>,
) -> (Vec3, Vec3) {
    let side = SwingTemplate::side(b.bats);
    let (knob, az, el) = load_bat_state(b, pivot_spot, launch_target, t, t_load_end, take_return);
    let (axis, _) = spherical_axis_omega(az, el, 0.0, 0.0, side);
    (knob, axis)
}

/// Default launch target `(knob_l, az_l, el_l)` for a taken pitch (independent of any aim).
pub fn default_launch_target(b: &BatterAttrs, pivot_spot: Vec3) -> (Vec3, f64, f64) {
    let side = SwingTemplate::side(b.bats);
    let st = &b.stance;
    let knob = Vec3::new(pivot_spot.x + side * st.launch_knob_x, pivot_spot.y + st.launch_knob_y, st.launch_knob_z_frac * b.height);
    (knob, st.launch_azim, st.launch_elev)
}

/// How much steeper than |α| a plane raised by the tilt guard is, rad [E].
pub const TILT_GUARD_MARGIN: f64 = DEG;

fn guard_tilt(beta: f64, alpha: f64) -> f64 {
    if alpha.abs() >= beta { alpha.abs() + TILT_GUARD_MARGIN } else { beta }
}

/// Placement θ (agent-models §3.6), as deviations applied by execution noise.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Placement {
    /// Swing-plane tilt change (attack angle), rad.
    pub plane_tilt: f64,
    /// Vertical offset of the whole swing, m.
    pub v_offset: f64,
    /// Reach change: the whole swing moved along the bat's contact axis, m.
    pub reach: f64,
    /// Contact-time shift, s.
    pub t_shift: f64,
    /// Relative change of the swing's speed (effort): scales sweet-spot speed by 1 + effort.
    pub effort: f64,
}

/// One Gaussian rate bump about t_c: rate(τ) = peak·exp(−(τ − τ_p)²/2w²).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bump {
    /// Peak rate, rad/s.
    pub peak: f64,
    /// Width, s.
    pub width: f64,
    /// Peak time relative to t_c, s.
    pub at: f64,
}

impl Bump {
    fn through(rate_c: f64, width: f64, at: f64) -> Self {
        let g = (at / width) * (at / width);
        Bump { peak: rate_c / m::exp(-0.5 * g), width, at }
    }
    fn rate(&self, tau: f64) -> f64 {
        let x = (tau - self.at) / self.width;
        self.peak * m::exp(-0.5 * x * x)
    }
    fn angle(&self, tau: f64) -> f64 {
        let c = self.peak * self.width * m::sqrt(core::f64::consts::FRAC_PI_2);
        let s = self.width * core::f64::consts::SQRT_2;
        c * (m::erf((tau - self.at) / s) - m::erf(-self.at / s))
    }
}

/// An analytic 3D swing: continuous from launch (`t_start`) through contact (`t_c`) to the
/// batter's finish pose (`t_c + follow_s`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Swing {
    /// Hand-arc center C of the hitting-zone core.
    pub pivot: Vec3,
    /// Swing-plane normal at contact, the direction of the angular velocity (unit).
    pub n: Vec3,
    /// Bat axis at the nominal contact instant (unit, knob → tip).
    pub axis_c: Vec3,
    /// Direction from C to the knob at the nominal contact instant (unit, in the plane).
    pub hand_c: Vec3,
    /// Hand radius ρ, m.
    pub rho: f64,
    /// Hands' and bat's angular-rate bumps for the hitting-zone core.
    pub hands: Bump,
    pub bat: Bump,
    /// Nominal contact time, s.
    pub t_c: f64,
    /// Bat center of mass from the knob, m.
    pub u_cm: f64,
    /// Check swing: when braking starts (agent-models §3.6). Time-warp decays linearly to
    /// rest over [`BRAKE_S`].
    pub t_brake: Option<f64>,
    /// How long a check swing takes to come to rest, s ([`Swing::brake`]).
    pub brake_s: f64,
    /// Handedness sign (+1 RHB, −1 LHB).
    pub side: f64,
    /// Swing start-to-contact duration, s.
    pub t_swing: f64,
    /// Follow-through duration past `t_c`, s.
    pub follow_s: f64,
    /// Pre-contact launch join instant relative to `t_c`, s (negative).
    pub t_join_pre: f64,
    /// Post-contact extension splice instant relative to `t_c`, s (positive).
    pub t_ext_start: f64,
    /// Mid-follow-through high-extension knot relative to `t_c`, s.
    pub t_ext_mid: f64,
    /// Contact bat azimuth (unwrapped reference), rad.
    pub az_c: f64,
    /// 3D Launch pose `(knob, az, el)` at `t_start`.
    pub knob_l: Vec3,
    pub az_l: f64,
    pub el_l: f64,
    /// Precomputed hitting-zone exit state at `t_ext_start` for C¹ follow-through.
    k_e: Vec3,
    vk_e: Vec3,
    az_e: f64,
    el_e: f64,
    daz_e: f64,
    del_e: f64,
    /// Mid-follow-through knot at `t_ext_mid` (`follow_mid_s`, `follow_mid_elev`).
    k_mid: Vec3,
    vk_mid: Vec3,
    az_mid: f64,
    el_mid: f64,
    daz_mid: f64,
    del_mid: f64,
    /// 3D Finish pose `(knob, az, el)` at `t_c + follow_s`.
    pub knob_f: Vec3,
    pub az_f: f64,
    pub el_f: f64,
    /// Unwrapped forward azimuth threshold for a checked swing to be ruled a swing, rad [E].
    pub check_swing_azim_rad: f64,
}

/// The shortest time in which a check swing comes to rest, s [E] (agent-models §3.6).
pub const BRAKE_S: f64 = 0.040;
/// How quickly his hands can slow the turning bat, rad/s² [D]: about as quickly as they bring
/// it up to speed in a full swing (agent-models §3.6).
pub const BRAKE_TURN: f64 = 700.0;
/// From the moment he sees that he must stop to the moment the bat begins to slow, s [S: Hall
/// et al. 2022, stopping a movement timed to a target, 36 adults, 226 ms; Gray 2009 found about
/// 212 ms in a batting simulator] (agent-models §3.6).
pub const STOP_REACTION_S: f64 = 0.226;
/// Its spread from one stop to the next, SD in s [E]: Petrich & Clark's hitter (2018) always
/// stopped with 380 ms left and never with less than 240 ms.
pub const STOP_REACTION_SD_S: f64 = 0.030;

/// One draw of how long he takes to react when he must stop a swing, s.
pub fn stop_reaction(rng: &mut KeyedRng) -> f64 {
    STOP_REACTION_S + STOP_REACTION_SD_S * rng.truncated_normal(3.0)
}

impl Swing {
    /// Stop the swing from time `t` on (agent-models §3.6). A bat that already turns quickly needs
    /// longer to come to rest, because his hands can slow it only at [`BRAKE_TURN`].
    pub fn brake(&mut self, t: f64) {
        self.t_brake = None;
        self.brake_s = BRAKE_S.max(self.angular_speed(t) / BRAKE_TURN);
        self.t_brake = Some(t);
    }

    /// Time-warp braking: `(t_eff, dt_eff/dt)`. Exact chain rule gives C¹ velocity decay to 0.
    #[inline]
    fn brake_time(&self, t: f64) -> (f64, f64) {
        match self.t_brake {
            Some(tb) if t > tb => {
                let s = (t - tb).min(self.brake_s);
                (
                    tb + s - s * s / (2.0 * self.brake_s),
                    1.0 - s / self.brake_s,
                )
            }
            _ => (t, 1.0),
        }
    }

    /// Evaluate the hitting-zone planar core at `tau = t_eff - t_c`:
    /// `(knob, v_knob, az_unwrapped, el, daz, del)`.
    fn planar_at(&self, tau: f64) -> (Vec3, Vec3, f64, f64, f64, f64) {
        let phi = self.hands.angle(tau);
        let dphi = self.hands.rate(tau);
        let th = self.bat.angle(tau);
        let dth = self.bat.rate(tau);
        let e = self.hand_c.rotate(self.n, phi);
        let a = self.axis_c.rotate(self.n, th);
        let knob = self.pivot + e * self.rho;
        let v_knob = self.n.cross(e) * (self.rho * dphi);
        let da = self.n.cross(a) * dth;
        let (mut az, el) = axis_to_az_el(a, self.side);
        let pi = core::f64::consts::PI;
        while az - self.az_c > pi {
            az -= 2.0 * pi;
        }
        while az - self.az_c < -pi {
            az += 2.0 * pi;
        }
        if tau < 0.0 && az > self.az_c + 0.5 {
            az -= 2.0 * pi;
        }
        if tau > 0.0 && az < self.az_c - 0.5 {
            az += 2.0 * pi;
        }
        let (ce, se) = (m::cos(el), m::sin(el));
        let (ca, sa) = (m::cos(az), m::sin(az));
        let e_az = Vec3::new(-self.side * sa, ca, 0.0);
        let e_el = Vec3::new(-self.side * se * ca, -se * sa, ce);
        let daz = da.dot(e_az) / ce.max(1e-6);
        let del = da.dot(e_el);
        (knob, v_knob, az, el, daz, del)
    }

    /// Evaluate the full unbraked 3D trajectory at `t_eff`:
    /// `(knob, v_knob, az_unwrapped, el, daz, del)`.
    fn eval_unbraked(&self, t_eff: f64) -> (Vec3, Vec3, f64, f64, f64, f64) {
        let tau = t_eff - self.t_c;
        if tau <= -self.t_swing {
            (self.knob_l, Vec3::ZERO, self.az_l, self.el_l, 0.0, 0.0)
        } else if tau <= self.t_ext_start {
            let (knob_p, vk_p, az_p, el_p, daz_p, del_p) = self.planar_at(tau);
            if tau < self.t_join_pre {
                let span = self.t_join_pre + self.t_swing;
                let u = (tau + self.t_swing) / span;
                let (w, dw_u) = early_decay(u);
                let dw = dw_u / span;
                let (s_el, ds_el_u) = smooth5(u);
                let w_el = 1.0 - s_el;
                let dw_el = -ds_el_u / span;

                // C² bell (value, slope and curvature are zero at both ends): the hands drop and
                // go round clear of the chest, where the planar circle would take them through
                // the rear armpit, and the bat lags behind them.
                let om = 1.0 - u;
                let slot = Vec3::new(SLOT_CLEARANCE_M * self.side, 0.0, -SLOT_DROP_M);
                let bell = SLOT_BELL_NORM * u * u * u * u * om * om * om;
                let dbell = SLOT_BELL_NORM * u * u * u * om * om * (4.0 - 7.0 * u) / span;
                let knob = knob_p * (1.0 - w) + self.knob_l * w + slot * bell;
                let v_knob = vk_p * (1.0 - w) + (self.knob_l - knob_p) * dw + slot * dbell;
                let az = (1.0 - w) * az_p + w * self.az_l - SLOT_LAG_RAD * bell;
                let daz = (1.0 - w) * daz_p + dw * (self.az_l - az_p) - SLOT_LAG_RAD * dbell;
                let el = (1.0 - w_el) * el_p + w_el * self.el_l + SLOT_STEEP_RAD * bell;
                let del =
                    (1.0 - w_el) * del_p + dw_el * (self.el_l - el_p) + SLOT_STEEP_RAD * dbell;
                (knob, v_knob, az, el, daz, del)
            } else {
                (knob_p, vk_p, az_p, el_p, daz_p, del_p)
            }
        } else if tau <= self.t_ext_mid {
            let dt1 = self.t_ext_mid - self.t_ext_start;
            let u = (tau - self.t_ext_start) / dt1;
            let (az, daz_u) = hermite3(u, self.az_e, self.daz_e * dt1, self.az_mid, self.daz_mid * dt1);
            let (el, del_u) = hermite3(u, self.el_e, self.del_e * dt1, self.el_mid, self.del_mid * dt1);
            let (knob, dk_u) = hermite3_vec(u, self.k_e, self.vk_e * dt1, self.k_mid, self.vk_mid * dt1);
            (knob, dk_u * (1.0 / dt1), az, el, daz_u / dt1, del_u / dt1)
        } else if tau <= self.follow_s {
            let dt2 = self.follow_s - self.t_ext_mid;
            let u = (tau - self.t_ext_mid) / dt2;
            let (az, daz_u) = hermite3(u, self.az_mid, self.daz_mid * dt2, self.az_f, 0.0);
            let (el, del_u) = hermite3(u, self.el_mid, self.del_mid * dt2, self.el_f, 0.0);
            let (knob, dk_u) = hermite3_vec(u, self.k_mid, self.vk_mid * dt2, self.knob_f, Vec3::ZERO);
            (knob, dk_u * (1.0 / dt2), az, el, daz_u / dt2, del_u / dt2)
        } else {
            (self.knob_f, Vec3::ZERO, self.az_f, self.el_f, 0.0, 0.0)
        }
    }

    /// Unwrapped forward horizontal azimuth at time `t` (braking included), rad.
    pub fn unwrapped_azim(&self, t: f64) -> f64 {
        let (t_eff, _) = self.brake_time(t);
        self.eval_unbraked(t_eff).2
    }

    /// Bat elevation above horizontal at time `t` (braking included), rad.
    pub fn elevation(&self, t: f64) -> f64 {
        let (t_eff, _) = self.brake_time(t);
        self.eval_unbraked(t_eff).3
    }

    /// The bat's in-plane rotation relative to contact (hitting-zone bump; braking included).
    pub fn angle(&self, t: f64) -> f64 {
        let (t_eff, _) = self.brake_time(t);
        self.bat.angle(t_eff - self.t_c)
    }

    /// Magnitude of the bat's 3D angular velocity at time `t`, rad/s (braking included).
    pub fn angular_speed(&self, t: f64) -> f64 {
        self.at(t).omega.norm()
    }

    /// Largest unwrapped forward azimuth the bat reaches (for check-swing judgment,
    /// rules-spec §4.5).
    pub fn max_angle(&self) -> f64 {
        match self.t_brake {
            Some(tb) => self.unwrapped_azim(tb + self.brake_s),
            None => self.az_f,
        }
    }

    /// Rules-spec §4.5: the bat's unwrapped horizontal azimuth at its maximum forward travel
    /// (`t_eff = tb + 0.5 * BRAKE_S`, evaluated via `unwrapped_azim(tb + BRAKE_S)`) has reached
    /// `check_swing_azim_rad` (default `0.0`, perpendicular to the pitcher–home line). A wrapped
    /// bat at launch (`az < −180°`) is never ruled a swing before it unwinds past the catcher.
    pub fn judged_swing(&self) -> bool {
        let Some(tb) = self.t_brake else { return true };
        self.unwrapped_azim(tb + self.brake_s) >= self.check_swing_azim_rad
    }

    /// Continuous `(knob, az_unwrapped, el)` at time `t` (braking included) for timeline handoff.
    pub fn state_at(&self, t: f64) -> (Vec3, f64, f64) {
        let (t_eff, _) = self.brake_time(t);
        let (knob, _, az, el, _, _) = self.eval_unbraked(t_eff);
        (knob, az, el)
    }

    /// Swing start: `t_c − t_swing` (the hands at 10% of their peak rate in the hitting-zone bump).
    pub fn t_start(&self) -> f64 {
        self.t_c + self.hands.at - START_WIDTHS * self.hands.width
    }

    /// End of the continuous follow-through trajectory (bat at rest at the batter's finish pose).
    pub fn t_end(&self) -> f64 {
        self.t_c + self.follow_s
    }

    /// Launch pose `(knob_l, az_l, el_l)` for continuous pre-swing load handoff in `timeline.rs`.
    pub fn launch_target(&self) -> (Vec3, f64, f64) {
        (self.knob_l, self.az_l, self.el_l)
    }

    /// Delay the whole swing, if need be, so it starts no earlier than `t` (agent-models §3.4).
    pub fn start_no_earlier_than(&mut self, t: f64) {
        let early = t - self.t_start();
        if early > 0.0 {
            self.t_c += early;
            while self.t_start() < t {
                self.t_c = self.t_c.next_up();
            }
        }
    }
}

impl BatPose for Swing {
    fn at(&self, t: f64) -> BatKinematics {
        let (t_eff, dt_eff) = self.brake_time(t);
        let (knob, v_knob_raw, az, el, daz_raw, del_raw) = self.eval_unbraked(t_eff);
        let v_knob = v_knob_raw * dt_eff;
        let (axis, omega) = spherical_axis_omega(az, el, daz_raw * dt_eff, del_raw * dt_eff, self.side);
        BatKinematics { knob, axis, v_cm: v_knob + omega.cross(axis * self.u_cm), omega }
    }
    fn nominal_contact(&self) -> f64 {
        self.t_c
    }
}

/// What the plan fixed besides the swing itself, so execution can rebuild the plane and
/// follow-through consistently.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SwingGeometry {
    pub aim: Vec3,
    pub tilt: f64,
    pub direction: f64,
    pub side: f64,
    pub center_x: f64,
    pub pivot_spot: Vec3,
    pub height: f64,
    pub rho_min: f64,
    pub rho_max: f64,
    pub rho_ref: f64,
    pub reach_gain: f64,
    pub u_ss: f64,
    pub bat_speed: f64,
    pub t_swing: f64,
    pub hand_rate_ratio: f64,
    pub lag_c: f64,
    pub stance: StanceStyle,
    pub launch_join_s: f64,
    pub follow_start_s: f64,
    pub follow_mid_s: f64,
    pub follow_mid_elev: f64,
    pub follow_mid_rate_frac: f64,
    pub launch_speed_budget: f64,
    pub check_swing_azim_rad: f64,
}

/// The intended swing (noise-free): what the batter plans for an aim point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IntendedSwing {
    pub swing: Swing,
    /// Planned attack angle, rad (plane-tilt noise is added to it).
    pub attack_angle: f64,
    pub geometry: SwingGeometry,
}

/// The contact pose (agent-models §3.6 steps 4–7).
fn contact_pose(g: &SwingGeometry, alpha: f64) -> (Vec3, Vec3, Vec3, f64, Vec3, f64) {
    let beta = guard_tilt(g.tilt, alpha);
    let z = Vec3::new(0.0, 0.0, 1.0);
    let h = Vec3::new(-g.side * m::sin(g.direction), m::cos(g.direction), 0.0);
    let v_hat = h * m::cos(alpha) + z * m::sin(alpha);
    let p = z.cross(h);
    let ck = -m::tan(alpha) / m::tan(beta);
    let sk = -g.side * m::sqrt((1.0 - ck * ck).max(0.0));
    let nu = z * m::cos(beta) + (h * ck + p * sk) * m::sin(beta);
    let n = nu * g.side;
    let axis = v_hat.cross(n).normalized();
    let hand = axis.rotate(n, -g.lag_c);
    let x_c = g.side * g.center_x;
    let rho_aim = (g.aim.x - x_c - g.u_ss * axis.x) / hand.x;
    let rho_raw = rho_aim - (1.0 - g.reach_gain) * (rho_aim - g.rho_ref);
    let rho = rho_raw.clamp(g.rho_min, g.rho_max);
    let c = g.aim - hand * rho - axis * g.u_ss;
    let c = c + axis * ((x_c - c.x) / axis.x);
    let unit_v = n.cross(hand) * (rho * g.hand_rate_ratio) + n.cross(axis) * g.u_ss;
    let k = g.bat_speed / unit_v.norm();
    (n, axis, hand, rho, c, k)
}

#[allow(clippy::too_many_arguments)]
fn build(
    g: &SwingGeometry,
    alpha: f64,
    hands: (f64, f64),
    bat: (f64, f64),
    t_c: f64,
    u_cm: f64,
    effort_scale: f64,
    shift: Vec3,
) -> Swing {
    let (n, axis_c, hand_c, rho, pivot0, k0) = contact_pose(g, alpha);
    let k = k0 * effort_scale;
    let pivot = pivot0 + shift;
    let (az_c, _) = axis_to_az_el(axis_c, g.side);
    let s = g.t_swing / T_SWING_REF;
    let t_join_pre = g.launch_join_s * s;
    let t_ext_start = g.follow_start_s * s;
    let follow_s = g.stance.follow_s.max(t_ext_start + 0.12);
    let t_ext_mid = g.follow_mid_s.clamp(t_ext_start + 0.04, follow_s - 0.06);

    let mut sw = Swing {
        pivot,
        n,
        axis_c,
        hand_c,
        rho,
        hands: Bump::through(k * g.hand_rate_ratio, hands.0, hands.1),
        bat: Bump::through(k, bat.0, bat.1),
        t_c,
        u_cm,
        t_brake: None,
        brake_s: BRAKE_S,
        side: g.side,
        t_swing: g.t_swing,
        follow_s,
        t_join_pre,
        t_ext_start,
        t_ext_mid,
        az_c,
        knob_l: Vec3::ZERO,
        az_l: g.stance.launch_azim,
        el_l: g.stance.launch_elev,
        k_e: Vec3::ZERO,
        vk_e: Vec3::ZERO,
        az_e: 0.0,
        el_e: 0.0,
        daz_e: 0.0,
        del_e: 0.0,
        k_mid: Vec3::ZERO,
        vk_mid: Vec3::ZERO,
        az_mid: 0.0,
        el_mid: g.follow_mid_elev,
        daz_mid: 0.0,
        del_mid: 0.0,
        knob_f: Vec3::ZERO,
        az_f: g.stance.finish_azim,
        el_f: g.stance.finish_elev,
        check_swing_azim_rad: g.check_swing_azim_rad,
    };

    // D23 launch speed budget (review P2-1): scale the launch offset `(d_az, d_el, d_knob)`
    // uniformly when its peak blend contribution would exceed `launch_speed_budget * eff_speed`,
    // so slow batters, quick-hands swings, and deep-wrap/upright stances never surge mid-swing.
    let (k_p0, _, az_p0, el_p0, _, _) = sw.planar_at(-g.t_swing);
    let k_l_raw = Vec3::new(
        g.pivot_spot.x + g.side * g.stance.launch_knob_x,
        g.pivot_spot.y + g.stance.launch_knob_y,
        g.stance.launch_knob_z_frac * g.height,
    ) + shift;
    let d_az = g.stance.launch_azim - az_p0;
    let d_el = g.stance.launch_elev - el_p0;
    let d_k = k_l_raw - k_p0;
    let t_blend = (g.t_swing + t_join_pre).max(0.02);
    let v_az = (16.0 / 9.0) * d_az.abs() * g.u_ss / t_blend;
    let v_el = 1.875 * d_el.abs() * g.u_ss / t_blend;
    let v_k = (16.0 / 9.0) * d_k.norm() / t_blend;
    let v_launch = m::hypot(v_az + v_k, v_el);
    let eff_speed = g.bat_speed * effort_scale;
    let launch_scale = ((g.launch_speed_budget * eff_speed) / v_launch.max(1e-6)).min(1.0);
    sw.az_l = az_p0 + d_az * launch_scale;
    sw.el_l = el_p0 + d_el * launch_scale;
    sw.knob_l = k_p0 + d_k * launch_scale;
    sw.knob_f = Vec3::new(
        g.pivot_spot.x + g.side * g.stance.finish_knob_x,
        g.pivot_spot.y + g.stance.finish_knob_y,
        g.stance.finish_knob_z_frac * g.height,
    ) + shift;

    // Precompute C¹ follow-through splice at t_ext_start and mid-extension knot at t_ext_mid.
    let (k_e, vk_e, az_e, el_e, daz_e, del_e) = sw.planar_at(t_ext_start);
    sw.k_e = k_e;
    sw.vk_e = vk_e;
    sw.az_e = az_e;
    sw.el_e = el_e;
    sw.daz_e = daz_e;
    sw.del_e = del_e;

    // Monotone-Hermite cap on the second follow-through segment (review P3-4): prevents fast
    // batters with a compact finish from overshooting `az_f` and swinging back.
    let dt2 = (follow_s - t_ext_mid).max(0.01);
    sw.az_mid = (az_e + 95.0 * DEG)
        .max((sw.az_f - 40.0 * DEG).min(185.0 * DEG))
        .min(sw.az_f - 0.15);
    sw.daz_mid = (g.follow_mid_rate_frac * daz_e)
        .min(2.8 * (sw.az_f - sw.az_mid).max(0.0) / dt2);
    sw.del_mid = 0.0;
    // Keep post-contact extension hands on a tight rotational arc back over the lead shoulder
    // by +125 ms (matching MLB high-extension video) rather than slingshotting past the front foot.
    sw.k_mid = Vec3::new(
        EXT_WAYPOINT_K_E_X * k_e.x + EXT_WAYPOINT_FINISH_X * sw.knob_f.x,
        sw.knob_f.y,
        EXT_WAYPOINT_K_E_Z * k_e.z + EXT_WAYPOINT_FINISH_Z * sw.knob_f.z + EXT_WAYPOINT_LIFT_M,
    );
    sw.vk_mid = (sw.knob_f - k_e) * (EXT_WAYPOINT_SPEED_FRAC / (follow_s - t_ext_start));
    sw
}

fn reference_rho(b: &BatterAttrs, tpl: &SwingTemplate, u_ss: f64, y: f64) -> f64 {
    let z = (tpl.zone_bottom_frac + 0.5 * (tpl.zone_top_frac - tpl.zone_bottom_frac)) * b.height;
    let aim = Vec3::new(0.0, y, z);
    let side = SwingTemplate::side(b.bats);
    let g = SwingGeometry {
        aim,
        tilt: tpl.tilt_at(b, aim),
        direction: tpl.direction_at(b, aim),
        side,
        center_x: tpl.center_x,
        pivot_spot: Vec3::new(side * tpl.pivot_x, tpl.pivot_y, 0.0),
        height: b.height,
        rho_min: f64::NEG_INFINITY,
        rho_max: f64::INFINITY,
        rho_ref: 0.0,
        reach_gain: 1.0,
        u_ss,
        bat_speed: b.bat_speed,
        t_swing: b.t_swing,
        hand_rate_ratio: tpl.hand_rate_ratio,
        lag_c: tpl.lag_c,
        stance: b.stance,
        launch_join_s: tpl.launch_join_s,
        follow_start_s: tpl.follow_start_s,
        follow_mid_s: tpl.follow_mid_s,
        follow_mid_elev: tpl.follow_mid_elev,
        follow_mid_rate_frac: tpl.follow_mid_rate_frac,
        launch_speed_budget: tpl.launch_speed_budget,
        check_swing_azim_rad: tpl.check_swing_azim_rad,
    };
    contact_pose(&g, tpl.attack_angle_at(b, aim)).3
}

/// Plan a swing whose sweet spot passes through `aim` at time `t_aim`, with the given attack
/// angle (agent-models §3.6).
#[allow(clippy::too_many_arguments)]
pub fn plan_swing(
    b: &BatterAttrs,
    tpl: &SwingTemplate,
    profile: &BatProfile,
    mp: &MassProps,
    ss_from_tip: f64,
    aim: Vec3,
    t_aim: f64,
    attack_angle: f64,
) -> IntendedSwing {
    let side = SwingTemplate::side(b.bats);
    let u_ss = profile.length() - ss_from_tip;
    let rho_ref = if tpl.reach_gain == 1.0 { 0.0 } else { reference_rho(b, tpl, u_ss, aim.y) };
    let geometry = SwingGeometry {
        aim,
        tilt: tpl.tilt_at(b, aim),
        direction: tpl.direction_at(b, aim),
        side,
        center_x: tpl.center_x,
        pivot_spot: Vec3::new(side * tpl.pivot_x, tpl.pivot_y, 0.0),
        height: b.height,
        rho_min: tpl.rho_min_frac * b.height,
        rho_max: tpl.rho_max_frac * b.height,
        rho_ref,
        reach_gain: tpl.reach_gain,
        u_ss,
        bat_speed: b.bat_speed,
        t_swing: b.t_swing,
        hand_rate_ratio: tpl.hand_rate_ratio,
        lag_c: tpl.lag_c,
        stance: b.stance,
        launch_join_s: tpl.launch_join_s,
        follow_start_s: tpl.follow_start_s,
        follow_mid_s: tpl.follow_mid_s,
        follow_mid_elev: tpl.follow_mid_elev,
        follow_mid_rate_frac: tpl.follow_mid_rate_frac,
        launch_speed_budget: tpl.launch_speed_budget,
        check_swing_azim_rad: tpl.check_swing_azim_rad,
    };
    let s = b.t_swing / T_SWING_REF;
    let w_h = tpl.hand_width * s;
    let hands = (w_h, START_WIDTHS * w_h - b.t_swing);
    let bat = (tpl.bat_width * s, tpl.bat_peak * s);
    let swing = build(&geometry, attack_angle, hands, bat, t_aim, mp.u_cm, 1.0, Vec3::ZERO);
    IntendedSwing { swing, attack_angle, geometry }
}

/// Apply a placement deviation (used by `motor::execute_swing`, and by the cage lab).
pub fn apply_placement(i: &IntendedSwing, p: &Placement) -> Swing {
    let base = i.swing;
    let alpha = i.attack_angle + p.plane_tilt;
    let effort_scale = 1.0 + p.effort;
    let (axis_for_reach, _) = if p.plane_tilt != 0.0 {
        let (_, ax, _, _, _, _) = contact_pose(&i.geometry, alpha);
        (ax, ())
    } else {
        (base.axis_c, ())
    };
    let shift = Vec3::new(0.0, 0.0, p.v_offset) + axis_for_reach * p.reach;
    let mut r = build(
        &i.geometry,
        alpha,
        (base.hands.width, base.hands.at),
        (base.bat.width, base.bat.at),
        base.t_c + p.t_shift,
        base.u_cm,
        effort_scale,
        shift,
    );
    r.t_brake = base.t_brake;
    r.brake_s = base.brake_s;
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    use bb_math::{Purpose, RngKey};

    fn setup() -> (BatterAttrs, SwingTemplate, BatProfile, MassProps) {
        let prof = BatProfile::default_34in();
        let mp = prof.mass_props();
        (BatterAttrs::average_rhb(), SwingTemplate::default(), prof, mp)
    }
    fn plan(b: &BatterAttrs, tpl: &SwingTemplate, prof: &BatProfile, mp: &MassProps, aim: Vec3, t: f64) -> IntendedSwing {
        plan_swing(b, tpl, prof, mp, 0.15, aim, t, tpl.attack_angle_at(b, aim))
    }
    fn ss_vel(s: &Swing, prof: &BatProfile, mp: &MassProps, t: f64) -> (Vec3, Vec3) {
        let k = s.at(t);
        let p = k.point(prof.length() - 0.15);
        (p, k.point_velocity(p, mp.u_cm))
    }
    fn ad(v: Vec3) -> f64 {
        m::atan2(-v.x, v.y)
    }

    #[test]
    fn sweet_spot_meets_every_aim_at_bat_speed() {
        let (b, tpl, prof, mp) = setup();
        let tpl = SwingTemplate { reach_gain: 1.0, ..tpl };
        let h = |z: f64| (z - 0.27 * 1.85) / (0.265 * 1.85);
        for (x, z) in [(-0.22, 0.75), (0.0, 0.75), (0.22, 0.75), (0.0, 0.55), (0.0, 0.95)] {
            let aim = Vec3::new(x, tpl.contact_y(&b, x), z);
            let i = plan(&b, &tpl, &prof, &mp, aim, 0.42);
            let (p, v) = ss_vel(&i.swing, &prof, &mp, 0.42);
            assert!((p - aim).norm() < 1e-9, "aim {aim:?}: sweet spot at {p:?}");
            assert!((v.norm() - 32.0).abs() < 1e-9, "aim {aim:?}: speed {}", v.norm());
            let x_in = -x;
            let alpha = (8.0 - 8.7 * (h(z) - 0.5)) * DEG;
            let beta = (32.0 - 9.9 * (h(z) - 0.5) + 11.0 * x_in) * DEG;
            let psi = 16.6 * x_in * DEG;
            assert!((m::atan2(v.z, m::hypot(v.x, v.y)) - alpha).abs() < 1e-9);
            assert!((ad(v) - psi).abs() < 1e-9);
            assert!((m::acos(i.swing.n.z) - beta).abs() < 1e-9, "tilt");
            assert!(i.swing.axis_c.dot(v).abs() < 1e-9 && i.swing.axis_c.x > 0.5);
            let vba = -m::asin(m::sqrt(m::sin(beta).powi(2) - m::sin(alpha).powi(2)));
            assert!((m::asin(i.swing.axis_c.z) - vba).abs() < 1e-9);
            assert!((tpl.bat_angle(&b, aim) - vba).abs() < 1e-12);
            assert!((i.swing.pivot.x - tpl.center_x).abs() < 1e-12);
        }
        let mid = Vec3::new(0.0, tpl.contact_y0, 0.27 * 1.85 + 0.5 * 0.265 * 1.85);
        assert!((tpl.bat_angle(&b, mid) / DEG + 30.75).abs() < 0.02);
    }

    #[test]
    fn swing_starts_t_swing_before_contact() {
        let (b, tpl, prof, mp) = setup();
        for t_sw in [0.150, 0.130, 0.174] {
            let b = BatterAttrs { t_swing: t_sw, ..b.clone() };
            let s = plan(&b, &tpl, &prof, &mp, Vec3::new(0.0, tpl.contact_y0, 0.75), 0.4).swing;
            assert!((s.t_start() - (0.4 - t_sw)).abs() < 1e-12);
            assert!(s.hands.at < 0.0 && s.bat.at > 0.0);
            // Starts elevated and wrapped (Fortenbaugh launch, not flat behind catcher).
            assert!(s.elevation(s.t_start()) > 30.0 * DEG, "launch elev {}", s.elevation(s.t_start()) / DEG);
            assert!(s.unwrapped_azim(s.t_start()) < -180.0 * DEG, "launch az {}", s.unwrapped_azim(s.t_start()) / DEG);
        }
    }

    /// Velocity reported by `BatPose::at` must match central finite differences across the
    /// entire 3D stance/launch -> slot -> contact -> extension -> finish timeline, and during braking.
    #[test]
    fn analytical_velocity_matches_finite_differences_everywhere() {
        let (b, tpl, prof, mp) = setup();
        let s = plan(&b, &tpl, &prof, &mp, Vec3::new(0.1, tpl.contact_y(&b, 0.1), 0.8), 0.4).swing;
        let uss = prof.length() - 0.15;
        let dt = 1e-6;
        for ms in [-140, -110, -80, -50, -30, -10, 0, 15, 50, 110, 200, 300] {
            let t = 0.4 + ms as f64 * 0.001;
            let k = s.at(t);
            let fd = (s.at(t + dt).point(uss) - s.at(t - dt).point(uss)) * (0.5 / dt);
            let v = k.point_velocity(k.point(uss), mp.u_cm);
            assert!((fd - v).norm() < 1e-4, "ms {ms}: {fd:?} vs {v:?}");
        }
        // During check-swing braking as well:
        let mut braked = s;
        braked.t_brake = Some(0.32);
        for ms in [5, 15, 30, 50] {
            let t = 0.32 + ms as f64 * 0.001;
            let k = braked.at(t);
            let fd = (braked.at(t + dt).point(uss) - braked.at(t - dt).point(uss)) * (0.5 / dt);
            let v = k.point_velocity(k.point(uss), mp.u_cm);
            assert!((fd - v).norm() < 1e-4, "braked +{ms}ms: {fd:?} vs {v:?}");
        }
    }

    /// PLAN D23 & review P2-1: different batters' stances start with genuinely different barrel
    /// locations and sweep distinct 3D early paths, while sweeping ALL extreme stance corners,
    /// aims (inside/outside × low/middle/high), bat speeds down to 26 m/s (below the -3σ floor
    /// of 28.2 m/s), and QuickHands durations (0.130..0.174 s) never surges mid-swing.
    #[test]
    fn per_batter_stances_vary_and_never_surge_mid_swing() {
        let (base, tpl, prof, mp) = setup();
        let mut rng = KeyedRng::new(RngKey { game_seed: 7, play_index: 0, agent_id: 1, purpose: Purpose::RosterStance, sub_index: 0 });
        let mut start_tips = Vec::new();
        for _ in 0..4 {
            let stance = StanceStyle::sample(&mut rng);
            let b = BatterAttrs { stance, ..base.clone() };
            let s = plan(&b, &tpl, &prof, &mp, Vec3::new(0.0, tpl.contact_y0, 0.75), 0.40).swing;
            start_tips.push(s.at(s.t_start()).point(prof.length()));
        }
        let spread = (start_tips[0] - start_tips[1]).norm().max((start_tips[1] - start_tips[2]).norm());
        assert!(spread > 0.10, "expected distinct per-batter launch barrel positions, got spread {spread:.3} m");

        // Exhaustive corner sweep (review P2-1).
        let aims = [
            Vec3::new(-0.22, tpl.contact_y0, 0.50),
            Vec3::new(0.22, tpl.contact_y0, 0.50),
            Vec3::new(0.0, tpl.contact_y0, 0.75),
            Vec3::new(0.22, tpl.contact_y0, 0.75),
            Vec3::new(-0.22, tpl.contact_y0, 1.05),
            Vec3::new(0.22, tpl.contact_y0, 1.05),
        ];
        for daz in [-1.0, 0.0, 1.0] {
            for delv in [-1.0, 0.0, 1.0] {
                let mut st = StanceStyle::default();
                st.launch_azim = (-212.0 * DEG + daz * 24.0 * DEG).clamp(-236.0 * DEG, -170.0 * DEG);
                st.launch_elev = (50.0 * DEG + delv * 20.0 * DEG).clamp(24.0 * DEG, 68.0 * DEG);
                st.launch_knob_x = 0.18 + daz * 0.05;
                st.launch_knob_y = -0.26 + delv * 0.06;
                st.launch_knob_z_frac = 0.67 + delv * 0.06;
                for speed in [26.0, 28.2, 32.0, 38.0] {
                    for t_swing in [0.130, 0.150, 0.174] {
                        let b = BatterAttrs { bat_speed: speed, t_swing, stance: st, ..base.clone() };
                        for &aim in &aims {
                            let s = plan(&b, &tpl, &prof, &mp, aim, 0.40).swing;
                            let t0 = s.t_start();
                            let vc = ss_vel(&s, &prof, &mp, 0.40).1.norm();
                            for step in 0..=30 {
                                let t = t0 + (0.40 - t0) * step as f64 / 30.0;
                                let v = ss_vel(&s, &prof, &mp, t).1.norm();
                                assert!(
                                    v <= vc * 1.01,
                                    "surge at speed={speed} t_sw={t_swing} daz={daz} delv={delv} aim={aim:?}: {v:.3} > {vc:.3} ({:.3}x)",
                                    v / vc
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    /// Review P3-4: fast batters with a compact follow-through finish never overshoot `finish_azim`
    /// and swing backward.
    #[test]
    fn follow_through_never_overshoots_compact_finish() {
        let (base, tpl, prof, mp) = setup();
        let st = StanceStyle { finish_azim: 205.0 * DEG, ..StanceStyle::default() };
        let b = BatterAttrs { bat_speed: 38.0, t_swing: 0.174, stance: st, ..base };
        for aim in [Vec3::new(-0.20, tpl.contact_y0, 0.55), Vec3::new(0.0, tpl.contact_y0, 0.75), Vec3::new(0.22, tpl.contact_y0, 0.95)] {
            let s = plan(&b, &tpl, &prof, &mp, aim, 0.40).swing;
            for i in 0..=60 {
                let t = 0.40 + s.follow_s * i as f64 / 60.0;
                let az = s.unwrapped_azim(t);
                assert!(az <= s.az_f + 1e-6, "overshoot at t={t:.3}: {:.2}° > {:.2}°", az / DEG, s.az_f / DEG);
            }
            let kf = s.at(s.t_end() + 0.01);
            assert!(kf.v_cm.norm() < 1e-12 && kf.omega.norm() < 1e-12);
        }
    }

    /// Review P3-2: pre-swing load and take-return bat rotation stay well below the client's
    /// 5.0 rad/s swing-start classifier across extreme stance corners.
    #[test]
    fn pre_swing_load_and_return_stay_below_swing_threshold() {
        let (base, tpl, _, _) = setup();
        let spot = Vec3::new(tpl.pivot_x, tpl.pivot_y, 0.0);
        let mut max_rate = 0.0f64;
        for i in 0..64 {
            let mut rng = KeyedRng::new(RngKey { game_seed: 100 + i, play_index: 0, agent_id: i as u16, purpose: Purpose::RosterStance, sub_index: 0 });
            let b = BatterAttrs { stance: StanceStyle::sample(&mut rng), ..base.clone() };
            let def = default_launch_target(&b, spot);
            let dt = 0.002;
            let mut prev = load_bat_pose(&b, spot, def, 0.0, PRE_SWING_LOAD_S, Some((TAKE_HOLD_END_S, TAKE_RETURN_S))).1;
            let n = ((TAKE_HOLD_END_S + TAKE_RETURN_S) / dt) as usize;
            for k in 1..=n {
                let t = k as f64 * dt;
                let cur = load_bat_pose(&b, spot, def, t, PRE_SWING_LOAD_S, Some((TAKE_HOLD_END_S, TAKE_RETURN_S))).1;
                let ang = m::acos(prev.dot(cur).clamp(-1.0, 1.0));
                max_rate = max_rate.max(ang / dt);
                prev = cur;
            }
        }
        assert!(max_rate < 4.5, "load/return angular speed {max_rate:.2} rad/s too close to 5.0 rad/s client threshold");
    }

    /// Owner review (2026-11-30, Konnor Griffin comparison): throughout static stance and the
    /// pre-swing load (0..PRE_SWING_LOAD_S), the hands stay back behind the rear shoulder and
    /// the entire bat shaft clears the batter's neck and head across all sampled stances.
    #[test]
    fn stance_and_load_bat_clears_neck_and_head() {
        let (base, tpl, prof, _) = setup();
        let spot = Vec3::new(tpl.pivot_x, tpl.pivot_y, 0.0);
        let bat_len = prof.length();
        let seg_dist = |pt: Vec3, k: Vec3, ax: Vec3| {
            let s = (pt - k).dot(ax).clamp(0.0, bat_len);
            (pt - (k + ax * s)).norm()
        };
        // Approximate neck & head centers in sim frame for an RHB leaning ~20-23 deg over the plate
        // at stance (u=0) through foot-plant load (u=1, pelvis +8 cm forward).
        let neck_at = |u: f64| Vec3::new(spot.x + 0.13 + 0.01 * u, spot.y - 0.02 + 0.08 * u, 1.34);
        let head_at = |u: f64| Vec3::new(spot.x + 0.17 + 0.01 * u, spot.y - 0.02 + 0.08 * u, 1.46);
        let mut min_neck = f64::INFINITY;
        let mut min_head = f64::INFINITY;
        for i in 0..64 {
            let mut rng = KeyedRng::new(RngKey { game_seed: 200 + i, play_index: 0, agent_id: i as u16, purpose: Purpose::RosterStance, sub_index: 0 });
            let st = if i == 0 { StanceStyle::default() } else { StanceStyle::sample(&mut rng) };
            let b = BatterAttrs { stance: st, ..base.clone() };
            let def = default_launch_target(&b, spot);
            for step in 0..=10 {
                let u = step as f64 / 10.0;
                let (k, ax) = load_bat_pose(&b, spot, def, u * PRE_SWING_LOAD_S, PRE_SWING_LOAD_S, None);
                min_neck = min_neck.min(seg_dist(neck_at(u), k, ax));
                min_head = min_head.min(seg_dist(head_at(u), k, ax));
            }
        }
        assert!(min_neck >= 0.13, "bat clipped neck during stance/load: min clearance {:.1} cm", min_neck * 100.0);
        assert!(min_head >= 0.15, "bat clipped head during stance/load: min clearance {:.1} cm", min_head * 100.0);
    }

    /// Universal swing review (2026-11-30): after contact the hands follow a tight rotational
    /// arc back over the lead shoulder instead of slingshotting out past the front foot (which
    /// forced the figure's forward IK lunge and front-knee collapse), and the barrel climbs
    /// higher. Old-versus-new: the same swing with the earlier mid-extension waypoint and knot
    /// elevation (before 2026-11-30) is the comparison, so the test does not depend on a cap
    /// fitted to today's output.
    ///
    /// Margins: the new waypoint must keep the hands at least 3 cm less far forward than the old
    /// one at every aim (measured 4.4 / 5.7 / 6.9 cm for the low-in, middle and high-out aims on
    /// 2026-11-30; 3 cm is 2/3 of the smallest gap, so a harmless retune passes and a return to
    /// the old waypoint fails), and the barrel must climb at least 3° higher than the old 28° knot
    /// (the change made was +5°).
    #[test]
    fn post_contact_extension_stays_on_rotational_arc_and_climbs() {
        const FORWARD_MARGIN_M: f64 = 0.03;
        const CLIMB_MARGIN_RAD: f64 = 3.0 * DEG;
        let (base, tpl, prof, mp) = setup();
        let spot_y = tpl.pivot_y;
        let cases = [
            Vec3::new(-0.20, tpl.contact_y(&base, -0.20), 0.55),
            Vec3::new(0.0, tpl.contact_y(&base, 0.0), 0.78),
            Vec3::new(0.20, tpl.contact_y(&base, 0.20), 0.98),
        ];
        // (furthest the hands go toward the pitcher past the box origin, highest barrel elevation)
        let reach_and_climb = |s: &Swing| {
            let mut max_hands_y = f64::NEG_INFINITY;
            let mut max_el = f64::NEG_INFINITY;
            for i in 0..=40 {
                let t = 0.42 + s.follow_s * (i as f64 / 40.0);
                let k = s.at(t);
                let hands = k.knob + k.axis * 0.105;
                max_hands_y = max_hands_y.max(hands.y - spot_y);
                max_el = max_el.max(s.elevation(t));
            }
            (max_hands_y, max_el)
        };
        for aim in cases {
            let new = plan(&base, &tpl, &prof, &mp, aim, 0.42).swing;
            // The earlier waypoint and knot (commit before 821e293).
            let mut old = new;
            old.k_mid = Vec3::new(
                0.35 * new.k_e.x + 0.65 * new.knob_f.x + new.side * 0.08,
                0.40 * new.k_e.y + 0.60 * new.knob_f.y + 0.18,
                0.35 * new.k_e.z + 0.65 * new.knob_f.z - 0.04,
            );
            old.vk_mid = (new.knob_f - new.k_e) * (0.7 / (new.follow_s - new.t_ext_start));
            old.el_mid = 28.0 * DEG;
            let (new_y, new_el) = reach_and_climb(&new);
            let (old_y, old_el) = reach_and_climb(&old);
            assert!(
                new_y + FORWARD_MARGIN_M <= old_y,
                "aim={aim:?}: post-contact hands reach {:.1} cm past box origin, the old waypoint {:.1} cm (need {:.0} cm less)",
                new_y * 100.0,
                old_y * 100.0,
                FORWARD_MARGIN_M * 100.0
            );
            assert!(
                new_el >= old_el + CLIMB_MARGIN_RAD,
                "aim={aim:?}: extension barrel peaks at {:.1}°, the old knot's {:.1}° (need {:.0}° more)",
                new_el / DEG,
                old_el / DEG,
                CLIMB_MARGIN_RAD / DEG
            );
        }
    }

    #[test]
    fn early_contact_hooks_and_late_contact_slices() {
        let (b, tpl, prof, mp) = setup();
        let s = plan(&b, &tpl, &prof, &mp, Vec3::new(0.0, tpl.contact_y0, 0.75), 0.4).swing;
        for (dt, sign) in [(0.012, 1.0), (-0.012, -1.0)] {
            let (_, v) = ss_vel(&s, &prof, &mp, 0.4 + dt);
            let face = s.n.cross(s.at(0.4 + dt).axis);
            let turn = v.normalized().cross(face).dot(s.n);
            assert!(turn * sign > 0.01, "dt {dt}: {turn}");
        }
        let sp = |t: f64| ss_vel(&s, &prof, &mp, t).1.norm();
        assert!(sp(0.37) < sp(0.4) && sp(0.43) < sp(0.4));
    }

    #[test]
    fn partial_reach_jams_inside_and_reaches_outside() {
        let (b, tpl, prof, mp) = setup();
        assert!(tpl.reach_gain < 1.0);
        let full = SwingTemplate { reach_gain: 1.0, ..tpl };
        let mid_z = (0.27 + 0.5 * 0.265) * 1.85;
        let at = |x: f64| Vec3::new(x, tpl.contact_y(&b, x), mid_z);
        let rho_ref = plan(&b, &full, &prof, &mp, at(0.0), 0.4).swing.rho;
        let mut last = f64::NEG_INFINITY;
        for x in [-0.20, -0.10, 0.0, 0.10, 0.20] {
            let aim = at(x);
            let need = plan(&b, &full, &prof, &mp, aim, 0.4).swing.rho;
            let s = plan(&b, &tpl, &prof, &mp, aim, 0.4).swing;
            let (p, v) = ss_vel(&s, &prof, &mp, 0.4);
            let d = aim - p;
            let station = d.dot(s.axis_c);
            assert!((d - s.axis_c * station).norm() < 1e-9);
            assert!((station - (1.0 - tpl.reach_gain) * (need - rho_ref)).abs() < 1e-9);
            assert!((v.norm() - 32.0).abs() < 1e-9 && (s.pivot.x - tpl.center_x).abs() < 1e-12);
            assert!(station > last);
            last = station;
        }
    }

    #[test]
    fn out_of_reach_comes_up_short() {
        let (b, tpl, prof, mp) = setup();
        let tpl = SwingTemplate { reach_gain: 1.0, ..tpl };
        let aim = Vec3::new(0.55, tpl.contact_y(&b, 0.55), 0.75);
        let s = plan(&b, &tpl, &prof, &mp, aim, 0.4).swing;
        assert!((s.rho - 0.46 * 1.85).abs() < 1e-12);
        let (p, v) = ss_vel(&s, &prof, &mp, 0.4);
        let d = aim - p;
        assert!(d.dot(s.axis_c) > 0.05 && (d - s.axis_c * d.dot(s.axis_c)).norm() < 1e-9);
        assert!((v.norm() - 32.0).abs() < 1e-9);
    }

    #[test]
    fn plane_tilt_changes_attack_angle_with_sign() {
        let (b, tpl, prof, mp) = setup();
        let tpl = SwingTemplate { reach_gain: 1.0, ..tpl };
        let aim = Vec3::new(0.0, tpl.contact_y0, 0.8);
        let i = plan(&b, &tpl, &prof, &mp, aim, 0.4);
        let aa = |tilt: f64| {
            let s = apply_placement(&i, &Placement { plane_tilt: tilt, ..Default::default() });
            let (p, v) = ss_vel(&s, &prof, &mp, 0.4);
            assert!((p - aim).norm() < 1e-9);
            m::atan2(v.z, m::hypot(v.x, v.y))
        };
        let (lo, mid, hi) = (aa(-0.05), aa(0.0), aa(0.05));
        assert!(((hi - mid) - 0.05).abs() < 1e-9 && ((mid - lo) - 0.05).abs() < 1e-9);
        let s = apply_placement(&i, &Placement { reach: 0.03, v_offset: -0.01, ..Default::default() });
        let (p, _) = ss_vel(&s, &prof, &mp, 0.4);
        assert!((p - (aim + i.swing.axis_c * 0.03 + Vec3::new(0.0, 0.0, -0.01))).norm() < 1e-12);
    }

    /// Rules-spec §4.5: a wrapped bat (axis.y > 0 at launch!) braked early is NOT a swing;
    /// a bat braked after sweeping past perpendicular IS a swing.
    #[test]
    fn braking_stops_the_bat_and_wrapped_bat_is_not_a_swing() {
        let (b, tpl, prof, mp) = setup();
        let i = plan(&b, &tpl, &prof, &mp, Vec3::new(0.0, tpl.contact_y0, 0.8), 0.4);
        // Verify wrapped launch indeed has axis.y > 0 (the old a.y >= 0 test would fail this!).
        assert!(i.swing.at(i.swing.t_start()).axis.y > 0.2);
        let mut immediate = i.swing;
        immediate.t_brake = Some(immediate.t_start());
        assert!(!immediate.judged_swing(), "wrapped bat braked at start must not be judged a swing");
        let mut early = i.swing;
        early.t_brake = Some(early.t_start() + 0.03);
        assert!(!early.judged_swing());
        let k = early.at(early.t_brake.unwrap() + BRAKE_S + 0.01);
        assert!(early.angular_speed(early.t_brake.unwrap() + BRAKE_S + 0.01) == 0.0 && k.omega.norm() == 0.0 && k.v_cm.norm() == 0.0);
        let mut late = i.swing;
        late.t_brake = Some(0.39);
        assert!(late.judged_swing());
    }

    /// Petrich & Clark 2018 (agent-models §3.6): a hitter who sees the stop light with 380 ms
    /// left always holds his swing, and about half of the stops work near 280 ms. (Theirs never
    /// worked under 240 ms; they do not say how far the bat could go and still count as held.)
    #[test]
    fn a_late_stop_light_comes_too_late() {
        let (b, tpl, prof, mp) = setup();
        let s = plan(
            &b,
            &tpl,
            &prof,
            &mp,
            Vec3::new(0.0, tpl.contact_y0, 0.8),
            0.4,
        )
        .swing;
        let held = |left: f64| {
            let n = 400;
            let one = |i: u32| {
                let key = RngKey {
                    game_seed: 9,
                    play_index: i,
                    agent_id: 1,
                    purpose: Purpose::SwingStop,
                    sub_index: 0,
                };
                let mut s = s;
                s.brake(s.t_c - left + stop_reaction(&mut KeyedRng::new(key)));
                !s.judged_swing()
            };
            (0..n).filter(|&i| one(i)).count() as f64 / n as f64
        };
        for ms in (180..=400).step_by(20) {
            println!("{ms} ms left: held {:.2}", held(ms as f64 * 0.001));
        }
        assert!(
            held(0.38) == 1.0 && held(0.18) < 0.05,
            "{} {}",
            held(0.38),
            held(0.18)
        );
        let half = (200..380)
            .find(|&ms| held(ms as f64 * 0.001) >= 0.5)
            .unwrap();
        assert!(
            (230..=300).contains(&half),
            "half of the stops work with {half} ms left"
        );
        let dt = 1e-3;
        let up = (0..150)
            .map(|i| s.t_c - 0.15 + i as f64 * dt)
            .map(|t| (s.angular_speed(t + dt) - s.angular_speed(t)) / dt);
        println!("fastest speed-up {:.0} rad/s2", up.fold(0.0, f64::max));
    }

    /// A bat that already turns quickly takes longer to stop.
    #[test]
    fn a_faster_bat_takes_longer_to_stop() {
        let (b, tpl, prof, mp) = setup();
        let mut early = plan(
            &b,
            &tpl,
            &prof,
            &mp,
            Vec3::new(0.0, tpl.contact_y0, 0.8),
            0.4,
        )
        .swing;
        let mut late = early;
        early.brake(early.t_start() + 0.02);
        late.brake(late.t_c - 0.02);
        assert!(
            early.brake_s == BRAKE_S && late.brake_s > early.brake_s + 0.005,
            "{} {}",
            early.brake_s,
            late.brake_s
        );
        assert!(late.angular_speed(late.t_brake.unwrap() + late.brake_s + 1e-6) == 0.0);
    }

    #[test]
    fn bat_angle_counterfactual_sets_the_angle() {
        let (b, tpl, prof, mp) = setup();
        for (deg, bats) in [(-35.0, Hand::Right), (-25.0, Hand::Left), (-30.0, Hand::Right)] {
            let b = BatterAttrs { bats, ..b.clone() };
            let aim = Vec3::new(if bats == Hand::Left { 0.03 } else { -0.03 }, tpl.contact_y0, 0.75);
            let t2 = tpl.with_bat_angle(&b, aim, deg * DEG);
            let i = plan(&b, &t2, &prof, &mp, aim, 0.4);
            assert!((m::asin(i.swing.axis_c.z) - deg * DEG).abs() < 1e-9);
        }
    }

    #[test]
    fn lefty_mirrors_across_entire_3d_swing() {
        let (r, tpl, prof, mp) = setup();
        let l = BatterAttrs { bats: Hand::Left, ..r.clone() };
        let ir = plan(&r, &tpl, &prof, &mp, Vec3::new(0.1, tpl.contact_y(&r, 0.1), 0.8), 0.4);
        let il = plan(&l, &tpl, &prof, &mp, Vec3::new(-0.1, tpl.contact_y(&l, -0.1), 0.8), 0.4);
        for t in [0.25, 0.30, 0.35, 0.38, 0.40, 0.42, 0.50, 0.60, 0.74] {
            let (a, b) = (ir.swing.at(t), il.swing.at(t));
            assert!((a.knob.x + b.knob.x).abs() < 1e-12 && (a.knob.y - b.knob.y).abs() < 1e-12 && (a.knob.z - b.knob.z).abs() < 1e-12, "t={t}");
            assert!((a.axis.x + b.axis.x).abs() < 1e-12 && (a.axis.y - b.axis.y).abs() < 1e-12 && (a.axis.z - b.axis.z).abs() < 1e-12, "t={t}");
        }
    }
}
