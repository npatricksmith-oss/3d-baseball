//! Read-only physical study of receiving force throws at third base (SS -> 3B and P -> 3B,
//! runners on first and second at delivery).
//!
//! Usage (from `sim/`):
//!   cargo run --release --locked -p bb_game --example third_base_physical -- \
//!     [--games N] [--seed S] [--cli-seed C] [--inspect SEED PLAY] [--scenarios]
//!
//! Uses shared constants matching Codex's `body/geometry.rs` (PR #1133) while remaining
//! independent of unmerged PR #1133 changes and leaving gameplay/saves/recordings untouched.

use bb_game::game::{Game, PitchStep};
use bb_game::live::choice_trace::{Choice, capture_with_no_play};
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
    BAG_TOUCH_M, FeedCategory, chosen_option, classify_feed_category, classify_feed_reception,
    classify_holder_decisions, classify_receiver_post_control, cli_first_seed, horiz_dist,
    is_no_play_action,
};
use model::{
    BAG_AXIS_TO_2B, GLOVE_CLOSE_S, HALF_BAG_M, STATCAST_CIRCLE_M, SlideStyle, ThrowClass3B,
    analyze_sightline_3b, audit_off_bag_return_3b, classify_throw_3b, simulate_slide_3b,
    slide_lane_clearance_m,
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
    throw_class: ThrowClass3B,
    flight_s: f64,
    z_at_ctrl_m: f64,
    z_at_circle_m: f64,
    signed_lat_m: f64,
    ball_dist_3b_m: f64,
    bounce_dist_m: Option<f64>,
    sightline_deg: f64,
    rec_dist_rel_m: f64,
    rec_dist_ctrl_m: f64,
    rec_spd_ctrl_mps: f64,
    rec_v_to3_mps: f64,
    off_bag: bool,
    out_at_3b: bool,
    abandoned_jog_in: bool,
    slide_lane_clearance_m: f64,
    r2_slid: bool,
    r2_head_first: bool,
    verdict: Option<&'static str>,
}

#[derive(Default)]
struct PhysicalSummary {
    total_ss_p_force: u64,
    by_thrower: BTreeMap<&'static str, u64>,
    by_class: BTreeMap<&'static str, (u64, u64)>, // (total, outs)
    off_bag_total: u64,
    off_bag_outs: u64,
    off_bag_verdicts: BTreeMap<&'static str, u64>,
    lane_overlaps: u64,
    r2_slides_total: u64,
    r2_slides_head_first: u64,
    samples: Vec<ThrowSample>,
}

impl PhysicalSummary {
    fn merge(&mut self, other: PhysicalSummary) {
        self.total_ss_p_force += other.total_ss_p_force;
        for (k, v) in other.by_thrower {
            *self.by_thrower.entry(k).or_default() += v;
        }
        for (k, (t, o)) in other.by_class {
            let e = self.by_class.entry(k).or_default();
            e.0 += t;
            e.1 += o;
        }
        self.off_bag_total += other.off_bag_total;
        self.off_bag_outs += other.off_bag_outs;
        for (k, v) in other.off_bag_verdicts {
            *self.off_bag_verdicts.entry(k).or_default() += v;
        }
        self.lane_overlaps += other.lane_overlaps;
        self.r2_slides_total += other.r2_slides_total;
        self.r2_slides_head_first += other.r2_slides_head_first;
        self.samples.extend(other.samples);
    }
}

/// Measure throw height and signed lateral offset at the 8 ft circle around third base
/// from `step.viz.ball_track` between `t_release` and `t_end`.
fn measure_throw_at_circle(
    ball_track: &[(f64, Vec3)],
    t_release: f64,
    t_end: f64,
    bag3: Vec3,
    throw_from: Vec3,
) -> (f64, f64, Vec3) {
    let dir_raw = Vec3::new(bag3.x - throw_from.x, bag3.y - throw_from.y, 0.0);
    let throw_u = if dir_raw.norm() > 1e-6 {
        dir_raw * (1.0 / dir_raw.norm())
    } else {
        -Vec3::X
    };
    // Lateral unit vector pointing toward 2B / fair infield side of the throw.
    let mut lat_u = Vec3::new(-throw_u.y, throw_u.x, 0.0);
    if lat_u.dot(BAG_AXIS_TO_2B) < 0.0 {
        lat_u = -lat_u;
    }

    let ball_at_end = track_pos_at(ball_track, t_end).unwrap_or(bag3);
    // Find first sample crossing inside STATCAST_CIRCLE_M (8 ft = 2.4384 m) after release.
    let mut circle_pt = ball_at_end;
    for w in ball_track.windows(2) {
        let (t0, p0) = w[0];
        let (t1, p1) = w[1];
        if t1 < t_release || t0 > t_end {
            continue;
        }
        let d0 = horiz_dist(p0, bag3);
        let d1 = horiz_dist(p1, bag3);
        if d0 >= STATCAST_CIRCLE_M && d1 <= STATCAST_CIRCLE_M {
            let frac = ((d0 - STATCAST_CIRCLE_M) / (d0 - d1).max(1e-9)).clamp(0.0, 1.0);
            circle_pt = p0 + (p1 - p0) * frac;
            break;
        }
    }
    let rel_circle = Vec3::new(circle_pt.x - bag3.x, circle_pt.y - bag3.y, 0.0);
    let signed_lat = rel_circle.dot(lat_u);
    (circle_pt.z, signed_lat, ball_at_end)
}

fn inspect_step_physical(
    seed: u64,
    step: &PitchStep,
    choices: &[Choice],
    bunt: bool,
    summary: &mut PhysicalSummary,
    verbose: bool,
) {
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
    if !matches!(thrower_pos_num, 1 | 6) {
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

    let ball_track: Vec<(f64, Vec3)> = step
        .viz
        .batted
        .iter()
        .map(|&[t, x, y, z]| (t, Vec3::new(x, y, z)))
        .collect();
    let throw_from = track_pos_at(&ball_track, t_rel).unwrap_or(c.from);
    let t_end = reception.bag_control.map(|(t, _)| t).unwrap_or(t_rel + 1.0);

    // Did the thrown ball bounce before control?
    let bounce_dist = step.facts.iter().find_map(|f| match *f {
        Input::BallTouched {
            t,
            what: Touch::Ground { x, y },
        } if t > t_rel + 1e-4 && t < t_end - 1e-4 => Some((x - bag3.x).hypot(y - bag3.y)),
        _ => None,
    });

    let (z_circle, signed_lat, ball_at_ctrl) =
        measure_throw_at_circle(&ball_track, t_rel, t_end, bag3, throw_from);
    let ball_dist_3b = horiz_dist(ball_at_ctrl, bag3);
    let throw_class = classify_throw_3b(bounce_dist, z_circle, signed_lat, ball_dist_3b);
    let sight = analyze_sightline_3b(throw_from, bag3);

    let rec_id = reception.actual_receiver_at_bag.or(planned);
    let rec_trk = rec_id.and_then(|id| actor_track(step, id));
    let rec_pos_rel = rec_trk.and_then(|trk| track_pos_at(trk, t_rel));
    let rec_dist_rel = rec_pos_rel.map_or(f64::NAN, |p| horiz_dist(p, bag3));
    let rec_pos_ctrl = rec_trk.and_then(|trk| track_pos_at(trk, t_end));
    let rec_vel_ctrl = rec_trk.and_then(|trk| track_vel_before(trk, t_end));
    let rec_dist_ctrl = rec_pos_ctrl.map_or(f64::NAN, |p| horiz_dist(p, bag3));
    let rec_spd_ctrl = rec_vel_ctrl.map_or(0.0, |v| v.x.hypot(v.y));
    let rec_v_to3 = match (rec_pos_ctrl, rec_vel_ctrl) {
        (Some(p), Some(v)) => {
            let to3 = Vec3::new(bag3.x - p.x, bag3.y - p.y, 0.0);
            if to3.norm() > 1e-6 {
                (v.x * to3.x + v.y * to3.y) / to3.norm()
            } else {
                0.0
            }
        }
        _ => 0.0,
    };

    let out_at_3b = step
        .rules_events
        .iter()
        .any(|e| matches!(e, Event::RunnerOut { runner, base: 3, .. } if *runner == r2_id));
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
    let r2_pos_ctrl = r2_trk.and_then(|trk| track_pos_at(trk, t_end));
    let r2_vel_ctrl = r2_trk.and_then(|trk| track_vel_before(trk, t_end));
    let r2_slide = step
        .viz
        .runner_slides
        .iter()
        .find(|s| s.agent == r2_id && s.base == 3);

    let rec_post_choices: Vec<&Choice> =
        match (reception.actual_receiver_at_bag, reception.bag_control) {
            (Some(rid), Some((tc, _))) => choices
                .iter()
                .filter(|ch| ch.action != "decide" && ch.holder == rid && ch.t >= tc - 1e-6)
                .collect(),
            _ => Vec::new(),
        };
    let post_ctrl = classify_receiver_post_control(&rec_post_choices);

    let off_bag = reception.bag_control.is_some() && rec_dist_ctrl >= BAG_TOUCH_M;
    let clearance = rec_pos_ctrl.map_or(f64::NAN, |p| {
        slide_lane_clearance_m(Vec3::new(p.x - bag3.x, p.y - bag3.y, 0.0), 0.0)
    });

    let audit = if off_bag
        && let (Some(rp), Some(rv), Some((tc, _))) =
            (rec_pos_ctrl, rec_vel_ctrl, reception.bag_control)
    {
        let t_r2 = r2_touch_3.unwrap_or_else(|| {
            // If R2 was put out before touching 3B, estimate arrival from call margin.
            step.calls
                .iter()
                .find(|cl| cl.runner == r2_id && cl.base == 3)
                .map_or(tc + 0.5, |cl| cl.t_out + cl.margin_s)
        });
        Some(audit_off_bag_return_3b(
            AVG_HEIGHT_M,
            bag3,
            rp,
            rv,
            ball_at_ctrl,
            r2_pos_ctrl,
            r2_vel_ctrl,
            t_r2 - tc,
        ))
    } else {
        None
    };

    summary.total_ss_p_force += 1;
    *summary.by_thrower.entry(thrower_label).or_default() += 1;
    let ce = summary.by_class.entry(throw_class.as_str()).or_default();
    ce.0 += 1;
    if out_at_3b {
        ce.1 += 1;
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
    if clearance < 0.0 {
        summary.lane_overlaps += 1;
    }
    if let Some(sl) = r2_slide {
        summary.r2_slides_total += 1;
        if sl.head_first {
            summary.r2_slides_head_first += 1;
        }
    }

    let sample = ThrowSample {
        seed,
        play: step.play,
        thrower: thrower_label,
        bunt,
        throw_class,
        flight_s: t_end - t_rel,
        z_at_ctrl_m: ball_at_ctrl.z,
        z_at_circle_m: z_circle,
        signed_lat_m: signed_lat,
        ball_dist_3b_m: ball_dist_3b,
        bounce_dist_m: bounce_dist,
        sightline_deg: sight.angle_to_runner_lane_deg,
        rec_dist_rel_m: rec_dist_rel,
        rec_dist_ctrl_m: rec_dist_ctrl,
        rec_spd_ctrl_mps: rec_spd_ctrl,
        rec_v_to3_mps: rec_v_to3,
        off_bag,
        out_at_3b,
        abandoned_jog_in: post_ctrl.abandoned_to_jog_in,
        slide_lane_clearance_m: clearance,
        r2_slid: r2_slide.is_some(),
        r2_head_first: r2_slide.is_some_and(|s| s.head_first),
        verdict: audit.map(|a| a.physical_verdict),
    };

    if verbose {
        println!("================================================================");
        println!(
            "PHYSICAL 3B INSPECT seed={seed} play={} | {} -> 3B | bunt={bunt} | out_at_3B={out_at_3b}",
            step.play, thrower_label
        );
        println!(
            "  Throw: class={} flight={:.3}s z_circle={:.2}m z_ctrl={:.2}m signed_lat={:+.2}m ball_dist_3B={:.2}m bounce={:?}",
            throw_class.as_str(),
            sample.flight_s,
            z_circle,
            ball_at_ctrl.z,
            signed_lat,
            ball_dist_3b,
            bounce_dist.map(|d| format!("{d:.2}m"))
        );
        println!(
            "  Sightline: angle_to_2B_lane={:.1}° | recommended={}",
            sight.angle_to_runner_lane_deg, sight.corner_label
        );
        println!(
            "  Receiver: d_rel={:.2}m d_ctrl={:.3}m spd_ctrl={:.2}m/s v_to3={:+.2}m/s off_bag={off_bag} post={:?} lane_clearance={:+.3}m",
            rec_dist_rel, rec_dist_ctrl, rec_spd_ctrl, rec_v_to3, post_ctrl.first_action, clearance
        );
        if let Some(au) = audit {
            println!("  Off-Bag Physical Reachability Audit (1.85m stature, 25ms closure):");
            println!(
                "    raw_rem={:+.3}s | post_25ms_closure={:+.3}s | min_hip_return={:.3}s | min_shoe_touch={:.3}s (single_step={})",
                au.raw_time_remaining_s,
                au.post_closure_time_s,
                au.min_hip_return_time_s,
                au.min_shoe_touch_time_s,
                au.within_single_step_reach
            );
            println!(
                "    ball_from_nearest_corner={:.2}m vs anchored_stretch_limit={:.2}m (anchored_ok={})",
                au.ball_dist_from_nearest_corner_m,
                au.anchored_stretch_limit_m,
                au.catch_within_anchored_stretch
            );
            println!(
                "    r2_dist_after_closure={:?} receiver_on_runner_side={} => verdict={}",
                au.r2_dist_after_closure_m.map(|d| format!("{d:.2}m")),
                au.receiver_on_runner_side,
                au.physical_verdict
            );
        }
        if let Some(sl) = r2_slide {
            let takeoff_d = horiz_dist(sl.from, bag3);
            let entry_v = r2_trk
                .and_then(|trk| track_vel_before(trk, sl.t_leave))
                .map_or(7.5, |v| v.x.hypot(v.y));
            let phys_sl = simulate_slide_3b(
                if sl.head_first {
                    SlideStyle::HeadFirst
                } else {
                    SlideStyle::FeetFirst
                },
                takeoff_d,
                entry_v,
            );
            println!(
                "  R2 Slide: style={:?} takeoff_dist={:.2}m entry_v={:.2}m/s | phys_touch={:?} v_touch={:.2}m/s final_hip={:+.2}m lost_bag={} overslide={:.3}m",
                phys_sl.style,
                takeoff_d,
                entry_v,
                phys_sl.time_to_first_touch_s.map(|t| format!("{t:.3}s")),
                phys_sl.speed_at_touch_mps,
                phys_sl.final_hip_offset_m,
                phys_sl.lost_bag_contact,
                phys_sl.off_bag_overslide_m
            );
        }
    }
    summary.samples.push(sample);
}

fn scan_game(seed: u64, filter_play: Option<u32>, summary: &mut PhysicalSummary, verbose: bool) {
    let mut g = Game::new(seed, true);
    loop {
        let (step, choices) = capture_with_no_play(|| g.step_pitch());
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
        inspect_step_physical(seed, &step, &choices, bunt, summary, verbose);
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
            "Late high-speed feet-first slide (overslides bag!)",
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
        "\n2. Off-Bag Return vs. Anchored Stretch vs. Sweep Tag (25ms glove closure = {:.0}ms):",
        GLOVE_CLOSE_S * 1000.0
    );
    let bag3 = base_pos(3);
    for (label, rec_off, rec_vel, ball_off, r2_off, raw_rem) in [
        (
            "A. Moving toward 3B on catch (running out)",
            Vec3::new(-0.35, 0.55, 0.0),
            Vec3::new(1.5, -4.5, 0.0),
            Vec3::new(-0.30, 0.45, 1.15),
            Vec3::new(4.0, 4.0, 0.0),
            0.70,
        ),
        (
            "B. Slow shuffle off infield side, 0.35s left (shoe return)",
            Vec3::new(0.85, 0.05, 0.0),
            Vec3::new(0.90, 0.0, 0.0),
            Vec3::new(0.95, 0.05, 1.20),
            Vec3::new(2.0, 2.0, 0.0),
            0.35,
        ),
        (
            "C. Pulled 1.04m east at 1.15m/s, 0.133s left (260/230 regime)",
            Vec3::new(1.04, 0.07, 0.0),
            Vec3::new(1.13, -0.22, 0.0),
            Vec3::new(1.19, -0.08, 1.15),
            Vec3::new(0.74, 0.74, 0.0),
            0.133,
        ),
        (
            "D. Wild wide throw 2.2m off bag, 0.15s left (impossible)",
            Vec3::new(2.10, -0.60, 0.0),
            Vec3::new(2.80, -0.40, 0.0),
            Vec3::new(2.25, -0.65, 1.40),
            Vec3::new(0.80, 0.80, 0.0),
            0.15,
        ),
        (
            "E. High throw 2.45m z, 0.12s left (unreachable anchored)",
            Vec3::new(0.95, -0.20, 0.0),
            Vec3::new(1.20, 0.0, 0.0),
            Vec3::new(1.05, -0.20, 2.45),
            Vec3::new(0.70, 0.70, 0.0),
            0.12,
        ),
        (
            "F. Runner already touches during 25ms closure (impossible)",
            Vec3::new(0.55, 0.10, 0.0),
            Vec3::new(0.40, 0.0, 0.0),
            Vec3::new(0.60, 0.10, 1.10),
            Vec3::new(0.10, 0.10, 0.0),
            0.020,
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
        );
        println!(
            "  {:<58} post={:+.3}s shoe={:.3}s anch={} verdict={}",
            label,
            au.post_closure_time_s,
            au.min_shoe_touch_time_s,
            au.catch_within_anchored_stretch,
            au.physical_verdict
        );
    }

    println!("\n3. Slide-Lane Clearance (3B vs. R2 sliding down 2B->3B line):");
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
        (
            "Pulled into 2B-3B slide lane (+0.70, +0.65)",
            Vec3::new(0.70, 0.65, 0.0),
        ),
        (
            "Straddling bag center (0.00, 0.00)",
            Vec3::new(0.0, 0.0, 0.0),
        ),
    ] {
        let c = slide_lane_clearance_m(local_pos, 0.0);
        println!(
            "  {:<46} clearance={:+.3}m ({})",
            label,
            c,
            if c < 0.0 {
                format!("OVERLAP {:.0}mm", -c * 1000.0)
            } else {
                "clear".into()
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
        "Total genuine SS/P force feeds to 3B: {} | by thrower: {:?}",
        summary.total_ss_p_force, summary.by_thrower
    );
    println!("By Statcast throw class (outs / total):");
    for (k, (t, o)) in &summary.by_class {
        println!(
            "  {:<14} {:>3}/{:<3} ({:5.1}%)",
            k,
            o,
            t,
            100.0 * (*o as f64) / (*t).max(1) as f64
        );
    }
    println!(
        "Off-bag catches (>=0.60m hip dist): {} (outs: {}) | verdicts: {:?}",
        summary.off_bag_total, summary.off_bag_outs, summary.off_bag_verdicts
    );
    println!(
        "Slide-lane body corridor overlaps (<0m clearance at control): {}/{}",
        summary.lane_overlaps, summary.total_ss_p_force
    );
    println!(
        "R2 slides into third: {} (head-first: {}, feet-first: {})",
        summary.r2_slides_total,
        summary.r2_slides_head_first,
        summary
            .r2_slides_total
            .saturating_sub(summary.r2_slides_head_first)
    );
    println!("\nAll off-bag SS/P force feeds in sample:");
    for s in summary.samples.iter().filter(|s| s.off_bag) {
        println!(
            "  seed={} play={} {}->3B class={} z_ctrl={:.2}m lat={:+.2}m ball_d3={:.2}m rec_d={:.2}m v_to3={:+.2}m/s clear={:+.2}m out={} jog={} verdict={:?}",
            s.seed,
            s.play,
            s.thrower,
            s.throw_class.as_str(),
            s.z_at_ctrl_m,
            s.signed_lat_m,
            s.ball_dist_3b_m,
            s.rec_dist_ctrl_m,
            s.rec_v_to3_mps,
            s.slide_lane_clearance_m,
            s.out_at_3b,
            s.abandoned_jog_in,
            s.verdict
        );
    }
    Ok(())
}
