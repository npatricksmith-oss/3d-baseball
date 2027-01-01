//! Third-base-specific physical receiving, reachability, sliding, and collision geometry.
//!
//! Designed to stay independent of Codex's unmerged PR #1133 (`codex/first-base-live-comparison`)
//! while using the exact same shared reference constants from `body/geometry.rs` (no competing
//! skeleton, no separate coordinate system, no duplicate glove physics).
//!
//! All coordinates use the simulation's field axes in metres (+X toward 1B/RF, +Y toward CF,
//! +Z up), with bag-local offsets measured relative to `base_pos(3) = (-19.397, +19.397, 0)`.

#![allow(dead_code)]

use bb_math::Vec3;
use std::f64::consts::FRAC_1_SQRT_2 as K;

// Shared physical constants matching Codex's `body/geometry.rs` (PR #1133, `5bf2e06`)
// and repository empirical calibrations.
pub const STATURE_MM: f64 = 1741.0;
pub const UPPER_ARM_MM: f64 = 281.7;
pub const FOREARM_MM: f64 = 268.9;
pub const SOLE_MM: f64 = 258.1;
pub const SHOULDER_HALF_FRAC: f64 = 0.105;
pub const WRIST_TO_POCKET_M: f64 = 0.105;
pub const GLOVE_POCKET_M: f64 = 0.06;
pub const GLOVE_RIM_M: f64 = 0.12;
/// Mandatory pocket-closure time from first pocket contact to legal possession (PR #1133).
pub const GLOVE_CLOSE_S: f64 = 0.025;
/// Standard 18 in × 18 in × 3 in MLB base (identical solid to `body/geometry.rs`).
pub const HALF_BAG_M: f64 = 0.4572 / 2.0;
pub const BAG_TOP_M: f64 = 0.0762;
pub const SHOE_WIDTH_M: f64 = 0.105;
pub const SHOE_HEIGHT_M: f64 = 0.094;
/// Dry-footing shuffle braking rate up to 3.0 m/s (Han et al. 2026; `2026-12-23-stop-out-of-the-shuffle.md`).
pub const SHUFFLE_BRAKE_MPS2: f64 = 10.2;
pub const SHUFFLE_MAX_SPEED_MPS: f64 = 3.0;
/// Sprint braking rate above shuffle speed (`live.rs::BRAKE`).
pub const SPRINT_BRAKE_MPS2: f64 = 4.75;
/// Dirt sliding deceleration (`come_in.rs::SLIDE_DECEL`, Ficklin et al. 2016 + 38 MLB slides).
pub const SLIDE_DECEL_MPS2: f64 = 9.0;
/// Statcast receiving circle and hop boundaries (`2027-01-01-first-base-receiving.md`).
pub const STATCAST_CIRCLE_M: f64 = 8.0 * 0.3048; // 2.4384 m
pub const STATCAST_WIDE_M: f64 = 5.0 * 0.3048; // 1.5240 m
pub const STATCAST_HIGH_M: f64 = 7.0 * 0.3048; // 2.1336 m
pub const STATCAST_LOW_M: f64 = 1.0 * 0.3048; // 0.3048 m
pub const STATCAST_SCOOP_M: f64 = 15.0 * 0.3048; // 4.5720 m

/// Unit vector along the 3B -> 2B base line (identical to `body/geometry.rs::BAG_AXIS`).
/// Incoming R2 travels in `-BAG_AXIS_TO_2B = (-K, -K)`.
pub const BAG_AXIS_TO_2B: Vec3 = Vec3::new(K, K, 0.0);
/// Unit vector along the 3B -> Home foul line (`(+K, -K)`).
pub const BAG_AXIS_TO_HOME: Vec3 = Vec3::new(K, -K, 0.0);

/// Horizontal distance from bag center to the boundary of the 45°-rotated 18 in square bag
/// along horizontal unit vector `dir`.
pub fn bag_edge_radius_along(dir: Vec3) -> f64 {
    let h = Vec3::new(dir.x, dir.y, 0.0);
    let n = h.norm();
    if n < 1e-12 {
        return HALF_BAG_M;
    }
    let u = h * (1.0 / n);
    let a = u.dot(BAG_AXIS_TO_2B).abs();
    let b = u.dot(BAG_AXIS_TO_HOME).abs();
    let m = a.max(b).max(1e-12);
    HALF_BAG_M / m
}

/// Closest point on the 45°-rotated third-base square (in bag-local XY, `z = 0`) to `local_xy`.
pub fn closest_point_on_bag_xy(local_xy: Vec3) -> Vec3 {
    let u = local_xy.dot(BAG_AXIS_TO_2B).clamp(-HALF_BAG_M, HALF_BAG_M);
    let v = local_xy
        .dot(BAG_AXIS_TO_HOME)
        .clamp(-HALF_BAG_M, HALF_BAG_M);
    BAG_AXIS_TO_2B * u + BAG_AXIS_TO_HOME * v
}

/// Horizontal distance from a point (in bag-local XY) to the nearest point on the bag solid.
pub fn dist_to_bag_solid_xy(local_xy: Vec3) -> f64 {
    let c = closest_point_on_bag_xy(local_xy);
    (local_xy.x - c.x).hypot(local_xy.y - c.y)
}

/// Throw classification matching Statcast / Codex `first-base-receiving.md` boundaries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThrowClass3B {
    OnTarget,
    High,
    Low,
    WideInfield,
    WideFoul,
    Scoop,
    Bounce,
    Beyond,
}

impl ThrowClass3B {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::OnTarget => "on_target",
            Self::High => "high",
            Self::Low => "low",
            Self::WideInfield => "wide_infield",
            Self::WideFoul => "wide_foul",
            Self::Scoop => "scoop",
            Self::Bounce => "bounce",
            Self::Beyond => "beyond",
        }
    }
}

/// Classify a throw to third base using Statcast's 5 ft / 8 ft / 15 ft / 1 ft / 7 ft geometry.
/// `signed_lat_m` is positive toward the infield / runner side (`+` along right-hand cross of throw
/// toward fair territory) and negative toward foul territory.
pub fn classify_throw_3b(
    bounce_dist_m: Option<f64>,
    z_at_circle_m: f64,
    signed_lat_m: f64,
    ball_dist_at_bag_m: f64,
) -> ThrowClass3B {
    if let Some(bd) = bounce_dist_m {
        if ball_dist_at_bag_m > STATCAST_CIRCLE_M {
            return ThrowClass3B::Beyond;
        }
        if bd < STATCAST_SCOOP_M {
            return ThrowClass3B::Scoop;
        }
        return ThrowClass3B::Bounce;
    }
    if signed_lat_m.abs() > STATCAST_CIRCLE_M || z_at_circle_m > 3.2 {
        return ThrowClass3B::Beyond;
    }
    if z_at_circle_m > STATCAST_HIGH_M {
        ThrowClass3B::High
    } else if z_at_circle_m < STATCAST_LOW_M {
        ThrowClass3B::Low
    } else if signed_lat_m > STATCAST_WIDE_M {
        ThrowClass3B::WideInfield
    } else if signed_lat_m < -STATCAST_WIDE_M {
        ThrowClass3B::WideFoul
    } else {
        ThrowClass3B::OnTarget
    }
}

/// Sightline and corner geometry for receiving a throw at third base from `thrower_pos`.
#[derive(Clone, Copy, Debug)]
pub struct ThirdBaseSightline {
    /// Unit vector from 3B toward thrower.
    pub to_thrower: Vec3,
    /// Angle (deg) between the line to the thrower and the line to 2B (`R2`'s approach lane).
    /// Smaller angles mean `R2` is coming nearly straight down the throw path (blocking sightline).
    pub angle_to_runner_lane_deg: f64,
    /// Recommended anchor corner in bag-local XY for a right-handed 3B on a force play.
    pub recommended_corner_local: Vec3,
    pub corner_label: &'static str,
}

pub fn analyze_sightline_3b(thrower_pos: Vec3, bag3: Vec3) -> ThirdBaseSightline {
    let raw = Vec3::new(thrower_pos.x - bag3.x, thrower_pos.y - bag3.y, 0.0);
    let to_thrower = if raw.norm() > 1e-6 {
        raw * (1.0 / raw.norm())
    } else {
        Vec3::X
    };
    let cos_ang = to_thrower.dot(BAG_AXIS_TO_2B).clamp(-1.0, 1.0);
    let angle_deg = cos_ang.acos().to_degrees();

    // Right-handed 3B force-play corner selection:
    // - Pitcher / 1B / 2B throws (angle > 40 deg from 2B line): infield/home-side corner
    //   keeps 3B clear of R2's slide lane while letting his right (throwing) foot anchor and
    //   his left leg stride into the throw (and sets up a clean 1-5-3 throw to first).
    // - Shortstop throws nearly down the 2B-3B line (angle <= 40 deg): home-side / inside corner
    //   offset slightly toward Home (`+HOME_AXIS`) opens a throwing lane clear of the sliding runner.
    let (corner, label) = if angle_deg <= 40.0 {
        (
            BAG_AXIS_TO_HOME * HALF_BAG_M,
            "home_side_inside_edge (opens lane clear of R2 from SS)",
        )
    } else {
        (
            (BAG_AXIS_TO_2B + BAG_AXIS_TO_HOME) * HALF_BAG_M,
            "infield_corner (right foot anchored, clear of 2B-3B slide lane)",
        )
    };

    ThirdBaseSightline {
        to_thrower,
        angle_to_runner_lane_deg: angle_deg,
        recommended_corner_local: corner,
        corner_label: label,
    }
}

/// Four-part physical reachability audit for an off-bag reception at third base.
/// Deliberately separates body-center motion, single-step shoe reach, anchored stretch,
/// and sweep-tag geometry so we never assume an out was physically possible just because
/// the baseball arrived before the runner.
#[derive(Clone, Copy, Debug)]
pub struct ReturnAudit3B {
    /// Receiver's hip-center distance from bag center at control (m).
    pub hip_dist_at_control_m: f64,
    /// Horizontal speed at control (m/s) and component toward third (`+` approaching, `-` moving away).
    pub speed_at_control_mps: f64,
    pub vel_toward_3b_mps: f64,
    /// Raw time from `GloveSecured` to runner touch (`t_r2_touch - t_control`), s.
    pub raw_time_remaining_s: f64,
    /// Time remaining AFTER mandatory 25 ms glove closure (`raw - 0.025`), s.
    pub post_closure_time_s: f64,
    /// Minimum time to brake + carry body center back to the bag center (s).
    pub min_hip_return_time_s: f64,
    /// Minimum time to brake + get nearest shoe onto the 18 in bag solid (`bag_gap == 0`), s.
    /// Accounts for bag edge radius + half-sole + single-step foot reach (`0.35 * height`).
    pub min_shoe_touch_time_s: f64,
    /// True if a single reach-back step (without moving hips all the way to the bag) could
    /// geometrically reach the bag solid from the stopped hip position.
    pub within_single_step_reach: bool,
    /// Distance from the nearest bag corner to the actual ball catch point (m, 3D).
    pub ball_dist_from_nearest_corner_m: f64,
    /// Estimated maximum anchored foot-to-pocket reach for this stature & ball height (m).
    pub anchored_stretch_limit_m: f64,
    /// True if the ball's actual catch coordinates lay inside the anchored-stretch envelope
    /// (meaning an anchored receiver could have reached it without leaving the bag).
    pub catch_within_anchored_stretch: bool,
    /// Horizontal distance from receiver to R2 at `t_control + GLOVE_CLOSE_S` (m), if known.
    pub r2_dist_after_closure_m: Option<f64>,
    /// True if 3B is positioned on the runner's side of the bag (2B/infield half) rather than
    /// pulled away toward foul/home territory.
    pub receiver_on_runner_side: bool,
    /// Honest physical classification of the play.
    pub physical_verdict: &'static str,
}

/// Compute minimum time (s) and overshoot distance (m) to stop outward speed `v_away >= 0`
/// and cover `dist_needed` back toward the bag, using dry-footing shuffle brake (`10.2 m/s²`)
/// for speeds `<= 3.0 m/s` and sprint brake (`4.75 m/s²`) above `3.0 m/s`, then accelerating
/// back at `a_accel` (default `5.5 m/s²`, bounded by `v_max`).
pub fn brake_and_return_time(
    dist_needed: f64,
    v_toward: f64,
    a_accel: f64,
    v_max: f64,
) -> (f64, f64) {
    if dist_needed <= 0.0 {
        return (0.0, 0.0);
    }
    if v_toward > 0.0 {
        // Already moving toward the bag.
        let v0 = v_toward.min(v_max);
        let d_to_vmax = (v_max * v_max - v0 * v0).max(0.0) / (2.0 * a_accel);
        let t = if dist_needed <= d_to_vmax {
            ((v0 * v0 + 2.0 * a_accel * dist_needed).sqrt() - v0) / a_accel
        } else {
            let t_acc = (v_max - v0) / a_accel;
            t_acc + (dist_needed - d_to_vmax) / v_max
        };
        return (t, 0.0);
    }
    // Moving away from the bag: must brake to zero first, adding overshoot distance.
    let v_away = -v_toward;
    let brake = if v_away <= SHUFFLE_MAX_SPEED_MPS {
        SHUFFLE_BRAKE_MPS2
    } else {
        SPRINT_BRAKE_MPS2
    };
    let t_stop = v_away / brake;
    let d_overshoot = 0.5 * v_away * t_stop;
    let total_d = dist_needed + d_overshoot;
    let d_to_vmax = (v_max * v_max) / (2.0 * a_accel);
    let t_back = if total_d <= d_to_vmax {
        (2.0 * total_d / a_accel).sqrt()
    } else {
        let t_acc = v_max / a_accel;
        t_acc + (total_d - d_to_vmax) / v_max
    };
    (t_stop + t_back, d_overshoot)
}

/// Approximate anchored foot-to-pocket horizontal reach limit (m) from the nearest bag corner
/// as a function of stature `height_m` and ball height `ball_z_m`.
/// Derived directly from Codex `body/geometry.rs` segment proportions (not a competing IK solver).
pub fn anchored_stretch_envelope_m(height_m: f64, ball_z_m: f64) -> f64 {
    let s = height_m / STATURE_MM;
    let arm_max = (UPPER_ARM_MM + FOREARM_MM) * s + WRIST_TO_POCKET_M + GLOVE_POCKET_M;
    // Anchored lunge moves shoulder horizontally ~0.48 * height ahead of planted ankle
    // (lead foot stride + 30 deg lean + shoulder half-width), reduced for very high or low balls.
    let shoulder_z = 0.72 * height_m;
    let dz = (ball_z_m - shoulder_z).abs();
    let arm_horiz = (arm_max * arm_max - (dz * 0.75).powi(2)).max(0.0).sqrt();
    let hip_lunge = if ball_z_m > 1.05 * height_m {
        // Upright / jumping reach loses lunge extension.
        0.18 * height_m
    } else if ball_z_m < 0.25 * height_m {
        // Low scoop drops hips and bends trunk forward.
        0.42 * height_m
    } else {
        0.48 * height_m
    };
    hip_lunge + arm_horiz + SHOULDER_HALF_FRAC * height_m
}

#[allow(clippy::too_many_arguments)]
pub fn audit_off_bag_return_3b(
    height_m: f64,
    bag3: Vec3,
    rec_pos: Vec3,
    rec_vel: Vec3,
    ball_pos: Vec3,
    r2_pos_at_ctrl: Option<Vec3>,
    r2_vel_at_ctrl: Option<Vec3>,
    raw_time_remaining_s: f64,
) -> ReturnAudit3B {
    let local_hip = Vec3::new(rec_pos.x - bag3.x, rec_pos.y - bag3.y, 0.0);
    let hip_dist = local_hip.norm();
    let speed = rec_vel.x.hypot(rec_vel.y);
    let to3_u = if hip_dist > 1e-6 {
        Vec3::new(-local_hip.x / hip_dist, -local_hip.y / hip_dist, 0.0)
    } else {
        Vec3::ZERO
    };
    let v_toward = rec_vel.x * to3_u.x + rec_vel.y * to3_u.y;

    let post_closure = raw_time_remaining_s - GLOVE_CLOSE_S;

    // 1. Body-center return to bag center.
    let (min_hip_t, overshoot) = brake_and_return_time(hip_dist, v_toward, 5.5, 8.0);

    // 2. Reachable shoe contact (`bag_gap == 0`):
    //    From stopped hip position, a single reach-back foot extension can place the sole
    //    up to ~0.35 * height from the hip center, plus half the sole length (`0.5 * sole`).
    let sole_half = 0.5 * (SOLE_MM * height_m / STATURE_MM);
    let step_reach = 0.35 * height_m + sole_half;
    let bag_edge_dist = dist_to_bag_solid_xy(local_hip);
    let stopped_bag_edge_dist = bag_edge_dist + overshoot;
    let within_single_step_reach = stopped_bag_edge_dist <= step_reach;
    let min_shoe_t = if bag_edge_dist <= sole_half {
        0.0
    } else if v_toward > 0.0 {
        // Already approaching third: time until hip comes within step_reach of bag edge.
        let d_rem = (bag_edge_dist - step_reach).max(0.0);
        let (t_run, _) = brake_and_return_time(d_rem, v_toward, 5.5, 8.0);
        t_run + 0.06
    } else if within_single_step_reach {
        // Moving away or stationary, but after braking the bag edge is still within one
        // reach-back step: must arrest outward velocity + execute foot swing (~0.14 s).
        let v_away = -v_toward;
        let brake = if v_away <= SHUFFLE_MAX_SPEED_MPS {
            SHUFFLE_BRAKE_MPS2
        } else {
            SPRINT_BRAKE_MPS2
        };
        let t_brake = v_away / brake;
        t_brake.max(0.14) + 0.04
    } else {
        // Overshoots beyond single-step reach: must brake to zero (carrying `overshoot`
        // farther out), then accelerate back across `stopped_bag_edge_dist - step_reach`,
        // plus foot plant (~0.08 s).
        let v_away = -v_toward;
        let brake = if v_away <= SHUFFLE_MAX_SPEED_MPS {
            SHUFFLE_BRAKE_MPS2
        } else {
            SPRINT_BRAKE_MPS2
        };
        let t_stop = v_away / brake;
        let d_back = (stopped_bag_edge_dist - step_reach).max(0.0);
        let (t_back, _) = brake_and_return_time(d_back, 0.0, 5.5, 8.0);
        t_stop + t_back + 0.08
    };

    // 3. Anchored stretch reach from nearest bag corner to actual catch location.
    let local_ball = Vec3::new(ball_pos.x - bag3.x, ball_pos.y - bag3.y, ball_pos.z);
    let nearest_corner = closest_point_on_bag_xy(local_ball);
    let ball_from_corner_horiz =
        (local_ball.x - nearest_corner.x).hypot(local_ball.y - nearest_corner.y);
    let stretch_limit = anchored_stretch_envelope_m(height_m, ball_pos.z.max(0.0));
    let catch_within_anchored_stretch =
        ball_from_corner_horiz <= stretch_limit && ball_pos.z <= 1.25 * height_m;

    // 4. Sweep tag geometry after 25 ms closure.
    let r2_dist_after_closure = match (r2_pos_at_ctrl, r2_vel_at_ctrl) {
        (Some(rp), Some(rv)) => {
            let rp_c = rp + rv * GLOVE_CLOSE_S;
            let fp_c = rec_pos + rec_vel * GLOVE_CLOSE_S;
            Some((rp_c.x - fp_c.x).hypot(rp_c.y - fp_c.y))
        }
        (Some(rp), None) => Some((rp.x - rec_pos.x).hypot(rp.y - rec_pos.y)),
        _ => None,
    };
    // Positive dot with BAG_AXIS_TO_2B means receiver is on the 2B / runner side of third.
    let receiver_on_runner_side = local_hip.dot(BAG_AXIS_TO_2B) >= -0.15;

    let physical_verdict = if post_closure <= 0.0 {
        "physically_impossible_ball_late_after_closure"
    } else if min_shoe_t <= post_closure - 0.03 {
        "shoe_return_plausible"
    } else if catch_within_anchored_stretch {
        "return_too_late_but_anchored_stretch_plausible"
    } else if r2_dist_after_closure.is_some_and(|d| d <= 1.15)
        && receiver_on_runner_side
        && post_closure >= 0.12
    {
        "return_too_late_sweep_tag_borderline"
    } else {
        "physically_impossible_out_after_off_bag_catch"
    };

    ReturnAudit3B {
        hip_dist_at_control_m: hip_dist,
        speed_at_control_mps: speed,
        vel_toward_3b_mps: v_toward,
        raw_time_remaining_s,
        post_closure_time_s: post_closure,
        min_hip_return_time_s: min_hip_t,
        min_shoe_touch_time_s: min_shoe_t,
        within_single_step_reach,
        ball_dist_from_nearest_corner_m: ball_from_corner_horiz,
        anchored_stretch_limit_m: stretch_limit,
        catch_within_anchored_stretch,
        r2_dist_after_closure_m: r2_dist_after_closure,
        receiver_on_runner_side,
        physical_verdict,
    }
}

/// Physical model of a runner sliding into third base (where he must stop and remain on the bag).
/// Replaces `come_in.rs`'s instant `r.v = 0.0` stop with friction deceleration, finite bag-edge
/// contact, and physical overslide / pop-off vulnerability.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlideStyle {
    FeetFirst,
    HeadFirst,
}

#[derive(Clone, Copy, Debug)]
pub struct SlideOutcome3B {
    pub style: SlideStyle,
    /// Distance short of bag center where runner leaves his feet (m).
    pub takeoff_dist_m: f64,
    /// Entry speed at slide takeoff (m/s).
    pub entry_speed_mps: f64,
    /// Time from takeoff to first physical contact with the 2B-side bag edge (s).
    pub time_to_first_touch_s: Option<f64>,
    /// Runner's body speed at the instant of first physical bag contact (m/s).
    pub speed_at_touch_mps: f64,
    /// Final resting hip coordinate along the 2B->3B axis relative to bag center (m;
    /// negative = short of center, positive = past center toward foul territory).
    pub final_hip_offset_m: f64,
    /// True if the runner's momentum carries his contacting extremity past the far edge
    /// of third base (overslide / pop-off, leaving him vulnerable to a live tag!).
    pub lost_bag_contact: bool,
    /// Duration (s) during which the runner stayed off the far side of the bag if `lost_bag_contact`.
    pub off_bag_overslide_m: f64,
}

/// Simulate a physical slide into third base from `takeoff_dist_m` short of bag center at
/// `entry_speed_mps`.
/// - `lead_reach_m`: 0.96 m head-first (Ficklin et al. 2016) or 0.90 m feet-first.
/// - `trail_anchor_m`: maximum rearward extent that can still keep contact with the bag as
///   the body passes over it (0.85 m head-first hand/chest/knee drag; 0.55 m feet-first trailing
///   hand/foot hook).
/// - `bag_stop_energy_frac`: feet-first cleat impact against the 76.2 mm bag face absorbs
///   ~55% of remaining kinetic energy (pop-up stop); head-first hands/chest absorb ~30%.
pub fn simulate_slide_3b(
    style: SlideStyle,
    takeoff_dist_m: f64,
    entry_speed_mps: f64,
) -> SlideOutcome3B {
    let (lead_reach, trail_anchor, bag_stop_ke_frac): (f64, f64, f64) = match style {
        SlideStyle::FeetFirst => (0.90, 0.55, 0.55),
        SlideStyle::HeadFirst => (0.96, 0.85, 0.30),
    };
    // First contact occurs when `hip_pos + lead_reach >= -HALF_BAG_M` (near 2B-facing edge).
    let dist_to_touch = (takeoff_dist_m - lead_reach - HALF_BAG_M).max(0.0);
    let v2_touch = entry_speed_mps * entry_speed_mps - 2.0 * SLIDE_DECEL_MPS2 * dist_to_touch;
    if v2_touch <= 0.0 {
        // Came up short of the bag! (Physically possible failure when sliding too early.)
        let stop_d = (entry_speed_mps * entry_speed_mps) / (2.0 * SLIDE_DECEL_MPS2);
        return SlideOutcome3B {
            style,
            takeoff_dist_m,
            entry_speed_mps,
            time_to_first_touch_s: None,
            speed_at_touch_mps: 0.0,
            final_hip_offset_m: -(takeoff_dist_m - stop_d),
            lost_bag_contact: true,
            off_bag_overslide_m: -(takeoff_dist_m - stop_d - lead_reach - HALF_BAG_M).max(0.0),
        };
    }
    let v_touch = v2_touch.sqrt();
    let t_touch = (entry_speed_mps - v_touch) / SLIDE_DECEL_MPS2;
    let hip_at_touch = -(HALF_BAG_M + lead_reach);
    // After touching the near edge, bag friction/impact absorbs `bag_stop_ke_frac` of KE;
    // remaining momentum slides across the bag at `SLIDE_DECEL_MPS2`.
    let v_after_impact = v_touch * (1.0 - bag_stop_ke_frac).sqrt();
    let slide_past_touch = (v_after_impact * v_after_impact) / (2.0 * SLIDE_DECEL_MPS2);
    let final_hip = hip_at_touch + slide_past_touch;
    // Runner loses contact if his trailing anchor passes the far edge (`+HALF_BAG_M`).
    let trailing_edge_at_stop = final_hip - trail_anchor;
    let overslide = (trailing_edge_at_stop - HALF_BAG_M).max(0.0);
    SlideOutcome3B {
        style,
        takeoff_dist_m,
        entry_speed_mps,
        time_to_first_touch_s: Some(t_touch),
        speed_at_touch_mps: v_touch,
        final_hip_offset_m: final_hip,
        lost_bag_contact: overslide > 0.0,
        off_bag_overslide_m: overslide,
    }
}

/// Evaluate horizontal corridor clearance between a receiving 3B at `receiver_local_xy`
/// (torso radius `~0.18 m`) and a runner sliding along the 2B->3B line (`-BAG_AXIS_TO_2B`,
/// lateral half-width `~0.24 m`, lateral lane offset `runner_lat_offset_m` toward foul/home).
/// Returns signed clearance in metres (`< 0.0` indicates genuine physical body overlap!).
pub fn slide_lane_clearance_m(receiver_local_xy: Vec3, runner_lat_offset_m: f64) -> f64 {
    // Only overlap if receiver is in the longitudinal slide zone (from 3.0 m before 3B to 0.8 m past).
    let along_2b = receiver_local_xy.dot(BAG_AXIS_TO_2B);
    let across_home = receiver_local_xy.dot(BAG_AXIS_TO_HOME);
    let combined_radius = 0.18 + 0.24; // 0.42 m torso/hip corridor
    if (-0.8..=3.0).contains(&along_2b) {
        (across_home - runner_lat_offset_m).abs() - combined_radius
    } else {
        let dl = if along_2b > 3.0 {
            along_2b - 3.0
        } else {
            -0.8 - along_2b
        };
        let da = (across_home - runner_lat_offset_m).abs();
        dl.hypot(da) - combined_radius
    }
}
