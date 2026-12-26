//! The jump throw (agent-models §5.5, "Jump throw").
use super::*;

const SHORT: usize = 5;

/// The shortstop takes a ground ball deep in the hole as he runs over from his spot at 7 m/s,
/// with the batter `gone` m on his way. Whether he throws in a jump, how fast, from how high, how long after
/// the pickup, and how fast he still runs.
fn from_the_hole(gone: f64) -> (bool, f64, f64, f64, f64) {
    let fx = fixture(&[]);
    let batter = RunnerIn {
        id: fx.st.batter,
        base: 0,
        speed: 8.2,
        tau_s: bb_agents::running::LEAGUE_TAU_S,
    };
    let inp = input(&fx, vec![batter]);
    let mut st = fx.st.clone();
    let mut sim = new_sim(&inp, &mut st);
    sim.start_runners();
    sim.t = 3.0;
    let at = Vec3::new(-21.0, 36.0, 0.0);
    let vel = (at - crate::play::home_positions()[SHORT]).normalized() * 7.0;
    let f = &mut sim.f[SHORT];
    (f.pos, f.vel, f.catch_vel, f.face, f.up_at) = (at, vel, vel, Some(vel), 3.0);
    f.target = stop_point(f);
    (f.set_base, f.set_quick) = (f.a.transfer, f.a.transfer_quick);
    (sim.f[2].pos, sim.f[2].role) = (base_pos(1), Role::Cover(1));
    (sim.r[0].s, sim.r[0].v, sim.r[0].goal) = (gone, 8.0, 1);
    sim.ball = Ball::Held { by: SHORT };
    sim.secured_at = 3.0;
    while matches!(sim.ball, Ball::Held { .. }) {
        sim.holder_act();
        let fd = sim.f[SHORT].clone();
        (sim.f[SHORT].pos, sim.f[SHORT].vel) = fielder_step(&fd, sim.t, 0.0);
        sim.t += DT;
        sim.r[0].s += 8.0 * DT;
        assert!(sim.t < 7.0, "he never throws");
    }
    let Ball::Thrown { path, .. } = &sim.ball else {
        unreachable!()
    };
    let s = path.first().s;
    (
        !sim.out.jump_throws.is_empty(),
        s.v.norm(),
        s.r.z,
        sim.t - 3.0,
        sim.f[SHORT].vel.norm(),
    )
}

#[test]
fn with_no_time_he_jumps_and_throws_softer_from_high() {
    let (jumps, speed, high, took, runs) = from_the_hole(4.0);
    let (_, set_speed, set_high, ..) = from_the_hole(0.0);
    assert!(
        jumps && speed < set_speed,
        "{speed:.1} and {set_speed:.1} m/s"
    );
    assert!(
        high > 1.9 && high > set_high,
        "{high:.2} and {set_high:.2} m"
    );
    assert!(
        (0.75..0.95).contains(&took) && runs > 5.0,
        "{took:.2} s, still {runs:.1} m/s"
    );
}

#[test]
fn with_time_he_stops_and_plants() {
    assert!(!from_the_hole(0.0).0);
}
