//! Throws for a tag (agent-models §5.5, "Low for a tag").
use super::*;
use crate::steal::{STEAL_THROW_Z, TAG_DIRT_EXTRA_S, TAG_SWEEP_S_PER_M};

const R: AgentId = 0x0007;
const RF: usize = 8;

/// Runner `R` from base `start` on his way, `short` m before the next base, with the batter on
/// first (a force on `R` from first) or already out.
fn on_his_way<'a>(
    inp: &'a LiveInput<'a>,
    st: &'a mut RulesState,
    short: f64,
    batter_out: bool,
) -> Sim<'a> {
    let mut sim = new_sim(inp, st);
    sim.t = 4.0;
    for r in &mut sim.r {
        if r.start == 0 {
            r.out = batter_out;
        } else {
            let to = r.start + 1;
            (r.goal, r.s, r.v) = (to, to as f64 * BASE_L - short, 7.0);
        }
    }
    sim
}

fn men(fx: &Fixture, start: u8) -> Vec<RunnerIn> {
    let man = |id, base| RunnerIn {
        id,
        base,
        speed: TYPICAL_RUNNER_SPEED,
        tau_s: RUNNER_TAU,
    };
    vec![man(fx.st.batter, 0), man(R, start)]
}

#[test]
fn he_throws_low_only_where_the_runner_must_be_tagged() {
    // From second he is not forced to third with first base empty.
    let fx = fixture(&[(R, 2)]);
    let inp = input(&fx, men(&fx, 2));
    let mut st = fx.st.clone();
    let sim = on_his_way(&inp, &mut st, 8.0, false);
    assert!(sim.tag_play_at(3));
    assert_eq!(sim.bag_aim_z(3), STEAL_THROW_Z);
    // Nobody is near home; first is the batter's, a force.
    assert_eq!(sim.bag_aim_z(4), THROW_CATCH_Z);
    assert_eq!(sim.bag_aim_z(1), FIRST_AIM_Z);
    // From first he is forced to second: the ball goes to the chest.
    let fx = fixture(&[(R, 1)]);
    let inp = input(&fx, men(&fx, 1));
    let mut st = fx.st.clone();
    let sim = on_his_way(&inp, &mut st, 8.0, false);
    assert!(!sim.tag_play_at(2));
    assert_eq!(sim.bag_aim_z(2), THROW_CATCH_Z);
}

#[test]
fn a_runner_who_tagged_up_and_left_must_be_tagged_at_his_base() {
    // The runner from third is 8 m off it after a caught fly, and the ball goes there.
    for left_early in [false, true] {
        let fx = fixture(&[(R, 3)]);
        let inp = input(&fx, men(&fx, 3));
        let mut st = fx.st.clone();
        let mut sim = on_his_way(&inp, &mut st, BASE_L - 8.0, true);
        sim.caught_at = Some(3.0);
        let k = sim.r.iter().position(|r| r.start == 3).unwrap();
        sim.r[k].off_base_at_catch = left_early;
        // Off it at the catch he is out when the base is touched: the ball goes to the chest.
        assert_eq!(sim.tag_play_at(3), !left_early, "left early: {left_early}");
    }
}

#[test]
fn the_throw_comes_in_at_the_height_he_means() {
    // How high the same throw from 45 m passes third base with the runner `short` m away. (Its
    // speed is never quite the one he means, and that moves both alike.)
    let height = |short: f64| {
        let fx = fixture(&[(R, 2)]);
        let mut inp = input(&fx, men(&fx, 2));
        inp.fattrs[RF].arm_sigma = 1e-6;
        let mut st = fx.st.clone();
        let mut sim = on_his_way(&inp, &mut st, short, true);
        let bag = base_pos(3);
        held_at(&mut sim, RF, bag + Vec3::new(27.0, 36.0, 0.0));
        sim.throw_to(RF, bag, 3, 4, false, 1.0);
        let Ball::Thrown { path, .. } = &sim.ball else {
            panic!("no throw")
        };
        let out = |p: Vec3| m::hypot(p.x - bag.x, p.y - bag.y);
        path.knots
            .iter()
            .map(|k| k.s.r)
            .min_by(|a, b| out(*a).total_cmp(&out(*b)))
            .unwrap()
            .z
    };
    let (tag, standing) = (height(8.0), height(0.0));
    let lower = THROW_CATCH_Z - STEAL_THROW_Z;
    assert!(
        (standing - tag - lower).abs() < 0.1,
        "for a tag {tag:.2} m, with no play there {standing:.2} m"
    );
}

#[test]
fn a_low_catch_is_a_quick_tag() {
    let fx = fixture(&[(R, 2)]);
    let inp = input(&fx, men(&fx, 2));
    let mut st = fx.st.clone();
    let mut sim = on_his_way(&inp, &mut st, 1.0, true);
    let k = sim.r.iter().position(|r| r.id == R).unwrap();
    let bag = base_pos(3);
    held_at(&mut sim, 4, bag);
    let mut tag = |z: f64, thrown: bool, short_hop: bool| {
        sim.taken = Some((sim.t, bag + Vec3::Z * z));
        sim.f[4].catch_received_throw = thrown;
        sim.short_hop = short_hop;
        sim.catch_to_tag_s(4, &sim.r[k])
    };
    let (low, chest) = (
        tag(STEAL_THROW_Z, true, false),
        tag(THROW_CATCH_Z, true, false),
    );
    let usual = FielderAttrs::average(4).tag_apply_s;
    // The throw he wants gives him the usual tag; from the chest his glove has 0.8 m more to go.
    assert!(
        (low - usual).abs() < 0.02,
        "{low:.3} s against {usual:.3} s"
    );
    assert!(
        (chest - low - TAG_SWEEP_S_PER_M * (THROW_CATCH_Z - STEAL_THROW_Z)).abs() < 0.02,
        "{low:.3}, {chest:.3}"
    );
    // A short hop he has to pick first.
    assert!((tag(STEAL_THROW_Z, true, true) - low - TAG_DIRT_EXTRA_S).abs() < 1e-9);
    // A ball he fielded himself is no throw to bring down.
    assert_eq!(tag(THROW_CATCH_Z, false, false), usual);
}

#[test]
fn everyone_counts_on_a_longer_tag_after_a_throw() {
    use crate::play::{HOME_TAG_EXTRA_S, THROWN_TAG_EXTRA_S, held_tag_extra_at, tag_extra_at};
    // A man who brings the ball to the bag himself has it in front of him; a throw he takes
    // high, wide or on a short hop. What a tag at home takes longer has that in it.
    for b in 1..=3 {
        assert_eq!(
            (held_tag_extra_at(b), tag_extra_at(b)),
            (0.0, THROWN_TAG_EXTRA_S)
        );
    }
    assert_eq!(
        (held_tag_extra_at(4), tag_extra_at(4)),
        (HOME_TAG_EXTRA_S, HOME_TAG_EXTRA_S)
    );
}
