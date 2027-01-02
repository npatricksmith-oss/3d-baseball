use super::super::Trial;
use super::*;
use bb_physics::BallState;

// A single long Hermite interval. Both endpoints are well clear.
fn pass(t: f64, target: Vec3) -> Trajectory {
    let v = ACROSS * 40.;
    let sample = |dt| {
        Trajectory::single(
            t + dt,
            BallState {
                r: target + v * dt,
                v,
                w: Vec3::ZERO,
            },
        )
    };
    sample(-0.1).join(sample(0.1))
}

#[test]
fn first_touch_respects_ball_radius_and_the_end_of_free_flight() {
    let runner = Approach::new(&Trial::default()).unwrap();
    let t = runner.scheduled - 0.08;
    let target = runner.pose(t).unwrap().head;
    let flight = pass(t, target + Vec3::Z * 0.08);
    let hit = intersect(&runner, &flight, flight.last().t).unwrap();
    assert_eq!(hit.part, "Head");
    let head = runner.pose(hit.at).unwrap().head;
    let radius = BallParams::default().radius + 0.057 * runner.body.height();
    assert!(((flight.at(hit.at).0 - head).norm() - radius).abs() < 1e-8);
    assert!(intersect(&runner, &flight, hit.at - 1e-6).is_none());
    assert!(intersect(&runner, &flight, hit.at + 1e-6).is_some());
    let high = pass(t, target + Vec3::Z * 0.5);
    assert!(intersect(&runner, &high, high.last().t).is_none());
}

#[test]
fn the_ball_rebounds_relative_to_the_moving_forearm() {
    let runner = Approach::new(&Trial::default()).unwrap();
    let t = runner.scheduled - 0.08;
    let arm = runner.pose(t).unwrap().receiving;
    let flight = pass(t, arm.elbow.lerp(arm.wrist, 0.5));
    let hit = intersect(&runner, &flight, flight.last().t).unwrap();
    assert_eq!(hit.part, "Forearm");
    let (ball, incoming) = flight.at(hit.at);
    let arm = runner.pose(hit.at).unwrap().receiving;
    let old = runner.pose(hit.at - VELOCITY_DT).unwrap().receiving;
    let axis = arm.wrist - arm.elbow;
    let u = (ball - arm.elbow).dot(axis) / axis.norm_sq();
    assert!((0.1..0.9).contains(&u));
    let surface = (arm.elbow - old.elbow).lerp(arm.wrist - old.wrist, u) / VELOCITY_DT;
    let n = (ball - arm.elbow).reject(axis.normalized()).normalized();
    let before = (incoming - surface).dot(n);
    let after = (hit.velocity - surface).dot(n);
    assert!(before < 0. && after > 0.);
    assert!((before * BODY_E_N + after).abs() < 1e-8);
    assert!((hit.velocity - incoming).reject(n).norm() < 1e-8);
}

#[test]
fn a_glance_into_an_adjacent_surface_stays_loose_and_outside_the_runner() {
    let mut ricochets = 0;
    for wide in [1.35, 1.40, 1.45, 1.95] {
        for runner_lane in [0.25, 0.46] {
            let mut trial = Trial {
                // Force the old route to exercise the impact response even when avoidable.
                protect_lane: false,
                wide,
                runner_lane,
                runner_distance: 9.4,
                ..Trial::default()
            };
            trial.player.throws = bb_observe::Hand::Right;
            for chase in [false, true] {
                let mut trial = trial;
                if chase {
                    trial.setup = super::super::Setup::OnBag;
                    trial.player.height = 2.2;
                    trial.player.a_lat = 9.4;
                    trial.player.reaction = 0.1;
                    trial.arm_scale = 1.10;
                    trial.read_error = -0.50;
                    trial.runner_speed = 11.;
                    trial.runner_distance = 12.32;
                }
                let play = trial.run().unwrap();
                if play.facts.ball_part.is_none() {
                    continue;
                }
                assert!(play.facts.control.is_none() && play.facts.defender_touch.is_none());
                let mut last = play.facts.crossing;
                for t in play.rebound_times() {
                    ricochets += 1;
                    assert!(t > last);
                    let ball = play.frame(t).unwrap().ball;
                    assert!(nearest(&play.runner, t, ball).unwrap().gap.abs() < 1e-7);
                    last = t;
                }
                for i in 0..=100 {
                    let t = play.facts.crossing + f64::from(i) * 0.001;
                    let frame = play.frame(t).unwrap();
                    assert!(!frame.held);
                    assert!(nearest(&play.runner, t, frame.ball).unwrap().gap >= -1e-7);
                }
            }
        }
    }
    assert!(ricochets > 0);
}
