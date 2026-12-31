use super::super::{RECEIVE_X, THROW_CATCH_Z, Trial};
use super::*;
use bb_observe::Hand;

#[test]
fn a_later_read_of_arrival_moves_the_plant_instead_of_holding_a_split() {
    let player = FielderAttrs::average(2);
    for hand in [Hand::Left, Hand::Right] {
        let body = Skeleton::new(player.height, 1.0, hand).unwrap();
        for width in [0.55, 1.15, 1.8] {
            let target = Vec3::new(RECEIVE_X, 0.0, THROW_CATCH_Z) + body.lateral() * width;
            let mut plants = vec![];
            for arrival in [1.65, 2.15] {
                let motion = Motion::new(body, target, arrival, &player, Setup::Straddle).unwrap();
                let stance = motion.pose(player.reaction).unwrap();
                let stride = motion.current(arrival);
                let tracked = motion.pose((player.reaction + stride.start) / 2.0).unwrap();
                assert_eq!(stance.receiving.sole, tracked.receiving.sole);
                assert_eq!(stance.throwing.sole, tracked.throwing.sole);
                assert!(tracked.receiving.hip.z < stance.receiving.hip.z);
                assert_ne!(tracked.pocket, stance.pocket);
                let mut events = motion.events();
                let (tap, _) = events.next().unwrap();
                let (lift, _) = events.next().unwrap();
                let (plant, _) = events.next().unwrap();
                assert!(motion.support(lift).lead_planted);
                assert!(!motion.support(lift + 1e-5).lead_planted);
                assert!(motion.support(plant).lead_planted);
                plants.push(plant);
                // His glove-side foot lands toward the throw as he receives.
                // His pivot stays put and his glove is still moving.
                assert!((plant - arrival).abs() < 0.055 && arrival < stride.end());
                let at = motion.pose(arrival).unwrap();
                assert!(at.receiving.sole.x < stance.receiving.sole.x);
                assert_eq!(at.throwing.sole, motion.pose(tap).unwrap().throwing.sole);
                assert!(motion.on_bag(&at));
                assert_ne!(motion.pose(plant).unwrap().pocket, at.pocket);
                assert_ne!(at.pocket, stride.to.pose.pocket);
            }
            assert!((plants[1] - plants[0] - 0.5).abs() < 1e-8);
        }
    }
}

#[test]
fn the_read_selects_the_pivot_before_the_lead_foot_strides() {
    let player = FielderAttrs::average(2);
    for hand in [Hand::Left, Hand::Right] {
        for height in [1.5, 1.91, 2.2] {
            let body = Skeleton::new(height, 1.0, hand).unwrap();
            let y = body.lateral();
            let plan = |width| {
                let target = Vec3::new(RECEIVE_X, 0.0, THROW_CATCH_Z) + y * width;
                Motion::new(body, target, 1.6, &player, Setup::Straddle).unwrap()
            };
            let straight = plan(0.0);
            let wide = plan(height);
            let stance = straight.pose(player.reaction).unwrap();
            assert_eq!(stance, wide.pose(player.reaction).unwrap());
            assert_eq!(stance.throwing.sole.z, 0.0);
            assert_eq!(stance.receiving.sole.z, 0.0);
            assert!(!wide.on_bag(&stance));
            let pivot = |m: &Motion| {
                let (Some(tap), _, _) = m.bag_contacts() else {
                    panic!("no tap")
                };
                let mut events = m.events();
                assert_eq!(events.next(), Some((tap, "Pivot taps first")));
                let (lift, _) = events.next().unwrap();
                assert!(tap < lift);
                let before = tap - 0.0001;
                assert!(!m.on_bag(&m.pose(before).unwrap()));
                assert!(!m.support(before).rear_planted);
                assert_eq!(m.support(before).lead_load, 1.0);
                let p = m.pose(tap).unwrap();
                assert!(m.on_bag(&p) && m.support(tap).rear_planted);
                assert_eq!(p.receiving.sole, stance.receiving.sole);
                assert_eq!(p.throwing.sole, m.pose(lift).unwrap().throwing.sole);
                p.throwing.sole
            };
            let (center, side) = (pivot(&straight), pivot(&wide));
            assert!(side.dot(y) > center.dot(y));
            assert!(
                (side - stance.receiving.sole).norm() < (center - stance.receiving.sole).norm()
            );
        }
    }
}

#[test]
fn the_shoes_clear_each_other_and_the_raised_edge() {
    for hand in [Hand::Left, Hand::Right] {
        for height in [1.5, 1.91, 2.2] {
            let body = Skeleton::new(height, 1.0, hand).unwrap();
            let toe = (body.lateral() - Vec3::X).normalized();
            let across = (-body.lateral() - Vec3::X).normalized();
            for wide in [0.0, 0.5, 1.0, 1.4, 1.95, 2.25, 3.0] {
                let mut trial = Trial {
                    wide,
                    speed: 20.0,
                    ..Trial::default()
                };
                trial.player.throws = hand;
                trial.player.height = height;
                let play = trial.run().unwrap();
                for step in &play.motion.steps {
                    for i in 0..=100 {
                        let p = step.pose(&body, f64::from(i) / 100.0).unwrap();
                        let span = p.receiving.sole - p.throwing.sole;
                        assert!(
                            span.dot(toe).abs() >= body.sole_length()
                                || span.dot(across).abs() >= SHOE_WIDTH
                        );
                        for shoe in [p.receiving.sole, p.throwing.sole] {
                            if shoe.z < BAG_TOP {
                                assert!(
                                    bag_gap(shoe, body.sole_length(), hand == Hand::Right) > 0.0
                                );
                            }
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn an_overthrow_starts_with_room_to_shuffle_before_the_full_reach() {
    let player = FielderAttrs::average(2);
    for hand in [Hand::Left, Hand::Right] {
        for height in [1.5, 1.91, 2.2] {
            let body = Skeleton::new(height, 1.0, hand).unwrap();
            let y = body.lateral();
            let target = Vec3::new(RECEIVE_X, 0.0, THROW_CATCH_Z) + y * (1.8 * height);
            let motion = Motion::new(body, target, 1.0, &player, Setup::Straddle).unwrap();
            let first = motion.steps.iter().find(|s| s.foot == Foot::Lead).unwrap();
            let gather = motion.steps.iter().find(|s| s.foot == Foot::Rear).unwrap();
            assert!(first.to.lean < gather.to.lean);
            assert_eq!(first.to.pose.receiving.sole, gather.to.pose.receiving.sole);
            let tap = motion.bag_contacts().0.unwrap();
            let pivot = motion.pose(tap).unwrap().throwing.sole;
            assert_eq!(pivot, first.to.pose.throwing.sole);
            assert!(motion.on_bag(&first.to.pose));
            assert!(!motion.on_bag(&gather.to.pose));
            let feet = gather.to.pose.receiving.sole - gather.to.pose.throwing.sole;
            assert!(feet.dot(y) > super::super::SHOE_WIDTH * core::f64::consts::SQRT_2);
        }
    }
}

#[test]
fn rushed_reads_cannot_speed_up_or_anticipate_the_first_step() {
    let player = FielderAttrs::average(2);
    let body = Skeleton::new(player.height, 1.0, Hand::Left).unwrap();
    for wide in [1.6, 2.4, 3.2] {
        let target = Vec3::new(RECEIVE_X, wide, THROW_CATCH_Z);
        let plan = |remaining| {
            Motion::new(
                body,
                target,
                player.reaction + remaining,
                &player,
                Setup::Straddle,
            )
            .unwrap()
        };
        let early = plan(0.15);
        let later = plan(0.30);
        assert_eq!(early.steps[0].start, player.reaction);
        assert_eq!(early.steps[0].duration, later.steps[0].duration);
        assert_eq!(
            early.events().collect::<Vec<_>>(),
            later.events().collect::<Vec<_>>()
        );
        assert!(early.end() > player.reaction + 0.30);
    }
}

#[test]
fn the_first_step_aims_for_a_reachable_point_even_on_an_overthrow() {
    let mut beyond = 0;
    for height in [1.5, 1.91, 2.2] {
        for scale in [0.9, 1.0, 1.1] {
            let body = Skeleton::new(height, scale, Hand::Left).unwrap();
            for wide in [1.5, 2.0, 3.0, 5.0] {
                let target = Vec3::new(RECEIVE_X, wide, THROW_CATCH_Z);
                let motion = Motion::new(
                    body,
                    target,
                    1.1,
                    &FielderAttrs::average(2),
                    Setup::Straddle,
                )
                .unwrap();
                let step = *motion.steps.iter().find(|s| s.foot == Foot::Lead).unwrap();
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
                assert!(frame.on_bag && frame.support.rear_planted);
                // A collision can also force a replant after a miss.
                assert!(frame.held || play.facts.runner_contact.is_some());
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
    for speed in (20..=36).map(f64::from) {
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
            first_duration.push(
                play.motion
                    .steps
                    .iter()
                    .find(|s| s.foot == Foot::Lead)
                    .unwrap()
                    .duration,
            );
            for step in &play.motion.steps {
                let a = step.from.pose.center_of_mass();
                let b = step.to.pose.center_of_mass();
                let d = ground_distance(b - a);
                let t = step.duration;
                assert!(6. * d / (t * t) <= a_lat + 1e-8);
                assert!(1.5 * d / t <= trial.player.speed + 1e-8);
                let mut previous = angles(step.from.pose);
                let mut last = step.from.pose;
                // Cross-check on a different grid from the planner.
                for i in 1..=317 {
                    let u = f64::from(i) / 317.0;
                    let pose = step.pose(&play.motion.body, u).unwrap();
                    let actual = pose.center_of_mass();
                    assert!(ground_distance(actual - a.lerp(b, ease(u))) < 0.001);
                    for delta in [
                        pose.throwing.sole - last.throwing.sole,
                        pose.receiving.sole - last.receiving.sole,
                    ] {
                        assert!(ground_distance(delta) * 317.0 / t <= SHOE_SPEED + 1e-7);
                    }
                    last = pose;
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

#[test]
fn a_short_arm_near_full_extension_still_obeys_the_rate_limit() {
    let mut extensions = 0;
    for wide in [1.1, 1.2, 1.3, 1.4, 1.5] {
        let mut trial = Trial {
            speed: 21.,
            arm_scale: 0.9,
            wide,
            ..Trial::default()
        };
        trial.player.height = 1.5;
        trial.player.a_lat = 9.4;
        let play = trial.run().unwrap();
        for step in &play.motion.steps {
            let mut prev = angles(step.from.pose)[3];
            for i in 1..=2000 {
                let pose = step.pose(&play.motion.body, f64::from(i) / 2000.).unwrap();
                let angle = angles(pose)[3];
                if angle < 6.0 * DEG {
                    extensions += 1;
                }
                assert!((angle - prev).abs() * 2000. / step.duration <= ELBOW_RATE);
                prev = angle;
            }
        }
    }
    assert!(extensions > 0);
}
