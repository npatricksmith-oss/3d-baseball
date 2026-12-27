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

// Nothing on him (the ball deep in left, a 70 m throw from second and nearer third than he
// is) and no base to go on to: he brakes onto second on his feet, at no more than his braking
// rate, and plants at no more than `APPROACH_MIN_MPS`. Before, he ran onto the bag at 8 m/s and
// stood still.
#[test]
fn a_runner_with_nothing_on_him_brakes_onto_the_bag() {
    let mut sim = coming_to_second(LF, Vec3::new(-65.0, 65.0, 0.0));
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

// The slide itself: he leaves his feet `slide_lead_m` short of the bag, loses speed
// at `SLIDE_DECEL`, touches with his foot `SLIDE_REACH_M` ahead of his body (a little later
// than a run through the bag would, by the time that runners and coaches count, and the rules
// hear of it then), stops with his body on the bag and is up `SLIDE_UP_S` later. For the rules
// he never goes past the bag.
#[test]
fn a_slide_touches_just_after_a_run_through_would_and_ends_on_the_bag() {
    let mut sim = about_to_slide();
    let bag = 2.0 * BASE_L;
    let mut run_through = None;
    let mut left_at = f64::NAN;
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
                short <= slide_lead_m(before.v) + 1e-9
                    && short > slide_lead_m(before.v) - 2.0 * DT * before.v,
                "left his feet {short} m short at {} m/s",
                before.v
            );
            run_through = Some(sim.t - DT + short / before.v);
            left_at = before.v;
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
    // It costs what runners and coaches count on when they decide to go, about a tenth of a
    // second at full speed (#805).
    let (cost, counted) = (sl.t_touch - run_through, slide_cost_s(left_at));
    assert!(
        cost > 0.0 && (cost - counted).abs() < 2.0 * DT,
        "touch {cost:.3} s after a run-through, counted {counted:.3} s"
    );
    let full = slide_cost_s(bb_agents::running::LEAGUE_TOP_SPEED_MPS);
    assert!((0.08..0.13).contains(&full), "{full:.3} s at full speed");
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

/// A ball held by the left fielder `out` m from second, toward the left-field corner: third
/// is nearer to him than second is.
fn left_corner(out: f64) -> Vec3 {
    Vec3::new(-0.93 * out, 2.0 * BASE_L / 2f64.sqrt() + 0.37 * out, 0.0)
}

/// Runs runner 1 for up to `s` seconds or until he is at rest past second. Returns his
/// farthest point past second and the most speed he lost in one tick.
fn run_past(sim: &mut Sim, s: f64) -> (f64, f64) {
    let (mut far, mut worst) = (f64::NEG_INFINITY, 0.0f64);
    let end = sim.t + s;
    while sim.t < end {
        let v = sim.r[1].v;
        sim.move_runners();
        sim.t += DT;
        let r = &sim.r[1];
        far = far.max(r.s - 2.0 * BASE_L);
        // The last of his stop, from a walk, is a plant.
        if r.v > 0.0 || v > APPROACH_MIN_MPS + 1e-9 {
            worst = worst.max(v - r.v);
        }
        if r.v == 0.0 && r.s > 2.0 * BASE_L + 0.1 {
            break;
        }
    }
    (far, worst)
}

// The turn at second (agent-models §6.2, "The turn at second and third"): with the ball so far
// out that he can round the bag and be back before it, but third not his, he runs over the
// bag, stops a few steps past it on his feet and comes back. With the ball nearer he does not
// go past the bag at all. Between them and farther out he may go on to third.
#[test]
fn a_runner_with_room_rounds_second_and_comes_back() {
    let (mut turned, mut nearest, mut short) = (0, f64::INFINITY, 0);
    for step in 0..=20 {
        let out = 50.0 + 5.0 * step as f64;
        let mut sim = coming_to_second(LF, left_corner(out));
        let (far, worst) = run_past(&mut sim, 3.0);
        if sim.r[1].turn_s.is_none() {
            // He stayed on the bag, or he has gone on to third.
            short += usize::from(far < 0.1);
            continue;
        }
        turned += 1;
        nearest = nearest.min(out);
        assert!(
            (TURN_NEXT_MIN_M - 0.1..=TURN_NEXT_M + 0.1).contains(&far),
            "ball {out} m out: he stopped {far:.2} m past the bag"
        );
        assert!(
            sim.out.runner_slides.is_empty() && worst <= runner_brake(sim.inp.field) * DT + 1e-9,
            "ball {out} m out: lost {worst} m/s in one tick, slides {:?}",
            sim.out.runner_slides
        );
        // The throw to second is on its way: he goes back to the bag.
        sim.out.released.push((sim.t, sim.f[LF].id));
        for _ in 0..180 {
            sim.move_runners();
            sim.t += DT;
        }
        let r = &sim.r[1];
        assert_eq!(
            (r.goal, r.s, r.v, r.turn_s),
            (2, 2.0 * BASE_L, 0.0, None),
            "ball {out} m out: back on second"
        );
    }
    assert!(
        turned > 0 && short > 0,
        "{turned} turns, {short} stayed on the bag"
    );
    assert!(nearest > 50.0, "he turned with the ball 50 m from second");
}

// From his turn he goes on when the play lets him: the ball gets away to the right-field
// corner.
#[test]
fn a_runner_on_his_turn_goes_on_when_the_ball_gets_away() {
    let mut sent = 0;
    for step in 0..=20 {
        let mut sim = coming_to_second(LF, left_corner(50.0 + 5.0 * step as f64));
        run_past(&mut sim, 3.0);
        if sim.r[1].turn_s.is_none() {
            continue;
        }
        held_at(&mut sim, RF, Vec3::new(90.0, 10.0, 0.0));
        sim.f[RF].a.arm = 20.0;
        sim.out.secured.push((sim.t, sim.f[RF].id));
        for _ in 0..3 {
            sim.move_runners();
            sim.t += DT;
        }
        let r = &sim.r[1];
        assert!(
            r.goal == 3 && r.turn_s.is_none() && r.direction > 0.0,
            "goal {} turn {:?}",
            r.goal,
            r.turn_s
        );
        sent += 1;
    }
    assert!(sent > 0, "no turn found");
}

/// The runner from third 12 m short of home at 8 m/s, the batter out and nobody else on, with
/// the ball in the catcher's hands `out` m in front of the plate.
fn coming_home(out: f64) -> Sim<'static> {
    let fx: &'static Fixture = Box::leak(Box::new(fixture(&[(R, 3)])));
    let runner = |id, base| RunnerIn {
        id,
        base,
        speed: 8.2,
        tau_s: bb_agents::running::LEAGUE_TAU_S,
    };
    let inp = input(fx, vec![runner(fx.st.batter, 0), runner(R, 3)]);
    let inp: &'static LiveInput<'static> = Box::leak(Box::new(inp));
    let st: &'static mut RulesState = Box::leak(Box::new(fx.st.clone()));
    let mut sim = new_sim(inp, st);
    sim.t = 3.0;
    sim.r[0].out = true;
    let r = &mut sim.r[1];
    (r.s, r.v, r.direction, r.goal, r.hold_s, r.reading_contact) =
        (4.0 * BASE_L - 12.0, 8.0, 1.0, 4, None, false);
    held_at(&mut sim, 1, Vec3::new(0.0, out, 0.0));
    sim.out.secured.push((3.0, sim.f[1].id));
    sim.r[1].looked = (sim.out.secured.len(), sim.out.released.len());
    sim
}

// Running home, he slides across the plate when the ball could be there with him, and runs
// across it when it could not (agent-models §6.2, "Sliding home"; issue #135). Before, he
// never slid home.
#[test]
fn a_runner_slides_home_on_a_close_play_and_runs_in_on_none() {
    let (mut slid, mut ran) = (Vec::new(), Vec::new());
    for step in 0..=9 {
        let out = 1.0 + 6.0 * step as f64;
        let mut sim = coming_home(out);
        for _ in 0..240 {
            sim.move_runners();
            sim.t += DT;
        }
        let r = &sim.r[1];
        if r.goal != 4 {
            // He turned back to third.
            continue;
        }
        assert!(r.scored, "ball {out} m out: he never got home");
        match sim.out.runner_slides.as_slice() {
            [] => ran.push(out),
            [sl] => {
                assert!((sl.agent, sl.base) == (R, 4) && sl.t_touch.is_finite());
                slid.push(out);
            }
            more => panic!("ball {out} m out: {more:?}"),
        }
    }
    assert!(!slid.is_empty() && !ran.is_empty(), "{slid:?}, {ran:?}");
    assert!(
        slid.iter().all(|a| ran.iter().all(|b| a < b)),
        "slid with the ball {slid:?} m out, ran in with it {ran:?} m out"
    );
}

// The slide home itself: his foot touches the plate just after a run through it would, the
// rules hear of it then and the run is in; his body loses speed at `SLIDE_DECEL` all the way,
// goes on past the plate in the direction he was running, and stops where the record says.
#[test]
fn a_slide_home_goes_on_across_the_plate() {
    let mut sim = coming_home(7.0);
    let (mut run_through, mut prev) = (None, None::<(Vec3, f64)>);
    for _ in 0..240 {
        let before = sim.r[1].clone();
        sim.move_runners();
        sim.t += DT;
        let (r, at) = (&sim.r[1], sim.runner_pos(&sim.r[1]));
        if before.slide.is_none() && r.slide.is_some() {
            run_through = Some(sim.t - DT + (4.0 * BASE_L - before.s) / before.v);
        }
        if let (Some((p, v)), true) = (prev, before.slide.is_some()) {
            assert!(
                (v - r.v - come_in::SLIDE_DECEL * DT).abs() < 1e-9 || r.v == 0.0,
                "from {v} to {} m/s in one tick",
                r.v
            );
            let step = (at - p).norm();
            assert!(step <= v * DT + 1e-9, "he jumped {step} m");
        }
        prev = Some((at, r.v));
    }
    let [sl] = sim.out.runner_slides.as_slice() else {
        panic!("{:?}", sim.out.runner_slides)
    };
    let late = sl.t_touch - run_through.expect("he slid");
    assert!(
        late > 0.0 && late < 0.15,
        "touch {late:.3} s after a run-through"
    );
    assert!(sim.r[1].scored);
    assert!(sim.out.facts.iter().any(|f| matches!(f, Input::BaseTouched { t, agent: R, base: 4, .. } if (*t - sl.t_touch).abs() < 1e-9)));
    // At rest past the plate, on the line from third, within a tick of the record.
    let end = sim.runner_pos(&sim.r[1]);
    assert!(
        (end - sl.at_end).norm() < 0.02,
        "{end:?}, record {:?}",
        sl.at_end
    );
    let along = end.dot(come_in::past_home_dir());
    assert!(
        along > 0.2 && (end - come_in::past_home_dir() * along).norm() < 1e-9,
        "he stopped at {end:?}"
    );
    assert!(sl.t_end > sl.t_touch && (sl.t_up - sl.t_end - SLIDE_UP_S).abs() < 1e-9);
}

/// Records runner 1's path every 0.1 s, as a play does, from now until `s` seconds have passed.
fn record_for(sim: &mut Sim, s: f64) {
    let steps = (s / DT) as usize;
    for i in 0..steps {
        if i % 6 == 0 {
            let p = sim.runner_pos(&sim.r[1]);
            sim.out.actors[10].1.push((sim.t, p));
        }
        sim.move_runners();
        sim.t += DT;
    }
}

// The recorded path (agent-models §6.2, "Past the base"): a man who stops at second is seen to
// go a little past it and to come back to it, on his feet and, if he went in head first, on the
// ground. For the rules he has been on the bag all the time.
#[test]
fn a_stop_at_a_base_is_recorded_a_little_past_it_and_back_on_it() {
    let bag = base_pos(2);
    let into = (bag - base_pos(1)).normalized();
    let mut head_first = 0;
    for slides in [false, true] {
        let mut sim = if slides {
            about_to_slide()
        } else {
            coming_to_second(LF, Vec3::new(-65.0, 65.0, 0.0))
        };
        record_for(&mut sim, 5.0);
        assert_eq!((sim.r[1].s, sim.r[1].goal), (2.0 * BASE_L, 2));
        let recorded = sim.out.actors[10].1.clone();
        let facts = format!("{:?}", sim.out.facts);
        let touch = if slides {
            sim.out.runner_slides[0].t_touch
        } else {
            let [(t, R, 2)] = sim.out.runner_stops[..] else {
                panic!("{:?}", sim.out.runner_stops)
            };
            t
        };
        let mut farthest = Vec::new();
        for play in 0..60 {
            sim.out.actors[10].1 = recorded.clone();
            past_base::go_past(&mut sim.out, 1000 + play as u64, play);
            let track = &sim.out.actors[10].1;
            let past = |p: Vec3| (p - bag).dot(into);
            let far = track
                .iter()
                .map(|&(_, p)| past(p))
                .fold(f64::NEG_INFINITY, f64::max);
            let on_ground = slides && sim.out.runner_slides[0].head_first;
            head_first += usize::from(on_ground);
            if slides && !on_ground {
                assert_eq!(*track, recorded, "feet first he stops at it");
                continue;
            }
            farthest.push(far);
            assert!(
                (-1e-9..=if slides { 1.6 } else { 0.5 } + 1e-9).contains(&far),
                "{far:.2} m past it"
            );
            // He never backs up on his way in, and is back on the bag at the end.
            assert!(
                track
                    .windows(2)
                    .all(|w| w[1].0 > touch + 0.5 || past(w[1].1) > past(w[0].1) - 1e-6)
            );
            assert!((track.last().unwrap().1 - bag).norm() < 1e-6);
            // Nobody moves faster than he ran.
            assert!(
                track
                    .windows(2)
                    .all(|w| (w[1].1 - w[0].1).norm() < 8.8 * (w[1].0 - w[0].0))
            );
        }
        assert!(
            farthest.iter().any(|f| *f > 0.3),
            "nobody goes past it: {farthest:?}"
        );
        if slides {
            // One who gets up and goes on at once went in feet first.
            let up = touch + 0.9;
            let went: Vec<(f64, Vec3)> = recorded
                .iter()
                .map(|&(t, p)| {
                    (
                        t,
                        if t > up {
                            p + into * (4.0 * (t - up))
                        } else {
                            p
                        },
                    )
                })
                .collect();
            for play in 0..60 {
                sim.out.actors[10].1 = went.clone();
                past_base::go_past(&mut sim.out, 1000 + play as u64, play);
                assert!(!sim.out.runner_slides[0].head_first && sim.out.actors[10].1 == went);
            }
        }
        assert_eq!(format!("{:?}", sim.out.facts), facts);
    }
    assert!(
        (8..30).contains(&head_first),
        "{head_first} of 60 head first"
    );
}
