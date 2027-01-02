use super::*;
use crate::body::geometry;
use crate::game::Game;
use first_base_contact::{CLOSE_S, Kind};
use first_base_motion::{Frame, Pair};
use first_base_trace::capture;

// A real live possession and release. Vary the subsequent throw and
// plant independently. The rules engine never gets a preselected call.
pub(super) fn receive(sim: &mut Sim<'_>, height: f64) -> Frame {
    let bag = base_pos(1);
    sim.physical_first_base = true;
    sim.t = 2.5;
    sim.emit(Input::BallTouched {
        t: 1.,
        what: Touch::Ground { x: 0., y: 30. },
    });
    let from = bag - Vec3::X * 27.;
    held_at(sim, 5, from);
    sim.emit(Input::GloveSecured {
        t: 1.9,
        fielder: sim.f[5].id,
        x: from.x,
        y: from.y,
    });
    sim.f[2].pos = bag;
    sim.r[0].s = BASE_L - 9.;
    sim.bodies = Pair::start(sim);
    sim.advance_bodies();
    let a = sim.bodies.as_ref().unwrap().track.last.unwrap();
    sim.throw_to(5, bag, 1, 2, false, 1.);
    assert!(sim.physical_flight());
    let pocket = bag + a.receiver_pose.unwrap().pocket;
    let n = a.glove_normal.unwrap();
    sim.launch_throw(
        BallState {
            r: pocket + n * 0.25 + Vec3::Z * height,
            v: -n * 31.,
            w: Vec3::ZERO,
        },
        bag,
        1,
        2,
        false,
    );
    a
}

fn tick(sim: &mut Sim<'_>, a: Frame, dt: f64, setup: impl FnOnce(&mut Frame)) -> Frame {
    sim.t += dt;
    let mut b = Frame {
        t: sim.t,
        in_pocket: false,
        ..a
    };
    setup(&mut b);
    let track = &sim.bodies.as_ref().unwrap().track;
    sim.resolve_first(&a, &mut b, track.receiver, track.runner);
    sim.bodies.as_mut().unwrap().track.last = Some(b);
    b
}

#[test]
fn a_late_decision_to_take_second_carries_the_sprint_through_first() {
    let fx = fixture(&[]);
    let inp = input(&fx, vec![d24_batter(&fx)]);
    for (speed, prior) in [(6.5, 0), (8., 0), (8., 1), (9.5, 1)] {
        let mut st = fx.st.clone();
        let mut sim = new_sim(&inp, &mut st);
        receive(&mut sim, 0.);
        let line = geometry::BAG_AXIS;
        let toward_second = Vec3::Z.cross(line);
        sim.set_free(BallState {
            r: base_pos(1) - toward_second * 1.5 + Vec3::Z * sim.inp.env.ball.radius,
            v: -toward_second * 25.,
            w: Vec3::ZERO,
        });
        for f in &mut sim.f {
            f.pos = Vec3::new(-60., 60., 0.);
        }
        let r = &mut sim.r[0];
        r.s = BASE_L - 0.04;
        r.last_base = prior;
        r.goal = 1;
        r.vmax = speed;
        r.v = speed;
        r.looked = (sim.out.secured.len(), sim.out.released.len());
        let start = sim.runner_pos(&sim.r[0]);
        sim.bodies
            .as_mut()
            .unwrap()
            .track
            .last
            .as_mut()
            .unwrap()
            .runner_root = start - base_pos(1);
        sim.t += DT;
        sim.move_runners();
        assert_eq!(sim.r[0].goal, 2);
        assert_eq!(sim.r[0].last_base, prior);
        assert!(sim.race.as_ref().unwrap().evidence.runner_touch.is_none());
        assert!(!sim.out.facts.iter().any(|f| matches!(
            f,
            Input::BaseTouched {
                base: 1,
                holding_ball: false,
                ..
            }
        )));
        let before = sim.runner_pos(&sim.r[0]);
        let step = before - start;
        assert!((step - line * speed * DT).norm() < 1e-8);
        assert!((sim.r[0].off_line.unwrap().1 - line * speed).norm() < 1e-8);
        sim.step_off_line(0);
        let delta = sim.runner_pos(&sim.r[0]) - before;
        assert!(delta.dot(line) > (speed - BRAKE * DT) * DT * 0.99);
        assert!(delta.dot(toward_second) > 0.);
        assert!(delta.dot(toward_second) < delta.dot(line) * 0.1);
        for _ in 0..360 {
            if sim.r[0].off_line.is_none() {
                break;
            }
            sim.step_off_line(0);
        }
        assert!(sim.r[0].off_line.is_none() && sim.r[0].s > BASE_L);
    }
}

#[test]
fn a_shin_check_on_the_walk_back_only_transfers_momentum_when_closing() {
    check_return_impulse(false);
}

#[test]
fn a_shin_check_on_the_turn_back_only_transfers_momentum_when_closing() {
    check_return_impulse(true);
}

fn check_return_impulse(turn_back: bool) {
    let fx = fixture(&[]);
    let inp = input(&fx, vec![d24_batter(&fx)]);
    let line = geometry::BAG_AXIS;
    for closing in [false, true] {
        let mut st = fx.st.clone();
        let mut sim = new_sim(&inp, &mut st);
        let mut f = receive(&mut sim, 0.);
        let r = &mut sim.r[0];
        r.goal = 1;
        f.runner_root = line * 0.8;
        f.runner_velocity = -line * 2.5;
        if turn_back {
            r.s = BASE_L + 0.01;
            r.off_line = Some((base_pos(1) + f.runner_root, f.runner_velocity));
        } else {
            r.s = BASE_L;
            r.overrun = OverrunPhase::Back;
            r.over_m = 0.8;
            r.v = 2.5;
        }
        // Isolate the two lower legs. Move the receiver faster in
        // the same direction in the separating trial.
        use crate::body::{Skeleton, locomotion::Locomotion};
        let body = Skeleton::new(1.8, 1., bb_observe::Hand::Right).unwrap();
        f.runner_pose = Locomotion::new(body, f.runner_root, -line).runner_pose();
        let mut receiver = Locomotion::new(body, Vec3::ZERO, line).runner_pose();
        // Keep the knees apart and bring only the ankles within
        // the sum of the two shin radii.
        let ankle = line * 0.365 + Vec3::Z * 0.1;
        receiver.receiving.ankle = ankle;
        f.runner_pose.throwing.ankle = ankle + line * 0.07;
        f.receiver_pose = Some(receiver);
        f.receiver_velocity = if closing { Vec3::ZERO } else { -line * 3. };
        let track = &mut sim.bodies.as_mut().unwrap().track;
        track.last = Some(f);
        let (mr, mf) = (track.runner.mass, track.receiver.mass);
        let hit = track.body_impulse(&f);
        assert_eq!(hit.dot(line) > 0., closing);
        sim.f[2].vel = f.receiver_velocity;
        let pos = sim.f[2].pos;
        sim.first_contact_step();
        let push = sim.f[2].vel - f.receiver_velocity;
        assert!((push * mf + hit).norm() < 1e-9);
        if closing {
            sim.f[2].target = pos;
            let (next, velocity) = sim.first_step_clear(sim.t).unwrap();
            assert!((next - pos).dot(push) > 0.);
            assert!((velocity - push).norm() <= no_hurry::EASE_MPS2 * DT + 1e-9);
        } else {
            assert_eq!(push, Vec3::ZERO);
        }
        if turn_back {
            let (pos, velocity) = sim.r[0].off_line.unwrap();
            assert_eq!(pos, base_pos(1) + f.runner_root);
            assert!(((velocity - f.runner_velocity) * mr - hit).norm() < 1e-9);
            sim.step_off_line(0);
            assert!((sim.runner_pos(&sim.r[0]) - base_pos(1)).norm() < 0.8);
        } else {
            assert!(((2.5 - sim.r[0].v) * mr - hit.dot(line)).abs() < 1e-9);
            sim.step_overrun(0);
            assert_eq!(sim.r[0].over_m > 0.8 - 2.5 * DT, closing);
        }
        assert_eq!(sim.r[0].last_base, 0);
    }
}

#[test]
fn force_and_tag_positions_use_the_deciding_instant_even_without_recording() {
    let fx = fixture(&[]);
    for record in [false, true] {
        for tag in [false, true] {
            let mut inp = input(&fx, vec![d24_batter(&fx)]);
            inp.record = record;
            let mut st = fx.st.clone();
            let mut sim = new_sim(&inp, &mut st);
            let a = receive(&mut sim, 0.);
            let mut b = tick(&mut sim, a, DT, |_| {});
            if tag {
                b = tick(&mut sim, b, DT, |f| {
                    f.receiver.left.sole.z += 0.04;
                    f.receiver.right.sole.z += 0.04;
                });
            }
            let c = tick(&mut sim, b, DT, |f| {
                f.runner_root += geometry::BAG_AXIS * 0.135;
                f.receiver_root += Vec3::X * 0.04;
                if tag {
                    f.runner_pose.throwing.wrist = f.receiver_pose.unwrap().pocket;
                }
            });
            let call = sim.out.calls.last().unwrap();
            let u = (call.t_out - b.t) / DT;
            assert!(u > 0. && u < 1.);
            let at = |a: Vec3, b| base_pos(1) + a.lerp(b, u);
            assert!((call.at - at(b.runner_root, c.runner_root)).norm() < 1e-9);
            let receiver = sim.out.fielders_at_calls.last().unwrap()[2].1;
            assert!((receiver - at(b.receiver_root, c.receiver_root)).norm() < 1e-9);
        }
    }
}

#[test]
fn the_pocket_must_close_and_the_shoe_must_still_be_on_first() {
    let fx = fixture(&[]);
    let inp = input(&fx, vec![d24_batter(&fx)]);
    for lift in [false, true] {
        let mut st = fx.st.clone();
        let mut sim = new_sim(&inp, &mut st);
        let a = receive(&mut sim, 0.);
        let b = tick(&mut sim, a, DT, |_| {});
        let hit = sim.race.as_ref().unwrap().evidence.hit.unwrap();
        assert_eq!(hit.kind, Kind::Pocket);
        assert!(b.in_pocket && !b.held);
        assert!(!sim.r[0].out);
        assert!(!sim.out.secured.iter().any(|(_, id)| *id == sim.f[2].id));
        let c = tick(&mut sim, b, DT, |f| {
            if lift {
                f.receiver.left.sole.z += 0.03;
                f.receiver.right.sole.z += 0.03;
            }
        });
        assert!(c.held && c.in_pocket);
        assert_eq!(c.ball, c.receiver_pose.unwrap().pocket);
        let race = sim.race.as_ref().unwrap().evidence;
        assert_eq!(race.control, Some(hit.t + CLOSE_S));
        assert_eq!(sim.r[0].out, !lift);
        if lift {
            assert_eq!(race.receiver_touch, None);
            sim.holder_act();
            assert!(
                !sim.r[0].out,
                "standing at the centre cannot manufacture a touch"
            );
            let d = tick(&mut sim, c, DT, |f| {
                f.receiver.left.sole.z = geometry::BAG_TOP
            });
            assert_eq!(
                sim.race.as_ref().unwrap().evidence.receiver_touch,
                Some(d.t)
            );
        }
        assert!(sim.r[0].out);
        assert!(sim.out.events.iter().any(|e| matches!(
            e,
            Event::RunnerOut {
                kind: OutKind::Force,
                base: 1,
                ..
            }
        )));
    }
}

#[test]
fn a_held_plant_after_a_missed_bag_survives_the_running_handoff() {
    let fx = fixture(&[]);
    for record in [false, true] {
        for past in [0.79, 0.81] {
            for (prior, lands) in [(false, true), (true, true), (false, false)] {
                let mut inp = input(&fx, vec![d24_batter(&fx)]);
                inp.record = record;
                let mut st = fx.st.clone();
                let mut sim = new_sim(&inp, &mut st);
                let mut a = receive(&mut sim, 0.);
                // Give the runner a real earlier touch in the control trial.
                if prior {
                    a.runner.right.sole = Vec3::Z * geometry::BAG_TOP;
                }
                let b = tick(&mut sim, a, DT, |f| {
                    f.runner.right.sole = Vec3::Z * (geometry::BAG_TOP + 0.1);
                });
                sim.r[0].s = BASE_L + past;
                sim.r[0].goal = 2;
                let c = tick(&mut sim, b, DT, |f| {
                    f.receiver.left.sole.z += 0.04;
                    f.receiver.right.sole.z += 0.04;
                });
                assert!(c.held && !sim.r[0].out);
                assert_eq!(sim.measuring_runner(), past < 0.8);
                let d = tick(&mut sim, c, DT, |f| {
                    if lands {
                        f.receiver.left.sole.z = geometry::BAG_TOP;
                    }
                });
                if !sim.done {
                    tick(&mut sim, d, DT, |_| {});
                }
                let race = sim.race.as_ref().unwrap().evidence;
                assert_eq!(race.runner_touch.is_some(), prior);
                assert!(race.tag.is_none());
                let touches: Vec<_> = sim
                    .out
                    .facts
                    .iter()
                    .filter_map(|fact| match fact {
                        Input::BaseTouched {
                            t,
                            agent,
                            base: 1,
                            holding_ball: true,
                        } if *agent == sim.f[2].id => Some(*t),
                        _ => None,
                    })
                    .collect();
                if lands && !prior {
                    assert_eq!(touches, [d.t]);
                    assert_eq!(race.receiver_touch, Some(d.t));
                    assert!(race.control.unwrap() < d.t);
                    assert!(sim.out.events.iter().any(|e| matches!(
                        e,
                        Event::RunnerOut {
                            kind: OutKind::Force,
                            base: 1,
                            ..
                        }
                    )));
                } else if !lands {
                    assert!(touches.is_empty());
                    assert_eq!(race.receiver_touch, None);
                }
                assert_eq!(sim.r[0].out, lands && !prior);
            }
        }
    }
}

// The throw arrives off the bag after the runner has missed first and
// moved far enough toward second for ordinary running to take over.
fn missed_first(sim: &mut Sim<'_>) -> Frame {
    let a = receive(sim, 0.);
    let b = tick(sim, a, DT, |_| {});
    sim.r[0].s = BASE_L + 1.2;
    sim.r[0].goal = 2;
    let c = tick(sim, b, DT, |f| {
        f.receiver.left.sole.z += 0.04;
        f.receiver.right.sole.z += 0.04;
    });
    assert!(c.held && !sim.measuring_runner() && !sim.r[0].out);
    assert!(sim.race.as_ref().unwrap().evidence.runner_touch.is_none());
    c
}

fn first_touches(sim: &Sim<'_>) -> Vec<(f64, bool)> {
    sim.out
        .facts
        .iter()
        .filter_map(|fact| match fact {
            Input::BaseTouched {
                t,
                base: 1,
                holding_ball,
                ..
            } => Some((*t, *holding_ball)),
            _ => None,
        })
        .collect()
}

#[test]
fn correcting_a_missed_first_compares_both_live_plants_after_handoff() {
    let fx = fixture(&[]);
    for record in [false, true] {
        for (distance, runner_first) in [(1.9, true), (1.7, false)] {
            let mut inp = input(&fx, vec![d24_batter(&fx)]);
            inp.record = record;
            let mut st = fx.st.clone();
            let mut sim = new_sim(&inp, &mut st);
            missed_first(&mut sim);
            let bag = base_pos(1);
            let axis = (base_pos(2) - bag).normalized();
            let r = &mut sim.r[0];
            r.goal = 1;
            r.v = 2.5;
            r.direction = -1.;
            r.off_line = Some((bag + axis * 1.2, -axis * 2.5));
            r.looked = (sim.out.secured.len(), sim.out.released.len());
            let fd = &mut sim.f[2];
            fd.pos = bag - axis * distance;
            fd.vel = axis * 2.5;
            fd.role = Role::Cover(1);
            fd.target = bag;
            sim.bodies = Pair::start(&sim);
            sim.advance_bodies();

            let mut runner = None;
            let mut holder = None;
            for _ in 0..90 {
                let a = sim.bodies.as_ref().unwrap().track.last.unwrap();
                sim.t += DT;
                sim.holder_act();
                sim.first_contact_step();
                sim.move_fielders();
                sim.move_runners();
                sim.advance_bodies();
                let track = &sim.bodies.as_ref().unwrap().track;
                let b = track.last.unwrap();
                let plant = |profile, defense| {
                    first_base_touch::intervals(&a, &b, profile, defense)
                        .first()
                        .map(|span| span.0)
                };
                runner = runner.or_else(|| plant(track.runner, false));
                holder = holder.or_else(|| plant(track.receiver, true));
                if sim.r[0].out || (sim.r[0].off_line.is_none() && holder.is_some()) {
                    break;
                }
            }
            let held = holder.unwrap();
            if runner_first {
                let corrected = runner.unwrap();
                assert!(corrected < held);
                assert!(!sim.r[0].out && sim.r[0].off_line.is_none());
                assert_eq!(first_touches(&sim), [(corrected, false), (held, true)]);
                assert_eq!(sim.r[0].last_base, 1);
            } else {
                assert!(runner.is_none_or(|t| held < t));
                assert!(sim.r[0].out);
                assert_eq!(first_touches(&sim), [(held, true)]);
                assert_eq!(sim.out.calls.last().unwrap().t_out, held);
            }
            let race = sim.race.as_ref().unwrap().evidence;
            assert_eq!(race.receiver_touch, holder);
            assert_eq!(race.runner_touch, runner.filter(|t| *t <= held));
        }
    }
}

#[test]
fn correcting_a_missed_first_wins_a_tie_after_handoff() {
    let fx = fixture(&[]);
    for record in [false, true] {
        let mut inp = input(&fx, vec![d24_batter(&fx)]);
        inp.record = record;
        let mut st = fx.st.clone();
        let mut sim = new_sim(&inp, &mut st);
        let mut a = missed_first(&mut sim);
        sim.r[0].goal = 1;
        a.runner.left.sole = Vec3::Z * (geometry::BAG_TOP + 0.04);
        let b = tick(&mut sim, a, DT, |f| {
            f.runner.left.sole.z = geometry::BAG_TOP;
            f.receiver.left.sole.z = geometry::BAG_TOP;
        });
        assert_eq!(first_touches(&sim), [(b.t, false), (b.t, true)]);
        assert!(!sim.r[0].out);
    }
}

#[test]
fn a_later_release_ends_the_missed_first_sweep() {
    let fx = fixture(&[]);
    for record in [false, true] {
        let mut inp = input(&fx, vec![d24_batter(&fx)]);
        inp.record = record;
        for (corrected, off_line) in [(false, true), (true, true), (false, false), (true, false)] {
            let mut st = fx.st.clone();
            let mut sim = new_sim(&inp, &mut st);
            let mut a = missed_first(&mut sim);
            sim.r[0].goal = 1;
            a.runner.left.sole = Vec3::Z * (geometry::BAG_TOP + 0.04);
            if corrected {
                a = tick(&mut sim, a, DT, |f| {
                    f.runner.left.sole.z = geometry::BAG_TOP
                });
            }
            let prior = corrected.then_some(a.t);
            sim.throw_to(2, base_pos(2), 2, 3, false, 1.);
            assert!(!sim.measuring_first_shoes());
            tick(&mut sim, a, DT, |f| {
                f.runner.left.sole.z = geometry::BAG_TOP;
                f.receiver.left.sole.z = geometry::BAG_TOP;
            });
            let evidence = sim.race.as_ref().unwrap().evidence;
            assert_eq!(evidence.runner_touch, prior);
            assert!(evidence.receiver_touch.is_none());
            // Once another throw is away, the ordinary stop supplies
            // the arrival only if the earlier sweep didn't already do so.
            sim.t += DT;
            if off_line {
                let bag = base_pos(1);
                let axis = (base_pos(2) - bag).normalized();
                sim.r[0].off_line = Some((bag + axis * 0.001, -axis));
                sim.step_off_line(0);
                assert!(sim.r[0].off_line.is_none());
            } else {
                // The path also snaps a stop within one micrometre to first.
                sim.r[0].s = BASE_L + 0.4e-6;
                sim.r[0].v = 0.;
                sim.r[0].direction = -1.;
                sim.r[0].looked = (sim.out.secured.len(), sim.out.released.len());
                sim.move_runners();
            }
            assert_eq!(sim.r[0].s, BASE_L);
            assert_eq!(first_touches(&sim), [(prior.unwrap_or(sim.t), false)]);
        }
    }
}

#[test]
fn a_read_can_reverse_a_supported_shuffle_without_changing_the_next_chase() {
    let fx = fixture(&[]);
    let inp = input(&fx, vec![d24_batter(&fx)]);
    for (reads, planted) in [(0, true), (1, true), (1, false)] {
        let mut st = fx.st.clone();
        let mut sim = new_sim(&inp, &mut st);
        receive(&mut sim, 0.);
        let track = &mut sim.bodies.as_mut().unwrap().track;
        track.reads = reads;
        let stance = &mut track.last.as_mut().unwrap().receiver;
        stance.left.planted = planted;
        stance.right.planted = false;
        let fd = &mut sim.f[2];
        fd.role = Role::Cover(1);
        fd.pos = base_pos(1) + Vec3::Y;
        fd.vel = Vec3::Y * 1.8;
        fd.target = base_pos(1) - Vec3::Y * 0.2;
        sim.move_fielders();
        let fd = &sim.f[2];
        let expected = if reads > 0 && planted {
            sim.plant_mps2()
        } else {
            BRAKE
        };
        assert!(((1.8 - fd.vel.y) / DT - expected).abs() < 1e-8);
        assert_eq!(fd.turn_back_mps2, BRAKE);
        assert!(sim.physical_flight() && !sim.closing_mitt());
    }
}

#[test]
fn on_pocket_entry_a_planted_receiver_can_brake_before_he_has_control() {
    let fx = fixture(&[]);
    let inp = input(&fx, vec![d24_batter(&fx)]);
    for planted in [true, false] {
        let mut st = fx.st.clone();
        let mut sim = new_sim(&inp, &mut st);
        let a = receive(&mut sim, 0.);
        tick(&mut sim, a, DT, |b| {
            b.receiver.left.planted = planted;
            b.receiver.right.planted = false;
        });
        assert!(sim.closing_mitt());
        let fd = &mut sim.f[2];
        fd.role = Role::Cover(1);
        fd.pos = base_pos(1) + Vec3::Y;
        fd.vel = Vec3::Y * 1.8;
        fd.target = fd.pos + Vec3::Y;
        sim.move_fielders();
        let fd = &sim.f[2];
        assert_eq!(fd.target, base_pos(1));
        let brake = (1.8 - fd.vel.y) / DT;
        let expected = if planted { sim.plant_mps2() } else { BRAKE };
        assert!((brake - expected).abs() < 1e-8, "{brake} vs {expected}");
        assert!(sim.closing_mitt());
        assert!(sim.race.as_ref().unwrap().evidence.control.is_none());
        assert!(!sim.r[0].out);
    }
}

#[test]
fn stopping_a_shuffle_after_control_requires_a_support_foot() {
    let fx = fixture(&[]);
    let inp = input(&fx, vec![d24_batter(&fx)]);
    for (left, right, speed) in [
        (true, false, 1.8),
        (false, true, 1.8),
        (false, false, 1.8),
        (true, true, STOP_REVERSE_MPS + 0.5),
    ] {
        let mut st = fx.st.clone();
        let mut sim = new_sim(&inp, &mut st);
        let a = receive(&mut sim, 0.);
        let b = tick(&mut sim, a, DT, |_| {});
        let c = tick(&mut sim, b, DT, |f| {
            for (foot, planted) in [(&mut f.receiver.left, left), (&mut f.receiver.right, right)] {
                foot.planted = planted;
                foot.sole.x += 1.;
                foot.sole.z = if planted { 0. } else { 0.1 };
            }
        });
        assert!(c.held && sim.playing_first(2));
        sim.f[2].pos = base_pos(1) + Vec3::X;
        sim.f[2].vel = Vec3::X * speed;
        sim.holder_act();
        let fd = &sim.f[2];
        assert_eq!(fd.target, base_pos(1));
        let (_, v) = fielder_step(fd, sim.t, inp.t_contact);
        let braking = (speed - v.x) / DT;
        if (left || right) && speed <= STOP_REVERSE_MPS {
            assert!(braking > BRAKE);
            assert!((braking - sim.plant_mps2()).abs() < 1e-8);
        } else {
            assert!(braking <= BRAKE + 1e-8);
        }
        assert!(!sim.r[0].out);
    }
}

#[test]
fn runner_wins_a_tie_even_with_hips_short_of_first() {
    let fx = fixture(&[]);
    let inp = input(&fx, vec![d24_batter(&fx)]);
    let mut st = fx.st.clone();
    let mut sim = new_sim(&inp, &mut st);
    let a = receive(&mut sim, 0.);
    let mut b = tick(&mut sim, a, DT, |_| {});
    let control = sim.race.as_ref().unwrap().evidence.hit.unwrap().t + CLOSE_S;
    b.runner.right.sole = Vec3::Z * (geometry::BAG_TOP + 0.02);
    let c = tick(&mut sim, b, control - b.t, |f| {
        f.runner.right.sole.z = geometry::BAG_TOP
    });
    let race = sim.race.as_ref().unwrap().evidence;
    assert_eq!(race.runner_touch, Some(c.t));
    assert_eq!(race.receiver_touch, race.runner_touch);
    assert!(!sim.r[0].out);
    assert_eq!(sim.r[0].last_base, 1);
    assert!(sim.r[0].s < BASE_L);
}

#[test]
fn held_mitt_retires_a_runner_away_from_the_bag() {
    let fx = fixture(&[]);
    let inp = input(&fx, vec![d24_batter(&fx)]);
    let mut st = fx.st.clone();
    let mut sim = new_sim(&inp, &mut st);
    let a = receive(&mut sim, 0.);
    let b = tick(&mut sim, a, DT, |_| {});
    let c = tick(&mut sim, b, DT, |f| {
        f.receiver.left.sole.z += 0.04;
        f.receiver.right.sole.z += 0.04;
    });
    assert!(!sim.r[0].out && c.held);
    let d = tick(&mut sim, c, DT, |f| {
        f.runner_pose.throwing.wrist = f.receiver_pose.unwrap().pocket;
    });
    let race = sim.race.as_ref().unwrap().evidence;
    assert!(race.tag.is_some_and(|t| t > c.t && t <= d.t));
    assert_eq!(race.receiver_touch, None);
    assert!(sim.r[0].out);
    assert!(sim.out.facts.iter().any(|f| matches!(
        f,
        Input::TagContact {
            holding_ball: true,
            ..
        }
    )));
}

#[test]
fn clean_miss_stays_on_its_trajectory_and_a_rim_strike_restarts_at_impact() {
    let fx = fixture(&[]);
    let inp = input(&fx, vec![d24_batter(&fx)]);
    for (height, rim) in [(1.25, false), (0.09, true)] {
        let mut st = fx.st.clone();
        let mut sim = new_sim(&inp, &mut st);
        let a = receive(&mut sim, height);
        let Ball::Thrown { path, .. } = &sim.ball else {
            unreachable!()
        };
        let flight = path.clone();
        let mut b = tick(&mut sim, a, DT, |_| {});
        assert!(!b.held && !sim.r[0].out);
        if rim {
            let hit = sim.race.as_ref().unwrap().evidence.hit.unwrap();
            assert_eq!(hit.kind, Kind::Rim);
            let Ball::Free { path, .. } = &sim.ball else {
                panic!("rim must leave a loose ball")
            };
            assert_eq!(path.t_start(), hit.t);
            assert!((path.at(hit.t).0 - hit.point).norm() < 1e-8);
            assert!((hit.velocity - hit.incoming).norm() > 1.);
        } else {
            for _ in 0..4 {
                b = tick(&mut sim, b, DT, |_| {});
                assert!(!b.held && !b.in_pocket);
                assert!((b.ball + base_pos(1) - flight.at(b.t).0).norm() < 1e-8);
            }
            assert!(sim.race.as_ref().unwrap().evidence.hit.is_none());
        }
    }
}

#[test]
fn direct_races_have_ordered_facts_and_misses_continue_in_real_games() {
    let (mut supported, mut recoveries, mut later_pitches) = (0, 0, 0);
    // Give the search room for several games of clean catches.
    // Seed 5 currently has a rim deflection. The assertions still
    // require a live pickup and a subsequent pitch, on any seed.
    for seed in 5..21 {
        let mut game = Game::new(seed, true).with_physical_first_base();
        let mut recovered = false;
        loop {
            let (step, throws) = capture(|| game.step_pitch());
            let Some(step) = step else { break };
            if recovered {
                later_pitches += 1;
                recovered = false;
            }
            let Some(track) = step.first_base_motion.as_ref() else {
                continue;
            };
            let eligible = throws.iter().find(|a| a.initial_race().is_ok());
            assert_eq!(eligible.is_some(), track.race.is_some());
            let Some(race) = track.race else { continue };
            supported += 1;
            let flight = track.flown();
            assert_eq!(flight[0].t, step.viz.released[race.ordinal - 1].0);
            assert!(flight.windows(2).all(|p| p[0].t <= p[1].t));
            if let Some(hit) = race.hit {
                let impact = track.sample(hit.t).unwrap();
                assert!((impact.ball + track.origin - hit.point).norm() < 1e-9);
                let mut at = flight.iter().filter(|k| k.t == hit.t);
                assert_eq!(at.next().unwrap().s.v, hit.incoming);
                if hit.kind == Kind::Pocket {
                    assert!(impact.in_pocket && !impact.held);
                    assert_eq!(flight.last().unwrap().t, hit.t);
                } else {
                    assert_eq!(at.next().unwrap().s.v, hit.velocity);
                }
            }
            if let Some((t, _)) = race.recovery {
                assert!(flight.last().unwrap().t <= t);
            }
            if let Some(t) = race.control {
                let control = track.sample(t).unwrap();
                assert!(control.in_pocket && control.held);
                assert_eq!(control.ball, control.receiver_pose.unwrap().pocket);
                assert!(!track.sample(t - 1e-6).unwrap().held);
            }
            let mut prev = f64::NEG_INFINITY;
            for t in step.facts.iter().filter_map(fact_time) {
                assert!(t + 1e-9 >= prev, "{prev} -> {t}");
                prev = t;
            }
            assert!(
                !step
                    .rules_events
                    .iter()
                    .any(|e| matches!(e, Event::RulesWarning { .. })),
                "{:?} {race:?} {:?}",
                step.rules_events,
                track.last
            );
            assert!(race.hit.is_some() ^ race.missed.is_some());
            if let Some(control) = race.control {
                let h = race.hit.unwrap();
                assert_eq!(h.kind, Kind::Pocket);
                assert!((control - h.t - CLOSE_S).abs() < 1e-8);
                assert!(race.receiver_touch.is_none_or(|t| t >= control));
                assert!(race.tag.is_none_or(|t| t >= control));
            } else if let Some((pickup, who)) = race.recovery {
                let miss = race.missed.unwrap_or_else(|| race.hit.unwrap().t);
                assert!(pickup >= miss);
                assert!(step.facts.iter().any(
                    |f| matches!(f,Input::GloveSecured{t,fielder,..} if *t==pickup && *fielder==who)
                ));
                assert!(
                    track
                        .frames
                        .iter()
                        .any(|f| f.t >= miss && f.t <= pickup && !f.in_pocket)
                        || pickup - miss < DT
                );
                recoveries += 1;
                recovered = true;
            }
        }
        if supported > 0 && recoveries > 0 && later_pitches > 0 {
            break;
        }
    }
    assert!(supported > 0, "no direct race");
    assert!(recoveries > 0, "no live pickup after a miss");
    assert!(later_pitches > 0, "no pitch after a pickup");
}

#[test]
fn losing_a_pose_during_closure_cannot_create_possession() {
    let fx = fixture(&[]);
    let inp = input(&fx, vec![d24_batter(&fx)]);
    let mut st = fx.st.clone();
    let mut sim = new_sim(&inp, &mut st);
    let a = receive(&mut sim, 0.);
    let b = tick(&mut sim, a, DT, |_| {});
    assert!(b.in_pocket && !b.held);
    let c = tick(&mut sim, b, DT, |f| {
        f.receiver_pose = None;
    });
    assert!(!c.held && !c.in_pocket && !sim.r[0].out);
    let Ball::Free { path, .. } = &sim.ball else {
        panic!("control requires a valid mitt during closure")
    };
    assert!((path.at(b.t).0 - base_pos(1) - b.ball).norm() < 1e-8);
    assert!(sim.race.as_ref().unwrap().evidence.control.is_none());
}

#[test]
fn a_ground_contact_is_sent_before_the_runner_sample_on_the_same_tick() {
    let fx = fixture(&[]);
    let inp = input(&fx, vec![d24_batter(&fx)]);
    let mut st = fx.st.clone();
    let mut sim = new_sim(&inp, &mut st);
    let a = receive(&mut sim, 0.);
    let bag = base_pos(1);
    sim.launch_throw(
        BallState {
            r: bag + Vec3::new(-3., 0., 0.065),
            v: Vec3::new(20., 0., -4.),
            w: Vec3::ZERO,
        },
        bag,
        1,
        2,
        false,
    );
    let b = tick(&mut sim, a, DT, |_| {});
    let evidence = sim.race.as_ref().unwrap().evidence;
    let landing = evidence.hop.unwrap();
    assert!(evidence.missed.is_none() && evidence.control.is_none());
    assert!(landing > a.t && landing < b.t);
    assert!(!b.held && !sim.r[0].out);
    assert!(sim.out.scorer_muffs.is_empty());
    assert!(sim.out.facts.iter().any(
        |f| matches!(f, Input::BallTouched{t, what:Touch::Ground{..}} if *t>=landing && *t<=b.t)
    ));
    sim.sample_runners();
    sim.t += DT;
    sim.ball_facts();
    assert!(
        !sim.out
            .events
            .iter()
            .any(|ev| matches!(ev, Event::RulesWarning { .. }))
    );
}

#[test]
fn a_short_hop_can_enter_the_mitt_on_the_same_tick_and_still_needs_closure() {
    use crate::body::{
        Skeleton,
        locomotion::Locomotion,
        receiver::{Aim, Reach},
    };
    let fx = fixture(&[]);
    let mut inp = input(&fx, vec![d24_batter(&fx)]);
    inp.record = true;
    let mut st = fx.st.clone();
    let mut sim = new_sim(&inp, &mut st);
    let mut a = receive(&mut sim, 0.);
    let profile = sim.bodies.as_ref().unwrap().track.receiver;
    let body = Skeleton::new(profile.height, profile.arm_scale, profile.throws)
        .unwrap()
        .with_glove(profile.glove.unwrap());
    let mut feet = Locomotion::new(body, Vec3::ZERO, -Vec3::X);
    let mut reach = Reach::default();
    let target = -Vec3::X * 0.52 + body.lateral() * 0.20 + Vec3::Z * geometry::RIM;
    feet.set_reach_target(Some(target));
    for _ in 0..60 {
        a.receiver = feet.advance(DT, Vec3::ZERO, Vec3::ZERO, -Vec3::X);
        let (pose, hold) = reach
            .advance(
                &body,
                a.receiver,
                Some(Aim {
                    target,
                    face: -Vec3::X,
                }),
                false,
                DT,
            )
            .unzip();
        a.receiver_pose = pose;
        a.glove_normal = hold.map(|h| h.face);
        a.glove_fingers = hold.map(|h| h.fingers);
    }
    let bag = base_pos(1);
    let mitt = a.receiver_pose.unwrap().pocket;
    let start = BallState {
        r: bag + Vec3::new(mitt.x - 0.22, mitt.y, 0.045),
        v: Vec3::new(32., 0., -18.),
        w: Vec3::ZERO,
    };
    sim.launch_throw(start, bag, 1, 2, false);
    let Ball::Thrown { path, .. } = &sim.ball else {
        unreachable!()
    };
    sim.bodies
        .as_mut()
        .unwrap()
        .track
        .flight
        .clone_from(&path.knots);
    let b = tick(&mut sim, a, DT, |_| {});
    let race = sim.race.as_ref().unwrap().evidence;
    let hop = race.hop.unwrap();
    let hit = race
        .hit
        .unwrap_or_else(|| panic!("miss at {mitt:?}, ball at {:?}", b.ball));
    assert_eq!(hit.kind, Kind::Pocket);
    assert!(a.t < hop && hop < hit.t && hit.t < b.t);
    assert!(b.in_pocket && !b.held && race.control.is_none());
    let knots: Vec<_> = sim
        .bodies
        .as_ref()
        .unwrap()
        .track
        .flight
        .iter()
        .filter(|k| k.t == hop)
        .collect();
    assert_eq!(knots.len(), 2);
    // Ground time is a numerical root. The rebound starts exactly one
    // radius above the dirt. Use the same tolerance as the mesh test.
    assert!((knots[0].s.r - knots[1].s.r).norm() < 1e-7);
    assert!(knots[0].s.v.z < 0. && knots[1].s.v.z > 0.);
    let c = tick(&mut sim, b, DT, |_| {});
    let d = tick(&mut sim, c, DT, |_| {});
    assert!(d.held);
    assert_eq!(
        sim.race.as_ref().unwrap().evidence.control,
        Some(hit.t + CLOSE_S)
    );
}

#[test]
fn the_game_selects_the_rules_before_play_independently_of_recording() {
    for physical in [false, true] {
        let start = |record| {
            let game = Game::new(0, record);
            if physical {
                game.with_physical_first_base()
            } else {
                game
            }
        };
        let (mut visible, mut plain) = (start(true), start(false));
        let mut opportunities = 0;
        loop {
            let (pitch, throws) = capture(|| visible.step_pitch());
            let Some(pitch) = pitch else { break };
            let other = plain.step_pitch().unwrap();
            let race = |p: &crate::game::PitchStep| {
                p.first_base_motion.as_ref().and_then(|track| track.race)
            };
            let eligible = throws.iter().any(|a| a.initial_race().is_ok());
            opportunities += usize::from(eligible);
            assert_eq!(race(&pitch).is_some(), physical && eligible);
            assert_eq!(race(&pitch), race(&other));
            assert_eq!(pitch.calls, other.calls);
            if let Some(e) = race(&pitch) {
                let track = pitch.first_base_motion.as_ref().unwrap();
                for call in &pitch.calls {
                    if e.receiver_touch == Some(call.t_out) || e.tag == Some(call.t_out) {
                        let frame = track.sample(call.t_out).unwrap();
                        assert!((call.at - track.origin - frame.runner_root).norm() < 1e-9);
                    }
                }
            }
        }
        assert!(opportunities > 0);
        assert!(plain.step_pitch().is_none());
        let (a, b) = (visible.finish(), plain.finish());
        assert!(a.complete && b.complete);
        assert_eq!(a.digest, b.digest);
        assert_eq!(a.log, b.log);
    }
}
