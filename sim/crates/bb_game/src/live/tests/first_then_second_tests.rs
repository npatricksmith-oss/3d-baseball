//! First base, then second: the first baseman steps on his bag with the ball and throws to second
//! for the tag on the runner from first (agent-models §5.6;
//! docs/calibration/2026-12-26-first-then-second.md).
use super::*;

const FIRST: usize = 2;
const SHORTSTOP: usize = 5;

/// One out and a runner on first, who still has `runner_m` m to second, running if `goes`. The
/// first baseman, his feet under him, has the ball `gap` m from first on the way to second. The
/// shortstop is at second.
fn with_the_ball(gap: f64, runner_m: f64, goes: bool) -> Sim<'static> {
    and_a_runner_home(gap, runner_m, goes, None)
}

/// The same, with a runner from third too, who has `home_m` m left to the plate.
fn and_a_runner_home(gap: f64, runner_m: f64, goes: bool, home_m: Option<f64>) -> Sim<'static> {
    let on = [(6, 1), (7, 3)];
    let on = &on[..1 + usize::from(home_m.is_some())];
    let fx: &'static Fixture = Box::leak(Box::new(fixture(on)));
    let runner = |id, base| RunnerIn {
        id,
        base,
        speed: TYPICAL_RUNNER_SPEED,
        tau_s: RUNNER_TAU,
    };
    let mut runners = vec![runner(fx.st.batter, 0)];
    runners.extend(on.iter().map(|&(id, base)| runner(id, base)));
    let inp = Box::leak(Box::new(input(fx, runners)));
    let st: &'static mut RulesState = Box::leak(Box::new(fx.st.clone()));
    st.outs = 1;
    let mut sim = new_sim(inp, st);
    sim.t = 1.6;
    let to_second = (base_pos(2) - base_pos(1)).normalized();
    held_at(&mut sim, FIRST, base_pos(1) + to_second * gap);
    sim.secured_at = sim.t;
    let (id, at) = (sim.f[FIRST].id, sim.f[FIRST].pos);
    let what = Touch::Ground { x: 12.0, y: 12.0 };
    let t = sim.t - 0.4;
    sim.emit(Input::BallTouched { t, what });
    let t = sim.t;
    let (fielder, x, y) = (id, at.x, at.y);
    sim.emit(Input::GloveSecured { t, fielder, x, y });
    (sim.f[FIRST].up_at, sim.f[FIRST].vel) = (sim.t, Vec3::ZERO);
    known_doing(&mut sim, SHORTSTOP, Role::Cover(2));
    (sim.f[SHORTSTOP].pos, sim.f[SHORTSTOP].target) = (base_pos(2), base_pos(2));
    (sim.r[0].s, sim.r[0].v, sim.r[0].goal) = (5.0, 6.5, 1);
    sim.r[1].s = 2.0 * BASE_L - runner_m;
    if goes {
        (sim.r[1].v, sim.r[1].goal) = (5.0, 2);
    }
    if let Some(m) = home_m {
        (sim.r[2].s, sim.r[2].v, sim.r[2].goal) = (4.0 * BASE_L - m, 7.0, 4);
    }
    sim
}

fn to_first(sim: &Sim) -> holder::HolderOption {
    let options = sim.holder_options(FIRST);
    *options.iter().find(|o| o.carry && o.base == 1).unwrap()
}

#[test]
fn near_his_bag_he_takes_first_and_then_plays_for_second() {
    let mut sim = with_the_ball(1.2, 21.0, true);
    let carry = to_first(&sim);
    let (p_tag, tagged_at) = carry.continuation.expect("the tag at second");
    assert!(p_tag > RACE_MIN_P, "{p_tag}");
    let flight = throw_time(THROW_EFFORT * sim.f[FIRST].a.arm, BASE_L);
    assert!(
        tagged_at > carry.ball_at + CARRY_THROW_S + flight,
        "the throw goes after the touch, and the tag after the throw"
    );
    // The batter is too near first for the throw back from second.
    (sim.r[0].s, sim.r[0].v) = (11.0, 7.5);
    let back = sim.holder_options(FIRST);
    let back = back.iter().find(|o| !o.carry && o.base == 2).unwrap();
    assert!(back.continuation.unwrap().0 < RACE_MIN_P, "the premise");
    sim.holder_act();
    assert_eq!(sim.f[FIRST].carry_to, Some(1), "first base first");
}

#[test]
fn the_two_outs_are_worth_the_same_in_either_order() {
    let sim = with_the_ball(1.2, 24.0, true);
    let carry = to_first(&sim);
    let options = sim.holder_options(FIRST);
    let throw = options.iter().find(|o| !o.carry && o.base == 2).unwrap();
    // What each order is worth once every out in it is sure.
    let sure = |o: &holder::HolderOption| {
        let p2 = o.continuation.unwrap().0;
        o.weight + (o.value / (o.p_out * o.p_out) - o.weight) / (p2 * p2)
    };
    assert!((sure(&carry) - sure(throw)).abs() < 1e-9);
}

#[test]
fn a_runner_too_near_second_or_not_running_adds_nothing() {
    let near = to_first(&with_the_ball(1.2, 8.0, true));
    assert!(near.continuation.is_none_or(|c| c.0 < RACE_MIN_P));
    assert_eq!(near.value, near.p_out * near.p_out * near.weight);
    let stands = to_first(&with_the_ball(1.2, BASE_L, false));
    assert!(stands.continuation.is_none());
}

#[test]
fn far_from_his_bag_he_throws_to_second_first() {
    let mut sim = with_the_ball(7.0, 21.0, true);
    (sim.r[0].s, sim.r[0].v) = (11.0, 7.5);
    sim.holder_act();
    assert_ne!(sim.f[FIRST].carry_to, Some(1));
}

#[test]
fn after_the_touch_he_throws_to_second() {
    let mut sim = with_the_ball(1.2, 21.0, true);
    let touch = to_first(&sim).ball_at;
    // He gets to the bag with the ball, and the force on the runner is off.
    (sim.f[FIRST].pos, sim.f[FIRST].carry_to) = (base_pos(1), Some(1));
    (sim.t, sim.r[1].s, sim.r[1].v) = (touch, 2.0 * BASE_L - 18.5, 6.0);
    let mut released = None;
    while released.is_none() && sim.t < touch + 1.0 {
        sim.holder_act();
        if let Ball::Thrown { to_base, .. } = sim.ball {
            released = Some((sim.t, to_base));
        }
        sim.t += DT;
    }
    let (at, base) = released.expect("he throws");
    assert_eq!(base, 2);
    assert!(sim.r[0].out, "the batter is out at the touch");
    assert!(at >= touch + CARRY_THROW_S - 1e-9);
}

/// The step and throw he owes from the touch are his body's: a moment with no play to see does not
/// pay for them (balls down the line left his hand 0.02 s after his foot was on the bag).
#[test]
fn a_moment_with_no_play_does_not_hurry_the_throw_off_the_bag() {
    let mut sim = with_the_ball(1.2, 21.0, true);
    let touch = to_first(&sim).ball_at;
    (sim.f[FIRST].pos, sim.f[FIRST].carry_to) = (base_pos(1), Some(1));
    let running = (2.0 * BASE_L - 18.5, 6.0, 2);
    (sim.t, sim.r[1].s, sim.r[1].v) = (touch, running.0, running.1);
    sim.holder_act();
    assert!(sim.r[0].out, "the batter is out at the touch");
    // The runner stands on first for a moment: nobody to throw at.
    sim.t += DT;
    (sim.r[1].s, sim.r[1].v, sim.r[1].goal) = (BASE_L, 0.0, 1);
    sim.holder_act();
    assert!(matches!(sim.ball, Ball::Held { by: FIRST }));
    (sim.r[1].s, sim.r[1].v, sim.r[1].goal) = running;
    while matches!(sim.ball, Ball::Held { .. }) && sim.t < touch + 1.0 {
        sim.t += DT;
        sim.holder_act();
    }
    assert!(matches!(sim.ball, Ball::Thrown { to_base: 2, .. }));
    assert!(
        sim.t >= touch + CARRY_THROW_S - 1e-9,
        "{:.3} s",
        sim.t - touch
    );
}

/// Where the first baseman, holding a runner on first, plans to take a ground ball at `pace` m/s
/// hit `deg` degrees to the right of centre field, by a sure read: how far from his bag, m. The
/// batter already has `batter` m behind him and runs.
fn planned_from_bag(pace: f64, deg: f64, outs: u8, batter: f64) -> f64 {
    let fx = fixture(&[(6, 1)]);
    let runner = |id, base| RunnerIn {
        id,
        base,
        speed: TYPICAL_RUNNER_SPEED,
        tau_s: RUNNER_TAU,
    };
    let mut inp = input(&fx, vec![runner(fx.st.batter, 0), runner(6, 1)]);
    let a = deg.to_radians();
    inp.ball = BallState {
        r: Vec3::new(0.0, 0.5, 0.6),
        v: Vec3::new(m::sin(a), m::cos(a), -0.06) * pace,
        w: Vec3::ZERO,
    };
    let mut st = fx.st.clone();
    st.outs = outs;
    let mut sim = new_sim(&inp, &mut st);
    sim.f[FIRST].err = [0.0; 4];
    sim.t = inp.t_contact + 0.3;
    (sim.r[0].s, sim.r[0].v) = (batter, 5.0);
    sim.first_read_alone(FIRST);
    sim.f[FIRST].role = Role::Chase;
    let at = sim
        .plan_approach(FIRST)
        .map_or(sim.f[FIRST].int_pt, |a| a.at);
    m::hypot(at.x - base_pos(1).x, at.y - base_pos(1).y)
}

/// A ball down the line comes to his bag. With the batter too far on his way for a throw back from
/// second, only first base first is a double play: he takes the ball at the bag, nearer it than
/// with two out, when one out is enough (agent-models §5.2).
#[test]
fn a_ball_down_the_line_he_lets_come_to_his_bag() {
    // Slow enough for him to get there with the ball, which since 2026-12-27 comes quicker.
    for pace in [25.0, 26.0, 27.0, 28.0] {
        let line = planned_from_bag(pace, 44.3, 1, 5.0);
        assert!(line < 1.2, "{pace} m/s: {line:.1} m from the bag");
        let two_out = planned_from_bag(pace, 44.3, 2, 5.0);
        // (Since he lets a ball come to him with two out too, by less than before.)
        assert!(two_out > line + 0.2, "{pace} m/s: {two_out:.1} v {line:.1}");
    }
}

/// With a force to make he plants to go back; with none he slows as on any other run.
#[test]
fn he_plants_to_go_back_to_his_bag_for_a_force() {
    let mut sim = with_the_ball(2.5, 21.0, true);
    assert_eq!(sim.turn_back_mps2(FIRST), sim.plant_mps2());
    sim.r[0].out = true;
    assert_eq!(sim.turn_back_mps2(FIRST), BRAKE);
}

/// With one out and a runner on his way home, the tag at second saves the run only when it comes
/// before he is home (OBR 5.08(a)).
#[test]
fn the_tag_at_second_saves_a_run_only_if_it_comes_first() {
    let bonus = |home_m| {
        let carry = to_first(&and_a_runner_home(1.2, 24.0, true, home_m));
        let (p2, _) = carry.continuation.unwrap();
        (carry.value / (carry.p_out * carry.p_out) - carry.weight) / (p2 * p2)
    };
    let nobody = bonus(None);
    assert!((bonus(Some(8.0)) - nobody).abs() < 1e-9, "he is home first");
    assert!(bonus(Some(26.0)) > nobody + 1.0, "he is not");
}
