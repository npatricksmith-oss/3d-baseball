//! The batter has run through first when the throw gets away: he goes on to second from where
//! he is if he has the time (agent-models §6.2, "The overthrow"; #133).
use super::*;

const FIRST_BASEMAN: usize = 2;

fn batter(fx: &Fixture) -> Vec<RunnerIn> {
    vec![RunnerIn {
        id: fx.st.batter,
        base: 0,
        speed: TYPICAL_RUNNER_SPEED,
        tau_s: RUNNER_TAU,
    }]
}

/// He is a step short of first and the first baseman stands on the bag, the ball fielded by an
/// infielder and thrown his way.
fn coming_to_first<'a>(inp: &'a LiveInput<'a>, st: &'a mut RulesState) -> Sim<'a> {
    let mut sim = new_sim(inp, st);
    let from = Vec3::new(-18.0, 28.0, 0.0);
    let third = sim.f[4].id;
    sim.emit(Input::BallTouched {
        t: 0.8,
        what: Touch::Ground {
            x: from.x,
            y: from.y,
        },
    });
    sim.emit(Input::GloveSecured {
        t: 2.0,
        fielder: third,
        x: from.x,
        y: from.y,
    });
    sim.out.secured.push((2.0, third));
    sim.t = 4.0;
    sim.f[FIRST_BASEMAN].pos = base_pos(1);
    sim.f[FIRST_BASEMAN].target = base_pos(1);
    throw_to_base(&mut sim, from, 1, 35.0);
    sim.out.released.push((3.0, third));
    let r = &mut sim.r[0];
    (r.s, r.v, r.goal) = (BASE_L - 1.0, 7.8, 1);
    r.looked = (sim.out.secured.len(), sim.out.released.len());
    sim
}

/// The throw has hit the ground by the bag and goes on away from the infield at `speed`.
fn gets_away(sim: &mut Sim, speed: f64) {
    let away = Vec3::new(m::sqrt(0.5), -m::sqrt(0.5), 0.0);
    let at = base_pos(1) + away * 1.5 + Vec3::Z * sim.inp.env.ball.radius;
    sim.set_free(BallState {
        r: at,
        v: away * speed,
        w: Vec3::ZERO,
    });
}

/// Every tick from here on: (time, where he is), until he stands still on a base or `secs` pass.
fn run(sim: &mut Sim, secs: f64) -> Vec<(f64, Vec3)> {
    let mut track = vec![(sim.t, sim.runner_pos(&sim.r[0]))];
    let end = sim.t + secs;
    while sim.t < end {
        sim.move_runners();
        sim.t += DT;
        track.push((sim.t, sim.runner_pos(&sim.r[0])));
        let r = &sim.r[0];
        if r.overrun == OverrunPhase::None
            && r.v == 0.0
            && r.slide.is_none()
            && (r.s / BASE_L).fract() == 0.0
        {
            break;
        }
    }
    track
}

fn bases_touched(sim: &Sim) -> Vec<u8> {
    let touched = |f: &Input| match *f {
        Input::BaseTouched {
            base,
            holding_ball: false,
            ..
        } => Some(base),
        _ => None,
    };
    sim.out.facts.iter().filter_map(touched).collect()
}

/// He never moves faster than his legs, nor changes his velocity faster than they can.
fn assert_he_runs(track: &[(f64, Vec3)]) {
    let v: Vec<Vec3> = track
        .windows(2)
        .map(|w| (w[1].1 - w[0].1) * (1.0 / DT))
        .collect();
    for (i, w) in v.iter().enumerate() {
        assert!(
            w.norm() < TYPICAL_RUNNER_SPEED + 0.05,
            "{:.1} m/s at {:.2}",
            w.norm(),
            track[i].0
        );
    }
    for (i, w) in v.windows(2).enumerate() {
        // (Over the last centimetres he is set on the bag.)
        let on_bag = (1..=2).any(|b| (track[i + 2].1 - base_pos(b)).norm() < 0.02);
        let a = if on_bag {
            0.0
        } else {
            (w[1] - w[0]).norm() / DT
        };
        assert!(
            a < 12.0,
            "{a:.0} m/s² at {:.2} s, {:?}",
            track[i].0,
            track[i].1
        );
    }
}

#[test]
fn he_goes_to_second_from_past_first_when_the_throw_rolls_far_away() {
    let fx = fixture(&[]);
    let inp = input(&fx, batter(&fx));
    let mut went = 0;
    // The throw gets by just after he has crossed the bag, up to when he pulls up.
    for late in [0.2, 0.5, 0.9, 1.4] {
        let mut st = fx.st.clone();
        let mut sim = coming_to_first(&inp, &mut st);
        while sim.r[0].overrun == OverrunPhase::None {
            sim.move_runners();
            sim.t += DT;
        }
        let start = sim.t;
        while sim.t < start + late {
            sim.move_runners();
            sim.t += DT;
        }
        gets_away(&mut sim, 25.0);
        // Nobody goes after it, so it stays loose.
        for f in &mut sim.f {
            f.pos = Vec3::new(-60.0, 60.0, 0.0);
        }
        let past = sim.r[0].over_m;
        assert!(past > 1.0);
        let track = run(&mut sim, 6.5);
        // (With the ball still loose he may go on to third; how he turns there is not at stake.)
        let there = track.iter().position(|p| (p.1 - base_pos(2)).norm() < 1.0);
        assert_he_runs(&track[..there.unwrap_or(track.len())]);
        assert_eq!(
            bases_touched(&sim)[..2],
            [1, 2],
            "{late} s: he went straight on to second"
        );
        went += 1;
        // Not before he could see it loose, and not by way of the bag.
        let off = track
            .iter()
            .position(|p| (p.1 - base_pos(1)).norm() > 1.0 && p.1.x < p.1.y - 1.0)
            .unwrap();
        assert!(track[off].0 > start + late + RUNNER_CONTACT_REACT_S);
        assert!(
            track.iter().all(|p| (p.1 - base_pos(1)).norm() > 1.0),
            "he did not go back to the bag"
        );
    }
    assert_eq!(went, 4);
}

#[test]
fn he_stays_when_the_first_baseman_has_the_loose_ball_at_his_feet() {
    let fx = fixture(&[]);
    let inp = input(&fx, batter(&fx));
    let mut st = fx.st.clone();
    let mut sim = coming_to_first(&inp, &mut st);
    while sim.r[0].overrun == OverrunPhase::None {
        sim.move_runners();
        sim.t += DT;
    }
    gets_away(&mut sim, 1.0);
    let track = run(&mut sim, 12.0);
    assert_eq!(
        bases_touched(&sim),
        [1, 1],
        "through the bag and back to it"
    );
    assert!(
        track.iter().all(|p| (p.1.x - p.1.y).abs() < 1e-6),
        "straight down the line"
    );
}

#[test]
fn he_turns_back_to_first_when_the_ball_is_picked_up_near_second() {
    let fx = fixture(&[]);
    let inp = input(&fx, batter(&fx));
    let mut st = fx.st.clone();
    let mut sim = coming_to_first(&inp, &mut st);
    while sim.r[0].overrun == OverrunPhase::None {
        sim.move_runners();
        sim.t += DT;
    }
    gets_away(&mut sim, 25.0);
    for f in &mut sim.f {
        f.pos = Vec3::new(-60.0, 60.0, 0.0);
    }
    let mut track = vec![];
    while sim.r[0].off_line.is_none() || sim.r[0].s < BASE_L + 3.0 {
        track.push((sim.t, sim.runner_pos(&sim.r[0])));
        sim.move_runners();
        sim.t += DT;
        assert!(sim.t < 10.0, "he never went");
    }
    let bag = base_pos(2);
    held_at(&mut sim, 3, bag);
    sim.out.secured.push((sim.t, sim.f[3].id));
    sim.secured_at = sim.t;
    let from = sim.t;
    let predicted = sim.open_time_to(0, 1).unwrap();
    track.extend(run(&mut sim, 12.0));
    track.dedup_by(|a, b| a.0 == b.0);
    assert_he_runs(&track);
    assert_eq!(bases_touched(&sim), [1, 1], "back to first");
    assert_eq!((sim.r[0].s, sim.r[0].goal), (BASE_L, 1));
    assert!(
        (sim.t - from - predicted).abs() < 0.05,
        "{:.2} s, he had thought {predicted:.2}",
        sim.t - from
    );
}

#[test]
fn his_time_to_second_is_the_time_his_legs_take() {
    let fx = fixture(&[]);
    let inp = input(&fx, batter(&fx));
    let line = base_pos(1) * (1.0 / BASE_L);
    for (past, v) in [(1.0, 7.8), (5.0, 5.0), (8.0, 0.0), (6.0, -2.5)] {
        let mut st = fx.st.clone();
        let mut sim = coming_to_first(&inp, &mut st);
        let r = &mut sim.r[0];
        (r.s, r.goal, r.last_base) = (BASE_L + 0.01, 2, 1);
        r.off_line = Some((base_pos(1) + line * past, line * v));
        let predicted = sim.open_time_to(0, 2).unwrap();
        let mut t = 0.0;
        while sim.r[0].off_line.is_some() {
            sim.step_off_line(0);
            t += DT;
        }
        let r = &sim.r[0];
        t += runner_time_from(2.0 * BASE_L - r.s, r.direction * r.v, r.vmax, r.tau);
        assert!(
            (t - predicted).abs() < 0.03,
            "{past} m past at {v} m/s: {t:.3} s, he thinks {predicted:.3}"
        );
        assert!(
            (3.4..6.0).contains(&t),
            "{past} m past at {v} m/s: {t:.2} s"
        );
    }
}

#[test]
fn he_can_be_tagged_once_he_has_turned_for_second_wherever_he_is_past_first() {
    let fx = fixture(&[]);
    let inp = input(&fx, batter(&fx));
    // He is this far past the bag down the line and this far off the line toward second, with
    // the first baseman beside him and the ball in his glove.
    let tagged = |past: f64, into_fair: f64| {
        let mut st = fx.st.clone();
        let mut sim = coming_to_first(&inp, &mut st);
        while sim.r[0].over_m < 1.0 {
            sim.move_runners();
            sim.t += DT;
        }
        sim.sample_runners();
        let (line, up) = (
            base_pos(1) * (1.0 / BASE_L),
            (base_pos(2) - base_pos(1)) * (1.0 / BASE_L),
        );
        let at = base_pos(1) + line * past + up * into_fair;
        let r = &mut sim.r[0];
        (r.overrun, r.over_m, r.goal) = (OverrunPhase::None, 0.0, 2);
        r.off_line = Some((at, up * 5.0));
        // As near second as first is, or farther: his path coordinate still says first.
        r.s = (2.0 * BASE_L - (base_pos(2) - at).norm()).max(BASE_L + 0.01);
        assert!(r.s < BASE_L + ON_BAG_TAG_M, "{:.2}", r.s - BASE_L);
        sim.sample_runners();
        held_at(&mut sim, FIRST_BASEMAN, at + line * 0.3);
        sim.secured_at = sim.t - 1.0;
        sim.holder_act();
        let tag = sim
            .out
            .facts
            .iter()
            .any(|f| matches!(f, Input::TagContact { .. }));
        assert_eq!(tag, sim.r[0].out, "a tag puts him out");
        tag
    };
    assert!(tagged(10.0, 1.7), "he has tried for second: out");
    assert!(
        !tagged(10.0, 1.0),
        "still protected on his run through the bag: no play"
    );
}

#[test]
fn returning_from_an_outside_turn_stops_without_an_extra_side_step_or_touch() {
    let fx = fixture(&[]);
    let inp = input(&fx, batter(&fx));
    let mut st = fx.st.clone();
    let mut sim = new_sim(&inp, &mut st);
    super::first_base_race_tests::receive(&mut sim, 0.);
    sim.r[0].goal = 1;
    sim.t += DT;
    sim.advance_bodies();
    let lane = sim.bodies.as_ref().unwrap().lane_offset(BASE_L);
    assert!(lane.norm() > 0.15);
    let bag = base_pos(1);
    let r = &mut sim.r[0];
    r.s = BASE_L + 0.01;
    r.goal = 1;
    let line = bag / BASE_L;
    r.off_line = Some((bag + line + lane, -line * 2.));
    let predicted = sim.open_time_to(0, 1).unwrap();
    let start = sim.t;
    while let Some((pos, v)) = sim.r[0].off_line {
        sim.t += DT;
        sim.step_off_line(0);
        let step = (sim.runner_pos(&sim.r[0]) - pos).norm();
        assert!(step <= (v.norm() + 0.3) * DT);
        assert!(sim.t - start < 2.);
    }
    assert!((sim.t - start - predicted).abs() < 1e-8);
    assert!((sim.runner_pos(&sim.r[0]) - bag).norm() < 1e-9);
    assert_eq!(sim.r[0].v, 0.);
    assert!(bases_touched(&sim).is_empty());
    assert_eq!(sim.r[0].last_base, 0);
}
