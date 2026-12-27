//! The cutoff man steps to a throw that comes past him (agent-models §5.5,
//! `cutoff_men_step_to_the_throw`; #155).
use super::*;

/// A throw home from center, 70 m out, with a runner on third and the cutoff man standing `side`
/// metres off its line. It passes over his spot `high` metres up. The runner is on his way home
/// (`live`) or stands on third. Who takes the ball, and the cutoff man.
fn throw_home(side: f64, high: f64, live: bool) -> (Option<usize>, usize) {
    let fx = fixture(&[(7, 3)]);
    let runner = RunnerIn {
        id: 7,
        base: 3,
        speed: TYPICAL_RUNNER_SPEED,
        tau_s: RUNNER_TAU,
    };
    let inp = input(&fx, vec![d24_batter(&fx), runner]);
    let mut st = fx.st.clone();
    let mut sim = new_sim(&inp, &mut st);
    sim.t = 5.0;
    sim.emit(Input::BallTouched {
        t: 2.0,
        what: Touch::Ground { x: 0.0, y: 55.0 },
    });
    let from = Vec3::new(0.0, 70.0, 0.0);
    held_at(&mut sim, CF, from);
    let man = (2..6)
        .find(|&i| sim.f[i].role == Role::Relay(4))
        .expect("a cutoff man for the throw home");
    let spot = sim.f[man].target;
    for fd in &mut sim.f {
        if let Role::Cover(b) = fd.role {
            fd.pos = base_pos(b);
        }
    }
    sim.f[man].target = spot + Vec3::X * side;
    sim.f[man].pos = sim.f[man].target;
    sim.f[1].pos = base_pos(4);
    jobs_become_known(&mut sim);
    for r in &mut sim.r {
        let (b, going) = if r.start == 0 { (1, false) } else { (3, live) };
        r.s = b as f64 * BASE_L + if going { 2.0 } else { 0.0 };
        r.goal = b + u8::from(going);
        r.v = if going { 7.0 } else { 0.0 };
    }
    let (d, out) = (from.y, from.y - spot.y);
    let el = cut_elev(&fx.env, THROW_RELEASE_Z, THROW_CATCH_Z, high, d, out, 37.0).unwrap();
    let hand = from + Vec3::Z * THROW_RELEASE_Z;
    let s0 = throw_state(hand, Vec3::Y * -1.0, 37.0, el);
    sim.launch_throw(s0, base_pos(4), 4, 1, false);
    sim.out.released.push((sim.t, sim.f[CF].id));
    assert!(sim.in_cut_lane(man), "the premise: he is in the throw");
    while sim.out.secured.is_empty() && sim.t < 9.0 {
        sim.update_thrown();
        sim.try_captures();
        sim.update_relay();
        sim.move_fielders();
        sim.publish();
        sim.t += DT;
    }
    let by = sim.out.secured.first().map(|s| s.1);
    (by.and_then(|id| (0..9).find(|&i| sim.f[i].id == id)), man)
}

// With nobody to put out at home, he takes the throw that comes down to 2.5 m to either side of
// him, or as high as an arm's length over his glove. Standing still he had it only within 1.5 m,
// and no higher than his reach.
#[test]
fn he_steps_to_a_throw_with_no_play_and_takes_it() {
    for (side, high) in [
        (0.0, 2.0),
        (2.0, 2.0),
        (-2.0, 2.0),
        (2.5, 1.6),
        (-2.5, 1.6),
        (0.0, 2.9),
        (1.8, 2.7),
    ] {
        let (by, man) = throw_home(side, high, false);
        assert_eq!(by, Some(man), "{side} m to his side, {high} m up");
    }
}

// With the runner on his way home, he goes to the same throws and lets them by for the catcher.
#[test]
fn he_steps_to_a_throw_with_a_play_and_lets_it_by() {
    for (side, high) in [(0.0, 2.0), (2.0, 2.0), (-2.0, 2.0)] {
        let (by, _) = throw_home(side, high, true);
        assert_eq!(by, Some(1), "{side} m to his side, {high} m up");
    }
}

// A throw far over his head is not his: he does not run after it.
#[test]
fn he_leaves_a_throw_far_over_his_head() {
    let (by, man) = throw_home(0.0, 6.0, false);
    assert!(by.is_some() && by != Some(man), "taken by {by:?}");
}
