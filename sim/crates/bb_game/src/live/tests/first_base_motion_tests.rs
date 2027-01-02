use super::*;
use crate::body::{Pose, geometry, locomotion::Stance};
use crate::game::Game;
use first_base_motion::{Frame, Pair};
use first_base_trace::capture;

fn check_body(pose: Pose, stance: Stance, height: f64, throws: bb_observe::Hand) {
    let scale = height / geometry::STATURE_MM;
    let close = |x: f64, expected: f64| assert!((x - expected).abs() < 1e-8, "{x} vs {expected}");
    let (throwing, receiving) = if throws == bb_observe::Hand::Right {
        (stance.right, stance.left)
    } else {
        (stance.left, stance.right)
    };
    for (s, foot) in [(pose.throwing, throwing), (pose.receiving, receiving)] {
        close((s.sole - foot.sole).norm(), 0.);
        close((s.ankle - s.sole).norm(), height * geometry::ANKLE_HEIGHT);
        close((s.knee - s.ankle).norm(), scale * geometry::SHIN_MM);
        close((s.knee - s.hip).norm(), scale * geometry::THIGH_MM);
        close(
            (s.elbow - s.shoulder).norm(),
            scale * geometry::UPPER_ARM_MM,
        );
        close((s.wrist - s.elbow).norm(), scale * geometry::FOREARM_MM);
        let floor = geometry::support_height(foot.sole, foot.forward, scale * geometry::SOLE_MM);
        assert!(foot.sole.z >= floor);
        if foot.planted {
            close(foot.sole.z, floor);
        }
    }
    close(
        (stance.pelvis - pose.neck).norm(),
        scale * geometry::SPINE_MM,
    );
}

#[test]
fn both_bodies_run_before_release_and_keep_every_live_estimate() {
    let mut moving_receivers = 0;
    let mut revisions = 0;
    let mut strides = 0;
    for seed in 0..5 {
        let mut game = Game::new(seed, true);
        loop {
            let (pitch, throws) = capture(|| game.step_pitch());
            let Some(pitch) = pitch else { break };
            for a in throws.into_iter().filter(|a| a.initial_race().is_ok()) {
                let track = pitch.first_base_motion.as_ref().unwrap();
                assert_eq!(track.geometry_version, geometry::VERSION);
                assert_eq!(track.receiver.id, a.receiver);
                assert_eq!(track.runner.id, a.batter);
                assert_eq!(track.receiver.height, a.player.height);
                assert_eq!(track.receiver.throws, a.player.throws);
                assert_eq!(track.missing_poses, 0);
                let frames = &track.frames;
                assert_eq!(frames.len(), track.ticks);
                assert_eq!(frames.last(), track.last.as_ref());
                assert!(frames[0].t < a.t);
                assert!(frames[0].runner_root.norm() > BASE_L - 2.);
                moving_receivers += usize::from(!a.set_at_release());
                let mut observations = a.estimates.iter();
                for f in frames {
                    for (s, root) in [(f.receiver, f.receiver_root), (f.runner, f.runner_root)] {
                        assert!((s.pelvis - root).reject(Vec3::Z).norm() < 1e-8);
                    }
                    let pose = f.receiver_pose.unwrap();
                    check_body(
                        pose,
                        f.receiver,
                        track.receiver.height,
                        track.receiver.throws,
                    );
                    check_body(
                        f.runner_pose,
                        f.runner,
                        track.runner.height,
                        track.runner.throws,
                    );
                    assert!(
                        ((pose.pocket - pose.receiving.wrist).norm() - geometry::WRIST_TO_POCKET)
                            .abs()
                            < 1e-8
                    );
                    assert!((f.glove_normal.unwrap().norm() - 1.).abs() < 1e-8);
                    if let Some(look) = f.look.filter(|l| l.ordinal == a.ordinal) {
                        let obs = observations.next().expect("extra look");
                        assert!(f.t >= a.t + a.player.reaction);
                        assert_eq!(f.t, obs.t);
                        assert_eq!(look.estimate, obs.side + Vec3::Z * obs.height);
                    }
                }
                assert!(observations.next().is_none());
                for w in frames.windows(2) {
                    let (p, q) = (&w[0], &w[1]);
                    assert!((q.t - p.t - DT).abs() < 1e-9);
                    for (s, t) in [(p.receiver, q.receiver), (p.runner, q.runner)] {
                        for (foot, next) in [(s.left, t.left), (s.right, t.right)] {
                            if foot.planted && next.planted {
                                assert_eq!((foot.sole, foot.forward), (next.sole, next.forward));
                            }
                        }
                    }
                    strides +=
                        usize::from(q.t < a.t && !p.runner.left.planted && q.runner.left.planted);
                    if let (Some(prev), Some(next)) = (p.look, q.look) {
                        revisions += usize::from(
                            prev.aim.target != next.aim.target
                                && p.receiver_pose.unwrap().pocket
                                    != q.receiver_pose.unwrap().pocket,
                        );
                    }
                }
            }
        }
        if moving_receivers > 0 && revisions > 0 && strides > 0 {
            break;
        }
    }
    assert!(moving_receivers > 0 && revisions > 0 && strides > 0);
}

// The receiver is looking at the same throw until the future knots diverge.
// Reuse the live read path and trace every tick, even with recording off.
fn approach(record: bool, change_future: bool, hands: f64, reaction: f64) -> Vec<Frame> {
    let fx = fixture(&[]);
    let mut inp = input(&fx, vec![d24_batter(&fx)]);
    inp.record = record;
    inp.fattrs[2].hands = hands;
    inp.fattrs[2].reaction = reaction;
    let mut st = fx.st.clone();
    let mut sim = new_sim(&inp, &mut st);
    let bag = base_pos(1);
    sim.t = 2.5;
    sim.physical_first_base = true;
    sim.emit(Input::BallTouched {
        t: 1.,
        what: Touch::Ground { x: 0., y: 30. },
    });
    let from = bag - Vec3::X * 30.;
    held_at(&mut sim, 5, from);
    sim.emit(Input::GloveSecured {
        t: 1.9,
        fielder: sim.f[5].id,
        x: from.x,
        y: from.y,
    });
    sim.f[2].pos = bag;
    sim.r[0].s = BASE_L - 12.;
    sim.bodies = Pair::start(&sim);
    sim.throw_to(5, bag, 1, 2, false, 1.);
    assert!(sim.physical_flight());
    if change_future && let Ball::Thrown { path, .. } = &mut sim.ball {
        let mut changed = false;
        for knot in &mut path.knots {
            if knot.t > sim.t + 0.7 {
                knot.s.r.y += 4.;
                changed = true;
            }
        }
        assert!(changed);
    }
    let mut frames = vec![];
    for tick in 0..30 {
        // The force expires before the late throw gets there.
        if tick == 24 {
            sim.r[0].s = BASE_L;
        }
        sim.receiver_reads();
        sim.advance_bodies();
        let track = &sim.bodies.as_ref().unwrap().track;
        frames.push(track.last.unwrap());
        if record {
            assert_eq!(track.frames, frames);
        } else {
            assert!(track.frames.is_empty());
        }
        sim.t += DT;
    }
    frames
}

#[test]
fn hidden_future_and_recording_cannot_steer_the_glove() {
    let base = approach(true, false, 0.04, 0.15);
    let seen = base.iter().rposition(|f| f.look.is_some()).unwrap();
    let last = base[seen].look.unwrap();
    let late = base.last().unwrap();
    assert!(late.look.is_none());
    let steering = late.steering.unwrap();
    assert_eq!(steering.estimate, last.estimate);
    assert_eq!(steering.aim, last.aim);
    // Motion uses the previous tick's read, counting down even when
    // he no longer gets a fresh estimate after the force ends.
    let elapsed = base[base.len() - 2].t - base[seen].t;
    assert!((last.seconds_to_mitt - elapsed - steering.seconds_to_mitt).abs() < 1e-9);
    assert_eq!(late.airborne_throw, Some(last.ordinal));
    assert_eq!(base, approach(false, false, 0.04, 0.15));
    assert_eq!(base, approach(false, true, 0.04, 0.15));
}

#[test]
fn reaction_gates_the_reach_and_handling_scales_one_placement_error() {
    let accurate = approach(false, false, 0., 0.15);
    let noisy = approach(false, false, 0.04, 0.15);
    let doubled = approach(false, false, 0.08, 0.15);
    let delayed = approach(false, false, 0.04, 0.30);
    let first = |frames: &[Frame]| frames.iter().position(|f| f.look.is_some()).unwrap();
    assert!(first(&delayed) > first(&noisy));
    assert_eq!(noisy[..first(&noisy)], delayed[..first(&noisy)]);
    let i = first(&noisy);
    assert!(noisy[i].steering.is_none());
    assert_eq!(noisy[i].receiver_pose, delayed[i].receiver_pose);
    assert_eq!(noisy[i + 1].steering, noisy[i].look);
    assert_ne!(noisy[i + 1].receiver_pose, delayed[i + 1].receiver_pose);
    let mut moved = false;
    for ((a, b), c) in accurate.iter().zip(&noisy).zip(&doubled) {
        if let (Some(x), Some(y), Some(z)) = (a.look, b.look, c.look) {
            assert_eq!(x.estimate, y.estimate);
            assert_eq!(y.estimate, z.estimate);
            let e = y.aim.target - x.aim.target;
            assert!(e.norm() > 0.);
            assert!((z.aim.target - y.aim.target - e).norm() < 1e-10);
            moved |= a.receiver_pose.unwrap().pocket != b.receiver_pose.unwrap().pocket;
        }
    }
    assert!(moved);
}

#[test]
fn retired_sprinters_finish_their_strides_without_new_rules_touches() {
    let mut finishes = 0;
    let mut third_outs = 0;
    let mut later_contacts = 0;
    for seed in 0..6 {
        let mut game = Game::new(seed, true).with_physical_first_base();
        let mut plain = Game::new(seed, false).with_physical_first_base();
        while let Some(step) = game.step_pitch() {
            let other = plain.step_pitch().unwrap();
            let Some(track) = step.first_base_motion.as_deref() else {
                continue;
            };
            let Some(race) = track.race else { continue };
            let Some(call) = step.calls.iter().find(|call| {
                call.runner == track.runner.id
                    && [race.receiver_touch, race.tag].contains(&Some(call.t_out))
            }) else {
                continue;
            };
            let after = &track.frames[track.frames.partition_point(|f| f.t < call.t_out)..];
            assert!(after.len() > 1);
            let final_pose = track.last.unwrap();
            assert_eq!(
                other.first_base_motion.as_ref().unwrap().last,
                Some(final_pose)
            );
            assert_eq!(step.facts, other.facts);
            assert!(race.runner_touch.is_none());
            assert!(!step.facts.iter().any(|f| matches!(f,
                Input::BaseTouched { agent, base: 1, holding_ball: false, .. }
                if *agent == track.runner.id)));
            let along = |f: &Frame| f.runner_root.dot(geometry::BAG_AXIS);
            assert!(along(&final_pose) > 0.);
            assert_eq!(final_pose.runner_velocity, Vec3::ZERO);
            assert!(final_pose.runner.left.planted && final_pose.runner.right.planted);
            let mut contact = false;
            for pair in after.windows(2) {
                let (a, b) = (&pair[0], &pair[1]);
                assert!((b.t - a.t - DT).abs() < 1e-9);
                assert!(along(b) >= along(a) - 1e-8);
                let speed = a.runner_velocity.norm();
                // Separate the measured change of momentum on contact
                // from what the runner can do under his own power.
                let hit = track.body_impulse(a);
                let stride = b.runner_velocity - hit / track.runner.mass;
                assert!(speed - stride.norm() <= OVERRUN_DECEL * DT + 1e-7);
                assert!(b.held && b.in_pocket);
                assert_eq!(b.ball, b.receiver_pose.unwrap().pocket);
                check_body(
                    b.runner_pose,
                    b.runner,
                    track.runner.height,
                    track.runner.throws,
                );
                for (before, next) in [
                    (a.runner.left, b.runner.left),
                    (a.runner.right, b.runner.right),
                ] {
                    if before.planted && next.planted {
                        assert_eq!(before.sole, next.sole);
                    }
                }
                contact |= !first_base_touch::intervals(a, b, track.runner, false).is_empty();
            }
            for (id, pos) in [
                (track.runner.id, final_pose.runner_root),
                (track.receiver.id, final_pose.receiver_root),
            ] {
                let (_, route) = step.viz.actors.iter().find(|(who, _)| *who == id).unwrap();
                assert!(route.windows(2).all(|p| p[1].0 > p[0].0));
                assert_eq!(route.last(), Some(&(final_pose.t, pos + track.origin)));
            }
            finishes += 1;
            third_outs += usize::from(step.outs_before == 2);
            later_contacts += usize::from(contact);
        }
        let (a, b) = (game.finish(), plain.finish());
        assert_eq!(a.digest, b.digest);
        if third_outs > 0 && later_contacts > 0 {
            break;
        }
    }
    assert!(finishes > 0 && third_outs > 0 && later_contacts > 0);
}
