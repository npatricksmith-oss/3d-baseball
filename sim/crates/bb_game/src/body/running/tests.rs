use super::*;
use bb_observe::Hand;

const EPS: f64 = 1e-9;

#[test]
fn alternating_sprint_has_flight_and_fixed_plants_and_clears_the_lip() {
    for h in [1.5, 1.89, 2.2] {
        let body = Skeleton::new(h, 1., Hand::Right).unwrap();
        for speed in [4., 6., 8., 10., 11.] {
            let mut prev = body.running_soles(-1., speed);
            let mut plants = [0, 0];
            let mut aerial = 0;
            for i in -999..=1000 {
                let t = f64::from(i) * 0.001;
                let feet = body.running_soles(t, speed);
                let mut support = 0;
                for (j, p) in feet.into_iter().enumerate() {
                    let on_first = p.dot(ALONG).abs() < 0.2286 + body.sole_length() * 0.5
                        && p.dot(OUT).abs() < 0.2286 + 0.0525;
                    let ground = if on_first { BAG_TOP } else { 0.0 };
                    assert!(p.z >= ground);
                    if p.z == ground {
                        support += 1;
                        if prev[j].z == ground {
                            assert!((p - prev[j]).norm() < EPS);
                        } else {
                            plants[j] += 1;
                        }
                    }
                    let v = (p - prev[j]) / 0.001;
                    assert!(v.dot(ALONG).abs() <= 2.25 * speed && v.z.abs() <= 5.0);
                }
                assert!(support <= 1);
                aerial += usize::from(support == 0);
                if i == 0 {
                    assert!(feet[0].dot(ALONG).abs() < EPS && feet[0].z == BAG_TOP);
                }
                prev = feet;
            }
            assert!(aerial > 0 && plants.iter().all(|n| *n >= 2));
        }
    }
}

#[test]
fn both_legs_and_arms_stay_connected_during_running_and_recovery() {
    for h in [1.5, 1.89, 2.2] {
        for speed in [4., 8., 11.] {
            let body = Skeleton::new(h, 1., Hand::Right).unwrap();
            for i in -240..=240 {
                let t = f64::from(i) / 240.;
                let mut soles = body.running_soles(t, speed);
                let free = body.running_pose(t, speed, soles, Vec3::ZERO).unwrap();
                // Move one shoe up and away, leaving the other untouched.
                soles[1] += OUT * 0.16;
                soles[0].z = soles[0].z.max(0.27);
                let checked = body.running_pose(t, speed, soles, OUT * 0.12).unwrap();
                assert_eq!(checked.receiving.sole, soles[0]);
                assert_eq!(checked.throwing.sole, soles[1]);
                for p in [free, checked] {
                    for side in [p.throwing, p.receiving] {
                        let length =
                            |a: Vec3, b: Vec3, n: f64| assert!(((a - b).norm() - n).abs() < EPS);
                        length(side.ankle, side.sole, 0.047 * h);
                        length(side.hip, side.knee, body.leg.upper);
                        length(side.ankle, side.knee, body.leg.lower);
                        length(side.shoulder, side.elbow, body.arm.upper);
                        length(side.wrist, side.elbow, body.arm.lower);
                        for (d, chain) in [
                            ((side.hip - side.ankle).norm(), body.leg),
                            ((side.shoulder - side.wrist).norm(), body.arm),
                        ] {
                            assert!(d >= chain.min - EPS && d <= chain.max + EPS);
                        }
                    }
                    let hips = p.receiving.hip.lerp(p.throwing.hip, 0.5);
                    assert!(((p.neck - hips).norm() - body.spine).abs() < EPS);
                }
            }
        }
    }
}

#[test]
fn arms_counter_the_legs_and_balance_changes_without_moving_the_plants() {
    let body = Skeleton::new(1.89, 1., Hand::Left).unwrap();
    for speed in [4., 8., 11.] {
        let gait = Gait::new(body.height, speed);
        for t in [0., 0.5 * gait.cycle] {
            let soles = body.running_soles(t, speed);
            let upright = body.running_pose(t, speed, soles, Vec3::ZERO).unwrap();
            let yielding = body.running_pose(t, speed, soles, OUT * 0.1).unwrap();
            let arm = (upright.throwing.wrist - upright.receiving.wrist).dot(ALONG);
            assert!(arm * (soles[0] - soles[1]).dot(ALONG) > 0.);
            assert_eq!(upright.receiving.sole, yielding.receiving.sole);
            assert_eq!(upright.throwing.sole, yielding.throwing.sole);
            assert!((yielding.center_of_mass() - upright.center_of_mass()).dot(OUT) > 0.);
            let impossible = [soles[0], soles[0] + ALONG * 2.0];
            assert!(
                body.running_pose(t, speed, impossible, Vec3::ZERO)
                    .is_none()
            );
        }
    }
}
