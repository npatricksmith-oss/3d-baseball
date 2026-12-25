//! A runner's read of a loose ball beside a fielder, and when he acts on a throw between bases
//! (agent-models §6.3 "The ball beside a fielder", §6.4 "Looking again"; #128).
use super::*;

const RUNNER: AgentId = 0x0007;
const CF: usize = 7;

/// A runner from first nearing second, nobody else on.
fn nearing_second(fx: &Fixture) -> LiveInput<'_> {
    let one = |id, base| RunnerIn {
        id,
        base,
        speed: TYPICAL_RUNNER_SPEED,
        tau_s: RUNNER_TAU,
    };
    input(fx, vec![one(fx.st.batter, 0), one(RUNNER, 1)])
}

/// How often the runner, over many looks, thinks a grounder rolling straight at the center
/// fielder, `gap` m in front of him, goes past everybody; and his spread along his line of
/// sight, m.
fn looks_at_a_ball_in_front_of_the_center_fielder(gap: f64) -> (f64, f64) {
    let fx = fixture(&[(RUNNER, 1)]);
    let inp = nearing_second(&fx);
    let mut st = fx.st.clone();
    let mut sim = new_sim(&inp, &mut st);
    sim.t = inp.t_contact + 3.5;
    sim.no_catch_at = Some(inp.t_contact + 0.5);
    (sim.r[1].s, sim.r[1].v, sim.r[1].goal) = (2.0 * BASE_L - 3.0, 7.25, 3);
    let radius = inp.env.ball.radius;
    let ball = Vec3::new(0.0, 85.0, radius);
    for (i, f) in sim.f.iter_mut().enumerate() {
        f.vel = Vec3::ZERO;
        if i >= 6 && i != CF {
            f.pos = Vec3::new(if i < CF { -60.0 } else { 60.0 }, 70.0, 0.0);
        }
    }
    sim.f[CF].pos = Vec3::new(0.0, 85.0 + gap, 0.0);
    sim.f[CF].vel = Vec3::new(0.0, -5.0, 0.0);
    let v = Vec3::new(0.0, 15.0, 0.0);
    let s0 = BallState {
        r: ball,
        v,
        w: Vec3::Z.cross(v) * (1.0 / radius),
    };
    let path = batted_path(&fx.env, &fx.field, s0, sim.t, |_, _| (0.0, 0.0));
    sim.ball = Ball::Free {
        path,
        next_touch: 0,
        next_wall: 0,
        settled_sent: false,
    };
    let n = 2000;
    let (mut by, mut sq) = (0, 0.0);
    let los = (ball - sim.runner_pos(&sim.r[1])).normalized();
    for k in 0..n {
        let pred = sim.runner_predict(1, 2 * k + 1);
        let taken = sim.believed_field_intercept(&pred);
        by += u32::from(taken.is_none_or(|(t, _)| t > sim.t + 2.0));
        sq += (pred.at(sim.t).0 - ball).dot(los).powi(2);
    }
    (f64::from(by) / f64::from(n), m::sqrt(sq / f64::from(n)))
}

#[test]
fn a_ball_at_an_outfielders_feet_is_not_read_as_past_him() {
    for gap in [0.5, 1.0, 2.0, 4.0] {
        let (by, spread) = looks_at_a_ball_in_front_of_the_center_fielder(gap);
        assert!(
            by <= 0.08,
            "{gap} m in front of him: read past him on {by:.3} of looks"
        );
        assert!(
            spread > 0.1,
            "{gap} m: a noisy look, not the truth ({spread:.2} m)"
        );
    }
}

#[test]
fn a_ball_far_from_every_fielder_is_placed_less_well_than_one_beside_him() {
    // Far from everybody he still sees it against the ground (`ground_cue_tests`).
    let near = looks_at_a_ball_in_front_of_the_center_fielder(1.0).1;
    let far = looks_at_a_ball_in_front_of_the_center_fielder(40.0).1;
    assert!(far > 1.5 * near, "near {near:.2} m, far {far:.2} m");
    // The two reads are weighed together, so neither can make the other worse.
    assert_eq!(both_reads(2.0, f64::INFINITY), 2.0);
    assert!(both_reads(2.0, 50.0) < 2.0 && both_reads(2.0, 50.0) > 1.99);
}

/// Between second and third he does not turn on a throw in the tick it leaves the hand: he
/// must see it go first.
#[test]
fn a_runner_between_bases_sees_a_throw_go_before_he_acts_on_it() {
    let fx = fixture(&[(RUNNER, 1)]);
    let inp = nearing_second(&fx);
    let mut st = fx.st.clone();
    let mut sim = new_sim(&inp, &mut st);
    throw_to_base(&mut sim, Vec3::new(-20.0, 75.0, 0.0), 3, 38.0);
    let let_go = sim.t;
    sim.out.released.push((let_go, sim.f[CF].id));
    (sim.r[1].s, sim.r[1].v, sim.r[1].direction, sim.r[1].goal) =
        (2.0 * BASE_L + 5.0, 7.25, 1.0, 3);
    (sim.r[1].hold_s, sim.r[1].reading_contact) = (None, false);
    let looks = sim.r[1].decisions;
    while sim.t + 1e-9 < let_go + RUNNER_CONTACT_REACT_S {
        assert!(!sim.runner_relook(1), "{:.3} s after it", sim.t - let_go);
        assert_eq!((sim.r[1].goal, sim.r[1].decisions), (3, looks));
        sim.t += DT;
    }
    assert!(sim.runner_relook(1), "then he looks");
    assert_eq!(sim.r[1].decisions, looks + 1);
}

/// Runners from first and second on a hit, a throw in the air to the plate: the lead runner,
/// `lead_past` m past second, runs to `lead_goal`; the runner from first, 2 m past second, is
/// on his way to third. Returns when the runner behind gave up third (s after the start), and the lead
/// runner's signed speed then, m/s.
fn runner_behind_gives_up_third(lead_past: f64, lead_goal: u8) -> Option<(f64, f64)> {
    const LEAD: AgentId = 0x0008;
    let fx = fixture(&[(RUNNER, 1), (LEAD, 2)]);
    let mut inp = nearing_second(&fx);
    inp.runners.push(RunnerIn {
        id: LEAD,
        base: 2,
        speed: TYPICAL_RUNNER_SPEED,
        tau_s: RUNNER_TAU,
    });
    let mut st = fx.st.clone();
    let mut sim = new_sim(&inp, &mut st);
    throw_to_base(&mut sim, Vec3::new(0.0, 60.0, 0.0), 4, 38.0);
    sim.no_catch_at = Some(inp.t_contact + 0.5);
    for (id, s, goal) in [(RUNNER, 2.0, 3), (LEAD, lead_past, lead_goal)] {
        let r = sim.r.iter_mut().find(|r| r.id == id).unwrap();
        (r.s, r.v, r.direction, r.goal) = (2.0 * BASE_L + s, 8.1, 1.0, goal);
        (r.last_fwd, r.hold_s, r.reading_contact) = (r.v, None, false);
        r.last_base = (r.s / BASE_L).floor() as u8;
    }
    let find = |sim: &Sim, id| sim.r.iter().position(|r| r.id == id).unwrap();
    let (behind, lead) = (find(&sim, RUNNER), find(&sim, LEAD));
    let t0 = sim.t;
    while sim.t < t0 + 3.0 {
        sim.runner_yields(behind);
        if sim.r[behind].goal == 2 {
            let o = &sim.r[lead];
            return Some((sim.t - t0, o.direction * o.v));
        }
        sim.move_runners();
        sim.t += DT;
    }
    None
}

/// The runner behind sees the lead runner pull up past third, and does not wait until he
/// comes back.
#[test]
fn a_runner_behind_sees_the_runner_ahead_pull_up_past_the_base() {
    let (after, lead_v) =
        runner_behind_gives_up_third(BASE_L + 4.0, 3).expect("third is the lead runner's");
    assert!(
        (HOLD_READ_S - 1e-9..HOLD_READ_S + 0.1).contains(&after),
        "gave it up after {after:.2} s"
    );
    assert!(
        lead_v > 3.0,
        "the lead runner still ran forward, {lead_v:.1} m/s"
    );
    assert!(
        runner_behind_gives_up_third(BASE_L + 4.0, 4).is_none(),
        "a lead runner on his way home leaves him third"
    );
    // Rounding third for home he slows before the bag and holds that speed through the turn.
    assert!(
        runner_behind_gives_up_third(BASE_L - 18.0, 4).is_none(),
        "a lead runner slowing for the turn at third leaves him third"
    );
}
