//! A runner behind a man who comes back to tag up on a fly (agent-models §6.4, "The runner
//! ahead"): he does not go past him.
use super::*;

const BEHIND: AgentId = 6;
const LEAD: AgentId = 7;

/// A fly high over the outfield. The man from `first` base is `to_go` metres short of the next
/// one at a run and means to take it. The lead runner is `off` metres past that base, on his
/// way back to tag up.
fn on_a_fly<T>(first: u8, to_go: f64, off: f64, f: impl Fn(&mut Sim) -> T) -> T {
    let fx = fixture(&[(BEHIND, first), (LEAD, first + 1)]);
    let one = |id, base| RunnerIn {
        id,
        base,
        speed: 8.2,
        tau_s: RUNNER_TAU,
    };
    let inp = input(
        &fx,
        vec![
            one(fx.st.batter, 0),
            one(BEHIND, first),
            one(LEAD, first + 1),
        ],
    );
    let mut st = fx.st.clone();
    let mut sim = new_sim(&inp, &mut st);
    sim.t = inp.t_contact + 3.0;
    let ball = BallState {
        r: Vec3::new(20.0, 70.0, 30.0),
        v: Vec3::new(2.0, 8.0, 12.0),
        w: Vec3::ZERO,
    };
    let path = batted_path_dt(&fx.env, &fx.field, ball, sim.t, AGENT_DT, |_, _| (0.0, 0.0));
    sim.ball = Ball::Free {
        path,
        next_touch: 0,
        next_wall: 0,
        settled_sent: false,
    };
    let bag = (first + 1) as f64 * BASE_L;
    let r = &mut sim.r[1];
    (r.s, r.v, r.direction, r.goal) = (bag - to_go, 7.0, 1.0, first + 1);
    (r.hold_s, r.reading_contact) = (None, false);
    let l = &mut sim.r[2];
    (l.s, l.v, l.direction, l.goal) = (bag + off, 5.0, -1.0, first + 1);
    (l.tag_up, l.hold_s, l.reading_contact, l.last_base) = (true, None, false, first + 1);
    f(&mut sim)
}

/// The nearest the man behind comes to the lead runner, m along the base path.
fn run(sim: &mut Sim, seconds: f64) -> f64 {
    let mut gap = f64::INFINITY;
    for _ in 0..(seconds / DT) as usize {
        sim.move_runners();
        gap = gap.min(sim.r[2].s - sim.r[1].s);
        sim.t += DT;
    }
    gap
}

// Both to second and to third, from far and from near.
#[test]
fn he_waits_partway_for_a_lead_runner_who_tags_up() {
    for first in [1, 2] {
        for (to_go, off) in [(18.0, 10.0), (12.0, 10.0), (8.0, 4.0)] {
            on_a_fly(first, to_go, off, |sim| {
                let gap = run(sim, 3.5);
                let bag = (first + 1) as f64 * BASE_L;
                assert!(gap > TURN_CLEAR_M, "he comes within {gap:.2} m");
                assert!(
                    (sim.r[2].s - bag).abs() < 1e-6,
                    "the lead runner has the bag"
                );
                assert!(
                    sim.r[1].v < 1e-6 && (bag - HOLD_SHORT_M - sim.r[1].s).abs() < 0.1,
                    "he waits {:.2} m short at {:.2} m/s",
                    bag - sim.r[1].s,
                    sim.r[1].v
                );
            });
        }
    }
}

// The ball falls in and both see it: now they are forced, and both go on.
#[test]
fn he_goes_on_when_the_ball_falls_in() {
    on_a_fly(1, 12.0, 10.0, |sim| {
        run(sim, 2.5);
        sim.no_catch_at = Some(sim.t);
        let gap = run(sim, 3.0);
        assert!(gap > 0.0, "he comes within {gap:.2} m");
        assert!(
            sim.r[2].s > 2.0 * BASE_L + 10.0,
            "the lead runner is off second: {:.2} m",
            sim.r[2].s
        );
        assert!(
            sim.r[1].s >= 2.0 * BASE_L - 1e-6,
            "he has second: {:.2} m",
            sim.r[1].s
        );
    });
}

// The lead runner sees that nobody catches it and leaves the base again: he goes on behind him.
#[test]
fn he_goes_on_when_the_lead_runner_leaves_the_base() {
    on_a_fly(1, 12.0, 10.0, |sim| {
        run(sim, 3.0);
        assert!(sim.r[1].hold_s.is_some(), "he waits");
        (sim.r[2].tag_up, sim.r[2].goal) = (false, 3);
        let gap = run(sim, 2.0);
        assert!(gap > 0.0, "he comes within {gap:.2} m");
        assert!(
            sim.r[1].s >= 2.0 * BASE_L - 1e-6,
            "he has second: {:.2} m",
            sim.r[1].s
        );
    });
}

// He already stands on second when the lead runner turns back: he gives it up to him.
#[test]
fn he_steps_back_off_the_base_for_a_lead_runner_who_tags_up() {
    on_a_fly(1, 0.0, 14.0, |sim| {
        (sim.r[1].v, sim.r[1].last_base) = (0.0, 2);
        let gap = run(sim, 3.0);
        assert!(gap > 0.0, "the lead runner comes within {gap:.2} m");
        assert!(
            sim.r[1].s < 2.0 * BASE_L - 1.0,
            "he is {:.2} m from second",
            sim.r[1].s - 2.0 * BASE_L
        );
    });
}
