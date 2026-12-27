//! Throws that leave the field, and the plays around them (rules-spec §7.2).
use super::super::*;
use super::*;

const SS: usize = 5;

/// The shortstop has fielded a grounder and let go a throw that is on the ground now, `short`
/// metres before the dugout on the first-base side, going into it. Rising from there it goes
/// over the front of the dugout and comes down some time later.
fn hopping_into_the_dugout<'a>(sim: &mut Sim<'a>, short: f64) {
    let ss = sim.f[SS].id;
    sim.emit(Input::BallReleasedFromGlove {
        t: 2.0,
        fielder: ss,
        kind: ReleaseKind::Throw,
        infielder: true,
    });
    // `s` = 15 m along the first-base line, in the dugout's opening.
    let (along, out) = (
        Vec3::new(1.0, 1.0, 0.0).normalized(),
        Vec3::new(1.0, -1.0, 0.0).normalized(),
    );
    let c = sim.inp.field.foul_clear_m - short;
    let mut at = along * 15.0 + out * c;
    at.z = sim.inp.env.ball.radius;
    sim.set_free(BallState {
        r: at,
        v: out * 10.0 + Vec3::new(0.0, 0.0, -5.0),
        w: Vec3::ZERO,
    });
}

/// A throw is dead as it goes into the dugout, also when it got there on a hop (rules-spec
/// §7.2): not when it comes down inside.
#[test]
fn a_throw_that_hops_into_the_dugout_is_dead_as_it_goes_in() {
    let fx = fixture(&[(2, 1)]);
    for short in [0.3, 0.6, 1.2] {
        let mut sim = fielded_by_ss(&fx);
        hopping_into_the_dugout(&mut sim, short);
        let Ball::Free { path, .. } = &sim.ball else {
            panic!("a loose ball");
        };
        let (gone, at) = left_the_field(path, sim.inp.field, sim.inp.env.ball.radius)
            .expect("the throw leaves the field");
        let down = path.t_end();
        assert!(down > gone + 5.0 * DT, "in at {gone:.3}, down at {down:.3}");
        while !sim.done && sim.t < down + 1.0 {
            sim.t += DT;
            sim.ball_facts();
        }
        assert!(
            sim.t < gone + DT + 1e-9,
            "in at {gone:.3}, dead at {:.3}, down at {down:.3}",
            sim.t
        );
        let fact = sim.out.facts.iter().find_map(|f| match *f {
            Input::BallTouched {
                t,
                what: Touch::OutOfPlay { x, y, .. },
            } => Some((t, x, y)),
            _ => None,
        });
        let (t, x, y) = fact.expect("an out-of-play fact");
        assert!((t - gone).abs() < 1e-9 && m::hypot(x - at.x, y - at.y) < 1e-9);
    }
}

/// Each contact of the ball with the ground, on every path of a play, has its own luck: after
/// a ball that met walls, the next path starts past every key that this one used.
#[test]
fn no_two_bounces_share_a_key_after_a_wall() {
    let fx = fixture(&[]);
    let inp = input(&fx, vec![]);
    let mut st = fx.st.clone();
    let mut sim = new_sim(&inp, &mut st);
    let mut walled = 0;
    for i in 0..40 {
        // From behind the plate, low and hard at the backstop and the walls beside it.
        let turn = -0.9 + 0.045 * i as f64;
        let start = BallState {
            r: Vec3::new(0.0, -14.0, 1.0),
            v: Vec3::new(18.0 * m::sin(turn), -18.0 * m::cos(turn), 0.0),
            w: Vec3::ZERO,
        };
        let mut last = 0;
        let (seed, play, k0) = (inp.seed, inp.play, sim.bounce_k);
        let path = batted_path(inp.env, inp.field, start, sim.t, |k, surf| {
            last = k;
            let mut r = rng(seed, play, 0x0200, Purpose::SurfaceBounce, k0 + k);
            (
                surf.roughness * r.truncated_normal(4.0),
                surf.roughness * r.truncated_normal(4.0),
            )
        });
        sim.set_free(start);
        assert!(
            sim.bounce_k > k0 + last,
            "the next path starts at key {}, this one used {}",
            sim.bounce_k,
            k0 + last
        );
        walled += usize::from(path.walls.len() > 1);
    }
    assert!(walled > 0, "no ball met two walls");
}

/// The shortstop runs to second with the ball for the force, and the runner beats him: the
/// rules hear of the try, so a wild throw after it counts from the time of the throw.
#[test]
fn a_carry_that_comes_too_late_is_a_play() {
    let fx = fixture(&[(2, 1)]);
    for (short, late) in [(3.0, false), (-0.2, true)] {
        let mut sim = fielded_by_ss(&fx);
        let r1 = sim.r.iter().position(|r| r.start == 1).unwrap();
        let id = sim.r[r1].id;
        sim.emit(Input::BaseLeft {
            t: 1.0,
            agent: id,
            base: 1,
        });
        sim.r[r1].s = 2.0 * BASE_L - short;
        if late {
            sim.emit(Input::BaseTouched {
                t: 1.95,
                agent: id,
                base: 2,
                holding_ball: false,
            });
        }
        let fd = &mut sim.f[SS];
        (fd.pos, fd.target, fd.vel) = (base_pos(2), base_pos(2), Vec3::ZERO);
        (fd.carry_to, fd.up_at) = (Some(2), 1.5);
        sim.secured_at = 1.5;
        sim.holder_act();
        let out = sim
            .out
            .events
            .iter()
            .any(|e| matches!(e, Event::RunnerOut { .. }));
        let bb_rules::PlayState::Live(lp) = &sim.st.play else {
            panic!("a live play");
        };
        assert_eq!((out, lp.tried), (!late, late), "{short} m short of second");
    }
}

/// A holder's set-up takes the same number of ticks whenever the play began.
#[test]
fn a_set_up_ends_on_the_same_tick_at_any_time() {
    let ticks = |origin: f64| {
        let mut t = origin;
        let mut n = 0;
        while !is_up(t - origin, 0.8) {
            t += DT;
            n += 1;
        }
        n
    };
    for k in 0..200 {
        assert_eq!(ticks(0.05 * k as f64), 48, "from {:.2} s", 0.05 * k as f64);
    }
}
