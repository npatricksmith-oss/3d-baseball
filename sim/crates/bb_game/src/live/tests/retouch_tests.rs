//! A runner caught off his base by a catch goes back to touch it: he watches the ball, and dives
//! only when it could beat him standing up (agent-models §6.4, "Diving back", "When"; #131).
use super::*;

const RUNNER: AgentId = 0x0007;
const CATCHER: usize = 1;
const SHORTSTOP: usize = 5;
const CENTER: usize = 7;

fn runners(batter: AgentId, base: u8) -> Vec<RunnerIn> {
    [(batter, 0), (RUNNER, base)]
        .map(|(id, base)| RunnerIn {
            id,
            base,
            speed: TYPICAL_RUNNER_SPEED,
            tau_s: RUNNER_TAU,
        })
        .to_vec()
}

/// Runner 1 has just seen the catch, `off` m past `base` and standing: `by` made it at `at`,
/// `RUNNER_CATCH_CALL_REACT_S` ago, and has the ball.
fn sent_back<'a>(
    inp: &'a LiveInput<'a>,
    st: &'a mut RulesState,
    base: u8,
    off: f64,
    by: usize,
    at: Vec3,
) -> Sim<'a> {
    let mut sim = new_sim(inp, st);
    sim.t = 5.0;
    held_at(&mut sim, by, at);
    let caught = sim.t - RUNNER_CATCH_CALL_REACT_S;
    sim.out.secured.push((caught, sim.f[by].id));
    sim.secured_at = caught;
    sim.r[0].out = true;
    let r = &mut sim.r[1];
    (r.s, r.v, r.goal, r.hold_s) = (f64::from(base) * BASE_L + off, 0.0, base, None);
    r.retouch = true;
    sim.retouch_start(1);
    sim
}

/// Lets him run until he has touched `base` or left his feet: whether he dived.
fn goes_back(sim: &mut Sim, base: u8) -> bool {
    for _ in 0..600 {
        sim.move_runners();
        sim.t += DT;
        if sim.r[1].dive.is_some() {
            return true;
        }
        if (sim.r[1].s - f64::from(base) * BASE_L).abs() < 1e-6 {
            assert_eq!(
                sim.r[1].v, 0.0,
                "he comes in standing, and stops on the bag"
            );
            return false;
        }
    }
    panic!("he never got back to base {base}");
}

#[test]
fn he_comes_in_standing_when_no_throw_could_beat_him() {
    // Partway on a fly to center, and a step off his base on a pop-up at the plate.
    let deep = Vec3::new(5.0, 95.0, 0.0);
    let plate = Vec3::new(2.0, -3.0, 0.0);
    for (base, off, by, at) in [
        (1, 12.0, CENTER, deep),
        (2, 8.0, CENTER, deep),
        (1, 1.0, CATCHER, plate),
        (2, 4.0, CATCHER, plate),
    ] {
        let fx = fixture(&[(RUNNER, base)]);
        let inp = input(&fx, runners(fx.st.batter, base));
        let mut st = fx.st.clone();
        let mut sim = sent_back(&inp, &mut st, base, off, by, at);
        assert!(
            !goes_back(&mut sim, base),
            "base {base}, {off} m off it: he dived with the ball still in the fielder's hand"
        );
    }
}

#[test]
fn he_dives_when_the_man_who_caught_it_can_throw_him_out() {
    for (base, off) in [(1, 6.0), (2, 6.0), (2, 3.0)] {
        let fx = fixture(&[(RUNNER, base)]);
        let inp = input(&fx, runners(fx.st.batter, base));
        let mut st = fx.st.clone();
        let near = base_pos(base) + Vec3::new(-9.0, 4.0, 0.0);
        let mut sim = sent_back(&inp, &mut st, base, off, SHORTSTOP, near);
        assert!(
            goes_back(&mut sim, base),
            "base {base}, {off} m off it: he braked onto the bag in a race he could lose"
        );
    }
}

#[test]
fn he_dives_at_once_when_a_step_off_the_bag_is_too_far() {
    // The first baseman takes a liner beside the bag, the runner a short step off it: he has
    // no time to look twice.
    let fx = fixture(&[(RUNNER, 1)]);
    let inp = input(&fx, runners(fx.st.batter, 1));
    let mut st = fx.st.clone();
    let beside = base_pos(1) + Vec3::new(-1.0, 0.5, 0.0);
    let mut sim = sent_back(&inp, &mut st, 1, 0.9, 2, beside);
    assert!(goes_back(&mut sim, 1));
    assert!(sim.t - 5.0 < 0.1, "he waited {:.2} s", sim.t - 5.0);
}

#[test]
fn he_watches_the_throw_before_he_chooses() {
    // The same start twice: the fielder holds the ball, or throws it to his base so that it
    // gets there about when he does.
    let fx = fixture(&[(RUNNER, 1)]);
    let inp = input(&fx, runners(fx.st.batter, 1));
    let from = Vec3::new(35.0, 70.0, 0.0);
    for thrown in [false, true] {
        let mut st = fx.st.clone();
        let mut sim = sent_back(&inp, &mut st, 1, 12.0, CENTER, from);
        if thrown {
            throw_to_base(&mut sim, from, 1, 37.0);
            sim.out.released.push((sim.t, sim.f[CENTER].id));
        }
        assert_eq!(goes_back(&mut sim, 1), thrown);
    }
}
