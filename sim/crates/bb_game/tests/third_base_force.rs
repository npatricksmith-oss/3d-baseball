//! Focused behavior-driven tests for the read-only third-base force study.
//!
//! Per AGENTS.md rule 9, every test finds plays by what happens in them (never by
//! hardcoding a seed + play number or freezing a particular outcome), checks all
//! matching plays, fails if none are found, and verifies that observing games with
//! `record = true` and `choice_trace::capture` leaves results byte-for-byte unchanged.

use bb_game::game::{Game, PitchStep};
use bb_game::live::choice_trace::{Choice, OptionEstimate, capture};
use bb_game::park;
use bb_game::play::base_pos;
use bb_game::weather::Conditions;
use bb_league::exhibition::exhibition;
use bb_math::Vec3;
use bb_rules::{DeadBall, Event, Input, OutKind, Touch};

#[allow(dead_code)]
#[path = "../examples/third_base_force/classify.rs"]
mod classify;

use classify::{
    ThirdRejectionReason, best_third_option, chosen_option, classify_feed_reception,
    classify_holder_decisions, classify_third_rejection, cli_first_seed,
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
fn cli_seed_matches_bb_cli_standard_second_set() {
    assert_eq!(cli_first_seed(0), 0);
    assert_eq!(cli_first_seed(1000), 1_000_003_000);
}
