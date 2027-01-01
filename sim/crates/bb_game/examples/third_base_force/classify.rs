//! Pure classification helpers for the read-only third-base force study.
//!
//! Shared between `examples/third_base_force.rs` and `tests/third_base_force.rs`
//! so tests exercise the report's own classification code directly without
//! touching `sim/crates/bb_game/src/`.

#![allow(dead_code)]

use bb_game::live::choice_trace::{Choice, OptionEstimate};
use bb_math::Vec3;

/// Matches `live.rs::BAG_TOUCH_M` (0.6 m center-distance approximation).
pub const BAG_TOUCH_M: f64 = 0.6;
/// Matches `live.rs::BAG_SET_MPS` (1.0 m/s horizontal speed threshold).
pub const BAG_SET_MPS: f64 = 1.0;
/// Matches `live.rs::RACE_MIN_P` (minimum `p_out` gate to consider a play playable).
pub const RACE_MIN_P: f64 = 0.30;
/// Double-play classification cutoff used consistently across analyzer and report.
pub const DP_SECOND_OUT_MIN_P: f64 = 0.30;
/// Maximum horizontal distance from third base for a catch to count as a bag reception.
pub const RECEIVER_NEAR_BAG_M: f64 = 4.0;
/// Seed stride used by `bb_cli games --seed N` (`sim/crates/bb_cli/src/game_lab.rs:204`).
pub const CLI_SEED_STRIDE: u64 = 1_000_003;

/// Convert a `bb_cli games --seed N` argument into the actual first game seed.
pub const fn cli_first_seed(cli_seed: u64) -> u64 {
    cli_seed * CLI_SEED_STRIDE
}

/// Horizontal distance between two field points in metres.
pub fn horiz_dist(a: Vec3, b: Vec3) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}

/// Selected `OptionEstimate` from a `Choice` trace record, if present and in bounds.
pub fn chosen_option(c: &Choice) -> Option<&OptionEstimate> {
    if let Some(i) = c.selected_option {
        return c.options.get(i);
    }
    if c.action == "return" {
        return None;
    }
    c.options
        .iter()
        .filter(|o| o.base == c.base && o.kind == "throw")
        .max_by(|a, b| {
            match (
                a.value.filter(|v| v.is_finite()),
                b.value.filter(|v| v.is_finite()),
            ) {
                (Some(va), Some(vb)) => va.total_cmp(&vb),
                (Some(_), None) => std::cmp::Ordering::Greater,
                (None, Some(_)) => std::cmp::Ordering::Less,
                (None, None) => std::cmp::Ordering::Equal,
            }
        })
}

/// Pick the best option targeting third base (`base == 3`), preserving options whose
/// `value` is `None` rather than inventing a synthetic score that could beat a real option.
pub fn best_third_option(options: &[OptionEstimate]) -> Option<&OptionEstimate> {
    options.iter().filter(|o| o.base == 3).max_by(|a, b| {
        let ka = a.value.filter(|v| v.is_finite());
        let kb = b.value.filter(|v| v.is_finite());
        match (ka, kb) {
            (Some(va), Some(vb)) => va.total_cmp(&vb),
            (Some(_), None) => std::cmp::Ordering::Greater,
            (None, Some(_)) => std::cmp::Ordering::Less,
            (None, None) => std::cmp::Ordering::Equal,
        }
    })
}

/// Why an evaluated third-base option was not taken in Group 3 ("defense goes elsewhere").
///
/// Crucially, missing or non-finite `p_out` is preserved as `MissingEstimate` rather
/// than coerced to `0.0` (which would falsely report missing evidence as `BelowGate`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThirdRejectionReason {
    MissingEstimate,
    BelowGate,
    LostToDoublePlay,
    LostToHigherValue,
}

impl ThirdRejectionReason {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::MissingEstimate => "missing_estimate",
            Self::BelowGate => "below_gate",
            Self::LostToDoublePlay => "lost_to_dp",
            Self::LostToHigherValue => "lost_to_higher_value",
        }
    }
}

pub fn classify_third_rejection(
    third_opt: &OptionEstimate,
    chosen_opt: Option<&OptionEstimate>,
) -> ThirdRejectionReason {
    let Some(p_out) = third_opt.p_out.filter(|p| p.is_finite()) else {
        return ThirdRejectionReason::MissingEstimate;
    };
    if p_out <= RACE_MIN_P {
        ThirdRejectionReason::BelowGate
    } else if chosen_opt.is_some_and(|s| {
        s.second_out_p
            .is_some_and(|p2| p2.is_finite() && p2 > DP_SECOND_OUT_MIN_P)
    }) {
        ThirdRejectionReason::LostToDoublePlay
    } else {
        ThirdRejectionReason::LostToHigherValue
    }
}

/// Reception outcome for a teammate feed to third base, keeping the planned receiver
/// strictly separate from who (if anyone) actually secured the throw at or away from third.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FeedReception {
    pub planned_receiver: Option<u16>,
    /// Fielder who secured the throw within `RECEIVER_NEAR_BAG_M` of third base.
    /// `None` if nobody secured the throw near third (never falls back to `planned_receiver`).
    pub actual_receiver_at_bag: Option<u16>,
    /// Time and ball position of bag reception, if `actual_receiver_at_bag` is `Some`.
    pub bag_control: Option<(f64, Vec3)>,
    /// Next fielder who secured the throw if it was NOT caught near third (e.g., backup).
    pub away_from_bag_secure: Option<(f64, u16, Vec3)>,
    /// True only when `planned_receiver` actually secured the throw (anywhere).
    pub planned_receiver_got_ball: bool,
    /// True when the next fielder to secure the throw was the left fielder.
    pub lf_backed_up: bool,
}

pub fn classify_feed_reception(
    planned_receiver: Option<u16>,
    next_secure: Option<(f64, u16, Vec3)>,
    bag3: Vec3,
    lf_id: u16,
) -> FeedReception {
    let lf_backed_up = next_secure.is_some_and(|(_, f, _)| f == lf_id);
    let planned_receiver_got_ball = planned_receiver.is_some()
        && next_secure.is_some_and(|(_, f, _)| Some(f) == planned_receiver);
    match next_secure {
        Some((t, f, pos)) if horiz_dist(pos, bag3) <= RECEIVER_NEAR_BAG_M => FeedReception {
            planned_receiver,
            actual_receiver_at_bag: Some(f),
            bag_control: Some((t, pos)),
            away_from_bag_secure: None,
            planned_receiver_got_ball,
            lf_backed_up,
        },
        other => FeedReception {
            planned_receiver,
            actual_receiver_at_bag: None,
            bag_control: None,
            away_from_bag_secure: other,
            planned_receiver_got_ball,
            lf_backed_up,
        },
    }
}

/// Category of a Group 2 throw to third base, separating genuine infield force feeds
/// (which target the forced runner from second) from non-force infield throws and outfield throws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FeedCategory {
    GenuineInfieldForce,
    NonForceInfield,
    Outfield,
}

impl FeedCategory {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::GenuineInfieldForce => "genuine_infield_force",
            Self::NonForceInfield => "non_force_infield",
            Self::Outfield => "outfield",
        }
    }
}

pub fn classify_feed_category(
    thrower_pos: u8,
    selected_opt: Option<&OptionEstimate>,
) -> FeedCategory {
    if (7..=9).contains(&thrower_pos) {
        FeedCategory::Outfield
    } else if selected_opt.is_some_and(|o| o.force) {
        FeedCategory::GenuineInfieldForce
    } else {
        FeedCategory::NonForceInfield
    }
}

/// True for read-only no-play trace records emitted only under `capture_with_no_play`.
pub fn is_no_play_action(action: &str) -> bool {
    matches!(action, "jog_in" | "clear_slide" | "wait_ready" | "run_on")
}

/// Summary of what a feed receiver did in `holder_act` after securing the throw near third.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReceiverPostControl {
    pub first_action: Option<&'static str>,
    pub abandoned_to_jog_in: bool,
    pub jog_in_at: Option<f64>,
    pub carry_to_3b: bool,
    pub threw_base: Option<u8>,
    pub rejected_3b_carry: Option<(f64, Option<f64>)>,
    pub rejected_3b_tag: Option<(f64, Option<f64>)>,
}

pub fn classify_receiver_post_control(receiver_choices: &[&Choice]) -> ReceiverPostControl {
    let first_action = receiver_choices.first().map(|c| action_label(c.action));
    let mut jog_in_choice: Option<&Choice> = None;
    let mut active_before_jog = false;
    let mut carry_to_3b = false;
    let mut threw_base = None;
    for c in receiver_choices {
        if c.action.contains("carry") && c.base == 3 {
            carry_to_3b = true;
        }
        if c.action == "throw" && threw_base.is_none() {
            threw_base = Some(c.base);
        }
        if c.action == "jog_in" && jog_in_choice.is_none() {
            jog_in_choice = Some(c);
        } else if !is_no_play_action(c.action) && jog_in_choice.is_none() {
            active_before_jog = true;
        }
    }
    let abandoned_to_jog_in = jog_in_choice.is_some() && !active_before_jog;
    let rejected_3b_carry = jog_in_choice.and_then(|c| {
        c.options
            .iter()
            .find(|o| o.base == 3 && o.kind == "carry")
            .map(|o| (o.runner_at - o.ball_at, o.p_out))
    });
    let rejected_3b_tag = jog_in_choice.and_then(|c| {
        c.options
            .iter()
            .find(|o| o.base == 3 && o.kind == "tag")
            .map(|o| (o.runner_at - o.ball_at, o.p_out))
    });
    ReceiverPostControl {
        first_action,
        abandoned_to_jog_in,
        jog_in_at: jog_in_choice.map(|c| c.t),
        carry_to_3b,
        threw_base,
        rejected_3b_carry,
        rejected_3b_tag,
    }
}

/// Pitcher first-throw classification matching the MLB 2024 95-throw benchmark criteria:
/// runners on first and second only, fewer than two outs, non-bunt, pitcher fields first,
/// and makes an actual throw (separating pitcher non-throws cleanly).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PitcherMlbOutcome {
    Ineligible,
    NoThrow,
    Throw { base: u8, force: bool },
}

pub fn classify_pitcher_mlb_throw(
    outs_before: u8,
    bunt: bool,
    first_pos_num: Option<u8>,
    first_holder_choices: &[&Choice],
) -> PitcherMlbOutcome {
    if outs_before >= 2 || bunt || first_pos_num != Some(1) {
        return PitcherMlbOutcome::Ineligible;
    }
    let first_throw = first_holder_choices
        .iter()
        .copied()
        .find(|c| c.action == "throw" && (1..=4).contains(&c.base));
    match first_throw {
        Some(c) => PitcherMlbOutcome::Throw {
            base: c.base,
            force: chosen_option(c).is_some_and(|o| o.force),
        },
        None => PitcherMlbOutcome::NoThrow,
    }
}

/// Decision sequence for the first fielder who secured the ground ball, tracking whether
/// he changed his decision after the catch (e.g. starting a carry to third and switching
/// to a throw to second for a double play).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HolderDecisionChain {
    pub initial_group: &'static str,
    pub first_action: Option<(&'static str, u8)>,
    pub final_action: Option<(&'static str, u8)>,
    pub changed_after_catch: bool,
    pub abandoned_3b_carry: bool,
}

fn action_label(action: &str) -> &'static str {
    match action {
        "throw" => "throw",
        "return" => "return",
        "carry" => "carry",
        "jog_in" => "jog_in",
        "clear_slide" => "clear_slide",
        "wait_ready" => "wait_ready",
        "run_on" => "run_on",
        "rundown" => "rundown",
        a if a.contains("carry") => "carry",
        _ => "other",
    }
}

pub fn classify_holder_decisions(
    first_secure: Option<(f64, u16)>,
    first_pos_num: Option<u8>,
    instant_3b_bag_touch: bool,
    first_holder_choices: &[&Choice],
    touched_3b: bool,
) -> HolderDecisionChain {
    let active_choices: Vec<&Choice> = first_holder_choices
        .iter()
        .copied()
        .filter(|c| !is_no_play_action(c.action))
        .collect();
    let first_choice = active_choices.first().copied();
    let last_choice = active_choices.last().copied();

    let first_action = first_choice.map(|c| (action_label(c.action), c.base));
    let final_action = last_choice.map(|c| (action_label(c.action), c.base));

    let initial_group = if first_secure.is_none() {
        "no_secure"
    } else if instant_3b_bag_touch
        || (first_pos_num == Some(5)
            && first_choice.is_some_and(|c| c.action.contains("carry") && c.base == 3))
    {
        "group1_3b_carry"
    } else if first_choice.is_some_and(|c| c.action == "throw" && c.base == 3) {
        "group2_feed_3b"
    } else {
        "group3_elsewhere"
    };

    let changed_after_catch = match (first_action, final_action) {
        (Some(a), Some(b)) => a != b,
        _ => false,
    };

    let abandoned_3b_carry = initial_group == "group1_3b_carry"
        && !touched_3b
        && first_holder_choices
            .iter()
            .any(|c| (c.action == "throw" && c.base != 3) || c.action == "jog_in");

    HolderDecisionChain {
        initial_group,
        first_action,
        final_action,
        changed_after_catch,
        abandoned_3b_carry,
    }
}
