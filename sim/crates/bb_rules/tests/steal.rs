//! The steal on a pitch not put in play (rules-spec §8): a runner who left his base with the
//! pitch keeps running unless the ball is dead or the call awards him the base; he is safe on
//! touching the base ahead, out on a tag off a base, and the next plate appearance waits for
//! the play.

use bb_rules::*;

fn pitch(st: &mut RulesState, in_zone: bool, swung: bool, left: Option<(AgentId, Base)>) -> Vec<Event> {
    let mut ev = step(st, &Input::PitchDelivered { t: 0.0 });
    if let Some((agent, base)) = left {
        ev.extend(step(st, &Input::BaseLeft { t: -1.1, agent, base }));
    }
    ev.extend(step(st, &Input::PitchCrossed { t: 0.42, in_zone, bounced: false }));
    ev.extend(step(st, &Input::SwingMeasured { t: 0.45, swung }));
    ev
}

/// Game started, the leadoff man walked (on first), the next batter at 3-2 with `outs` out.
fn runner_on_first_full_count(outs: u8) -> (RulesState, AgentId) {
    let mut st = RulesState::default_fixture();
    step(&mut st, &Input::StartGame);
    let runner = st.batter;
    for _ in 0..4 {
        pitch(&mut st, false, false, None);
    }
    assert_eq!(st.bases[0], Some(runner));
    st.outs = outs;
    for _ in 0..3 {
        pitch(&mut st, false, false, None);
    }
    for _ in 0..2 {
        pitch(&mut st, true, false, None);
    }
    assert_eq!((st.balls, st.strikes), (3, 2));
    (st, runner)
}

#[test]
fn strike_three_leaves_him_stealing_and_the_next_batter_waits() {
    let (mut st, runner) = runner_on_first_full_count(0);
    let batter = st.batter;
    let ev = pitch(&mut st, true, true, Some((runner, 1)));
    assert!(ev.contains(&Event::RunnerOut { runner: batter, base: 0, kind: OutKind::Strikeout }));
    assert!(matches!(st.play, PlayState::Steal(_)), "{:?}", st.play);
    assert!(!ev.iter().any(|e| matches!(e, Event::PlateAppearanceStarted { .. })), "{ev:?}");
    let ev = step(&mut st, &Input::BaseTouched { t: 2.3, agent: runner, base: 2, holding_ball: false });
    assert_eq!(ev[0], Event::RunnerAdvanced { runner, from: 1, to: 2, cause: AdvanceCause::Steal });
    assert!(matches!(ev[1], Event::PlateAppearanceStarted { .. }));
    assert_eq!(st.bases, [None, Some(runner), None]);
    assert_eq!((st.outs, st.play.clone()), (1, PlayState::Dead));
}

#[test]
fn caught_stealing_on_strike_three_with_one_out_ends_the_inning() {
    let (mut st, runner) = runner_on_first_full_count(1);
    let next = st.lineup[0][2];
    pitch(&mut st, true, true, Some((runner, 1)));
    let ev = step(&mut st, &Input::TagContact { t: 2.2, fielder: 0x0184, runner, holding_ball: true });
    assert_eq!(ev[0], Event::RunnerOut { runner, base: 2, kind: OutKind::Tag });
    assert!(matches!(ev[1], Event::HalfInningEnded { runs: 0, left_on_base: 0 }), "{ev:?}");
    assert_eq!(st.half, Half::Bottom);
    // The strikeout completed his plate appearance: the next man leads off the next inning.
    assert_eq!(st.next_up[0], 2);
    assert_eq!(st.lineup[0][st.next_up[0]], next);
}

#[test]
fn swinging_strike_three_off_the_batter_kills_the_steal() {
    let (mut st, runner) = runner_on_first_full_count(1);
    let batter = st.batter;
    step(&mut st, &Input::PitchDelivered { t: 0.0 });
    step(&mut st, &Input::BaseLeft { t: -1.0, agent: runner, base: 1 });
    step(&mut st, &Input::BallTouched { t: 0.4, what: Touch::Batter });
    let ev = step(&mut st, &Input::SwingMeasured { t: 0.45, swung: true });
    assert!(ev.contains(&Event::RunnerOut { runner: batter, base: 0, kind: OutKind::Strikeout }));
    assert_eq!(st.play, PlayState::Dead);
    assert_eq!((st.half, st.outs), (Half::Top, 2));
    assert_eq!(st.bases, [Some(runner), None, None]);
}

#[test]
fn ball_four_sends_him_on_and_a_ball_in_play_ends_the_steal() {
    let (mut st, runner) = runner_on_first_full_count(0);
    let ev = pitch(&mut st, false, false, Some((runner, 1)));
    assert!(ev.contains(&Event::RunnerAdvanced { runner, from: 1, to: 2, cause: AdvanceCause::Walk }));
    assert_eq!(st.play, PlayState::Dead);

    let (mut st, runner) = runner_on_first_full_count(0);
    let mut ev = step(&mut st, &Input::PitchDelivered { t: 0.0 });
    ev.extend(step(&mut st, &Input::BaseLeft { t: -1.1, agent: runner, base: 1 }));
    ev.extend(step(&mut st, &Input::BatContact { t: 0.41 }));
    // (A batted ball: the live play takes over; nothing of the steal remains.)
    assert!(matches!(st.play, PlayState::Live(_)));
}

#[test]
fn a_runner_not_tagged_or_touching_is_back_on_his_base_at_the_end() {
    let (mut st, runner) = runner_on_first_full_count(0);
    pitch(&mut st, true, true, Some((runner, 1)));
    step(&mut st, &Input::PlayEndCheck { t: 5.0 });
    assert_eq!(st.bases, [Some(runner), None, None]);
    assert_eq!((st.outs, st.play.clone()), (1, PlayState::Dead));
}

#[test]
fn returning_is_not_attempting_a_steal() {
    let (mut st, r) = runner_on_first_full_count(2);
    let next = st.next_up[0];
    for tag in [None, Some(1.0), Some(1.01)] {
        assert_eq!(pickoff(&mut st, r, 1, 1.0, tag), [Event::Pickoff { runner: r, base: 1, out: false }]);
        assert_eq!((st.outs, st.balls, st.strikes, st.bases[0]), (2, 3, 2, Some(r)));
    }
    let ev = pickoff(&mut st, r, 1, 1.0, Some(0.99));
    assert!(ev.contains(&Event::RunnerOut { runner: r, base: 1, kind: OutKind::Tag }));
    assert_eq!(st.half, Half::Bottom);
    assert_eq!(st.next_up[0], next);
}

fn double_steal() -> RulesState {
    let (mut st, _) = runner_on_first_full_count(0);
    st.bases[1] = Some(9);
    st.play = PlayState::Steal(StealPlay { runners: st.bases, ..Default::default() });
    st
}

fn arrive(st: &mut RulesState, agent: AgentId, base: Base, cause: AdvanceCause) {
    let ev = step(st, &Input::BaseTouched { t: 2.5, agent, base, holding_ball: false });
    assert!(ev.contains(&Event::RunnerAdvanced { runner: agent, from: base-1, to: base, cause }), "{ev:?}");
}

#[test]
fn both_steal_if_both_safe() {
    let mut st = double_steal();
    let r = st.bases[0].unwrap();
    arrive(&mut st, 9, 3, AdvanceCause::Steal);
    arrive(&mut st, r, 2, AdvanceCause::Steal);
    assert_eq!(st.bases, [None, Some(r), Some(9)]);
}

#[test]
fn no_steal_for_trailer_when_lead_is_tagged() {
    let mut st = double_steal();
    let r = st.bases[0].unwrap();
    step(&mut st, &Input::TagContact { t: 2.3, fielder: 0x185, runner: 9, holding_ball: true });
    arrive(&mut st, r, 2, AdvanceCause::FieldersChoice);
    assert_eq!((st.outs, st.bases), (1, [None, Some(r), None]));
}

#[test]
fn indifference_is_a_fielders_choice() {
    let (mut st, r) = runner_on_first_full_count(0);
    st.play = PlayState::Steal(StealPlay { runners: st.bases, fielders_choice: true, ..Default::default() });
    arrive(&mut st, r, 2, AdvanceCause::FieldersChoice);
}

#[test]
fn throw_from_rubber_out_of_play_awards_one_even_to_other_runners() {
    let (mut st, r) = runner_on_first_full_count(0);
    st.bases[2] = Some(9);
    let ev = running_overthrow(&mut st);
    assert!(ev.contains(&Event::RunScored { runner: 9 }));
    assert!(ev.contains(&Event::RunnerAdvanced { runner: r, from: 1, to: 2, cause: AdvanceCause::Error }));
    assert_eq!(st.bases, [None, Some(r), None]);
    assert_eq!((st.balls, st.strikes), (3, 2));
}

#[test]
fn catchers_throw_out_of_play_two_bases_only_one_is_a_steal() {
    let mut st = double_steal();
    let r = st.bases[0].unwrap();
    let ev = running_overthrow(&mut st);
    assert!(ev.contains(&Event::RunScored { runner: 9 }));
    assert!(ev.contains(&Event::RunnerAdvanced { runner: r, from: 1, to: 2, cause: AdvanceCause::Steal }));
    assert!(ev.contains(&Event::RunnerAdvanced { runner: r, from: 2, to: 3, cause: AdvanceCause::Error }));
    assert_eq!(st.bases, [None, None, Some(r)]);
}

#[test]
fn ball_four_overthrow_awards_the_batter_second_from_home() {
    let (mut st, runner) = runner_on_first_full_count(0);
    st.bases = [None, Some(runner), None];
    let batter = st.batter;
    let walk = pitch(&mut st, false, false, Some((runner, 2)));
    assert!(walk.contains(&Event::RunnerAdvanced { runner: batter, from: 0, to: 1, cause: AdvanceCause::Walk }));
    let ev = running_overthrow(&mut st);
    assert!(ev.contains(&Event::RunnerAdvanced { runner, from: 2, to: 3, cause: AdvanceCause::Steal }));
    assert!(ev.contains(&Event::RunScored { runner }));
    assert!(ev.contains(&Event::RunnerAdvanced { runner: batter, from: 1, to: 2, cause: AdvanceCause::Error }));
    assert_eq!(st.bases, [None, Some(batter), None]);
    assert_ne!(st.batter, batter);
}

#[test]
fn hit_batter_stops_even_an_unforced_steal() {
    let (mut st, r) = runner_on_first_full_count(0);
    st.bases = [None, Some(r), None];
    step(&mut st, &Input::PitchDelivered { t: 0.0 });
    step(&mut st, &Input::BaseLeft { t: -1.0, agent: r, base: 2 });
    step(&mut st, &Input::BallTouched { t: 0.4, what: Touch::Batter });
    step(&mut st, &Input::SwingMeasured { t: 0.45, swung: false });
    assert_eq!(st.play, PlayState::Dead);
    assert_eq!(st.bases[1], Some(r));
}

fn bounced_third_strike(st: &mut RulesState, left: Option<(AgentId, Base)>) -> Vec<Event> {
    let mut ev = step(st, &Input::PitchDelivered { t: 0.0 });
    if let Some((agent, base)) = left {
        ev.extend(step(
            st,
            &Input::BaseLeft {
                t: -1.1,
                agent,
                base,
            },
        ));
    }
    ev.extend(step(
        st,
        &Input::PitchCrossed {
            t: 0.42,
            in_zone: false,
            bounced: true,
        },
    ));
    ev.extend(step(
        st,
        &Input::SwingMeasured {
            t: 0.45,
            swung: true,
        },
    ));
    ev
}

#[test]
fn uncaught_third_strike_first_open_lets_batter_reach_safely() {
    let mut st = RulesState::default_fixture();
    step(&mut st, &Input::StartGame);
    st.strikes = 2;
    let batter = st.batter;
    let ev = bounced_third_strike(&mut st, None);
    assert!(ev.contains(&Event::PlateAppearanceEnded {
        batter,
        result: PaResult::Strikeout
    }));
    assert!(!ev.iter().any(|e| matches!(e, Event::RunnerOut { .. })));
    assert!(matches!(st.play, PlayState::Steal(sp) if sp.batter_runner == Some(batter)));

    let ev = step(
        &mut st,
        &Input::BaseTouched {
            t: 4.5,
            agent: batter,
            base: 1,
            holding_ball: false,
        },
    );
    assert!(ev.contains(&Event::RunnerAdvanced {
        runner: batter,
        from: 0,
        to: 1,
        cause: AdvanceCause::OnPlay
    }));
    assert!(
        ev.iter()
            .any(|e| matches!(e, Event::PlateAppearanceStarted { .. }))
    );
    assert_eq!(
        (st.outs, st.bases[0], st.play.clone()),
        (0, Some(batter), PlayState::Dead)
    );
    assert_ne!(st.batter, batter);
}

#[test]
fn uncaught_third_strike_force_and_tag_at_first_retire_the_batter() {
    for by_tag in [false, true] {
        let mut st = RulesState::default_fixture();
        step(&mut st, &Input::StartGame);
        st.strikes = 2;
        let batter = st.batter;
        bounced_third_strike(&mut st, None);
        let ev = if by_tag {
            step(
                &mut st,
                &Input::TagContact {
                    t: 1.9,
                    fielder: 0x0182,
                    runner: batter,
                    holding_ball: true,
                },
            )
        } else {
            step(
                &mut st,
                &Input::BaseTouched {
                    t: 1.9,
                    agent: 0x0183,
                    base: 1,
                    holding_ball: true,
                },
            )
        };
        assert_eq!(
            ev[0],
            Event::RunnerOut {
                runner: batter,
                base: 1,
                kind: OutKind::Strikeout
            }
        );
        assert_eq!(
            (st.outs, st.bases[0], st.play.clone()),
            (1, None, PlayState::Dead)
        );
        assert_ne!(st.batter, batter);
    }
}

#[test]
fn uncaught_third_strike_with_first_occupied_and_less_than_two_outs_is_out() {
    let (mut st, runner) = runner_on_first_full_count(1);
    let batter = st.batter;
    let ev = bounced_third_strike(&mut st, None);
    assert!(ev.contains(&Event::RunnerOut {
        runner: batter,
        base: 0,
        kind: OutKind::Strikeout
    }));
    assert_eq!(st.outs, 2);
    assert_eq!(st.bases[0], Some(runner));
    assert_eq!(st.play, PlayState::Dead);
}

#[test]
fn uncaught_third_strike_two_outs_bases_loaded_forces_run_only_if_safe() {
    // Batter safe at first: forced runner on third scores.
    let (mut st, r1) = runner_on_first_full_count(2);
    st.bases[1] = Some(10);
    st.bases[2] = Some(11);
    let batter = st.batter;
    bounced_third_strike(&mut st, None);
    let ev = step(
        &mut st,
        &Input::BaseTouched {
            t: 4.5,
            agent: batter,
            base: 1,
            holding_ball: false,
        },
    );
    assert!(ev.contains(&Event::RunnerAdvanced {
        runner: 11,
        from: 3,
        to: 4,
        cause: AdvanceCause::OnPlay
    }));
    assert!(ev.contains(&Event::RunScored { runner: 11 }));
    assert_eq!(st.bases, [Some(batter), Some(r1), Some(10)]);
    assert_eq!(st.score()[0], 1);

    // Batter out at first: third out ends the half and no run scores.
    let (mut st, _) = runner_on_first_full_count(2);
    st.bases[1] = Some(10);
    st.bases[2] = Some(11);
    let batter = st.batter;
    bounced_third_strike(&mut st, None);
    let ev = step(
        &mut st,
        &Input::BaseTouched {
            t: 1.9,
            agent: 0x0183,
            base: 1,
            holding_ball: true,
        },
    );
    assert_eq!(
        ev[0],
        Event::RunnerOut {
            runner: batter,
            base: 1,
            kind: OutKind::Strikeout
        }
    );
    assert!(matches!(
        ev[1],
        Event::HalfInningEnded {
            runs: 0,
            left_on_base: 3
        }
    ));
    assert_eq!(st.score()[0], 0);
}

#[test]
fn uncaught_third_strike_holds_stealing_home_run_until_batter_is_resolved() {
    // Out at first wipes out the run even if the runner touched home first (OBR 5.08(a)).
    let mut st = RulesState::default_fixture();
    step(&mut st, &Input::StartGame);
    st.outs = 2;
    st.strikes = 2;
    st.bases[2] = Some(12);
    bounced_third_strike(&mut st, Some((12, 3)));
    let ev = step(
        &mut st,
        &Input::BaseTouched {
            t: 1.5,
            agent: 12,
            base: 4,
            holding_ball: false,
        },
    );
    assert!(
        !ev.iter().any(|e| matches!(
            e,
            Event::RunScored { .. }
                | Event::RunnerAdvanced {
                    runner: 12,
                    to: 4,
                    ..
                }
        )),
        "{ev:?}"
    );
    let ev = step(
        &mut st,
        &Input::BaseTouched {
            t: 1.9,
            agent: 0x0183,
            base: 1,
            holding_ball: true,
        },
    );
    assert!(
        matches!(
            ev[1],
            Event::HalfInningEnded {
                runs: 0,
                left_on_base: 1
            }
        ),
        "{ev:?}"
    );
    assert_eq!(st.score()[0], 0);

    // Safe at first releases the pending advance and run.
    let mut st = RulesState::default_fixture();
    step(&mut st, &Input::StartGame);
    st.outs = 2;
    st.strikes = 2;
    st.bases[2] = Some(12);
    let batter = st.batter;
    bounced_third_strike(&mut st, Some((12, 3)));
    let ev = step(
        &mut st,
        &Input::BaseTouched {
            t: 1.5,
            agent: 12,
            base: 4,
            holding_ball: false,
        },
    );
    assert!(
        !ev.iter().any(|e| matches!(
            e,
            Event::RunScored { .. }
                | Event::RunnerAdvanced {
                    runner: 12,
                    to: 4,
                    ..
                }
        )),
        "{ev:?}"
    );
    let ev = step(
        &mut st,
        &Input::BaseTouched {
            t: 4.5,
            agent: batter,
            base: 1,
            holding_ball: false,
        },
    );
    let adv_idx = ev.iter().position(|e| {
        matches!(
            e,
            Event::RunnerAdvanced {
                runner: 12,
                from: 3,
                to: 4,
                cause: AdvanceCause::Steal
            }
        )
    });
    let run_idx = ev
        .iter()
        .position(|e| matches!(e, Event::RunScored { runner: 12 }));
    assert!(
        adv_idx.is_some() && run_idx.is_some() && adv_idx < run_idx,
        "{ev:?}"
    );
    assert_eq!(st.score()[0], 1);
}

#[test]
fn uncaught_third_strike_overthrow_and_hit_batter_follow_obr() {
    // Wild throw out of play awards batter second base on an error.
    let mut st = RulesState::default_fixture();
    step(&mut st, &Input::StartGame);
    st.strikes = 2;
    let batter = st.batter;
    bounced_third_strike(&mut st, None);
    let ev = running_overthrow(&mut st);
    assert!(ev.contains(&Event::RunnerAdvanced {
        runner: batter,
        from: 0,
        to: 1,
        cause: AdvanceCause::OnPlay
    }));
    assert!(ev.contains(&Event::RunnerAdvanced {
        runner: batter,
        from: 1,
        to: 2,
        cause: AdvanceCause::Error
    }));
    assert_eq!(st.bases, [None, Some(batter), None]);
    assert_eq!(st.play, PlayState::Dead);

    // Swinging strike three that hits the batter is dead immediately (no running to first).
    let mut st = RulesState::default_fixture();
    step(&mut st, &Input::StartGame);
    st.strikes = 2;
    let batter = st.batter;
    step(&mut st, &Input::PitchDelivered { t: 0.0 });
    step(
        &mut st,
        &Input::BallTouched {
            t: 0.4,
            what: Touch::Batter,
        },
    );
    step(
        &mut st,
        &Input::PitchCrossed {
            t: 0.42,
            in_zone: false,
            bounced: true,
        },
    );
    let ev = step(
        &mut st,
        &Input::SwingMeasured {
            t: 0.45,
            swung: true,
        },
    );
    assert!(ev.contains(&Event::RunnerOut {
        runner: batter,
        base: 0,
        kind: OutKind::Strikeout
    }));
    assert_eq!(st.play, PlayState::Dead);
    assert_eq!(st.outs, 1);
}

/// A pitch that got away, and the men on base who go on it.
fn loose_pitch(
    st: &mut RulesState,
    swung: bool,
    before: &[(AgentId, Base)],
    after: &[(AgentId, Base)],
    kind: Loose,
) -> Vec<Event> {
    let mut ev = step(st, &Input::PitchDelivered { t: 0.0 });
    for &(agent, base) in before {
        ev.extend(step(
            st,
            &Input::BaseLeft {
                t: -1.1,
                agent,
                base,
            },
        ));
    }
    ev.extend(step(
        st,
        &Input::PitchCrossed {
            t: 0.42,
            in_zone: false,
            bounced: false,
        },
    ));
    ev.extend(step(st, &Input::PitchGotAway { t: 0.45, kind }));
    for &(agent, base) in after {
        ev.extend(step(
            st,
            &Input::BaseLeft {
                t: 0.75,
                agent,
                base,
            },
        ));
    }
    ev.extend(step(st, &Input::SwingMeasured { t: 0.8, swung }));
    ev
}

fn touch(st: &mut RulesState, agent: AgentId, base: Base) -> Vec<Event> {
    step(
        st,
        &Input::BaseTouched {
            t: 4.0,
            agent,
            base,
            holding_ball: false,
        },
    )
}

#[test]
fn a_runner_who_goes_on_a_loose_pitch_does_not_steal() {
    for (kind, cause) in [
        (Loose::WildPitch, AdvanceCause::WildPitch),
        (Loose::PassedBall, AdvanceCause::PassedBall),
    ] {
        let (mut st, runner) = runner_on_first_full_count(0);
        (st.balls, st.strikes) = (0, 0);
        loose_pitch(&mut st, false, &[], &[(runner, 1)], kind);
        assert_eq!(st.balls, 1);
        assert_eq!(
            touch(&mut st, runner, 2),
            [Event::RunnerAdvanced {
                runner,
                from: 1,
                to: 2,
                cause
            }]
        );
        assert_eq!(st.play, PlayState::Dead);
        // He had already gone: a stolen base (OBR 9.07(a)).
        let (mut st, runner) = runner_on_first_full_count(0);
        (st.balls, st.strikes) = (0, 0);
        loose_pitch(&mut st, false, &[(runner, 1)], &[], kind);
        assert_eq!(
            touch(&mut st, runner, 2),
            [Event::RunnerAdvanced {
                runner,
                from: 1,
                to: 2,
                cause: AdvanceCause::Steal
            }]
        );
    }
}

#[test]
fn the_man_on_third_scores_on_a_wild_pitch() {
    let (mut st, runner) = runner_on_first_full_count(0);
    (st.bases, st.balls, st.strikes) = ([None, None, Some(runner)], 0, 0);
    loose_pitch(&mut st, false, &[], &[(runner, 3)], Loose::WildPitch);
    let ev = touch(&mut st, runner, 4);
    assert_eq!(
        ev[0],
        Event::RunnerAdvanced {
            runner,
            from: 3,
            to: 4,
            cause: AdvanceCause::WildPitch
        }
    );
    assert!(ev.contains(&Event::RunScored { runner }), "{ev:?}");
    assert_eq!((st.score()[0], st.bases), (1, [None; 3]));
}

#[test]
fn strike_three_that_gets_away_in_the_air_lets_the_batter_run() {
    let (mut st, runner) = runner_on_first_full_count(0);
    st.bases = [None, Some(runner), None];
    let batter = st.batter;
    loose_pitch(&mut st, true, &[], &[(runner, 2)], Loose::PassedBall);
    assert!(
        matches!(st.play, PlayState::Steal(sp) if sp.batter_runner == Some(batter)),
        "{:?}",
        st.play
    );
    // The passed ball put him on first (OBR 9.13).
    assert_eq!(
        touch(&mut st, batter, 1)[0],
        Event::RunnerAdvanced {
            runner: batter,
            from: 0,
            to: 1,
            cause: AdvanceCause::PassedBall
        }
    );
    touch(&mut st, runner, 3);
    assert_eq!((st.outs, st.bases), (0, [Some(batter), None, Some(runner)]));
}

#[test]
fn a_loose_steal_throw_gives_the_steal_and_then_a_base_on_the_error() {
    let mut st = double_steal();
    let r = st.bases[0].unwrap();
    // The man on third scores, the thief of second goes on to third.
    let ev = loose_throw(&mut st, &[(9, 4), (r, 3)]);
    let moved = |to: Base, cause| Event::RunnerAdvanced {
        runner: r,
        from: to - 1,
        to,
        cause,
    };
    assert!(
        ev.contains(&moved(2, AdvanceCause::Steal)) && ev.contains(&moved(3, AdvanceCause::Error)),
        "{ev:?}"
    );
    assert!(ev.contains(&Event::RunScored { runner: 9 }));
    assert!(!ev.iter().any(|e| matches!(e, Event::BallDead { .. })));
    assert_eq!(
        (st.bases, st.play),
        ([None, None, Some(r)], PlayState::Dead)
    );
}

#[test]
fn a_loose_pickoff_throw_moves_only_the_men_who_run() {
    let (mut st, r) = runner_on_first_full_count(0);
    st.bases[2] = Some(9);
    let ev = loose_throw(&mut st, &[(r, 2)]);
    assert_eq!(
        ev,
        [Event::RunnerAdvanced {
            runner: r,
            from: 1,
            to: 2,
            cause: AdvanceCause::Error
        }]
    );
    assert_eq!(st.bases, [None, Some(r), Some(9)]);
    assert_eq!((st.balls, st.strikes), (3, 2));
}
