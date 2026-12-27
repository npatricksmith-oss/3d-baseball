//! The cutoff and relay jobs on a ball to the outfield (#161, #162, #163).
use super::*;

const P: usize = 0;
const B1: usize = 2;
const B2: usize = 3;
const B3: usize = 4;
const SS: usize = 5;
const LF: usize = 6;
const CF: usize = 7;

/// Fielder `i` went out on the job at `at`, `ago` seconds before now, and stands at `pos`.
fn out_for(sim: &mut Sim, i: usize, job: Role, ago: f64, pos: Vec3) {
    let (at, backs) = (sim.t - ago, None);
    let f = &mut sim.f[i];
    f.role = job;
    f.pos = pos;
    f.vel = Vec3::ZERO;
    f.shown.push(Shown {
        motion: false,
        at,
        role: job,
        backs,
        tier: 0,
        asks: None,
    });
}

#[test]
fn the_man_with_the_relay_job_keeps_it_as_the_ball_moves() {
    let fx = fixture(&[]);
    let inp = input(&fx, vec![d24_batter(&fx)]);
    let spots = || (-30..=30).map(|x| Vec3::new(f64::from(x), 95.0, 0.0));
    let mut had = Vec::new();
    for deep in [-30.0, 30.0] {
        let mut st = fx.st.clone();
        let mut sim = new_sim(&inp, &mut st);
        sim.t = 6.0;
        // Before the ball turns deep: the man from the nearer spot, who changes with the ball.
        let first: Vec<usize> = spots().map(|from| sim.deep_relay_man(from, 4)).collect();
        assert!(first.contains(&B2) && first.contains(&SS), "{first:?}");
        sim.out.facts.push(Input::BallTouched {
            t: 3.0,
            what: Touch::Ground { x: deep, y: 70.0 },
        });
        held_at(&mut sim, CF, Vec3::new(deep, 95.0, 0.0));
        sim.settle_relay_man();
        let man = sim.relay_man.1;
        for from in spots() {
            assert_eq!(sim.deep_relay_man(from, 4), man, "ball at {from:?}");
        }
        had.push(man);
    }
    assert_eq!(had, [SS, B2]);
}

/// A man already out on a cutoff as the ball turns deep takes the relay job if he is nearer the
/// spot than his partner, also on his partner's side; if his partner is nearer, he does not.
#[test]
fn the_man_who_is_out_takes_the_relay_job_when_he_is_nearer() {
    let fx = fixture(&[]);
    let inp = input(&fx, vec![d24_batter(&fx)]);
    for (y, man) in [(50.0, SS), (28.0, B2)] {
        let mut st = fx.st.clone();
        let mut sim = new_sim(&inp, &mut st);
        sim.t = 6.0;
        let what = Touch::Ground { x: 30.0, y: 70.0 };
        sim.out.facts.push(Input::BallTouched { t: 3.0, what });
        held_at(&mut sim, CF, Vec3::new(30.0, 95.0, 0.0));
        out_for(&mut sim, SS, Role::Relay(3), 2.0, Vec3::new(0.0, y, 0.0));
        sim.f[B2].pos = base_pos(2);
        sim.settle_relay_man();
        assert_eq!(sim.relay_man.1, man, "the shortstop {y} m out");
    }
}

#[test]
fn the_corner_man_who_is_out_first_keeps_the_cutoff_home() {
    let fx = fixture(&[]);
    let inp = input(&fx, vec![d24_batter(&fx)]);
    for (of, side) in [(LF, B3), (CF, B1)] {
        for first in [B1, B3] {
            let mut st = fx.st.clone();
            let mut sim = new_sim(&inp, &mut st);
            sim.t = 6.0;
            assert_eq!(sim.home_cutoff_man(of), side, "nobody out");
            let at = |i: usize| sim_home(i);
            out_for(&mut sim, first, Role::Relay(4), 2.0, at(first));
            assert_eq!(sim.home_cutoff_man(of), first);
            // The other man goes too, before he hears of it: he is the one who goes back.
            out_for(&mut sim, 6 - first, Role::Relay(4), 1.0, at(6 - first));
            assert_eq!(sim.home_cutoff_man(of), first, "ball to {of}");
        }
    }
}

fn sim_home(i: usize) -> Vec3 {
    base_pos(if i == B1 { 1 } else { 3 })
}

#[test]
fn two_men_do_not_stay_on_one_bag() {
    let fx = fixture(&[]);
    let inp = input(&fx, vec![d24_batter(&fx)]);
    let mut st = fx.st.clone();
    let mut sim = new_sim(&inp, &mut st);
    sim.t = 6.0;
    held_at(&mut sim, SS, base_pos(2));
    // Both the first baseman, near his bag, and the pitcher are on their way to first.
    out_for(
        &mut sim,
        B1,
        Role::Cover(1),
        1.0,
        base_pos(1) + Vec3::new(-2.0, 0.0, 0.0),
    );
    out_for(
        &mut sim,
        P,
        Role::Cover(1),
        1.0,
        base_pos(1) + Vec3::new(-9.0, 0.0, 0.0),
    );
    sim.one_to_a_bag();
    assert_eq!(sim.f[B1].role, Role::Cover(1));
    assert_ne!(
        sim.f[P].role,
        Role::Cover(1),
        "the pitcher leaves it to him"
    );
    // Alone he goes on.
    out_for(&mut sim, B1, Role::Idle, 1.0, base_pos(1));
    out_for(
        &mut sim,
        P,
        Role::Cover(1),
        1.0,
        base_pos(1) + Vec3::new(-9.0, 0.0, 0.0),
    );
    sim.one_to_a_bag();
    assert_eq!(sim.f[P].role, Role::Cover(1));
}

#[test]
fn with_the_run_from_third_scoring_the_infield_lines_up_for_the_next_runner() {
    const R1: AgentId = 0x0007;
    const R3: AgentId = 0x0003;
    let man = |id, base| RunnerIn {
        id,
        base,
        speed: 8.2,
        tau_s: bb_agents::running::LEAGUE_TAU_S,
    };
    // Runners on first and third, or on third alone; the run going home, or holding.
    for (first, going, want) in [
        (true, true, 3),
        (false, true, 2),
        (true, false, 4),
        (false, false, 4),
    ] {
        let on: &[(AgentId, u8)] = if first {
            &[(R1, 1), (R3, 3)]
        } else {
            &[(R3, 3)]
        };
        let fx = fixture(on);
        let mut runners = vec![man(fx.st.batter, 0)];
        runners.extend(on.iter().map(|&(id, b)| man(id, b)));
        let inp = input(&fx, runners);
        let mut st = fx.st.clone();
        let mut sim = new_sim(&inp, &mut st);
        sim.out.facts.push(Input::BallTouched {
            t: 0.5,
            what: Touch::Ground { x: 1.0, y: 9.0 },
        });
        for r in sim.r.iter_mut() {
            (r.s, r.v) = match r.start {
                0 => (0.9 * BASE_L, 0.0),
                1 => (1.4 * BASE_L, 0.0),
                _ if going => (3.5 * BASE_L, 7.0),
                _ => (3.0 * BASE_L, 0.0),
            };
        }
        for of in LF..=CF {
            held_at(&mut sim, of, Vec3::new(-25.0, 65.0, 0.0));
            assert_eq!(
                sim.relay_base(false, of),
                want,
                "runner on first {first}, going {going}"
            );
            // The pitcher gets behind the base the throw is for.
            sim.f[P].role = Role::Idle;
            let behind = sim.backup_job(P, sim.f[of].pos).and_then(|j| j.1);
            assert_eq!(
                behind,
                Some(want),
                "the pitcher, runner on first {first}, going {going}"
            );
        }
    }
}
