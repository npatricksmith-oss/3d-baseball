//! What staying is worth to a runner on an infield ground ball: the batter is out at first
//! (agent-models §6.3, "What staying is worth"; #132).
use super::*;
use bb_agents::running::{AdvanceValues, run_expectancy};

const R: AgentId = 8;
const SECOND: u8 = 0b010;
const THIRD: u8 = 0b100;
const FIRST: u8 = 0b001;

/// A ground ball at `speed` m/s toward `to`, at the runner's first look, with the batter just
/// out of his box and a runner in his lead off second.
fn at_first_look<T>(outs: u8, to: Vec3, speed: f64, f: impl Fn(&mut Sim, &BallPath) -> T) -> T {
    let fx = fixture(&[(R, 2)]);
    let one = |id, base| RunnerIn {
        id,
        base,
        speed: 8.2,
        tau_s: RUNNER_TAU,
    };
    let inp = input(&fx, vec![one(fx.st.batter, 0), one(R, 2)]);
    let mut st = fx.st.clone();
    st.outs = outs;
    let mut sim = new_sim(&inp, &mut st);
    sim.t = inp.t_contact + RUNNER_CONTACT_REACT_S;
    (sim.r[1].s, sim.r[1].v, sim.r[1].direction) = (2.0 * BASE_L + 5.7, 3.0, 1.0);
    let ball = BallState {
        r: Vec3::new(0.0, 0.6, fx.env.ball.radius),
        v: to * (speed / to.norm()),
        w: Vec3::ZERO,
    };
    let path = batted_path_dt(&fx.env, &fx.field, ball, sim.t, AGENT_DT, |_, _| (0.0, 0.0));
    sim.ball = Ball::Free {
        path: path.clone(),
        next_touch: 0,
        next_wall: 0,
        settled_sent: false,
    };
    f(&mut sim, &path)
}

fn to_short() -> Vec3 {
    Vec3::new(-10.0, 36.0, 0.0)
}

/// The values the runner weighs for third when he would get there at `my_at` after now.
fn weighed(sim: &Sim, path: &BallPath, my_at: f64) -> (Option<OutAtFirst>, AdvanceValues) {
    let at = sim.t + my_at;
    let first = sim.expected_out_at_first(1, 3, 1, at, Some(path));
    (first, sim.advance_values_with(1, 2, at, first))
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.01
}

// A routine grounder to the shortstop: if the runner stays, the batter is out at first and he
// stands on second with one more out. If he goes, the ball in front of him comes to third, so
// the batter has first base.
#[test]
fn staying_on_a_routine_grounder_costs_the_out_at_first() {
    for outs in [0, 1] {
        let (first, v) = at_first_look(outs, to_short(), 28.0, |sim, path| weighed(sim, path, 2.8));
        let first = first.expect("the out at first is on");
        assert!(first.p > 0.99 && !first.if_he_goes, "{first:?}");
        let weight = (v.safe - v.out)
            / (run_expectancy(FIRST | THIRD, outs) - run_expectancy(FIRST, outs + 1));
        assert!(
            close(
                v.hold - v.out,
                weight * (run_expectancy(SECOND, outs + 1) - run_expectancy(FIRST, outs + 1))
            ),
            "outs {outs}: {v:?}"
        );
    }
}

// On a ball behind him the throw goes to first whether he goes or not: the batter is out in
// all three.
#[test]
fn on_a_ball_behind_him_the_batter_is_out_either_way() {
    let (first, v) = at_first_look(0, Vec3::new(12.0, 36.0, 0.0), 28.0, |sim, path| {
        weighed(sim, path, 2.0)
    });
    let first = first.expect("the out at first is on");
    assert!(first.p > 0.99 && first.if_he_goes, "{first:?}");
    let weight = (v.safe - v.out) / (run_expectancy(THIRD, 1) - run_expectancy(0, 2));
    assert!(
        close(
            v.hold - v.out,
            weight * (run_expectancy(SECOND, 1) - run_expectancy(0, 2))
        ),
        "{v:?}"
    );
}

// No out at first to count on: two out (either out ends the inning), the batter already out or
// on first, or a ball through to the outfield. The values are the plain ones.
#[test]
fn without_an_out_at_first_the_values_are_the_plain_ones() {
    let plain = |outs: u8, to: Vec3, speed: f64, set: &dyn Fn(&mut Sim)| {
        at_first_look(outs, to, speed, |sim, path| {
            set(sim);
            let (first, v) = weighed(sim, path, 2.8);
            assert!(first.is_none(), "{first:?}");
            assert_eq!(v, sim.advance_values(1, 2, sim.t + 2.8));
        })
    };
    plain(2, to_short(), 28.0, &|_| {});
    plain(0, to_short(), 28.0, &|sim| sim.r[0].out = true);
    plain(0, to_short(), 28.0, &|sim| {
        (sim.r[0].s, sim.r[0].v) = (BASE_L, 0.0)
    });
    // The infielders are out of its way: it goes through.
    plain(0, to_short(), 40.0, &|sim| {
        sim.f[..6]
            .iter_mut()
            .for_each(|fd| fd.pos = Vec3::new(60.0, -10.0, 0.0))
    });
}

// He takes a close race for third that he would have turned down with the batter counted safe
// at first, and still stays when he is clearly beaten.
#[test]
fn he_takes_a_close_race_and_leaves_a_lost_one() {
    at_first_look(1, to_short(), 28.0, |sim, path| {
        let (_, v) = weighed(sim, path, 2.8);
        let plain = sim.advance_values(1, 2, sim.t + 2.8);
        let adv = sim.inp.advance;
        assert!(adv.goes(0.1, &v) && !adv.goes(0.1, &plain));
        assert!(!adv.goes(-0.3, &v));
    });
}
