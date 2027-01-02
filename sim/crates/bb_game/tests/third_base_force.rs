//! Focused behavior-driven tests for the read-only third-base force study.
//!
//! Per AGENTS.md rule 9, every test finds plays by what happens in them (never by
//! hardcoding a seed + play number or freezing a particular outcome), checks all
//! matching plays, fails if none are found, and verifies that observing games with
//! `record = true` and `choice_trace::capture` leaves results byte-for-byte unchanged.

use bb_game::game::{Game, PitchStep};
use bb_game::live::choice_trace::{
    Choice, ControlSnap, OptionEstimate, capture, capture_detailed, capture_with_no_play,
};
use bb_game::park;
use bb_game::play::base_pos;
use bb_game::weather::Conditions;
use bb_league::exhibition::exhibition;
use bb_math::Vec3;
use bb_physics::flight::{BallState, Knot, Trajectory};
use bb_rules::{DeadBall, Event, Input, OutKind, Touch};

#[path = "../examples/third_base_force/classify.rs"]
mod classify;

#[path = "../examples/third_base_physical/model.rs"]
mod physical_model;

use classify::{
    FeedCategory, PitcherMlbOutcome, PostControlBounds, RunnerFate3B, SlideTimingAtControl,
    ThirdRejectionReason, best_third_option, chosen_option, classify_feed_category,
    classify_feed_reception, classify_holder_decisions, classify_pitcher_mlb_throw,
    classify_receiver_post_control, classify_runner_fate_3b, classify_slide_timing_at_control,
    classify_third_rejection, classify_throw_zone_aligned, cli_first_seed, control_motion,
    find_control_snap, is_no_play_action,
};
use physical_model::{
    BAG_AXIS_TO_2B, SlideStyle, ThrowClass3B, audit_off_bag_return_3b, classify_throw_3b,
    simulate_slide_3b, slide_lane_clearance_m,
};

const GROUND_BALL_MAX_LAUNCH_DEG: f64 = 10.0;

fn is_eligible_1b_2b_fair_grounder(step: &PitchStep) -> bool {
    if step.batted.is_none() {
        return false;
    }
    let runners = step.viz.delivery.runners;
    if !(runners[0].is_some() && runners[1].is_some() && runners[2].is_none()) {
        return false;
    }
    let fair = step
        .rules_events
        .iter()
        .any(|e| matches!(e, Event::FairFoulDecided { fair: true }));
    if !fair {
        return false;
    }
    if step
        .rules_events
        .iter()
        .any(|e| matches!(e, Event::Catch { .. } | Event::InfieldFly { .. }))
    {
        return false;
    }
    let first_ground = step.facts.iter().find_map(|f| match *f {
        Input::BallTouched {
            t,
            what: Touch::Ground { .. },
        } => Some(t),
        _ => None,
    });
    let first_secure = step.facts.iter().find_map(|f| match *f {
        Input::GloveSecured { t, .. } => Some(t),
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
    if first_ground.is_none()
        || dead_air
        || first_secure.is_some_and(|ts| first_ground.is_some_and(|tg| tg > ts + 1e-6))
    {
        return false;
    }
    let launch_deg = step
        .record
        .batted
        .map(|(_, la, _)| la.to_degrees())
        .unwrap_or(90.0);
    launch_deg < GROUND_BALL_MAX_LAUNCH_DEG
}

fn first_secure(step: &PitchStep) -> Option<(f64, u16)> {
    step.facts.iter().find_map(|f| match *f {
        Input::GloveSecured { t, fielder, .. } => Some((t, fielder)),
        _ => None,
    })
}

fn classify_initial_group(step: &PitchStep, choices: &[Choice]) -> Option<&'static str> {
    let (t_sec, fid) = first_secure(step)?;
    let pos = (fid & 0x7f) as u8;
    let first_holder_choices: Vec<&Choice> = choices
        .iter()
        .filter(|c| c.action != "decide" && c.holder == fid && c.t >= t_sec - 1e-6)
        .collect();
    let first_choice = first_holder_choices.first().copied();

    let instant_3b_touch = pos == 5
        && step.facts.iter().any(|f| {
            matches!(
                *f,
                Input::BaseTouched {
                    t,
                    agent,
                    base: 3,
                    holding_ball: true
                } if agent == fid
                    && t >= t_sec - 1e-9
                    && t <= t_sec + 0.05
                    && first_choice.is_none_or(|c| t <= c.t + 1e-9)
            )
        });

    let touched_3b = step.facts.iter().any(|f| {
        matches!(
            *f,
            Input::BaseTouched {
                agent,
                base: 3,
                holding_ball: true,
                ..
            } if agent == fid
        )
    });

    let chain = classify_holder_decisions(
        Some((t_sec, fid)),
        Some(pos),
        instant_3b_touch,
        &first_holder_choices,
        touched_3b,
    );
    Some(match chain.initial_group {
        "group1_3b_carry" => "carry_3b",
        "group2_feed_3b" => "feed_3b",
        _ => "elsewhere",
    })
}

#[test]
fn observing_third_base_forces_leaves_standard_games_unchanged() {
    let (mut carries, mut feeds, mut elsewhere) = (0u32, 0u32, 0u32);
    let mut seeds_checked = 0u32;

    for seed in 0u64..80 {
        let mut g_obs = Game::new(seed, true);
        let mut saw_eligible = false;
        while let (Some(step), choices) = capture(|| g_obs.step_pitch()) {
            if !is_eligible_1b_2b_fair_grounder(&step) {
                continue;
            }
            saw_eligible = true;
            match classify_initial_group(&step, &choices) {
                Some("carry_3b") => carries += 1,
                Some("feed_3b") => feeds += 1,
                Some("elsewhere") => elsewhere += 1,
                _ => {}
            }
        }
        let res_obs = g_obs.finish();

        if saw_eligible {
            let mut g_plain = Game::new(seed, false);
            while g_plain.step_pitch().is_some() {}
            let res_plain = g_plain.finish();
            assert_eq!(
                res_obs.digest, res_plain.digest,
                "observing seed {seed} altered game digest"
            );
            assert_eq!(
                res_obs.log, res_plain.log,
                "observing seed {seed} altered game event log bytes"
            );
            seeds_checked += 1;
        }
        if carries >= 2 && feeds >= 2 && elsewhere >= 5 && seeds_checked >= 10 {
            break;
        }
    }

    assert!(
        carries >= 2,
        "expected at least 2 3B carries, found {carries}"
    );
    assert!(feeds >= 2, "expected at least 2 feeds to 3B, found {feeds}");
    assert!(
        elsewhere >= 5,
        "expected at least 5 decisions elsewhere, found {elsewhere}"
    );
    assert!(seeds_checked >= 10);
}

#[test]
fn observing_third_base_forces_leaves_exhibition_games_unchanged() {
    let (mut third_attempts, mut elsewhere, mut seeds_checked) = (0u32, 0u32, 0u32);

    for seed in 0u64..40 {
        let clubs = exhibition(seed).expect("exhibition rosters");
        let mut g_obs = Game::from_spec_park(
            seed,
            true,
            &clubs.spec,
            Conditions::default(),
            park::REFERENCE,
        )
        .expect("exhibition game");
        let mut saw_eligible = false;
        while let (Some(step), choices) = capture(|| g_obs.step_pitch()) {
            if !is_eligible_1b_2b_fair_grounder(&step) {
                continue;
            }
            saw_eligible = true;
            match classify_initial_group(&step, &choices) {
                Some("carry_3b") | Some("feed_3b") => third_attempts += 1,
                Some("elsewhere") => elsewhere += 1,
                _ => {}
            }
        }
        let res_obs = g_obs.finish();

        if saw_eligible {
            let mut g_plain = Game::from_spec_park(
                seed,
                false,
                &clubs.spec,
                Conditions::default(),
                park::REFERENCE,
            )
            .expect("plain exhibition game");
            while g_plain.step_pitch().is_some() {}
            let res_plain = g_plain.finish();
            assert_eq!(
                res_obs.digest, res_plain.digest,
                "observing exhibition seed {seed} altered digest"
            );
            assert_eq!(
                res_obs.log, res_plain.log,
                "observing exhibition seed {seed} altered log bytes"
            );
            seeds_checked += 1;
        }
        if third_attempts >= 2 && elsewhere >= 4 && seeds_checked >= 6 {
            break;
        }
    }

    assert!(
        third_attempts >= 2,
        "expected at least 2 third-base attempts in exhibitions, found {third_attempts}"
    );
    assert!(
        elsewhere >= 4,
        "expected at least 4 decisions elsewhere in exhibitions, found {elsewhere}"
    );
}

#[test]
fn third_base_force_calls_match_recorded_facts_and_force_status() {
    let mut eligible = 0u32;
    let mut force_outs_at_3b = 0u32;
    let mut choices_checked = 0u32;

    for seed in 0u64..60 {
        let mut g = Game::new(seed, true);
        while let (Some(step), choices) = capture(|| g.step_pitch()) {
            if !is_eligible_1b_2b_fair_grounder(&step) {
                continue;
            }
            eligible += 1;
            let r1_id = step.viz.delivery.runners[0].unwrap();
            let r2_id = step.viz.delivery.runners[1].unwrap();
            let batter_id = step.batter;

            let earliest_trailing_out = step
                .calls
                .iter()
                .filter(|c| c.runner == batter_id || c.runner == r1_id)
                .map(|c| c.t_out)
                .min_by(f64::total_cmp);

            // Check every choice record for structural consistency.
            for c in &choices {
                if let Some(sel) = c.selected_option {
                    assert!(
                        sel < c.options.len(),
                        "seed {seed} play {}: selected_option {sel} out of bounds ({})",
                        step.play,
                        c.options.len()
                    );
                }
                let holder_secured = step.facts.iter().any(|f| {
                    matches!(*f, Input::GloveSecured { t, fielder, .. } if fielder == c.holder && t <= c.t + 1e-6)
                });
                assert!(
                    holder_secured,
                    "seed {seed} play {}: choice by {} at {:.3}s without prior GloveSecured",
                    step.play, c.holder, c.t
                );
                choices_checked += 1;
            }

            // Check every out on the runner from 2nd at third base.
            for e in &step.rules_events {
                if let Event::RunnerOut {
                    runner,
                    base: 3,
                    kind,
                } = *e
                {
                    if runner != r2_id {
                        continue;
                    }
                    let call = step
                        .calls
                        .iter()
                        .find(|c| c.runner == r2_id && c.base == 3)
                        .expect("RunnerOut at 3B must have matching OutCall");
                    if kind == OutKind::Force {
                        force_outs_at_3b += 1;
                        let backed_by_fact = step.facts.iter().any(|f| match *f {
                            Input::BaseTouched {
                                t,
                                base: 3,
                                holding_ball: true,
                                ..
                            } => (t - call.t_out).abs() <= 1e-6,
                            Input::TagContact {
                                t,
                                runner,
                                holding_ball: true,
                                ..
                            } => runner == r2_id && (t - call.t_out).abs() <= 1e-6,
                            _ => false,
                        });
                        assert!(
                            backed_by_fact,
                            "seed {seed} play {}: Force out on R2 at 3B at {:.3}s lacked matching BaseTouched/TagContact fact",
                            step.play, call.t_out
                        );
                        if let Some(t_trail) = earliest_trailing_out {
                            assert!(
                                t_trail >= call.t_out - 1e-9,
                                "seed {seed} play {}: Force out on R2 at {:.3}s after trailing runner already out at {:.3}s",
                                step.play,
                                call.t_out,
                                t_trail
                            );
                        }
                    }
                }
            }
        }
        if eligible >= 40 && force_outs_at_3b >= 5 {
            break;
        }
    }

    assert!(
        eligible >= 40,
        "expected >=40 eligible plays, found {eligible}"
    );
    assert!(
        force_outs_at_3b >= 5,
        "expected >=5 force outs at 3B, found {force_outs_at_3b}"
    );
    assert!(choices_checked > 0);
}

#[test]
fn third_base_study_is_repeatable_for_same_seed() {
    let run = |seed: u64| {
        let mut g = Game::new(seed, true);
        let mut summary = Vec::new();
        while let (Some(step), choices) = capture(|| g.step_pitch()) {
            if is_eligible_1b_2b_fair_grounder(&step) {
                let first = choices
                    .iter()
                    .find(|c| c.action != "decide")
                    .map(|c| (c.holder, c.action, c.base, c.options.len()));
                summary.push((step.play, first, step.calls.len()));
            }
        }
        let res = g.finish();
        (res.digest, res.log, summary)
    };

    // Find the first seed that has at least one eligible 1st-&-2nd fair grounder.
    let mut tested = 0u32;
    for seed in 0u64..30 {
        let (d1, l1, s1) = run(seed);
        if s1.is_empty() {
            continue;
        }
        let (d2, l2, s2) = run(seed);
        assert_eq!(d1, d2);
        assert_eq!(l1, l2);
        assert_eq!(s1, s2);
        tested += 1;
        if tested >= 3 {
            break;
        }
    }
    assert!(tested >= 3, "expected at least 3 seeds with eligible plays");
}

fn synthetic_opt(
    base: u8,
    kind: &'static str,
    p_out: Option<f64>,
    value: Option<f64>,
    second_out_p: Option<f64>,
) -> OptionEstimate {
    OptionEstimate {
        runner: 10,
        base,
        kind,
        force: true,
        runner_at: 3.5,
        ball_at: 3.2,
        direct_at: Some(3.15),
        via_at: None,
        set_at: Some(3.2),
        receiver: Some(133),
        receiver_at: Some(2.6),
        p_out,
        weight: Some(1.1),
        value,
        through: false,
        distance: 15.0,
        second_out_p,
        second_ball_at: None,
    }
}

fn synthetic_choice(
    t: f64,
    holder: u16,
    action: &'static str,
    base: u8,
    options: Vec<OptionEstimate>,
    selected_option: Option<usize>,
) -> Choice {
    Choice {
        play: 1,
        t,
        until: t,
        ticks: 1,
        holder,
        possession: 1.0,
        from: Vec3::ZERO,
        outs: 0,
        inning: 1,
        batting: 0,
        score: [0, 0],
        action,
        base,
        through: false,
        runners: Vec::new(),
        selected_option,
        options,
    }
}

#[test]
fn classify_third_rejection_preserves_missing_estimate_and_dp_cutoff() {
    // Missing p_out must stay MissingEstimate rather than becoming 0.0 -> BelowGate.
    let missing = synthetic_opt(3, "throw", None, None, None);
    let chosen_2b = synthetic_opt(2, "throw", Some(0.95), Some(1.8), Some(0.80));
    let reason_missing = classify_third_rejection(&missing, Some(&chosen_2b));
    assert_eq!(reason_missing, ThirdRejectionReason::MissingEstimate);
    assert_eq!(reason_missing.as_str(), "missing_estimate");

    // chosen_option resolves selected_option cleanly and returns None on "return" actions.
    let ch = synthetic_choice(2.0, 134, "throw", 2, vec![chosen_2b.clone()], Some(0));
    assert_eq!(chosen_option(&ch).unwrap().base, 2);
    let ret = synthetic_choice(2.0, 135, "return", 2, vec![chosen_2b.clone()], None);
    assert!(chosen_option(&ret).is_none());

    // Non-finite p_out is also MissingEstimate.
    let nan_opt = synthetic_opt(3, "throw", Some(f64::NAN), Some(0.5), None);
    assert_eq!(
        classify_third_rejection(&nan_opt, Some(&chosen_2b)),
        ThirdRejectionReason::MissingEstimate
    );

    // best_third_option preserves a single option with value=None so MissingEstimate is surfaced,
    // and prefers a finite-value option when both exist.
    let only_missing = [missing.clone()];
    assert!(best_third_option(&only_missing).is_some());
    let mixed = [
        missing,
        synthetic_opt(3, "carry", Some(0.75), Some(0.82), None),
    ];
    assert_eq!(best_third_option(&mixed).unwrap().kind, "carry");

    // BelowGate at <= 0.30.
    let below = synthetic_opt(3, "throw", Some(0.30), Some(0.09), None);
    assert_eq!(
        classify_third_rejection(&below, Some(&chosen_2b)),
        ThirdRejectionReason::BelowGate
    );

    // Unified DP cutoff (> 0.30): second_out_p = 0.29 is NOT LostToDoublePlay; 0.31 IS.
    let playable_3b = synthetic_opt(3, "throw", Some(0.80), Some(0.70), None);
    let non_dp_choice = synthetic_opt(2, "throw", Some(0.99), Some(1.05), Some(0.29));
    let dp_choice = synthetic_opt(2, "throw", Some(0.99), Some(1.40), Some(0.31));
    assert_eq!(
        classify_third_rejection(&playable_3b, Some(&non_dp_choice)),
        ThirdRejectionReason::LostToHigherValue
    );
    assert_eq!(
        classify_third_rejection(&playable_3b, Some(&dp_choice)),
        ThirdRejectionReason::LostToDoublePlay
    );
}

#[test]
fn classify_feed_reception_handles_planned_receiver_who_never_gets_ball() {
    let bag3 = base_pos(3);
    let id_3b = 128 + 5;
    let id_ss = 128 + 6;
    let id_lf = 128 + 7;

    // 1. Wild throw never secured by anyone: actual_receiver_at_bag must be None, NOT 3B.
    let unrecovered = classify_feed_reception(Some(id_3b), None, bag3, id_lf);
    assert_eq!(unrecovered.planned_receiver, Some(id_3b));
    assert_eq!(unrecovered.actual_receiver_at_bag, None);
    assert_eq!(unrecovered.bag_control, None);
    assert_eq!(unrecovered.away_from_bag_secure, None);
    assert!(!unrecovered.planned_receiver_got_ball);
    assert!(!unrecovered.lf_backed_up);

    // 2. Errant throw gets past 3B and LF backs it up 14 m away.
    let lf_pos = Vec3::new(bag3.x - 10.0, bag3.y + 10.0, 0.0);
    let backed_up = classify_feed_reception(Some(id_3b), Some((4.8, id_lf, lf_pos)), bag3, id_lf);
    assert_eq!(backed_up.planned_receiver, Some(id_3b));
    assert_eq!(backed_up.actual_receiver_at_bag, None);
    assert_eq!(backed_up.bag_control, None);
    assert_eq!(backed_up.away_from_bag_secure, Some((4.8, id_lf, lf_pos)));
    assert!(!backed_up.planned_receiver_got_ball);
    assert!(backed_up.lf_backed_up);

    // 3. Another fielder (SS) catches the throw at third instead of planned 3B.
    let near_bag = Vec3::new(bag3.x + 0.5, bag3.y, 0.0);
    let other_at_bag =
        classify_feed_reception(Some(id_3b), Some((3.4, id_ss, near_bag)), bag3, id_lf);
    assert_eq!(other_at_bag.planned_receiver, Some(id_3b));
    assert_eq!(other_at_bag.actual_receiver_at_bag, Some(id_ss));
    assert_eq!(other_at_bag.bag_control, Some((3.4, near_bag)));
    assert!(!other_at_bag.planned_receiver_got_ball);
    assert!(!other_at_bag.lf_backed_up);

    // 4. Planned receiver (3B) cleanly secures the ball near the bag.
    let clean = classify_feed_reception(Some(id_3b), Some((3.2, id_3b, near_bag)), bag3, id_lf);
    assert_eq!(clean.actual_receiver_at_bag, Some(id_3b));
    assert!(clean.planned_receiver_got_ball);
}

#[test]
fn classify_holder_decisions_tracks_changed_decision_after_catch() {
    let id_3b = 128 + 5;
    let id_ss = 128 + 6;

    // 1. 3B starts carrying to 3rd, then switches to a 5-4-3 throw to 2nd without touching 3rd.
    let c1 = synthetic_choice(1.10, id_3b, "carry", 3, Vec::new(), None);
    let c2 = synthetic_choice(1.60, id_3b, "throw", 2, Vec::new(), None);
    let abandoned =
        classify_holder_decisions(Some((1.10, id_3b)), Some(5), false, &[&c1, &c2], false);
    assert_eq!(abandoned.initial_group, "group1_3b_carry");
    assert_eq!(abandoned.first_action, Some(("carry", 3)));
    assert_eq!(abandoned.final_action, Some(("throw", 2)));
    assert!(abandoned.changed_after_catch);
    assert!(abandoned.abandoned_3b_carry);

    // 2. 3B carries to 3rd, touches 3rd, then throws to 1st for a 5-3 DP (not abandoned).
    let c3 = synthetic_choice(2.10, id_3b, "throw", 1, Vec::new(), None);
    let dp_5_3 = classify_holder_decisions(Some((1.10, id_3b)), Some(5), false, &[&c1, &c3], true);
    assert_eq!(dp_5_3.initial_group, "group1_3b_carry");
    assert!(dp_5_3.changed_after_catch);
    assert!(!dp_5_3.abandoned_3b_carry);

    // 3. SS starts carrying to 2nd, then switches to throwing to 3rd.
    let s1 = synthetic_choice(1.80, id_ss, "carry", 2, Vec::new(), None);
    let s2 = synthetic_choice(2.30, id_ss, "throw", 3, Vec::new(), None);
    let switched =
        classify_holder_decisions(Some((1.80, id_ss)), Some(6), false, &[&s1, &s2], false);
    assert_eq!(switched.initial_group, "group3_elsewhere");
    assert_eq!(switched.first_action, Some(("carry", 2)));
    assert_eq!(switched.final_action, Some(("throw", 3)));
    assert!(switched.changed_after_catch);
    assert!(!switched.abandoned_3b_carry);

    // 4. Unchanged direct feed from SS to 3rd.
    let direct = classify_holder_decisions(Some((1.80, id_ss)), Some(6), false, &[&s2], false);
    assert_eq!(direct.initial_group, "group2_feed_3b");
    assert!(!direct.changed_after_catch);
}

#[test]
fn gather_motion_uses_the_fielder_even_when_the_ball_is_past_the_bag() {
    let bag = Vec3::ZERO;
    let snap = ControlSnap {
        play: 1,
        t: 2.0,
        possession: 2.0,
        receiver: 0x85,
        pos: [1.0, 0.0, 0.0],
        vel: [-2.0, 0.0, 0.5],
        ball_pos: [-0.3, 0.0, 0.1],
        ball_vel: [8.0, 1.0, 0.0],
        thrown_to: None,
        tag_gates: vec![],
    };
    let controls = [
        ControlSnap {
            receiver: 0x86,
            ..snap.clone()
        },
        ControlSnap {
            t: 1.0,
            ..snap.clone()
        },
        snap,
    ];
    let matched = find_control_snap(&controls, 0x85, 2.0).unwrap();
    assert_eq!((matched.receiver, matched.t), (0x85, 2.0));
    let motion = control_motion(matched, bag);
    assert_eq!(motion.pos.to_array(), [1.0, 0.0, 0.0]);
    assert_eq!(motion.ball_pos, [-0.3, 0.0, 0.1]);
    assert_eq!(motion.dist, 1.0);
    assert_eq!(motion.vel.norm(), 2.0);
    assert_eq!(motion.toward, 2.0);
    assert_eq!(control_motion(matched, motion.pos).toward, 0.0);
    assert!(find_control_snap(&controls, 0x85, 3.0).is_none());
}

#[test]
fn cli_seed_matches_bb_cli_standard_second_set() {
    assert_eq!(cli_first_seed(0), 0);
    assert_eq!(cli_first_seed(1000), 1_000_003_000);
}

#[test]
fn capture_with_no_play_reproduces_jog_in_without_changing_game_or_default_capture() {
    let mut jog_ins_seen = 0usize;
    let mut games_verified = 0usize;

    for seed in 0u64..15 {
        let mut g_np = Game::new(seed, true);
        let mut seed_jog_ins = 0usize;
        while let (Some(_step), choices) = capture_with_no_play(|| g_np.step_pitch()) {
            for c in &choices {
                if c.action == "jog_in" {
                    assert_eq!(c.base, 0);
                    assert_eq!(c.selected_option, None);
                    assert!(c.ticks >= 1);
                    seed_jog_ins += 1;
                }
            }
        }
        let res_np = g_np.finish();

        // Default `capture` must never emit no-play actions and must match plain game bytes.
        let mut g_def = Game::new(seed, false);
        while let (Some(_step), choices) = capture(|| g_def.step_pitch()) {
            assert!(
                choices.iter().all(|c| !is_no_play_action(c.action)),
                "seed {seed}: default capture emitted no-play action"
            );
        }
        let res_def = g_def.finish();

        assert_eq!(res_np.digest, res_def.digest, "seed {seed} digest mismatch");
        assert_eq!(res_np.log, res_def.log, "seed {seed} log mismatch");
        jog_ins_seen += seed_jog_ins;
        games_verified += 1;
        if jog_ins_seen >= 5 && games_verified >= 3 {
            break;
        }
    }
    assert!(
        jog_ins_seen >= 5,
        "expected >= 5 jog_in no-play decisions, found {jog_ins_seen}"
    );
    assert!(games_verified >= 3);
}

#[test]
fn classify_feed_category_separates_genuine_force_non_force_and_outfield() {
    let force_opt = synthetic_opt(3, "throw", Some(0.90), Some(0.95), None);
    let mut non_force_opt = force_opt.clone();
    non_force_opt.force = false;

    assert_eq!(
        classify_feed_category(6, Some(&force_opt)),
        FeedCategory::GenuineInfieldForce
    );
    assert_eq!(
        classify_feed_category(1, Some(&force_opt)),
        FeedCategory::GenuineInfieldForce
    );
    assert_eq!(
        classify_feed_category(6, Some(&non_force_opt)),
        FeedCategory::NonForceInfield
    );
    assert_eq!(
        classify_feed_category(6, None),
        FeedCategory::NonForceInfield
    );
    assert_eq!(
        classify_feed_category(7, Some(&force_opt)),
        FeedCategory::Outfield
    );
    assert_eq!(
        classify_feed_category(8, Some(&non_force_opt)),
        FeedCategory::Outfield
    );
}

#[test]
fn classify_pitcher_mlb_throw_enforces_exact_95_throw_eligibility() {
    let id_p = 128 + 1;
    let opt_3b = synthetic_opt(3, "throw", Some(0.99), Some(1.09), None);
    let opt_2b = synthetic_opt(2, "throw", Some(0.98), Some(1.50), Some(0.75));
    let throw_3 = synthetic_choice(2.0, id_p, "throw", 3, vec![opt_3b], Some(0));
    let throw_2 = synthetic_choice(2.0, id_p, "throw", 2, vec![opt_2b], Some(0));
    let jog_in = synthetic_choice(2.0, id_p, "jog_in", 0, Vec::new(), None);
    let carry_1 = synthetic_choice(2.0, id_p, "carry", 1, Vec::new(), None);

    // Eligible: 0 or 1 out, non-bunt, pitcher fields first, throws to 3B or 2B.
    assert_eq!(
        classify_pitcher_mlb_throw(0, false, Some(1), &[&throw_3]),
        PitcherMlbOutcome::Throw {
            base: 3,
            force: true
        }
    );
    assert_eq!(
        classify_pitcher_mlb_throw(1, false, Some(1), &[&throw_2]),
        PitcherMlbOutcome::Throw {
            base: 2,
            force: true
        }
    );
    // Eligible fielder but no actual throw (jog-in or carry): separated cleanly as NoThrow.
    assert_eq!(
        classify_pitcher_mlb_throw(0, false, Some(1), &[&jog_in]),
        PitcherMlbOutcome::NoThrow
    );
    assert_eq!(
        classify_pitcher_mlb_throw(1, false, Some(1), &[&carry_1]),
        PitcherMlbOutcome::NoThrow
    );
    // Ineligible: 2 outs, bunt, or non-pitcher.
    assert_eq!(
        classify_pitcher_mlb_throw(2, false, Some(1), &[&throw_3]),
        PitcherMlbOutcome::Ineligible
    );
    assert_eq!(
        classify_pitcher_mlb_throw(0, true, Some(1), &[&throw_3]),
        PitcherMlbOutcome::Ineligible
    );
    assert_eq!(
        classify_pitcher_mlb_throw(0, false, Some(6), &[&throw_3]),
        PitcherMlbOutcome::Ineligible
    );
}

#[test]
fn classify_receiver_post_control_detects_abandoned_jog_in_vs_carry_return() {
    let id_3b = 128 + 5;
    let mut rejected_carry = synthetic_opt(3, "carry", Some(0.03), Some(0.001), None);
    rejected_carry.runner_at = 3.60;
    rejected_carry.ball_at = 3.83;

    // 1. Genuine abandonment to jog_in on control tick before runner arrival (260/230 order).
    let mut jog = synthetic_choice(3.415, id_3b, "jog_in", 0, vec![rejected_carry], None);
    jog.possession = 3.415;
    let p1 = classify_receiver_post_control(
        &[jog.clone()],
        id_3b,
        3.415,
        PostControlBounds {
            target_out_at: None,
            target_touch_at: Some(3.548),
            receiver_release_at: None,
        },
    );
    assert!(p1.trace_observed);
    assert!(p1.abandoned_to_jog_in);
    assert!(!p1.temp_jog_then_return);
    assert!(!p1.retired_before_choice);
    assert_eq!(p1.first_action, Some("jog_in"));
    assert_eq!(p1.raw_first_action, Some("jog_in"));
    assert_eq!(p1.jog_in_at, Some(3.415));
    assert!(!p1.carry_to_3b);
    let (m, p_out) = p1.rejected_3b_carry.expect("rejected carry:3B captured");
    assert!((m - (-0.23)).abs() < 1e-6);
    assert_eq!(p_out, Some(0.03));

    // 2. Same-tick force out BEFORE holder_options (54/11 order): control, force out, and jog_in
    //    all share the same timestamp. The jog_in is post-out movement, NOT abandonment, while
    //    raw_first_action remains preserved for inspection.
    let mut same_tick_jog = synthetic_choice(3.370369, id_3b, "jog_in", 0, Vec::new(), None);
    same_tick_jog.possession = 3.370369;
    let p_same_out = classify_receiver_post_control(
        &[same_tick_jog],
        id_3b,
        3.370369,
        PostControlBounds {
            target_out_at: Some(3.370369),
            target_touch_at: None,
            receiver_release_at: None,
        },
    );
    assert!(!p_same_out.trace_observed);
    assert!(p_same_out.retired_before_choice);
    assert!(!p_same_out.abandoned_to_jog_in);
    assert_eq!(p_same_out.first_action, None);
    assert_eq!(p_same_out.raw_first_action, Some("jog_in"));
    assert_eq!(p_same_out.jog_in_at, None);

    // 3. Same-tick runner arrival in move_runners AFTER holder_act: a valid choice on the same
    //    tick as target_touch_at precedes the runner touch and MUST be retained (inclusive).
    let mut same_tick_arrival_jog = synthetic_choice(3.500, id_3b, "jog_in", 0, Vec::new(), None);
    same_tick_arrival_jog.possession = 3.500;
    let p_same_arrival = classify_receiver_post_control(
        &[same_tick_arrival_jog],
        id_3b,
        3.500,
        PostControlBounds {
            target_out_at: None,
            target_touch_at: Some(3.500),
            receiver_release_at: None,
        },
    );
    assert!(p_same_arrival.trace_observed);
    assert!(p_same_arrival.abandoned_to_jog_in);
    assert_eq!(p_same_arrival.first_action, Some("jog_in"));

    // 4. Same-tick throw release AFTER trace_choice("throw", ...): a throw choice on the exact
    //    release timestamp triggered the throw and MUST be retained (inclusive).
    let mut same_tick_throw = synthetic_choice(3.300, id_3b, "throw", 1, Vec::new(), None);
    same_tick_throw.possession = 3.200;
    let p_same_release = classify_receiver_post_control(
        &[same_tick_throw],
        id_3b,
        3.200,
        PostControlBounds {
            target_out_at: None,
            target_touch_at: Some(3.600),
            receiver_release_at: Some(3.300),
        },
    );
    assert!(p_same_release.trace_observed);
    assert!(!p_same_release.abandoned_to_jog_in);
    assert_eq!(p_same_release.first_action, Some("throw"));
    assert_eq!(p_same_release.threw_base, Some(1));

    // 5. Active carry return to 3B followed at target_out_at by run_on and later jog_in:
    //    post-out run_on/jog_in are excluded, carry is kept.
    let mut carry = synthetic_choice(3.114, id_3b, "carry", 3, Vec::new(), None);
    carry.possession = 3.114;
    let mut run_on = synthetic_choice(3.631, id_3b, "run_on", 0, Vec::new(), None);
    run_on.possession = 3.114;
    let mut late_jog = synthetic_choice(4.664, id_3b, "jog_in", 0, Vec::new(), None);
    late_jog.possession = 3.114;
    let p2 = classify_receiver_post_control(
        &[carry, run_on, late_jog],
        id_3b,
        3.114,
        PostControlBounds {
            target_out_at: Some(3.631),
            target_touch_at: None,
            receiver_release_at: None,
        },
    );
    assert!(p2.trace_observed);
    assert!(!p2.abandoned_to_jog_in);
    assert!(!p2.temp_jog_then_return);
    assert!(!p2.retired_before_choice);
    assert_eq!(p2.first_action, Some("carry"));
    assert_eq!(p2.raw_first_action, Some("carry"));
    assert!(p2.carry_to_3b);
    assert_eq!(p2.jog_in_at, None);

    // 6. Temporary jog followed by a carry return BEFORE the bound is NOT abandonment.
    let mut temp_jog = synthetic_choice(3.200, id_3b, "jog_in", 0, Vec::new(), None);
    temp_jog.possession = 3.200;
    let mut resumed_carry = synthetic_choice(3.250, id_3b, "carry", 3, Vec::new(), None);
    resumed_carry.possession = 3.200;
    let p3 = classify_receiver_post_control(
        &[temp_jog, resumed_carry],
        id_3b,
        3.200,
        PostControlBounds {
            target_out_at: Some(3.500),
            target_touch_at: None,
            receiver_release_at: None,
        },
    );
    assert!(p3.trace_observed);
    assert!(!p3.abandoned_to_jog_in);
    assert!(p3.temp_jog_then_return);
    assert!(p3.carry_to_3b);

    // 7. Different possession must be ignored, leaving missing trace explicitly unknown.
    let mut other_poss = synthetic_choice(3.415, id_3b, "jog_in", 0, Vec::new(), None);
    other_poss.possession = 2.000;
    let p4 = classify_receiver_post_control(
        &[other_poss],
        id_3b,
        3.415,
        PostControlBounds {
            target_out_at: None,
            target_touch_at: Some(3.600),
            receiver_release_at: None,
        },
    );
    assert!(!p4.trace_observed);
    assert!(!p4.retired_before_choice);
    assert_eq!(p4.first_action, None);
    assert_eq!(p4.raw_first_action, None);
    assert!(!p4.abandoned_to_jog_in);
}

#[test]
fn third_base_physical_model_separates_feasible_borderline_impossible_and_overslide() {
    let bag3 = base_pos(3);

    // 1. Running toward 3B with ample time: estimated step return fits window.
    let moving_in = audit_off_bag_return_3b(
        1.85,
        bag3,
        bag3 + Vec3::new(-0.35, 0.55, 0.0),
        Vec3::new(1.5, -4.5, 0.0),
        bag3 + Vec3::new(-0.30, 0.45, 1.15),
        Some(bag3 + Vec3::new(4.0, 4.0, 0.0)),
        Some(-BAG_AXIS_TO_2B * 5.0),
        Some(0.70),
        "call_margin_estimate",
    );
    assert_eq!(moving_in.physical_verdict, "est_step_return_within_window");
    assert_eq!(moving_in.r2_arrival_source, "call_margin_estimate");

    // 2. Pulled 1.04m east moving away with 0.133s raw left: estimated step exceeds post-25ms window,
    //    while ball coordinates sit inside the anchored stretch envelope estimate.
    let pulled = audit_off_bag_return_3b(
        1.85,
        bag3,
        bag3 + Vec3::new(1.04, 0.07, 0.0),
        Vec3::new(1.13, -0.22, 0.0),
        bag3 + Vec3::new(1.19, -0.08, 0.77),
        Some(bag3 + Vec3::new(0.74, 0.74, 0.0)),
        Some(-BAG_AXIS_TO_2B * 5.0),
        Some(0.133),
        "recorded_touch",
    );
    assert!(pulled.min_shoe_touch_time_s > pulled.post_closure_time_s.unwrap());
    assert!(pulled.catch_within_anchored_stretch);
    assert_eq!(
        pulled.physical_verdict,
        "est_step_exceeds_window_ball_in_stretch_envelope"
    );

    // 3. Runner touches during 25ms glove closure assumption: post-closure non-positive.
    let closure_beat = audit_off_bag_return_3b(
        1.85,
        bag3,
        bag3 + Vec3::new(0.55, 0.10, 0.0),
        Vec3::new(0.40, 0.0, 0.0),
        bag3 + Vec3::new(0.60, 0.10, 1.10),
        None,
        None,
        Some(0.020),
        "recorded_touch",
    );
    assert_eq!(
        closure_beat.physical_verdict,
        "est_post_closure_non_positive"
    );

    // 4. Missing R2 arrival stays explicitly unknown (never fabricated).
    let missing_r2 = audit_off_bag_return_3b(
        1.85,
        bag3,
        bag3 + Vec3::new(0.90, 0.10, 0.0),
        Vec3::new(0.80, 0.0, 0.0),
        bag3 + Vec3::new(0.95, 0.10, 1.10),
        None,
        None,
        None,
        "missing",
    );
    assert_eq!(missing_r2.post_closure_time_s, None);
    assert_eq!(missing_r2.r2_arrival_source, "missing");
    assert_eq!(
        missing_r2.physical_verdict,
        "r2_arrival_missing_estimate_only"
    );

    // 4b. Ball projecting inside the 45°-rotated bag footprint square gives 0.0 m footprint distance.
    let inside_bag_ball = audit_off_bag_return_3b(
        1.85,
        bag3,
        bag3 + Vec3::new(0.80, 0.0, 0.0),
        Vec3::new(1.45, 0.0, 0.0),
        bag3 + Vec3::new(0.10, -0.05, 1.15),
        None,
        None,
        Some(0.366),
        "recorded_touch",
    );
    assert!(
        inside_bag_ball.ball_dist_from_bag_footprint_m.abs() < 1e-9,
        "ball inside bag square must have 0.0m distance to bag footprint, got {}",
        inside_bag_ball.ball_dist_from_bag_footprint_m
    );

    // 5. Stay-on-base slide physics: clean stop vs short slide vs overslide pop-off.
    let clean_ff = simulate_slide_3b(SlideStyle::FeetFirst, 3.2, 7.8);
    assert!(clean_ff.time_to_first_touch_s.is_some());
    assert!(!clean_ff.lost_bag_contact);

    let short_ff = simulate_slide_3b(SlideStyle::FeetFirst, 4.6, 7.2);
    assert!(short_ff.time_to_first_touch_s.is_none());
    assert!(short_ff.lost_bag_contact);

    let overslide_hf = simulate_slide_3b(SlideStyle::HeadFirst, 1.8, 9.4);
    assert!(overslide_hf.time_to_first_touch_s.is_some());
    assert!(overslide_hf.lost_bag_contact);
    assert!(overslide_hf.off_bag_overslide_m > 0.2);

    // 6. Static 2D corridor geometry check separates off-line coordinates from 2B-3B line.
    assert!(slide_lane_clearance_m(Vec3::new(0.32, -0.32, 0.0), 0.0) > 0.0);
    assert!(slide_lane_clearance_m(Vec3::new(0.70, 0.65, 0.0), 0.0) < -0.2);

    // 7. Legacy scalar throw classification helper boundaries.
    assert_eq!(
        classify_throw_3b(None, 1.2, 0.4, 0.4),
        ThrowClass3B::OnTarget
    );
    assert_eq!(classify_throw_3b(None, 2.3, 0.2, 0.2), ThrowClass3B::High);
    assert_eq!(classify_throw_3b(None, 0.2, 0.2, 0.2), ThrowClass3B::Low);
    assert_eq!(
        classify_throw_3b(None, 1.2, 1.7, 1.7),
        ThrowClass3B::WideInfield
    );
    assert_eq!(
        classify_throw_3b(None, 1.2, -1.7, 1.7),
        ThrowClass3B::WideFoul
    );
    assert_eq!(
        classify_throw_3b(Some(2.5), 0.5, 0.2, 0.3),
        ThrowClass3B::Scoop
    );
    assert_eq!(
        classify_throw_3b(Some(5.5), 0.5, 0.2, 0.3),
        ThrowClass3B::Bounce
    );
    assert_eq!(classify_throw_3b(None, 1.2, 2.8, 2.8), ThrowClass3B::Beyond);
}

#[test]
fn classify_runner_fate_and_slide_timing_enforce_runner_base_attribution() {
    // Runner fate must attribute by base AND require a recorded 3B/home touch for safe at 3B+.
    assert_eq!(
        classify_runner_fate_3b(Some((3, OutKind::Force)), None, None, false),
        RunnerFate3B::ForcedOutAt3B
    );
    assert_eq!(
        classify_runner_fate_3b(Some((3, OutKind::Tag)), None, None, false),
        RunnerFate3B::TaggedOutAt3B
    );
    // Tag at 2B (e.g. 16/227, 1000003292/135) must NOT be counted as a tag at 3B.
    assert_eq!(
        classify_runner_fate_3b(Some((2, OutKind::Tag)), None, None, false),
        RunnerFate3B::OutOtherBase {
            base: 2,
            kind: OutKind::Tag
        }
    );
    // No retirement AND no recorded 3B touch must stay separate from safe_reached_3B_or_beyond.
    assert_eq!(
        classify_runner_fate_3b(None, None, None, false),
        RunnerFate3B::NoRetirementNo3BTouch
    );
    assert_eq!(
        classify_runner_fate_3b(None, Some(3.55), None, false),
        RunnerFate3B::SafeReached3BOrBeyond
    );
    assert_eq!(
        classify_runner_fate_3b(None, None, None, true),
        RunnerFate3B::SafeReached3BOrBeyond
    );

    // Slide timing relative to control separates no-slide, later start, truncated-at-out, and spanning.
    assert_eq!(
        classify_slide_timing_at_control(None, 3.0, true),
        SlideTimingAtControl::NoSlide
    );
    assert_eq!(
        classify_slide_timing_at_control(Some((3.20, 3.70, 3.60)), 3.0, false),
        SlideTimingAtControl::StartsAfterControl
    );
    assert_eq!(
        classify_slide_timing_at_control(Some((2.80, 3.00, f64::INFINITY)), 3.0, true),
        SlideTimingAtControl::TruncatedAtControlOutNoTouch
    );
    assert_eq!(
        classify_slide_timing_at_control(Some((3.065, 3.682, 3.548)), 3.415, false),
        SlideTimingAtControl::StrictlySpanningControl
    );
    assert_eq!(
        classify_slide_timing_at_control(Some((2.40, 2.90, 2.85)), 3.10, false),
        SlideTimingAtControl::EndedBeforeControl
    );
}

#[test]
fn classify_throw_zone_aligned_matches_first_base_rules() {
    let bag3 = base_pos(3);
    let from = Vec3::new(0.0, 18.288, 1.75); // pitcher mound
    let make_line = |p1: Vec3, t1: f64, stop: Option<usize>| Trajectory {
        knots: vec![
            Knot {
                t: 0.0,
                s: BallState {
                    r: from,
                    v: (p1 - from) * (1.0 / t1),
                    w: Vec3::ZERO,
                },
            },
            Knot {
                t: t1,
                s: BallState {
                    r: p1,
                    v: (p1 - from) * (1.0 / t1),
                    w: Vec3::ZERO,
                },
            },
        ],
        stop,
        apex_z: from.z.max(p1.z),
        apex_t: 0.0,
    };

    // On Target crossing 8-ft circle at chest height.
    let on_target = make_line(Vec3::new(bag3.x, bag3.y, 1.2), 0.6, None);
    let (k, z, wide, short) = classify_throw_zone_aligned(from, &on_target, bag3, 0.6);
    assert_eq!(k, "On Target");
    assert!(!short && z > 1.0 && z < 2.0 && wide.abs() < 0.2);

    // High (> 7 ft = 2.1336 m) and Low (< 1 ft = 0.3048 m) at 8-ft circle entry.
    let high = make_line(Vec3::new(bag3.x, bag3.y, 2.5), 0.6, None);
    assert_eq!(
        classify_throw_zone_aligned(from, &high, bag3, 0.6).0,
        "High"
    );
    let low_from = Vec3::new(0.0, 18.288, 0.25);
    let low = Trajectory {
        knots: vec![
            Knot {
                t: 0.0,
                s: BallState {
                    r: low_from,
                    v: Vec3::ZERO,
                    w: Vec3::ZERO,
                },
            },
            Knot {
                t: 0.6,
                s: BallState {
                    r: Vec3::new(bag3.x, bag3.y, 0.20),
                    v: Vec3::ZERO,
                    w: Vec3::ZERO,
                },
            },
        ],
        stop: None,
        apex_z: 0.25,
        apex_t: 0.0,
    };
    assert_eq!(
        classify_throw_zone_aligned(low_from, &low, bag3, 0.6).0,
        "Low"
    );

    // Wide (> 5 ft = 1.524 m, <= 8 ft = 2.4384 m) at 8-ft circle.
    let wide_tr = make_line(Vec3::new(bag3.x, bag3.y + 1.9, 1.2), 0.6, None);
    assert_eq!(
        classify_throw_zone_aligned(from, &wide_tr, bag3, 0.6).0,
        "Wide"
    );

    // Scoop (bounces before 8-ft circle, <= 15 ft = 4.572 m from bag) vs Bounce (> 15 ft).
    let dir_to_from = (from - bag3).reject(Vec3::Z).normalized();
    let scoop_pt = bag3 + dir_to_from * 3.5 + Vec3::Z * 0.037;
    let scoop = make_line(scoop_pt, 0.5, Some(0));
    assert_eq!(
        classify_throw_zone_aligned(from, &scoop, bag3, 0.6).0,
        "Scoop"
    );
    let bounce_pt = bag3 + dir_to_from * 6.0 + Vec3::Z * 0.037;
    let bounce = make_line(bounce_pt, 0.4, Some(0));
    assert_eq!(
        classify_throw_zone_aligned(from, &bounce, bag3, 0.6).0,
        "Bounce"
    );

    // Beyond: misses 8-ft cylinder completely.
    let beyond = make_line(Vec3::new(bag3.x, bag3.y + 4.0, 1.5), 0.6, None);
    assert_eq!(
        classify_throw_zone_aligned(from, &beyond, bag3, 0.6).0,
        "Beyond"
    );
}

#[test]
fn capture_detailed_matches_choice_from_and_preserves_parity_and_default_capture() {
    let mut matched_choice_controls = 0usize;
    let mut controls_without_choice = 0usize;
    let mut throw_flights_seen = 0usize;
    let mut tag_gates_seen = 0usize;
    let mut same_tick_force_outs_checked = 0usize;

    for seed in 0..5u64 {
        let mut g_det = Game::new(seed, true);
        while let (Some(step), trace) = capture_detailed(|| g_det.step_pitch()) {
            throw_flights_seen += trace.throws.len();
            // Every GloveSecured fact in live play must have a pre-move ControlSnap.
            for f in &step.facts {
                if let Input::GloveSecured { t, fielder, .. } = *f {
                    let snap = find_control_snap(&trace.controls, fielder, t).unwrap_or_else(|| {
                        panic!("seed {seed} play {}: missing ControlSnap for fielder {fielder} at t={t}", step.play)
                    });
                    assert!((snap.possession - t).abs() <= 1e-9);
                    tag_gates_seen += snap.tag_gates.len();
                    let matching_choice = trace.choices.iter().find(|c| {
                        c.action != "decide"
                            && c.holder == fielder
                            && (c.t - t).abs() <= 1e-6
                            && (c.possession - t).abs() <= 1e-6
                    });
                    if let Some(ch) = matching_choice {
                        let d = (Vec3::new(snap.pos[0], snap.pos[1], snap.pos[2]) - ch.from).norm();
                        assert!(
                            d < 1e-9,
                            "seed {seed} play {}: ControlSnap.pos {:?} != Choice.from {:?} (diff {d})",
                            step.play,
                            snap.pos,
                            ch.from
                        );
                        matched_choice_controls += 1;
                    } else {
                        controls_without_choice += 1;
                    }

                    // Live event-order check: whenever control and a force out happen on the exact
                    // same tick, post-out jog_in must never be classified as abandonment.
                    if let Some(call) = step.calls.iter().find(|cl| (cl.t_out - t).abs() <= 1e-6) {
                        let pc = classify_receiver_post_control(
                            &trace.choices,
                            fielder,
                            t,
                            PostControlBounds {
                                target_out_at: Some(call.t_out),
                                target_touch_at: None,
                                receiver_release_at: None,
                            },
                        );
                        assert!(
                            !pc.abandoned_to_jog_in && pc.retired_before_choice,
                            "seed {seed} play {}: same-tick out at t={t} misclassified as abandoned ({pc:?})",
                            step.play
                        );
                        same_tick_force_outs_checked += 1;
                    }
                }
            }
        }
        let res_det = g_det.finish();

        // Plain game with recording & capture disabled must match byte-for-byte.
        let mut g_plain = Game::new(seed, false);
        while g_plain.step_pitch().is_some() {}
        let res_plain = g_plain.finish();

        assert_eq!(res_det.digest, res_plain.digest, "seed {seed} digest drift");
        assert_eq!(res_det.log, res_plain.log, "seed {seed} log drift");
    }

    assert!(
        matched_choice_controls >= 20,
        "expected >= 20 matched choice controls, got {matched_choice_controls}"
    );
    assert!(
        controls_without_choice >= 1,
        "expected ControlSnap to also cover catches without a catch-tick Choice"
    );
    assert!(
        throw_flights_seen >= 20,
        "expected >= 20 captured throw flights"
    );
    assert!(
        tag_gates_seen >= 20,
        "expected >= 20 captured per-runner tag gates"
    );
    assert!(
        same_tick_force_outs_checked >= 10,
        "expected >= 10 same-tick force outs checked, got {same_tick_force_outs_checked}"
    );
}
