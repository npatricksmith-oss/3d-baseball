use super::super::{RECEIVE_X, THROW_CATCH_Z, Trial};
use super::*;
use bb_observe::Hand;

#[test]
fn the_first_step_aims_for_a_reachable_point_even_on_an_overthrow() {
    let mut beyond = 0;
    for height in [1.5, 1.91, 2.2] {
        for scale in [0.9, 1.0, 1.1] {
            let body = Skeleton::new(height, scale, Hand::Left).unwrap();
            for wide in [1.5, 2.0, 3.0, 5.0] {
                let target = Vec3::new(RECEIVE_X, wide, THROW_CATCH_Z);
                let motion = Motion::new(body, target, &FielderAttrs::average(2)).unwrap();
                let step = motion.steps[0];
                let start = motion.pose(step.start).unwrap().pocket;
                let end = motion.pose(step.start + step.duration).unwrap().pocket;
                if (end - target).norm() <= POCKET {
                    continue;
                }
                beyond += 1;
                // Aiming directly at the far-away ball exhausts the elbow's
                // range before the foot can plant. The hand should approach
                // its actual first endpoint at the same pace as the reach.
                for i in 1..100 {
                    let u = f64::from(i) / 100.0;
                    let p = motion.pose(step.start + step.duration * u).unwrap();
                    assert!((p.pocket - start.lerp(end, ease(u))).norm() < 1e-8);
                }
            }
        }
    }
    assert!(beyond > 0);
}

#[test]
fn one_foot_supports_the_other_and_plants_do_not_slide() {
    let mut swings = [0; 2];
    for hand in [Hand::Left, Hand::Right] {
        for wide in [0.0, 1.4, 1.95, 2.25, 2.8, 3.5] {
            let mut trial = Trial {
                wide,
                speed: 20.0,
                ..Trial::default()
            };
            trial.player.throws = hand;
            let play = trial.run().unwrap();
            for step in &play.motion.steps {
                for i in 0..=100 {
                    let u = f64::from(i) / 100.0;
                    let pose = step.pose(&play.motion.body, u).unwrap();
                    let s = step.support(u);
                    assert!(s.rear_planted || s.lead_planted);
                    assert!((0.0..=1.0).contains(&s.lead_load));
                    for (i, (down, load, sole, from, to)) in [
                        (
                            s.rear_planted,
                            1.0 - s.lead_load,
                            pose.throwing.sole,
                            step.from.pose.throwing.sole,
                            step.to.pose.throwing.sole,
                        ),
                        (
                            s.lead_planted,
                            s.lead_load,
                            pose.receiving.sole,
                            step.from.pose.receiving.sole,
                            step.to.pose.receiving.sole,
                        ),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        if down {
                            assert!(sole == from || sole == to);
                        } else {
                            assert_eq!(load, 0.0);
                            assert!(sole.z > 0.0);
                            swings[i] += 1;
                        }
                    }
                }
            }
            for (t, _) in play.footwork_events() {
                let frame = play.frame(t).unwrap();
                assert!(frame.support.rear_planted && frame.support.lead_planted);
            }
            if let Some(t) = play.facts.back {
                let frame = play.frame(t).unwrap();
                assert!(frame.on_bag && frame.held && frame.support.rear_planted);
                // Touch is possible before weight has shifted onto the shoe.
                assert_eq!(frame.support.lead_load, 1.0);
            }
        }
    }
    assert!(swings.into_iter().all(|n| n > 0));
}

#[test]
fn a_catch_in_mid_stride_finishes_the_plant_before_reversing() {
    let mut catches = 0;
    for speed in [20., 24., 28., 30., 32., 34., 36.] {
        for i in 20..=30 {
            let trial = Trial {
                speed,
                wide: f64::from(i) / 10.,
                ..Trial::default()
            };
            let play = trial.run().unwrap();
            let Some(t) = play.facts.control else {
                continue;
            };
            let out = play.motion.current(t);
            let u = out.progress(t);
            if out.foot == Foot::Neither || u <= out.lift || u >= out.land {
                continue;
            }
            catches += 1;
            let first_back = play.motion.steps.iter().find(|s| s.returning).unwrap();
            assert!(first_back.start >= out.end() + RELOAD_S);
            let plant = play.frame(out.end()).unwrap();
            assert_eq!(plant.pose, out.to.pose);
            assert!(plant.support.rear_planted && plant.support.lead_planted);
            assert_eq!(plant.pose, play.frame(first_back.start).unwrap().pose);
            assert_eq!(plant.ball, plant.pose.pocket);
        }
    }
    assert!(catches > 0);
}

#[test]
fn force_speed_and_hinge_rates_set_the_time_budget() {
    let mut agility_matters = false;
    for wide in [1.0, 1.6, 1.95, 2.25, 2.8, 3.2] {
        let mut first_duration = vec![];
        for a_lat in [4.6, 9.4] {
            let mut trial = Trial {
                wide,
                speed: 20.,
                ..Trial::default()
            };
            trial.player.a_lat = a_lat;
            let play = trial.run().unwrap();
            first_duration.push(play.motion.steps[0].duration);
            for step in &play.motion.steps {
                let a = step.from.pose.center_of_mass();
                let b = step.to.pose.center_of_mass();
                let d = (b - a).y.abs();
                let t = step.duration;
                assert!(6. * d / (t * t) <= a_lat + 1e-8);
                assert!(1.5 * d / t <= trial.player.speed + 1e-8);
                let mut previous = angles(step.from.pose);
                // Cross-check on a different grid from the planner.
                for i in 1..=317 {
                    let u = f64::from(i) / 317.0;
                    let pose = step.pose(&play.motion.body, u).unwrap();
                    let actual = pose.center_of_mass().y;
                    assert!((actual - a.lerp(b, ease(u)).y).abs() < 0.001);
                    let next = angles(pose);
                    for j in 0..4 {
                        let rate = if j < 2 { KNEE_RATE } else { ELBOW_RATE };
                        assert!((next[j] - previous[j]).abs() * 317.0 / t <= rate + 1e-7);
                    }
                    previous = next;
                }
            }
        }
        assert!(first_duration[0] >= first_duration[1]);
        agility_matters |= first_duration[0] > first_duration[1];
    }
    assert!(agility_matters);
}

#[test]
fn changing_agility_can_change_contact_on_the_same_flight() {
    let mut differences = 0;
    for speed in [28., 32., 36., 40.] {
        for i in 18..=27 {
            let mut trial = Trial {
                speed,
                wide: f64::from(i) / 10.,
                ..Trial::default()
            };
            trial.player.a_lat = 4.6;
            let slow = trial.run().unwrap();
            trial.player.a_lat = 9.4;
            let quick = trial.run().unwrap();
            assert_eq!(
                slow.frame(0.0).unwrap().pose,
                quick.frame(0.0).unwrap().pose
            );
            let t = slow.facts.crossing.min(quick.facts.crossing) - 0.001;
            assert_eq!(slow.frame(t).unwrap().ball, quick.frame(t).unwrap().ball);
            if slow.facts.control.is_none() && quick.facts.control.is_some() {
                differences += 1;
            }
        }
    }
    assert!(differences > 0);
}
