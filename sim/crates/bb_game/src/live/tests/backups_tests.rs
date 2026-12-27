//! Who backs up a ball hit to the outfield, and the throw after it (agent-models §5.7,
//! "Backups"; #939; docs/calibration/2026-12-26-backups-on-hits.md).
use super::*;

const P: usize = 0;
const FIRST: usize = 2;
const LF: usize = 6;
const CF: usize = 7;
const RF: usize = 8;
const R1: AgentId = 0x0007;
const R2: AgentId = 0x0008;

/// A hit that came down at `down`, in outfielder `by`'s hands at `at`, with the jobs dealt.
/// `on`: the runners on base besides the batter.
fn hit<T>(
    by: usize,
    down: Vec3,
    at: Vec3,
    on: &[(AgentId, u8)],
    then: impl Fn(&mut Sim) -> T,
) -> T {
    let fx = fixture(on);
    let runner = |id, base| RunnerIn {
        id,
        base,
        speed: 8.2,
        tau_s: bb_agents::running::LEAGUE_TAU_S,
    };
    let mut men = vec![runner(fx.st.batter, 0)];
    men.extend(on.iter().map(|&(id, base)| runner(id, base)));
    let inp = input(&fx, men);
    let mut st = fx.st.clone();
    let mut sim = new_sim(&inp, &mut st);
    sim.t = inp.t_contact + 4.0;
    sim.out.facts.push(Input::BallTouched {
        t: sim.t - 2.0,
        what: Touch::Ground {
            x: down.x,
            y: down.y,
        },
    });
    let id = sim.f[by].id;
    sim.out.facts.push(Input::GloveSecured {
        t: sim.t,
        fielder: id,
        x: at.x,
        y: at.y,
    });
    sim.out.secured.push((sim.t, id));
    sim.secured_at = sim.t;
    held_at(&mut sim, by, at);
    then(&mut sim)
}

/// How far past `base` on the line of a throw from `from` a spot is, and how far beside it, m.
fn past(spot: Vec3, from: Vec3, base: u8) -> (f64, f64) {
    let b = base_pos(base);
    let u = Vec3::new(b.x - from.x, b.y - from.y, 0.0).normalized();
    let d = spot - b;
    (d.dot(u), (d - u * d.dot(u)).norm())
}

const SINGLES: [(usize, f64, f64); 3] = [(LF, -32.0, 62.0), (CF, 4.0, 72.0), (RF, 32.0, 62.0)];
const GAPS: [(usize, f64, f64); 4] = [
    (LF, -62.0, 70.0),
    (CF, -40.0, 100.0),
    (CF, 40.0, 100.0),
    (RF, 62.0, 70.0),
];

#[test]
fn the_pitcher_is_behind_second_on_a_single_and_behind_third_on_a_longer_hit() {
    for (by, x, y) in SINGLES {
        let at = Vec3::new(x, y, 0.0);
        hit(by, at * 0.8, at, &[], |sim| {
            assert!(!sim.deep_ball(at));
            assert_eq!(sim.f[P].backs, Some(2), "single to {by}");
            let (far, beside) = past(sim.f[P].target, at, 2);
            assert!((far - BACKUP_M).abs() < 0.1 && beside < 0.1);
            // On a ball to a corner man the other one is on the same line, deeper, and he stays
            // there once the ball is fielded.
            if by != CF {
                let other = LF + RF - by;
                let job = (sim.f[other].backs, sim.f[other].target);
                let (far, beside) = past(job.1, at, 2);
                assert!(job.0 == Some(2) && far > BACKUP_M + 1.0 && beside < 0.1);
                sim.t += 1.0;
                sim.outfielders_come_in();
                assert_eq!((sim.f[other].backs, sim.f[other].target), job);
            }
        });
    }
    for (by, x, y) in GAPS {
        let at = Vec3::new(x, y, 0.0);
        hit(by, at * 0.95, at, &[], |sim| {
            assert!(sim.deep_ball(at));
            assert_eq!(sim.f[P].backs, Some(3), "gap to {by}");
        });
    }
}

#[test]
fn with_a_runner_on_the_pitcher_is_where_the_lead_runner_goes() {
    for (by, x, y) in SINGLES {
        let at = Vec3::new(x, y, 0.0);
        hit(by, at * 0.8, at, &[(R1, 1)], |sim| {
            assert_eq!(sim.f[P].backs, Some(3), "runner on first, hit to {by}");
        });
        hit(by, at * 0.8, at, &[(R2, 2)], |sim| {
            assert_eq!(sim.f[P].backs, Some(4), "runner on second, hit to {by}");
        });
    }
}

#[test]
fn the_left_fielder_comes_behind_third_on_a_ball_to_right_with_a_play_there() {
    let at = Vec3::new(32.0, 62.0, 0.0);
    for on in [[(R1, 1)], [(R2, 2)]] {
        hit(RF, at * 0.8, at, &on, |sim| {
            let him = &sim.f[LF];
            assert_eq!(him.role, Role::Backup);
            let third = base_pos(3);
            assert!((him.target - third).norm() < 18.0, "{:?}", him.target);
            assert!(
                him.target.x < third.x,
                "beyond the bag, not in front of it: {:?}",
                him.target
            );
        });
    }
}

#[test]
fn both_corner_men_go_behind_the_center_fielder_each_on_his_own_side() {
    let at = Vec3::new(2.0, 75.0, 0.0);
    for on in [&[][..], &[(R1, 1)][..], &[(R2, 2)][..]] {
        hit(CF, at * 0.8, at, on, |sim| {
            let u = at.normalized();
            for (i, side) in [(LF, -1.0), (RF, 1.0)] {
                let d = sim.f[i].target - at;
                assert_eq!((sim.f[i].role, sim.f[i].backs), (Role::Backup, None));
                assert!(
                    d.dot(u) >= BEHIND_FIELDER_M - 0.1,
                    "{i} is {:.1} m behind him",
                    d.dot(u)
                );
                assert!(
                    d.dot(Vec3::new(u.y, -u.x, 0.0)) * side > 5.0,
                    "{i} on his side"
                );
            }
        });
    }
}

/// While the ball is loose the man behind goes where he meets it if nobody touches it.
#[test]
fn the_man_behind_goes_to_where_he_meets_a_ball_that_gets_by() {
    let fx = fixture(&[]);
    let inp = input(&fx, vec![]);
    let mut st = fx.st.clone();
    let mut sim = new_sim(&inp, &mut st);
    let u = sim.f[RF].pos.normalized();
    loose_ball(
        &mut sim,
        inp.t_contact + 1.5,
        u * 50.0 + Vec3::new(0.0, 0.0, 0.037),
        u * 24.0,
    );
    for f in sim.f.iter_mut() {
        f.err = [0.0; 4];
    }
    let from = u * 75.0;
    sim.read(CF);
    let meets = sim.f[CF].int_pt;
    assert!(meets.dot(u) > 75.0 + BEHIND_FIELDER_M, "{meets:?}");
    let spot = sim.behind_the_hit(CF, from, false);
    assert!((spot - Vec3::new(meets.x, meets.y, 0.0)).norm() < 1e-9);
    // A ball that stops sooner: behind the man, on the ball's line.
    sim.f[CF].int_pt = u * 76.0;
    let spot = sim.behind_the_hit(CF, from, false);
    assert!(spot.dot(u) >= 75.0 + BEHIND_FIELDER_M - 1e-9 && spot.reject(u).norm() < 1e-9);
}

#[test]
fn after_the_pickup_the_outfielders_come_in_behind_the_bases() {
    let at = Vec3::new(32.0, 62.0, 0.0);
    hit(RF, at * 0.8, at, &[(R1, 1)], |sim| {
        let was = sim.f[CF].target;
        assert!(was.norm() > at.norm(), "behind the right fielder");
        sim.outfielders_come_in();
        assert_eq!(sim.f[CF].target, was, "he has not seen it fielded yet");
        sim.t += sim.f[CF].a.reaction + DT;
        sim.outfielders_come_in();
        let spot = sim.f[CF].target;
        assert!(
            spot.y > base_pos(2).y + 10.0 && spot.x.abs() < 1.0,
            "behind second: {spot:?}"
        );
        assert_eq!(
            sim.f[RF].role,
            Role::Chase,
            "the man with the ball keeps his own job"
        );
        // Nobody left on the bases: nobody hurries in.
        for r in sim.r.iter_mut() {
            r.out = true;
        }
        sim.f[CF].target = was;
        sim.outfielders_come_in();
        assert_eq!(sim.f[CF].target, was);
    });
}

#[test]
fn the_first_baseman_goes_with_a_batter_who_goes_for_second() {
    let at = Vec3::new(-62.0, 70.0, 0.0);
    hit(LF, at * 0.95, at, &[], |sim| {
        let set = |sim: &mut Sim, s: f64, direction: f64| {
            (sim.r[0].s, sim.r[0].v, sim.r[0].direction) = (s, 7.5, direction);
            sim.first_baseman_trails();
        };
        assert_eq!(sim.f[FIRST].role, Role::Cover(1));
        set(sim, 0.8 * BASE_L, 1.0);
        assert_eq!(
            sim.f[FIRST].target,
            base_pos(1),
            "the batter is not at first yet"
        );
        set(sim, 1.4 * BASE_L, 1.0);
        let (far, beside) = past(sim.f[FIRST].target, at, 2);
        assert!(
            (far - BACKUP_M).abs() < 0.1 && beside < 0.1,
            "behind second"
        );
        assert_eq!(
            sim.f[FIRST].role,
            Role::Cover(1),
            "first is still his to go back to"
        );
        set(sim, 1.4 * BASE_L, -1.0);
        assert_eq!(sim.f[FIRST].target, base_pos(1), "the batter turned back");
    });
}

#[test]
fn the_left_fielder_leaves_third_for_the_line_of_a_throw_to_second() {
    let at = Vec3::new(32.0, 62.0, 0.0);
    for on in [[(R1, 1)], [(R2, 2)]] {
        hit(RF, at * 0.8, at, &on, |sim| {
            let him = Vec3::new(-34.0, 32.0, 0.0);
            sim.f[LF].pos = him;
            let third = sim.f[LF].target;
            for base in [3, 4] {
                sim.left_fielder_leaves_third(at, base);
                assert_eq!(sim.f[LF].target, third, "a throw to {base}");
            }
            sim.left_fielder_leaves_third(at, 2);
            assert_eq!(sim.f[LF].backs, Some(2));
            let (far, beside) = past(sim.f[LF].target, at, 2);
            assert!(
                far > 17.0 && beside < 0.1,
                "{far:.1} m past, {beside:.1} m beside"
            );
            // The shortest way: straight across to the line.
            assert!((far - past(him, at, 2).0).abs() < 0.1);
        });
    }
    // A ball to the center fielder: he is behind that man, not behind third.
    let at = Vec3::new(-2.0, 75.0, 0.0);
    hit(CF, at * 0.8, at, &[(R2, 2)], |sim| {
        let was = sim.f[LF].target;
        sim.left_fielder_leaves_third(at, 2);
        assert_eq!(sim.f[LF].target, was);
    });
}

/// The right fielder has dropped a ball that now lies still, and the center fielder runs at it. He
/// is 2.7 m from it and a little off its line. The right fielder, farther away, leaves it to him
/// (game 1000003099, play 54: each of the two left it to the other for 35 s).
#[test]
fn a_ball_at_rest_stays_with_the_man_who_is_almost_there() {
    let fx = fixture(&[]);
    let inp = input(&fx, vec![]);
    let mut st = fx.st.clone();
    let mut sim = new_sim(&inp, &mut st);
    let ball = Vec3::new(26.9, 62.66, 0.037);
    let t = inp.t_contact + 6.0;
    sim.out.first_handling = Some((t - 2.0, sim.f[RF].id));
    loose_ball(&mut sim, t, ball, Vec3::ZERO);
    for f in sim.f.iter_mut() {
        f.err = [0.0; 4];
        f.role = Role::Cover(1);
        f.vel = Vec3::ZERO;
    }
    let cf = &mut sim.f[CF];
    (cf.pos, cf.vel) = (Vec3::new(27.47, 65.35, 0.0), Vec3::new(-0.93, -4.35, 0.0));
    cf.role = Role::Chase;
    (sim.f[RF].pos, sim.f[RF].role) = (Vec3::new(23.96, 66.6, 0.0), Role::Backup);
    sim.ball_since = t;
    sim.publish();
    sim.t = t + 0.35;
    for f in sim.f.iter_mut() {
        f.read_at = t;
    }
    sim.near_men_look_again();
    assert_eq!(sim.f[RF].role, Role::Backup);
}

/// A throw to second has got by the second baseman, who goes after it, and rolls at the
/// shortstop behind him. He had left it to the man at the base; now he looks again.
#[test]
fn the_man_behind_second_takes_a_throw_that_gets_by() {
    const SECOND: usize = 3;
    const SHORT: usize = 5;
    let fx = fixture(&[(R1, 1)]);
    let inp = input(&fx, vec![]);
    let set = |sim: &mut Sim, handled: bool| {
        let second = base_pos(2);
        let u = Vec3::new(-0.8, -0.6, 0.0);
        let t = inp.t_contact + 6.0;
        sim.out.first_handling = handled.then_some((t - 2.0, sim.f[RF].id));
        loose_ball(
            sim,
            t,
            second + u * 3.0 + Vec3::new(0.0, 0.0, 0.037),
            u * 9.0,
        );
        for f in sim.f.iter_mut() {
            f.err = [0.0; 4];
            f.role = Role::Cover(1);
            f.vel = Vec3::ZERO;
        }
        (sim.f[SECOND].pos, sim.f[SECOND].role) = (second, Role::Chase);
        (sim.f[SHORT].pos, sim.f[SHORT].role) = (second + u * 13.0, Role::Backup);
        sim.ball_since = t;
        sim.publish();
        sim.t = t + 0.35;
        for f in sim.f.iter_mut() {
            f.read_at = t;
        }
    };
    let mut st = fx.st.clone();
    let mut sim = new_sim(&inp, &mut st);
    set(&mut sim, true);
    sim.near_men_look_again();
    assert_eq!(sim.f[SHORT].role, Role::Chase);
    assert_eq!(
        sim.f[2].role,
        Role::Cover(1),
        "a man on another base stays there"
    );
    // On the batted ball itself nothing changes: the calls decide that.
    let mut st = fx.st.clone();
    let mut sim = new_sim(&inp, &mut st);
    set(&mut sim, false);
    sim.near_men_look_again();
    assert_eq!(sim.f[SHORT].role, Role::Backup);
    // The second baseman is as near to it as he is: it stays the second baseman's.
    let mut st = fx.st.clone();
    let mut sim = new_sim(&inp, &mut st);
    set(&mut sim, true);
    sim.f[SECOND].pos = sim.f[SHORT].pos + Vec3::new(0.6, -0.8, 0.0);
    sim.near_men_look_again();
    assert_eq!(sim.f[SHORT].role, Role::Backup);
}
