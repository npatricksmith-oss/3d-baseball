//! The throw on the run (agent-models §5.5, "On the run";
//! docs/calibration/2026-12-26-throw-on-the-run.md).
use super::*;

const THIRD: usize = 4;

/// The third baseman has charged a slow ball at 5 m/s and picks it up 14 m from home, with the
/// batter `gone` m on his way to first (`bare`: with his bare hand): his speed as he lets the ball
/// go, and his hardest braking until then.
fn charge(gone: f64, bare: bool) -> (f64, f64) {
    run(Vec3::new(0.7, -0.7, 0.0), gone, bare)
}

/// The same for a man who runs along `way`.
fn run(way: Vec3, gone: f64, bare: bool) -> (f64, f64) {
    let (at, brake, _) = throw(way, gone, bare);
    (at, brake)
}

/// The same with the height at which the ball leaves his hand.
fn throw(way: Vec3, gone: f64, bare: bool) -> (f64, f64, f64) {
    let fx = fixture(&[]);
    let runner = RunnerIn {
        id: fx.st.batter,
        base: 0,
        speed: 8.2,
        tau_s: bb_agents::running::LEAGUE_TAU_S,
    };
    let inp = input(&fx, vec![runner]);
    let mut st = fx.st.clone();
    let mut sim = new_sim(&inp, &mut st);
    sim.start_runners();
    sim.t = 3.0;
    let me = Vec3::new(-7.0, 12.0, 0.0);
    let vel = way.normalized() * 5.0;
    let f = &mut sim.f[THIRD];
    (f.pos, f.vel, f.catch_vel, f.face, f.up_at) = (me, vel, vel, Some(vel), 3.0);
    f.target = stop_point(f);
    (f.set_base, f.set_quick) = (f.a.transfer, f.a.transfer_quick);
    (sim.f[2].pos, sim.f[2].role) = (base_pos(1), Role::Cover(1));
    (sim.r[0].s, sim.r[0].v, sim.r[0].goal) = (gone, 8.0, 1);
    sim.ball = Ball::Held { by: THIRD };
    sim.secured_at = 3.0;
    if bare {
        sim.out.bare_hands.push((3.0, sim.f[THIRD].id));
    }
    let mut brake = 0.0_f64;
    while matches!(sim.ball, Ball::Held { .. }) {
        let before = sim.f[THIRD].vel.norm();
        sim.holder_act();
        if !matches!(sim.ball, Ball::Held { .. }) {
            let Ball::Thrown { path, .. } = &sim.ball else {
                unreachable!()
            };
            return (before, brake, path.first().s.r.z);
        }
        let fd = sim.f[THIRD].clone();
        (sim.f[THIRD].pos, sim.f[THIRD].vel) = fielder_step(&fd, sim.t, 0.0);
        brake = brake.max((before - sim.f[THIRD].vel.norm()) / DT);
        sim.t += DT;
        sim.r[0].s += 8.0 * DT;
        assert!(sim.t < 5.0, "he never throws");
    }
    unreachable!()
}

#[test]
fn a_man_with_no_time_throws_on_the_run() {
    let (at, brake) = charge(15.0, false);
    assert!(at > 4.0, "he let it go at {at:.1} m/s");
    assert!(brake < 1.0, "he braked at {brake:.1} m/s² first");
}

#[test]
fn a_man_with_time_plants_his_feet() {
    let (at, _) = charge(2.0, false);
    assert!(at < 3.2, "he let it go at {at:.1} m/s");
}

#[test]
fn a_ball_in_his_bare_hand_he_throws_on_the_run() {
    let (at, _) = charge(2.0, true);
    assert!(at > 4.0, "he let it go at {at:.1} m/s");
}

#[test]
fn a_man_who_runs_away_from_home_and_first_stops() {
    let (at, brake) = run(Vec3::new(-0.7, 0.7, 0.0), 9.0, true);
    assert!(at < 3.0 && brake > 3.0, "{at:.1} m/s, braked at {brake:.1}");
}

/// The third baseman's hand on the run: from his bare hand he throws lower than the arm slot he
/// has on average.
#[test]
fn a_ball_in_his_bare_hand_leaves_low() {
    let bare = throw(Vec3::new(0.7, -0.7, 0.0), 15.0, true).2;
    let height = FielderAttrs::average(THIRD).height;
    assert!(
        (0.5 * height..0.78 * height + 0.01).contains(&bare),
        "{bare:.2} m"
    );
}
