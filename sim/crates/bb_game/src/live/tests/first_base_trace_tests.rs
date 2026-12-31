use super::*;
use crate::game::{Game, simulate_game};
use crate::live::first_base_trace::{capture, without_capture};

#[test]
fn stores_the_executed_throw_and_only_the_receivers_first_noisy_look() {
    let mut fx = fixture(&[]);
    fx.env.wind = Vec3::new(-1.0, 2.0, 0.0);
    fx.field.wet = true;
    let inp = input(&fx, vec![d24_batter(&fx)]);
    let mut st = fx.st.clone();
    let mut sim = new_sim(&inp, &mut st);
    let bag = base_pos(1);
    sim.t = 2.5;
    sim.emit(Input::BallTouched {
        t: 1.0,
        what: Touch::Ground { x: -5.0, y: 12.0 },
    });
    let from = bag - Vec3::X * 30.0;
    held_at(&mut sim, 5, from);
    sim.emit(Input::GloveSecured {
        t: 1.9,
        fielder: sim.f[5].id,
        x: from.x,
        y: from.y,
    });
    sim.f[2].pos = bag;
    sim.f[2].vel = Vec3::X * BAG_SET_MPS;
    sim.r[0].s = BASE_L - 11.0;
    sim.r[0].v = 7.1;
    let release = sim.t;
    let ((flight, seen, when), rows) = capture(|| {
        sim.throw_to(5, bag, 1, 2, false, 1.0);
        let Ball::Thrown {
            path,
            read_err,
            next_read,
            ..
        } = &sim.ball
        else {
            panic!("no throw")
        };
        let (flight, err, when) = (path.clone(), *read_err, *next_read);
        sim.t = when - DT;
        sim.receiver_reads();
        sim.t = when;
        sim.f[2].pos = bag + Vec3::Y * 0.12;
        sim.f[2].vel = Vec3::ZERO;
        sim.r[0].s += 1.5;
        let ((r, v), _) = sim.throw_look(2, err, release);
        let seen = BallState {
            r,
            v,
            w: sim.expected_spin(v),
        };
        sim.receiver_reads();
        sim.t += RECEIVE_REPLAN_S + DT;
        sim.receiver_reads();
        (flight, seen, when)
    });
    let [a] = rows.as_slice() else {
        panic!("expected one release")
    };
    assert_eq!((a.t, a.ordinal, a.batter), (release, 1, fx.st.batter));
    assert_eq!((a.inning, a.half), (fx.st.inning, fx.st.half));
    assert_eq!((a.thrower, a.receiver), (sim.f[5].id, sim.f[2].id));
    assert_eq!((a.env, a.field), (fx.env, fx.field));
    assert_eq!(a.ball, flight.first().s);
    assert_eq!(a.path.knots, flight.knots);
    assert_eq!(a.player, sim.f[2].a);
    assert_eq!(a.receiver_pos, bag);
    assert!(a.set_at_release() && a.fair_grounder && !a.relay);
    let runner = a.runner.unwrap();
    assert!(runner.forced && !runner.touched_first);
    assert_eq!(runner.s, BASE_L - 11.0);
    let read = a.read.unwrap();
    assert_eq!((read.t, read.seen), (when, seen));
    assert_ne!((seen.r, seen.v), flight.at(when));
    assert_eq!(read.receiver_pos, sim.f[2].pos);
    assert_eq!(read.receiver_vel, sim.f[2].vel);
    assert_eq!(read.runner.unwrap().s, sim.r[0].s);
    assert_eq!(a.estimates.len(), 2);
    assert_eq!(a.estimates[0].t, when);
    assert!(a.estimates[1].t > when);
}

#[test]
fn includes_later_throws_relays_and_other_receivers_even_without_a_read() {
    let fx = fixture(&[(5, 1)]);
    let extra = RunnerIn {
        id: 5,
        base: 1,
        ..d24_batter(&fx)
    };
    let inp = input(&fx, vec![d24_batter(&fx), extra]);
    let mut st = fx.st.clone();
    let mut sim = new_sim(&inp, &mut st);
    let (_, rows) = capture(|| {
        sim.t = 2.0;
        held_at(&mut sim, 5, Vec3::new(-10.0, 32.0, 0.0));
        sim.throw_to(5, base_pos(2), 2, 3, false, 1.0);
        sim.t = 3.0;
        held_at(&mut sim, 3, base_pos(2));
        sim.throw_to(3, Vec3::new(12.0, 27.0, 0.0), 1, 2, true, 1.0);
        sim.t = 4.0;
        held_at(&mut sim, 2, Vec3::new(12.0, 27.0, 0.0));
        sim.f[0].pos = base_pos(1);
        sim.f[0].vel = Vec3::X * (BAG_SET_MPS + 0.01);
        sim.throw_to(2, base_pos(1), 1, 0, false, 1.0);
    });
    let [relay, feed] = rows.as_slice() else {
        panic!("expected both legs")
    };
    assert!(relay.relay && !feed.relay);
    assert_eq!((relay.ordinal, feed.ordinal), (2, 3));
    assert_eq!(feed.receiver, sim.f[0].id);
    assert!(!feed.set_at_release());
    assert!(
        rows.iter()
            .all(|a| a.other_runners == 1 && a.read.is_none())
    );
}

#[test]
fn excludes_alternate_plays_and_restores_the_trace_after_unwinding() {
    let throw = || {
        let fx = fixture(&[]);
        let inp = input(&fx, vec![d24_batter(&fx)]);
        let mut st = fx.st.clone();
        let mut sim = feed_to_the_pitcher(&inp, &mut st, 14.0, 0.5, 2.0);
        sim.throw_to(2, base_pos(1), 1, 0, false, 1.0);
    };
    let (_, rows) = capture(|| {
        throw();
        without_capture(throw);
        std::thread::spawn(throw).join().unwrap();
        let interrupted = std::panic::catch_unwind(|| {
            capture(|| {
                throw();
                panic!("interrupted diagnostic");
            })
        });
        assert!(interrupted.is_err());
        throw();
    });
    assert_eq!(rows.len(), 2);
    assert!(capture(|| ()).1.is_empty());
}

#[test]
fn recording_and_tracing_leave_game_logs_and_live_reads_unchanged() {
    let traced = |seed, record| {
        let mut game = Game::new(seed, record);
        let mut attempts = Vec::new();
        loop {
            let (pitch, rows) = capture(|| game.step_pitch());
            let Some(pitch) = pitch else { break };
            for a in rows {
                assert_eq!((a.seed, a.play, a.batter), (seed, pitch.play, pitch.batter));
                let thrower = pitch
                    .facts
                    .iter()
                    .filter_map(|f| match *f {
                        Input::BallReleasedFromGlove {
                            fielder,
                            kind: ReleaseKind::Throw,
                            ..
                        } => Some(fielder),
                        _ => None,
                    })
                    .nth(a.ordinal - 1);
                assert_eq!(thrower, Some(a.thrower));
                if let Some(read) = a.read {
                    assert!(read.t >= a.t + a.player.reaction);
                    assert!(read.t - a.t - a.player.reaction <= DT + 1e-9);
                }
                attempts.push(a);
            }
        }
        (game.finish(), attempts)
    };
    let mut reads = 0;
    for seed in 0..5 {
        let plain = simulate_game(seed);
        let (hidden, a) = traced(seed, false);
        let (recorded, b) = traced(seed, true);
        assert_eq!(plain.log, hidden.log);
        assert_eq!(plain.log, recorded.log);
        assert_eq!(a.len(), b.len());
        for (x, y) in a.iter().zip(&b) {
            assert_eq!((x.play, x.ordinal), (y.play, y.ordinal));
            assert_eq!(x.path.knots, y.path.knots);
            assert_eq!(x.runner, y.runner);
            assert_eq!(x.read, y.read);
            assert_eq!(x.estimates, y.estimates);
            reads += usize::from(x.read.is_some());
        }
        if reads > 0 {
            break;
        }
    }
    assert!(reads > 0, "found no live throws to first with a read");
}

#[test]
fn projected_race_uses_the_original_throw_without_live_calls_or_later_reads() {
    use crate::live::first_base_trace::compare::{Dimensions, GameEvidence};
    let mut checked = 0;
    for seed in 0..10 {
        let mut game = Game::new(seed, false);
        loop {
            let (pitch, attempts) = capture(|| game.step_pitch());
            let Some(step) = pitch else { break };
            for mut a in attempts {
                let evidence = GameEvidence::for_throw(&a, &step).expect("matched live release");
                if evidence.out == Some(true) {
                    assert!(evidence.force.is_some() || evidence.tag.is_some());
                } else if evidence.out == Some(false) {
                    assert!(evidence.runner.is_some());
                }
                let dims = Dimensions::default();
                let Ok(e) = a.evaluate(dims) else { continue };
                checked += 1;
                assert_eq!(e.trial.player.reaction, a.read.unwrap().t - a.t);
                let runner = a.runner.unwrap();
                let full_eta = bb_agents::running::accel_time(
                    BASE_L - runner.s,
                    runner.speed,
                    runner.vmax,
                    runner.tau,
                );
                assert!(
                    (e.trial.runner_distance / e.trial.runner_speed + DT - full_eta).abs() < 1e-8
                );
                let crossing = e.play.facts.crossing;
                for t in [0., 0.5 * crossing, crossing] {
                    let p = e.play.frame(t).unwrap().ball + base_pos(1);
                    assert!((p - a.path.at(t + a.t).0).norm() < 1e-8);
                }
                a.estimates.clear();
                let again = a.evaluate(dims).unwrap().play.facts;
                assert_eq!(again.pocket_error, e.play.facts.pocket_error);
                assert_eq!(again.runner_touch, e.play.facts.runner_touch);
                assert_eq!(again.out, e.play.facts.out);
                a.receiver_vel = Vec3::X * (BAG_SET_MPS + 0.1);
                assert_eq!(a.evaluate(dims).err(), Some("receiver still approaching"));
                a.other_runners = 1;
                assert_eq!(a.evaluate(dims).err(), Some("other runners"));
            }
        }
        if checked > 0 {
            break;
        }
    }
    assert!(checked > 0, "no comparable game attempts");
}

#[test]
fn game_evidence_requires_the_deciding_touch_on_this_throw() {
    use crate::live::first_base_trace::compare::GameEvidence;
    use crate::umpire::OutCall;
    let mut game = Game::new(0, false);
    loop {
        let (step, attempts) = capture(|| game.step_pitch());
        let Some(mut step) = step else {
            panic!("no live throws to check")
        };
        if attempts.is_empty() {
            continue;
        }
        let play = step.play;
        for mut a in attempts {
            // Give the real pitch a controlled sequence of throws and calls.
            a.ordinal = 1;
            let release = |dt| Input::BallReleasedFromGlove {
                t: a.t + dt,
                fielder: a.thrower,
                kind: ReleaseKind::Throw,
                infielder: true,
            };
            let touch = |dt| Input::BaseTouched {
                t: a.t + dt,
                agent: a.batter,
                base: 1,
                holding_ball: false,
            };
            let tag = Input::TagContact {
                t: a.t + 0.5,
                fielder: a.receiver,
                runner: a.batter,
                holding_ball: true,
            };
            step.calls = vec![OutCall {
                t_out: a.t + 0.5,
                runner: a.batter,
                base: 1,
                margin_s: 0.,
                at: base_pos(1),
            }];
            step.facts = vec![release(0.), release(0.25), tag.clone(), touch(1.)];
            assert_eq!(
                GameEvidence::for_throw(&a, &step),
                Some(GameEvidence::default())
            );
            step.facts = vec![release(0.), tag.clone()];
            let out = GameEvidence::for_throw(&a, &step).unwrap();
            assert_eq!(out.out, Some(true));
            assert!(out.tag.is_some() && out.runner.is_none() && out.force.is_none());
            step.facts.insert(1, touch(0.25));
            assert_eq!(GameEvidence::for_throw(&a, &step).unwrap().out, Some(false));
            step.calls[0].base = 2;
            step.facts = vec![release(0.), tag];
            assert_eq!(GameEvidence::for_throw(&a, &step).unwrap().out, None);
            step.play += 1;
            assert_eq!(GameEvidence::for_throw(&a, &step), None);
            step.play = play;
        }
        return;
    }
}
