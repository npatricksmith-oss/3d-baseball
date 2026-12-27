//! How men take balls on the ground (agent-models §5.4, "The hop" and "The pickup";
//! docs/calibration/2026-12-26-fielding-techniques.md).
use super::*;

const SHORT: usize = 5;

fn batter(fx: &Fixture) -> RunnerIn {
    RunnerIn {
        id: fx.st.batter,
        base: 0,
        speed: 8.2,
        tau_s: bb_agents::running::LEAGUE_TAU_S,
    }
}

/// The first take of each of `n` ground balls hit from the plate toward `to` at `speed`.
fn first_takes(runners: &[u8], to: Vec3, speed: f64, down: f64, n: u32) -> Vec<read_trace::Cap> {
    let on: Vec<(AgentId, u8)> = runners
        .iter()
        .map(|&b| (0x20 + AgentId::from(b), b))
        .collect();
    let fx = fixture(&on);
    read_trace::ON.with(|x| x.set(true));
    let takes = (0..n)
        .filter_map(|play| {
            let mut all = vec![batter(&fx)];
            all.extend(on.iter().map(|&(id, base)| RunnerIn {
                id,
                base,
                ..batter(&fx)
            }));
            let mut inp = input(&fx, all);
            inp.fattrs = core::array::from_fn(FielderAttrs::average);
            inp.play = play;
            inp.ball = BallState {
                r: Vec3::new(0.0, 0.5, 0.8),
                v: to.normalized() * speed + Vec3::new(0.0, 0.0, down),
                w: Vec3::ZERO,
            };
            read_trace::take_caps();
            simulate_live(&inp, &mut fx.st.clone());
            read_trace::take_caps().into_iter().find(|c| !c.thrown)
        })
        .collect();
    read_trace::ON.with(|x| x.set(false));
    takes
}

fn middle(mut x: Vec<f64>) -> f64 {
    x.sort_by(f64::total_cmp);
    x[x.len() / 2]
}

#[test]
fn an_infielder_meets_a_ground_ball_in_front_of_him() {
    let at_short = home_positions()[SHORT];
    let takes = first_takes(&[], at_short, 32.0, -4.0, 40);
    let front: Vec<f64> = takes
        .iter()
        .filter(|c| c.i == SHORT && !c.extending)
        .map(|c| (c.pos - c.ball).dot((c.ball_v - c.vel).normalized()))
        .collect();
    assert!(front.len() >= 30, "{} balls to the shortstop", front.len());
    let front = middle(front);
    assert!((0.2..=0.8).contains(&front), "{front:.2} m in front of him");
}

/// A ball on its way to the shortstop after a hop that was not true, `age` s after it.
fn after_a_bad_hop(age: f64) -> f64 {
    let fx = fixture(&[]);
    let inp = input(&fx, vec![batter(&fx)]);
    let mut st = fx.st.clone();
    let mut sim = new_sim(&inp, &mut st);
    sim.f[SHORT].a.hands = FielderAttrs::average(SHORT).hands;
    let ball = BallState {
        r: Vec3::new(-8.0, 30.0, 0.3),
        v: Vec3::new(-3.0, 17.0, -4.0),
        w: Vec3::ZERO,
    };
    let path = batted_path(&fx.env, &fx.field, ball, 1.0, |_, _| (0.0, 0.04));
    sim.t = path.bounces[0].0 + age;
    sim.ball = Ball::Free {
        path,
        next_touch: 1,
        next_wall: 0,
        settled_sent: false,
    };
    let [level, up] = sim.bad_hop(SHORT);
    m::hypot(level, up)
}

#[test]
fn the_hop_in_between_is_the_hard_one() {
    let (short, between, long) = (
        after_a_bad_hop(0.02),
        after_a_bad_hop(0.14),
        after_a_bad_hop(0.45),
    );
    assert!(
        short < 0.4 * between,
        "short hop {short:.3} m, in between {between:.3} m"
    );
    assert!(
        long < 0.2 * between,
        "long hop {long:.3} m, in between {between:.3} m"
    );
}

/// How fast a ball goes on that got by the glove of a shortstop standing still, `side` m from
/// his middle and `z` m up.
fn goes_on(side: f64, z: f64, missed: bool) -> f64 {
    let fx = fixture(&[]);
    let inp = input(&fx, vec![batter(&fx)]);
    let mut st = fx.st.clone();
    let mut sim = new_sim(&inp, &mut st);
    sim.t = 2.0;
    let me = Vec3::new(-10.0, 42.0, 0.0);
    (sim.f[SHORT].pos, sim.f[SHORT].vel) = (me, Vec3::ZERO);
    sim.f[SHORT].blocked_until = if missed { 2.2 } else { 0.0 };
    let ball = BallState {
        r: me + Vec3::new(side, -0.1, z),
        v: Vec3::new(0.0, 18.0, 1.0),
        w: Vec3::ZERO,
    };
    sim.set_free(ball);
    sim.body_stops();
    sim.ball_at(sim.t).1.norm()
}

#[test]
fn a_ball_that_gets_by_the_glove_hits_the_man_behind_it() {
    assert!(goes_on(0.1, 0.6, true) < 4.0, "it drops in front of him");
    assert!(goes_on(0.5, 0.6, true) > 15.0, "beside him it goes on");
    assert!(
        goes_on(0.0, 0.05, true) > 15.0,
        "between his legs it goes on"
    );
    assert!(
        goes_on(0.1, 0.6, false) > 15.0,
        "he has not tried for it yet"
    );
}

/// Whether a third baseman at a dying ball moving at `ball` m/s uses his bare hand, when he
/// runs at `speed` and the batter has gone `gone` m.
fn bare(ball: f64, speed: f64, gone: f64) -> bool {
    bare_at(Vec3::new(-10.0, 14.0, 0.0), ball, speed, gone, None)
}

/// The same with him and the ball at `me`, and with a runner from first who has gone `from_first`
/// m toward second.
fn bare_at(me: Vec3, ball: f64, speed: f64, gone: f64, from_first: Option<f64>) -> bool {
    let on: Vec<(AgentId, u8)> = from_first.iter().map(|_| (0x21, 1)).collect();
    let fx = fixture(&on);
    let mut all = vec![batter(&fx)];
    all.extend(on.iter().map(|&(id, base)| RunnerIn {
        id,
        base,
        ..batter(&fx)
    }));
    let inp = input(&fx, all);
    let mut st = fx.st.clone();
    let mut sim = new_sim(&inp, &mut st);
    sim.start_runners();
    sim.t = 3.0;
    sim.set_free(BallState {
        r: me + Vec3::new(0.0, 0.0, 0.037),
        v: Vec3::new(-0.7, 0.7, 0.0) * ball,
        w: Vec3::ZERO,
    });
    sim.t += 0.05;
    (sim.f[4].pos, sim.f[4].vel) = (me, Vec3::new(0.7, -0.7, 0.0) * speed);
    (sim.r[0].s, sim.r[0].v) = (gone, 8.0);
    if let Some(way) = from_first {
        (sim.r[1].s, sim.r[1].v) = (BASE_L + way, 8.0);
    }
    sim.pickup(4).0
}

#[test]
fn the_bare_hand_is_for_a_dying_ball_with_no_time_left() {
    assert!(bare(3.0, 5.0, 14.0), "a slow roller and a fast runner");
    assert!(
        !bare(3.0, 5.0, 2.0),
        "the runner is far away: with the glove"
    );
    assert!(!bare(15.0, 5.0, 14.0), "a hard ball: with the glove");
    assert!(!bare(3.0, 1.0, 14.0), "he is there in time: with the glove");
}

#[test]
fn with_no_out_left_to_get_he_uses_his_glove() {
    assert!(!bare(3.0, 5.0, BASE_L - 1.0), "the batter is almost there");
    assert!(!bare(3.0, 5.0, BASE_L + 5.0), "the batter is past first");
}

#[test]
fn a_ball_that_he_makes_foul_he_picks_up_with_his_glove() {
    let hurries = |x: f64| bare_at(Vec3::new(x, 12.0, 0.0), 3.0, 5.0, 14.0, None);
    assert!(hurries(-11.0), "in fair ground");
    assert!(!hurries(-12.5), "outside the line");
}

#[test]
fn with_a_sure_out_at_first_he_does_not_hurry_for_second() {
    let me = Vec3::new(-10.0, 14.0, 0.0);
    assert!(!bare_at(me, 3.0, 5.0, 4.0, Some(20.0)));
}

#[test]
fn an_outfielder_with_time_in_hand_comes_in_under_control() {
    let speed = |safe: bool| {
        NO_CONTROL.with(|x| x.set(!safe));
        let takes = first_takes(&[], Vec3::new(2.0, 80.0, 0.0), 36.0, 8.0, 40);
        NO_CONTROL.with(|x| x.set(false));
        let own = takes.iter().filter(|c| c.i == CF && !c.in_air);
        middle(own.map(|c| c.vel.norm()).collect())
    };
    let (safe, flat_out) = (speed(true), speed(false));
    assert!(
        safe < flat_out - 0.7,
        "{safe:.1} m/s, flat out {flat_out:.1} m/s"
    );
}

#[test]
fn a_runner_near_the_base_leaves_an_outfielder_no_time() {
    let fx = fixture(&[]);
    let inp = input(&fx, vec![batter(&fx)]);
    let mut st = fx.st.clone();
    let mut sim = new_sim(&inp, &mut st);
    sim.start_runners();
    sim.t = 3.0;
    let mut time_for = |gone: f64, v: f64| {
        (sim.r[0].s, sim.r[0].v) = (gone, v);
        sim.safe_deadline(CF, &sim.f[CF], 2) - sim.t
    };
    let (holds, goes) = (time_for(BASE_L, 2.0), time_for(BASE_L + 12.0, 8.0));
    assert!(
        holds > goes + 1.0,
        "holding {holds:.1} s, going {goes:.1} s"
    );
    assert!(goes < 1.0, "{goes:.1} s");
}
