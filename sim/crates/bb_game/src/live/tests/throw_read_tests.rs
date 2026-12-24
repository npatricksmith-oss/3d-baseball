//! A runner's read of a throw in the air: where the ball is, and the cutoff man who can take it
//! on the way (agent-models §6.4, "His read of a throw in the air"; #124).
use super::*;

const RUNNER: AgentId = 0x0007;
const B1: usize = 2;

/// The batter standing on first, a runner on his way home from second.
fn on_first(fx: &Fixture) -> LiveInput<'_> {
    let one = |id, base| RunnerIn {
        id,
        base,
        speed: TYPICAL_RUNNER_SPEED,
        tau_s: RUNNER_TAU,
    };
    input(fx, vec![one(fx.st.batter, 0), one(RUNNER, 2)])
}

fn set_runners(sim: &mut Sim) {
    (sim.r[0].s, sim.r[0].v, sim.r[0].goal) = (BASE_L, 0.0, 1);
    (sim.r[1].s, sim.r[1].v, sim.r[1].goal) = (3.0 * BASE_L + 8.0, 8.0, 4);
}

#[test]
fn he_places_a_throw_by_the_hand_it_left_and_how_fast_it_goes() {
    let fx = fixture(&[(RUNNER, 2)]);
    let inp = on_first(&fx);
    let mut st = fx.st.clone();
    let mut sim = new_sim(&inp, &mut st);
    set_runners(&mut sim);
    let from = Vec3::new(35.0, 75.0, 0.0);
    throw_to_base(&mut sim, from, 4, 37.0);
    sim.out.released.push((sim.t, sim.f[8].id));
    let t0 = sim.t;
    for wait in [0.25, 0.5, 1.0] {
        sim.t = t0 + wait;
        let (truth, v) = sim.ball_at(sim.t);
        let miss: Vec<f64> = (0..400)
            .map(|n| (sim.runner_throw_observation(0, 2 * n + 1).0 - truth).norm())
            .collect();
        let rms = m::sqrt(miss.iter().map(|x| x * x).sum::<f64>() / miss.len() as f64);
        // Timed out of the hand he was watching, the ball cannot be farther off than his
        // misread of its speed makes in that time, with what its unseen spin does.
        let sv = READ_VEL_FRAC * v.norm() / m::sqrt(1.0 + wait / RUNNER_READ_TAU_S);
        let depth = 0.5 * DEPTH_STRETCH * sv * wait;
        let most = 1.1
            * m::hypot(
                m::hypot(depth, 1.2 * sv * wait),
                PLATE_SPIN_M * wait * m::sqrt(wait),
            );
        assert!(rms > 0.05, "{wait} s: a noisy look, not the truth");
        assert!(rms <= most, "{wait} s: {rms:.2} m off, at most {most:.2} m");
    }
}

/// When the batter on first has a throw home at second, read without error, the cutoff man in
/// it: the throw passes him `at_man` m up. With the time the ball passes the man.
fn ball_at_second(at_man: f64) -> (f64, f64, Vec3) {
    let fx = fixture(&[(RUNNER, 2)]);
    let inp = on_first(&fx);
    let mut st = fx.st.clone();
    let mut sim = new_sim(&inp, &mut st);
    set_runners(&mut sim);
    sim.t = 5.0;
    let (far, short, v) = (75.0, CUTOFF_M, 37.0);
    let man = Vec3::new(0.0, short, 0.0);
    sim.f[B1].role = Role::Relay(4);
    sim.f[B1].pos = man;
    sim.f[B1].target = man;
    jobs_become_known(&mut sim);
    let el = solve_throw(&fx.env, THROW_RELEASE_Z, at_man, far - short, v)
        .unwrap()
        .elev;
    let from = Vec3::new(0.0, far, THROW_RELEASE_Z);
    let s0 = throw_state(from, Vec3::new(0.0, -1.0, 0.0), v, el);
    let read = sim.project_runner_throw(s0.r, s0.v, Some(0));
    assert_eq!(read.dest, 4, "a throw home");
    let flight = fly_throw(&fx.env, s0, sim.t, 6.0);
    let passes = flight
        .knots
        .iter()
        .find(|k| k.s.r.y <= short)
        .expect("the throw passes the man")
        .t;
    (read.time_to(2), passes, man)
}

#[test]
fn the_cutoff_man_can_take_a_low_throw_and_turn_on_him() {
    let (at_second, passes, man) = ball_at_second(CUT_HEIGHT_M);
    // The man's exchange and a throw from him to second, by the league's own figures.
    let on = throwing::RELAY_S_50 + typical_throw_time((base_pos(2) - man).norm(), Cut::No);
    assert!(
        (at_second - passes - on).abs() < 0.1,
        "second {:.2} s after the ball passes the man, his throw there {on:.2} s",
        at_second - passes
    );
}

#[test]
fn a_throw_over_the_cutoff_man_cannot_be_cut() {
    let (low, passes_low, _) = ball_at_second(CUT_HEIGHT_M);
    let (high, passes_high, _) = ball_at_second(PASS_MAX_Z + 1.0);
    assert!(
        high - passes_high > low - passes_low + 0.4,
        "over him the ball gets to second only by way of the plate"
    );
}

#[test]
fn a_throw_already_past_the_cutoff_man_cannot_be_cut() {
    let fx = fixture(&[(RUNNER, 2)]);
    let inp = on_first(&fx);
    let mut st = fx.st.clone();
    let mut sim = new_sim(&inp, &mut st);
    let man = Vec3::new(0.0, CUTOFF_M, 0.0);
    sim.f[B1].role = Role::Relay(4);
    sim.f[B1].pos = man;
    jobs_become_known(&mut sim);
    let from = Vec3::new(0.0, 75.0, THROW_RELEASE_Z);
    // A flat throw home, never higher than he can reach, on the runner's track of it.
    let track: Vec<(f64, Vec3)> = (0..=75)
        .map(|n| {
            (
                sim.t + f64::from(n) / 37.0,
                from - Vec3::new(0.0, f64::from(n), 0.0),
            )
        })
        .collect();
    let looks = |gone: usize| sim.cut_in_read(from, &track[gone..], 4);
    let passes = 75 - CUTOFF_M as usize;
    assert_eq!(looks(0), Some((track[passes].0, man)), "on its way to him");
    assert_eq!(looks(passes - 3), looks(0), "nearly at him");
    assert_eq!(looks(passes + 3), None, "3 m past him");
}
