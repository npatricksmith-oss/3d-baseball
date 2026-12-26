//! The first baseman and throws that are not on the mark (agent-models §5.8, #908).
use super::*;

// Throws to a man on first for a force (agent-models §5.8, #908). The ball leaves 36 m away
// at 36 m/s and passes `side` m wide of the bag, `z` m up there (a throw that would be below
// the ground there comes in on a hop). `errs`: how he misreads it.
struct AtFirst {
    out: bool,
    held: bool,
    most_off: f64,
    hopped: bool,
    others: Vec<Role>,
    /// He missed it and it is everybody's ball.
    loose: bool,
}

fn throw_at_first(side: f64, z: f64, errs: [f64; 4], hands: f64, play: u32) -> AtFirst {
    let fx = fixture(&[]);
    let runners = vec![RunnerIn {
        id: fx.st.batter,
        base: 0,
        speed: 8.2,
        tau_s: bb_agents::running::LEAGUE_TAU_S,
    }];
    let inp = LiveInput {
        play,
        ..input(&fx, runners)
    };
    let mut st = fx.st.clone();
    let mut sim = new_sim(&inp, &mut st);
    sim.t = 2.0;
    sim.emit(Input::BallTouched {
        t: 1.0,
        what: Touch::Ground { x: -5.0, y: 30.0 },
    });
    let bag = base_pos(1);
    (
        sim.f[2].pos,
        sim.f[2].target,
        sim.f[2].role,
        sim.f[2].a.hands,
    ) = (bag, bag, Role::Cover(1), hands);
    let from = bag - Vec3::new(36.0, 0.0, 0.0);
    let line = bag + Vec3::new(0.0, side, 0.0) - from;
    // The angle that puts it `z` up at the bag: the flatter one, by halving.
    let height = |el: f64| {
        let path = fly_throw(
            &fx.env,
            throw_state(from + Vec3::Z * THROW_RELEASE_Z, line, 36.0, el),
            0.0,
            3.0,
        );
        let at = path
            .knots
            .iter()
            .find(|k| k.s.r.x >= bag.x)
            .unwrap_or_else(|| path.last());
        at.s.r.z - (bag.x - at.s.r.x).max(0.0) * 0.1
    };
    let (mut lo, mut hi) = (-0.12, 0.25);
    for _ in 0..40 {
        let mid = 0.5 * (lo + hi);
        if height(mid) < z { lo = mid } else { hi = mid }
    }
    sim.launch_throw(
        throw_state(from + Vec3::Z * THROW_RELEASE_Z, line, 36.0, lo),
        bag,
        1,
        2,
        false,
    );
    if let Ball::Thrown { read_err, .. } = &mut sim.ball {
        *read_err = errs;
    }
    let (mut most_off, mut hopped) = (0.0_f64, false);
    let mut others = Vec::new();
    for _ in 0..300 {
        sim.update_thrown();
        if sim.hop.is_some() && !hopped {
            hopped = true;
            others = sim.f.iter().map(|f| f.role).collect();
        }
        sim.try_captures();
        most_off = most_off.max((sim.f[2].pos - bag).norm());
        if matches!(sim.ball, Ball::Held { .. }) {
            sim.holder_act();
            let out = sim.out.facts.iter().any(|f| matches!(f, Input::BaseTouched { t, base: 1, holding_ball: true, .. } if *t == sim.t));
            return AtFirst {
                out,
                held: true,
                most_off,
                hopped,
                others,
                loose: false,
            };
        }
        let gone = sim.hop.is_none() && matches!(sim.ball, Ball::Free { .. });
        if gone || sim.ball_at(sim.t).0.x > bag.x + 3.0 {
            return AtFirst {
                out: false,
                held: false,
                most_off,
                hopped,
                others,
                loose: gone,
            };
        }
        sim.move_fielders();
        sim.t += DT;
    }
    panic!("the throw never got to first");
}

#[test]
fn a_throw_in_the_dirt_is_taken_on_the_hop_with_a_foot_on_the_bag() {
    for z in [-0.3, -0.4, -0.5] {
        let x = throw_at_first(0.5, z, [0.0; 4], 1e-9, 3);
        assert!(
            x.hopped && x.held && x.out && x.most_off < BAG_TOUCH_M,
            "aimed {z} m: hop {}, held {}, out {}, {:.2} m off",
            x.hopped,
            x.held,
            x.out,
            x.most_off
        );
        // Nobody else runs in on a ball that is on its way to him.
        assert!(!x.others.contains(&Role::Chase), "{:?}", x.others);
    }
}

#[test]
fn a_throw_in_the_dirt_that_he_misses_is_a_loose_ball() {
    let x = throw_at_first(0.5, -0.4, [0.0; 4], 10.0, 3);
    assert!(x.hopped && !x.held && x.loose);
}

#[test]
fn he_jumps_for_a_high_throw_but_not_for_one_over_his_reach() {
    assert!(
        throw_at_first(0.0, 2.6, [0.0; 4], 1e-9, 3).held,
        "2.6 m up: off his feet he has it"
    );
    assert!(
        !throw_at_first(0.0, 3.3, [0.0; 4], 1e-9, 3).held,
        "3.3 m up: over him"
    );
}

// His eyes are poor at how far off a ball is, and good at how far to the side it goes.
#[test]
fn doubt_about_how_far_off_the_ball_is_does_not_take_him_off_the_bag() {
    for deep in [-2.5, -1.0, 1.0, 2.5] {
        for side in [0.0, 1.2] {
            let x = throw_at_first(side, 1.2, [deep, 0.0, deep, 0.0], 1e-9, 3);
            assert!(
                x.out && x.most_off < BAG_TOUCH_M,
                "misread {deep}, {side} m wide: out {}, {:.2} m off",
                x.out,
                x.most_off
            );
        }
    }
}

// MLB receivers drop at most one good throw in 400 (glove-muffs note §3.3). One he meets out
// in front at a full stretch is no harder than one he lets come to him.
#[test]
fn a_good_throw_met_at_full_stretch_is_hardly_ever_dropped() {
    let n = 1500;
    let hands = FielderAttrs::average(2).hands;
    let dropped = (0..n)
        .filter(|&play| !throw_at_first(0.3, 1.2, [0.0; 4], hands, play).held)
        .count();
    assert!(
        dropped as f64 / (n as f64) < 0.01,
        "{dropped} of {n} dropped"
    );
}
