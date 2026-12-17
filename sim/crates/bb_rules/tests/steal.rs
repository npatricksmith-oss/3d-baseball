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
fn double_steal_credit_depends_on_the_lead_runner() {
    for caught in [true, false] {
        let (mut st, lead) = runner_on_first_full_count(0);
        let trail = st.batter;
        pitch(&mut st, false, false, None);
        assert_eq!(st.bases, [Some(trail), Some(lead), None]);
        for fact in [
            Input::PitchDelivered { t: 0.0 },
            Input::BaseLeft { t: -0.9, agent: lead, base: 2 },
            Input::BaseLeft { t: -0.7, agent: trail, base: 1 },
            Input::PitchCrossed { t: 0.4, in_zone: true, bounced: false },
            Input::SwingMeasured { t: 0.45, swung: false },
        ] {
            step(&mut st, &fact);
        }
        let first = if caught {
            Input::TagContact { t: 2.0, fielder: 0x0185, runner: lead, holding_ball: true }
        } else {
            Input::BaseTouched { t: 2.0, agent: lead, base: 3, holding_ball: false }
        };
        let mut ev = step(&mut st, &first);
        ev.extend(step(&mut st, &Input::BaseTouched { t: 2.4, agent: trail, base: 2, holding_ball: false }));
        assert_eq!(st.bases, [None, Some(trail), (!caught).then_some(lead)]);
        assert_eq!(st.outs, u8::from(caught));
        assert_eq!(ev.iter().filter(|e| matches!(e, Event::RunnerAdvanced { cause: AdvanceCause::Steal, .. })).count(), if caught { 0 } else { 2 });
    }
}
