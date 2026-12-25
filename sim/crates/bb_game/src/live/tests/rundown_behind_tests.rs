//! The runners behind a rundown (agent-models §6.4, "The runners behind a rundown"; #134).
use super::*;

const LEAD: AgentId = 0x0007;
const BEHIND: AgentId = 0x0006;
const CATCHER: usize = 1;

fn runners(fx: &Fixture, on: &[(AgentId, u8)]) -> Vec<RunnerIn> {
    let one = |id, base| RunnerIn {
        id,
        base,
        speed: TYPICAL_RUNNER_SPEED,
        tau_s: RUNNER_TAU,
    };
    let mut all = vec![one(fx.st.batter, 0)];
    all.extend(on.iter().map(|&(id, b)| one(id, b)));
    all
}

/// One tick of the play with the ball in the fielders' hands, in the order of `simulate_live`.
fn tick(sim: &mut Sim) {
    sim.ball_facts();
    sim.update_thrown();
    sim.try_captures();
    sim.mark_rundowns();
    sim.holder_act();
    sim.heed_requests();
    sim.hear();
    sim.update_relay();
    sim.rundown_jobs();
    sim.move_fielders();
    sim.move_runners();
    sim.publish();
    sim.t += DT;
}

/// The runner from third stopped `off` m from home with the ball in the catcher's hands on the
/// plate: he turns back, and the catcher runs him up the line toward the third baseman. The
/// batter is standing on first.
fn caught_off_third<'a>(inp: &'a LiveInput<'a>, st: &'a mut RulesState, off: f64) -> Sim<'a> {
    let mut sim = new_sim(inp, st);
    let ground = Touch::Ground { x: 0.0, y: 1.0 };
    sim.emit(Input::BallTouched {
        t: 0.5,
        what: ground,
    });
    sim.emit(Input::BallPassedBase {
        t: 0.55,
        fair: true,
    });
    let on: Vec<(AgentId, u8)> = sim
        .r
        .iter()
        .filter(|r| r.start > 0)
        .map(|r| (r.id, r.start))
        .collect();
    for (agent, base) in on {
        sim.emit(Input::BaseLeft {
            t: 0.6,
            agent,
            base,
        });
    }
    sim.emit(Input::BaseTouched {
        t: 5.0,
        agent: sim.r[0].id,
        base: 1,
        holding_ball: false,
    });
    sim.t = 6.0;
    for r in &mut sim.r {
        r.hold_s = None;
        r.tag_up = false;
        r.waiting = false;
        r.reading_contact = false;
        (r.s, r.v, r.goal) = (r.start as f64 * BASE_L, 0.0, r.start);
        r.last_base = r.start;
    }
    (sim.r[0].s, sim.r[0].goal, sim.r[0].last_base) = (BASE_L, 1, 1);
    let k = sim.r.iter().position(|r| r.id == LEAD).unwrap();
    (sim.r[k].s, sim.r[k].goal, sim.r[k].direction) = (4.0 * BASE_L - off, 4, 1.0);
    held_at(&mut sim, CATCHER, base_pos(4));
    sim.f[CATCHER].catch_received_throw = true;
    let id = sim.f[CATCHER].id;
    sim.out.secured.push((sim.t, id));
    sim.secured_at = sim.t;
    for (i, b) in [(2usize, 1u8), (3, 2), (4, 3)] {
        sim.f[i].pos = base_pos(b);
        sim.f[i].target = base_pos(b);
        sim.f[i].vel = Vec3::ZERO;
    }
    sim
}

/// The batter comes to first, 4 m short of the bag at full speed when the catcher has the ball.
fn batter_coming_to_first(sim: &mut Sim) {
    let r = &mut sim.r[0];
    (r.s, r.v, r.direction, r.last_base) = (BASE_L - 4.0, 8.0, 1.0, 0);
}

fn play_on(sim: &mut Sim, secs: f64, mut each: impl FnMut(&Sim)) {
    let end = sim.t + secs;
    while sim.t < end && !sim.done && !sim.settled() {
        tick(sim);
        each(sim);
    }
}

fn index(sim: &Sim, id: AgentId) -> usize {
    sim.r.iter().position(|r| r.id == id).unwrap()
}

/// The runner from third is caught 10 m from home and run back up the line. The batter sees the
/// play go there, rounds first, and is on second when it is over: the man in the rundown is out
/// ("3XH(525);B-2" in Retrosheet). Until 2026-12-24 he ran through first and walked back.
#[test]
fn the_batter_takes_second_behind_a_long_rundown() {
    let fx = fixture(&[(LEAD, 3)]);
    let mut inp = input(&fx, runners(&fx, &[(LEAD, 3)]));
    for seed in 0..8 {
        inp.seed = seed;
        let mut st = fx.st.clone();
        let mut sim = caught_off_third(&inp, &mut st, 10.0);
        batter_coming_to_first(&mut sim);
        let mut ran_through = false;
        play_on(&mut sim, 10.0, |s| {
            ran_through |= s.r[0].overrun != OverrunPhase::None
        });
        let lead = &sim.r[index(&sim, LEAD)];
        assert!(lead.out && !lead.scored, "seed {seed}: the lead runner");
        assert!(!ran_through, "seed {seed}: the batter ran through first");
        let b = &sim.r[0];
        assert!(
            !b.out && b.last_base == 2,
            "seed {seed}: at {:.2}",
            b.s / BASE_L
        );
    }
}

/// Standing on first when the rundown begins, he would need more time than it lasts: the man
/// who makes the tag near third can have the ball at second first. He stays.
#[test]
fn a_runner_at_rest_stays_when_the_rundown_is_too_short() {
    let fx = fixture(&[(LEAD, 3)]);
    let mut inp = input(&fx, runners(&fx, &[(LEAD, 3)]));
    for seed in 0..8 {
        inp.seed = seed;
        let mut st = fx.st.clone();
        let mut sim = caught_off_third(&inp, &mut st, 18.0);
        play_on(&mut sim, 10.0, |_| ());
        assert!(sim.r[index(&sim, LEAD)].out);
        assert_eq!((sim.r[0].s, sim.r[0].out), (BASE_L, false), "seed {seed}");
    }
}

/// The runner behind goes on toward the base a man in a rundown is running back to while he
/// takes him to be as good as out, and gives it back to him when he does not.
#[test]
fn a_runner_gives_the_base_back_only_to_a_man_who_can_reach_it() {
    let fx = fixture(&[(BEHIND, 2), (LEAD, 3)]);
    let inp = input(&fx, runners(&fx, &[(BEHIND, 2), (LEAD, 3)]));
    for (off, gone) in [(5.0, true), (BASE_L - 3.0, false)] {
        let mut st = fx.st.clone();
        let mut sim = caught_off_third(&inp, &mut st, off);
        let (lead, k) = (index(&sim, LEAD), index(&sim, BEHIND));
        (sim.r[k].s, sim.r[k].v, sim.r[k].direction, sim.r[k].goal) = (2.4 * BASE_L, 7.0, 1.0, 3);
        (sim.r[lead].v, sim.r[lead].direction, sim.r[lead].goal) = (6.0, -1.0, 3);
        sim.r[lead].rundown = Some(3);
        sim.r[lead].rundown_since = sim.t - RUNNER_CONTACT_REACT_S;
        sim.watch_rundown_ahead(k);
        let o = sim.r[lead].clone();
        assert_eq!(sim.as_good_as_out(k, &o), gone, "{off:.0} m from home");
        assert_eq!(sim.base_held_ahead(k, 3), !gone, "{off:.0} m from home");
        sim.runner_yields(k);
        assert_eq!(
            sim.r[k].goal,
            if gone { 3 } else { 2 },
            "{off:.0} m from home"
        );
    }
}

/// He takes `RUNNER_CONTACT_REACT_S` to see a rundown begin, then looks once at it.
#[test]
fn he_reacts_before_he_looks_at_a_rundown() {
    let fx = fixture(&[(LEAD, 3)]);
    let inp = input(&fx, runners(&fx, &[(LEAD, 3)]));
    let mut st = fx.st.clone();
    let mut sim = caught_off_third(&inp, &mut st, 14.0);
    let (mut began, mut looked) = (None, None);
    play_on(&mut sim, 2.0, |s| {
        if began.is_none() && s.r[index(s, LEAD)].rundown.is_some() {
            began = Some(s.t);
        }
        if looked.is_none() && s.r[0].rundown_ahead.is_some() {
            looked = Some(s.t);
        }
    });
    let wait = looked.expect("he looks") - began.expect("a rundown");
    assert!(
        (wait - RUNNER_CONTACT_REACT_S).abs() < 1.5 * DT,
        "{wait:.3} s"
    );
}

/// Third base side of the rundown: the third baseman has the ball 4 m from the runner coming at
/// him, with the batter halfway to second. He tags the runner he can catch himself, and does not
/// throw at the man behind.
#[test]
fn the_holder_takes_the_runner_he_can_catch_not_the_man_behind() {
    const THIRD_BASEMAN: usize = 4;
    let fx = fixture(&[(LEAD, 3)]);
    let inp = input(&fx, runners(&fx, &[(LEAD, 3)]));
    let mut st = fx.st.clone();
    let mut sim = caught_off_third(&inp, &mut st, 20.0);
    let k = index(&sim, LEAD);
    held_at(
        &mut sim,
        THIRD_BASEMAN,
        path_pos(3.0 * BASE_L + RUNDOWN_FRONT_M),
    );
    sim.f[THIRD_BASEMAN].catch_received_throw = true;
    sim.secured_at = sim.t - 0.05;
    (sim.r[k].v, sim.r[k].direction, sim.r[k].goal) = (7.0, -1.0, 3);
    (sim.r[k].rundown, sim.r[k].rundown_since) = (Some(3), sim.t - 1.0);
    (sim.r[0].s, sim.r[0].v, sim.r[0].goal) = (1.5 * BASE_L, 8.2, 2);
    play_on(&mut sim, 3.0, |_| ());
    let tag = sim.out.facts.iter().find_map(|f| match f {
        Input::TagContact { t, runner, .. } if *runner == LEAD => Some(*t),
        _ => None,
    });
    let tag = tag.expect("the lead runner is tagged");
    assert!(
        sim.out.released.iter().all(|&(t, _)| t > tag),
        "thrown first"
    );
}

/// The longer tag at home is for a play at the plate, not for a runner caught out on the line.
#[test]
fn the_home_tag_takes_longer_only_at_the_plate() {
    assert_eq!(rundown_tag_extra(4, BASE_L / 2.0), 0.0);
    assert_eq!(rundown_tag_extra(4, 0.5), tag_extra_at(4));
    assert_eq!(rundown_tag_extra(3, 0.5), 0.0);
}

/// Between bases he sees a throw in the rundown ahead of him: the fielders are still busy with
/// that runner, so the ball comes to both of his bases later than after the same throw with no
/// rundown.
#[test]
fn between_bases_a_throw_in_the_rundown_leaves_the_ball_busy() {
    const THIRD_BASEMAN: usize = 4;
    let fx = fixture(&[(LEAD, 3)]);
    let inp = input(&fx, runners(&fx, &[(LEAD, 3)]));
    let mut st = fx.st.clone();
    let mut sim = caught_off_third(&inp, &mut st, 12.0);
    let k = index(&sim, LEAD);
    (sim.r[k].v, sim.r[k].direction, sim.r[k].goal) = (3.0, -1.0, 3);
    (sim.r[0].s, sim.r[0].v, sim.r[0].goal) = (1.5 * BASE_L, 7.0, 2);
    let to = sim.f[THIRD_BASEMAN].pos;
    sim.throw_to(CATCHER, to, 3, THIRD_BASEMAN, false, 1.0);
    assert!(matches!(sim.ball, Ball::Thrown { .. }));
    let races = |sim: &Sim| sim.runner_ball_races(0, 3, (2, sim.t + 2.0), (1, sim.t + 2.0));
    let plain = races(&sim);
    (sim.r[k].rundown, sim.r[k].rundown_since) = (Some(3), sim.t - 1.0);
    let busy = races(&sim);
    assert!(
        busy.0 > plain.0 + 0.3 && busy.1 > plain.1 + 0.3,
        "{busy:.2?} against {plain:.2?}"
    );
}
