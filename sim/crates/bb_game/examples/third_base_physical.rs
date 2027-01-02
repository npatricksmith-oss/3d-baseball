//! Read-only physical study of receiving force throws at third base (SS -> 3B and P -> 3B,
//! runners on first and second at delivery).
//!
//! Usage (from `sim/`):
//!   cargo run --release --locked -p bb_game --example third_base_physical -- \
//!     [--games N] [--seed S] [--cli-seed C] [--inspect SEED PLAY] [--scenarios]
//!
//! Uses shared constants matching Codex's `body/geometry.rs` (PR #1133) and exact pre-move
//! `ControlSnap` / `ThrowFlightSnap` capture while remaining independent of unmerged PR #1133
//! changes and leaving gameplay, saves, and recordings untouched.

use bb_game::game::{Game, PitchStep};
use bb_game::live::choice_trace::{
    Choice, ControlSnap, DetailedTrace, ThrowFlightSnap, capture_detailed,
};
use bb_game::play::base_pos;
use bb_math::Vec3;
use bb_rules::{DeadBall, Event, Input, ReleaseKind, Touch};
use std::collections::BTreeMap;
use std::error::Error;

#[path = "third_base_force/classify.rs"]
mod classify;
#[path = "third_base_physical/model.rs"]
mod model;

use classify::{
    BAG_TOUCH_M, FeedCategory, PostControlBounds, SlideTimingAtControl, chosen_option,
    classify_feed_category, classify_feed_reception, classify_holder_decisions,
    classify_receiver_post_control, classify_slide_timing_at_control, classify_throw_zone_aligned,
    cli_first_seed, find_control_snap, horiz_dist, is_no_play_action,
};
use model::{
    BAG_AXIS_TO_2B, GLOVE_CLOSE_S, HALF_BAG_M, SlideStyle, analyze_sightline_3b,
    audit_off_bag_return_3b, simulate_slide_3b, slide_lane_clearance_m,
};

const GROUND_BALL_MAX_LAUNCH_DEG: f64 = 10.0;
const AVG_HEIGHT_M: f64 = 1.85;

struct Args {
    games: u64,
    first_seed: u64,
    cli_seed_label: Option<u64>,
    inspect: Vec<(u64, u32)>,
    scenarios: bool,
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
        inspect: Vec::new(),
        scenarios: false,
        threads: default_threads,
    };
    while let Some(flag) = a.next() {
        match flag.as_str() {
            "--games" => args.games = a.next().ok_or("missing --games")?.parse()?,
            "--seed" => {
                args.first_seed = a.next().ok_or("missing --seed")?.parse()?;
                args.cli_seed_label = None;
            }
            "--cli-seed" => {
                let cs: u64 = a.next().ok_or("missing --cli-seed")?.parse()?;
                args.first_seed = cli_first_seed(cs);
                args.cli_seed_label = Some(cs);
            }
            "--inspect" => {
                let seed: u64 = a.next().ok_or("missing --inspect SEED")?.parse()?;
                let play: u32 = a.next().ok_or("missing --inspect PLAY")?.parse()?;
                args.inspect.push((seed, play));
            }
            "--scenarios" => args.scenarios = true,
            "--threads" => {
                args.threads = a
                    .next()
                    .ok_or("missing --threads")?
                    .parse::<usize>()?
                    .max(1)
            }
            other => return Err(format!("unknown argument: {other}").into()),
        }
    }
    Ok(args)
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

fn actor_track(step: &PitchStep, agent: u16) -> Option<&[(f64, Vec3)]> {
    step.viz
        .actors
        .iter()
        .find(|(id, _)| *id == agent)
        .map(|(_, pts)| pts.as_slice())
}

fn track_pos_at(track: &[(f64, Vec3)], t: f64) -> Option<Vec3> {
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

fn track_vel_before(track: &[(f64, Vec3)], t: f64) -> Option<Vec3> {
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
    Some((track[i1].1 - track[i0].1) * (1.0 / dt))
}

#[allow(dead_code)]
#[derive(Debug)]
struct ThrowSample {
    seed: u64,
    play: u32,
    thrower: &'static str,
    bunt: bool,
    zone_aligned: &'static str,
    zone_z_m: Option<f64>,
    zone_wide_m: Option<f64>,
    flight_s: Option<f64>,
    ball_z_at_ctrl_m: Option<f64>,
    ball_dist_3b_at_ctrl_m: Option<f64>,
    sightline_deg: f64,
    rec_dist_rel_m: Option<f64>,
    rec_dist_ctrl_m: Option<f64>,
    rec_spd_ctrl_mps: Option<f64>,
    rec_v_to3_mps: Option<f64>,
    controlled_at_bag: bool,
    lf_backed_up: bool,
    off_bag: bool,
    out_at_3b: bool,
    abandoned_jog_in: bool,
    corridor_clearance_m: Option<f64>,
    slide_timing: Option<SlideTimingAtControl>,
    r2_slid: bool,
    r2_slide_finite_touch: bool,
    r2_replay_head_first: bool,
    r2_arrival_source: Option<&'static str>,
    verdict: Option<&'static str>,
}

#[derive(Default)]
struct PhysicalSummary {
    total_ss_p_force: u64,
    controls_at_bag: u64,
    no_control_at_bag: u64,
    lf_recoveries: u64,
    missing_control_snap: u64,
    by_thrower: BTreeMap<&'static str, u64>,
    by_zone_aligned: BTreeMap<&'static str, (u64, u64)>, // (total, outs)
    off_bag_total: u64,
    off_bag_outs: u64,
    off_bag_verdicts: BTreeMap<&'static str, u64>,
    /// Static 2D single-instant corridor occupancy at control (NOT a moving-body collision count).
    corridor_occupied_at_ctrl: u64,
    corridor_clear_at_ctrl: u64,
    corridor_unknown_no_ctrl: u64,
    slide_timing_all_controls: BTreeMap<&'static str, u64>,
    slide_timing_when_corridor_occupied: BTreeMap<&'static str, u64>,
    r2_slides_total: u64,
    r2_slides_finite_touch: u64,
    r2_slides_no_finite_touch: u64,
    /// Replay-assigned `past_base::go_past` head-first style (only rolled when `t_touch.is_finite()`).
    r2_replay_head_first_among_finite_touch: u64,
    samples: Vec<ThrowSample>,
}

impl PhysicalSummary {
    fn merge(&mut self, other: PhysicalSummary) {
        self.total_ss_p_force += other.total_ss_p_force;
        self.controls_at_bag += other.controls_at_bag;
        self.no_control_at_bag += other.no_control_at_bag;
        self.lf_recoveries += other.lf_recoveries;
        self.missing_control_snap += other.missing_control_snap;
        for (k, v) in other.by_thrower {
            *self.by_thrower.entry(k).or_default() += v;
        }
        for (k, (t, o)) in other.by_zone_aligned {
            let e = self.by_zone_aligned.entry(k).or_default();
            e.0 += t;
            e.1 += o;
        }
        self.off_bag_total += other.off_bag_total;
        self.off_bag_outs += other.off_bag_outs;
        for (k, v) in other.off_bag_verdicts {
            *self.off_bag_verdicts.entry(k).or_default() += v;
        }
        self.corridor_occupied_at_ctrl += other.corridor_occupied_at_ctrl;
        self.corridor_clear_at_ctrl += other.corridor_clear_at_ctrl;
        self.corridor_unknown_no_ctrl += other.corridor_unknown_no_ctrl;
        for (k, v) in other.slide_timing_all_controls {
            *self.slide_timing_all_controls.entry(k).or_default() += v;
        }
        for (k, v) in other.slide_timing_when_corridor_occupied {
            *self
                .slide_timing_when_corridor_occupied
                .entry(k)
                .or_default() += v;
        }
        self.r2_slides_total += other.r2_slides_total;
        self.r2_slides_finite_touch += other.r2_slides_finite_touch;
        self.r2_slides_no_finite_touch += other.r2_slides_no_finite_touch;
        self.r2_replay_head_first_among_finite_touch +=
            other.r2_replay_head_first_among_finite_touch;
        self.samples.extend(other.samples);
    }
}

fn inspect_step_physical(
    seed: u64,
    step: &PitchStep,
    trace: &DetailedTrace,
    bunt: bool,
    summary: &mut PhysicalSummary,
    verbose: bool,
) {
    let choices = &trace.choices;
    let bag3 = base_pos(3);
    let runners = step.viz.delivery.runners;
    let (Some(_r1_id), Some(r2_id), None) = (runners[0], runners[1], runners[2]) else {
        return;
    };
    let fside = 1 - (step.batter >> 8);
    let id_lf = (fside << 8) | 0x87;

    let first_secure = step.facts.iter().find_map(|f| match *f {
        Input::GloveSecured { t, fielder, x, y } => Some((t, fielder, Vec3::new(x, y, 0.0))),
        _ => None,
    });
    let Some((t_sec, fid, _)) = first_secure else {
        return;
    };
    let thrower_pos_num = fielder_pos_num(fid);
    if verbose {
        if !(1..=6).contains(&thrower_pos_num) {
            return;
        }
    } else if !matches!(thrower_pos_num, 1 | 6) {
        return;
    }

    let first_holder_choices: Vec<&Choice> = choices
        .iter()
        .filter(|c| c.action != "decide" && c.holder == fid && c.t >= t_sec - 1e-6)
        .collect();
    let first_choice = first_holder_choices
        .iter()
        .copied()
        .find(|c| !is_no_play_action(c.action));
    let chain = classify_holder_decisions(
        Some((t_sec, fid)),
        Some(thrower_pos_num),
        false,
        &first_holder_choices,
        false,
    );
    if chain.initial_group != "group2_feed_3b" {
        return;
    }
    let Some(c) = first_choice else { return };
    let opt = chosen_option(c);
    if classify_feed_category(thrower_pos_num, opt) != FeedCategory::GenuineInfieldForce {
        return;
    }

    let t_release = step.facts.iter().find_map(|f| match *f {
        Input::BallReleasedFromGlove {
            t,
            fielder,
            kind: ReleaseKind::Throw,
            ..
        } if fielder == fid && t >= c.t - 1e-6 => Some(t),
        _ => None,
    });
    let Some(t_rel) = t_release else { return };

    let next_secure = step.facts.iter().find_map(|f| match *f {
        Input::GloveSecured { t, fielder, x, y } if t > t_rel + 1e-6 && fielder != fid => {
            Some((t, fielder, Vec3::new(x, y, 0.0)))
        }
        _ => None,
    });
    let planned = opt.and_then(|o| o.receiver);
    let reception = classify_feed_reception(planned, next_secure, bag3, id_lf);
    let thrower_label = pos_label(thrower_pos_num);

    // Match the exact pre-contact flight captured at `launch_throw` for 1B-aligned zone classification.
    let flight_snap: Option<&ThrowFlightSnap> = trace
        .throws
        .iter()
        .find(|th| th.to_base == 3 && !th.relay && (th.release_t - t_rel).abs() <= 1e-5);
    let throw_from = flight_snap
        .map(|th| Vec3::new(th.from[0], th.from[1], th.from[2]))
        .unwrap_or(c.from);
    let first_rim_t = trace
        .rim_contacts
        .iter()
        .find(|r| r.t > t_rel + 1e-6)
        .map(|r| r.t);
    let first_contact_t = [next_secure.map(|(t, _, _)| t), first_rim_t]
        .into_iter()
        .flatten()
        .min_by(f64::total_cmp);

    let (zone_aligned, zone_z_m, zone_wide_m) = match flight_snap {
        Some(th) => {
            let end_t = first_contact_t.unwrap_or_else(|| th.path.last().t);
            let (kind, z, wide, _short) =
                classify_throw_zone_aligned(throw_from, &th.path, bag3, end_t);
            (kind, Some(z), Some(wide))
        }
        None => ("Unknown", None, None),
    };
    let sight = analyze_sightline_3b(throw_from, bag3);

    // Pre-release distance context (replay track only; never used for control instant).
    let pre_rel_id = reception.actual_receiver_at_bag.or(planned);
    let rec_dist_rel = pre_rel_id
        .and_then(|id| actor_track(step, id))
        .and_then(|trk| track_pos_at(trk, t_rel))
        .map(|p| horiz_dist(p, bag3));

    // Exact pre-move receiver & ball state at bag control ONLY when control actually occurred.
    // On wild throws (e.g. 1000003049/91), NEVER substitute `release + 1 s` or planned receiver.
    let controlled_at_bag = reception.bag_control.is_some();
    let ctrl_snap: Option<&ControlSnap> =
        match (reception.actual_receiver_at_bag, reception.bag_control) {
            (Some(rid), Some((tc, _))) => find_control_snap(&trace.controls, rid, tc),
            _ => None,
        };
    let t_ctrl = ctrl_snap.map(|s| s.t);
    let rec_pos_ctrl = ctrl_snap.map(|s| Vec3::new(s.pos[0], s.pos[1], s.pos[2]));
    let rec_vel_ctrl = ctrl_snap.map(|s| Vec3::new(s.vel[0], s.vel[1], 0.0));
    let ball_pos_ctrl = ctrl_snap.map(|s| Vec3::new(s.ball_pos[0], s.ball_pos[1], s.ball_pos[2]));
    let rec_dist_ctrl = rec_pos_ctrl.map(|p| horiz_dist(p, bag3));
    let rec_spd_ctrl = rec_vel_ctrl.map(|v| v.x.hypot(v.y));
    let rec_v_to3 = match (rec_pos_ctrl, rec_vel_ctrl) {
        (Some(p), Some(v)) => {
            let to3 = Vec3::new(bag3.x - p.x, bag3.y - p.y, 0.0);
            if to3.norm() > 1e-6 {
                Some((v.x * to3.x + v.y * to3.y) / to3.norm())
            } else {
                Some(0.0)
            }
        }
        _ => None,
    };
    let r2_tag_gate = ctrl_snap.and_then(|s| s.tag_gates.iter().find(|g| g.runner == r2_id));

    let out_at_3b = step
        .rules_events
        .iter()
        .any(|e| matches!(e, Event::RunnerOut { runner, base: 3, .. } if *runner == r2_id));
    let r2_out_call = step
        .calls
        .iter()
        .find(|cl| cl.runner == r2_id && cl.base == 3)
        .copied();
    let r2_touch_3 = step.facts.iter().find_map(|f| match *f {
        Input::BaseTouched {
            t,
            agent,
            base: 3,
            holding_ball: false,
        } if agent == r2_id => Some(t),
        _ => None,
    });
    let r2_trk = actor_track(step, r2_id);
    let r2_pos_ctrl = r2_tag_gate
        .map(|g| Vec3::new(g.runner_pos[0], g.runner_pos[1], g.runner_pos[2]))
        .or_else(|| t_ctrl.and_then(|tc| r2_trk.and_then(|trk| track_pos_at(trk, tc))));
    let r2_vel_ctrl = t_ctrl.and_then(|tc| r2_trk.and_then(|trk| track_vel_before(trk, tc)));
    let r2_slide = step
        .viz
        .runner_slides
        .iter()
        .find(|s| s.agent == r2_id && s.base == 3);

    // Bound post-control decision trace to the SAME possession using exact simulation event order:
    // strict `<` on R2 retirement (`target_out_at`) and inclusive `<=` on R2 arrival / receiver release.
    let receiver_next_release = match (reception.actual_receiver_at_bag, t_ctrl) {
        (Some(rid), Some(tc)) => step.facts.iter().find_map(|f| match *f {
            Input::BallReleasedFromGlove { t, fielder, .. } if fielder == rid && t >= tc - 1e-6 => {
                Some(t)
            }
            _ => None,
        }),
        _ => None,
    };
    let post_ctrl_bounds = PostControlBounds {
        target_out_at: r2_out_call.map(|cl| cl.t_out),
        target_touch_at: r2_touch_3,
        receiver_release_at: receiver_next_release,
    };
    let post_ctrl = match (reception.actual_receiver_at_bag, t_ctrl) {
        (Some(rid), Some(tc)) => Some(classify_receiver_post_control(
            choices,
            rid,
            tc,
            post_ctrl_bounds,
        )),
        _ => None,
    };

    let off_bag = rec_dist_ctrl.is_some_and(|d| d >= BAG_TOUCH_M);
    let corridor_clearance = rec_pos_ctrl
        .map(|p| slide_lane_clearance_m(Vec3::new(p.x - bag3.x, p.y - bag3.y, 0.0), 0.0));
    let slide_timing = t_ctrl.map(|tc| {
        classify_slide_timing_at_control(
            r2_slide.map(|s| (s.t_leave, s.t_end, s.t_touch)),
            tc,
            out_at_3b,
        )
    });

    // Off-bag kinematic estimate (identifying R2 arrival provenance explicitly; never fabricating tc + 0.5).
    let audit = if off_bag
        && let (Some(rp), Some(rv), Some(bp), Some(tc)) =
            (rec_pos_ctrl, rec_vel_ctrl, ball_pos_ctrl, t_ctrl)
    {
        let (raw_rem, r2_src) = if let Some(tr2) = r2_touch_3 {
            (Some(tr2 - tc), "recorded_touch")
        } else if let Some(cl) = r2_out_call {
            (Some((cl.t_out + cl.margin_s) - tc), "call_margin_estimate")
        } else {
            (None, "missing")
        };
        Some(audit_off_bag_return_3b(
            AVG_HEIGHT_M,
            bag3,
            rp,
            rv,
            bp,
            r2_pos_ctrl,
            r2_vel_ctrl,
            raw_rem,
            r2_src,
        ))
    } else {
        None
    };

    summary.total_ss_p_force += 1;
    *summary.by_thrower.entry(thrower_label).or_default() += 1;
    let ze = summary.by_zone_aligned.entry(zone_aligned).or_default();
    ze.0 += 1;
    if out_at_3b {
        ze.1 += 1;
    }

    if reception.lf_backed_up {
        summary.lf_recoveries += 1;
    }
    if controlled_at_bag {
        summary.controls_at_bag += 1;
        if ctrl_snap.is_none() {
            summary.missing_control_snap += 1;
        }
    } else {
        summary.no_control_at_bag += 1;
    }

    if off_bag {
        summary.off_bag_total += 1;
        if out_at_3b {
            summary.off_bag_outs += 1;
        }
        if let Some(au) = audit {
            *summary
                .off_bag_verdicts
                .entry(au.physical_verdict)
                .or_default() += 1;
        }
    }

    match (corridor_clearance, slide_timing) {
        (Some(cl), Some(st)) => {
            *summary
                .slide_timing_all_controls
                .entry(st.as_str())
                .or_default() += 1;
            if cl < 0.0 {
                summary.corridor_occupied_at_ctrl += 1;
                *summary
                    .slide_timing_when_corridor_occupied
                    .entry(st.as_str())
                    .or_default() += 1;
            } else {
                summary.corridor_clear_at_ctrl += 1;
            }
        }
        _ => {
            summary.corridor_unknown_no_ctrl += 1;
        }
    }

    if let Some(sl) = r2_slide {
        summary.r2_slides_total += 1;
        if sl.t_touch.is_finite() {
            summary.r2_slides_finite_touch += 1;
            if sl.head_first {
                summary.r2_replay_head_first_among_finite_touch += 1;
            }
        } else {
            summary.r2_slides_no_finite_touch += 1;
        }
    }

    let sample = ThrowSample {
        seed,
        play: step.play,
        thrower: thrower_label,
        bunt,
        zone_aligned,
        zone_z_m,
        zone_wide_m,
        flight_s: t_ctrl.map(|tc| tc - t_rel),
        ball_z_at_ctrl_m: ball_pos_ctrl.map(|p| p.z),
        ball_dist_3b_at_ctrl_m: ball_pos_ctrl.map(|p| horiz_dist(p, bag3)),
        sightline_deg: sight.angle_to_runner_lane_deg,
        rec_dist_rel_m: rec_dist_rel,
        rec_dist_ctrl_m: rec_dist_ctrl,
        rec_spd_ctrl_mps: rec_spd_ctrl,
        rec_v_to3_mps: rec_v_to3,
        controlled_at_bag,
        lf_backed_up: reception.lf_backed_up,
        off_bag,
        out_at_3b,
        abandoned_jog_in: post_ctrl.is_some_and(|pc| pc.abandoned_to_jog_in),
        corridor_clearance_m: corridor_clearance,
        slide_timing,
        r2_slid: r2_slide.is_some(),
        r2_slide_finite_touch: r2_slide.is_some_and(|s| s.t_touch.is_finite()),
        r2_replay_head_first: r2_slide.is_some_and(|s| s.t_touch.is_finite() && s.head_first),
        r2_arrival_source: audit.map(|a| a.r2_arrival_source),
        verdict: audit.map(|a| a.physical_verdict),
    };

    if verbose {
        println!("================================================================");
        println!(
            "PHYSICAL 3B INSPECT seed={seed} play={} | {} -> 3B | bunt={bunt} | controlled={controlled_at_bag} | lf_backup={} | out_at_3B={out_at_3b}",
            step.play, thrower_label, reception.lf_backed_up
        );
        println!(
            "  Throw (1B-aligned zone): zone={} z_zone={:?} wide={:?} flight={:?} ball_z_ctrl={:?} ball_d3_ctrl={:?}",
            zone_aligned,
            zone_z_m.map(|z| format!("{z:.3}m")),
            zone_wide_m.map(|w| format!("{w:+.3}m")),
            sample.flight_s.map(|t| format!("{t:.3}s")),
            sample.ball_z_at_ctrl_m.map(|z| format!("{z:.3}m")),
            sample.ball_dist_3b_at_ctrl_m.map(|d| format!("{d:.3}m")),
        );
        println!(
            "  Sightline: angle_to_2B_lane={:.1}° | geometry={}",
            sight.angle_to_runner_lane_deg, sight.corner_label
        );
        println!(
            "  Receiver (pre-move ControlSnap): d_rel={:?} d_ctrl={:?} spd_ctrl={:?} v_to3={:?} off_bag={off_bag} post={:?} raw_post={:?} static_corridor={:?} slide_timing={:?}",
            rec_dist_rel.map(|d| format!("{d:.3}m")),
            rec_dist_ctrl.map(|d| format!("{d:.6}m")),
            rec_spd_ctrl.map(|s| format!("{s:.3}m/s")),
            rec_v_to3.map(|v| format!("{v:+.3}m/s")),
            post_ctrl.and_then(|pc| pc.first_action),
            post_ctrl.and_then(|pc| pc.raw_first_action),
            corridor_clearance.map(|c| format!("{c:+.4}m")),
            slide_timing.map(|st| st.as_str()),
        );
        if let Some(tg) = r2_tag_gate {
            println!(
                "  R2 Tag Gate (live tag_throw.rs at control): on_base={} catch_to_tag_s={:.3}s tag_s={:.3}s tag_ready_at={:.3}s tag_dist={:.3}m reach={:.2}m",
                tg.on_base,
                tg.catch_to_tag_s,
                tg.tag_s,
                tg.tag_ready_at,
                tg.tag_dist_m,
                tg.tag_reach_m
            );
        }
        if let Some(au) = audit {
            println!(
                "  Off-Bag Kinematic Estimate (1.85m stature, 25ms closure; r2_arrival={}):",
                au.r2_arrival_source
            );
            println!(
                "    raw_rem={:?} | post_25ms_closure={:?} | est_hip_return={:.3}s | est_shoe_touch={:.3}s (single_step={})",
                au.raw_time_remaining_s.map(|x| format!("{x:+.3}s")),
                au.post_closure_time_s.map(|x| format!("{x:+.3}s")),
                au.min_hip_return_time_s,
                au.min_shoe_touch_time_s,
                au.within_single_step_reach
            );
            println!(
                "    ball_from_bag_footprint={:.3}m vs est_anchored_envelope={:.3}m (in_envelope={})",
                au.ball_dist_from_bag_footprint_m,
                au.anchored_stretch_limit_m,
                au.catch_within_anchored_stretch
            );
            println!(
                "    r2_dist_after_closure={:?} receiver_on_runner_side={} => estimate={}",
                au.r2_dist_after_closure_m.map(|d| format!("{d:.3}m")),
                au.receiver_on_runner_side,
                au.physical_verdict
            );
        }
        if let Some(sl) = r2_slide {
            let takeoff_d = horiz_dist(sl.from, bag3);
            let entry_v = r2_trk
                .and_then(|trk| track_vel_before(trk, sl.t_leave))
                .map_or(7.5, |v| v.x.hypot(v.y));
            println!(
                "  R2 Slide (live timing + replay-assigned style): t_leave={:.3}s t_end={:.3}s t_touch={:?} replay_head_first={} takeoff_dist={:.2}m entry_v={:.2}m/s",
                sl.t_leave,
                sl.t_end,
                sl.t_touch.is_finite().then_some(sl.t_touch),
                sl.head_first,
                takeoff_d,
                entry_v,
            );
        }
    }
    summary.samples.push(sample);
}

fn scan_game(seed: u64, filter_play: Option<u32>, summary: &mut PhysicalSummary, verbose: bool) {
    let mut g = Game::new(seed, true);
    loop {
        let (step, trace) = capture_detailed(|| g.step_pitch());
        let Some(step) = step else { break };
        if let Some(p) = filter_play
            && step.play != p
        {
            continue;
        }
        if step.batted.is_none() {
            continue;
        }
        let fair = step
            .rules_events
            .iter()
            .any(|e| matches!(e, Event::FairFoulDecided { fair: true }));
        if !fair
            || step
                .rules_events
                .iter()
                .any(|e| matches!(e, Event::InfieldFly { .. } | Event::Catch { .. }))
        {
            continue;
        }
        let first_ground = step.facts.iter().find_map(|f| match *f {
            Input::BallTouched {
                t,
                what: Touch::Ground { .. },
            } => Some(t),
            _ => None,
        });
        let dead_air = step.rules_events.iter().any(|e| {
            matches!(
                e,
                Event::BallDead {
                    reason: DeadBall::HomeRun | DeadBall::GroundRuleDouble
                }
            )
        });
        if first_ground.is_none() && dead_air {
            continue;
        }
        let first_secure_t = step.facts.iter().find_map(|f| match *f {
            Input::GloveSecured { t, .. } => Some(t),
            _ => None,
        });
        if first_ground.is_none()
            || first_secure_t.is_some_and(|ts| first_ground.is_some_and(|tg| tg > ts + 1e-6))
        {
            continue;
        }
        let launch_deg = step
            .record
            .batted
            .map(|(_, la, _)| la.to_degrees())
            .unwrap_or(90.0);
        if launch_deg >= GROUND_BALL_MAX_LAUNCH_DEG {
            continue;
        }
        let bunt = step
            .facts
            .iter()
            .any(|f| matches!(f, Input::BuntOffered { .. }));
        inspect_step_physical(seed, &step, &trace, bunt, summary, verbose);
    }
    let _ = g.finish();
}

fn run_scenarios() {
    println!(
        "=== Third-Base Physical Receiving & Sliding Scenarios (1.85m stature, 18 in bag) ==="
    );
    println!(
        "1. Stay-on-Base Sliding Runner Physics (9.0 m/s^2 dirt friction, bag half-width {:.4}m):",
        HALF_BAG_M
    );
    for (label, style, takeoff, v) in [
        (
            "Clean feet-first pop-up slide",
            SlideStyle::FeetFirst,
            3.2,
            7.8,
        ),
        ("Clean head-first slide", SlideStyle::HeadFirst, 3.3, 8.0),
        (
            "Too-early feet-first slide (comes up short!)",
            SlideStyle::FeetFirst,
            4.6,
            7.2,
        ),
        (
            "Late high-speed feet-first slide (stays on bag)",
            SlideStyle::FeetFirst,
            2.0,
            9.2,
        ),
        (
            "Late high-speed head-first slide (overslides bag!)",
            SlideStyle::HeadFirst,
            1.8,
            9.4,
        ),
    ] {
        let o = simulate_slide_3b(style, takeoff, v);
        println!(
            "  {:<52} touch={:?} v_touch={:.2}m/s hip_end={:+.2}m lost_bag={} overslide={:.3}m",
            label,
            o.time_to_first_touch_s.map(|t| format!("{t:.3}s")),
            o.speed_at_touch_mps,
            o.final_hip_offset_m,
            o.lost_bag_contact,
            o.off_bag_overslide_m
        );
    }

    println!(
        "\n2. Off-Bag Kinematic Estimates (25ms glove closure = {:.0}ms; estimates do not prove cleat contact):",
        GLOVE_CLOSE_S * 1000.0
    );
    let bag3 = base_pos(3);
    for (label, rec_off, rec_vel, ball_off, r2_off, raw_rem) in [
        (
            "A. Moving toward 3B on catch",
            Vec3::new(-0.35, 0.55, 0.0),
            Vec3::new(1.5, -4.5, 0.0),
            Vec3::new(-0.30, 0.45, 1.15),
            Vec3::new(4.0, 4.0, 0.0),
            Some(0.70),
        ),
        (
            "B. Slow shuffle off infield side, 0.35s left",
            Vec3::new(0.85, 0.05, 0.0),
            Vec3::new(0.90, 0.0, 0.0),
            Vec3::new(0.95, 0.05, 1.20),
            Vec3::new(2.0, 2.0, 0.0),
            Some(0.35),
        ),
        (
            "C. Pulled 1.04m east at 1.15m/s, 0.133s left",
            Vec3::new(1.04, 0.07, 0.0),
            Vec3::new(1.13, -0.22, 0.0),
            Vec3::new(1.19, -0.08, 1.15),
            Vec3::new(0.74, 0.74, 0.0),
            Some(0.133),
        ),
        (
            "D. Wild wide throw 2.2m off bag, 0.15s left",
            Vec3::new(2.10, -0.60, 0.0),
            Vec3::new(2.80, -0.40, 0.0),
            Vec3::new(2.25, -0.65, 1.40),
            Vec3::new(0.80, 0.80, 0.0),
            Some(0.15),
        ),
        (
            "E. High throw 2.45m z, 0.12s left",
            Vec3::new(0.95, -0.20, 0.0),
            Vec3::new(1.20, 0.0, 0.0),
            Vec3::new(1.05, -0.20, 2.45),
            Vec3::new(0.70, 0.70, 0.0),
            Some(0.12),
        ),
        (
            "F. Runner touches during 25ms closure",
            Vec3::new(0.55, 0.10, 0.0),
            Vec3::new(0.40, 0.0, 0.0),
            Vec3::new(0.60, 0.10, 1.10),
            Vec3::new(0.10, 0.10, 0.0),
            Some(0.020),
        ),
    ] {
        let au = audit_off_bag_return_3b(
            AVG_HEIGHT_M,
            bag3,
            bag3 + rec_off,
            rec_vel,
            bag3 + ball_off,
            Some(bag3 + r2_off),
            Some(-BAG_AXIS_TO_2B * 5.0),
            raw_rem,
            "scenario",
        );
        println!(
            "  {:<46} post={:?} est_shoe={:.3}s anch={} est={}",
            label,
            au.post_closure_time_s.map(|x| format!("{x:+.3}s")),
            au.min_shoe_touch_time_s,
            au.catch_within_anchored_stretch,
            au.physical_verdict
        );
    }

    println!(
        "\n3. Static 2D Corridor Geometry (single-instant centre test; NOT dynamic collision):"
    );
    for (label, local_pos) in [
        (
            "Inside/home-side corner (+0.32, -0.32)",
            Vec3::new(0.32, -0.32, 0.0),
        ),
        ("Infield corner (+0.35, +0.00)", Vec3::new(0.35, 0.0, 0.0)),
        (
            "Foul-side corner (-0.45, +0.10)",
            Vec3::new(-0.45, 0.10, 0.0),
        ),
        ("In 2B-3B line (+0.70, +0.65)", Vec3::new(0.70, 0.65, 0.0)),
        ("Bag center (0.00, 0.00)", Vec3::new(0.0, 0.0, 0.0)),
    ] {
        let c = slide_lane_clearance_m(local_pos, 0.0);
        println!(
            "  {:<42} static_2d={:+.3}m ({})",
            label,
            c,
            if c < 0.0 {
                format!("inside 0.42m corridor by {:.0}mm", -c * 1000.0)
            } else {
                "outside 0.42m corridor".into()
            }
        );
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let args = parse_args()?;
    if args.scenarios {
        run_scenarios();
        return Ok(());
    }
    if !args.inspect.is_empty() {
        let mut summary = PhysicalSummary::default();
        for (seed, play) in args.inspect {
            scan_game(seed, Some(play), &mut summary, true);
        }
        return Ok(());
    }

    let seeds: Vec<u64> = (args.first_seed..args.first_seed + args.games).collect();
    let workers = args.threads.min(seeds.len().max(1));
    let chunk_size = seeds.len().div_ceil(workers);
    let partials: Vec<PhysicalSummary> = std::thread::scope(|scope| {
        let handles: Vec<_> = seeds
            .chunks(chunk_size)
            .map(|chunk| {
                let chunk = chunk.to_vec();
                scope.spawn(move || {
                    let mut s = PhysicalSummary::default();
                    for seed in chunk {
                        scan_game(seed, None, &mut s, false);
                    }
                    s
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().expect("worker panicked"))
            .collect()
    });

    let mut summary = PhysicalSummary::default();
    for p in partials {
        summary.merge(p);
    }

    let seed_label = match args.cli_seed_label {
        Some(cs) => format!(
            "cli --seed {cs} -> {}..{}",
            args.first_seed,
            args.first_seed + args.games
        ),
        None => format!(
            "literal {}..{}",
            args.first_seed,
            args.first_seed + args.games
        ),
    };
    println!("=== Third-Base Physical Receiving Study (SS -> 3B & P -> 3B Force Feeds) ===");
    println!("Games: {} ({seed_label})", args.games);
    println!(
        "Total genuine SS/P force attempts to 3B: {} | by thrower: {:?} | bag_controls={}, no_control_at_bag={} (LF_recoveries={}), missing_snap={}",
        summary.total_ss_p_force,
        summary.by_thrower,
        summary.controls_at_bag,
        summary.no_control_at_bag,
        summary.lf_recoveries,
        summary.missing_control_snap
    );
    println!("By 1B-aligned throw zone before first contact (outs / total):");
    for (k, (t, o)) in &summary.by_zone_aligned {
        println!(
            "  {:<12} {:>3}/{:<3} ({:5.1}%)",
            k,
            o,
            t,
            100.0 * (*o as f64) / (*t).max(1) as f64
        );
    }
    println!(
        "Off-bag controls (>=0.60m pre-move hip dist, among {} controls): {} (outs: {}) | estimates: {:?}",
        summary.controls_at_bag,
        summary.off_bag_total,
        summary.off_bag_outs,
        summary.off_bag_verdicts
    );
    println!(
        "Static 2D corridor occupancy at control (NOT dynamic collision): occupied={}/{}, clear={}/{}, unknown_no_control={}",
        summary.corridor_occupied_at_ctrl,
        summary.controls_at_bag,
        summary.corridor_clear_at_ctrl,
        summary.controls_at_bag,
        summary.corridor_unknown_no_ctrl
    );
    println!(
        "  R2 slide timing across all {} controls: {:?}",
        summary.controls_at_bag, summary.slide_timing_all_controls
    );
    println!(
        "  R2 slide timing when static corridor occupied ({}): {:?}",
        summary.corridor_occupied_at_ctrl, summary.slide_timing_when_corridor_occupied
    );
    println!(
        "R2 slides recorded: {} (finite_touch={}, no_finite_touch={}; replay-assigned past_base head_first among finite_touch={}/{})",
        summary.r2_slides_total,
        summary.r2_slides_finite_touch,
        summary.r2_slides_no_finite_touch,
        summary.r2_replay_head_first_among_finite_touch,
        summary.r2_slides_finite_touch
    );
    println!("\nAll off-bag controls & non-controlled SS/P force attempts in sample:");
    for s in summary
        .samples
        .iter()
        .filter(|s| s.off_bag || !s.controlled_at_bag)
    {
        println!(
            "  seed={} play={} {}->3B zone={} ctrl={} lf={} ball_z={:?} ball_d3={:?} rec_d={:?} spd={:?} v_to3={:?} corr={:?} slide={:?} out={} jog={} est={:?}",
            s.seed,
            s.play,
            s.thrower,
            s.zone_aligned,
            s.controlled_at_bag,
            s.lf_backed_up,
            s.ball_z_at_ctrl_m.map(|x| format!("{x:.2}m")),
            s.ball_dist_3b_at_ctrl_m.map(|x| format!("{x:.2}m")),
            s.rec_dist_ctrl_m.map(|x| format!("{x:.6}m")),
            s.rec_spd_ctrl_mps.map(|x| format!("{x:.2}m/s")),
            s.rec_v_to3_mps.map(|x| format!("{x:+.2}m/s")),
            s.corridor_clearance_m.map(|x| format!("{x:+.3}m")),
            s.slide_timing.map(|st| st.as_str()),
            s.out_at_3b,
            s.abandoned_jog_in,
            s.verdict
        );
    }
    Ok(())
}
