use super::super::{Contact, Read, Setup, Trial, impact::ACROSS};
use super::*;
use bb_observe::Hand;

#[test]
fn try_the_planted_reach_first_and_leave_when_the_same_reach_is_unsafe() {
    let (mut planted, mut short, mut traffic) = (0, 0, 0);
    for hand in [Hand::Left, Hand::Right] {
        for setup in [Setup::Straddle, Setup::OnBag] {
            for wide in [0., 1.2, 1.6, 1.8, 1.95, 2.15, 2.5] {
                let mut trial = Trial {
                    setup,
                    wide,
                    ..Trial::default()
                };
                trial.player.throws = hand;
                let play = trial.run().unwrap();
                let f = play.facts;
                // A different read cannot change the ready stance.
                let t = trial.player.reaction;
                assert_eq!(play.frame(t).unwrap().pose, play.frame(0.).unwrap().pose);
                match f.read {
                    Read::SafeReach => {
                        planted += 1;
                        assert!(f.runner_contact.is_none() && f.break_time.is_none());
                        assert!(play.frame(f.crossing).unwrap().on_bag);
                        assert!(play.frame(f.control.unwrap()).unwrap().on_bag);
                    }
                    Read::BeyondReach | Read::RunnerInWay => {
                        if f.read == Read::RunnerInWay {
                            traffic += 1;
                        } else {
                            short += 1;
                        }
                        if let Some(start) = f.break_time {
                            assert!(start >= t);
                            let receive = play.frame(f.crossing).unwrap();
                            assert!(!receive.on_bag && f.defender_touch.is_none());
                            for sole in [receive.pose.throwing.sole, receive.pose.receiving.sole] {
                                assert!(sole.dot(ACROSS) < 0.);
                            }
                        }
                    }
                    Read::LatePlant => assert!(!play.frame(f.crossing).unwrap().on_bag),
                    Read::Drill => panic!("automatic reads must consider the runner"),
                }
            }
        }
    }
    assert!(planted > 0 && short > 0 && traffic > 0);
}

#[test]
fn control_then_actual_tag_before_first_or_the_runner_is_safe() {
    let (mut tags, mut misses, mut loose) = (0, 0, 0);
    for wide in [1.7, 1.8, 1.9, 2.] {
        for read_error in [0., 0.09] {
            for i in 0..=11 {
                let mut trial = Trial {
                    wide,
                    read_error,
                    runner_distance: 9. + f64::from(i) * 0.35,
                    ..Trial::default()
                };
                trial.player.throws = Hand::Right;
                let play = trial.run().unwrap();
                let f = play.facts;
                if f.break_time.is_none() {
                    continue;
                }
                assert!(f.defender_touch.is_none());
                if f.contact != Contact::Pocket {
                    assert!(f.swipe.is_none() && f.tag.is_none() && !f.out);
                    loose += 1;
                    continue;
                }
                let Some(start) = f.swipe else { continue };
                assert!(f.control.unwrap() <= start);
                let Some(at) = f.tag else {
                    assert!(!f.out && f.tag_point.is_none());
                    misses += 1;
                    continue;
                };
                tags += 1;
                assert!(start <= at && at < f.runner_touch && f.out);
                let frame = play.frame(at).unwrap();
                assert!(frame.held && !frame.on_bag);
                assert_eq!(frame.pose.pocket, frame.ball);
                let (gap, n) = glove_gap(&play.runner, at, frame.ball).unwrap();
                assert!(gap.abs() < 1e-7);
                assert!((frame.ball - n * RIM - f.tag_point.unwrap()).norm() < 1e-7);
                let before = play.frame(at - 1e-5).unwrap();
                assert!(glove_gap(&play.runner, before.t, before.ball).unwrap().0 > 0.);
            }
        }
    }
    assert!(tags > 0 && misses > 0 && loose > 0);
}

#[test]
fn a_runner_still_up_the_line_changes_when_to_swipe_after_the_same_catch() {
    let approach = |seconds: f64| {
        let mut trial = Trial {
            setup: Setup::OnBag,
            ..Trial::default()
        };
        trial.player.throws = Hand::Right;
        trial.runner_distance = seconds * trial.runner_speed;
        trial.run().unwrap().facts
    };
    let (close, far) = (approach(1.4), approach(2.3));
    assert_eq!(close.control.unwrap(), far.control.unwrap());
    assert!(close.swipe.unwrap() < far.swipe.unwrap());
    assert!(close.tag.is_none());
    assert!(far.tag.unwrap() < far.runner_touch);
}
