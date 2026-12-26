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
                (fd.target, fd.carry_to, fd.carry_across) = (base_pos(3), Some(3), across);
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

/// With time in hand he slows onto the bag. With the runner close to it he runs across it.
#[test]
fn he_runs_across_the_bag_only_when_the_runner_is_close() {
    let carry = |runner_m| {
        let sim = third_baseman_with_the_ball(5.0, Vec3::ZERO, runner_m);
        let options = sim.holder_options(THIRD);
        *options
            .iter()
            .find(|o| o.carry && o.base == 3)
            .expect("third is there to touch")
    };
    let easy = carry(26.0);
    assert!(!easy.crosses && easy.p_out > 0.99, "{easy:?}");
    let close = (90..200)
        .map(|k| carry(0.1 * f64::from(k)))
        .find(|o| o.crosses)
        .expect("a runner close enough to hurry for");
    assert!(close.ball_at < easy.ball_at, "{close:?}");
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
