//! A ball lost in the sun (agent-models §5.1, "Lost in the sun"; #148;
//! docs/calibration/2026-12-25-lost-in-the-sun.md).
use super::*;
use crate::live::sun_glare::hides;
use bb_math::units::DEG;

/// High flies to the outfield, launched from 50° to 64° up, all over the field.
fn high_flies() -> impl Iterator<Item = Vec3> {
    [50.0, 57.0, 64.0].into_iter().flat_map(|up| {
        [82.0, 92.0].into_iter().flat_map(move |mph| {
            [-32.0, -24.0, -16.0, -8.0, 0.0, 8.0, 16.0, 24.0, 32.0].map(|to: f64| {
                let (up, to): (f64, f64) = (up * DEG, to * DEG);
                Vec3::new(m::sin(to) * m::cos(up), m::cos(to) * m::cos(up), m::sin(up))
                    * (mph * MPH)
            })
        })
    })
}

fn live_input(fx: &Fixture, v: Vec3, sun: Option<Vec3>) -> LiveInput<'_> {
    let mut inp = input(
        fx,
        vec![RunnerIn {
            id: fx.st.batter,
            base: 0,
            speed: TYPICAL_RUNNER_SPEED,
            tau_s: RUNNER_TAU,
        }],
    );
    inp.ball.v = v;
    inp.fattrs = core::array::from_fn(FielderAttrs::average);
    inp.sun = sun;
    inp
}

fn play(fx: &Fixture, v: Vec3, sun: Option<Vec3>) -> LiveOutput {
    simulate_live(&live_input(fx, v, sun), &mut fx.st.clone())
}

fn caught(out: &LiveOutput) -> bool {
    out.events.iter().any(|e| matches!(e, Event::Catch { .. }))
}

/// The way from the eye of the man who ends under the ball to the ball, `before` s before it
/// comes down.
fn way_to_ball(out: &LiveOutput, before: f64) -> Vec3 {
    let down = out.path.first_bounce().unwrap();
    let eye = Vec3::new(down.1, down.2, EYE_H);
    let to = out.path.at(down.0 - before).0 - eye;
    to * (1.0 / to.norm())
}

#[test]
fn the_sun_hides_only_a_ball_near_it_and_a_far_ball_more_than_a_near_one() {
    let sun = Vec3::new(0.0, m::cos(45.0 * DEG), m::sin(45.0 * DEG));
    let at = |off: f64, d: f64| {
        let up = (45.0 + off) * DEG;
        hides(
            sun,
            Vec3::ZERO,
            Vec3::new(0.0, m::cos(up), m::sin(up)) * d,
            0.0366,
        )
    };
    // The largest angle at which a ball this far is hidden.
    let widest = |d: f64| {
        (0..400)
            .map(|k| 0.1 * f64::from(k))
            .take_while(|&off| at(off, d))
            .last()
    };
    let (near, mid, far) = (widest(5.0), widest(25.0), widest(60.0));
    assert!(near < mid && mid < far, "{near:?} {mid:?} {far:?} deg");
    assert!(far.unwrap() < 30.0, "{far:?}");
    assert!(
        !hides(sun, Vec3::ZERO, Vec3::new(0.0, -30.0, 30.0), 0.0366),
        "sun behind him"
    );
}

#[test]
fn some_high_flies_that_come_out_of_the_sun_fall_and_are_called_lost_in_it() {
    let fx = fixture(&[]);
    let (mut flies, mut fell, mut lost) = (0, 0, 0);
    for v in high_flies() {
        let plain = play(&fx, v, None);
        if !caught(&plain) {
            continue;
        }
        for before in [1.0, 2.0, 3.0] {
            let inp = live_input(&fx, v, Some(way_to_ball(&plain, before)));
            let out = simulate_live(&inp, &mut fx.st.clone());
            let called = lost_in_sun(&inp, &fx.st, &out);
            flies += 1;
            fell += u32::from(!caught(&out));
            lost += u32::from(called.is_some());
            assert!(
                called.is_none() || !caught(&out),
                "a caught ball is not called lost"
            );
        }
    }
    assert!(flies >= 100, "{flies} flies caught without the sun");
    // Most are still caught: he saw enough of it before and after.
    assert!(
        fell * 20 >= flies && fell * 2 <= flies,
        "{fell} of {flies} fell"
    );
    assert!(
        lost * 3 >= fell * 2,
        "{lost} of the {fell} called lost in the sun"
    );
}

#[test]
fn a_sun_that_no_one_looks_toward_changes_nothing() {
    let fx = fixture(&[]);
    // Low over centre field, behind every outfielder.
    let sun = Vec3::new(0.0, m::cos(12.0 * DEG), m::sin(12.0 * DEG));
    for v in high_flies() {
        let inp = live_input(&fx, v, Some(sun));
        let (plain, sunny) = (play(&fx, v, None), simulate_live(&inp, &mut fx.st.clone()));
        assert_eq!(
            format!("{:?}{:?}", plain.facts, plain.secured),
            format!("{:?}{:?}", sunny.facts, sunny.secured)
        );
        assert!(lost_in_sun(&inp, &fx.st, &sunny).is_none());
    }
}
