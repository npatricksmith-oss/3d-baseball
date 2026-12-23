//! A runner freezes on a line drive an infielder may catch (agent-models §6.3, "He freezes on
//! a line drive"; owner, #490).
use super::*;

const RUNNER: AgentId = 0x0007;

fn runners(batter: AgentId, base: u8) -> Vec<RunnerIn> {
    let one = |id, base| RunnerIn {
        id,
        base,
        speed: TYPICAL_RUNNER_SPEED,
        tau_s: RUNNER_TAU,
    };
    vec![one(batter, 0), one(RUNNER, base)]
}

/// A ball off the bat at `mps` and `up_deg`, straight at `toward`.
fn hit(mps: f64, up_deg: f64, toward: Vec3) -> BallState {
    let (d, up) = (toward.normalized(), up_deg.to_radians());
    BallState {
        r: Vec3::new(0.0, 0.6, 0.9),
        v: Vec3::new(d.x * up.cos(), d.y * up.cos(), up.sin()) * mps,
        w: Vec3::ZERO,
    }
}

/// Every projection has the same catch, `score` likely, `wait` s from now at `at`.
fn read(sim: &Sim, score: f64, wait: f64, at: Vec3) -> [Option<CatchRead>; 8] {
    [Some(CatchRead {
        score,
        t: sim.t + wait,
        at,
    }); 8]
}

#[test]
fn he_holds_his_ground_on_a_liner_in_doubt_from_first_and_third() {
    let second_baseman = Vec3::new(8.0, 43.0, 0.0);
    for base in 1..=3 {
        let fx = fixture(&[(RUNNER, base)]);
        let inp = input(&fx, runners(fx.st.batter, base));
        let mut st = fx.st.clone();
        let mut sim = new_sim(&inp, &mut st);
        sim.start_runners();
        let planted = sim.r[1].s + sim.r[1].v * sim.r[1].v / (2.0 * sim.stop_rate(1));
        let doubt = read(&sim, 0.45, 0.9, second_baseman);
        sim.r[1].liner = true;
        assert_eq!(sim.freezes(1, &doubt), base != 2, "base {base}");
        sim.set_catch_hold(1, &doubt);
        if base != 2 {
            assert!((sim.r[1].hold_s.unwrap() - planted).abs() < 1e-9);
            assert!(!sim.r[1].tag_up);
        }
        // A fly, a catch he is sure of, or a ball only an outfielder can take: no freeze.
        sim.r[1].liner = false;
        assert!(!sim.freezes(1, &doubt));
        sim.r[1].liner = true;
        assert!(!sim.freezes(1, &read(&sim, 0.95, 0.9, second_baseman)));
        assert!(!sim.freezes(1, &read(&sim, 0.45, 2.5, Vec3::new(10.0, 80.0, 0.0))));
    }
}

#[test]
fn he_tells_a_liner_from_a_fly_by_how_it_left_the_bat() {
    for (up_deg, liner) in [
        (6.0, true),
        (15.0, true),
        (22.0, true),
        (30.0, false),
        (45.0, false),
    ] {
        let fx = fixture(&[(RUNNER, 1)]);
        let inp = LiveInput {
            ball: hit(38.0, up_deg, Vec3::new(0.1, 1.0, 0.0)),
            ..input(&fx, runners(fx.st.batter, 1))
        };
        let mut st = fx.st.clone();
        let mut sim = new_sim(&inp, &mut st);
        sim.t = inp.t_contact + RUNNER_CONTACT_REACT_S;
        let look = sim.ball_look_from(sim.runner_pos(&sim.r[1]), [0.0; 4]);
        let read = look.left_the_bat_rad();
        assert_eq!(
            read <= LINER_MAX_RAD,
            liner,
            "{up_deg}° read as {:.1}°",
            read.to_degrees()
        );
    }
}

/// The ball clears the infield: he sees that, and a reaction later he goes.
#[test]
fn he_leaves_the_freeze_a_reaction_after_he_sees_how_it_ends() {
    let fx = fixture(&[(RUNNER, 1)]);
    let inp = LiveInput {
        ball: hit(44.0, 14.0, Vec3::new(-0.45, 1.0, 0.0)),
        ..input(&fx, runners(fx.st.batter, 1))
    };
    let mut st = fx.st.clone();
    let mut sim = new_sim(&inp, &mut st);
    sim.start_runners();
    sim.t = inp.t_contact + 0.9;
    let r = &mut sim.r[1];
    (r.reading_contact, r.shuffling, r.v) = (false, false, 0.0);
    (r.liner, r.frozen, r.hold_s, r.goal) = (true, true, Some(r.s), 2);
    sim.fly_relook(1, 0);
    assert!(
        sim.r[1].thawing && sim.r[1].hold_s.is_some(),
        "he has only just seen it"
    );
    let (next, n) = sim.r[1].fly_look.unwrap();
    assert!((next - sim.t - RUNNER_CONTACT_REACT_S).abs() < 1e-9 && n == 1);
    sim.t = next;
    sim.fly_relook(1, n);
    assert!(!sim.r[1].frozen && !sim.r[1].thawing);
    assert!(sim.r[1].hold_s.is_none() && sim.r[1].goal >= 2, "he goes");
}

/// Line drives over and between the infielders, as the runner on `base` first sees each of them.
fn first_looks(base: u8, mut see: impl FnMut(&mut Sim, ContactLook)) {
    let fx = fixture(&[(RUNNER, base)]);
    for side in -8..=8 {
        for up_deg in [6.0, 8.0, 10.0, 12.0, 14.0, 16.0, 18.0] {
            let inp = LiveInput {
                ball: hit(42.0, up_deg, Vec3::new(f64::from(side) * 0.11, 1.0, 0.0)),
                ..input(&fx, runners(fx.st.batter, base))
            };
            let mut st = fx.st.clone();
            let mut sim = new_sim(&inp, &mut st);
            sim.start_runners();
            sim.t = inp.t_contact + RUNNER_CONTACT_REACT_S;
            let look = sim.ball_look_from(sim.runner_pos(&sim.r[1]), [0.0; 4]);
            sim.r[1].reading_contact = false;
            see(&mut sim, look);
        }
    }
}

/// A liner more likely than not to get by the infielder is still one he may catch, so nobody
/// breaks for the next base on it: from second he goes back, from first and third he freezes.
#[test]
fn he_does_not_break_on_a_liner_an_infielder_may_catch() {
    for base in 1..=3 {
        let (mut unlikely, mut gone) = (0, 0);
        first_looks(base, |sim, look| {
            sim.read_contact(1, look);
            let paths = sim.runner_catch_paths(look);
            if !sim.infielder_may_catch_liner(1, &paths) {
                gone += u32::from(
                    sim.r[1].goal > base && sim.r[1].hold_s.is_none() && !sim.r[1].tag_up,
                );
                return;
            }
            unlikely += u32::from(Sim::catch_score(&paths) <= 1.0 - RUNNER_CATCH_CONFIDENCE);
            let r = &sim.r[1];
            assert!(
                r.hold_s.is_some() || r.tag_up,
                "from {base} he goes on a ball that may be caught"
            );
            if base == 2 {
                assert!(!r.frozen, "from second he goes back");
            }
        });
        assert!(unlikely > 0, "base {base}: no such liner");
        assert!(
            gone > 0,
            "base {base}: he never goes on a liner over the infield"
        );
    }
}

/// Once frozen he stays so while an infielder may still catch it, however unlikely it looks.
#[test]
fn he_stays_frozen_while_an_infielder_may_still_catch_it() {
    let mut unlikely = 0;
    first_looks(1, |sim, _| {
        let s = sim.r[1].s;
        let r = &mut sim.r[1];
        (r.liner, r.frozen, r.hold_s, r.goal, r.v, r.shuffling) =
            (true, true, Some(s), 2, 0.0, false);
        // The look he is about to take.
        let paths = sim.runner_catch_paths(sim.observe_ball(1, FLY_LOOK_SUB));
        sim.fly_relook(1, 0);
        if sim.freezes(1, &paths) {
            unlikely += u32::from(Sim::catch_score(&paths) <= 1.0 - RUNNER_CATCH_CONFIDENCE);
            assert!(sim.r[1].frozen && sim.r[1].hold_s.is_some());
        }
    });
    assert!(unlikely > 0, "no such liner");
}
