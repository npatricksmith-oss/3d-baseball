//! A ball in the air to the outfield that every outfielder has left to the others: one of them
//! goes for it while it is still up (agent-models §5.7, `outfielder_to_reconsider`; #144).
use super::*;

const SECOND: usize = 3;

fn runners(fx: &Fixture) -> Vec<RunnerIn> {
    vec![RunnerIn {
        id: fx.st.batter,
        base: 0,
        speed: TYPICAL_RUNNER_SPEED,
        tau_s: RUNNER_TAU,
    }]
}

/// A ball off the bat up the middle or into a gap, `deg` from straightaway centre, all three
/// outfielders known to have left it and the second baseman known to be going with call `tier`.
fn left_to_the_infield(sim: &mut Sim, deg: f64, level: f64, up: f64, tier: u8) {
    let (s, c) = (m::sin(deg.to_radians()), m::cos(deg.to_radians()));
    let v = Vec3::new(level * s, level * c, up);
    loose_ball(sim, 0.6, Vec3::new(5.0 * s, 5.0 * c, 1.5), v);
    sim.t += CALL_HEARD_S + 2.0 * DT;
    assert!(sim.ball_still_up());
    known_chaser(sim, SECOND, tier);
    for i in 6..9 {
        known_doing(sim, i, Role::Idle);
    }
}

fn outfielders_going(roles: &[Role]) -> Vec<usize> {
    (6..9).filter(|&i| roles[i] == Role::Chase).collect()
}

/// (level speed, upward speed): liners that come down in the infield and run on to the
/// outfield, low flies over it, and a high fly.
const TO_THE_OUTFIELD: [(f64, f64); 4] = [(38.0, 4.0), (34.0, 9.0), (24.0, 14.0), (22.0, 24.0)];

#[test]
fn one_outfielder_goes_for_a_ball_in_the_air_that_all_three_left() {
    let fx = fixture(&[]);
    let inp = input(&fx, runners(&fx));
    let mut down_in_the_infield = 0;
    for (level, up) in TO_THE_OUTFIELD {
        for deg in [-25.0, -15.0, -5.0, 5.0, 15.0, 25.0] {
            let mut st = fx.st.clone();
            let mut sim = new_sim(&inp, &mut st);
            left_to_the_infield(&mut sim, deg, level, up, 0);
            let (_, x, y) = sim.public_path().first_bounce().unwrap();
            down_in_the_infield += u32::from(m::hypot(x, y) < INFIELD_BREAK_R);
            let first = (6..9)
                .find(|&i| (6..9).all(|j| i == j || sim.publicly_before(i, j)))
                .unwrap();
            for (tick, roles) in hearing_cycles(&mut sim, 0.8).iter().enumerate() {
                assert_eq!(
                    outfielders_going(roles),
                    [first],
                    "{level} m/s level, {up} up, {deg} deg, tick {tick}"
                );
            }
        }
    }
    assert!(down_in_the_infield > 0, "some come down in the infield");
}

#[test]
fn the_outfield_leaves_a_pop_up_over_the_infield_to_the_infielder() {
    let fx = fixture(&[]);
    let inp = input(&fx, runners(&fx));
    for deg in [-20.0, 0.0, 20.0] {
        let mut st = fx.st.clone();
        let mut sim = new_sim(&inp, &mut st);
        left_to_the_infield(&mut sim, deg, 3.0, 24.0, 0);
        for roles in hearing_cycles(&mut sim, 0.8) {
            assert_eq!(outfielders_going(&roles), [0; 0], "{deg} deg");
        }
    }
}

/// An infielder who is sure of a shallow fly keeps the outfield off it. When he is no longer
/// sure, one outfielder goes, from a new look at the ball: his last one is too old to go by.
#[test]
fn an_outfielder_goes_when_the_infielder_is_no_longer_sure() {
    let fx = fixture(&[]);
    let inp = input(&fx, runners(&fx));
    let mut st = fx.st.clone();
    let mut sim = new_sim(&inp, &mut st);
    left_to_the_infield(&mut sim, 10.0, 16.0, 27.0, 2);
    for roles in hearing_cycles(&mut sim, HEAR_READ_AGE_S) {
        assert_eq!(outfielders_going(&roles), [0; 0], "he has called it");
    }
    let withdrawn = sim.t;
    sim.f[SECOND].call = 0;
    let after = hearing_cycles(&mut sim, 0.8);
    assert!(sim.ball_still_up());
    let went = outfielders_going(after.last().unwrap());
    assert_eq!(went.len(), 1, "one goes: {went:?}");
    assert!(sim.f[went[0]].read_at >= withdrawn, "he looked again");
}
