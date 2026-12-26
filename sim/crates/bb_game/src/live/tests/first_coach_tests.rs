//! The first-base coach's sign to the batter-runner (agent-models §6.3; #262).
use super::*;

const SS: usize = 5;
const LF: usize = 6;

/// A ball held by the left fielder `depth` m from home, at `turn` rad to the third-base side of
/// the shortstop's place, with the batter 45 ft up the line.
fn held(sim: &mut Sim, depth: f64, turn: f64) {
    let ss = sim.home[SS];
    let at = m::atan2(ss.x, ss.y) - turn;
    sim.t = 3.0;
    sim.ball = Ball::Held { by: LF };
    sim.secured_at = sim.t;
    sim.f[LF].pos = Vec3::new(depth * m::sin(at), depth * m::cos(at), 0.0);
    (sim.r[0].s, sim.r[0].v, sim.r[0].direction) = (13.8, 8.0, 1.0);
}

/// A slow loose ball `depth` m from home on his side, the left fielder `gap` m beyond it.
fn loose(sim: &mut Sim, depth: f64, gap: f64) {
    held(sim, depth, 0.1);
    let at = sim.f[LF].pos;
    let out = at.normalized();
    let ball = BallState {
        r: at + Vec3::new(0.0, 0.0, 0.05),
        v: out * 2.0,
        w: Vec3::ZERO,
    };
    sim.ball = Ball::Free {
        path: batted_path(sim.inp.env, sim.inp.field, ball, sim.t, |_, _| (0.0, 0.0)),
        next_touch: 0,
        next_wall: 0,
        settled_sent: false,
    };
    sim.no_catch_at = Some(sim.t - 1.0);
    sim.ball_gen += 1;
    // Everyone else is out of it.
    for fielder in &mut sim.f {
        fielder.pos = Vec3::new(30.0, 10.0, 0.0);
    }
    sim.f[LF].pos = at + out * gap;
}

#[test]
fn first_coach_signs_only_for_a_ball_through_on_the_third_base_side_of_short() {
    let fx = fixture(&[]);
    let batter = RunnerIn {
        id: fx.st.batter,
        base: 0,
        speed: 8.2,
        tau_s: RUNNER_TAU,
    };
    let inp = input(&fx, vec![batter]);
    let mut st = fx.st.clone();
    let mut sim = new_sim(&inp, &mut st);
    let mut seen = [0; 2];
    for gap in (2..=40).step_by(2) {
        loose(&mut sim, 75.0, f64::from(gap));
        let sign = sim
            .first_advice(0)
            .expect("a ball through on his side gets a sign");
        seen[usize::from(sign)] += 1;
    }
    for depth in (60..=100).step_by(2) {
        held(&mut sim, f64::from(depth), 0.1);
        assert_eq!(
            sim.first_advice(0),
            Some(false),
            "{depth} m, in his glove already"
        );
        // The runner has the rest of the field in front of him.
        held(&mut sim, f64::from(depth), -0.1);
        assert_eq!(sim.first_advice(0), None, "{depth} m, past short");
    }
    assert!(seen.iter().all(|&n| n > 0), "round and go: {seen:?}");
    // An infielder has it: no sign, run through the bag.
    held(&mut sim, 35.0, 0.1);
    assert_eq!(sim.first_advice(0), None);
}

#[test]
fn first_coach_knows_no_plan_and_no_rating() {
    let fx = fixture(&[]);
    let batter = RunnerIn {
        id: fx.st.batter,
        base: 0,
        speed: 8.2,
        tau_s: RUNNER_TAU,
    };
    let inp = input(&fx, vec![batter]);
    let mut st = fx.st.clone();
    let mut sim = new_sim(&inp, &mut st);
    let mut checked = 0;
    for depth in (60..=120).step_by(4) {
        // Balls in the glove and loose ones.
        if depth % 8 == 4 {
            held(&mut sim, f64::from(depth), 0.1);
        } else {
            loose(&mut sim, 75.0, f64::from(depth - 58) / 2.0);
        }
        let sign = sim.first_advice(0);
        sim.r[0].vmax += 1.5;
        sim.r[0].last_timing_draw = 3.0;
        sim.r[0].decisions += 5;
        sim.f[LF].a.arm += 10.0;
        sim.f[LF].ready_at = sim.t + 10.0;
        assert_eq!(sign, sim.first_advice(0), "{depth} m");
        sim.r[0].vmax -= 1.5;
        sim.f[LF].a.arm -= 10.0;
        checked += 1;
    }
    assert!(checked > 0);
}

#[test]
fn first_coach_keeps_the_batter_at_first_behind_a_runner_who_has_second() {
    let fx = fixture(&[(7, 2)]);
    let on = RunnerIn {
        id: 7,
        base: 2,
        speed: 8.2,
        tau_s: RUNNER_TAU,
    };
    let batter = RunnerIn {
        id: fx.st.batter,
        base: 0,
        speed: 8.2,
        tau_s: RUNNER_TAU,
    };
    let inp = input(&fx, vec![batter, on]);
    let mut st = fx.st.clone();
    let mut sim = new_sim(&inp, &mut st);
    loose(&mut sim, 75.0, 40.0);
    (sim.r[1].s, sim.r[1].v) = (2.0 * BASE_L, 0.0);
    assert_eq!(sim.first_advice(0), Some(false));
    // Gone from second, he leaves it to the batter.
    (sim.r[1].s, sim.r[1].v) = (2.6 * BASE_L, 8.0);
    assert_eq!(sim.first_advice(0), Some(true));
}
