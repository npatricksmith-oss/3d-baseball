use super::super::{Setup, Trial, bag_gap};
use super::*;
use bb_observe::Hand;

fn chase(setup: Setup, hand: Hand) -> Trial {
    let mut trial = Trial {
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

// Independent signed separation along the three diamond axes.
fn gap(m: &Motion, t: f64, runner: Vec3) -> f64 {
    separation(m, m.soles(t), runner)
}

fn separation(m: &Motion, soles: [Vec3; 2], runner: Vec3) -> f64 {
    let length = m.body.sole_length();
    let (a, b) = if m.body.lateral().y < 0. {
        (length, SHOE_WIDTH)
    } else {
        (SHOE_WIDTH, length)
    };
    soles
        .into_iter()
        .map(|p| {
            let d = p - runner;
            ((d.x + d.y).abs() * K - (RUNNER_SHOE + a) * 0.5)
                .max((d.x - d.y).abs() * K - (SHOE_WIDTH + b) * 0.5)
                .max(d.z.abs() - HEIGHT)
        })
        .fold(f64::INFINITY, f64::min)
}

// The two intervals on either side of the clearance frame must also
// keep the prisms apart when the inspector interpolates at slow speed.
fn check_clearance(m: &Motion, runner: &Approach) {
    let t = runner.clearance().unwrap();
    let at = runner.contact().unwrap();
    assert!(at < t && t < runner.touch());
    assert!((runner.shoe(t, m).z - CLEAR).abs() <= EPS);
    let prev = (t * 120.).floor() / 120.;
    for end in [prev.max(at), prev + 1. / 120.] {
        for i in 1..10 {
            let u = f64::from(i) / 10.;
            let p = runner.shoe(t, m).lerp(runner.shoe(end, m), u);
            let soles = std::array::from_fn(|j| m.soles(t)[j].lerp(m.soles(end)[j], u));
            assert!(separation(m, soles, p) >= -EPS);
        }
    }
}

#[test]
fn a_clear_stride_is_unchanged_and_an_impact_checks_the_runner_before_touch() {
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
                    let p = play.facts;
                    let expected = trial.runner_distance / trial.runner_speed;
                    let foot = |t| play.runner.shoe(t, &play.motion);
                    if let Some(at) = p.runner_contact {
                        hit += 1;
                        check_clearance(&play.motion, &play.runner);
                        assert!(at < expected && expected < p.runner_touch);
                        assert_eq!(foot(at), free(at - expected, trial.runner_speed));
                        assert!(gap(&play.motion, at, foot(at)).abs() <= EPS);
                        assert!(gap(&play.motion, at - 1e-5, foot(at - 1e-5)) > 0.);
                        let center = p.runner_contact_point.unwrap() - foot(at);
                        assert!(center.dot(ALONG).abs() <= RUNNER_SHOE * 0.5 + EPS);
                        assert!(center.dot(ACROSS).abs() <= SHOE_WIDTH * 0.5 + EPS);
                        assert!((-EPS..=HEIGHT + EPS).contains(&center.z));
                    } else {
                        clear += 1;
                        assert!(play.runner.clearance().is_none());
                        assert!(p.runner_contact_point.is_none());
                        assert_eq!(p.runner_touch, expected);
                    }
                    for i in -200..=500 {
                        let t = expected + f64::from(i) * 0.001;
                        if t < p.runner_contact.unwrap_or(f64::INFINITY) {
                            assert_eq!(foot(t), free(t - expected, trial.runner_speed));
                        }
                        assert!(gap(&play.motion, t, foot(t)) >= -EPS);
                    }
                    assert!(bag_gap(foot(p.runner_touch - 1e-5), RUNNER_SHOE, true) > 0.);
                    assert_eq!(bag_gap(foot(p.runner_touch), RUNNER_SHOE, true), 0.);
                    assert_eq!(
                        p.out,
                        p.defender_touch.is_some_and(|at| at < p.runner_touch)
                    );
                }
            }
        }
    }
    assert!(clear > 0 && hit > 0);
}

#[test]
fn a_glancing_blow_between_recorded_samples_still_counts() {
    // Sweep release spacing until contact would have begun and ended
    // entirely between two 120 Hz samples of an unimpeded approach.
    let mut glances = 0;
    for setup in [Setup::OnBag, Setup::Straddle] {
        let play = chase(setup, Hand::Right).run().unwrap();
        let m = &play.motion;
        for i in 0..=800 {
            let eta = 0.8 + f64::from(i) * 0.001;
            let speed = 11.0;
            let r = Approach::new(eta * speed, speed, m).unwrap();
            let Some(t) = r.contact() else { continue };
            let before = (t * 120.).floor() / 120.;
            let after = before + 1. / 120.;
            let nominal = |s| gap(m, s, free(s - r.scheduled, speed));
            if nominal(before) > 0. && nominal(t + 1e-5) < 0. && nominal(after) > 0. {
                assert!(gap(m, t + 1e-5, r.shoe(t + 1e-5, m)) >= -EPS);
                assert!(r.touch() > eta);
                glances += 1;
            }
        }
    }
    assert!(glances > 0);
}

#[test]
fn the_force_uses_the_recovered_plant_even_when_the_free_stride_would_win() {
    let mut delays = 0;
    for speed in [24., 28., 30.] {
        for wide in [2.1, 2.25, 2.4] {
            let mut trial = Trial {
                wide,
                speed,
                runner_speed: 4.,
                ..Trial::default()
            };
            trial.player.throws = Hand::Right;
            trial.player.a_lat = 9.4;
            trial.player.reaction = 0.1;
            let reference = trial.run().unwrap();
            let Some(force) = reference.facts.defender_touch else {
                continue;
            };
            // Place an unimpeded stride just ahead of each observed return.
            let eta = force - 0.005;
            trial.runner_distance = eta * trial.runner_speed;
            let play = trial.run().unwrap();
            let f = play.facts;
            assert_eq!(f.defender_touch, Some(force));
            if f.runner_touch > force {
                assert!(f.runner_contact.unwrap() < eta);
                assert!(f.out);
                let runner = play.frame(eta).unwrap().runner;
                assert!(bag_gap(runner, RUNNER_SHOE, true) > 0.);
                delays += 1;
            }
        }
    }
    assert!(delays > 0);
}
