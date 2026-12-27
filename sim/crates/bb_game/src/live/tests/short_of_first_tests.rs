//! The batter on a fly ball with a runner still on first (agent-models §6.2, "The turn at
//! first").
use super::*;
use crate::live::short_of_first::LEAST_SHORT_M;

const R: AgentId = 7;

/// A fly ball high over the outfield, the batter `to_go` metres short of first at full speed,
/// and the runner from first `off` metres past the bag, moving at `v` m/s along the path.
fn on_a_fly<T>(to_go: f64, off: f64, v: f64, f: impl Fn(&mut Sim) -> T) -> T {
    let fx = fixture(&[(R, 1)]);
    let one = |id, base| RunnerIn {
        id,
        base,
        speed: 8.2,
        tau_s: RUNNER_TAU,
    };
    let inp = input(&fx, vec![one(fx.st.batter, 0), one(R, 1)]);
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
    let r = &mut sim.r[1];
    (r.s, r.v, r.direction) = (BASE_L + off, v.abs(), if v < 0.0 { -1.0 } else { 1.0 });
    (r.tag_up, r.goal, r.last_base, r.hold_s, r.reading_contact) = (true, 1, 1, None, false);
    let b = &mut sim.r[0];
    (b.s, b.v, b.direction, b.goal, b.hold_s, b.reading_contact) =
        (BASE_L - to_go, 7.8, 1.0, 1, None, false);
    f(&mut sim)
}

fn run(sim: &mut Sim, seconds: f64) -> f64 {
    let mut far = sim.r[0].s;
    for _ in 0..(seconds / DT) as usize {
        sim.move_runners();
        far = far.max(sim.r[0].s);
        sim.t += DT;
    }
    far
}

// The runner has gone back and stands on first: the batter pulls up just short of him.
#[test]
fn he_pulls_up_short_of_a_runner_on_first() {
    on_a_fly(14.0, 0.0, 0.0, |sim| {
        let far = run(sim, 3.0);
        assert!(
            far < BASE_L - LEAST_SHORT_M + 1e-6 && far > BASE_L - 3.0,
            "farthest {far:.2} m"
        );
        assert!(
            sim.r[0].v < 1e-6 && sim.r[0].goal == 1,
            "he waits there: v {:.2}",
            sim.r[0].v
        );
    });
}

// The ball falls in and he sees it: he goes on to the bag.
#[test]
fn he_goes_on_when_the_ball_comes_down() {
    on_a_fly(14.0, 0.0, 0.0, |sim| {
        run(sim, 3.0);
        sim.no_catch_at = Some(sim.t - 1.0);
        assert_eq!(sim.short_of_first(0), None);
        let far = run(sim, 2.0);
        assert!(far >= BASE_L - 1e-6, "farthest {far:.2} m");
    });
}

// A runner who is well off the bag, or on his way to second, leaves it to him.
#[test]
fn a_runner_who_has_left_the_bag_does_not_stop_him() {
    for (off, v) in [(9.0, 0.0), (1.0, 4.0)] {
        assert_eq!(
            on_a_fly(14.0, off, v, |sim| sim.short_of_first(0)),
            None,
            "{off} m off at {v} m/s"
        );
    }
    assert!(
        on_a_fly(14.0, 1.0, -4.0, |sim| sim.short_of_first(0)).is_some(),
        "one who comes back to it does"
    );
}

// Too near to stop, he runs through as he does with nobody there.
#[test]
fn too_near_the_bag_he_runs_through() {
    assert_eq!(on_a_fly(3.0, 0.0, 0.0, |sim| sim.short_of_first(0)), None);
}

// At a run over the bag, on a turn that the runner ahead takes from him by coming back, he
// needs a few steps to stop. He used to stand still on the bag from one moment to the next.
#[test]
fn he_does_not_stop_dead_on_the_bag() {
    on_a_fly(0.0, 14.0, -5.0, |sim| {
        let b = &mut sim.r[0];
        (b.goal, b.turn_s) = (2, Some(BASE_L + 4.0));
        let mut last = sim.r[0].v;
        let far = {
            let mut far = BASE_L;
            for _ in 0..200 {
                sim.move_runners();
                sim.t += DT;
                let r = &sim.r[0];
                if r.direction > 0.0 {
                    assert!(
                        last - r.v < 2.0 * BRAKE * DT,
                        "from {last:.2} to {:.2} m/s in one step",
                        r.v
                    );
                    last = r.v;
                }
                far = far.max(r.s);
            }
            far
        };
        assert!(far > BASE_L + 2.0, "farthest {far:.2} m");
    });
}
