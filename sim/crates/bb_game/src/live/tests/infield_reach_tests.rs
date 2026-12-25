//! How far a fielder reaches for a low ball and with a dive on the run (agent-models §5.3;
//! docs/calibration/2026-12-25-infield-reach.md, #139).
use super::*;

/// The shortstop.
const SHORT: usize = 5;
/// He sees the ball this long before it passes him.
const LATE_S: f64 = 0.15;

/// A ball passing 1.2 m from him at 20 m/s: he takes it on his feet at the height of his
/// shoulder, but not along the ground: there he has to leave his feet, or it goes by.
#[test]
fn he_leaves_his_feet_for_a_ball_on_the_ground_that_he_reaches_at_his_shoulder() {
    let (high, _) = crossing(SHORT, 1.2, LATE_S, 1.5, true, FULL_REACH_Z, 0.0);
    assert!(secured_at(&high).is_some() && high.out.dives.is_empty());
    let (low, _) = crossing_ball(SHORT, 1.2, LATE_S, 1.5, true);
    let dove = !low.out.dives.is_empty();
    assert!(
        dove || secured_at(&low).is_none(),
        "taken off the ground 1.2 m away on his feet"
    );
}

/// On his feet he reaches a ball on the ground as far as men in the floor-reach test, and one
/// at his shoulder as far as in the functional-reach test; between them, evenly farther.
#[test]
fn his_reach_on_his_feet_grows_with_the_height_of_the_ball() {
    assert_eq!(feet_reach(0.0), FLOOR_REACH);
    assert_eq!(feet_reach(FULL_REACH_Z), REACH + STRETCH);
    assert_eq!(feet_reach(FULL_REACH_Z + 0.5), REACH + STRETCH);
    for k in 0..10 {
        let z = f64::from(k) * FULL_REACH_Z / 10.0;
        assert!(feet_reach(z + FULL_REACH_Z / 10.0) > feet_reach(z));
    }
}

/// The farthest ball on the ground that a dive reaches, `deg` from the way he runs at `speed`.
fn dive_reaches_m(speed: f64, deg: f64) -> f64 {
    let vel = Vec3::new(0.0, speed, 0.0);
    let way = Vec3::new(m::sin(deg.to_radians()), m::cos(deg.to_radians()), 0.0);
    (0..400)
        .map(|k| 0.01 * f64::from(k))
        .take_while(|&h| dive_reach::reaches(way * h, 0.04, vel, DIVE_LUNGE_S))
        .last()
        .expect("a ball at his feet")
}

/// From a stand a dive gets him 1.5 m and his arm, whichever way he goes. At a run it gets him
/// only his arm ahead, for his legs already take him faster than the push would, and less to
/// the side than from a stand.
#[test]
fn a_dive_on_the_run_gains_only_his_arm_ahead() {
    for deg in [0.0, 45.0, 90.0, 180.0] {
        let stand = dive_reaches_m(0.0, deg);
        assert!(
            (stand - (REACH + DIVE)).abs() < 0.02,
            "{deg} deg from a stand: {stand:.2} m"
        );
    }
    let ahead = dive_reaches_m(6.0, 0.0);
    assert!((ahead - REACH).abs() < 0.02, "ahead at a run: {ahead:.2} m");
    let across = dive_reaches_m(6.0, 90.0);
    assert!(
        across > ahead + 0.9 && across < REACH + DIVE - 0.3,
        "across at a run: {across:.2} m"
    );
}

/// A dive begun a moment ago has not yet got him anything beyond his reach on his feet.
#[test]
fn a_dive_starts_from_his_reach_on_his_feet() {
    let to = |h: f64| Vec3::new(h, 0.0, 0.0);
    let feet = feet_reach(0.04);
    assert!(dive_reach::reaches(to(feet - 0.01), 0.04, Vec3::ZERO, 0.0));
    assert!(!dive_reach::reaches(to(feet + 0.01), 0.04, Vec3::ZERO, 0.0));
}
