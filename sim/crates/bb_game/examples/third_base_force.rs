//! Read-only baseline study of fair ground balls with runners on first and second
//! (nobody on third at delivery), focused on third-base force decisions and plays.
//!
//! Usage (from `sim/`):
//!   cargo run --release --locked -p bb_game --example third_base_force -- \
//!     [--games N] [--seed S] [--exhibition] [--jsonl PATH] [--verify] [--inspect SEED PLAY]
//!
//! Leaves gameplay, rules, movement, saves, and recordings completely unchanged.

use bb_game::game::{Game, PitchStep};
use bb_game::live::choice_trace::{
    Choice, ControlSnap, DetailedTrace, OptionEstimate, capture_detailed,
};
use bb_game::park;
use bb_game::play::{base_pos, home_positions};
use bb_game::weather::Conditions;
use bb_league::exhibition::exhibition;
use bb_math::Vec3;
use bb_rules::{DeadBall, Event, Half, Input, OutKind, ReleaseKind, Touch};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::error::Error;
use std::fs::File;
use std::io::{BufWriter, Write};

#[path = "third_base_force/classify.rs"]
mod classify;

use classify::{
    BAG_SET_MPS, BAG_TOUCH_M, DP_SECOND_OUT_MIN_P, FeedCategory, PitcherMlbOutcome,
    PostControlBounds, RunnerFate3B, ThirdRejectionReason, best_third_option, chosen_option,
    classify_feed_category, classify_feed_reception, classify_holder_decisions,
    classify_pitcher_mlb_throw, classify_receiver_post_control, classify_runner_fate_3b,
    classify_third_rejection, cli_first_seed, find_control_snap, horiz_dist, is_no_play_action,
};

/// Standard ground-ball launch angle cutoff matching `dp_probe.rs` and `gb_hit_probe.rs`.
const GROUND_BALL_MAX_LAUNCH_DEG: f64 = 10.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Average,
    Exhibition,
}

#[derive(Debug)]
struct Args {
    games: u64,
    first_seed: u64,
    cli_seed_label: Option<u64>,
    mode: Mode,
    jsonl: Option<String>,
    verify: bool,
    inspect: Option<(u64, u32)>,
    threads: usize,
}

fn parse_args() -> Result<Args, Box<dyn Error>> {
    let mut a = std::env::args().skip(1);
    let default_threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);
    let mut args = Args {
        games: 300,
        first_seed: 0,
        cli_seed_label: None,
        mode: Mode::Average,
        jsonl: None,
        verify: false,
        inspect: None,
        threads: default_threads,
    };
    while let Some(flag) = a.next() {
        match flag.as_str() {
            "--games" => args.games = a.next().ok_or("missing --games value")?.parse()?,
            "--seed" => {
                args.first_seed = a.next().ok_or("missing --seed value")?.parse()?;
                args.cli_seed_label = None;
            }
            "--cli-seed" => {
                let cli_s: u64 = a.next().ok_or("missing --cli-seed value")?.parse()?;
                args.first_seed = cli_first_seed(cli_s);
                args.cli_seed_label = Some(cli_s);
            }
            "--exhibition" => args.mode = Mode::Exhibition,
            "--jsonl" => args.jsonl = Some(a.next().ok_or("missing --jsonl path")?),
            "--verify" => args.verify = true,
            "--threads" => {
                args.threads = a
                    .next()
                    .ok_or("missing --threads value")?
                    .parse::<usize>()?
                    .max(1)
            }
            "--inspect" => {
                let seed = a.next().ok_or("missing --inspect SEED")?.parse()?;
                let play = a.next().ok_or("missing --inspect PLAY")?.parse()?;
                args.inspect = Some((seed, play));
            }
            other => return Err(format!("unknown argument: {other}").into()),
        }
    }
    Ok(args)
}

fn make_game(seed: u64, mode: Mode, record: bool) -> Result<Game, Box<dyn Error>> {
    match mode {
        Mode::Average => Ok(Game::new(seed, record)),
        Mode::Exhibition => {
            let clubs =
                exhibition(seed).map_err(|e| format!("exhibition({seed}) failed: {e:?}"))?;
            Game::from_spec_park(
                seed,
                record,
                &clubs.spec,
                Conditions::default(),
                park::REFERENCE,
            )
            .map_err(|e| format!("Game::from_spec_park({seed}) failed: {e:?}").into())
        }
    }
}

fn fielder_pos_num(id: u16) -> u8 {
    (id & 0x7f) as u8
}

fn pos_label(pos: u8) -> &'static str {
    match pos {
        1 => "P",
        2 => "C",
        3 => "1B",
        4 => "2B",
        5 => "3B",
        6 => "SS",
        7 => "LF",
        8 => "CF",
        9 => "RF",
        _ => "?",
    }
}

fn base_state_key(runners: [Option<u16>; 3]) -> &'static str {
    match (
        runners[0].is_some(),
        runners[1].is_some(),
        runners[2].is_some(),
    ) {
        (false, false, false) => "empty",
        (true, false, false) => "1B_only",
        (false, true, false) => "2B_only",
        (false, false, true) => "3B_only",
        (true, true, false) => "1B_2B",
        (true, false, true) => "1B_3B",
        (false, true, true) => "2B_3B",
        (true, true, true) => "loaded",
    }
}

fn half_str(half: Half) -> &'static str {
    match half {
        Half::Top => "top",
        Half::Bottom => "bottom",
    }
}

fn actor_track(step: &PitchStep, agent: u16) -> Option<&[(f64, Vec3)]> {
    step.viz
        .actors
        .iter()
        .find(|(id, _)| *id == agent)
        .map(|(_, pts)| pts.as_slice())
}

fn actor_pos_at(track: &[(f64, Vec3)], t: f64) -> Option<Vec3> {
    if track.is_empty() {
        return None;
    }
    let idx = track.partition_point(|(ts, _)| *ts < t);
    if idx == 0 {
        return Some(track[0].1);
    }
    if idx >= track.len() {
        return Some(track[track.len() - 1].1);
    }
    let (t0, p0) = track[idx - 1];
    let (t1, p1) = track[idx];
    let dt = t1 - t0;
    if dt <= 1e-12 {
        Some(p1)
    } else {
        let u = ((t - t0) / dt).clamp(0.0, 1.0);
        Some(p0 + (p1 - p0) * u)
    }
}

/// Finite-difference horizontal velocity from recorded actor track immediately
/// preceding `t` (used only for pre-release / post-touch replay context; control
/// measurements use pre-move `ControlSnap`).
fn actor_vel_before(track: &[(f64, Vec3)], t: f64) -> Option<Vec3> {
    if track.len() < 2 {
        return None;
    }
    let idx = track
        .partition_point(|(ts, _)| *ts <= t + 1e-9)
        .saturating_sub(1);
    let i1 = idx.clamp(1, track.len() - 1);
    let i0 = i1 - 1;
    let dt = track[i1].0 - track[i0].0;
    if dt <= 1e-9 {
        return None;
    }
    let dp = track[i1].1 - track[i0].1;
    Some(Vec3::new(dp.x / dt, dp.y / dt, 0.0))
}

fn actor_vel_after(track: &[(f64, Vec3)], t: f64) -> Option<Vec3> {
    if track.len() < 2 {
        return None;
    }
    let idx = track.partition_point(|(ts, _)| *ts < t - 1e-9);
    let i0 = idx.min(track.len() - 2);
    let i1 = i0 + 1;
    let dt = track[i1].0 - track[i0].0;
    if dt <= 1e-9 {
        return None;
    }
    let dp = track[i1].1 - track[i0].1;
    Some(Vec3::new(dp.x / dt, dp.y / dt, 0.0))
}

fn standing_pos(step: &PitchStep, agent: u16) -> Option<Vec3> {
    step.viz
        .standing
        .iter()
        .find(|(id, _)| *id == agent)
        .map(|(_, p)| *p)
}

fn player_name(game: &Game, agent: u16) -> Option<String> {
    game.rosters.player(agent).map(|p| p.full_name())
}

fn option_to_json(o: &OptionEstimate) -> Value {
    json!({
        "runner": o.runner,
        "base": o.base,
        "kind": o.kind,
        "force": o.force,
        "runner_at_s": o.runner_at,
        "ball_at_s": o.ball_at,
        "margin_s": o.runner_at - o.ball_at,
        "direct_at_s": o.direct_at,
        "via_at_s": o.via_at,
        "set_at_s": o.set_at,
        "receiver": o.receiver,
        "receiver_pos": o.receiver.map(|id| pos_label(fielder_pos_num(id))),
        "receiver_at_s": o.receiver_at,
        "p_out": o.p_out,
        "weight": o.weight,
        "value": o.value,
        "through": o.through,
        "distance_m": o.distance,
        "second_out_p": o.second_out_p,
        "second_ball_at_s": o.second_ball_at,
    })
}

#[derive(Default)]
struct Exclusions {
    total_pitches: u64,
    no_batted_ball: u64,
    foul_ball: u64,
    infield_fly: u64,
    caught_air_out: u64,
    dead_before_ground: u64,
    never_grounded_before_secure: u64,
    fair_grounded_launch_ge_10: u64,
    fair_grounders_by_bases: BTreeMap<&'static str, u64>,
    eligible_1b_2b_total: u64,
    eligible_1b_2b_swing: u64,
    eligible_1b_2b_bunt: u64,
    eligible_1b_2b_by_outs: [u64; 3],
    eligible_1b_2b_infield_first: u64,
    eligible_1b_2b_outfield_first: u64,
    eligible_1b_2b_no_secure: u64,
}

#[derive(Default)]
struct FeedBucketStats {
    total: u64,
    by_thrower: BTreeMap<&'static str, u64>,
    by_receiver: BTreeMap<&'static str, u64>,
    targets_r2: u64,
    targets_r1: u64,
    targets_other: u64,
    planned_never_got_ball: u64,
    /// Outs at 3B attributed to the SELECTED/TARGETED runner of the throw.
    outs_at_3b: u64,
    force_outs_at_3b: u64,
    tag_outs_at_3b: u64,
    outs_on_r2_at_3b: u64,
    outs_on_r1_at_3b: u64,
    late: u64,
    missed_or_dropped: u64,
    pulled_off_bag: u64,
    pulled_and_returned: u64,
    receiver_set_at_control: u64,
    receiver_moving_at_control: u64,
    receiver_off_bag_at_control: u64,
    missing_control_snap: u64,
    abandoned_to_jog_in: u64,
    abandoned_off_bag_to_jog_in: u64,
    temp_jog_then_return: u64,
    retired_before_choice: u64,
    post_ctrl_unknown: u64,
    lf_backed_up: u64,
    r2_scored: u64,
    dp: u64,
    est_margins: Vec<f64>,
    actual_margins: Vec<f64>,
}

impl FeedBucketStats {
    fn merge(&mut self, other: FeedBucketStats) {
        self.total += other.total;
        for (k, v) in other.by_thrower {
            *self.by_thrower.entry(k).or_default() += v;
        }
        for (k, v) in other.by_receiver {
            *self.by_receiver.entry(k).or_default() += v;
        }
        self.targets_r2 += other.targets_r2;
        self.targets_r1 += other.targets_r1;
        self.targets_other += other.targets_other;
        self.planned_never_got_ball += other.planned_never_got_ball;
        self.outs_at_3b += other.outs_at_3b;
        self.force_outs_at_3b += other.force_outs_at_3b;
        self.tag_outs_at_3b += other.tag_outs_at_3b;
        self.outs_on_r2_at_3b += other.outs_on_r2_at_3b;
        self.outs_on_r1_at_3b += other.outs_on_r1_at_3b;
        self.late += other.late;
        self.missed_or_dropped += other.missed_or_dropped;
        self.pulled_off_bag += other.pulled_off_bag;
        self.pulled_and_returned += other.pulled_and_returned;
        self.receiver_set_at_control += other.receiver_set_at_control;
        self.receiver_moving_at_control += other.receiver_moving_at_control;
        self.receiver_off_bag_at_control += other.receiver_off_bag_at_control;
        self.missing_control_snap += other.missing_control_snap;
        self.abandoned_to_jog_in += other.abandoned_to_jog_in;
        self.abandoned_off_bag_to_jog_in += other.abandoned_off_bag_to_jog_in;
        self.temp_jog_then_return += other.temp_jog_then_return;
        self.retired_before_choice += other.retired_before_choice;
        self.post_ctrl_unknown += other.post_ctrl_unknown;
        self.lf_backed_up += other.lf_backed_up;
        self.r2_scored += other.r2_scored;
        self.dp += other.dp;
        self.est_margins.extend(other.est_margins);
        self.actual_margins.extend(other.actual_margins);
    }
}

/// Pitcher first-throw breakdown matching MLB 2024 Statcast ground-ball comparison
/// (runners on 1B & 2B only, < 2 outs, non-bunts, pitcher fields first, actual pitcher throw).
#[derive(Default)]
struct PitcherMlbStats {
    fielded_total: u64,
    no_throw: u64,
    throws_total: u64,
    throw_to_base: [u64; 5],       // index 1..=4
    force_throw_to_base: [u64; 5], // index 1..=4
}

impl PitcherMlbStats {
    fn merge(&mut self, other: PitcherMlbStats) {
        self.fielded_total += other.fielded_total;
        self.no_throw += other.no_throw;
        self.throws_total += other.throws_total;
        for i in 0..5 {
            self.throw_to_base[i] += other.throw_to_base[i];
            self.force_throw_to_base[i] += other.force_throw_to_base[i];
        }
    }
}

#[derive(Default)]
struct StudyStats {
    exclusions: Exclusions,
    group_counts: BTreeMap<String, u64>,
    changed_decision_after_catch: u64,
    // Group 1: 3B carry details
    carry_3b_total: u64,
    carry_3b_instant_on_bag: u64,
    carry_3b_from_choice: u64,
    carry_3b_force_outs: u64,
    carry_3b_late: u64,
    carry_3b_abandoned: u64,
    carry_3b_dp_5_3: u64,
    carry_3b_dp_5_4_3: u64,
    carry_3b_momentum_away: u64,
    carry_3b_momentum_toward: u64,
    carry_3b_momentum_stationary: u64,
    carry_3b_crossed_bag: u64,
    carry_3b_gather_dists: Vec<f64>,
    carry_3b_est_margins: Vec<f64>,
    carry_3b_actual_margins: Vec<f64>,
    // Group 2: Teammate throws to 3B separated by feed category
    feed_force: FeedBucketStats,
    feed_non_force_infield: FeedBucketStats,
    feed_outfield: FeedBucketStats,
    // MLB-matched pitcher comparison (1B & 2B, < 2 outs, non-bunts, actual P throws)
    pitcher_mlb: PitcherMlbStats,
    // Group 3: Elsewhere details
    elsewhere_by_fielder_dest: BTreeMap<String, u64>,
    elsewhere_3b_evaluated: u64,
    elsewhere_3b_not_evaluated: u64,
    elsewhere_3b_not_evaluated_reasons: BTreeMap<String, u64>,
    elsewhere_3b_eval_positive_margin: u64,
    elsewhere_3b_eval_negative_margin: u64,
    elsewhere_3b_eval_margins: Vec<f64>,
    elsewhere_3b_eval_missing_estimate: u64,
    elsewhere_3b_eval_lost_to_dp: u64,
    elsewhere_3b_eval_lost_to_higher_value: u64,
    elsewhere_3b_eval_below_gate: u64,
    elsewhere_3b_no_choice_logged: u64,
    // Cross-cutting events (strictly attributed by runner and base)
    force_removed_before_3b_play: u64,
    force_removed_step_on_3b_no_out: u64,
    force_removed_tag_at_3b: u64,
    first_fielder_muff_or_bobble: u64,
    first_fielder_dive: u64,
    first_fielder_barehand: u64,
    r2_forced_out_at_3b: u64,
    r2_tagged_out_at_3b: u64,
    r2_out_other_base_tag: u64,
    r2_out_other_base_force: u64,
    r2_safe_reached_3b_or_beyond: u64,
    r2_no_retirement_no_3b_touch: u64,
    r2_scored_total: u64,
    // Candidate plays for Nathan to reopen
    examples: BTreeMap<String, Vec<String>>,
}

fn quantiles(xs: &mut [f64]) -> Option<(f64, f64, f64, f64, f64)> {
    if xs.is_empty() {
        return None;
    }
    xs.sort_by(f64::total_cmp);
    let q = |p: f64| -> f64 {
        let idx = ((xs.len() - 1) as f64 * p).round() as usize;
        xs[idx]
    };
    Some((q(0.0), q(0.25), q(0.5), q(0.75), q(1.0)))
}

fn push_example(map: &mut BTreeMap<String, Vec<String>>, key: &str, desc: String) {
    let v = map.entry(key.to_string()).or_default();
    if v.len() < 8 {
        v.push(desc);
    }
}

/// Analyze a single eligible 1st-&-2nd fair grounder. Returns its JSON record.
#[allow(clippy::too_many_arguments)]
fn analyze_eligible(
    seed: u64,
    inning: u8,
    half: Half,
    step: &PitchStep,
    trace: &DetailedTrace,
    game: &Game,
    bunt: bool,
    stats: &mut StudyStats,
    inspect_print: bool,
) -> Value {
    let choices = &trace.choices;
    let bag3 = base_pos(3);
    let runners = step.viz.delivery.runners;
    let r1_id = runners[0].expect("1B occupied");
    let r2_id = runners[1].expect("2B occupied");
    let batter_id = step.batter;
    let fside = 1 - (batter_id >> 8);
    let id_3b = (fside << 8) | 0x85;
    let id_ss = (fside << 8) | 0x86;
    let id_p = (fside << 8) | 0x81;
    let id_lf = (fside << 8) | 0x87;

    let (ev_mps, launch_rad, spray_rad) = step.record.batted.unwrap_or((0.0, 0.0, 0.0));
    let ev_mph = ev_mps * 2.236936292;
    let launch_deg = launch_rad.to_degrees();
    let spray_deg = spray_rad.to_degrees();

    let t_contact = step.record.contact_state.map(|(t, _)| t);

    // First GloveSecured fact (first player who actually gained control).
    let first_secure = step.facts.iter().find_map(|f| match *f {
        Input::GloveSecured { t, fielder, x, y } => Some((t, fielder, Vec3::new(x, y, 0.0))),
        _ => None,
    });

    // Any fielder touch before first secure (bobble/deflection/muff).
    let pre_secure_fielder_touches: Vec<(f64, f64, f64, bool)> = step
        .facts
        .iter()
        .filter_map(|f| match *f {
            Input::BallTouched {
                t,
                what: Touch::Fielder { x, y, on_ground },
            } if first_secure.is_none_or(|(ts, _, _)| t < ts - 1e-6) => Some((t, x, y, on_ground)),
            _ => None,
        })
        .collect();
    if !pre_secure_fielder_touches.is_empty() {
        stats.first_fielder_muff_or_bobble += 1;
    }

    let first_pos = first_secure.map(|(_, f, _)| fielder_pos_num(f));
    match first_pos {
        Some(1..=6) => stats.exclusions.eligible_1b_2b_infield_first += 1,
        Some(7..=9) => stats.exclusions.eligible_1b_2b_outfield_first += 1,
        _ => stats.exclusions.eligible_1b_2b_no_secure += 1,
    }

    if let Some((t_sec, fid, _)) = first_secure {
        if step
            .viz
            .dives
            .iter()
            .any(|(td, f, _, _)| *f == fid && *td <= t_sec + 1e-6)
        {
            stats.first_fielder_dive += 1;
        }
        if step
            .viz
            .bare_hands
            .iter()
            .any(|(tb, f)| *f == fid && (*tb - t_sec).abs() < 0.05)
        {
            stats.first_fielder_barehand += 1;
        }
    }

    // All non-"decide" choices by the first holder after securing the ball.
    let first_holder_choices: Vec<&Choice> = match first_secure {
        Some((t_sec, fid, _)) => choices
            .iter()
            .filter(|c| c.action != "decide" && c.holder == fid && c.t >= t_sec - 1e-6)
            .collect(),
        None => Vec::new(),
    };
    let first_choice = first_holder_choices
        .iter()
        .copied()
        .find(|c| !is_no_play_action(c.action));
    let first_any_choice = first_choice.or_else(|| first_holder_choices.first().copied());

    // MLB 2024 pitcher benchmark (1B & 2B only, < 2 outs, non-bunts, actual pitcher throws).
    match classify_pitcher_mlb_throw(step.outs_before, bunt, first_pos, &first_holder_choices) {
        PitcherMlbOutcome::Ineligible => {}
        PitcherMlbOutcome::NoThrow => {
            stats.pitcher_mlb.fielded_total += 1;
            stats.pitcher_mlb.no_throw += 1;
        }
        PitcherMlbOutcome::Throw { base, force } => {
            stats.pitcher_mlb.fielded_total += 1;
            stats.pitcher_mlb.throws_total += 1;
            if (1..=4).contains(&base) {
                stats.pitcher_mlb.throw_to_base[base as usize] += 1;
                if force {
                    stats.pitcher_mlb.force_throw_to_base[base as usize] += 1;
                }
            }
        }
    }

    // Collect key facts for third base and runners (strictly attributed by runner and base).
    let runner_touch_base = |rid: u16, base_num: u8| -> Option<f64> {
        step.facts.iter().find_map(|f| match *f {
            Input::BaseTouched {
                t,
                agent,
                base,
                holding_ball: false,
            } if agent == rid && base == base_num => Some(t),
            _ => None,
        })
    };
    let r2_touch_3 = runner_touch_base(r2_id, 3);
    let r2_touch_4 = runner_touch_base(r2_id, 4);
    let r2_scored = step
        .rules_events
        .iter()
        .any(|e| matches!(e, Event::RunScored { runner } if *runner == r2_id));
    if r2_scored {
        stats.r2_scored_total += 1;
    }

    let runner_out_event = |rid: u16| -> Option<(u8, OutKind)> {
        step.rules_events.iter().find_map(|e| match *e {
            Event::RunnerOut { runner, base, kind } if runner == rid => Some((base, kind)),
            _ => None,
        })
    };
    let r2_out_event = runner_out_event(r2_id);
    let r2_out_call = step.calls.iter().find(|c| c.runner == r2_id).copied();

    // Force status timeline for r2:
    // At delivery with 1B & 2B occupied, r2 is forced to 3rd.
    // Force is removed if batter or r1 is put out BEFORE r2 is retired or reaches 3rd.
    let trailing_out_t: Option<(f64, u16, u8)> = step
        .calls
        .iter()
        .filter(|c| c.runner == batter_id || c.runner == r1_id)
        .map(|c| (c.t_out, c.runner, c.base))
        .min_by(|a, b| a.0.total_cmp(&b.0));

    let fielder_touches_3: Vec<(f64, u16)> = step
        .facts
        .iter()
        .filter_map(|f| match *f {
            Input::BaseTouched {
                t,
                agent,
                base: 3,
                holding_ball: true,
            } => Some((t, agent)),
            _ => None,
        })
        .collect();

    let tags_on_r2: Vec<(f64, u16, bool)> = step
        .facts
        .iter()
        .filter_map(|f| match *f {
            Input::TagContact {
                t,
                fielder,
                runner,
                holding_ball,
            } if runner == r2_id => Some((t, fielder, holding_ball)),
            _ => None,
        })
        .collect();

    // Only attribute a tag on R2 to third base when the rules credited an out at base 3
    // (or when R2 was not retired at another base like 2B, e.g. 16/227 and 1000003292/135).
    let r2_tag_at_3b_t = match r2_out_event {
        Some((3, OutKind::Tag)) => r2_out_call
            .filter(|c| c.base == 3)
            .map(|c| c.t_out)
            .or_else(|| tags_on_r2.first().map(|x| x.0)),
        _ => None,
    };

    let releases: Vec<(f64, u16, ReleaseKind)> = step
        .facts
        .iter()
        .filter_map(|f| match *f {
            Input::BallReleasedFromGlove {
                t, fielder, kind, ..
            } => Some((t, fielder, kind)),
            _ => None,
        })
        .collect();

    let secures: Vec<(f64, u16, Vec3)> = step
        .facts
        .iter()
        .filter_map(|f| match *f {
            Input::GloveSecured { t, fielder, x, y } => Some((t, fielder, Vec3::new(x, y, 0.0))),
            _ => None,
        })
        .collect();

    let total_outs_on_play = step
        .rules_events
        .iter()
        .filter(|e| matches!(e, Event::RunnerOut { .. }))
        .count() as u8;

    let r2_fate = classify_runner_fate_3b(r2_out_event, r2_touch_3, r2_touch_4, r2_scored);
    match r2_fate {
        RunnerFate3B::ForcedOutAt3B => stats.r2_forced_out_at_3b += 1,
        RunnerFate3B::TaggedOutAt3B => stats.r2_tagged_out_at_3b += 1,
        RunnerFate3B::OutOtherBase {
            kind: OutKind::Tag, ..
        } => stats.r2_out_other_base_tag += 1,
        RunnerFate3B::OutOtherBase { .. } => stats.r2_out_other_base_force += 1,
        RunnerFate3B::SafeReached3BOrBeyond => stats.r2_safe_reached_3b_or_beyond += 1,
        RunnerFate3B::NoRetirementNo3BTouch => stats.r2_no_retirement_no_3b_touch += 1,
    }

    // Detect whether force was removed before a third-base touch or third-base tag on R2.
    let first_3b_event_t = fielder_touches_3
        .first()
        .map(|x| x.0)
        .into_iter()
        .chain(r2_tag_at_3b_t)
        .min_by(f64::total_cmp);
    let force_removed_before_3b = match (trailing_out_t, first_3b_event_t) {
        (Some((t_trail, _, _)), Some(t_3b)) => t_trail < t_3b - 1e-9,
        _ => false,
    };
    if force_removed_before_3b {
        stats.force_removed_before_3b_play += 1;
        if !fielder_touches_3.is_empty() && !matches!(r2_out_event, Some((3, _))) {
            stats.force_removed_step_on_3b_no_out += 1;
        }
        if matches!(r2_out_event, Some((3, OutKind::Tag))) {
            stats.force_removed_tag_at_3b += 1;
        }
    }

    // Classify into the three groups based on the FIRST holder's initial action:
    // Group 1: 3B fields and carries to 3rd (including instant on-the-bag touch before choice_trace)
    // Group 2: Teammate (or anyone) feeds 3rd (`throw` to base 3)
    // Group 3: Defense goes elsewhere (1st, 2nd, home, return, no-play jog-in, or no secure)
    let instant_3b_bag_touch = first_secure.and_then(|(t_sec, fid, _)| {
        if fielder_pos_num(fid) == 5 {
            fielder_touches_3
                .iter()
                .find(|(tt, agent)| {
                    *agent == fid
                        && *tt >= t_sec - 1e-9
                        && *tt <= t_sec + 0.05
                        && first_choice.is_none_or(|c| *tt <= c.t + 1e-9)
                })
                .copied()
        } else {
            None
        }
    });

    let first_touched_3b =
        first_secure.is_some_and(|(_, fid, _)| fielder_touches_3.iter().any(|(_, a)| *a == fid));
    let decision_chain = classify_holder_decisions(
        first_secure.map(|(t, fid, _)| (t, fid)),
        first_pos,
        instant_3b_bag_touch.is_some(),
        &first_holder_choices,
        first_touched_3b,
    );
    if decision_chain.changed_after_catch {
        stats.changed_decision_after_catch += 1;
    }
    let group: &str = decision_chain.initial_group;
    *stats.group_counts.entry(group.to_string()).or_default() += 1;

    // Group-specific kinematic and decision analysis.
    let mut group_detail = json!({});

    match group {
        "group1_3b_carry" => {
            stats.carry_3b_total += 1;
            let (t_sec, fid, gather_pos) = first_secure.unwrap();
            let gather_dist = horiz_dist(gather_pos, bag3);
            stats.carry_3b_gather_dists.push(gather_dist);

            let track = actor_track(step, fid);
            let vel_at_gather = track.and_then(|tr| actor_vel_before(tr, t_sec));
            let to_bag3 = Vec3::new(bag3.x - gather_pos.x, bag3.y - gather_pos.y, 0.0);
            let to_bag3_u = if to_bag3.norm() > 1e-6 {
                to_bag3 * (1.0 / to_bag3.norm())
            } else {
                Vec3::ZERO
            };
            let vel_toward_3b = vel_at_gather.map(|v| v.dot(to_bag3_u));
            let speed_at_gather = vel_at_gather.map(|v| v.norm());
            let momentum_class = match (speed_at_gather, vel_toward_3b) {
                (Some(sp), _) if sp < 0.25 => {
                    stats.carry_3b_momentum_stationary += 1;
                    "stationary"
                }
                (_, Some(vt)) if vt < -0.25 => {
                    stats.carry_3b_momentum_away += 1;
                    "away_must_plant_reverse"
                }
                (_, Some(vt)) if vt > 0.25 => {
                    stats.carry_3b_momentum_toward += 1;
                    "toward_third"
                }
                _ => {
                    stats.carry_3b_momentum_stationary += 1;
                    "lateral_or_slow"
                }
            };

            let touch_3b = fielder_touches_3
                .iter()
                .find(|(_, a)| *a == fid)
                .map(|x| x.0);
            let crossed_bag = match (touch_3b, track) {
                (Some(tt), Some(tr)) => actor_vel_after(tr, tt).is_some_and(|v| v.norm() > 1.5),
                _ => false,
            };
            if crossed_bag {
                stats.carry_3b_crossed_bag += 1;
            }

            if instant_3b_bag_touch.is_some() {
                stats.carry_3b_instant_on_bag += 1;
            } else {
                stats.carry_3b_from_choice += 1;
            }

            let est_opt = first_choice
                .filter(|c| c.action.contains("carry") && c.base == 3)
                .and_then(chosen_option);
            let est_margin = est_opt.map(|o| o.runner_at - o.ball_at);
            if let Some(m) = est_margin {
                stats.carry_3b_est_margins.push(m);
            }

            let actual_margin = match (r2_touch_3, touch_3b) {
                (Some(tr), Some(tf)) => Some(tr - tf),
                _ => r2_out_call.filter(|c| c.base == 3).map(|c| c.margin_s),
            };
            if let Some(m) = actual_margin
                && m.is_finite()
            {
                stats.carry_3b_actual_margins.push(m);
            }

            let force_out = matches!(r2_out_event, Some((3, OutKind::Force)));
            let abandoned = decision_chain.abandoned_3b_carry;
            let late = !force_out && touch_3b.is_some();
            if force_out {
                stats.carry_3b_force_outs += 1;
            }
            if late {
                stats.carry_3b_late += 1;
            }
            if abandoned {
                stats.carry_3b_abandoned += 1;
            }
            if force_out && total_outs_on_play >= 2 {
                let out_at_1 = step
                    .rules_events
                    .iter()
                    .any(|e| matches!(e, Event::RunnerOut { base: 1, .. }));
                let out_at_2 = step
                    .rules_events
                    .iter()
                    .any(|e| matches!(e, Event::RunnerOut { base: 2, .. }));
                if out_at_1 && !out_at_2 {
                    stats.carry_3b_dp_5_3 += 1;
                } else if out_at_2 {
                    stats.carry_3b_dp_5_4_3 += 1;
                }
            }

            // Record candidate plays for Nathan.
            let tag_str = format!(
                "seed {} play {} ({} {}, {} out): 3B gather {:.2}m from 3B, v_toward={:+.2} m/s ({}), est_margin={}, touch={:?}, r2_touch={:?}, r2_out={:?}, outs_total={}",
                seed,
                step.play,
                half_str(half),
                inning,
                step.outs_before,
                gather_dist,
                vel_toward_3b.unwrap_or(0.0),
                momentum_class,
                est_margin
                    .map(|m| format!("{m:+.3}s"))
                    .unwrap_or_else(|| "instant".into()),
                touch_3b.map(|t| format!("{t:.3}s")),
                r2_touch_3.map(|t| format!("{t:.3}s")),
                r2_out_event,
                total_outs_on_play,
            );
            if force_out && (2.0..=6.0).contains(&gather_dist) && momentum_class == "toward_third" {
                push_example(&mut stats.examples, "clean_carry_force", tag_str.clone());
            }
            if momentum_class == "away_must_plant_reverse" && gather_dist >= 2.5 {
                push_example(&mut stats.examples, "difficult_return_3b", tag_str.clone());
            }
            if late || abandoned {
                push_example(
                    &mut stats.examples,
                    "late_or_abandoned_carry",
                    tag_str.clone(),
                );
            }
            if force_out && total_outs_on_play >= 2 {
                push_example(&mut stats.examples, "carry_dp_5_3", tag_str);
            }

            group_detail = json!({
                "instant_on_bag": instant_3b_bag_touch.is_some(),
                "gather_dist_to_3b_m": gather_dist,
                "speed_at_gather_mps": speed_at_gather,
                "vel_toward_3b_mps": vel_toward_3b,
                "momentum_class": momentum_class,
                "crossed_bag_after_touch": crossed_bag,
                "est_margin_s": est_margin,
                "touch_3b_s": touch_3b,
                "force_out": force_out,
                "late_attempt": late,
                "abandoned_carry": abandoned,
            });
        }
        "group2_feed_3b" => {
            let (t_sec, fid, _) = first_secure.unwrap();
            let thrower_pos_num = fielder_pos_num(fid);
            let thrower_pos = pos_label(thrower_pos_num);

            let c = first_choice.unwrap();
            let opt = chosen_option(c);
            let feed_category = classify_feed_category(thrower_pos_num, opt);
            let bucket = match feed_category {
                FeedCategory::GenuineInfieldForce => &mut stats.feed_force,
                FeedCategory::NonForceInfield => &mut stats.feed_non_force_infield,
                FeedCategory::Outfield => &mut stats.feed_outfield,
            };
            bucket.total += 1;
            *bucket.by_thrower.entry(thrower_pos).or_default() += 1;

            // Attribute outcome to the SELECTED/TARGETED runner while keeping R2's fate separate.
            let target_runner = opt.map(|o| o.runner);
            let target_label = match target_runner {
                Some(id) if id == r2_id => {
                    bucket.targets_r2 += 1;
                    "R2"
                }
                Some(id) if id == r1_id => {
                    bucket.targets_r1 += 1;
                    "R1"
                }
                _ => {
                    bucket.targets_other += 1;
                    "other"
                }
            };
            let target_id = target_runner.unwrap_or(r2_id);
            let target_out_event = runner_out_event(target_id);
            let target_out_call = step.calls.iter().find(|cl| cl.runner == target_id).copied();
            let target_touch_3 = runner_touch_base(target_id, 3);

            let planned_receiver = opt.and_then(|o| o.receiver);
            let est_margin = opt.map(|o| o.runner_at - o.ball_at);
            if let Some(m) = est_margin {
                bucket.est_margins.push(m);
            }

            let t_release = releases
                .iter()
                .find(|(t, f, k)| *f == fid && *t >= c.t - 1e-6 && *k == ReleaseKind::Throw)
                .map(|x| x.0);

            // Next GloveSecured after release
            let next_secure = t_release.and_then(|tr| {
                secures
                    .iter()
                    .find(|(t, f, _)| *t > tr + 1e-6 && *f != fid)
                    .copied()
            });

            // Identify who actually covered/received at third vs. who was planned.
            let reception = classify_feed_reception(planned_receiver, next_secure, bag3, id_lf);
            let actual_receiver = reception.actual_receiver_at_bag;
            let receiver_pos = actual_receiver
                .map(|id| pos_label(fielder_pos_num(id)))
                .unwrap_or("none");
            *bucket.by_receiver.entry(receiver_pos).or_default() += 1;
            if planned_receiver.is_some() && !reception.planned_receiver_got_ball {
                bucket.planned_never_got_ball += 1;
            }

            let lf_backed_up = reception.lf_backed_up;
            if lf_backed_up {
                bucket.lf_backed_up += 1;
            }

            // Pre-release approach context (replay track only; never used for control instant).
            let cover_track = actual_receiver
                .or(planned_receiver)
                .and_then(|id| actor_track(step, id));
            let rec_dist_at_release = t_release
                .and_then(|tr| cover_track.and_then(|trk| actor_pos_at(trk, tr)))
                .map(|p| horiz_dist(p, bag3));
            let rec_speed_at_release = t_release
                .and_then(|tr| cover_track.and_then(|trk| actor_vel_before(trk, tr)))
                .map(|v| v.norm());

            // Exact pre-move receiver and ball coordinates captured at the instant of GloveSecured.
            let rec_control = reception.bag_control;
            let ctrl_snap: Option<&ControlSnap> = match (actual_receiver, rec_control) {
                (Some(rid), Some((tc, _))) => find_control_snap(&trace.controls, rid, tc),
                _ => None,
            };
            let rec_pos_at_control = ctrl_snap.map(|s| Vec3::new(s.pos[0], s.pos[1], s.pos[2]));
            let rec_vel_at_control = ctrl_snap.map(|s| Vec3::new(s.vel[0], s.vel[1], 0.0));
            let ball_pos_at_control =
                ctrl_snap.map(|s| Vec3::new(s.ball_pos[0], s.ball_pos[1], s.ball_pos[2]));
            let rec_dist_at_control = rec_pos_at_control.map(|p| horiz_dist(p, bag3));
            let rec_speed_at_control = rec_vel_at_control.map(|v| v.norm());
            let rec_vel_toward_3b_at_control = match (rec_pos_at_control, rec_vel_at_control) {
                (Some(p), Some(v)) => {
                    let to3 = Vec3::new(bag3.x - p.x, bag3.y - p.y, 0.0);
                    let n = to3.norm();
                    if n > 1e-6 {
                        Some(v.dot(to3 * (1.0 / n)))
                    } else {
                        Some(0.0)
                    }
                }
                _ => None,
            };
            let target_tag_gate =
                ctrl_snap.and_then(|s| s.tag_gates.iter().find(|g| g.runner == target_id).cloned());

            // Bound post-control decision trace to the SAME possession (`possession == t_ctrl`)
            // using exact simulation event order:
            // - strict `<` on targeted runner retirement (`target_out_at`, which runs before
            //   `holder_options` in `holder_act`)
            // - inclusive `<=` on targeted runner arrival (`move_runners`) and receiver throw release
            //   (`launch_throw`, both running after `holder_options`).
            let receiver_next_release = match (actual_receiver, rec_control) {
                (Some(rid), Some((tc, _))) => releases
                    .iter()
                    .find(|(t, f, _)| *f == rid && *t >= tc - 1e-6)
                    .map(|x| x.0),
                _ => None,
            };
            let post_ctrl_bounds = PostControlBounds {
                target_out_at: target_out_call.map(|cl| cl.t_out),
                target_touch_at: target_touch_3,
                receiver_release_at: receiver_next_release,
            };

            let post_ctrl = match (actual_receiver, rec_control) {
                (Some(rid), Some((tc, _))) => Some(classify_receiver_post_control(
                    choices,
                    rid,
                    tc,
                    post_ctrl_bounds,
                )),
                _ => None,
            };

            let rec_track = actual_receiver.and_then(|id| actor_track(step, id));
            let was_on_bag_before_control = match (t_release, rec_control, rec_track) {
                (Some(tr), Some((tc, _)), Some(trk)) => trk.iter().any(|(t, p)| {
                    *t >= tr - 1e-6 && *t < tc - 0.03 && horiz_dist(*p, bag3) < BAG_TOUCH_M
                }),
                _ => false,
            };
            let off_bag_at_control = rec_dist_at_control.is_some_and(|d| d >= BAG_TOUCH_M);
            let pulled_off = was_on_bag_before_control && off_bag_at_control;

            let touch_3b = actual_receiver.and_then(|rid| {
                fielder_touches_3
                    .iter()
                    .find(|(tt, a)| *a == rid && t_release.is_none_or(|tr| *tt >= tr))
                    .map(|x| x.0)
            });

            let target_out_at_3b = matches!(target_out_event, Some((3, _)));
            if rec_control.is_none() {
                bucket.missed_or_dropped += 1;
            } else {
                if ctrl_snap.is_none() {
                    bucket.missing_control_snap += 1;
                } else if off_bag_at_control {
                    bucket.receiver_off_bag_at_control += 1;
                } else if rec_speed_at_control.is_some_and(|s| s <= BAG_SET_MPS) {
                    bucket.receiver_set_at_control += 1;
                } else {
                    bucket.receiver_moving_at_control += 1;
                }
                match post_ctrl {
                    Some(pc) if pc.retired_before_choice => bucket.retired_before_choice += 1,
                    Some(pc) if !pc.trace_observed => bucket.post_ctrl_unknown += 1,
                    Some(pc) if pc.abandoned_to_jog_in => {
                        bucket.abandoned_to_jog_in += 1;
                        if off_bag_at_control {
                            bucket.abandoned_off_bag_to_jog_in += 1;
                        }
                    }
                    Some(pc) if pc.temp_jog_then_return => {
                        bucket.temp_jog_then_return += 1;
                    }
                    _ => {}
                }
            }
            if pulled_off {
                bucket.pulled_off_bag += 1;
                if touch_3b.is_some() {
                    bucket.pulled_and_returned += 1;
                }
            }

            if target_out_at_3b {
                bucket.outs_at_3b += 1;
                match target_out_event {
                    Some((3, OutKind::Force)) => bucket.force_outs_at_3b += 1,
                    Some((3, OutKind::Tag)) => bucket.tag_outs_at_3b += 1,
                    _ => {}
                }
                if target_id == r2_id {
                    bucket.outs_on_r2_at_3b += 1;
                } else if target_id == r1_id {
                    bucket.outs_on_r1_at_3b += 1;
                }
                if total_outs_on_play >= 2 {
                    bucket.dp += 1;
                }
            } else if rec_control.is_some() {
                bucket.late += 1;
            }
            if r2_scored {
                bucket.r2_scored += 1;
            }

            let actual_margin = match (target_touch_3, touch_3b) {
                (Some(tr), Some(tf)) => Some(tr - tf),
                _ => target_out_call
                    .filter(|cl| cl.base == 3)
                    .map(|cl| cl.margin_s),
            };
            if let Some(m) = actual_margin
                && m.is_finite()
            {
                bucket.actual_margins.push(m);
            }

            let tag_str = format!(
                "seed {} play {} ({} {}, {} out): {}->{} [{} target={}] est_margin={:+.3}s, rec_dist_rel={:?}, rec_dist_ctrl={:?}, rec_spd_ctrl={:?}, v_to3={:?}, pulled={}, post={:?}, raw_post={:?}, ctrl={:?}, touch3={:?}, target_touch3={:?}, target_out={:?}, r2_out={:?}, lf_backup={}",
                seed,
                step.play,
                half_str(half),
                inning,
                step.outs_before,
                thrower_pos,
                receiver_pos,
                feed_category.as_str(),
                target_label,
                est_margin.unwrap_or(f64::NAN),
                rec_dist_at_release.map(|d| format!("{d:.2}m")),
                rec_dist_at_control.map(|d| format!("{d:.3}m")),
                rec_speed_at_control.map(|s| format!("{s:.2}m/s")),
                rec_vel_toward_3b_at_control.map(|v| format!("{v:+.2}m/s")),
                pulled_off,
                post_ctrl.and_then(|pc| pc.first_action),
                post_ctrl.and_then(|pc| pc.raw_first_action),
                rec_control.map(|(t, _)| format!("{t:.3}s")),
                touch_3b.map(|t| format!("{t:.3}s")),
                target_touch_3.map(|t| format!("{t:.3}s")),
                target_out_event,
                r2_out_event,
                lf_backed_up,
            );
            if feed_category == FeedCategory::GenuineInfieldForce
                && target_out_at_3b
                && matches!(thrower_pos, "SS" | "P")
                && !pulled_off
            {
                push_example(&mut stats.examples, "clean_feed_force", tag_str.clone());
            }
            if feed_category == FeedCategory::GenuineInfieldForce
                && !target_out_at_3b
                && rec_control.is_some()
            {
                push_example(&mut stats.examples, "late_feed_3b", tag_str.clone());
            }
            if feed_category == FeedCategory::GenuineInfieldForce
                && (pulled_off || rec_control.is_none() || lf_backed_up)
            {
                push_example(
                    &mut stats.examples,
                    "wild_or_pulled_feed_3b",
                    tag_str.clone(),
                );
            }

            group_detail = json!({
                "feed_category": feed_category.as_str(),
                "thrower_pos": thrower_pos,
                "target_runner_id": target_id,
                "target_runner_role": target_label,
                "planned_receiver_pos": planned_receiver.map(|id| pos_label(fielder_pos_num(id))),
                "actual_receiver_pos": receiver_pos,
                "est_margin_s": est_margin,
                "est_receiver_at_s": opt.and_then(|o| o.receiver_at),
                "est_direct_at_s": opt.and_then(|o| o.direct_at),
                "est_p_out": opt.and_then(|o| o.p_out),
                "est_second_out_p": opt.and_then(|o| o.second_out_p),
                "release_s": t_release,
                "rec_dist_at_release_m": rec_dist_at_release,
                "rec_speed_at_release_mps": rec_speed_at_release,
                "control_s": rec_control.map(|(t, _)| t),
                "control_source": if ctrl_snap.is_some() { "pre_move_control_snap" } else { "none_or_missing" },
                "rec_pos_at_control_m": rec_pos_at_control.map(|p| p.to_array()),
                "ball_pos_at_control_m": ball_pos_at_control.map(|p| p.to_array()),
                "rec_dist_at_control_m": rec_dist_at_control,
                "rec_speed_at_control_mps": rec_speed_at_control,
                "rec_vel_toward_3b_at_control_mps": rec_vel_toward_3b_at_control,
                "pulled_off_bag": pulled_off,
                "target_tag_gate": target_tag_gate.map(|g| json!({
                    "runner": g.runner,
                    "on_base": g.on_base,
                    "catch_to_tag_s": g.catch_to_tag_s,
                    "tag_s": g.tag_s,
                    "tag_ready_at_s": g.tag_ready_at,
                    "tag_reach_m": g.tag_reach_m,
                    "tag_dist_m": g.tag_dist_m,
                })),
                "post_control_bounds": json!({
                    "target_out_at_s": post_ctrl_bounds.target_out_at,
                    "target_touch_at_s": post_ctrl_bounds.target_touch_at,
                    "receiver_release_at_s": post_ctrl_bounds.receiver_release_at,
                }),
                "post_control": post_ctrl.map(|pc| json!({
                    "trace_observed": pc.trace_observed,
                    "first_action": pc.first_action,
                    "raw_first_action": pc.raw_first_action,
                    "retired_before_choice": pc.retired_before_choice,
                    "abandoned_to_jog_in": pc.abandoned_to_jog_in,
                    "temp_jog_then_return": pc.temp_jog_then_return,
                    "jog_in_at_s": pc.jog_in_at,
                    "carry_to_3b": pc.carry_to_3b,
                    "threw_base": pc.threw_base,
                    "rejected_3b_carry_margin_s": pc.rejected_3b_carry.map(|x| x.0),
                    "rejected_3b_carry_p_out": pc.rejected_3b_carry.and_then(|x| x.1),
                })),
                "touch_3b_s": touch_3b,
                "target_touch_3b_s": target_touch_3,
                "target_out_at_3b": target_out_at_3b,
                "target_out_event": target_out_event.map(|(b, k)| json!({"base": b, "kind": format!("{k:?}")})),
                "r2_out_event": r2_out_event.map(|(b, k)| json!({"base": b, "kind": format!("{k:?}")})),
                "lf_backed_up": lf_backed_up,
                "first_secure_s": t_sec,
            });
        }
        "group3_elsewhere" => {
            let (t_sec, fid, gather_pos) = first_secure.unwrap();
            let fielder_pos = pos_label(fielder_pos_num(fid));
            let dest_label = match first_any_choice {
                Some(c) if c.action == "return" => "return".to_string(),
                Some(c) if c.action == "jog_in" => "no_play_jog_in".to_string(),
                Some(c) if is_no_play_action(c.action) => format!("no_play_{}", c.action),
                Some(c) => format!("{}:{}B", c.action, c.base),
                None => {
                    // Check if instant bag touch at another base or jog-in with no playable play
                    let inst = step.facts.iter().find_map(|f| match *f {
                        Input::BaseTouched {
                            t,
                            agent,
                            base,
                            holding_ball: true,
                        } if agent == fid && t >= t_sec - 1e-9 && t <= t_sec + 0.05 => Some(base),
                        _ => None,
                    });
                    if let Some(b) = inst {
                        format!("instant_touch:{b}B")
                    } else {
                        stats.elsewhere_3b_no_choice_logged += 1;
                        "no_play_jog_in".to_string()
                    }
                }
            };
            *stats
                .elsewhere_by_fielder_dest
                .entry(format!("{fielder_pos} -> {dest_label}"))
                .or_default() += 1;

            let mut opt3_best: Option<&OptionEstimate> = None;
            let mut rejection_reason: Option<ThirdRejectionReason> = None;
            let mut not_eval_reason: Option<String> = None;

            if let Some(c) = first_any_choice {
                opt3_best = best_third_option(&c.options);

                if let Some(o3) = opt3_best {
                    stats.elsewhere_3b_evaluated += 1;
                    let m3 = o3.runner_at - o3.ball_at;
                    stats.elsewhere_3b_eval_margins.push(m3);
                    if m3 >= 0.0 {
                        stats.elsewhere_3b_eval_positive_margin += 1;
                    } else {
                        stats.elsewhere_3b_eval_negative_margin += 1;
                    }
                    let sel = chosen_option(c);
                    let reason = classify_third_rejection(o3, sel);
                    rejection_reason = Some(reason);
                    match reason {
                        ThirdRejectionReason::MissingEstimate => {
                            stats.elsewhere_3b_eval_missing_estimate += 1;
                        }
                        ThirdRejectionReason::BelowGate => {
                            stats.elsewhere_3b_eval_below_gate += 1;
                        }
                        ThirdRejectionReason::LostToDoublePlay => {
                            stats.elsewhere_3b_eval_lost_to_dp += 1;
                        }
                        ThirdRejectionReason::LostToHigherValue => {
                            stats.elsewhere_3b_eval_lost_to_higher_value += 1;
                        }
                    }

                    // Candidate "decision to go elsewhere" when 3B/SS/P actually evaluated 3rd!
                    if matches!(fielder_pos, "3B" | "SS" | "P") {
                        let fmt_opt = |x: Option<f64>, d: usize| {
                            x.filter(|v| v.is_finite())
                                .map(|v| format!("{v:.d$}"))
                                .unwrap_or_else(|| "unknown".into())
                        };
                        let sel_desc = sel.map(|s| {
                            format!(
                                "{}:{}B(m={:+.3}s,val={},p2={:?})",
                                s.kind,
                                s.base,
                                s.runner_at - s.ball_at,
                                fmt_opt(s.value, 3),
                                s.second_out_p.map(|p| format!("{p:.2}"))
                            )
                        });
                        let tag_str = format!(
                            "seed {} play {} ({} {}, {} out): {} gathered ({:.1},{:.1}) dist3B={:.2}m chose {} | 3B_opt={}:3B(m={:+.3}s,p={},val={},rcv={:?},rcv_at={:?})",
                            seed,
                            step.play,
                            half_str(half),
                            inning,
                            step.outs_before,
                            fielder_pos,
                            gather_pos.x,
                            gather_pos.y,
                            horiz_dist(gather_pos, bag3),
                            sel_desc.unwrap_or_else(|| dest_label.clone()),
                            o3.kind,
                            m3,
                            fmt_opt(o3.p_out, 2),
                            fmt_opt(o3.value, 3),
                            o3.receiver.map(|id| pos_label(fielder_pos_num(id))),
                            o3.receiver_at.map(|t| format!("{t:.2}s")),
                        );
                        if fielder_pos == "3B" && c.base == 1 {
                            push_example(
                                &mut stats.examples,
                                "3b_goes_to_1b_instead",
                                tag_str.clone(),
                            );
                        }
                        if fielder_pos == "3B" && c.base == 2 {
                            push_example(
                                &mut stats.examples,
                                "3b_goes_to_2b_instead",
                                tag_str.clone(),
                            );
                        }
                        if matches!(fielder_pos, "SS" | "P") && (c.base == 2 || c.base == 1) {
                            push_example(&mut stats.examples, "ss_p_goes_elsewhere", tag_str);
                        }
                    }
                } else {
                    stats.elsewhere_3b_not_evaluated += 1;
                    let r2_view = c.runners.iter().find(|r| r.id == r2_id);
                    let reason = match r2_view {
                        None => "r2_not_in_runners_view".to_string(),
                        Some(rv) if rv.out => "r2_already_out".to_string(),
                        Some(rv) if rv.scored => "r2_already_scored".to_string(),
                        Some(rv) if rv.goal != 3 => format!(
                            "r2_visible_target_is_{}_(s={:.1}m,v={:.2},intended={})",
                            rv.goal, rv.s, rv.speed, rv.intended_goal
                        ),
                        Some(_) => "other_absent".to_string(),
                    };
                    let bucket = match r2_view {
                        None => "r2_missing",
                        Some(rv) if rv.out => "r2_already_out",
                        Some(rv) if rv.scored => "r2_already_scored",
                        Some(rv) if rv.goal == 0 => "r2_visible_target_none_or_0",
                        Some(rv) if rv.goal == 2 => "r2_stopped_or_back_on_2b",
                        Some(rv)
                            if rv.goal == 3
                                && (rv.s - 3.0 * 27.432).abs() < 1.0
                                && rv.speed < 0.25 =>
                        {
                            "r2_already_stopped_on_3b"
                        }
                        Some(rv) if rv.goal == 3 => "r2_goal3_absent_e_g_rundown_or_past",
                        Some(rv) if rv.goal == 4 => "r2_already_headed_home",
                        Some(_) => "other",
                    };
                    *stats
                        .elsewhere_3b_not_evaluated_reasons
                        .entry(bucket.to_string())
                        .or_default() += 1;
                    not_eval_reason = Some(reason);
                }
            } else {
                stats.elsewhere_3b_not_evaluated += 1;
                *stats
                    .elsewhere_3b_not_evaluated_reasons
                    .entry(format!("no_choice_trace:{dest_label}"))
                    .or_default() += 1;
                not_eval_reason = Some(format!("no_choice_trace:{dest_label}"));
            }

            group_detail = json!({
                "fielder_pos": fielder_pos,
                "chosen_dest": dest_label,
                "gather_dist_to_3b_m": horiz_dist(gather_pos, bag3),
                "third_evaluated": opt3_best.is_some(),
                "third_best_option": opt3_best.map(option_to_json),
                "third_rejection_reason": rejection_reason.map(|r| r.as_str()),
                "third_not_evaluated_reason": not_eval_reason,
                "chosen_option": first_choice.and_then(chosen_option).map(option_to_json),
            });
        }
        _ => {}
    }

    if inspect_print {
        print_inspect_report(
            seed,
            inning,
            half,
            step,
            choices,
            game,
            group,
            &group_detail,
            r1_id,
            r2_id,
        );
    }

    // Build full per-play JSON record with explicit provenance separation.
    json!({
        "seed": seed,
        "inning": inning,
        "half": half_str(half),
        "pitch": step.play,
        "outs_before": step.outs_before,
        "bunt": bunt,
        "batted": {
            "t_contact_s": t_contact,
            "exit_mph": ev_mph,
            "launch_deg": launch_deg,
            "spray_deg": spray_deg,
        },
        "players": {
            "batter": {"id": batter_id, "name": player_name(game, batter_id)},
            "r1": {"id": r1_id, "name": player_name(game, r1_id)},
            "r2": {"id": r2_id, "name": player_name(game, r2_id)},
            "3B": {"id": id_3b, "name": player_name(game, id_3b), "start_m": standing_pos(step, id_3b).map(|p| p.to_array())},
            "SS": {"id": id_ss, "name": player_name(game, id_ss), "start_m": standing_pos(step, id_ss).map(|p| p.to_array())},
            "P": {"id": id_p, "name": player_name(game, id_p), "start_m": standing_pos(step, id_p).map(|p| p.to_array())},
            "LF": {"id": id_lf, "name": player_name(game, id_lf), "start_m": standing_pos(step, id_lf).map(|p| p.to_array())},
        },
        "group": group,
        "gather": first_secure.map(|(t, f, p)| json!({
            "t_s": t,
            "fielder_id": f,
            "fielder_pos": pos_label(fielder_pos_num(f)),
            "fielder_name": player_name(game, f),
            "pos_m": p.to_array(),
            "dist_to_3b_m": horiz_dist(p, bag3),
            "pre_secure_touches": pre_secure_fielder_touches.len(),
            "provenance": "Input::GloveSecured (world distance reach + Gaussian glove roll; no skeletal pocket/25ms closure on main)",
        })),
        "first_decision": first_choice.map(|c| json!({
            "t_s": c.t,
            "until_s": c.until,
            "ticks": c.ticks,
            "holder_id": c.holder,
            "holder_pos": pos_label(fielder_pos_num(c.holder)),
            "action": c.action,
            "base": c.base,
            "through": c.through,
            "selected_option": c.selected_option,
            "runners_seen_vs_audit": c.runners.iter().map(|r| json!({
                "id": r.id,
                "start": r.start,
                "s_m": r.s,
                "speed_mps": r.speed,
                "holder_visible_target": r.goal,
                "audit_runner_intended_goal": r.intended_goal,
                "out": r.out,
                "scored": r.scored,
            })).collect::<Vec<_>>(),
            "options": c.options.iter().map(option_to_json).collect::<Vec<_>>(),
            "provenance": "choice_trace (player's internal estimate; audit_runner_intended_goal is not visible to holder)",
        })),
        "group_detail": group_detail,
        "facts_timeline": {
            "releases": releases.iter().map(|(t, f, k)| json!({"t_s": t, "fielder": f, "pos": pos_label(fielder_pos_num(*f)), "kind": format!("{k:?}")})).collect::<Vec<_>>(),
            "secures": secures.iter().map(|(t, f, p)| json!({"t_s": t, "fielder": f, "pos": pos_label(fielder_pos_num(*f)), "pos_m": p.to_array()})).collect::<Vec<_>>(),
            "fielder_base3_touches": fielder_touches_3.iter().map(|(t, f)| json!({"t_s": t, "fielder": f, "pos": pos_label(fielder_pos_num(*f)), "provenance": "live.rs BAG_TOUCH_M=0.6m center-distance check; cleat position unknown"})).collect::<Vec<_>>(),
            "r2_base3_touch_s": r2_touch_3,
            "r2_base3_touch_provenance": "live.rs 1D path progress s >= 3*27.432m; foot/hand contact geometry unknown",
            "tags_on_r2": tags_on_r2.iter().map(|(t, f, hb)| json!({"t_s": t, "fielder": f, "pos": pos_label(fielder_pos_num(*f)), "holding_ball": hb, "provenance": "live.rs tag_reach_m=1.2m center-distance check after catch_to_tag_s"})).collect::<Vec<_>>(),
            "trailing_runner_first_out": trailing_out_t.map(|(t, r, b)| json!({"t_s": t, "runner": r, "base": b})),
            "force_removed_before_3b_play": force_removed_before_3b,
        },
        "ruling": {
            "r2_out": r2_out_event.map(|(b, k)| json!({"base": b, "kind": format!("{k:?}")})),
            "r2_out_call": r2_out_call.map(|c| json!({"t_out_s": c.t_out, "base": c.base, "margin_s": c.margin_s, "runner_at_m": c.at.to_array()})),
            "r2_scored": r2_scored,
            "total_outs_on_play": total_outs_on_play,
            "scorer_ruling": step.scorer_ruling.as_ref().map(|r| format!("{r:?}")),
            "play_label": step.viz.label,
            "credits": step.credits.as_ref().map(|cr| format!("{cr:?}")),
        },
        "unknowns_on_main": [
            "cleat_positions_and_which_foot_touched_bag",
            "glove_pocket_3d_pose_and_25ms_closure",
            "fielder_torso_vs_runner_slide_lane_clearance",
            "fielder_sightline_to_runner_from_second",
            "hip_to_bag_offset_at_touch",
        ],
    })
}

#[allow(clippy::too_many_arguments)]
fn print_inspect_report(
    seed: u64,
    inning: u8,
    half: Half,
    step: &PitchStep,
    choices: &[Choice],
    game: &Game,
    group: &str,
    group_detail: &Value,
    r1_id: u16,
    r2_id: u16,
) {
    let bag3 = base_pos(3);
    println!("================================================================");
    println!(
        "INSPECT seed={} play={} | {} inning {}, {} out | group={}",
        seed,
        step.play,
        half_str(half),
        inning,
        step.outs_before,
        group
    );
    if let Some((ev, la, sp)) = step.record.batted {
        println!(
            "  Batted ball: EV={:.1} mph, LA={:.1} deg, spray={:+.1} deg, t_contact={:?}",
            ev * 2.236936292,
            la.to_degrees(),
            sp.to_degrees(),
            step.record.contact_state.map(|(t, _)| format!("{t:.3}s"))
        );
    }
    println!(
        "  Runners at delivery: 1B={} ({:?}), 2B={} ({:?}), Batter={} ({:?})",
        r1_id,
        player_name(game, r1_id),
        r2_id,
        player_name(game, r2_id),
        step.batter,
        player_name(game, step.batter)
    );
    let fside = 1 - (step.batter >> 8);
    for pos in [1u8, 2, 3, 4, 5, 6, 7] {
        let id = (fside << 8) | 0x80 | pos as u16;
        if let Some(p) = standing_pos(step, id) {
            println!(
                "  Start {:2} ({:?}): ({:+.2}, {:+.2}) dist_to_3B={:.2}m",
                pos_label(pos),
                player_name(game, id),
                p.x,
                p.y,
                horiz_dist(p, bag3)
            );
        }
    }
    println!(
        "  Group detail: {}",
        serde_json::to_string_pretty(group_detail).unwrap()
    );
    println!("  --- Discrete Facts sent to bb_rules ---");
    for f in &step.facts {
        match *f {
            Input::BatContact { t } => println!("    t={t:.3}s BatContact"),
            Input::BuntOffered { t } => println!("    t={t:.3}s BuntOffered"),
            Input::BallTouched { t, what } => println!("    t={t:.3}s BallTouched({what:?})"),
            Input::BallPassedBase { t, fair } => {
                println!("    t={t:.3}s BallPassedBase(fair={fair})")
            }
            Input::GloveSecured { t, fielder, x, y } => {
                let d3 = (x - bag3.x).hypot(y - bag3.y);
                let vel = actor_track(step, fielder).and_then(|tr| actor_vel_before(tr, t));
                println!(
                    "    t={t:.3}s GloveSecured {} ({:?}) at ({x:+.2},{y:+.2}) dist3B={d3:.2}m vel={:?}",
                    pos_label(fielder_pos_num(fielder)),
                    player_name(game, fielder),
                    vel.map(|v| (v.x, v.y, v.norm()))
                );
            }
            Input::BallReleasedFromGlove {
                t, fielder, kind, ..
            } => println!(
                "    t={t:.3}s BallReleasedFromGlove {} ({kind:?})",
                pos_label(fielder_pos_num(fielder))
            ),
            Input::BaseTouched {
                t,
                agent,
                base,
                holding_ball,
            } => {
                let who = if (agent & 0x80) != 0 {
                    format!("F:{}", pos_label(fielder_pos_num(agent)))
                } else if agent == r2_id {
                    "R2".to_string()
                } else if agent == r1_id {
                    "R1".to_string()
                } else if agent == step.batter {
                    "BR".to_string()
                } else {
                    format!("A:{agent}")
                };
                let pos_now = actor_track(step, agent).and_then(|tr| actor_pos_at(tr, t));
                let dist_bag = pos_now.map(|p| horiz_dist(p, base_pos(base)));
                println!(
                    "    t={t:.3}s BaseTouched {who} base={base} holding_ball={holding_ball} track_dist_to_bag={:?}",
                    dist_bag.map(|d| format!("{d:.3}m"))
                );
            }
            Input::TagContact {
                t,
                fielder,
                runner,
                holding_ball,
            } => println!(
                "    t={t:.3}s TagContact {} on runner={runner} holding_ball={holding_ball}",
                pos_label(fielder_pos_num(fielder))
            ),
            _ => {}
        }
    }
    println!("  --- Choice Trace ---");
    for c in choices {
        println!(
            "    t={:.3}..{:.3}s ({} ticks) holder={} action={} base={} through={} sel={:?}",
            c.t,
            c.until,
            c.ticks,
            pos_label(fielder_pos_num(c.holder)),
            c.action,
            c.base,
            c.through,
            c.selected_option
        );
        for r in &c.runners {
            println!(
                "      runner {} start={} s={:.2}m v={:.2}m/s seen_goal={} audit_intended={} out={} scored={}",
                r.id, r.start, r.s, r.speed, r.goal, r.intended_goal, r.out, r.scored
            );
        }
        let fmt_opt = |x: Option<f64>, d: usize| {
            x.filter(|v| v.is_finite())
                .map(|v| format!("{v:.d$}"))
                .unwrap_or_else(|| "unknown".into())
        };
        for (i, o) in c.options.iter().enumerate() {
            println!(
                "      opt[{i}] {} base={} force={} runner={} margin={:+.3}s (r_at={:.3}, b_at={:.3}) rcv={:?} rcv_at={:?} p={} w={} val={} p2={:?}",
                o.kind,
                o.base,
                o.force,
                o.runner,
                o.runner_at - o.ball_at,
                o.runner_at,
                o.ball_at,
                o.receiver.map(|id| pos_label(fielder_pos_num(id))),
                o.receiver_at.map(|t| format!("{t:.3}")),
                fmt_opt(o.p_out, 3),
                fmt_opt(o.weight, 2),
                fmt_opt(o.value, 3),
                o.second_out_p.map(|p| format!("{p:.3}"))
            );
        }
    }
    println!("  --- Rules Events & Calls ---");
    for e in &step.rules_events {
        if !matches!(
            e,
            Event::PitchResult { .. } | Event::PlateAppearanceStarted { .. }
        ) {
            println!("    event: {e:?}");
        }
    }
    for call in &step.calls {
        println!(
            "    call: t_out={:.3}s runner={} base={} margin={:.3}s at=({:+.2},{:+.2})",
            call.t_out, call.runner, call.base, call.margin_s, call.at.x, call.at.y
        );
    }
    if let Some(slides) = (!step.viz.runner_slides.is_empty()).then_some(&step.viz.runner_slides) {
        println!("  --- Runner Slides ---");
        for sl in slides {
            println!("    slide: {sl:?}");
        }
    }
    if group == "group2_feed_3b"
        && let Some(t_ctrl) = group_detail["control_s"].as_f64()
        && let Some(rec_label) = group_detail["actual_receiver_pos"].as_str()
    {
        let fside = 1 - (step.batter >> 8);
        let rec_pos_num = match rec_label {
            "P" => Some(1u8),
            "C" => Some(2),
            "1B" => Some(3),
            "2B" => Some(4),
            "3B" => Some(5),
            "SS" => Some(6),
            "LF" => Some(7),
            "CF" => Some(8),
            "RF" => Some(9),
            _ => None,
        };
        if let Some(pnum) = rec_pos_num {
            let rec_id = (fside << 8) | 0x80 | pnum as u16;
            let mound = home_positions()[0];
            let r2_touch_3 = step.facts.iter().find_map(|f| match *f {
                Input::BaseTouched {
                    t,
                    agent,
                    base: 3,
                    holding_ball: false,
                } if agent == r2_id => Some(t),
                _ => None,
            });
            let end_t = r2_touch_3.map_or(t_ctrl + 0.6, |tr| tr + 0.12);
            if let Some(trk) = actor_track(step, rec_id) {
                println!(
                    "  --- Receiver ({rec_label}) Track Around Control (t={:.3}s..{:.3}s; mound=({:+.2},{:+.2})) ---",
                    t_ctrl - 0.05,
                    end_t,
                    mound.x,
                    mound.y
                );
                for w in trk.windows(2) {
                    let (t0, p0) = w[0];
                    let (t1, p1) = w[1];
                    if t1 < t_ctrl - 0.05 || t0 > end_t {
                        continue;
                    }
                    let dt = (t1 - t0).max(1e-9);
                    let v = Vec3::new((p1.x - p0.x) / dt, (p1.y - p0.y) / dt, 0.0);
                    let spd = v.norm();
                    let d3 = horiz_dist(p1, bag3);
                    let to3 = Vec3::new(bag3.x - p1.x, bag3.y - p1.y, 0.0);
                    let v_to3 = if to3.norm() > 1e-6 {
                        v.dot(to3 * (1.0 / to3.norm()))
                    } else {
                        0.0
                    };
                    let to_mound = Vec3::new(mound.x - p1.x, mound.y - p1.y, 0.0);
                    let cos_mound = if spd > 0.1 && to_mound.norm() > 1e-6 {
                        v.dot(to_mound) / (spd * to_mound.norm())
                    } else {
                        0.0
                    };
                    println!(
                        "    t={t1:.3}s pos=({:+.2},{:+.2}) d3B={d3:.3}m spd={spd:.2}m/s v_to3={v_to3:+.2}m/s cos_mound={cos_mound:+.2}",
                        p1.x, p1.y
                    );
                }
            }
        }
    }
    println!("================================================================");
}

fn print_feed_bucket(title: &str, b: &mut FeedBucketStats) {
    println!("  [{title}] Total: {}", b.total);
    if b.total == 0 {
        return;
    }
    println!("    By thrower:          {:?}", b.by_thrower);
    println!("    By receiver (at bag): {:?}", b.by_receiver);
    println!(
        "    Targeted runner:     R2={}, R1={}, other={}",
        b.targets_r2, b.targets_r1, b.targets_other
    );
    println!(
        "    Outcomes (targeted runner): outs_at_3B={} (force={}, tag={}; on_R2={}, on_R1={}), late={}, missed/dropped={}, planned_never_got_ball={}, DPs={}, LF_backed_up={}, R2_scored={}",
        b.outs_at_3b,
        b.force_outs_at_3b,
        b.tag_outs_at_3b,
        b.outs_on_r2_at_3b,
        b.outs_on_r1_at_3b,
        b.late,
        b.missed_or_dropped,
        b.planned_never_got_ball,
        b.dp,
        b.lf_backed_up,
        b.r2_scored
    );
    println!(
        "    Receiver at control (pre-move snap): set_on_bag={}, moving_on_bag={}, off_bag={}, missing_snap={}; pulled_off_bag={} (returned={}); abandoned_to_jog_in={} (off_bag={}), temp_jog_then_return={}, retired_before_choice={}, post_ctrl_unknown={}",
        b.receiver_set_at_control,
        b.receiver_moving_at_control,
        b.receiver_off_bag_at_control,
        b.missing_control_snap,
        b.pulled_off_bag,
        b.pulled_and_returned,
        b.abandoned_to_jog_in,
        b.abandoned_off_bag_to_jog_in,
        b.temp_jog_then_return,
        b.retired_before_choice,
        b.post_ctrl_unknown
    );
    if let Some((min, q25, med, q75, max)) = quantiles(&mut b.est_margins) {
        println!(
            "    Thrower est. margin (s, n={}): min={min:+.3}, p25={q25:+.3}, med={med:+.3}, p75={q75:+.3}, max={max:+.3}",
            b.est_margins.len()
        );
    }
    if let Some((min, q25, med, q75, max)) = quantiles(&mut b.actual_margins) {
        println!(
            "    Actual margin (s, n={}):       min={min:+.3}, p25={q25:+.3}, med={med:+.3}, p75={q75:+.3}, max={max:+.3}",
            b.actual_margins.len()
        );
    }
}

fn print_summary(args: &Args, stats: &mut StudyStats, verified_games: u64) {
    let ex = &stats.exclusions;
    println!("=== Third-Base Force Study Summary ===");
    let seed_label = match args.cli_seed_label {
        Some(cs) => format!(
            "cli --seed {cs} -> game seeds {}..{}",
            args.first_seed,
            args.first_seed + args.games
        ),
        None => format!(
            "literal seeds {}..{}",
            args.first_seed,
            args.first_seed + args.games
        ),
    };
    println!(
        "Mode: {:?} | Games: {} ({seed_label}) | Verified parity: {}/{}",
        args.mode,
        args.games,
        verified_games,
        if args.verify { args.games } else { 0 }
    );
    println!("\n1. Eligibility & Exclusions");
    println!("  Total pitches:                      {}", ex.total_pitches);
    println!(
        "  Excl. no batted ball:               {}",
        ex.no_batted_ball
    );
    println!("  Excl. foul balls:                   {}", ex.foul_ball);
    println!("  Excl. infield fly:                  {}", ex.infield_fly);
    println!(
        "  Excl. caught air out:               {}",
        ex.caught_air_out
    );
    println!(
        "  Excl. HR/GRD before ground:         {}",
        ex.dead_before_ground
    );
    println!(
        "  Excl. never grounded before secure: {}",
        ex.never_grounded_before_secure
    );
    println!(
        "  Excl. fair grounded launch >= 10°:  {}",
        ex.fair_grounded_launch_ge_10
    );
    let total_fgb: u64 = ex.fair_grounders_by_bases.values().sum();
    println!("  Fair ground balls (launch < 10°):   {}", total_fgb);
    for (k, v) in &ex.fair_grounders_by_bases {
        println!("    base state {:<10} {:>6}", k, v);
    }
    println!(
        "  Eligible cohort (1B & 2B, no 3B):   {} (swings: {}, bunts: {})",
        ex.eligible_1b_2b_total, ex.eligible_1b_2b_swing, ex.eligible_1b_2b_bunt
    );
    println!(
        "    By outs at delivery: 0 out={}, 1 out={}, 2 out={}",
        ex.eligible_1b_2b_by_outs[0], ex.eligible_1b_2b_by_outs[1], ex.eligible_1b_2b_by_outs[2]
    );
    println!(
        "    First secured by: infield(1-6)={}, outfield(7-9)={}, none={}",
        ex.eligible_1b_2b_infield_first,
        ex.eligible_1b_2b_outfield_first,
        ex.eligible_1b_2b_no_secure
    );

    println!("\n2. Breakdown by Initial Defense Group");
    let denom = ex.eligible_1b_2b_total.max(1) as f64;
    for (k, v) in &stats.group_counts {
        println!("  {:<22} {:>5} ({:5.1}%)", k, v, 100.0 * *v as f64 / denom);
    }
    println!(
        "  Changed decision after catch (first holder): {}",
        stats.changed_decision_after_catch
    );

    println!("\n3. Group 1 — 3B Fields and Carries to Third");
    println!(
        "  Total: {} (from choice_trace: {}, instant on-bag touch: {})",
        stats.carry_3b_total, stats.carry_3b_from_choice, stats.carry_3b_instant_on_bag
    );
    println!(
        "  Outcomes: force outs={}, late={}, abandoned={}; DPs: 5-3={}, 5-4-3/other={}",
        stats.carry_3b_force_outs,
        stats.carry_3b_late,
        stats.carry_3b_abandoned,
        stats.carry_3b_dp_5_3,
        stats.carry_3b_dp_5_4_3
    );
    println!(
        "  Momentum at gather: toward_3B={}, away_must_reverse={}, stationary/lateral={}, crossed_bag={}",
        stats.carry_3b_momentum_toward,
        stats.carry_3b_momentum_away,
        stats.carry_3b_momentum_stationary,
        stats.carry_3b_crossed_bag
    );
    if let Some((min, q25, med, q75, max)) = quantiles(&mut stats.carry_3b_gather_dists) {
        println!(
            "  Gather distance to 3B (m): min={min:.2}, p25={q25:.2}, med={med:.2}, p75={q75:.2}, max={max:.2}"
        );
    }
    if let Some((min, q25, med, q75, max)) = quantiles(&mut stats.carry_3b_est_margins) {
        println!(
            "  Holder estimated margin (s, n={}): min={min:+.3}, p25={q25:+.3}, med={med:+.3}, p75={q75:+.3}, max={max:+.3}",
            stats.carry_3b_est_margins.len()
        );
    }
    if let Some((min, q25, med, q75, max)) = quantiles(&mut stats.carry_3b_actual_margins) {
        println!(
            "  Actual margin (s, n={}):           min={min:+.3}, p25={q25:+.3}, med={med:+.3}, p75={q75:+.3}, max={max:+.3}",
            stats.carry_3b_actual_margins.len()
        );
    }

    println!("\n4. Group 2 — Teammate Throws to Third (Separated by Force vs. Non-Force)");
    let feed_total =
        stats.feed_force.total + stats.feed_non_force_infield.total + stats.feed_outfield.total;
    println!(
        "  Group 2 total: {} (genuine infield force={}, non-force infield={}, outfield={})",
        feed_total,
        stats.feed_force.total,
        stats.feed_non_force_infield.total,
        stats.feed_outfield.total
    );
    print_feed_bucket(
        "4a. Genuine Infield Force Feeds to 3B",
        &mut stats.feed_force,
    );
    print_feed_bucket(
        "4b. Non-Force Infield Throws to 3B",
        &mut stats.feed_non_force_infield,
    );
    print_feed_bucket("4c. Outfield Throws to 3B", &mut stats.feed_outfield);

    println!("\n5. Group 3 — Defense Goes Elsewhere");
    println!(
        "  Third evaluated in options: {} (margin>=0: {}, margin<0: {}; missing_estimate={}, below_gate={}, lost_to_DP(p2>{:.2})={}, lost_to_higher_value={})",
        stats.elsewhere_3b_evaluated,
        stats.elsewhere_3b_eval_positive_margin,
        stats.elsewhere_3b_eval_negative_margin,
        stats.elsewhere_3b_eval_missing_estimate,
        stats.elsewhere_3b_eval_below_gate,
        DP_SECOND_OUT_MIN_P,
        stats.elsewhere_3b_eval_lost_to_dp,
        stats.elsewhere_3b_eval_lost_to_higher_value
    );
    if let Some((min, q25, med, q75, max)) = quantiles(&mut stats.elsewhere_3b_eval_margins) {
        println!(
            "  Rejected 3B est. margin (s, n={}): min={min:+.3}, p25={q25:+.3}, med={med:+.3}, p75={q75:+.3}, max={max:+.3}",
            stats.elsewhere_3b_eval_margins.len()
        );
    }
    println!(
        "  Third NOT evaluated: {} (no_choice_logged: {})",
        stats.elsewhere_3b_not_evaluated, stats.elsewhere_3b_no_choice_logged
    );
    for (k, v) in &stats.elsewhere_3b_not_evaluated_reasons {
        println!("    not-eval reason {:<32} {:>5}", k, v);
    }
    println!("  By fielder -> destination:");
    for (k, v) in &stats.elsewhere_by_fielder_dest {
        println!("    {:<28} {:>5}", k, v);
    }

    println!(
        "\n5b. MLB-Matched Pitcher First-Throw Comparison (1B & 2B only, < 2 outs, non-bunts, actual P throws)"
    );
    let pm = &stats.pitcher_mlb;
    println!(
        "  Pitcher secured first (eligible): {} (actual throws={}, no-throw/carry/jog-in={})",
        pm.fielded_total, pm.throws_total, pm.no_throw
    );
    let p_den = pm.throws_total.max(1) as f64;
    println!(
        "  Sim pitcher first throws (n={}): 1B={} ({:4.1}%), 2B={} ({:4.1}%), 3B={} ({:4.1}%, force={}), Home={} ({:4.1}%)",
        pm.throws_total,
        pm.throw_to_base[1],
        100.0 * pm.throw_to_base[1] as f64 / p_den,
        pm.throw_to_base[2],
        100.0 * pm.throw_to_base[2] as f64 / p_den,
        pm.throw_to_base[3],
        100.0 * pm.throw_to_base[3] as f64 / p_den,
        pm.force_throw_to_base[3],
        pm.throw_to_base[4],
        100.0 * pm.throw_to_base[4] as f64 / p_den,
    );
    println!("  MLB 2024 Statcast (n=95 throws): 1B=44%, 2B=52%, 3B=4%, Home=0%");

    println!("\n6. Cross-Cutting Events (all eligible 1B & 2B fair grounders)");
    println!(
        "  R2 outcomes: forced_out_3B={}, tagged_out_3B={}, out_other_base=(tag={}, force={}), safe_reached_3B_or_beyond={}, no_retirement_no_3B_touch={}, scored={}",
        stats.r2_forced_out_at_3b,
        stats.r2_tagged_out_at_3b,
        stats.r2_out_other_base_tag,
        stats.r2_out_other_base_force,
        stats.r2_safe_reached_3b_or_beyond,
        stats.r2_no_retirement_no_3b_touch,
        stats.r2_scored_total
    );
    println!(
        "  Force removed before 3B play: {} (step_on_3B_no_out={}, tag_out_at_3B={})",
        stats.force_removed_before_3b_play,
        stats.force_removed_step_on_3b_no_out,
        stats.force_removed_tag_at_3b
    );
    println!(
        "  First fielder events: muff/bobble={}, dive={}, barehand={}",
        stats.first_fielder_muff_or_bobble, stats.first_fielder_dive, stats.first_fielder_barehand
    );

    println!("\n7. Candidate Plays to Inspect / Reopen");
    for (cat, list) in &stats.examples {
        println!("  [{cat}]");
        for line in list {
            println!("    - {line}");
        }
    }
}

impl StudyStats {
    fn merge(&mut self, other: StudyStats) {
        let a = &mut self.exclusions;
        let b = other.exclusions;
        a.total_pitches += b.total_pitches;
        a.no_batted_ball += b.no_batted_ball;
        a.foul_ball += b.foul_ball;
        a.infield_fly += b.infield_fly;
        a.caught_air_out += b.caught_air_out;
        a.dead_before_ground += b.dead_before_ground;
        a.never_grounded_before_secure += b.never_grounded_before_secure;
        a.fair_grounded_launch_ge_10 += b.fair_grounded_launch_ge_10;
        for (k, v) in b.fair_grounders_by_bases {
            *a.fair_grounders_by_bases.entry(k).or_default() += v;
        }
        a.eligible_1b_2b_total += b.eligible_1b_2b_total;
        a.eligible_1b_2b_swing += b.eligible_1b_2b_swing;
        a.eligible_1b_2b_bunt += b.eligible_1b_2b_bunt;
        for i in 0..3 {
            a.eligible_1b_2b_by_outs[i] += b.eligible_1b_2b_by_outs[i];
        }
        a.eligible_1b_2b_infield_first += b.eligible_1b_2b_infield_first;
        a.eligible_1b_2b_outfield_first += b.eligible_1b_2b_outfield_first;
        a.eligible_1b_2b_no_secure += b.eligible_1b_2b_no_secure;

        for (k, v) in other.group_counts {
            *self.group_counts.entry(k).or_default() += v;
        }
        self.changed_decision_after_catch += other.changed_decision_after_catch;
        self.carry_3b_total += other.carry_3b_total;
        self.carry_3b_instant_on_bag += other.carry_3b_instant_on_bag;
        self.carry_3b_from_choice += other.carry_3b_from_choice;
        self.carry_3b_force_outs += other.carry_3b_force_outs;
        self.carry_3b_late += other.carry_3b_late;
        self.carry_3b_abandoned += other.carry_3b_abandoned;
        self.carry_3b_dp_5_3 += other.carry_3b_dp_5_3;
        self.carry_3b_dp_5_4_3 += other.carry_3b_dp_5_4_3;
        self.carry_3b_momentum_away += other.carry_3b_momentum_away;
        self.carry_3b_momentum_toward += other.carry_3b_momentum_toward;
        self.carry_3b_momentum_stationary += other.carry_3b_momentum_stationary;
        self.carry_3b_crossed_bag += other.carry_3b_crossed_bag;
        self.carry_3b_gather_dists
            .extend(other.carry_3b_gather_dists);
        self.carry_3b_est_margins.extend(other.carry_3b_est_margins);
        self.carry_3b_actual_margins
            .extend(other.carry_3b_actual_margins);

        self.feed_force.merge(other.feed_force);
        self.feed_non_force_infield
            .merge(other.feed_non_force_infield);
        self.feed_outfield.merge(other.feed_outfield);
        self.pitcher_mlb.merge(other.pitcher_mlb);

        for (k, v) in other.elsewhere_by_fielder_dest {
            *self.elsewhere_by_fielder_dest.entry(k).or_default() += v;
        }
        self.elsewhere_3b_evaluated += other.elsewhere_3b_evaluated;
        self.elsewhere_3b_not_evaluated += other.elsewhere_3b_not_evaluated;
        for (k, v) in other.elsewhere_3b_not_evaluated_reasons {
            *self
                .elsewhere_3b_not_evaluated_reasons
                .entry(k)
                .or_default() += v;
        }
        self.elsewhere_3b_eval_positive_margin += other.elsewhere_3b_eval_positive_margin;
        self.elsewhere_3b_eval_negative_margin += other.elsewhere_3b_eval_negative_margin;
        self.elsewhere_3b_eval_margins
            .extend(other.elsewhere_3b_eval_margins);
        self.elsewhere_3b_eval_missing_estimate += other.elsewhere_3b_eval_missing_estimate;
        self.elsewhere_3b_eval_lost_to_dp += other.elsewhere_3b_eval_lost_to_dp;
        self.elsewhere_3b_eval_lost_to_higher_value += other.elsewhere_3b_eval_lost_to_higher_value;
        self.elsewhere_3b_eval_below_gate += other.elsewhere_3b_eval_below_gate;
        self.elsewhere_3b_no_choice_logged += other.elsewhere_3b_no_choice_logged;

        self.force_removed_before_3b_play += other.force_removed_before_3b_play;
        self.force_removed_step_on_3b_no_out += other.force_removed_step_on_3b_no_out;
        self.force_removed_tag_at_3b += other.force_removed_tag_at_3b;
        self.first_fielder_muff_or_bobble += other.first_fielder_muff_or_bobble;
        self.first_fielder_dive += other.first_fielder_dive;
        self.first_fielder_barehand += other.first_fielder_barehand;
        self.r2_forced_out_at_3b += other.r2_forced_out_at_3b;
        self.r2_tagged_out_at_3b += other.r2_tagged_out_at_3b;
        self.r2_out_other_base_tag += other.r2_out_other_base_tag;
        self.r2_out_other_base_force += other.r2_out_other_base_force;
        self.r2_safe_reached_3b_or_beyond += other.r2_safe_reached_3b_or_beyond;
        self.r2_no_retirement_no_3b_touch += other.r2_no_retirement_no_3b_touch;
        self.r2_scored_total += other.r2_scored_total;

        for (k, vs) in other.examples {
            for s in vs {
                push_example(&mut self.examples, &k, s);
            }
        }
    }
}

fn run_game_collect(
    seed: u64,
    mode: Mode,
    stats: &mut StudyStats,
    rows: &mut Option<Vec<Value>>,
    inspect_play: Option<u32>,
) -> Result<(Vec<u8>, [u8; 32]), Box<dyn Error>> {
    let mut g = make_game(seed, mode, true)?;
    let mut inning = 1u8;
    let mut half = Half::Top;

    loop {
        let (step, trace) = capture_detailed(|| g.step_pitch());
        let Some(step) = step else { break };

        for e in &step.rules_events {
            if let Event::HalfInningStarted {
                inning: inn,
                half: h,
            } = *e
            {
                inning = inn;
                half = h;
            }
        }

        stats.exclusions.total_pitches += 1;
        if step.batted.is_none() {
            stats.exclusions.no_batted_ball += 1;
            continue;
        }
        let fair = step
            .rules_events
            .iter()
            .any(|e| matches!(e, Event::FairFoulDecided { fair: true }));
        if !fair {
            stats.exclusions.foul_ball += 1;
            continue;
        }
        if step
            .rules_events
            .iter()
            .any(|e| matches!(e, Event::InfieldFly { .. }))
        {
            stats.exclusions.infield_fly += 1;
            continue;
        }
        if step
            .rules_events
            .iter()
            .any(|e| matches!(e, Event::Catch { .. }))
        {
            stats.exclusions.caught_air_out += 1;
            continue;
        }

        let first_ground = step.facts.iter().find_map(|f| match *f {
            Input::BallTouched {
                t,
                what: Touch::Ground { .. },
            } => Some(t),
            _ => None,
        });
        let first_dead_air = step.rules_events.iter().any(|e| {
            matches!(
                e,
                Event::BallDead {
                    reason: DeadBall::HomeRun | DeadBall::GroundRuleDouble
                }
            )
        });
        let first_secure_t = step.facts.iter().find_map(|f| match *f {
            Input::GloveSecured { t, .. } => Some(t),
            _ => None,
        });
        if first_ground.is_none() && first_dead_air {
            stats.exclusions.dead_before_ground += 1;
            continue;
        }
        if first_ground.is_none()
            || first_secure_t.is_some_and(|ts| first_ground.is_some_and(|tg| tg > ts + 1e-6))
        {
            stats.exclusions.never_grounded_before_secure += 1;
            continue;
        }

        let launch_deg = step
            .record
            .batted
            .map(|(_, la, _)| la.to_degrees())
            .unwrap_or(90.0);
        if launch_deg >= GROUND_BALL_MAX_LAUNCH_DEG {
            stats.exclusions.fair_grounded_launch_ge_10 += 1;
            continue;
        }

        let runners = step.viz.delivery.runners;
        let bkey = base_state_key(runners);
        *stats
            .exclusions
            .fair_grounders_by_bases
            .entry(bkey)
            .or_default() += 1;

        if bkey != "1B_2B" {
            continue;
        }

        stats.exclusions.eligible_1b_2b_total += 1;
        let bunt = step
            .facts
            .iter()
            .any(|f| matches!(f, Input::BuntOffered { .. }));
        if bunt {
            stats.exclusions.eligible_1b_2b_bunt += 1;
        } else {
            stats.exclusions.eligible_1b_2b_swing += 1;
        }
        if (step.outs_before as usize) < 3 {
            stats.exclusions.eligible_1b_2b_by_outs[step.outs_before as usize] += 1;
        }

        let do_inspect = inspect_play == Some(step.play);
        let row = analyze_eligible(
            seed, inning, half, &step, &trace, &g, bunt, stats, do_inspect,
        );
        if let Some(buf) = rows.as_mut() {
            buf.push(row);
        }
    }

    let res = g.finish();
    Ok((res.log, res.digest))
}

fn main() -> Result<(), Box<dyn Error>> {
    let args = parse_args()?;

    if let Some((seed, play)) = args.inspect {
        let mut stats = StudyStats::default();
        let mut rows = None;
        let _ = run_game_collect(seed, args.mode, &mut stats, &mut rows, Some(play))?;
        return Ok(());
    }

    let seeds: Vec<u64> = (args.first_seed..args.first_seed + args.games).collect();
    let workers = args.threads.min(seeds.len().max(1));
    let chunk_size = seeds.len().div_ceil(workers);
    let want_rows = args.jsonl.is_some();
    let mode = args.mode;
    let verify = args.verify;

    let partials: Vec<(StudyStats, Vec<Value>, u64)> = std::thread::scope(|scope| {
        let handles: Vec<_> = seeds
            .chunks(chunk_size)
            .map(|chunk| {
                let chunk = chunk.to_vec();
                scope.spawn(move || {
                    let mut st = StudyStats::default();
                    let mut rows = want_rows.then(Vec::new);
                    let mut verified = 0u64;
                    for seed in chunk {
                        let (log_obs, digest_obs) =
                            run_game_collect(seed, mode, &mut st, &mut rows, None)
                                .expect("run_game_collect");
                        if verify {
                            let mut g_plain = make_game(seed, mode, false).expect("make_game");
                            while g_plain.step_pitch().is_some() {}
                            let res_plain = g_plain.finish();
                            assert_eq!(
                                digest_obs, res_plain.digest,
                                "observing seed {seed} changed game digest"
                            );
                            assert_eq!(
                                log_obs, res_plain.log,
                                "observing seed {seed} changed game event log bytes"
                            );
                            verified += 1;
                        }
                    }
                    (st, rows.unwrap_or_default(), verified)
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().expect("worker panicked"))
            .collect()
    });

    let mut stats = StudyStats::default();
    let mut verified_games = 0u64;
    let mut writer = match &args.jsonl {
        Some(path) => Some(BufWriter::new(File::create(path)?)),
        None => None,
    };
    for (st, rows, v) in partials {
        stats.merge(st);
        verified_games += v;
        if let Some(w) = writer.as_mut() {
            for row in rows {
                serde_json::to_writer(&mut *w, &row)?;
                w.write_all(b"\n")?;
            }
        }
    }
    if let Some(w) = writer.as_mut() {
        w.flush()?;
    }
    print_summary(&args, &mut stats, verified_games);
    Ok(())
}
