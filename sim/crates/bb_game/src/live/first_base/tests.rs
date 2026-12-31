use super::*;
use bb_observe::Hand;

fn throws() -> impl Iterator<Item = Trial> {
    [20.0, 36.0, 42.0].into_iter().flat_map(|speed| {
        (15..=34).map(move |i| Trial {
            speed,
            wide: f64::from(i) / 10.0,
            ..Trial::default()
        })
    })
}

#[test]
fn a_sole_has_to_overlap_the_rotated_bag_and_be_low_enough() {
    let top = Vec3::Z * BAG_TOP;
    let along = (Vec3::X + Vec3::Y).normalized();
    let across = (Vec3::Y - Vec3::X).normalized();
    for (dir, size) in [(along, RUNNER_SHOE), (across, SHOE_WIDTH)] {
        let edge = top + dir * (HALF_BAG + 0.5 * size);
        assert_eq!(bag_gap(edge - dir * 0.001, RUNNER_SHOE, true), 0.0);
        assert!((bag_gap(edge + dir * 0.001, RUNNER_SHOE, true) - 0.001).abs() < 1e-10);
    }
    assert!(bag_gap(top + Vec3::Z * 0.0001, RUNNER_SHOE, true) > 0.0);
}

#[test]
fn planted_shoes_share_first_without_overlapping() {
    for hand in [Hand::Right, Hand::Left] {
        let mut plants = 0;
        for mut trial in throws() {
            trial.player.throws = hand;
            let play = trial.run().unwrap();
            let t = play.facts.runner_touch;
            let frame = play.frame(t).unwrap();
            assert_eq!(bag_gap(frame.runner, RUNNER_SHOE, true), 0.0);
            assert!(bag_gap(play.frame(t - 1e-4).unwrap().runner, RUNNER_SHOE, true) > 0.0);
            if !frame.on_bag {
                continue;
            }
            plants += 1;
            // The runner and pivot shoe occupy different lanes across the line.
            let across = (Vec3::X - Vec3::Y).normalized();
            let pivot = frame.pose.throwing.sole;
            let width = if hand == Hand::Right {
                SHOE_WIDTH
            } else {
                play.motion.body.sole_length()
            };
            assert_eq!(
                bag_gap(pivot, play.motion.body.sole_length(), hand == Hand::Right),
                0.0
            );
            assert!((frame.runner - pivot).dot(across) > (SHOE_WIDTH + width) * 0.5);
        }
        assert!(plants > 0);
    }
}

#[test]
fn crossing_control_and_return_are_distinct_events() {
    let (mut planted, mut returned) = (0, 0);
    for trial in throws() {
        let play = trial.run().unwrap();
        let f = play.facts;
        let Some(control) = f.control else { continue };
        let entry = play.frame(f.crossing).unwrap();
        assert_eq!(f.contact, Contact::Pocket);
        assert!((entry.ball - entry.pose.pocket).norm() <= POCKET);
        assert!(!entry.held && !play.frame(control - 0.0001).unwrap().held);
        let secured = play.frame(control).unwrap();
        assert!(secured.held);
        assert_eq!(secured.ball, secured.pose.pocket);
        let at = f.defender_touch.unwrap();
        let touch = play.frame(at).unwrap();
        assert!(touch.held && touch.on_bag);
        assert_eq!(touch.ball, touch.pose.pocket);
        if secured.on_bag {
            assert_eq!(at, control);
            assert_eq!(f.foot_gap, Some(0.0));
            planted += 1;
        } else {
            assert!(f.foot_gap.unwrap() > 0.0);
            assert!(f.leave.unwrap() < control && control < at);
            assert_eq!(f.back, Some(at));
            assert!(!play.frame(at - 0.0001).unwrap().on_bag);
            returned += 1;
        }
        // Change only the runner's approach. Neither the throw nor the
        // body gets to see who will win a race decided inside one tick.
        for delta in [-0.001, 0.001] {
            let other = Trial {
                runner_distance: (at + delta) * trial.runner_speed,
                ..trial
            }
            .run()
            .unwrap();
            assert_eq!(other.facts.defender_touch, Some(at));
            assert_eq!(other.facts.out, delta > 0.0);
            assert_eq!(other.frame(at).unwrap().pose, touch.pose);
            assert_eq!(other.frame(f.crossing).unwrap().ball, entry.ball);
        }
    }
    assert!(planted > 0 && returned > 0);
}

#[test]
fn loose_balls_keep_flying_and_only_rim_contact_changes_velocity() {
    let (mut rims, mut misses) = (0, 0);
    for trial in throws() {
        let play = Trial {
            runner_distance: 28.0,
            ..trial
        }
        .run()
        .unwrap();
        let f = play.facts;
        if f.contact == Contact::Pocket {
            continue;
        }
        assert!(f.control.is_none() && f.defender_touch.is_none() && !f.out);
        let at = play.frame(f.crossing).unwrap();
        let before = play.frame(f.crossing - 0.001).unwrap();
        let after = play.frame(f.crossing + 0.001).unwrap();
        assert!((at.ball - play.flight.at(f.crossing).0).norm() < 1e-8);
        assert!(before.ball.x < at.ball.x);
        assert!(f.pocket_error > POCKET);
        if f.contact == Contact::Rim {
            assert!(f.pocket_error <= RIM);
            let free = play.flight.at(f.crossing + 0.001).0;
            assert!((after.ball - free).norm() > 1e-6);
            rims += 1;
        } else {
            assert!(f.pocket_error > RIM);
            for i in 1..=10 {
                let t = f.crossing + 0.005 * f64::from(i);
                assert!((play.frame(t).unwrap().ball - play.flight.at(t).0).norm() < 1e-7);
            }
            misses += 1;
        }
        assert!(!play.frame(f.runner_touch).unwrap().held);
    }
    assert!(rims > 0 && misses > 0);
}

#[test]
fn the_read_and_arm_length_can_each_change_a_reach() {
    let (mut read, mut arm) = (false, false);
    for trial in throws() {
        let normal = trial.run().unwrap();
        let mistaken = Trial {
            read_error: 0.2,
            ..trial
        }
        .run()
        .unwrap();
        let longer = Trial {
            arm_scale: 1.05,
            ..trial
        }
        .run()
        .unwrap();
        // The player has no knowledge of the read until he reacts.
        let t = trial.player.reaction;
        assert_eq!(
            normal.frame(t).unwrap().pose,
            mistaken.frame(t).unwrap().pose
        );
        assert_eq!(normal.frame(t).unwrap().ball, longer.frame(t).unwrap().ball);
        read |= normal.facts.control.is_some() && mistaken.facts.control.is_none();
        arm |= normal.facts.control.is_none() && longer.facts.control.is_some();
    }
    assert!(read && arm);
}

#[test]
fn sampling_and_seeking_do_not_change_the_play_or_require_the_call() {
    for trial in throws().step_by(5) {
        let mut play = trial.run().unwrap();
        let facts = play.facts;
        let samples: Vec<_> = (0..=120)
            .map(|i| play.frame(play.end() * (f64::from(i) / 120.0)).unwrap())
            .collect();
        assert_eq!(facts, play.facts);
        assert_eq!(facts, trial.run().unwrap().facts);
        play.facts.out = !facts.out;
        for frame in samples.iter().rev() {
            let again = play.frame(frame.t).unwrap();
            assert_eq!(again.pose, frame.pose);
            assert_eq!(again.ball, frame.ball);
            assert_eq!(again.runner, frame.runner);
        }
    }
}

#[test]
fn lifting_during_glove_closure_delays_the_force() {
    // A late read that overestimates the width can start a shuffle
    // just as the ball arrives. Sweep the timing through glove closure.
    let mut lifted = 0;
    for width in 76..=81 {
        for delay in 50..=61 {
            let mut trial = Trial {
                wide: f64::from(width) * 0.025,
                speed: 42.0,
                read_error: -0.12,
                ..Trial::default()
            };
            trial.player.reaction = f64::from(delay) * 0.01;
            let play = trial.run().unwrap();
            let facts = play.facts;
            let (Some(leave), Some(control)) = (facts.leave, facts.control) else {
                continue;
            };
            if facts.crossing < leave && leave < control {
                let entry = play.frame(facts.crossing).unwrap();
                assert!(entry.on_bag && !entry.held);
                let catch = play.frame(control).unwrap();
                assert!(!catch.on_bag && catch.held);
                let at = facts.defender_touch.unwrap();
                assert!(at > control);
                assert_eq!(facts.back, Some(at));
                lifted += 1;
            }
        }
    }
    assert!(lifted > 0);
}

#[test]
fn the_first_step_aims_for_a_reachable_point_even_on_an_overthrow() {
    let mut beyond = 0;
    for height in [1.5, 1.91, 2.2] {
        for scale in [0.9, 1.0, 1.1] {
            let body = Skeleton::new(height, scale, Hand::Left).unwrap();
            for wide in [1.5, 2.0, 3.0, 5.0] {
                let target = Vec3::new(RECEIVE_X, wide, THROW_CATCH_Z);
                let motion = Motion::new(body, target, 0.15).unwrap();
                let start = motion.pose(motion.reaction).unwrap().pocket;
                let end = motion.pose(motion.reaction + STEP_S).unwrap().pocket;
                if (end - target).norm() <= POCKET {
                    continue;
                }
                beyond += 1;
                // Aiming directly at the far-away ball exhausts the elbow's
                // range before the foot can plant. The hand should approach
                // its actual first endpoint at the same pace as the reach.
                for i in 1..100 {
                    let u = f64::from(i) / 100.0;
                    let p = motion.pose(motion.reaction + STEP_S * u).unwrap();
                    assert!((p.pocket - start.lerp(end, ease(u))).norm() < 1e-8);
                }
            }
        }
    }
    assert!(beyond > 0);
}
