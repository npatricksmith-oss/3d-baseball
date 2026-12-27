//! Men with a job off the ball and time in hand (agent-models §5.7, "No hurry"; #151;
//! docs/calibration/2026-12-26-no-hurry.md).
use super::*;

/// The run of a man `d` m from his spot with `left` s before the play can need him: when he
/// gets there and stops, his top speed on the way, and his hardest braking.
fn run(d: f64, vel: Vec3, left: Option<f64>) -> (f64, f64, f64) {
    let fx: &'static Fixture = Box::leak(Box::new(fixture(&[])));
    let inp: &'static LiveInput<'static> = Box::leak(Box::new(input(fx, vec![])));
    let st: &'static mut RulesState = Box::leak(Box::new(fx.st.clone()));
    let sim = new_sim(inp, st);
    let mut fd = sim.f[5].clone();
    fd.role = Role::Cover(2);
    (fd.target, fd.vel) = (base_pos(2), vel);
    fd.pos = base_pos(2) + Vec3::new(-0.6, 0.8, 0.0) * d;
    let (mut t, mut top, mut brake) = (0.0, 0.0_f64, 0.0_f64);
    while (fd.pos - fd.target).norm() > 0.05 || fd.vel.norm() > SETTLE_V {
        fd.in_hand = left.map(|l| l - t).filter(|&l| l > 0.0);
        let v = fd.vel.norm();
        (fd.pos, fd.vel) = fielder_step(&fd, 10.0 + t, 0.0);
        t += DT;
        top = top.max(fd.vel.norm());
        brake = brake.max((v - fd.vel.norm()) / DT);
        assert!(t < 15.0, "{d} m with {left:?} s: he never gets there");
    }
    (t, top, brake)
}

/// With time in hand he is there before the ball comes down, runs no faster than he needs, and
/// never brakes hard (3 m/s², `EASE_MPS2` and the size of a time step).
#[test]
fn a_man_with_time_slows_down_easily_and_is_there_in_time() {
    let sprint = run(18.0, Vec3::ZERO, None);
    assert!(
        sprint.2 > 0.95 * BRAKE,
        "in a hurry he brakes hard: {sprint:?}"
    );
    for d in [6.0, 12.0, 18.0, 25.0] {
        for left in [6.0, 7.0, f64::INFINITY] {
            let (t, top, brake) = run(d, Vec3::ZERO, Some(left));
            assert!(brake < 3.0, "{d} m with {left} s: he braked at {brake:.2}");
            assert!(t < left, "{d} m with {left} s: there only at {t:.2}");
            assert!(
                left < f64::INFINITY || top < JOG_IN_MPS + 0.1,
                "{d} m with all the time there is: {top:.1} m/s"
            );
        }
    }
    let (_, top, _) = run(18.0, Vec3::ZERO, Some(7.0));
    assert!(top < sprint.1 - 1.0, "{top:.1} m/s against {:.1}", sprint.1);
}

/// With no time to lose he runs and stops exactly as before.
#[test]
fn a_man_short_of_time_sprints() {
    assert_eq!(
        run(18.0, Vec3::ZERO, Some(1.5)),
        run(18.0, Vec3::ZERO, None)
    );
}

/// He takes his time from what he sees: his own read of a ball still up, or a ball in a
/// teammate's hands with every runner on a base. Not once the ball is down, and not with a
/// runner between bases.
#[test]
fn the_time_in_hand_comes_from_what_he_sees() {
    let fx: &'static Fixture = Box::leak(Box::new(fixture(&[(6, 1)])));
    let inp: &'static LiveInput<'static> = Box::leak(Box::new(input(
        fx,
        vec![RunnerIn {
            id: 6,
            base: 1,
            speed: 8.2,
            tau_s: bb_agents::running::LEAGUE_TAU_S,
        }],
    )));
    let st: &'static mut RulesState = Box::leak(Box::new(fx.st.clone()));
    let mut sim = new_sim(inp, st);
    sim.t = 5.0;
    held_at(&mut sim, 8, Vec3::new(30.0, 80.0, 0.0));
    (sim.r[0].s, sim.r[0].v) = (BASE_L, 0.0);
    assert_eq!(sim.time_in_hand(4), Some(f64::INFINITY));
    assert_eq!(sim.time_in_hand(8), None, "the man with the ball");
    (sim.r[0].s, sim.r[0].v) = (1.2 * BASE_L, 0.0);
    assert_eq!(sim.time_in_hand(4), None, "a runner off his base");
    sim.r[0].out = true;
    assert_eq!(sim.time_in_hand(4), Some(f64::INFINITY), "nobody left on");
}

/// In games: under a ball that stays up for 4 s or more, hardly a man who goes to a base he had
/// time to reach stops there hard.
#[test]
fn men_who_cover_under_a_high_fly_do_not_stop_dead() {
    let (mut hard, mut stops) = (0, 0);
    let mut seed = 0;
    while stops < 60 {
        let mut g = crate::game::Game::new(seed, false);
        seed += 1;
        assert!(seed < 40, "{stops} stops in 40 games");
        job_trace::ON.set(true);
        loop {
            job_trace::take();
            let Some(step) = g.step_pitch() else { break };
            let ticks = job_trace::take();
            let down = step
                .batted
                .as_ref()
                .and_then(BallPath::first_bounce)
                .map(|b| b.0);
            let Some(down) = down.filter(|d| ticks.first().is_some_and(|w| d - w.t > 4.0)) else {
                continue;
            };
            for i in 0..9 {
                let mut fast = None;
                for w in ticks.iter().take_while(|w| w.t < down - 1.0) {
                    let v = w.vel[i].norm();
                    if !(11..=14).contains(&w.job[i]) {
                        fast = None;
                    } else if v >= 3.4 {
                        fast = Some((w.t, v));
                    } else if let Some((t, from)) = fast.filter(|_| v <= 0.7) {
                        stops += 1;
                        hard += i32::from((from - v) / (w.t - t) > 3.5);
                        fast = None;
                    }
                }
            }
        }
        job_trace::ON.set(false);
    }
    assert!(hard * 10 <= stops, "{hard} hard stops of {stops}");
}

/// An outfielder who has caught a fly on the run runs on when nobody is on base: he slows down
/// over several steps and only then throws the ball in. With a runner on he stops as fast as
/// he can.
#[test]
fn an_outfielder_with_nobody_on_runs_out_his_catch() {
    let run_out = |runner: bool| {
        let fx: &'static Fixture =
            Box::leak(Box::new(fixture(if runner { &[(6, 1)] } else { &[] })));
        let on = RunnerIn {
            id: 6,
            base: 1,
            speed: 8.2,
            tau_s: bb_agents::running::LEAGUE_TAU_S,
        };
        let inp: &'static LiveInput<'static> =
            Box::leak(Box::new(input(fx, if runner { vec![on] } else { vec![] })));
        let st: &'static mut RulesState = Box::leak(Box::new(fx.st.clone()));
        let mut sim = new_sim(inp, st);
        sim.t = 5.0;
        held_at(&mut sim, 7, Vec3::new(5.0, 90.0, 0.0));
        (sim.f[7].role, sim.f[7].up_at) = (Role::Chase, sim.t);
        let a = sim.f[7].a;
        (sim.f[7].set_base, sim.f[7].set_quick) = (a.transfer, a.transfer_quick);
        sim.f[7].vel = Vec3::new(7.0, 0.0, 0.0);
        sim.f[7].target = stop_point(&sim.f[7]);
        let (mut hardest, t0) = (0.0_f64, sim.t);
        while matches!(sim.ball, Ball::Held { by: 7 }) && sim.t < t0 + 6.0 {
            sim.holder_act();
            let v = sim.f[7].vel.norm();
            sim.move_fielders();
            hardest = hardest.max((v - sim.f[7].vel.norm()) / DT);
            sim.t += DT;
        }
        (hardest, sim.t - t0, sim.f[7].vel.norm())
    };
    let (hardest, held, left) = run_out(false);
    assert!(hardest < 3.0, "nobody on: he braked at {hardest:.2}");
    assert!((1.2..4.0).contains(&held), "he threw after {held:.2} s");
    assert!(
        left <= bb_agents::throwing::PLANT_FREE_MPS,
        "still at {left:.1} m/s"
    );
    let (hardest, held, left) = run_out(true);
    assert!(
        hardest > 0.9 * BRAKE,
        "a runner on: {hardest:.2} m/s², {held:.2} s, {left:.1} m/s"
    );
}
