use super::super::{Setup, Trial, bag_gap};
use super::*;
use bb_observe::Hand;

fn chase(setup: Setup, hand: Hand) -> Trial {
    let mut trial = Trial {
        // Force the old route to exercise the impact response even when avoidable.
        protect_lane: false,
        setup,
        read_error: -0.50,
        arm_scale: 1.1,
        runner_speed: 11.0,
        ..Trial::default()
    };
    trial.player.throws = hand;
    trial.player.height = 2.2;
    trial.player.a_lat = 9.4;
    trial.player.reaction = 0.10;
    trial
}

#[test]
fn both_players_only_react_after_contact_and_recover() {
    let (mut clear, mut hit) = (0, 0);
    for hand in [Hand::Left, Hand::Right] {
        for setup in [Setup::OnBag, Setup::Straddle] {
            for read_error in [0., -0.25, -0.50] {
                for eta in [1.03, 1.09, 1.12, 1.15, 1.20] {
                    let trial = Trial {
                        read_error,
                        runner_distance: 11.0 * eta,
                        ..chase(setup, hand)
                    };
                    let play = trial.run().unwrap();
                    let free = Approach::new(&trial).unwrap();
                    let p = play.facts;
                    let foot_gap =
                        |t| bag_gap(play.frame(t).unwrap().runner, free.body.sole_length(), true);
                    assert!(foot_gap(p.runner_touch - 1e-5) > 0.);
                    assert_eq!(foot_gap(p.runner_touch), 0.);
                    assert_eq!(
                        p.out,
                        p.defender_touch.is_some_and(|at| at < p.runner_touch)
                    );
                    if let Some(at) = p.runner_contact {
                        hit += 1;
                        assert!(at < free.scheduled && free.scheduled < p.runner_touch);
                        assert!(p.impulse.unwrap() > 0.);
                        assert!((p.contact_normal.unwrap().norm() - 1.).abs() < 1e-8);
                        for t in [0., at - 0.001, at] {
                            let frame = play.frame(t).unwrap();
                            assert_eq!(frame.runner_pose, free.pose(t).unwrap());
                            assert_eq!((frame.runner_lean, frame.fielder_lean), (0., 0.));
                        }
                        let braced = play.frame(at + BRACE).unwrap();
                        assert!(braced.runner_left_planted || braced.runner_right_planted);
                        assert!(braced.runner_lean > 0. && braced.fielder_lean > 0.);
                        assert_eq!(
                            play.frame(p.runner_recovery.unwrap()).unwrap().runner_lean,
                            0.
                        );
                        assert_eq!(
                            play.frame(p.fielder_recovery.unwrap())
                                .unwrap()
                                .fielder_lean,
                            0.
                        );
                    } else {
                        clear += 1;
                        assert!(p.runner_contact_point.is_none() && p.impulse.is_none());
                        assert!(p.runner_recovery.is_none() && p.fielder_recovery.is_none());
                        assert_eq!(p.runner_touch, free.scheduled);
                    }
                }
            }
        }
    }
    assert!(clear > 0 && hit > 0);
}

#[test]
fn a_heavier_runner_changes_both_responses_but_never_the_approach() {
    let mut impacts = 0;
    for wide in [1.25, 1.4, 1.55, 1.7] {
        for runner_lane in [0.15, 0.25, 0.46] {
            let mut trial = Trial {
                // Force the old route to exercise the impact response even when avoidable.
                protect_lane: false,
                wide,
                runner_lane,
                ..Trial::default()
            };
            trial.player.throws = Hand::Right;
            let a = trial.run().unwrap();
            let b = Trial {
                runner_mass: 104.,
                ..trial
            }
            .run()
            .unwrap();
            let (x, y) = (a.facts, b.facts);
            assert_eq!(x.runner_contact, y.runner_contact);
            let Some(t) = x.runner_contact else { continue };
            impacts += 1;
            assert_eq!(x.runner_contact_point, y.runner_contact_point);
            assert!(x.impulse.unwrap() < y.impulse.unwrap());
            assert_eq!(
                a.frame(t).unwrap().runner_pose,
                b.frame(t).unwrap().runner_pose
            );
            assert_eq!(a.frame(t).unwrap().pose, b.frame(t).unwrap().pose);
            let (p, q) = (a.frame(t + 0.06).unwrap(), b.frame(t + 0.06).unwrap());
            assert!(p.runner_lean > q.runner_lean && p.fielder_lean < q.fielder_lean);
        }
    }
    assert!(impacts > 0);
}

#[test]
fn a_throw_can_hit_the_runner_or_clear_him_before_the_return() {
    let (mut blocked, mut delayed) = (0, 0);
    for speed in [24., 28., 30.] {
        for wide in [2.1, 2.25, 2.4] {
            let mut trial = Trial {
                // Force the old route to exercise the impact response even when avoidable.
                protect_lane: false,
                wide,
                speed,
                runner_distance: 26.,
                ..Trial::default()
            };
            trial.player.throws = Hand::Right;
            trial.player.a_lat = 9.4;
            trial.player.reaction = 0.1;
            let reference = trial.run().unwrap();
            let Some(force) = reference.facts.defender_touch else {
                continue;
            };
            let eta = force - 0.005;
            for runner_speed in [4., 5., 6.5, 8.] {
                let play = Trial {
                    runner_speed,
                    runner_distance: eta * runner_speed,
                    ..trial
                }
                .run()
                .unwrap();
                let f = play.facts;
                if f.ball_part.is_some() {
                    blocked += 1;
                    assert!(f.control.is_none() && f.defender_touch.is_none() && !f.out);
                    let t = f.crossing;
                    assert!((play.frame(t).unwrap().ball - play.flight.at(t).0).norm() < 1e-7);
                    assert!(
                        (play.frame(t + 0.001).unwrap().ball - play.flight.at(t + 0.001).0).norm()
                            > 1e-6
                    );
                }
                if let (Some(at), Some(touch)) = (f.runner_contact, f.defender_touch)
                    && f.control.unwrap() < at
                    && at < force
                {
                    delayed += 1;
                    assert_eq!(f.control, reference.facts.control);
                    assert!(touch > force && f.runner_touch > eta);
                    assert_eq!(f.out, touch < f.runner_touch);
                    assert!(play.frame(touch).unwrap().on_bag && play.frame(touch).unwrap().held);
                    assert!(!play.frame(touch - 0.0001).unwrap().on_bag);
                    assert_eq!(
                        play.frame(at - 0.001).unwrap().pose,
                        reference.frame(at - 0.001).unwrap().pose
                    );
                }
            }
        }
    }
    assert!(blocked > 0 && delayed > 0);
}
