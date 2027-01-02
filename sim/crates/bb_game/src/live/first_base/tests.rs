use super::*;
use bb_observe::Hand;
use bb_physics::throw::fly_throw_in;

// Release away from the drill line, in the actual park. Only positions
// change origin. Keep the world velocity, spin, air and bag orientation.
fn oblique_throw(env: &FlightEnv, field: &Field, height: f64) -> Trajectory {
    let from = Vec3::new(-30.5, 6., 1.71);
    let line = Vec3::new(30.5, -5.6, 0.);
    let speed = 31.;
    let launch = solve_throw(&throw_frame(env, line), from.z, height, line.norm(), speed).unwrap();
    let state = throw_state(from + base_pos(1), line, speed, launch.elev);
    let mut flight = fly_throw_in(env, field, state, 0., 5.);
    for knot in &mut flight.knots {
        knot.s.r -= base_pos(1);
    }
    flight
}

#[test]
fn same_look_plans_the_same_reach_on_different_actual_flights() {
    let env = FlightEnv {
        wind: Vec3::new(3., -1., 0.),
        ..FlightEnv::default_env()
    };
    let field = Field::default();
    let trial = Trial {
        runner_distance: 22.,
        // These generator inputs must be irrelevant to a supplied throw.
        speed: 15.,
        wide: -2.,
        read_error: 0.7,
        ..Trial::default()
    };
    let read = trial.player.reaction;
    let low = oblique_throw(&env, &field, 1.12);
    let high = oblique_throw(&env, &field, 1.78);
    let (r, v) = low.at(read);
    let seen = BallState {
        r,
        v,
        w: spin_at(&env, &low, read),
    };
    let got = trial
        .run_with_flight(&env, &field, low.clone(), seen)
        .unwrap();
    let missed = trial
        .run_with_flight(&env, &field, high.clone(), seen)
        .unwrap();
    assert_eq!(got.facts.contact, Contact::Pocket);
    assert!(got.facts.control.is_some() && got.facts.defender_touch.is_some());
    assert_eq!(missed.facts.contact, Contact::Miss);
    assert!(missed.facts.control.is_none() && missed.facts.ball_part.is_none());
    let before = got.facts.crossing.min(missed.facts.crossing) - 0.001;
    assert_eq!(
        got.frame(before).unwrap().pose,
        missed.frame(before).unwrap().pose
    );
    assert_eq!(got.frame(before).unwrap().ball, low.at(before).0);
    for knot in &high.knots {
        assert_eq!(missed.frame(knot.t).unwrap().ball, knot.s.r);
    }
    let release = low.first().s.r;
    let line = (low.at(got.facts.crossing).0 - release).reject(Vec3::Z);
    let mid = got.frame(got.halfway()).unwrap().ball - release;
    assert!((mid.dot(line) / line.norm_sq() - 0.5).abs() < 1e-8);
}

#[test]
fn a_rim_deflection_carries_the_spinning_ball_into_the_same_park() {
    let env = FlightEnv::default_env();
    let field = Field {
        wet: true,
        ..Field::default()
    };
    let trial = Trial {
        runner_distance: 22.,
        ..Trial::default()
    };
    let flight = oblique_throw(&env, &field, 1.25);
    let read = trial.player.reaction;
    let (r, v) = flight.at(read);
    let mut rims = 0;
    for error in 0..=16 {
        let seen = BallState {
            r: r + Vec3::Y * (f64::from(error) * 0.01),
            v,
            w: spin_at(&env, &flight, read),
        };
        let play = trial
            .run_with_flight(&env, &field, flight.clone(), seen)
            .unwrap();
        if play.facts.contact != Contact::Rim {
            continue;
        }
        rims += 1;
        let t = play.facts.crossing;
        let loose = play.loose.as_ref().unwrap();
        let bb_physics::ground::Segment::Flight { tr, .. } = &loose.segments[0] else {
            panic!("the throw deflects before landing")
        };
        let start = tr.first();
        assert_eq!(start.t, t);
        assert_eq!(start.s.r, flight.at(t).0 + base_pos(1));
        assert_ne!(start.s.w, flight.first().s.w);
        assert_eq!(start.s.w, spin_at(&env, &flight, t));
        let expected = batted_path_dt(&env, &field, start.s, t, THROW_DT, |_, _| (0., 0.));
        assert_eq!(loose.at(play.end()), expected.at(play.end()));
    }
    assert!(rims > 0);
}

#[test]
fn short_or_unsupported_flights_do_not_count_as_misses_or_clamped_catches() {
    let env = FlightEnv::default_env();
    let field = Field::default();
    let trial = Trial::default();
    let flight = oblique_throw(&env, &field, 1.2);
    let (r, v) = flight.at(trial.player.reaction);
    let seen = BallState {
        r,
        v,
        w: flight.first().s.w,
    };
    let error = |tr, look| trial.run_with_flight(&env, &field, tr, look).err().unwrap();
    assert_eq!(error(Trajectory::default(), seen), "invalid flight");
    let mut away = flight.first().s;
    away.v.x *= -1.;
    assert_eq!(
        error(fly_throw(&env, away, 0., 5.), seen),
        "unsupported throw direction"
    );
    let mut late = flight.first().s;
    late.r.x = -2.;
    assert_eq!(error(fly_throw(&env, late, 0., 5.), seen), "late look");
    let mut short = flight.first().s;
    short.v.z = -4.;
    assert_eq!(error(fly_throw(&env, short, 0., 5.), seen), "short hop");
    let mut truncated = flight.clone();
    truncated.stop = None;
    truncated.knots.retain(|k| k.s.r.x < -0.5);
    assert_eq!(error(truncated, seen), "flight ends before first");
    let mut backhand = seen;
    backhand.r.y -= 2.;
    assert_eq!(error(flight.clone(), backhand), "backhand read");
    let mut low = seen;
    low.v.z = -8.;
    assert_eq!(error(flight, low), "read falls short");
}

#[test]
fn a_deflection_before_the_first_move_leaves_the_ready_stance_inspectable() {
    let trial = Trial::default();
    let body = trial.receiver().unwrap();
    let mut motion = Motion::new(
        body,
        Vec3::new(RECEIVE_X, 0., THROW_CATCH_Z),
        1.2,
        &trial.player,
        trial.setup,
    )
    .unwrap();
    let ready = motion.pose(0.).unwrap();
    motion
        .finish(trial.player.reaction * 0.5, None, &trial.player)
        .unwrap();
    assert_eq!(motion.pose(motion.end()).unwrap(), ready);
    assert!(motion.events().next().is_none());
    assert_eq!(motion.bag_contacts(), (None, None, None));
}

fn throws() -> impl Iterator<Item = Trial> {
    [20.0, 36.0, 42.0].into_iter().flat_map(|speed| {
        (15..=34).map(move |i| Trial {
            speed,
            wide: f64::from(i) / 10.0,
            ..Trial::default()
        })
    })
}

fn reach_edges() -> impl Iterator<Item = Trial> {
    // Sample more finely than the 6 cm pocket radius. A coarser sweep
    // can step from a clean catch to a miss without testing the rim.
    [20.0, 29.0, 36.0, 42.0].into_iter().flat_map(|speed| {
        (30..=68).map(move |i| Trial {
            speed,
            wide: f64::from(i) / 20.0,
            ..Trial::default()
        })
    })
}

#[test]
fn a_sole_has_to_overlap_the_rotated_bag_and_be_low_enough() {
    let top = Vec3::Z * BAG_TOP;
    let length = 0.28;
    let along = (Vec3::X + Vec3::Y).normalized();
    let across = (Vec3::Y - Vec3::X).normalized();
    for (dir, size) in [(along, length), (across, SHOE_WIDTH)] {
        let edge = top + dir * (HALF_BAG + 0.5 * size);
        assert_eq!(bag_gap(edge - dir * 0.001, length, true), 0.0);
        assert!((bag_gap(edge + dir * 0.001, length, true) - 0.001).abs() < 1e-10);
    }
    assert!(bag_gap(top + Vec3::Z * 0.0001, length, true) > 0.0);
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
            assert_eq!(
                bag_gap(frame.runner, play.runner.body.sole_length(), true),
                0.0
            );
            assert!(
                bag_gap(
                    play.frame(t - 1e-4).unwrap().runner,
                    play.runner.body.sole_length(),
                    true
                ) > 0.0
            );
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
    // On very late reads the ball can arrive before the first tap.
    let late = [1.0, 1.5, 2.0].into_iter().flat_map(|a_lat| {
        (0..=15).map(move |i| {
            let mut trial = Trial {
                speed: 42.0,
                wide: f64::from(i) * 0.05,
                ..Trial::default()
            };
            trial.player.height = 2.2;
            trial.player.reaction = 0.65;
            trial.player.a_lat = a_lat;
            trial
        })
    });
    let (mut planted, mut tapped, mut returned) = (0, 0, 0);
    for mut trial in throws().chain(late) {
        // Hold the route fixed to isolate sub-tick bag timing. An automatic
        // read may choose a different route when the runner moves.
        trial.protect_lane = false;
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
            assert!(control < at);
            assert!(!play.frame(at - 0.0001).unwrap().on_bag);
            if let Some(leave) = f.leave {
                assert!(leave < control);
                assert_eq!(f.back, Some(at));
                returned += 1;
            } else {
                assert_eq!(play.motion.bag_contacts().0, Some(at));
                assert!(f.back.is_none());
                tapped += 1;
            }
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
    assert!(planted > 0 && tapped > 0 && returned > 0);
}

#[test]
fn loose_balls_keep_flying_and_only_rim_contact_changes_velocity() {
    let (mut rims, mut misses) = (0, 0);
    for trial in reach_edges() {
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
    for trial in reach_edges() {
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
            assert_eq!(again.glove_normal, frame.glove_normal);
            assert_eq!(again.ball, frame.ball);
            assert_eq!(again.runner, frame.runner);
            assert_eq!(again.support, frame.support);
        }
    }
}

#[test]
fn lifting_during_glove_closure_delays_the_force() {
    // A late read that overestimates the width can start a shuffle
    // just as the ball arrives. Sweep the timing through glove closure.
    let mut lifted = 0;
    for width in 66..=76 {
        for delay in 10..=65 {
            let mut trial = Trial {
                wide: f64::from(width) * 0.025,
                speed: 36.0,
                read_error: -0.40,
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
fn both_setups_can_wait_for_the_throw_before_striding() {
    for setup in [Setup::OnBag, Setup::Straddle] {
        for hand in [Hand::Left, Hand::Right] {
            for speed in [24., 30., 36.] {
                for wide in [0., 0.9, 1.4] {
                    let mut trial = Trial {
                        setup,
                        wide,
                        speed,
                        // Observe an uninterrupted stride, away from runner traffic.
                        runner_distance: 24.,
                        ..Trial::default()
                    };
                    trial.player.throws = hand;
                    let play = trial.run().unwrap();
                    let ready = play.frame(0.).unwrap();
                    assert_eq!(ready.on_bag, setup == Setup::OnBag);
                    let halfway = play.halfway();
                    let mid = play.frame(halfway).unwrap();
                    let at = play.frame(play.facts.crossing).unwrap();
                    assert!((mid.ball.x - (ready.ball.x + at.ball.x) * 0.5).abs() < 1e-6);
                    let mut events = play.footwork_events();
                    let lift = events.find(|e| e.1 == "Lead foot lifts").unwrap().0;
                    let plant = events.find(|e| e.1 == "Lead foot plants").unwrap().0;
                    assert!(lift >= halfway && lift < plant);
                    assert!((plant - play.facts.crossing).abs() < 0.06);
                    if setup == Setup::OnBag {
                        assert_eq!(
                            play.frame(plant).unwrap().pose.throwing.sole,
                            ready.pose.throwing.sole
                        );
                        assert!(play.motion.bag_contacts().0.is_none());
                    }
                }
            }
        }
    }
}

#[test]
fn a_straight_throw_draws_the_mitt_past_the_lead_foot() {
    // The old fixed plane drew the hand back toward the body on line.
    // Check the actual glove and soles for a range of routine throws.
    for hand in [Hand::Right, Hand::Left] {
        for setup in [Setup::Straddle, Setup::OnBag] {
            for height in [1.5, 1.75, 1.91, 2.2] {
                for wide in [0.0, 0.25] {
                    let mut trial = Trial {
                        wide,
                        setup,
                        ..Trial::default()
                    };
                    trial.player.throws = hand;
                    trial.player.height = height;
                    let play = trial.run().unwrap();
                    let ready = play.frame(0.).unwrap().pose;
                    let reach = play.frame(play.facts.crossing).unwrap();
                    let p = reach.pose;
                    let arm = p.receiving;
                    let extension = (p.pocket - arm.shoulder).norm();
                    assert!(reach.on_bag);
                    assert!(arm.sole.x < ready.receiving.sole.x - 0.35 * height);
                    assert!(arm.shoulder.x < arm.hip.x);
                    assert!(p.pocket.x < arm.sole.x);
                    assert!(p.pocket.x < ready.pocket.x - 0.30 * height);
                    assert!(extension > 0.85 * play.motion.body.pocket_reach());
                    assert!(extension <= play.motion.body.pocket_reach() + 1e-9);
                    assert!(reach.ball.x < RECEIVE_X);
                    assert!(play.flight.at(play.facts.crossing).0.x < RECEIVE_X);
                }
            }
        }
    }
}

#[test]
fn higher_flights_leave_room_to_stand_up_instead_of_lunging() {
    for setup in [Setup::OnBag, Setup::Straddle] {
        for wide in [0.0, 0.3, 0.5, 0.6, 0.7, 0.8] {
            let mut trial = Trial {
                wide,
                setup,
                arm_scale: 0.9,
                ..Trial::default()
            };
            trial.player.height = 1.5;
            let routine = trial.run().unwrap();
            let high = Trial {
                speed: 20.0,
                ..trial
            }
            .run()
            .unwrap();
            let low = routine.frame(routine.facts.crossing).unwrap();
            let up = high.frame(high.facts.crossing).unwrap();
            assert!(up.ball.z > low.ball.z);
            assert!(up.pose.receiving.sole.x > low.pose.receiving.sole.x);
            assert!(up.pose.receiving.shoulder.z > low.pose.receiving.shoulder.z);
        }
    }
}
