//! How hard fielders throw (agent-models §5.5; issues #125 and #126).
use super::*;

const LF: usize = 6;

/// The left fielder with the ball 75 m out and no out to try for, the batter `s` m along his way
/// round the bases at `v` m/s: the share of his arm he throws to second with.
fn lob(s: f64, v: f64) -> f64 {
    let fx = fixture(&[]);
    let batter = RunnerIn {
        id: fx.st.batter,
        base: 0,
        speed: TYPICAL_RUNNER_SPEED,
        tau_s: RUNNER_TAU,
    };
    let inp = input(&fx, vec![batter]);
    let mut st = fx.st.clone();
    let mut sim = new_sim(&inp, &mut st);
    sim.t = 4.0;
    held_at(&mut sim, LF, Vec3::new(-40.0, 63.0, 0.0));
    (sim.r[0].s, sim.r[0].v) = (s, v);
    sim.no_play_effort(LF, base_pos(2))
}

#[test]
fn an_outfielder_lobs_it_in_unless_a_runner_could_go_on() {
    // Nobody moving, or a batter a few metres out of the box who has first anyway: a lob.
    assert_eq!(lob(BASE_L, 0.0), throwing::LOB_EFFORT);
    assert_eq!(lob(0.3 * BASE_L, 7.0), throwing::LOB_EFFORT);
    // Rounding first at speed he could go for second: harder, the farther he has got, until no
    // throw keeps him from it and third is the base to hold.
    let rounding: Vec<f64> = (0..=4).map(|k| lob(BASE_L + 2.0 * k as f64, 7.5)).collect();
    assert!(rounding.windows(2).all(|w| w[1] >= w[0]), "{rounding:?}");
    assert!(rounding[4] > throwing::LOB_EFFORT, "{rounding:?}");
    assert!(
        rounding
            .iter()
            .all(|e| (throwing::LOB_EFFORT..=1.0).contains(e))
    );
}

#[test]
fn an_outfielder_throws_hard_at_a_runner_he_could_only_just_miss() {
    // The batter past second at full speed, step by step on his way to third.
    let to_third: Vec<f64> = (0..=9)
        .map(|k| lob((2.0 + 0.1 * k as f64) * BASE_L, 8.0))
        .collect();
    // Third is not given up while the race is close: his whole arm. Once the runner is all but
    // there, home is the base to hold, and the ball comes in softly.
    assert_eq!(to_third[0], 1.0, "{to_third:?}");
    assert!(to_third.contains(&throwing::LOB_EFFORT), "{to_third:?}");
}

#[test]
fn a_hurried_feed_is_no_harder_than_a_set_one() {
    // A feed to second is thrown under the arm he has: letting go early costs him speed only
    // once what is left of his arm is less than that.
    let fx = fixture(&[]);
    let inp = input(&fx, vec![]);
    let mut st = fx.st.clone();
    let mut sim = new_sim(&inp, &mut st);
    sim.t = 2.0;
    const SS: usize = 5;
    held_at(&mut sim, SS, base_pos(2) + Vec3::new(-16.0, -4.0, 0.0));
    let bag = base_pos(2);
    let su = sim.set_up_for(SS, bag);
    let share = sim.infield_throw(SS, bag).expect("a throw to a base");
    let set = sim.release_speed(SS, bag, &su, 0.0);
    assert!((set - share * sim.f[SS].a.arm).abs() < 1e-9);
    assert!((sim.release_speed(SS, bag, &su, 1.0) - set).abs() < 1e-9);
    // Not to a base: no share.
    assert!(sim.infield_throw(SS, Vec3::new(5.0, 20.0, 0.0)).is_none());
}
