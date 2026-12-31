use super::super::{Approach, Trial};
use super::*;
use bb_observe::Hand;

#[test]
fn the_same_normal_impulse_checks_both_players_and_support_reduces_the_tilt() {
    let s = Surface {
        gap: 0.,
        point: Vec3::Z,
        normal: -ALONG,
        kind: "Torso",
    };
    let [mr, mf] = [80., 100.];
    let free = Hit::resolve(1., s, 4., [mr, mf], false);
    let set = Hit::resolve(1., s, 4., [mr, mf], true);
    assert_eq!(free.impulse, set.impulse);
    assert!((free.impulse * (1. / mr + 1. / mf) - 1.05 * 0.52 * 4.).abs() < EPS);
    assert!(free.runner.tilt.dot(free.fielder.tilt) < 0.);
    assert!(set.fielder.tilt.norm() < free.fielder.tilt.norm());
    for response in [free.runner, free.fielder, set.fielder] {
        let mut prev = 0.;
        for i in 0..100 {
            let now = 0.95 + f64::from(i) * 0.01;
            let step = response.clock(now);
            assert!(step > prev && step <= now);
            assert!((response.time(step) - now).abs() < EPS);
            prev = step;
        }
    }
}

#[test]
fn a_glancing_contact_between_two_recorded_samples_still_counts() {
    // Approach a tangent by moving the lane out. Keep both players on
    // their *uninterrupted* paths when checking the two adjacent frames.
    let mut found = 0;
    for wide in [1.25, 1.4, 1.55] {
        let mut trial = Trial {
            wide,
            runner_distance: 24.,
            ..Trial::default()
        };
        trial.player.throws = Hand::Right;
        let motion = trial.run().unwrap().motion;
        let (mut lo, mut hi) = (0., 0.55);
        for _ in 0..18 {
            let runner_lane = (lo + hi) * 0.5;
            let r = Approach::new(&Trial {
                runner_lane,
                runner_distance: 9.4,
                ..trial
            })
            .unwrap();
            let Some(hit) =
                Hit::find(&motion, &r, [trial.runner_mass, trial.fielder_mass]).unwrap()
            else {
                hi = runner_lane;
                continue;
            };
            lo = runner_lane;
            let before = (hit.at * 120.).floor() / 120.;
            let gap = |t| nearest(&motion, &r, t).unwrap().gap;
            assert!(gap(hit.at).abs() <= EPS);
            assert!(gap(hit.at - 1e-5) > 0.);
            if gap(before) > 0. && gap(hit.at + 1e-5) < 0. && gap(before + 1. / 120.) > 0. {
                found += 1;
            }
        }
    }
    assert!(found > 0);
}
