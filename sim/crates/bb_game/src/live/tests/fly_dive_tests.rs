//! Going down for a ball in the air (agent-models §5.3; #146;
//! docs/calibration/2026-12-25-fly-dives.md).
use super::*;
use crate::live::fly_dive::{FLY_DIVE_MIN_P, glove_within};

/// The centre fielder runs in from 80 m at `speed` with a fly coming down in front of him,
/// `ahead` m short of where his run has him when it lands, `left_s` from now. His read of it is the
/// ball's true path. Runs until it is caught or has been down for a moment.
fn fly_in_front(play: u32, speed: f64, ahead: f64, left_s: f64) -> Sim<'static> {
    let fx: &'static Fixture = Box::leak(Box::new(fixture(&[])));
    let batter = RunnerIn {
        id: fx.st.batter,
        base: 0,
        speed: 8.2,
        tau_s: bb_agents::running::LEAGUE_TAU_S,
    };
    let mut inp = input(fx, vec![batter]);
    inp.play = play;
    let inp: &'static LiveInput<'static> = Box::leak(Box::new(inp));
    let st: &'static mut RulesState = Box::leak(Box::new(fx.st.clone()));
    let mut sim = new_sim(inp, st);
    let run = Vec3::new(0.0, -1.0, 0.0);
    let from = Vec3::new(0.0, 80.0, 0.0);
    let land = from + run * (speed * left_s + ahead);
    let v = Vec3::new(0.0, 12.0, -16.0);
    let r = Vec3::new(land.x, land.y - v.y * left_s, 0.037 - v.z * left_s);
    loose_ball(&mut sim, 4.0, r + Vec3::Z * (4.9 * left_s * left_s), v);
    let Ball::Free { path, .. } = &sim.ball else {
        unreachable!()
    };
    let read = path.clone();
    let (t, ball) = (sim.t, sim.ball_gen);
    for j in (0..9).filter(|&j| j != CF) {
        sim.f[j].pos = Vec3::new(-60.0, 20.0 + 3.0 * j as f64, 0.0);
    }
    let fd = &mut sim.f[CF];
    (fd.pos, fd.vel, fd.role) = (from, run * speed, Role::Chase);
    (fd.belief, fd.read_at, fd.read_ball) = (Some(read), t, ball);
    sim.replan(CF);
    for _ in 0..((left_s + 0.3) / DT) as usize {
        world_tick(&mut sim);
        if matches!(sim.ball, Ball::Held { .. }) {
            break;
        }
    }
    sim
}

/// What a running man takes at his shoes he takes going down; a man who stands bends for it.
#[test]
fn a_man_on_the_run_goes_down_for_a_fly_below_his_hands() {
    let run = Vec3::new(0.0, -7.0, 0.0);
    assert!(fly_dive::below_his_hands(run, 0.3));
    assert!(!fly_dive::below_his_hands(run, 1.0));
    assert!(!fly_dive::below_his_hands(Vec3::ZERO, 0.3));
}

/// No outfielder at a full run takes a ball in the air below his hanging hands, or past his
/// arm's length, on his feet: on every play here he is down or it is a ball he could take.
#[test]
fn at_a_full_run_he_catches_a_low_fly_only_by_going_down() {
    let (mut down, mut up) = (0, 0);
    for play in 0..20 {
        for k in 0..8 {
            let sim = fly_in_front(play, 7.0, 0.2 * f64::from(k), 0.45);
            let Some((t, at)) = sim.taken else { continue };
            if !matches!(sim.ball, Ball::Held { by } if by == CF) || !sim.caught() {
                continue;
            }
            let dove = sim.out.dives.iter().any(|d| (d.0 - t).abs() < 1e-6);
            assert!(
                dove || at.z >= 0.70 || !fly_dive::on_the_run(sim.f[CF].catch_vel),
                "caught {:.2} m up at {:.1} m/s on his feet",
                at.z,
                sim.f[CF].catch_vel.norm()
            );
            if dove {
                down += 1;
            } else {
                up += 1;
            }
        }
    }
    assert!(
        down >= 10 && up >= 10,
        "{down} going down, {up} on his feet"
    );
}

/// He lays out for a ball that comes down a little short of his glove, and some fall: but not
/// for one he has no chance of.
#[test]
fn he_lays_out_for_a_fly_that_he_might_just_miss_but_not_for_a_hopeless_one() {
    let dives = |ahead: f64| {
        (0..20)
            .map(|play| fly_in_front(play, 7.0, ahead, 0.45))
            .filter(|s| !s.out.dives.is_empty())
            .count()
    };
    let near: Vec<usize> = [0.8, 1.0, 1.2].iter().map(|&a| dives(a)).collect();
    assert!(near.iter().sum::<usize>() >= 10, "{near:?} dives in 20");
    assert_eq!(dives(4.0), 0, "4 m short");
}

/// The chance he wants of a ball in the air is the one at which a catch is worth the miss: a
/// single saved and an out made, against a double or a triple (run values, `fly_dive`).
#[test]
fn he_risks_a_dive_at_a_fly_about_where_a_catch_pays_for_a_miss() {
    let (out, single, double, triple) = (-0.27, 0.46, 0.75, 1.03);
    let even = |miss: f64| (miss - single) / ((miss - single) + (single - out));
    assert!((even(double)..even(triple)).contains(&FLY_DIVE_MIN_P));
    // An average man wants to go for any ball his glove gets to in a dive on the run.
    let hands = FielderAttrs::average(CF).hands;
    assert!(glove_within(POCKET, hands, 2.0, REACH) > FLY_DIVE_MIN_P);
}
