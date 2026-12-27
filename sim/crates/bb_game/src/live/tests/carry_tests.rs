//! A fielder who runs to a base with the ball himself (agent-models §5.5 and §5.6, A4;
//! docs/calibration/2026-12-26-carry-to-a-bag.md, #151, #362).
use super::*;

const THIRD: usize = 4;

/// Two out, runners from first and second and the batter all running, and the third baseman
/// `gap` m from third with the ball, his feet under him. The runner from second is `runner_m` m
/// from third. The first baseman is on his bag, and the shortstop is far from third.
fn third_baseman_with_the_ball(gap: f64, vel: Vec3, runner_m: f64) -> Sim<'static> {
    let fx: &'static Fixture = Box::leak(Box::new(fixture(&[(6, 1), (7, 2)])));
    let runner = |id, base| RunnerIn {
        id,
        base,
        speed: 8.2,
        tau_s: bb_agents::running::LEAGUE_TAU_S,
    };
    let runners = vec![runner(fx.st.batter, 0), runner(6, 1), runner(7, 2)];
    let inp: &'static LiveInput<'static> = Box::leak(Box::new(input(fx, runners)));
    let st: &'static mut RulesState = Box::leak(Box::new(fx.st.clone()));
    st.outs = 2;
    let mut sim = new_sim(inp, st);
    sim.t = 2.0;
    held_at(
        &mut sim,
        THIRD,
        base_pos(3) + Vec3::new(0.6, 0.8, 0.0) * gap,
    );
    (sim.f[THIRD].up_at, sim.f[THIRD].vel) = (1.0, vel);
    sim.f[2].pos = base_pos(1);
    sim.f[5].pos = base_pos(2) + Vec3::new(0.0, 20.0, 0.0);
    (sim.r[0].s, sim.r[0].v, sim.r[0].goal) = (8.0, 8.0, 1);
    (sim.r[1].s, sim.r[1].v, sim.r[1].goal) = (2.0 * BASE_L - 4.0, 8.0, 2);
    (sim.r[2].s, sim.r[2].v, sim.r[2].goal) = (3.0 * BASE_L - runner_m, 8.0, 3);
    sim
}

/// He is at the bag when he thinks he is, however far he comes, whichever way he was moving,
/// and whether he runs across it or slows onto it.
#[test]
fn he_touches_the_bag_when_he_thinks_he_will() {
    for gap in [1.0, 3.0, 5.0, 7.9, 12.0] {
        for vel in [
            Vec3::ZERO,
            Vec3::new(-3.0, -4.0, 0.0),
            Vec3::new(4.0, -3.0, 0.0),
            Vec3::new(1.2, 1.6, 0.0),
        ] {
            let mut took = Vec::new();
            for across in [false, true] {
                let sim = third_baseman_with_the_ball(gap, vel, 20.0);
                let (thinks, moving) = sim.carry_run(THIRD, 3, across);
                let mut fd = sim.f[THIRD].clone();
                (fd.target, fd.carry_to) = (base_pos(3), Some(3));
                fd.carry_stride = holder::CarryStride::approach(across);
                let mut t = sim.t;
                while (base_pos(3) - fd.pos).norm() > BAG_TOUCH_M {
                    (fd.pos, fd.vel) = fielder_step(&fd, t, 0.0);
                    t += DT;
                    assert!(t < 12.0, "{gap} m, {vel:?}: he never gets there");
                }
                assert!(
                    (t - thinks).abs() < 1e-6 && (fd.vel - moving).norm() < 1e-6,
                    "{gap} m, {vel:?}, across {across}: there at {t:.3}, by his own estimate {thinks:.3}"
                );
                took.push(t);
            }
            assert!(
                took[1] <= took[0],
                "{gap} m: slowing down gets him there no sooner"
            );
        }
    }
}

/// An easy inning-ending force needs the same stride as a close one.
#[test]
fn he_crosses_third_even_with_time_in_hand() {
    let carry = |runner_m| {
        let sim = third_baseman_with_the_ball(5.0, Vec3::ZERO, runner_m);
        let options = sim.holder_options(THIRD);
        *options
            .iter()
            .find(|o| o.carry && o.base == 3)
            .expect("third is there to touch")
    };
    let easy = carry(26.0);
    let close = (90..200)
        .map(|k| carry(0.1 * f64::from(k)))
        .find(|o| (0.4..0.9).contains(&o.p_out))
        .expect("a close race");
    assert!(easy.crosses && easy.p_out > 0.99 && close.crosses);
    assert_eq!(easy.ball_at, close.ball_at);
}

const FIRST: usize = 2;
const SECOND: usize = 3;

/// Run the holder's actual decisions and movement through his first force touch.
/// At second he approaches from the first-base side, so a throw back needs a turn.
fn take_force(base: u8, outs: u8, batter_left: f64) -> Sim<'static> {
    let by = if base == 1 { FIRST } else { SECOND };
    let on: &[(AgentId, u8)] = if base == 1 { &[] } else { &[(6, 1)] };
    let fx = Box::leak(Box::new(fixture(on)));
    let runner = |id, base| RunnerIn {
        id,
        base,
        speed: TYPICAL_RUNNER_SPEED,
        tau_s: RUNNER_TAU,
    };
    let mut runners = vec![runner(fx.st.batter, 0)];
    runners.extend(on.iter().map(|&(id, b)| runner(id, b)));
    let inp = Box::leak(Box::new(input(fx, runners)));
    inp.record = true;
    let st = Box::leak(Box::new(fx.st.clone()));
    st.outs = outs;
    let mut sim = new_sim(inp, st);
    sim.t = 1.6;
    let toward = (base_pos(base) - base_pos(3 - base)).normalized();
    let at = base_pos(base) - toward * 4.0;
    held_at(&mut sim, by, at);
    sim.secured_at = sim.t;
    sim.emit(Input::BallTouched {
        t: 0.6,
        what: Touch::Ground { x: 8.0, y: 18.0 },
    });
    sim.emit(Input::GloveSecured {
        t: sim.t,
        fielder: sim.f[by].id,
        x: at.x,
        y: at.y,
    });
    if base == 2 {
        known_doing(&mut sim, FIRST, Role::Cover(1));
        (sim.f[FIRST].pos, sim.f[FIRST].target) = (base_pos(1), base_pos(1));
        sim.r[1].s = 2.0 * BASE_L - 16.0;
    }
    sim.r[0].s = BASE_L - batter_left;
    for r in &mut sim.r {
        (r.v, r.goal, r.direction) = (8.0, r.start + 1, 1.0);
    }
    let fd = &mut sim.f[by];
    fd.vel = toward * 5.0;
    fd.up_at = sim.t;
    fd.set_base = fd.a.transfer;
    fd.set_quick = fd.a.transfer_quick;
    let carry = sim
        .holder_options(by)
        .into_iter()
        .find(|o| o.carry && o.base == base)
        .unwrap();
    loop {
        sim.holder_act();
        if sim.out.events.iter().any(
            |e| matches!(e, Event::RunnerOut {base: b, kind: OutKind::Force, ..} if *b == base),
        ) {
            assert!((sim.t - carry.ball_at).abs() < 1e-8);
            assert!((sim.f[by].vel - carry.bag_vel).norm() < 1e-8);
            return sim;
        }
        assert_eq!(sim.f[by].carry_to, Some(base));
        assert!(sim.t < carry.ball_at + DT);
        for r in &mut sim.r {
            r.s += r.v * DT;
        }
        world_tick(&mut sim);
    }
}

#[test]
fn the_last_out_at_first_keeps_the_fielder_and_ball_moving_together() {
    let mut sim = take_force(1, 2, 21.0);
    assert!(sim.done);
    let (at, vel) = (sim.f[FIRST].pos, sim.f[FIRST].vel);
    assert!(vel.norm() >= 5.0, "braked before the bag");
    let end = (sim.t, sim.out.facts.len());
    let hand = sim.ball_at(sim.t).0 - at;
    sim.record(true);
    assert_eq!((sim.t, sim.out.facts.len()), end);
    let track = &sim.out.actors[FIRST].1;
    assert_eq!(track[0], (sim.t, at));
    assert_eq!(track.len(), sim.out.ball_track.len());
    for (&(t, p), &(bt, b)) in track.iter().zip(&sim.out.ball_track) {
        assert_eq!(t, bt);
        assert!((b - p - hand).norm() < 1e-8);
        let dt = (t - sim.t).min(vel.norm() / no_hurry::EASE_MPS2);
        let run = vel.norm() * dt - 0.5 * no_hurry::EASE_MPS2 * dt * dt;
        assert!((p - at - vel.normalized() * run).norm() < 1e-8);
    }
    assert!(track.last().unwrap().0 - sim.t >= vel.norm() / no_hurry::EASE_MPS2);
}

#[test]
fn the_second_baseman_runs_through_his_own_force() {
    // The batter is too close to first for a play there. The ball stays live.
    let mut sim = take_force(2, 0, 9.0);
    assert!(!sim.done && !sim.settled());
    let (at, vel) = (sim.f[SECOND].pos, sim.f[SECOND].vel);
    assert!(vel.norm() >= 5.0);
    let stop = no_hurry::easy_stop(&sim.f[SECOND]);
    for _ in 0..15 {
        world_tick(&mut sim);
        sim.r[0].s += sim.r[0].v * DT;
        sim.holder_act();
        assert!(matches!(sim.ball, Ball::Held { by: SECOND }));
    }
    let fd = &sim.f[SECOND];
    assert!((fd.pos - at).dot(vel.normalized()) > BAG_TOUCH_M);
    assert!((vel.norm() - fd.vel.norm() - 15.0 * DT * no_hurry::EASE_MPS2).abs() < 1e-8);
    sim.record(true);
    assert!((sim.out.actors[SECOND].1.last().unwrap().1 - stop).norm() < 1e-8);
}

#[test]
fn the_second_baseman_can_plant_and_throw_back_to_first() {
    let mut sim = take_force(2, 0, 24.0);
    assert!(!sim.done && sim.f[SECOND].vel.norm() < 5.0);
    let earliest = sim.carry_touch_ready(SECOND, base_pos(1));
    assert!(earliest > sim.t);
    while matches!(sim.ball, Ball::Held { .. }) {
        assert!(sim.t < earliest + 1.0, "never threw");
        sim.r[0].s += sim.r[0].v * DT;
        world_tick(&mut sim);
        sim.holder_act();
    }
    assert!(sim.t >= earliest);
    assert!(matches!(sim.ball, Ball::Thrown { to_base: 1, .. }));
}

#[test]
fn he_still_slows_for_a_tag() {
    // With first empty a runner from second has to be tagged at third.
    let mut sim = third_baseman_with_the_ball(5.0, Vec3::ZERO, 20.0);
    sim.r[1].out = true;
    let option = sim
        .holder_options(THIRD)
        .into_iter()
        .find(|o| o.carry && o.base == 3)
        .unwrap();
    assert!(!option.force && !option.crosses);
    let (arrival, vel) = sim.carry_run(THIRD, 3, false);
    assert!(option.ball_at > arrival);
    assert_eq!(option.bag_vel, vel);
}

/// Nathan's play: a step or two from third, with the out there all but sure, he does not stop
/// and throw across the diamond because that out looks a shade surer. Before he has set off he
/// does take the surer one. And he does give up a run to the bag for a play that is clearly better.
#[test]
fn on_his_way_to_the_bag_he_finishes_the_play() {
    let gap = 3.0;
    let to_bag = Vec3::new(-0.6, -0.8, 0.0) * 5.0;
    // The runner whose out at third is worth less than the one at first by more than a near tie,
    // but by less than a man gives up his run for.
    let at = |runner_m| {
        let sim = third_baseman_with_the_ball(gap, to_bag, runner_m);
        let options = sim.holder_options(THIRD);
        let value = |carry, base| {
            options
                .iter()
                .find(|o| o.carry == carry && o.base == base)
                .expect("both plays are there")
                .value
        };
        (value(false, 1) - value(true, 3), runner_m)
    };
    let behind: Vec<_> = (0..200).map(|k| at(2.0 + 0.05 * f64::from(k))).collect();
    let (_, close) = *behind
        .iter()
        .find(|(d, _)| (0.04..0.08).contains(d))
        .expect("a runner a shade too close");
    let (_, beaten) = *behind
        .iter()
        .find(|(d, _)| *d > 0.5)
        .expect("a runner he cannot beat");
    let act = |runner_m, on_his_way: bool| {
        let mut sim = third_baseman_with_the_ball(gap, to_bag, runner_m);
        if on_his_way {
            (sim.f[THIRD].carry_to, sim.f[THIRD].target) = (Some(3), base_pos(3));
        }
        sim.holder_act();
        let to_first = matches!(sim.ball, Ball::Thrown { to_base: 1, .. });
        (sim.f[THIRD].carry_to, to_first)
    };
    assert_eq!(act(close, true), (Some(3), false), "he goes on to third");
    assert_eq!(act(close, false), (None, true), "he throws at once");
    assert_eq!(act(beaten, true).0, None, "he gives up a play that is lost");
}
