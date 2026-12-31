//! Judge the batter-runner's race to first on a fair ground ball.

use bb_rules::{AgentId, Event, Input, OutKind, RulesState, Touch, step};

/// Both times are seconds from throw release. The defender's time is the first
/// overlap of possession and bag contact. A catch off the bag alone gives no time.
pub(super) fn force_out(runner_touch_s: f64, defender_touch_while_holding_s: Option<f64>) -> bool {
    debug_assert!(runner_touch_s.is_finite() && runner_touch_s >= 0.0);
    debug_assert!(defender_touch_while_holding_s.is_none_or(|t| t.is_finite() && t >= 0.0));

    // Establish the situation at time zero without shifting the measured times.
    // A bounce just beyond second makes the ball fair and rules out a fly out.
    let mut state = RulesState::default_fixture();
    step(&mut state, &Input::StartGame);
    step(&mut state, &Input::PitchDelivered { t: 0.0 });
    step(&mut state, &Input::BatContact { t: 0.0 });
    step(
        &mut state,
        &Input::BallTouched {
            t: 0.0,
            what: Touch::Ground { x: 0.0, y: 40.0 },
        },
    );

    let runner = state.batter;
    // Fielding IDs use the defensive side and the scorer's position (3 for 1B).
    let defender = ((1 - state.half.batting()) as AgentId) << 8 | 0x80 | 3;
    let mut touches = [
        Some((runner_touch_s, runner, false)),
        defender_touch_while_holding_s.map(|t| (t, defender, true)),
    ];
    // The rules consume facts in order. Send the runner first on an exact tie.
    if defender_touch_while_holding_s.is_some_and(|t| t < runner_touch_s) {
        touches.swap(0, 1);
    }
    let force = Event::RunnerOut {
        runner,
        base: 1,
        kind: OutKind::Force,
    };
    touches
        .into_iter()
        .flatten()
        .any(|(t, agent, holding_ball)| {
            let touch = Input::BaseTouched {
                t,
                agent,
                base: 1,
                holding_ball,
            };
            step(&mut state, &touch).contains(&force)
        })
}

#[cfg(test)]
mod tests {
    use super::force_out;

    #[test]
    fn defender_reaches_first_with_control_before_runner() {
        assert!(force_out(1.0, Some(0.99)));
    }

    #[test]
    fn defender_reaches_first_with_control_after_runner() {
        assert!(!force_out(1.0, Some(1.01)));
    }

    #[test]
    fn simultaneous_touches_leave_runner_safe() {
        assert!(!force_out(1.0, Some(1.0)));
    }

    #[test]
    fn no_bag_contact_during_possession_means_no_force() {
        assert!(!force_out(1.0, None));
    }
}
