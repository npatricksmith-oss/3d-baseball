//! Double plays that the first baseman starts (issue #159; agent-models §5.5, §5.7): the
//! pivot after his throw, when that throw on is expected, and who takes it at first.
use super::*;

const PITCHER: usize = 0;
const FIRST: usize = 2;
const SHORTSTOP: usize = 5;

/// Where a first baseman fielded the ball, a few steps in front of his bag.
fn in_front_of_first() -> Vec3 {
    Vec3::new(18.0, 16.0, 0.0)
}

#[test]
fn the_pivot_after_a_first_basemans_throw_takes_longer() {
    let bag = base_pos(2);
    // With the runner far off, and with him sliding in (which costs any pivot man more).
    for (short_m, slide_s) in [(12.0, 0.0), (2.8, throwing::PIVOT_SLIDE_DELAY_S)] {
        let (sim, caught, _, released) = feed_from(FIRST, in_front_of_first(), bag, 3.0, short_m);
        assert_eq!(
            sim.out.pivot_slide.is_some(),
            short_m < 5.0,
            "the premise: the slide"
        );
        let pivot = released - caught;
        assert!(
            (pivot - throwing::PIVOT_S_50 - throwing::LANE_PIVOT_EXTRA_S_50 - slide_s).abs()
                <= 0.03 + DT,
            "runner {short_m} m short: {pivot:.3} s"
        );
    }
}

#[test]
fn the_throw_on_is_expected_from_the_touch_of_second() {
    // The pivot man took the feed off the bag. The man covering first judges when his throw
    // gets there; the world says when he lets it go.
    let fx = fixture(&[(5, 1)]);
    let runner = |id, base| RunnerIn {
        id,
        base,
        speed: TYPICAL_RUNNER_SPEED,
        tau_s: RUNNER_TAU,
    };
    let inp = input(&fx, vec![runner(fx.st.batter, 0), runner(5, 1)]);
    for off in [1.5, 2.5, 3.5] {
        let mut st = fx.st.clone();
        let mut sim = new_sim(&inp, &mut st);
        sim.t = 2.0;
        held_at(&mut sim, SHORTSTOP, base_pos(2) + Vec3::new(-off, 0.0, 0.0));
        sim.secured_at = sim.t;
        let f = &mut sim.f[SHORTSTOP];
        (f.up_at, f.vel) = (sim.t, Vec3::ZERO);
        f.catch_received_throw = true;
        (f.pivot, f.pivot_wait_bag) = (true, true);
        f.set_base = throwing::pivot_s(f.a.transfer_quick, false);
        (f.set_quick, f.target) = (f.set_base, base_pos(2));
        (sim.r[0].s, sim.r[0].v, sim.r[0].goal) = (4.0, 7.5, 1);
        (sim.r[1].s, sim.r[1].v, sim.r[1].goal) = (BASE_L + 12.0, 7.5, 2);
        let believed = sim.feed_seen(SHORTSTOP, 1);
        let touch = sim.carry_run(SHORTSTOP, 2, true).0;
        assert!(touch > sim.t + 0.2, "the premise: he has to run to the bag");
        let flight = throw_time(
            THROW_EFFORT * sim.f[SHORTSTOP].a.arm * throwing::PIVOT_SHARE,
            (base_pos(1) - sim.f[SHORTSTOP].pos).norm(),
        );
        let expected = touch + throwing::PIVOT_S_50 + flight;
        assert!(
            (believed - expected).abs() < 0.1,
            "{off} m off: {believed:.3}, {expected:.3}"
        );
    }
}

/// The first baseman has thrown to second from `from`, with the pitcher at `pitcher` on his
/// way to cover first at `pace`; the ball is in the shortstop's hands at the bag.
fn thrown_to_second<T>(from: Vec3, pitcher: Vec3, pace: f64, then: impl Fn(&mut Sim) -> T) -> T {
    let fx = fixture(&[(5, 1)]);
    let runner = |id, base| RunnerIn {
        id,
        base,
        speed: TYPICAL_RUNNER_SPEED,
        tau_s: RUNNER_TAU,
    };
    let inp = input(&fx, vec![runner(fx.st.batter, 0), runner(5, 1)]);
    let mut st = fx.st.clone();
    let mut sim = new_sim(&inp, &mut st);
    sim.t = 2.0;
    held_at(&mut sim, SHORTSTOP, base_pos(2));
    (sim.f[SHORTSTOP].pivot, sim.f[SHORTSTOP].pivot_wait_bag) = (true, false);
    sim.ball_since = sim.t - 1.0;
    known_doing(&mut sim, FIRST, Role::Chase);
    known_doing(&mut sim, PITCHER, Role::Cover(1));
    (sim.f[FIRST].pos, sim.f[FIRST].vel, sim.f[FIRST].target) = (from, Vec3::ZERO, from);
    sim.f[PITCHER].pos = pitcher;
    sim.f[PITCHER].vel = (base_pos(1) - pitcher).normalized() * pace;
    (sim.r[0].s, sim.r[0].v, sim.r[0].goal) = (10.0, 7.5, 1);
    let id = sim.f[FIRST].id;
    sim.out.released.push((sim.t - 0.8, id));
    then(&mut sim)
}

#[test]
fn he_goes_back_to_first_and_the_pitcher_leaves_it_to_him() {
    let halfway = Vec3::new(10.0, 17.5, 0.0);
    thrown_to_second(in_front_of_first(), halfway, 5.0, |sim| {
        sim.back_to_first();
        assert_eq!(sim.f[FIRST].role, Role::Cover(1));
        assert_eq!(sim.f[FIRST].target, base_pos(1));
        assert_eq!(
            sim.f[PITCHER].role,
            Role::Cover(1),
            "he does not know it yet"
        );
        let_calls_be_heard(sim);
        assert_ne!(sim.f[PITCHER].role, Role::Cover(1), "he has seen it");
        assert_eq!(sim.receiver_for(SHORTSTOP, 1), FIRST);
    });
}

#[test]
fn he_leaves_first_to_a_pitcher_who_is_there_sooner() {
    let far = Vec3::new(15.0, 28.0, 0.0);
    thrown_to_second(far, base_pos(1), 0.0, |sim| {
        sim.back_to_first();
        assert_eq!(sim.f[FIRST].role, Role::Chase);
        assert_eq!(sim.receiver_for(SHORTSTOP, 1), PITCHER);
    });
}

#[test]
fn he_goes_back_only_after_his_own_throw_with_the_batter_still_to_play_on() {
    let halfway = Vec3::new(10.0, 17.5, 0.0);
    thrown_to_second(in_front_of_first(), halfway, 5.0, |sim| {
        sim.r[0].out = true;
        sim.back_to_first();
        assert_eq!(sim.f[FIRST].role, Role::Chase, "the batter is out");
        sim.r[0].out = false;
        let other = sim.f[3].id;
        sim.out.released.push((sim.t, other));
        sim.back_to_first();
        assert_eq!(sim.f[FIRST].role, Role::Chase, "another man threw it");
    });
}
