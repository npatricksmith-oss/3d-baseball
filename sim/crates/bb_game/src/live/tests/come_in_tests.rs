use super::*;

const R: AgentId = 0x0007;
const LF: usize = 6;
const RF: usize = 8;

/// A runner from first coming to second at full speed, 12 m short of it, the batter out,
/// with the ball in `holder`'s hands at `at`.
fn coming_to_second(holder: usize, at: Vec3) -> Sim<'static> {
    let fx: &'static Fixture = Box::leak(Box::new(fixture(&[(R, 1)])));
    let runner = |id, base| RunnerIn {
        id,
        base,
        speed: 8.2,
        tau_s: bb_agents::running::LEAGUE_TAU_S,
    };
    let inp = input(fx, vec![runner(fx.st.batter, 0), runner(R, 1)]);
    let inp: &'static LiveInput<'static> = Box::leak(Box::new(inp));
    let st: &'static mut RulesState = Box::leak(Box::new(fx.st.clone()));
    let mut sim = new_sim(inp, st);
    sim.t = 3.0;
    sim.r[0].out = true;
    let r = &mut sim.r[1];
    (r.s, r.v, r.direction, r.goal, r.hold_s, r.reading_contact) =
        (2.0 * BASE_L - 12.0, 8.0, 1.0, 2, None, false);
    held_at(&mut sim, holder, at);
    sim.out.secured.push((3.0, sim.f[holder].id));
    sim.r[1].looked = (sim.out.secured.len(), sim.out.released.len());
    sim
}

/// Runs runner 1 until he is at rest on second (or 6 s pass). Returns the most speed he lost
/// in one tick while on his feet, and his speed on the tick before he was on the bag.
fn run_in(sim: &mut Sim) -> (f64, f64) {
    let (mut worst, mut last) = (0.0f64, f64::NAN);
    for _ in 0..360 {
        let (v, sliding) = (sim.r[1].v, sim.r[1].slide.is_some());
        sim.move_runners();
        sim.t += DT;
        let r = &sim.r[1];
        let on_bag = (r.s - 2.0 * BASE_L).abs() < 1e-9;
        if !sliding && r.slide.is_none() && !on_bag {
            worst = worst.max(v - r.v);
        }
        if on_bag && last.is_nan() {
            last = v;
        }
        if on_bag && r.v == 0.0 && r.slide.is_none() {
            break;
        }
    }
    (worst, last)
}

// Nothing on him (the ball deep in left, an 83 m throw from second and nearer third than he
// is) and no base to go on to: he brakes onto second on his feet, at no more than his braking
// rate, and plants at no more than `APPROACH_MIN_MPS`. Before, he ran onto the bag at 8 m/s and
// stood still.
#[test]
fn a_runner_with_nothing_on_him_brakes_onto_the_bag() {
    let mut sim = coming_to_second(LF, Vec3::new(-75.0, 75.0, 0.0));
    let (worst, last) = run_in(&mut sim);
    let r = &sim.r[1];
    assert_eq!((r.s, r.v, r.goal), (2.0 * BASE_L, 0.0, 2));
    assert!(
        sim.out.runner_slides.is_empty(),
        "he slid with nothing on him: {:?}",
        sim.out.runner_slides
    );
    assert!(
        worst <= runner_brake(sim.inp.field) * DT + 1e-9,
        "he lost {worst} m/s in one tick"
    );
    assert!(
        last <= APPROACH_MIN_MPS + 1e-9,
        "he came onto the bag at {last} m/s"
    );
}

// With the ball in the center fielder's hands straight out behind second, nearer or farther:
// near, a play may be made on him and he slides; farther, with nothing on him and third out
// of the question, he brakes in; farther still third is worth a look, and he runs in and
// slides if he stays. At no distance does he stop dead from a run.
#[test]
fn a_runner_slides_or_brakes_in_and_never_stops_dead() {
    let (mut slid, mut stood) = (0, 0);
    let mut nearest_stand = f64::INFINITY;
    for step in 0..=16 {
        let out = 30.0 + 5.0 * step as f64;
        let mut sim = coming_to_second(CF, Vec3::new(0.0, 2.0 * BASE_L / 2f64.sqrt() + out, 0.0));
        let (worst, last) = run_in(&mut sim);
        let r = &sim.r[1];
        if (r.s, r.goal) != (2.0 * BASE_L, 2) {
            // He went back, or on to third: no arrival to check.
            continue;
        }
        assert!(
            worst <= runner_brake(sim.inp.field) * DT + 1e-9,
            "ball {out} m out: he lost {worst} m/s in one tick on his feet"
        );
        match sim.out.runner_slides.as_slice() {
            [] => {
                assert!(
                    last <= APPROACH_MIN_MPS + 1e-9,
                    "ball {out} m out: no slide, and onto the bag at {last} m/s"
                );
                stood += 1;
                nearest_stand = nearest_stand.min(out);
            }
            [sl] => {
                assert!(sl.base == 2 && sl.agent == R && sl.t_touch.is_finite());
                slid += 1;
            }
            more => panic!("ball {out} m out: {more:?}"),
        }
    }
    assert!(
        slid > 0 && stood > 0,
        "{slid} slides, {stood} standing arrivals"
    );
    // With the ball at its nearest he slid: a standing arrival needs it farther away.
    assert!(
        nearest_stand > 30.0,
        "he stood in with the ball 30 m behind the bag"
    );
}

/// The runner from first 6 m short of second at 8 m/s with his look taken (he stays), and
/// nobody else on: too close to stop on his feet.
fn about_to_slide() -> Sim<'static> {
    let fx: &'static Fixture = Box::leak(Box::new(fixture(&[(R, 1)])));
    let runner = |id, base| RunnerIn {
        id,
        base,
        speed: 8.2,
        tau_s: bb_agents::running::LEAGUE_TAU_S,
    };
    let inp = input(fx, vec![runner(fx.st.batter, 0), runner(R, 1)]);
    let inp: &'static LiveInput<'static> = Box::leak(Box::new(inp));
    let st: &'static mut RulesState = Box::leak(Box::new(fx.st.clone()));
    let mut sim = new_sim(inp, st);
    sim.t = 3.0;
    sim.r[0].out = true;
    let r = &mut sim.r[1];
    (r.s, r.v, r.direction, r.goal, r.hold_s, r.reading_contact) =
        (2.0 * BASE_L - 6.0, 8.0, 1.0, 2, None, false);
    r.slide_look = Some((2, true));
    held_at(
        &mut sim,
        CF,
        Vec3::new(0.0, 2.0 * BASE_L / 2f64.sqrt() + 40.0, 0.0),
    );
    sim.out.secured.push((3.0, sim.f[CF].id));
    sim.r[1].looked = (sim.out.secured.len(), sim.out.released.len());
    sim
}

// The slide itself: he leaves his feet `SLIDE_LEAD_S` of running short of the bag, loses speed
// at `SLIDE_DECEL`, touches with his foot `SLIDE_REACH_M` ahead of his body (a little later
// than a run through the bag would, and the rules hear of it then), stops with his body on the
// bag and is up `SLIDE_UP_S` later. He never goes past the bag.
#[test]
fn a_slide_touches_just_after_a_run_through_would_and_ends_on_the_bag() {
    let mut sim = about_to_slide();
    let bag = 2.0 * BASE_L;
    let mut run_through = None;
    let mut prev_v = sim.r[1].v;
    for _ in 0..240 {
        let before = sim.r[1].clone();
        sim.move_runners();
        sim.t += DT;
        let r = &sim.r[1];
        assert!(r.s <= bag + 1e-12, "past the bag at {}", r.s - bag);
        if before.slide.is_none() && r.slide.is_some() {
            // The tick he left his feet: when a run at his speed would have touched.
            let short = bag - before.s;
            assert!(
                short <= come_in::SLIDE_LEAD_S * before.v + 1e-9
                    && short > (come_in::SLIDE_LEAD_S - 2.0 * DT) * before.v,
                "left his feet {short} m short at {} m/s",
                before.v
            );
            run_through = Some(sim.t - DT + short / before.v);
        }
        if before.slide.is_some_and(|s| s.t_stop.is_none()) && r.v > 0.0 {
            assert!(
                r.v < prev_v && prev_v - r.v <= come_in::SLIDE_DECEL * DT + 1e-9,
                "sliding from {prev_v} to {} m/s",
                r.v
            );
        }
        prev_v = r.v;
        if before.slide.is_some() && r.slide.is_none() {
            break;
        }
        if before.slide.is_some_and(|s| s.t_stop.is_some()) {
            assert_eq!((r.s, r.v, r.goal), (bag, 0.0, 2), "down on the bag");
        }
    }
    let [sl] = sim.out.runner_slides.as_slice() else {
        panic!("{:?}", sim.out.runner_slides)
    };
    let run_through = run_through.expect("he slid");
    assert!((sl.agent, sl.base) == (R, 2) && sl.t_leave < sl.t_touch && sl.t_touch < sl.t_end);
    // Feet first costs a few hundredths against running through the bag.
    assert!(
        sl.t_touch > run_through && sl.t_touch - run_through < 0.06,
        "touch {:.3} s after a run-through",
        sl.t_touch - run_through
    );
    assert!(sim.out.facts.iter().any(|f| matches!(f, Input::BaseTouched { t, agent: R, base: 2, .. } if (*t - sl.t_touch).abs() < 1e-9)));
    assert!((sl.t_up - sl.t_end - SLIDE_UP_S).abs() < 1e-9 && (sim.t - sl.t_up).abs() <= 2.0 * DT);
    assert!((sl.at_end - base_pos(2)).norm() < 1e-6);
    let r = &sim.r[1];
    assert!(r.slide.is_none() && r.slide_look.is_none() && (r.s, r.v) == (bag, 0.0));
}

// Down on the bag he cannot go: a misplay while he is down (the ball loose to the right-field
// corner, picked up by a weak arm) sends him on only when he is up.
#[test]
fn a_sliding_runner_cannot_go_until_he_is_up() {
    let mut sim = about_to_slide();
    let mut stop = None;
    for _ in 0..120 {
        sim.move_runners();
        sim.t += DT;
        if let Some(sl) = sim
            .out
            .runner_slides
            .first()
            .filter(|s| s.t_end.is_finite())
        {
            stop = Some(sl.t_end);
            break;
        }
    }
    let stop = stop.expect("he slides into second");
    held_at(&mut sim, RF, Vec3::new(90.0, 10.0, 0.0));
    sim.f[RF].a.arm = 20.0;
    sim.out.secured.push((sim.t, sim.f[RF].id));
    while sim.t < stop + SLIDE_UP_S - 1e-9 {
        sim.move_runners();
        sim.t += DT;
        assert_eq!(
            (sim.r[1].goal, sim.r[1].s),
            (2, 2.0 * BASE_L),
            "down on the bag at {:.3} s",
            sim.t - stop
        );
    }
    for _ in 0..3 {
        sim.move_runners();
        sim.t += DT;
    }
    assert_eq!(sim.r[1].goal, 3, "up, he takes third on the misplay");
    assert!(sim.r[1].slide.is_none());
}

// Put out off his feet (tagged, or forced) his slide's record ends there, with no touch.
#[test]
fn a_slide_cut_short_by_an_out_ends_where_he_is() {
    let mut sim = about_to_slide();
    while sim.r[1].slide.is_none() {
        sim.move_runners();
        sim.t += DT;
        assert!(sim.t < 5.0);
    }
    let t = sim.t;
    sim.end_slide_short(1, t);
    let [sl] = sim.out.runner_slides.as_slice() else {
        panic!()
    };
    assert!(sl.t_touch.is_infinite() && sl.t_end == t && (sl.t_up - t - SLIDE_UP_S).abs() < 1e-9);
    assert!(
        (sl.at_end - base_pos(2)).norm() > SLIDE_REACH_M,
        "he ended {:.2} m from the bag",
        (sl.at_end - base_pos(2)).norm()
    );
}
