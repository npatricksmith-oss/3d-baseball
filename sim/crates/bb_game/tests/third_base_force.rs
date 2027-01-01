//! Focused behavior-driven tests for the read-only third-base force study.
//!
//! Per AGENTS.md rule 9, every test finds plays by what happens in them (never by
//! hardcoding a seed + play number or freezing a particular outcome), checks all
//! matching plays, fails if none are found, and verifies that observing games with
//! `record = true` and `choice_trace::capture` leaves results byte-for-byte unchanged.

use bb_game::game::{Game, PitchStep};
use bb_game::live::choice_trace::{Choice, capture};
use bb_game::park;
use bb_game::weather::Conditions;
use bb_league::exhibition::exhibition;
use bb_rules::{DeadBall, Event, Input, OutKind, Touch};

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
    let first_choice = choices
        .iter()
        .find(|c| c.action != "decide" && c.holder == fid && c.t >= t_sec - 1e-6);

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

    if instant_3b_touch
        || (pos == 5 && first_choice.is_some_and(|c| c.action.contains("carry") && c.base == 3))
    {
        Some("carry_3b")
    } else if first_choice.is_some_and(|c| c.action == "throw" && c.base == 3) {
        Some("feed_3b")
    } else {
        Some("elsewhere")
    }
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
