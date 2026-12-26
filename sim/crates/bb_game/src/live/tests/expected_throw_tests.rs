//! What a runner expects of an outfielder's throw before he makes it (agent-models §6.3, §6.4;
//! #130), and when the batter knows the ball is down (#129).
use super::*;

const RUNNER: AgentId = 0x0007;
const RF: usize = 8;
const CF: usize = 7;

/// The batter and a runner on his way home from second.
fn coming_home(fx: &Fixture) -> LiveInput<'_> {
    let one = |id, base| RunnerIn {
        id,
        base,
        speed: TYPICAL_RUNNER_SPEED,
        tau_s: RUNNER_TAU,
    };
    input(fx, vec![one(fx.st.batter, 0), one(RUNNER, 2)])
}

/// The right fielder takes a grounder `far` m from home, moving at `speed` m/s toward home, with
/// the runner on his way: how much later than the ball the runner expects it at the plate,
/// s, knowing the arm. The fielder's throw is the game's own.
fn read_less_truth(far: f64, speed: f64, play: u32) -> f64 {
    let fx = fixture(&[(RUNNER, 2)]);
    let mut inp = coming_home(&fx);
    inp.play = play;
    let mut st = fx.st.clone();
    let mut sim = new_sim(&inp, &mut st);
    sim.emit(Input::BallTouched {
        t: 1.0,
        what: Touch::Ground { x: 10.0, y: 30.0 },
    });
    sim.t = 4.0;
    let out = Vec3::new(0.45, 1.0, 0.0).normalized();
    held_at(&mut sim, RF, out * far);
    sim.cover_roles(&[4]);
    // He throws straight home, past nobody.
    for f in &mut sim.f {
        if matches!(f.role, Role::Relay(_)) {
            f.role = Role::Idle;
        }
    }
    jobs_become_known(&mut sim);
    let vel = out * -speed;
    let fd = &mut sim.f[RF];
    (fd.up_at, fd.set_base, fd.set_quick) = (4.0, fd.a.transfer, fd.a.transfer_quick);
    (fd.vel, fd.catch_vel, fd.catch_seen_vel) = (vel, vel, vel);
    (sim.secured_at, sim.r[0].s) = (4.0, BASE_L);
    // Close at the plate, so that he throws as hard as he can.
    let left = typical_throw_time(far, Cut::No) + 0.6;
    (sim.r[1].s, sim.r[1].v, sim.r[1].goal) = (4.0 * BASE_L - 7.8 * left, 7.8, 4);
    let arm = sim.f[RF].a.arm;
    let (release, flight) = sim.held_throw_read(RF, sim.observe_holder(RF), 4, arm);
    while matches!(sim.ball, Ball::Held { .. }) && sim.t < 7.0 {
        sim.holder_act();
        if matches!(sim.ball, Ball::Held { .. }) {
            sim.move_fielders();
            sim.t += DT;
        }
    }
    let Ball::Thrown {
        path,
        to_base: 4,
        relay: false,
        ..
    } = &sim.ball
    else {
        panic!(
            "{far} m, {speed} m/s: he throws straight home, not {:?}",
            sim.holder_options(RF)
        );
    };
    // A long throw home comes in on one hop.
    let down = path.last();
    let hop = batted_path(&fx.env, &fx.field, down.s, down.t, |_, _| (0.0, 0.0));
    let home = |t: f64| {
        let at = if t < down.t {
            path.at(t).0
        } else {
            hop.at(t).0
        };
        m::hypot(at.x, at.y)
    };
    let mut t = sim.t;
    while home(t + 0.01) < home(t) {
        t += 0.01;
    }
    release + flight - t
}

#[test]
fn he_reads_a_charging_outfielders_throw_as_well_as_a_standing_ones() {
    for far in [60.0, 67.0, 74.0] {
        for speed in [0.0, 2.0, 4.0, 5.5, 7.0] {
            // Each throw has its own error of speed and height; the read is for the usual one.
            let n = 60;
            let late = (0..n).map(|k| read_less_truth(far, speed, k)).sum::<f64>() / f64::from(n);
            assert!(
                late.abs() < 0.08,
                "{far} m, coming in at {speed} m/s: read {late:+.3} s late"
            );
        }
    }
}

/// The center fielder and a grounder that rolls to him, seen by the runner 0.5 s before: when he
/// expects a throw home to get there after the pickup, s, the fielder moving at `vel`.
fn loose_ball_home(vel: Vec3) -> (expected_throw::Pickup, f64) {
    let fx = fixture(&[(RUNNER, 2)]);
    let inp = coming_home(&fx);
    let mut st = fx.st.clone();
    let mut sim = new_sim(&inp, &mut st);
    sim.t = 3.0;
    sim.no_catch_at = Some(1.0);
    for (i, f) in sim.f.iter_mut().enumerate() {
        f.vel = Vec3::ZERO;
        if i >= 6 && i != CF {
            f.pos = Vec3::new(if i < CF { -70.0 } else { 70.0 }, 75.0, 0.0);
        }
    }
    (sim.f[CF].pos, sim.f[CF].vel) = (Vec3::new(0.0, 86.0, 0.0), vel);
    let radius = inp.env.ball.radius;
    let v = Vec3::new(0.0, 12.0, 0.0);
    let s0 = BallState {
        r: Vec3::new(0.0, 76.0, radius),
        v,
        w: Vec3::Z.cross(v) * (1.0 / radius),
    };
    let path = batted_path(&fx.env, &fx.field, s0, sim.t, |_, _| (0.0, 0.0));
    let up = sim.believed_pickup(&path);
    let (release, flight) = sim.loose_throw_read(up, 4);
    (up, release + flight - up.t)
}

#[test]
fn he_sees_an_outfielder_charging_a_loose_ball() {
    let (up, charged) = loose_ball_home(Vec3::new(0.0, -7.0, 0.0));
    assert!(
        up.vel.y < -6.5 && up.vel.x.abs() < 0.5,
        "he comes in on it: {:?}",
        up.vel
    );
    // Where the ball is picked up, a throw by a man who stands there.
    let standing = typical_pickup_s(up.at) + typical_throw_time(up.at.norm(), Cut::No);
    let gain = standing - charged;
    assert!(
        (0.2..0.6).contains(&gain),
        "the run at the ball gets it home {gain:.2} s sooner"
    );
}

#[test]
fn a_man_pulling_up_goes_no_farther_than_his_brakes_allow() {
    let sim_stop = |v: f64| v * v / (2.0 * BRAKE);
    let vel = Vec3::new(3.0, -4.0, 0.0);
    let fx = fixture(&[]);
    let inp = input(&fx, vec![]);
    let mut st = fx.st.clone();
    let mut sim = new_sim(&inp, &mut st);
    held_at(&mut sim, RF, Vec3::new(30.0, 70.0, 0.0));
    let from = sim.f[RF].pos;
    sim.f[RF].vel = vel;
    // How far he gets before he turns back to his spot.
    let mut went = 0.0_f64;
    for _ in 0..90 {
        sim.move_fielders();
        sim.t += DT;
        went = went.max((sim.f[RF].pos - from).norm());
    }
    let said = expected_throw::carry_on(vel, 1.5).norm();
    assert!((said - sim_stop(5.0)).abs() < 1e-9);
    assert!(
        (went - said).abs() < 0.5,
        "he went {went:.2} m, the read says {said:.2} m"
    );
}

#[test]
fn the_batter_needs_a_moment_to_see_that_the_ball_is_down() {
    // A runner from first is running through second as the ball comes down (#129): the batter
    // may follow him only once he has had time to see it.
    let fx = fixture(&[(RUNNER, 1)]);
    let one = |id, base| RunnerIn {
        id,
        base,
        speed: TYPICAL_RUNNER_SPEED,
        tau_s: RUNNER_TAU,
    };
    let inp = input(&fx, vec![one(fx.st.batter, 0), one(RUNNER, 1)]);
    let mut st = fx.st.clone();
    let mut sim = new_sim(&inp, &mut st);
    let batter = sim.r.iter().position(|r| r.start == 0).unwrap();
    (sim.r[batter].s, sim.r[batter].v) = (BASE_L - 3.0, 7.0);
    let ahead = 1 - batter;
    (sim.r[ahead].s, sim.r[ahead].v) = (2.0 * BASE_L - 2.0, 8.0);
    let down = 4.0;
    sim.no_catch_at = Some(down);
    sim.t = down + 0.5 * RUNNER_CATCH_CALL_REACT_S;
    assert!(sim.base_uncleared_ahead(batter, 2), "not seen yet");
    sim.t = down + RUNNER_CATCH_CALL_REACT_S;
    assert!(!sim.base_uncleared_ahead(batter, 2), "seen");
}
