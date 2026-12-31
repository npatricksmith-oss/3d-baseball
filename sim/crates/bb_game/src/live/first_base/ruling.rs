//! Judge the batter-runner's race to first on a fair ground ball.

use bb_rules::{AgentId, Event, Input, OutKind, RulesState, Touch, step};

/// Both times are seconds from throw release. The defender's time is the first
/// overlap of possession and bag contact. A catch off the bag alone gives no time.
pub(super) fn force_out(runner_touch_s: f64, defender_touch_while_holding_s: Option<f64>) -> bool {
    race(
        runner_touch_s,
        defender_touch_while_holding_s,
        |t, fielder, _| Input::BaseTouched {
            t,
            agent: fielder,
            base: 1,
            holding_ball: true,
        },
    )
}

/// The tag time is actual contact with the ball held in the glove.
/// Starting the swipe, missing the runner or touching him without control
/// supplies no tag.
pub(super) fn tag_out(runner_touch_s: f64, tag_s: Option<f64>) -> bool {
    race(runner_touch_s, tag_s, |t, fielder, runner| {
        Input::TagContact {
            t,
            fielder,
            runner,
            holding_ball: true,
        }
    })
}

fn race(
    runner_touch_s: f64,
    defense_s: Option<f64>,
    contact: impl FnOnce(f64, AgentId, AgentId) -> Input,
) -> bool {
    debug_assert!(runner_touch_s.is_finite() && runner_touch_s >= 0.0);
    debug_assert!(defense_s.is_none_or(|t| t.is_finite() && t >= 0.0));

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
        Some(Input::BaseTouched {
            t: runner_touch_s,
            agent: runner,
            base: 1,
            holding_ball: false,
        }),
        defense_s.map(|t| contact(t, defender, runner)),
    ];
    // The rules consume facts in order. Send the runner first on an exact tie.
    if defense_s.is_some_and(|t| t < runner_touch_s) {
        touches.swap(0, 1);
    }
    // The batter-runner is still forced to first. The rules classify
    // either way of retiring him before his first touch as a force.
    let force = Event::RunnerOut {
        runner,
        base: 1,
        kind: OutKind::Force,
    };
    touches
        .into_iter()
        .flatten()
        .any(|touch| step(&mut state, &touch).contains(&force))
}

#[cfg(test)]
mod tests {
    use super::{force_out, tag_out};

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

    #[test]
    fn a_held_tag_can_retire_the_batter_without_touching_first() {
        assert!(tag_out(1.0, Some(0.9999)));
        assert!(!tag_out(1.0, None));
    }

    #[test]
    fn a_tag_as_the_runner_arrives_or_later_is_too_late() {
        assert!(!tag_out(1.0, Some(1.0)));
        assert!(!tag_out(1.0, Some(1.0001)));
    }
}
