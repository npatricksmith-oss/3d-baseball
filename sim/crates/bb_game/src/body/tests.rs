use super::*;

const EPS: f64 = 1e-9;

// Measure flexion from the returned bones, independently of the solver's reach limits.
fn flexion(chain: Chain, start: Vec3, hinge: Vec3, end: Vec3) -> f64 {
    let upper = hinge - start;
    let lower = end - hinge;
    assert!((upper.norm() - chain.upper).abs() < EPS);
    assert!((lower.norm() - chain.lower).abs() < EPS);
    m::atan2(upper.cross(lower).norm(), upper.dot(lower)) / DEG
}

#[test]
fn hinge_limits_hold_even_with_a_coincident_goal_or_parallel_pole() {
    let chain = Chain::new(0.3, 0.4, 10.0, 120.0);
    let start = Vec3::new(1.0, -2.0, 0.5);
    for (distance, expected_deg) in [(0.0, 120.0), (0.5, 90.0), (1.0, 10.0)] {
        let goal = start + Vec3::Y * distance;
        let (hinge, end) = chain.bend(start, goal, Vec3::Y);
        let angle = flexion(chain, start, hinge, end);
        assert!(
            (angle - expected_deg).abs() < EPS,
            "{distance} m gave {angle}°"
        );
        if distance > 0.0 {
            assert!(((end - start).normalized() - Vec3::Y).norm() < EPS);
        }
    }
}

#[test]
fn reaching_keeps_both_plants_bone_lengths_joint_limits_and_glove_attachment() {
    let rear = Vec3::new(19.0, 19.0, 0.07);
    for (height, scale) in [(1.5, 0.9), (1.85, 1.0), (2.2, 1.1)] {
        let body = Skeleton::new(height, scale, Hand::Right).unwrap();
        let lead = rear - Vec3::X * 0.35 + body.lateral() * 0.8 - Vec3::Z * rear.z;
        let lean = 25.0 * DEG;
        let reach = |goal| body.receive(rear, lead, lean, goal).unwrap();
        let shoulder = reach(rear).receiving.shoulder;
        for distance in [0.4, 2.0] {
            let goal = shoulder - Vec3::X * distance;
            let pose = reach(goal);
            for (side, plant) in [(pose.throwing, rear), (pose.receiving, lead)] {
                assert_eq!(side.sole, plant);
                let elbow = flexion(body.arm, side.shoulder, side.elbow, side.wrist);
                let knee = flexion(body.leg, side.hip, side.knee, side.ankle);
                assert!((4.0 - EPS..=145.0 + EPS).contains(&elbow), "{elbow}°");
                assert!((5.0 - EPS..=135.0 + EPS).contains(&knee), "{knee}°");
            }
            let pelvis = pose.throwing.hip.lerp(pose.receiving.hip, 0.5);
            assert!(((pose.neck - pelvis).norm() - body.spine).abs() < EPS);
            let arm = pose.receiving;
            let forearm = (arm.wrist - arm.elbow).normalized();
            assert!((pose.pocket - arm.wrist - forearm * body.wrist_to_pocket).norm() < EPS);
            if distance > body.arm.upper + body.arm.lower + body.wrist_to_pocket {
                assert!((pose.pocket - goal).norm() > EPS);
            } else {
                assert!((pose.pocket - goal).norm() < EPS);
            }
        }
    }
}

#[test]
fn changing_throwing_hand_mirrors_the_stance_and_glove() {
    let mirror = |p: Vec3| Vec3::new(p.x, -p.y, p.z);
    let rear = Vec3::new(0.0, 0.1, 0.07);
    let lead = Vec3::new(-0.2, -0.7, 0.0);
    let goal = Vec3::new(-0.4, -1.1, 1.3);
    let lean = 20.0 * DEG;
    let right = Skeleton::new(1.8, 1.0, Hand::Right).unwrap();
    let left = Skeleton::new(1.8, 1.0, Hand::Left).unwrap();
    let r = right.receive(rear, lead, lean, goal).unwrap();
    let l = left
        .receive(mirror(rear), mirror(lead), lean, mirror(goal))
        .unwrap();
    // Facing -X, a right-handed thrower wears the glove on the -Y side.
    assert!(r.receiving.shoulder.y < r.throwing.shoulder.y);
    for (a, b) in [(r.throwing, l.throwing), (r.receiving, l.receiving)] {
        let joints = |s: Side| [s.sole, s.ankle, s.knee, s.hip, s.shoulder, s.elbow, s.wrist];
        for (p, q) in joints(a).into_iter().zip(joints(b)) {
            assert!((mirror(p) - q).norm() < EPS);
        }
    }
    for (p, q) in [(r.neck, l.neck), (r.head, l.head), (r.pocket, l.pocket)] {
        assert!((mirror(p) - q).norm() < EPS);
    }
}

#[test]
fn impossible_stance_is_rejected_instead_of_sliding_a_foot() {
    let body = Skeleton::new(1.85, 1.0, Hand::Left).unwrap();
    let lead = body.lateral() * 3.0;
    assert!(body.receive(Vec3::ZERO, lead, 0.0, Vec3::Z).is_none());
}

#[test]
fn forward_and_side_lean_rotate_a_rigid_trunk() {
    for hand in [Hand::Left, Hand::Right] {
        let body = Skeleton::new(1.85, 1.0, hand).unwrap();
        let lead = -Vec3::X + body.lateral() * 0.4;
        for (forward, expected) in [
            (0., 0.),
            (12., 12.),
            (25., 25.),
            (40., 40.),
            (55., 55.),
            (80., 55.),
        ] {
            for lean in [-40.0_f64, -17., 17., 40.] {
                let p = body
                    .reach(Vec3::ZERO, lead, lean * DEG, forward * DEG, lead + Vec3::Z)
                    .unwrap();
                let mid = p.throwing.hip.lerp(p.receiving.hip, 0.5);
                let up = p.neck - mid;
                let span = p.receiving.shoulder - p.throwing.shoulder;
                assert!((up.norm() - body.spine).abs() < EPS);
                assert!(span.dot(up).abs() < EPS);
                assert!((span.norm() - 0.21 * body.height()).abs() < EPS);
                let pitch = m::atan2(-up.x, up.z);
                assert!((pitch - expected * DEG).abs() < EPS);
                let sideways = m::atan2(up.dot(body.lateral()), up.reject(body.lateral()).norm());
                assert!((sideways - lean.clamp(-30., 30.) * DEG).abs() < EPS);
            }
        }
    }
}
