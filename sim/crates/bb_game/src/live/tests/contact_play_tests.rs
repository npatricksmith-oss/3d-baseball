//! The contact play and the hold behind it (agent-models §6.3, "The contact play").
use super::*;
use crate::tactics::Infield;

/// What the runner on third (with others on `on`) does on a ball hit down at `v`, in `plays`
/// plays with their own draws: (goes, stays, judges the race himself).
fn answers(on: &[(AgentId, u8)], outs: u8, infield: Infield, r: Vec3, v: Vec3) -> [usize; 3] {
    let mut fx = fixture(on);
    fx.st.outs = outs;
    let men: Vec<_> = std::iter::once((fx.st.batter, 0))
        .chain(on.iter().copied())
        .map(|(id, base)| RunnerIn {
            id,
            base,
            speed: TYPICAL_RUNNER_SPEED,
            tau_s: RUNNER_TAU,
        })
        .collect();
    let k = on.iter().position(|&(_, b)| b == 3).unwrap() + 1;
    let mut n = [0; 3];
    for play in 0..PLAYS as u32 {
        let mut inp = input(&fx, men.clone());
        inp.play = play;
        inp.runner_start.field.infield = infield;
        let mut st = fx.st.clone();
        let mut sim = new_sim(&inp, &mut st);
        sim.t = 0.65;
        sim.no_catch_at = Some(0.6);
        sim.set_free(BallState {
            r,
            v,
            w: Vec3::ZERO,
        });
        let i = match sim.contact_play(k, None) {
            Some(true) => 0,
            Some(false) => 1,
            None => 2,
        };
        n[i] += 1;
    }
    n
}

const PLAYS: usize = 400;
/// Off the bat toward second base's left-field side, past the pitcher.
const NEAR: Vec3 = Vec3::new(-3.0, 9.0, 0.3);
const TO_SHORT: Vec3 = Vec3::new(-10.0, 30.0, 0.0);
/// At the pitcher's feet.
const BACK_AT_HIM: Vec3 = Vec3::new(0.0, 32.0, 0.0);
const UP_THE_MIDDLE: Vec3 = Vec3::new(0.0, 9.0, 0.3);

fn share(n: usize) -> f64 {
    n as f64 / PLAYS as f64
}

#[test]
fn with_the_infield_in_he_goes_on_contact_or_waits_until_it_is_through() {
    let third = [(0x0008, 3)];
    let second_too = [(0x0007, 2), (0x0008, 3)];
    let go = |on: &[(AgentId, u8)], outs| {
        let [goes, stays, own] = answers(on, outs, Infield::In, NEAR, TO_SHORT);
        assert_eq!(own, 0);
        assert_eq!(goes + stays, PLAYS);
        share(goes)
    };
    let (none_out, one_out) = (go(&third, 0), go(&third, 1));
    assert!(none_out < 0.25, "none out he waits: went {none_out}");
    assert!((0.4..0.6).contains(&one_out), "went {one_out}");
    assert!(go(&second_too, 1) > one_out + 0.1);
    // Once it is by the infielders he judges for himself.
    let through = answers(
        &third,
        1,
        Infield::In,
        Vec3::new(-12.0, 38.0, 0.1),
        TO_SHORT,
    );
    assert_eq!(through, [0, 0, PLAYS]);
}

#[test]
fn with_the_infield_back_he_goes_unless_it_is_hit_back_to_the_pitcher() {
    let third = [(0x0008, 3)];
    let [past, stays, _] = answers(&third, 1, Infield::Auto, NEAR, TO_SHORT);
    let [at_him, ..] = answers(&third, 1, Infield::Auto, UP_THE_MIDDLE, BACK_AT_HIM);
    assert_eq!(stays, 0, "he is never told to wait");
    assert!(share(past) > 0.65, "went {}", share(past));
    assert!(share(at_him) < 0.55, "went {}", share(at_him));
}

#[test]
fn it_is_not_his_choice_when_he_is_forced_or_with_two_out() {
    let full = [(0x0006, 1), (0x0007, 2), (0x0008, 3)];
    assert_eq!(
        answers(&full, 1, Infield::In, NEAR, TO_SHORT),
        [0, 0, PLAYS]
    );
    let third = [(0x0008, 3)];
    assert_eq!(
        answers(&third, 2, Infield::In, NEAR, TO_SHORT),
        [0, 0, PLAYS]
    );
}

/// A catcher's tag after an infielder's throw takes what a tag at any base takes; the long tag
/// at home (owner Q86) is for a throw from the outfield.
#[test]
fn the_tag_at_home_is_long_only_after_a_throw_from_the_outfield() {
    let fx = fixture(&[(0x0008, 3)]);
    let inp = input(&fx, vec![]);
    let mut st = fx.st.clone();
    let mut sim = new_sim(&inp, &mut st);
    let mut at = |y: f64| {
        sim.set_free(BallState {
            r: Vec3::new(0.0, y, 0.1),
            v: Vec3::ZERO,
            w: Vec3::ZERO,
        });
        (sim.tag_extra(4), sim.tag_extra(3))
    };
    let (near, far) = (at(30.0), at(80.0));
    assert_eq!(near.0, near.1);
    assert!(far.0 > near.0 + 0.1);
    assert_eq!(far.1, near.1);
    // A ball an outfielder has had keeps the long tag on its way in.
    sim.out.secured.push((1.0, sim.f[7].id));
    sim.set_free(BallState {
        r: Vec3::new(0.0, 30.0, 1.0),
        v: Vec3::ZERO,
        w: Vec3::ZERO,
    });
    assert_eq!(sim.tag_extra(4), far.0);
}
