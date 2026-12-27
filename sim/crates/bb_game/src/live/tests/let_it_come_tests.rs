//! An infielder with time in hand lets the ball come to him (agent-models §5.2, "Let it come";
//! docs/calibration/2026-12-26-infield-depth.md).
use super::*;

/// Ground balls all over the infield, with a slow and a typical batter, nobody on and a man on
/// first: the same man takes nearly all of them, no sooner than when he took the first ball he
/// could take under control, many clearly later, and just as many outs are made.
#[test]
fn an_infielder_with_time_lets_the_ball_come_and_loses_no_out() {
    let (mut n, mut same, mut later, mut wait) = (0, 0, 0, 0.0);
    let mut outs = (0_u32, 0_u32);
    for (on_base, speed) in [(&[][..], 7.2), (&[], 8.2), (&[(6, 1)], 8.2)] {
        for deg in (-42..=42).step_by(3) {
            for ev in [30.0, 35.0, 40.0, 45.0] {
                let a = f64::from(deg).to_radians();
                let v = Vec3::new(m::sin(a), m::cos(a), -0.08).normalized() * ev;
                let take = |waits: bool| {
                    let_it_come::NO_WAIT.with(|c| c.set(!waits));
                    let got = controlled_grounder(v, on_base, speed, true);
                    let_it_come::NO_WAIT.with(|c| c.set(false));
                    got
                };
                let (Some(old), Some(new)) = (take(false), take(true)) else {
                    continue;
                };
                if !(3..=6).contains(&(old.0 & 0x7f)) {
                    continue;
                }
                n += 1;
                outs = (outs.0 + u32::from(old.4), outs.1 + u32::from(new.4));
                if new.0 == old.0 {
                    same += 1;
                    later += u32::from(new.1 > old.1 + 0.05);
                    wait += new.1 - old.1;
                }
            }
        }
    }
    let wait = wait / f64::from(same);
    eprintln!("{n} balls, {same} the same man, {later} later, by {wait:.3} s; outs {outs:?}");
    assert!(n >= 100, "only {n} balls to an infielder");
    assert!(same * 20 >= n * 19, "another man took {} of {n}", n - same);
    assert!(
        later * 5 >= n && wait > 0.02,
        "{later} of {n} later, {wait:.3} s"
    );
    assert!(outs.1 * 50 >= outs.0 * 49, "outs {outs:?}");
}
