//! A runner off his base at a catch is the play at that base (agent-models §5.6; Nathan's play
//! report #596: a first baseman caught a liner a few steps from the bag and walked away from it).
use super::*;

const RUNNER: AgentId = 0x0007;
const FIRST_BASEMAN: usize = 2;

fn runners(batter: AgentId, base: u8) -> Vec<RunnerIn> {
    let speed = 8.2;
    let tau_s = bb_agents::running::LEAGUE_TAU_S;
    vec![
        RunnerIn {
            id: batter,
            base: 0,
            speed,
            tau_s,
        },
        RunnerIn {
            id: RUNNER,
            base,
            speed,
            tau_s,
        },
    ]
}

/// An infielder has just caught a ball `from_bag` metres from `base`, with the runner who
/// started there `off` metres off it and moving at `speed` (forward positive).
fn after_the_catch<'a>(
    inp: &'a LiveInput<'a>,
    st: &'a mut RulesState,
    (by, base): (usize, u8),
    (from_bag, off, speed): (f64, f64, f64),
) -> Sim<'a> {
    let mut sim = new_sim(inp, st);
    sim.start_runners();
    let bag = base_pos(base);
    held_at(&mut sim, by, bag - bag.normalized() * from_bag);
    sim.t = inp.t_contact + 0.7;
    sim.secured_at = sim.t;
    let fd = &mut sim.f[by];
    (fd.up_at, fd.ready_at, fd.vel) = (sim.t, sim.t, Vec3::ZERO);
    let r = &mut sim.r[1];
    r.s = base as f64 * BASE_L + off;
    (r.v, r.direction) = (speed.abs(), if speed < 0.0 { -1.0 } else { 1.0 });
    sim.emit(Input::BaseLeft {
        t: inp.t_contact,
        agent: RUNNER,
        base,
    });
    let (t, fielder, at) = (sim.t, sim.f[by].id, sim.f[by].pos);
    sim.emit(Input::GloveSecured {
        t,
        fielder,
        x: at.x,
        y: at.y,
    });
    assert!(
        sim.caught() && sim.r[1].off_base_at_catch,
        "the case itself"
    );
    sim
}

#[test]
fn the_play_after_a_catch_is_the_base_the_runner_left() {
    // Whether he still stands in his lead, drifts on or is on his way back.
    for (by, base) in [(FIRST_BASEMAN, 1), (3, 2), (4, 3)] {
        let fx = fixture(&[(RUNNER, base)]);
        let inp = input(&fx, runners(fx.st.batter, base));
        for speed in [0.0, 0.3, 3.0, -3.0] {
            let mut st = fx.st.clone();
            let mut sim = after_the_catch(&inp, &mut st, (by, base), (2.5, 6.0, speed));
            let options = sim.holder_options(by);
            assert!(
                !options.is_empty() && options.iter().all(|o| o.base == base),
                "base {base}, runner at {speed} m/s: {options:?}"
            );
            let carry = options
                .iter()
                .find(|o| o.carry)
                .expect("he can run it there himself");
            // Touching the bag is enough: his run is all it takes.
            let run = run_time_to(inp.field, &sim.f[by], base_pos(base), 0.6);
            assert!(
                (carry.ball_at - sim.t - run).abs() < 1e-9,
                "base {base}: a tag is allowed for"
            );
            sim.holder_act();
            assert_eq!(
                sim.f[by].carry_to,
                Some(base),
                "base {base}, runner at {speed} m/s"
            );
        }
    }
}

#[test]
fn a_runner_who_has_gone_back_is_no_longer_the_play_there() {
    let fx = fixture(&[(RUNNER, 1)]);
    let inp = input(&fx, runners(fx.st.batter, 1));
    let mut st = fx.st.clone();
    let mut sim = after_the_catch(&inp, &mut st, (FIRST_BASEMAN, 1), (2.5, 6.0, 0.0));
    assert!(sim.owes_retouch(1));
    sim.t += 1.0;
    let t = sim.t;
    sim.emit(Input::BaseTouched {
        t,
        agent: RUNNER,
        base: 1,
        holding_ball: false,
    });
    (sim.r[1].s, sim.r[1].v) = (BASE_L, 0.0);
    assert!(!sim.owes_retouch(1));
    assert!(sim.holder_options(FIRST_BASEMAN).is_empty());
    // Off again, for second, he is the play at second.
    (sim.r[1].s, sim.r[1].v, sim.r[1].direction) = (BASE_L + 8.0, 6.0, 1.0);
    assert!(
        sim.holder_options(FIRST_BASEMAN)
            .iter()
            .all(|o| o.base == 2)
    );
}

/// Plays a throw in the air on until `receiver` makes the appeal: when he did, and how far from
/// the bag he was as he took the ball.
fn play_to_the_appeal(sim: &mut Sim, receiver: usize, base: u8) -> (f64, f64) {
    let (id, bag) = (sim.f[receiver].id, base_pos(base));
    let mut taken_at_m = None;
    for _ in 0..240 {
        sim.update_thrown();
        sim.try_captures();
        if taken_at_m.is_none() && matches!(sim.ball, Ball::Held { by } if by == receiver) {
            taken_at_m = Some((sim.f[receiver].pos - bag).norm());
        }
        sim.holder_act();
        let touched = sim.out.facts.iter().find_map(|f| match *f {
            Input::BaseTouched {
                t,
                agent,
                holding_ball: true,
                ..
            } if agent == id => Some(t),
            _ => None,
        });
        if let Some(t) = touched {
            return (t, taken_at_m.expect("he took it"));
        }
        sim.move_fielders();
        sim.t += DT;
    }
    panic!("base {base}: no appeal");
}

/// The appeal is made when the man with the ball touches the bag, so a throw to a man still
/// short of it is not over when he catches it (Codex PR #620 review).
#[test]
fn an_appeal_throw_is_timed_to_the_receivers_touch_of_the_bag() {
    let mut short_of_the_bag = 0;
    for (by, base) in [(FIRST_BASEMAN, 1), (3, 2), (4, 3)] {
        for off_bag in [-1.45, -1.25, -1.0, 1.0, 1.25, 1.45] {
            let fx = fixture(&[(RUNNER, base)]);
            let mut inp = input(&fx, runners(fx.st.batter, base));
            for a in inp.fattrs.iter_mut() {
                a.arm_sigma = 0.0;
            }
            let mut st = fx.st.clone();
            let mut sim = after_the_catch(&inp, &mut st, (by, base), (6.0, 6.0, 0.0));
            // Set long ago: he throws at once, so his two estimates are of this throw.
            sim.f[by].up_at = sim.t - 5.0;
            let bag = base_pos(base);
            let throw = |sim: &Sim| {
                let options = sim.holder_options(by);
                *options.iter().find(|o| !o.carry).expect("a throw there")
            };
            let receiver = throw(&sim).receiver;
            let across = Vec3::new(-bag.y, bag.x, 0.0).normalized();
            let fd = &mut sim.f[receiver];
            (fd.pos, fd.vel, fd.target) = (bag + across * off_bag, Vec3::ZERO, bag);
            let estimate = throw(&sim);
            assert_eq!((estimate.receiver, estimate.through), (receiver, false));

            sim.throw_to(by, bag, base, receiver, false, 1.0);
            let (touched, taken_at_m) = play_to_the_appeal(&mut sim, receiver, base);
            let case = format!("base {base}, receiver {off_bag} m off the bag");
            short_of_the_bag += u32::from(taken_at_m >= BAG_TOUCH_M);
            for at in [estimate.ball_at, estimate.set_ball_at] {
                assert!(
                    at >= touched - 2.0 * DT && at <= touched + 0.15,
                    "{case}: the holder expects the out at {at:.3}, it is made at {touched:.3}"
                );
            }
        }
    }
    assert!(
        short_of_the_bag >= 9,
        "only {short_of_the_bag} throws taken short of the bag"
    );
}

/// How hard he throws to double a runner off goes by the same timing as the choice of play: no
/// tag, and the out made when the man taking it is on the bag (Codex PR #620 review). The thrower
/// is the pitcher: an infielder throws to a base as he always does (`throwing::infield_share`).
#[test]
fn an_appeal_is_thrown_no_harder_than_the_bag_touch_needs() {
    let (mut eased, mut full, mut full_short_of_the_bag) = (0, 0, 0);
    for (by, base) in [(0, 1), (0, 2), (0, 3)] {
        let fx = fixture(&[(RUNNER, base)]);
        let mut inp = input(&fx, runners(fx.st.batter, base));
        for a in inp.fattrs.iter_mut() {
            a.arm_sigma = 0.0;
        }
        let bag = base_pos(base);
        // Away from the runner.
        let aside = Vec3::new(bag.y, -bag.x, 0.0).normalized();
        for from_bag in [8.0, 12.0, 20.0] {
            for short in [0.0, 1.45] {
                // He is set and throws at once; the man taking it is `short` m from the bag.
                let place = |sim: &mut Sim| {
                    sim.f[by].up_at = sim.t - 5.0;
                    let options = sim.holder_options(by);
                    let throw = options.iter().find(|o| !o.carry).expect("a throw there");
                    let (receiver, runner_at) = (throw.receiver, throw.runner_at);
                    let fd = &mut sim.f[receiver];
                    (fd.pos, fd.vel, fd.target) = (bag + aside * short, Vec3::ZERO, bag);
                    (receiver, runner_at)
                };
                // When the appeal is made on a throw at `effort`, played out.
                let made_at = |effort: f64| {
                    let mut st = fx.st.clone();
                    let mut sim = after_the_catch(&inp, &mut st, (by, base), (from_bag, 6.0, 0.0));
                    let (receiver, _) = place(&mut sim);
                    sim.throw_to(by, bag, base, receiver, false, effort);
                    play_to_the_appeal(&mut sim, receiver, base).0
                };
                let (easy, hard) = (made_at(throwing::EFFORT_MIN), made_at(1.0));
                for step in 2..=100 {
                    let off = f64::from(step) * 0.1;
                    let mut st = fx.st.clone();
                    let mut sim = after_the_catch(&inp, &mut st, (by, base), (from_bag, off, 0.0));
                    let (_, runner_at) = place(&mut sim);
                    sim.holder_act();
                    if sim.out.released.is_empty() {
                        continue;
                    }
                    let effort = *sim.out.effort.last().expect("he threw");
                    let case = format!(
                        "base {base}, from {from_bag} m, receiver {short} m short, \
                         runner back at {runner_at:.3}, easy throw {easy:.3}, hard {hard:.3}"
                    );
                    // His estimate is of the ball at the bag, plus a moment: the man there
                    // gloves it a little sooner, so allow for that as the test above does.
                    if runner_at - easy >= SAFE_MARGIN_S + 0.15 {
                        eased += 1;
                        assert!(
                            (effort - throwing::EFFORT_MIN).abs() < 1e-9,
                            "{case}: an easy throw will do, he threw at {effort}"
                        );
                    }
                    if runner_at - hard <= SAFE_MARGIN_S - 0.1 {
                        full += 1;
                        full_short_of_the_bag += u32::from(short > 0.0);
                        assert!(
                            (effort - 1.0).abs() < 1e-9,
                            "{case}: no time to spare, he threw at {effort}"
                        );
                    }
                }
            }
        }
    }
    assert!(
        eased > 0 && full > 0 && full_short_of_the_bag > 0,
        "eased {eased}, full {full}, full with the man short of the bag {full_short_of_the_bag}"
    );
}

/// Hard liners at and beside the first baseman holding a runner on first, each played out in
/// full with its own reads, given to `see`.
fn liners_at_first(mut see: impl FnMut(&LiveInput, LiveOutput)) {
    let fx = fixture(&[(RUNNER, 1)]);
    for play in 0..12 {
        for beside in [-1.5, -0.75, 0.0, 0.75, 1.5] {
            let mut inp = input(&fx, runners(fx.st.batter, 1));
            inp.play = play;
            let mut st = fx.st.clone();
            let at = new_sim(&inp, &mut st).f[FIRST_BASEMAN].pos;
            let along = at.normalized();
            let aim = at + Vec3::new(along.y, -along.x, 0.0) * beside;
            let dir = Vec3::new(aim.x, aim.y, 0.0).normalized();
            inp.ball = BallState {
                r: Vec3::new(0.0, 0.5, 0.9),
                v: dir * 42.0 + Vec3::new(0.0, 0.0, 3.6),
                w: Vec3::ZERO,
            };
            let mut st = fx.st.clone();
            let out = simulate_live(&inp, &mut st);
            see(&inp, out);
        }
    }
}

/// He used to turn for the mound with the ball, and nearly every runner walked back.
#[test]
fn a_first_baseman_who_catches_a_liner_by_the_bag_doubles_the_runner_off() {
    let (mut caught, mut doubled) = (0, 0);
    liners_at_first(|inp, out| {
        let first = out.secured.first().map(|&(_, id)| id);
        let is_catch = out.events.iter().any(|e| matches!(e, Event::Catch { .. }));
        if !is_catch || first != Some(inp.fielders[FIRST_BASEMAN]) || !out.dives.is_empty() {
            return;
        }
        caught += 1;
        doubled += u32::from(
            out.events
                .iter()
                .any(|e| matches!(e, Event::RunnerOut { runner: RUNNER, .. })),
        );
    });
    assert!(caught >= 20, "only {caught} catches on his feet");
    assert!(doubled * 2 >= caught, "doubled off {doubled} of {caught}");
}

/// Under a ball in the air a man keeps short of his spot by his doubt about where it comes
/// down. With the ball in his glove that is over, or he stops short of the bag he runs to.
#[test]
fn a_catch_ends_the_doubt_about_where_the_ball_comes_down() {
    use std::cell::RefCell;
    use std::rc::Rc;
    // (the doubt he had going for the ball, plays he caught it in doubt, any he kept)
    let seen: Rc<RefCell<(f64, u32, Vec<f64>)>> = Rc::default();
    let s2 = seen.clone();
    ISO_HOOK.with(|h| {
        *h.borrow_mut() = Some(Box::new(move |sim: &Sim<'_>, step: &'static str| {
            let mut s = s2.borrow_mut();
            let doubt = sim.f[FIRST_BASEMAN].doubt();
            if matches!(sim.ball, Ball::Free { .. }) {
                s.0 = doubt;
            } else if step == "holder_act"
                && matches!(sim.ball, Ball::Held { by: FIRST_BASEMAN })
                && s.0 > 0.1
            {
                s.0 = 0.0;
                s.1 += 1;
                if doubt > 0.0 {
                    s.2.push(doubt);
                }
            }
        }));
    });
    liners_at_first(|_, _| {});
    ISO_HOOK.with(|h| *h.borrow_mut() = None);
    let seen = seen.borrow();
    assert!(seen.1 > 0, "he was never in doubt");
    assert!(
        seen.2.is_empty(),
        "still in doubt after {} of {} catches: {:?} m",
        seen.2.len(),
        seen.1,
        seen.2
    );
}

/// Drifting off the bag as he takes a liner, he plants and pushes straight back to it, and he
/// knows how long that takes. Out of a full run he brakes as anyone does.
#[test]
fn a_man_with_a_runner_to_double_off_plants_to_turn_back_to_the_bag() {
    let fx = fixture(&[(RUNNER, 1)]);
    let inp = input(&fx, runners(fx.st.batter, 1));
    let bag = base_pos(1);
    for (speed, plants) in [(1.0, true), (2.0, true), (2.9, true), (4.5, false)] {
        let mut st = fx.st.clone();
        let mut sim = after_the_catch(&inp, &mut st, (FIRST_BASEMAN, 1), (2.5, 7.0, 0.0));
        sim.f[FIRST_BASEMAN].vel = (sim.f[FIRST_BASEMAN].pos - bag).normalized() * speed;
        sim.holder_act();
        assert_eq!(sim.f[FIRST_BASEMAN].carry_to, Some(1), "at {speed} m/s");
        // Getting there, and his estimate of it, against a man who only brakes.
        let mut braking = sim.f[FIRST_BASEMAN].clone();
        braking.turn_back_mps2 = BRAKE;
        let expects = |fd: &Fielder| run_time_to(inp.field, fd, bag, 0.6);
        let sooner = expects(&braking) - expects(&sim.f[FIRST_BASEMAN]);
        sim.move_fielders();
        let lost = speed - sim.f[FIRST_BASEMAN].vel.norm();
        let hardest = if plants { sim.plant_mps2() } else { BRAKE };
        assert!(
            (lost - (hardest * DT).min(speed)).abs() < 1e-6,
            "at {speed} m/s he lost {lost} in a tick"
        );
        let takes = |fd: &Fielder| {
            let (mut fd, mut t) = (fd.clone(), 0.0);
            while (fd.pos - bag).norm() > 0.6 {
                (fd.pos, fd.vel) = fielder_step(&fd, sim.t, inp.t_contact);
                t += DT;
                assert!(t < 5.0, "at {speed} m/s he never gets there");
            }
            t
        };
        (braking.pos, braking.vel) = fielder_step(&braking, sim.t, inp.t_contact);
        let gained = takes(&braking) - takes(&sim.f[FIRST_BASEMAN]);
        assert!(gained > 0.0, "at {speed} m/s he gains nothing");
        assert!(
            (sooner - gained).abs() < 0.05,
            "at {speed} m/s he expects to gain {sooner:.3} s, he gains {gained:.3}"
        );
    }
}

/// The hard plant is for the man with the ball and a runner to double off, nobody else, and
/// it ends with the play.
#[test]
fn only_a_man_with_a_runner_to_double_off_plants_so() {
    let fx = fixture(&[(RUNNER, 1)]);
    let inp = input(&fx, runners(fx.st.batter, 1));
    let mut st = fx.st.clone();
    let mut sim = after_the_catch(&inp, &mut st, (FIRST_BASEMAN, 1), (2.5, 7.0, 0.0));
    sim.holder_act();
    for (i, f) in sim.f.iter().enumerate() {
        assert_eq!(
            f.turn_back_mps2 > BRAKE,
            i == FIRST_BASEMAN,
            "fielder {}",
            i + 1
        );
    }
    let t = sim.t;
    sim.emit(Input::BaseTouched {
        t,
        agent: RUNNER,
        base: 1,
        holding_ball: false,
    });
    (sim.r[1].s, sim.r[1].v) = (BASE_L, 0.0);
    sim.holder_act();
    assert_eq!(
        sim.f[FIRST_BASEMAN].turn_back_mps2, BRAKE,
        "he is back: no play"
    );
}
