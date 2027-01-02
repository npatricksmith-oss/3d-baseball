use super::super::super::glove_deflection;
use super::super::Trial;
use super::*;
use bb_observe::Hand;

#[test]
fn the_wrist_waits_for_the_read_then_opens_at_a_limited_rate() {
    for hand in [Hand::Left, Hand::Right] {
        let body = Skeleton::new(1.9, 1.0, hand).unwrap();
        let y = body.lateral();
        // Hold the arm still so only the requested wrist turn contributes.
        let arm = body
            .receive(
                Vec3::ZERO,
                y * 0.5,
                0.0,
                Vec3::new(-1.0, 0.0, 1.5) + y * 0.45,
            )
            .unwrap();
        let v = Vec3::new(30.0, 0.0, -5.0) + y;
        let neutral = Glove::new(body, 0.2, v, 0.0).unwrap();
        assert!((neutral.normal(&arm, 1.0) + v.normalized()).norm() < 1e-10);
        let ready = neutral.normal(&arm, 0.0);
        for angle in [-60.0, 0.0, 60.0] {
            let g = Glove::new(body, 0.2, v, angle * DEG).unwrap();
            assert_eq!(ready, g.normal(&arm, 0.2));
            let mut last = ready;
            for i in 1..=500 {
                let n = g.normal(&arm, 0.2 + f64::from(i) * 0.001);
                assert!((n.norm() - 1.0).abs() < 1e-10);
                assert!((n - last).norm() <= 0.001 * TURN_RATE);
                last = n;
            }
            if angle != 0.0 {
                assert!(last.dot(y) * angle > 0.0);
            }
        }
        assert!(Glove::new(body, 0.2, v, 91.0 * DEG).is_none());
        assert!(Glove::new(body, 0.2, v, f64::NAN).is_none());
    }
}

#[test]
fn the_hand_limits_turn_even_when_the_requested_face_is_behind_the_arm() {
    let body = Skeleton::new(1.9, 1.0, Hand::Left).unwrap();
    let arm = body
        .receive(Vec3::ZERO, Vec3::Y, 0.0, Vec3::new(0.0, 2.0, 1.5))
        .unwrap();
    let g = Glove::new(body, 0.2, Vec3::X * 30.0, -90.0 * DEG).unwrap();
    let axis = (arm.receiving.wrist - arm.receiving.elbow).normalized();
    let n = g.normal(&arm, 1.0);
    assert!((n.dot(axis) - m::cos(MAX_BEND)).abs() < 1e-10);
    assert!((n.norm() - 1.0).abs() < 1e-10);
}

#[test]
fn the_face_stays_continuous_as_the_forearm_opposes_the_aim() {
    for hand in [Hand::Left, Hand::Right] {
        let body = Skeleton::new(1.9, 1.0, hand).unwrap();
        let side = body.lateral();
        let mut pose = body
            .receive(Vec3::ZERO, side, 0.0, side * 2.0 + Vec3::Z * 1.5)
            .unwrap();
        let g = Glove::new(body, 0.2, Vec3::X * 30.0, -90.0 * DEG).unwrap();
        let limb = pose.receiving;
        let forearm = (limb.wrist - limb.elbow).norm();
        let offset = (pose.pocket - limb.wrist).norm();
        let mut previous: Option<Vec3> = None;
        for i in -20..=20 {
            let dir = side.rotate(Vec3::X, f64::from(i) * 0.001);
            pose.receiving.wrist = limb.elbow + dir * forearm;
            pose.pocket = pose.receiving.wrist + dir * offset;
            let n = g.normal(&pose, 1.0);
            if let Some(last) = previous {
                assert!((n - last).norm() < 0.004);
            }
            previous = Some(n);
        }
    }
}

#[test]
fn a_ball_entering_from_behind_or_travelling_tangent_cannot_be_secured() {
    let v = Vec3::X * 30.0;
    for n in [Vec3::X, Vec3::Y, -Vec3::Y, Vec3::Z] {
        assert_eq!(classify(Vec3::ZERO, v, n), Contact::Miss);
    }
    assert_eq!(classify(Vec3::Y * POCKET, v, -Vec3::X), Contact::Pocket);
    assert_eq!(classify(Vec3::Y * (RIM - 1e-6), v, -Vec3::X), Contact::Rim);
}

#[test]
fn a_separating_lip_cannot_pull_a_passing_ball_back() {
    let offset = Vec3::Y * (POCKET + 0.8 * (RIM - POCKET));
    let face = -Vec3::X;
    let v = Vec3::X * 10.0 + Vec3::Y * 25.0;
    assert!(v.dot(face) < 0.0 && v.dot(lip_normal(face, offset)) > 0.0);
    assert_eq!(classify(offset, v, face), Contact::Miss);
    assert_eq!(rim_velocity(v, face, offset), v);
    assert_eq!(classify(-offset, v, face), Contact::Rim);
}

#[test]
fn a_square_rim_hit_matches_the_existing_deflection() {
    let v = Vec3::X * 32.0;
    for i in 1..10 {
        let d = POCKET + (RIM - POCKET) * f64::from(i) * 0.1;
        let offset = Vec3::new(0.0, 0.6, 0.8) * d;
        let expected = glove_deflection(v, -offset.y, -offset.z, d);
        assert!((rim_velocity(v, -Vec3::X, offset) - expected).norm() < 1e-10);
        let tilt = -Vec3::X + Vec3::Y;
        let changed = rim_velocity(v, tilt.normalized(), offset);
        assert!(changed.norm() <= v.norm());
        assert!((changed - expected).norm() > 0.01);
    }
}

#[test]
fn turning_only_the_wrist_can_put_the_same_throw_on_the_lip_or_outside_it() {
    let (mut rims, mut misses) = (0, 0);
    for hand in [Hand::Left, Hand::Right] {
        for wide in [0.0, 1.4, 1.75, 1.95] {
            for read_error in [0.02, 0.03, 0.04] {
                let mut trial = Trial {
                    wide,
                    read_error,
                    ..Trial::default()
                };
                trial.player.throws = hand;
                let open = trial.run().unwrap();
                for angle in [60.0, 75.0] {
                    let tilted = Trial {
                        glove_angle: angle * DEG,
                        ..trial
                    }
                    .run()
                    .unwrap();
                    let f = tilted.facts;
                    let t = f.crossing.min(open.facts.crossing) - 0.001;
                    let a = open.frame(t).unwrap();
                    let b = tilted.frame(t).unwrap();
                    assert_eq!(a.pose, b.pose);
                    assert_eq!(a.ball, b.ball);
                    assert_ne!(a.glove_normal, b.glove_normal);
                    if f.contact != Contact::Miss {
                        let at = tilted.frame(f.crossing).unwrap();
                        let offset = at.ball - at.pose.pocket;
                        assert!(offset.dot(at.glove_normal).abs() < 1e-8);
                        assert!((offset.norm() - f.pocket_error).abs() < 1e-8);
                    }
                    if open.facts.contact == Contact::Pocket {
                        rims += usize::from(f.contact == Contact::Rim);
                        misses += usize::from(f.contact == Contact::Miss);
                    }
                }
            }
        }
    }
    assert!(rims > 0 && misses > 0);
}
