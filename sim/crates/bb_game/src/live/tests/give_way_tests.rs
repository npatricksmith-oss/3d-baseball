//! Two outfielders who meet at a fly that neither has called: one turns off and backs up the
//! other (agent-models §5.7, `outfielders_give_way`; #152, saved play 3647/147).
use super::*;

const CENTER: usize = 7;

fn batter(fx: &Fixture) -> Vec<RunnerIn> {
    vec![RunnerIn {
        id: fx.st.batter,
        base: 0,
        speed: TYPICAL_RUNNER_SPEED,
        tau_s: RUNNER_TAU,
    }]
}

/// A fly coming down between center and corner fielder `side`, `up` seconds from the ground.
/// The two run at the spot from either side, `off` metres (center) and `side_off` metres (corner)
/// from it, each known to be going with call `tier`. Where it comes down.
fn converging(sim: &mut Sim, side: usize, up: f64, off: f64, side_off: f64, tier: u8) -> Vec3 {
    let gap = (sim.f[CENTER].pos + sim.f[side].pos) * 0.5;
    let fall = 9.0;
    loose_ball(
        sim,
        3.0,
        Vec3::new(gap.x, gap.y, fall * up),
        Vec3::new(0.0, 0.0, -fall),
    );
    // Where it really comes down, straight below but for what the air does.
    let (_, x, y) = sim.public_path().first_bounce().unwrap();
    let spot = Vec3::new(x, y, 0.0);
    let across = sim.f[side].pos - sim.f[CENTER].pos;
    let across = Vec3::new(across.x, across.y, 0.0).normalized();
    for (i, d) in [(CENTER, -off), (side, side_off)] {
        let from = spot + across * d;
        sim.f[i].pos = Vec3::new(from.x, from.y, sim.f[i].pos.z);
        sim.f[i].vel = across * (-d.signum() * 7.0);
        sim.f[i].target = spot;
        known_chaser(sim, i, tier);
    }
    spot
}

fn with_sim(f: impl Fn(&mut Sim)) {
    let fx = fixture(&[]);
    let inp = input(&fx, batter(&fx));
    let mut st = fx.st.clone();
    f(&mut new_sim(&inp, &mut st));
}

#[test]
fn the_later_man_turns_off_and_backs_up() {
    for side in [6, 8] {
        for (off, side_off) in [(4.0, 6.0), (6.0, 4.0), (5.0, 5.0)] {
            with_sim(|sim| {
                converging(sim, side, 0.8, off, side_off, 1);
                sim.outfielders_give_way();
                // Level men: center field has the priority.
                let (keeps, leaves) = if side_off < off {
                    (side, CENTER)
                } else {
                    (CENTER, side)
                };
                assert_eq!(
                    sim.f[keeps].role,
                    Role::Chase,
                    "{off} and {side_off} m: {keeps} keeps going"
                );
                assert_eq!(
                    sim.f[leaves].role,
                    Role::Backup,
                    "{off} and {side_off} m: {leaves} backs him up"
                );
                // He does not come back to it while it is in the air.
                while sim.ball_still_up() {
                    sim.hear();
                    assert_ne!(sim.f[leaves].role, Role::Chase, "at {:.2} s", sim.t);
                    sim.publish();
                    sim.move_fielders();
                    sim.t += DT;
                }
                let apart = m::hypot(
                    sim.f[keeps].pos.x - sim.f[leaves].pos.x,
                    sim.f[keeps].pos.y - sim.f[leaves].pos.y,
                );
                assert!(apart > 1.0, "they end {apart:.2} m apart");
                // On the ground it is anyone's again.
                assert!(!sim.has_given_way(leaves));
            });
        }
    }
}

#[test]
fn nobody_turns_off_early_or_after_a_sure_call() {
    with_sim(|sim| {
        converging(sim, 8, 2.5, 14.0, 14.0, 1);
        sim.outfielders_give_way();
        assert!(
            [CENTER, 8].iter().all(|&i| sim.f[i].role == Role::Chase),
            "28 m apart both go on"
        );
    });
    with_sim(|sim| {
        converging(sim, 8, 0.8, 5.0, 5.0, 3);
        sim.outfielders_give_way();
        assert!(
            [CENTER, 8].iter().all(|&i| sim.f[i].role == Role::Chase),
            "calls settle it (`decide`)"
        );
    });
}

/// Only a teammate he knows to be going for it makes him turn off.
#[test]
fn a_man_is_not_put_off_by_one_who_is_not_going() {
    with_sim(|sim| {
        converging(sim, 8, 0.8, 4.0, 6.0, 1);
        known_doing(sim, CENTER, Role::Backup);
        sim.outfielders_give_way();
        assert_eq!(sim.f[8].role, Role::Chase);
    });
}
