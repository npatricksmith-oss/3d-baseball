//! Runners come round a base on a curve and keep their speed (agent-models §6.2, #651).
use super::*;

/// Runner `base` → the next base (0: the batter-runner, everyone else out of the way), two
/// out, a step before the swing out for that base starts, at full speed.
fn before_the_swing(base: u8) -> Sim<'static> {
    let on: &[(AgentId, u8)] = if base == 0 { &[] } else { &[(0x0007, 1)] };
    let mut fx = fixture(on);
    fx.st.outs = 2;
    let fx: &'static Fixture = Box::leak(Box::new(fx));
    let runners = std::iter::once((fx.st.batter, 0)).chain(on.iter().copied());
    let runners = runners.map(|(id, base)| RunnerIn {
        id,
        base,
        speed: 8.2,
        tau_s: bb_agents::running::LEAGUE_TAU_S,
    });
    let inp: &'static LiveInput<'static> = Box::leak(Box::new(input(fx, runners.collect())));
    let st: &'static mut RulesState = Box::leak(Box::new(fx.st.clone()));
    let mut sim = new_sim(inp, st);
    let k = base as usize;
    if k == 1 {
        sim.r[0].out = true;
    }
    let r = &mut sim.r[k];
    r.s = (base + 1) as f64 * BASE_L - round_path().w - 0.05;
    (r.v, r.direction, r.goal) = (8.0, 1.0, base + 1);
    (r.hold_s, r.reading_contact) = (None, false);
    sim
}

/// Plays on until runner `k` is at his base. His speed there, and whether he came to it on
/// his curved path.
fn to_the_bag(sim: &mut Sim, k: usize) -> (f64, bool) {
    let bag = sim.r[k].goal as f64 * BASE_L;
    for _ in 0..240 {
        let path = sim.r[k].round_bag.is_some();
        sim.move_runners();
        world_tick(sim);
        if sim.r[k].s >= bag - 1e-9 {
            return (sim.r[k].v, path);
        }
    }
    panic!("he never got to the bag: s {:.1}", sim.r[k].s);
}

// A liner over the infield into the right-field corner, still inside the infield when the
// runner from first starts his swing. He sees where it is going, swings out, and takes second
// at the speed of his path. Before, he ran straight at the bag and took it at 4.7 m/s.
#[test]
fn a_runner_swings_out_for_a_ball_on_its_way_to_the_outfield() {
    let mut sim = before_the_swing(1);
    let at = Vec3::new(28.0, 34.0, 4.0);
    assert!(m::hypot(at.x, at.y) < INFIELD_BREAK_R, "the premise");
    loose_ball(&mut sim, 1.6, at, Vec3::new(24.0, 24.0, 3.0));
    let (v, path) = to_the_bag(&mut sim, 1);
    assert!(path, "he ran straight at the bag");
    assert!(
        sim.r[1].goal == 3 && v > 6.5,
        "{v:.2} m/s, goal {}",
        sim.r[1].goal
    );
}

// The same runner on a slow grounder at the shortstop runs straight in.
#[test]
fn a_runner_runs_straight_in_on_an_infield_grounder() {
    let mut sim = before_the_swing(1);
    let ss = sim.f[SS].pos;
    let from = ss * 0.6;
    let to = (ss - from) * (18.0 / (ss - from).norm());
    loose_ball(&mut sim, 1.6, Vec3::new(from.x, from.y, 0.04), to);
    for _ in 0..12 {
        sim.move_runners();
        world_tick(&mut sim);
        assert!(sim.r[1].round_bag.is_none(), "he swung out");
    }
}

// The batter-runner takes first at the speed of his path with the ball loose in the corner,
// and slows for the turn with the ball in an outfielder's hands close behind first.
#[test]
fn the_batter_runner_slows_at_first_only_when_he_may_have_to_get_back() {
    let mut deep = before_the_swing(0);
    let corner = Vec3::new(66.0, 74.0, 0.04);
    for f in &mut deep.f {
        f.pos = f.pos * 0.8;
    }
    loose_ball(&mut deep, 2.7, corner, Vec3::new(1.0, 1.0, 0.0));
    let (v, path) = to_the_bag(&mut deep, 0);
    assert!(path && v > 6.5, "ball in the corner: {v:.2} m/s");

    let mut close = before_the_swing(0);
    close.t = 2.7;
    held_at(&mut close, 8, Vec3::new(30.0, 48.0, 0.0));
    close.out.secured.push((2.7, close.f[8].id));
    let (v, path) = to_the_bag(&mut close, 0);
    assert!(path && v < 5.5, "ball held close: {v:.2} m/s");
}
