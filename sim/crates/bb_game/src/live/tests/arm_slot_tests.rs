//! Arm slots (agent-models §5.5, "Arm slot").
use super::*;
use crate::live::arm_slot::{aim_with_spin, hop_share, long_lower_m, slot_spin};

/// The acceleration a throw of `len` m has across its way (+ to the right) and up, m/s², let go
/// `z` m up at `speed` and meant to reach first base 1.05 m up; and by how much it misses.
fn runs(z: f64, len: f64, speed: f64, arm: f64) -> (f64, f64, f64) {
    let env = FlightEnv::default_env();
    let r0 = Vec3::Z * z;
    let spin = |v: Vec3| slot_spin(v, z, len, arm);
    let elev = solve_throw(&env, z, FIRST_AIM_Z, len, speed).unwrap().elev;
    let aim = Vec3::Y * len + Vec3::Z * FIRST_AIM_Z;
    let s0 = aim_with_spin(&env, throw_state(r0, Vec3::Y, speed, elev), aim, spin);
    let path = fly_throw(&env, s0, 0.0, 4.0);
    let (mut t, dt) = (0.0, 1e-3);
    while path.at(t).0.y < len {
        t += dt;
    }
    // (A path that bends evenly is a t²/8 off its chord in the middle.)
    let bend = (path.at(0.0).0 + path.at(t).0) * 0.5 - path.at(0.5 * t).0;
    let acc = bend * (8.0 / (t * t));
    // Across the way it left the hand, as the measured paths were read.
    let side = Vec3::new(s0.v.x, s0.v.y, 0.0).normalized().cross(Vec3::Z);
    (acc.dot(side), acc.z, (path.at(t).0 - aim).norm())
}

#[test]
fn an_infielders_throw_runs_and_drops_as_in_the_major_leagues() {
    // Release height, speed, length; the curve to his arm side and the drop (2024 medians).
    for (z, speed, len, side, up) in [
        (1.22, 33.3, 33.0, 2.20, -9.49),
        (1.41, 33.4, 33.8, 2.16, -8.90),
        (1.60, 34.0, 35.0, 2.10, -8.18),
        (1.78, 34.2, 36.3, 1.96, -7.67),
        (1.40, 27.4, 20.6, 0.67, -9.40),
    ] {
        let (x, a, miss) = runs(z, len, speed, 1.0);
        assert!(
            (x - side).abs() < 0.35,
            "from {z} m: curves {x:.2}, measured {side}"
        );
        assert!(
            (a - up).abs() < 0.5,
            "from {z} m: falls {a:.2}, measured {up}"
        );
        assert!(miss < 0.05, "from {z} m: {miss:.2} m off");
    }
}

#[test]
fn a_left_handers_throw_runs_the_other_way() {
    let (right, ..) = runs(1.6, 35.0, 34.0, 1.0);
    let (left, ..) = runs(1.6, 35.0, 34.0, -1.0);
    assert!(
        (right + left).abs() < 0.05 && right > 1.5,
        "{right:.2} and {left:.2}"
    );
}

#[test]
fn he_throws_over_the_top_from_the_hole_and_from_low_going_to_his_left() {
    let fx = fixture(&[]);
    let men = vec![RunnerIn {
        id: fx.st.batter,
        base: 0,
        speed: TYPICAL_RUNNER_SPEED,
        tau_s: RUNNER_TAU,
    }];
    let inp = input(&fx, men);
    let mut st = fx.st.clone();
    let mut sim = new_sim(&inp, &mut st);
    for by in [3, 4, 5] {
        let stood = sim.f[by].stood;
        // His right as he faces the plate.
        let right = Vec3::new(-stood.x, -stood.y, 0.0)
            .normalized()
            .cross(Vec3::Z);
        let mut z = |run: f64| {
            sim.f[by].pos = stood + right * run;
            sim.slot_z(by, 30.0)
        };
        let (left, stands, hole) = (z(-6.0), z(0.0), z(6.0));
        assert!(
            left + 0.1 < stands && stands + 0.1 < hole,
            "{by}: {left:.2} {stands:.2} {hole:.2}"
        );
    }
}

/// The longer the throw to first, the lower he aims it and the more often he bounces it, and a man
/// in a hurry bounces it from closer in.
#[test]
fn long_throws_to_first_go_low_or_on_a_hop() {
    assert!(long_lower_m(30.0) == 0.0 && long_lower_m(38.0) > 0.1);
    assert!(long_lower_m(50.0) == long_lower_m(42.0));
    assert!(hop_share(38.0, 1.0) == 0.0);
    assert!(hop_share(44.0, 0.0) > 0.1 && hop_share(44.0, 1.0) > hop_share(44.0, 0.0));
    assert!(hop_share(80.0, 1.0) == 0.5);
}
