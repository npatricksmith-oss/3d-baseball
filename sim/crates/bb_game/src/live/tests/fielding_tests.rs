use super::*;

// No timelines in these three saves. Contacts and pre-pitch cues recovered by
// running seed 3647 on the saves' inferred version 30634cf. Use today's fielders.
#[test]
fn saved_first_base_plays() {
    use bb_observe::Hand::{Left, Right};
    for (play, outs, bats, contact, pitch, yaw, lead, r, v, w) in [
        (
            52,
            2,
            Left,
            0.4609900710507928,
            -0.059933781894381526,
            -1.3801374841571337,
            0.16179630586310156,
            Vec3::new(-0.06502201037103711, 0.5204180582474264, 0.6573020439894498),
            Vec3::new(15.026336018220405, 39.028299141332496, -5.761380180811879),
            Vec3::new(-278.3593831320437, -47.85250547919204, -293.5451622627344),
        ),
        (
            63,
            0,
            Right,
            0.4051790511023221,
            -0.26971610950782254,
            1.2296434355995776,
            0.1603675703735445,
            Vec3::new(-0.2739003226486832, 0.49941204966013775, 0.6672788569811371),
            Vec3::new(7.03812857330767, 16.657703732204574, 26.035638168177886),
            Vec3::new(513.532331999997, -36.633448720955684, -367.2317043062013),
        ),
        (
            159,
            1,
            Left,
            0.4529848872953391,
            0.027118382528125134,
            -1.4114398717927121,
            0.1593454488662085,
            Vec3::new(0.0208167645446347, 0.47757344048408373, 0.7490961101701443),
            Vec3::new(18.94170122394257, 23.79575616544983, -18.565516390800063),
            Vec3::new(-616.726794843485, 11.703238721331033, -449.82134520893635),
        ),
    ] {
        let fx = fixture(&[]);
        let mut st = fx.st.clone();
        st.outs = outs;
        let mut inp = input(
            &fx,
            vec![RunnerIn {
                id: st.batter,
                base: 0,
                speed: 8.2,
                tau_s: 0.76,
            }],
        );
        inp.fattrs = core::array::from_fn(FielderAttrs::average);
        if play != 159 {
            inp.fielders = core::array::from_fn(|i| 129 + i as u16);
        }
        inp.seed = 3647;
        inp.play = play;
        inp.ball = BallState { r, v, w };
        inp.t_contact = contact;
        inp.bats = bats;
        if bats == Left {
            inp.batter_box.x = 0.95;
        }
        inp.pitch_x = Some(pitch);
        inp.bat_yaw = Some(yaw);
        inp.swing_lead = Some(lead);
        job_trace::ON.set(true);
        // In play 159 the first baseman takes the ball where he did then, with time to call for it
        // and touch first himself. Letting it come, he feeds the pitcher.
        let_it_come::NO_WAIT.set(play == 159);
        let out = simulate_live(&inp, &mut st);
        let_it_come::NO_WAIT.set(false);
        job_trace::ON.set(false);
        let ticks = job_trace::take();
        let first = inp.fielders[2];
        let cover = ticks
            .iter()
            .find(|k| k.job[0] == 11 && k.vel[0].x > 1.0)
            .expect("pitcher breaks for first");
        assert!(cover.t < contact + 0.9);
        let touch = out.facts.iter().find_map(|f| match f {
            Input::BaseTouched {
                t,
                agent,
                base: 1,
                holding_ball: true,
            } if *agent == first => Some(*t),
            _ => None,
        });
        match play {
            52 => {
                // The grounder reaches second. First is back in time to take the throw.
                assert_eq!(out.secured[0].1, inp.fielders[3]);
                assert_eq!(out.secured[1].1, first);
                assert!(touch.is_some() && out.first_base_call.is_none());
                assert!(ticks.iter().any(|k| k.t > cover.t && k.job[0] != 11 && k.job[2] == 11));
            }
            63 => {
                // A high fly on the old build. First initially chases, then returns.
                assert!(v.z > 20.0 && ticks.iter().any(|k| k.job[2] == 1));
                assert!(ticks.iter().any(|k| k.t > cover.t && k.job[0] != 11 && k.job[2] == 11));
                assert!(out.first_base_call.is_none());
            }
            159 => {
                let (at, who, _) = out.first_base_call.unwrap();
                assert_eq!(who, first);
                assert_eq!(out.secured, [(at, first)]);
                assert!(out.released.is_empty());
                let peel = ticks.iter().find(|k| k.t >= at && k.job[0] != 11).unwrap();
                assert!((peel.t - at - CALL_HEARD_S).abs() < DT);
                assert!(peel.t < touch.unwrap());
                assert!(ticks.iter().all(|k| (base_pos(1) - k.pos[0]).norm() > 5.0));
            }
            _ => unreachable!(),
        }
    }
}

#[test]
fn pitcher_takes_the_feed_moving_then_touches_first() {
    let mut checked = 0;
    // The play is rare: look until a few are found.
    for seed in 0..60 {
        if checked == 3 {
            break;
        }
        let mut game = crate::game::Game::new(seed, true);
        while let Some(step) = game.step_pitch() {
            let [(pickup, first), (catch, pitcher)] = step.viz.secured[..] else {
                continue;
            };
            if (first & 127, pitcher & 127) != (3, 1) || step.viz.first_base_call.is_some() {
                continue;
            }
            let Some(touch_t) = step.facts.iter().find_map(|f| match f {
                Input::BaseTouched {
                    t,
                    agent,
                    base: 1,
                    holding_ball: true,
                } if *agent == pitcher => Some(*t),
                _ => None,
            }) else {
                continue;
            };
            let track = &step.viz.actors.iter().find(|a| a.0 == pitcher).unwrap().1;
            let dist = |p: Vec3| (p - base_pos(1)).norm();
            let pair = track.windows(2).find(|w| w[1].0 >= catch).unwrap();
            let moving = (dist(pair[0].1) - dist(pair[1].1)) / (pair[1].0 - pair[0].0) > 2.0;
            if !moving {
                continue;
            }
            let before = track.iter().rev().find(|k| k.0 < pickup).unwrap();
            // He is on his way to first before the pickup. (How far he has got depends on how
            // soon the first baseman has the ball and how fast a man gets up to speed.)
            let last = track.iter().rev().find(|k| k.0 < before.0).unwrap();
            let toward = (dist(last.1) - dist(before.1)) / (before.0 - last.0);
            assert!(
                toward > 1.0,
                "seed {seed} play {}: {toward:.2} m/s toward first at the pickup",
                step.play
            );
            // One who takes it with his foot in reach of the bag touches it as he catches.
            let on_it = dist(pair[1].1) < BAG_TOUCH_M;
            assert!(
                touch_t > catch || on_it && touch_t == catch,
                "seed {seed} play {}: touched at {touch_t}, catch {catch}",
                step.play
            );
            checked += 1;
        }
    }
    assert!(
        checked > 0,
        "no moving 3-1 plays found across sampled seeds"
    );
}

// One low, physical throw through the cutoff. The runner can still be
// beaten, has stopped, or has stopped while a trailer heads to second.
#[test]
fn cutoff_reads_the_race_and_can_let_it_pass_hold_or_redirect() {
    let fx = fixture(&[(7, 3)]);
    let mut inp = input(
        &fx,
        vec![
            d24_batter(&fx),
            RunnerIn {
                id: 7,
                base: 3,
                speed: 8.2,
                tau_s: 0.76,
            },
        ],
    );
    inp.fattrs[CF].arm_sigma = 0.0;
    true_throws(&mut inp, &[CF]);
    for (live, trailer) in [(true, false), (false, false), (false, true)] {
        let mut st = fx.st.clone();
        let mut sim = new_sim(&inp, &mut st);
        sim.t = 5.0;
        // A hit. Otherwise the rules would retire the batter on the
        // first recorded glove contact and there would be no trailer.
        sim.emit(Input::BallTouched {
            t: 2.0,
            what: Touch::Ground { x: 0.0, y: 55.0 },
        });
        let from = Vec3::new(0.0, 70.0, 0.0);
        held_at(&mut sim, CF, from);
        let cut = (2..6).find(|&i| sim.f[i].role == Role::Relay(4)).unwrap();
        sim.f[cut].pos = sim.f[cut].target;
        sim.f[1].pos = base_pos(4);
        sim.f[0].pos = backup_spot(from, 4);
        for fd in &mut sim.f {
            if let Role::Cover(b) = fd.role {
                fd.pos = base_pos(b);
            }
        }
        jobs_become_known(&mut sim);
        for r in &mut sim.r {
            let b = if r.start == 0 { 1 } else { 3 };
            let going = if b == 1 { trailer } else { live };
            r.s = b as f64 * BASE_L + if going { 2.0 } else { 0.0 };
            r.goal = b + u8::from(going);
            r.v = if going { 7.0 } else { 0.0 };
        }
        sim.throw_to(CF, base_pos(4), 4, 1, false, 1.0);
        for _ in 0..300 {
            sim.update_thrown();
            sim.try_captures();
            sim.holder_act();
            sim.update_relay();
            sim.move_fielders();
            sim.publish();
            sim.t += DT;
            if sim.out.released.len() > 1 || !sim.out.secured.is_empty() && sim.t > sim.secured_at + 1.2 {
                break;
            }
        }
        let expected = if live { 1 } else { cut };
        assert_eq!(
            sim.out.secured.first().map(|s| s.1),
            Some(sim.f[expected].id),
            "live {live} trailer {trailer} {:?}",
            sim.out.facts
        );
        if trailer {
            let relay = sim.out.scorer_throws.get(1).expect("cutoff throws behind the lead runner");
            assert_eq!((relay.thrower, relay.base), (sim.f[cut].id, 2));
            assert!(relay.t >= sim.out.secured[0].0 + throwing::relay_s(inp.fattrs[cut].transfer_quick) - DT);
        } else {
            assert_eq!(sim.out.released.len(), 1);
        }
    }
}

#[test]
fn first_base_call_survives_timeline_encoding() {
    let (game, step) = (0..40)
        .find_map(|seed| {
            let mut game = crate::game::Game::new(seed, true);
            let step = std::iter::from_fn(|| game.step_pitch())
                .find(|s| s.viz.first_base_call.is_some())?;
            Some((game, step))
        })
        .expect("a first baseman's call in 40 games");
    let (at, id, pos) = step.viz.first_base_call.unwrap();
    let raw = crate::timeline::encode(&step, &game.st, &game.rosters);
    let play = flatbuffers::root::<bb_schema::tl::PlayTimeline>(&raw).unwrap();
    let calls: Vec<_> = play
        .markers()
        .unwrap()
        .iter()
        .filter(|m| m.kind() == bb_schema::tl::MarkerKind::FirstBaseCall)
        .collect();
    assert_eq!(calls.len(), 1);
    let call = calls[0];
    assert_eq!((call.t(), call.agent(), call.base()), (at as f32, id, 1));
    assert_eq!(call.p().unwrap().x(), pos.x as f32);
}

#[test]
fn deep_return_uses_the_man_on_the_line_even_beyond_the_distance_to_second() {
    let fx = fixture(&[]);
    let mut inp = input(&fx, vec![d24_batter(&fx)]);
    // An arm for which 81 m is deep.
    inp.fattrs[CF].arm = 36.0;
    let mut st = fx.st.clone();
    let mut sim = new_sim(&inp, &mut st);
    sim.t = 6.0;
    sim.r[0].out = true;
    let from = Vec3::new(0.0, 81.0, 0.0);
    held_at(&mut sim, CF, from);
    assert!(sim.deep_ball(from));
    let man = sim.deep_relay_man(from, 3);
    let spot = sim.f[man].target;
    assert!(on_segment(spot, from, base_pos(3)));
    assert!((from - spot).norm() > (from - base_pos(2)).norm());
    sim.f[man].pos = spot;
    jobs_become_known(&mut sim);
    sim.holder_act();
    assert!(matches!(sim.ball,Ball::Thrown{receiver,relay:true,to_base:3,..} if receiver==man));
}

#[test]
fn a_clear_direct_advantage_beats_the_deep_relay() {
    let fx = fixture(&[]);
    let mut inp = input(&fx, vec![d24_batter(&fx)]);
    inp.fattrs[CF].arm_sigma = 0.0;
    let mut st = fx.st.clone();
    let mut sim = new_sim(&inp, &mut st);
    sim.t = 6.0;
    let from = Vec3::new(
        0.0,
        relay_depth::relay_depth_m(inp.fattrs[CF].arm) + 1.0,
        0.0,
    );
    held_at(&mut sim, CF, from);
    assert!(sim.deep_ball(from));
    let man = sim.deep_relay_man(from, 3);
    let pos = Sim::relay_spot(from, 2, true);
    sim.f[man].pos = pos;
    sim.f[man].target = pos;
    known_doing(&mut sim, man, Role::Relay(2));
    let race = sim.throw_race(CF, 2);
    assert_eq!(race.relay, Some(man));
    assert!(race.direct + RACE_SIGMA_S < race.via && !race.through);
}

#[test]
fn cutoff_observes_a_throw_to_second_on_the_line_home() {
    let fx = fixture(&[(7, 3)]);
    let inp = input(
        &fx,
        vec![
            d24_batter(&fx),
            RunnerIn {
                id: 7,
                base: 3,
                speed: 8.2,
                tau_s: 0.76,
            },
        ],
    );
    let mut st = fx.st.clone();
    let mut sim = new_sim(&inp, &mut st);
    let cut = 5;
    sim.f[cut].role = Role::Relay(4);
    sim.f[cut].pos = Vec3::new(0.0, 45.0, 0.0);
    for r in &mut sim.r {
        if r.start == 0 {
            (r.s, r.goal, r.v) = (BASE_L + 5.0, 2, 7.0);
        } else {
            (r.s, r.goal, r.v) = (3.0 * BASE_L, 3, 0.0);
        }
    }
    let from = Vec3::new(0.0, 90.0, THROW_RELEASE_Z);
    let d = from.y - base_pos(2).y;
    let el = solve_throw(&fx.env, THROW_RELEASE_Z, THROW_CATCH_Z, d, 37.0)
        .unwrap()
        .elev;
    let s0 = throw_state(from, Vec3::new(0.0, -1.0, 0.0), 37.0, el);
    sim.launch_throw(s0, base_pos(2), 2, 3, false);
    while sim.t < THROW_READ_S && sim.ball_at(sim.t).0.y > 45.0 {
        sim.t += DT;
    }
    let (p, v) = sim.ball_at(sim.t);
    assert!(sim.in_cut_lane(cut) && p.z <= CATCH_MAX_Z);
    assert!(!sim.should_cut(cut, p, v));
}

#[test]
fn cutoff_observes_the_hop_that_makes_a_throw_late() {
    let fx = fixture(&[(7, 3)]);
    let inp = input(
        &fx,
        vec![
            d24_batter(&fx),
            RunnerIn {
                id: 7,
                base: 3,
                speed: 8.2,
                tau_s: 0.76,
            },
        ],
    );
    let mut st = fx.st.clone();
    let mut sim = new_sim(&inp, &mut st);
    let cut = 2;
    sim.f[cut].role = Role::Relay(4);
    sim.f[cut].pos = Vec3::new(0.0, 30.0, 0.0);
    let from = Vec3::new(0.0, 88.0, THROW_RELEASE_Z);
    let el = cut_elev(
        &fx.env,
        THROW_RELEASE_Z,
        THROW_CATCH_Z,
        CUT_HEIGHT_M,
        88.0,
        58.0,
        37.0,
    )
    .unwrap();
    let s0 = throw_state(from, Vec3::new(0.0, -1.0, 0.0), 37.0, el);
    sim.launch_throw(s0, base_pos(4), 4, 1, false);
    while sim.t < THROW_READ_S && sim.ball_at(sim.t).0.y > 30.0 {
        sim.t += DT;
    }
    let (p, v) = sim.ball_at(sim.t);
    assert!(sim.in_cut_lane(cut) && p.z <= CATCH_MAX_Z);
    let constant = p.y / -v.y;
    let actual = bb_physics::throw::cut_throw_time(
        &fx.env,
        &fx.field,
        THROW_RELEASE_Z,
        THROW_CATCH_Z,
        CUT_HEIGHT_M,
        88.0,
        58.0,
        37.0,
    ) - sim.t;
    let r = sim.r.iter_mut().find(|r| r.start == 3).unwrap();
    (r.s, r.goal, r.v) = (4.0 * BASE_L - 13.0, 4, 8.0);
    let eta = runner_eta_to(r.s, 4, r.v);
    let tag = sim.f[cut].a.tag_apply_s + tag_extra_at(4);
    assert!(
        constant < eta
            && constant + tag <= eta + RACE_SIGMA_S
            && eta < actual
            && actual.is_finite(),
        "constant {constant}, tag {tag}, runner {eta}, actual {actual}"
    );
    assert!(sim.should_cut(cut, p, v));

    // The same throw still reaches home in time for a runner farther back.
    sim.r.iter_mut().find(|r| r.start == 3).unwrap().s = 4.0 * BASE_L - 22.0;
    assert!(!sim.should_cut(cut, p, v));
}

#[test]
fn cutoff_reads_the_wind_on_a_low_throw_home() {
    let check = |wind_y| {
        let mut fx = fixture(&[(7, 3)]);
        fx.env.wind = Vec3::Y * wind_y;
        let inp = input(&fx, vec![
            d24_batter(&fx),
            RunnerIn { id: 7, base: 3, speed: 8.2, tau_s: 0.76 },
        ]);
        let mut st = fx.st.clone();
        let mut sim = new_sim(&inp, &mut st);
        let cut = 2;
        sim.f[cut].role = Role::Relay(4);
        sim.f[cut].pos = Vec3::new(0.0, 30.0, 0.0);
        let from = Vec3::new(0.0, 88.0, THROW_RELEASE_Z);
        let home = base_pos(4);
        let env = throw_frame(&fx.env, home - from);
        let el = cut_elev(&env, THROW_RELEASE_Z, THROW_CATCH_Z, CUT_HEIGHT_M, 88.0, 58.0, 37.0).unwrap();
        sim.launch_throw(throw_state(from, Vec3::Y * -1.0, 37.0, el), home, 4, 1, false);
        while sim.t < THROW_READ_S && sim.ball_at(sim.t).0.y > 30.0 {
            sim.t += DT;
        }
        let (p, v) = sim.ball_at(sim.t);
        assert!(sim.in_cut_lane(cut) && p.z <= CATCH_MAX_Z);
        let r = sim.r.iter_mut().find(|r| r.start == 3).unwrap();
        (r.s, r.goal, r.v) = (4.0 * BASE_L - 20.0, 4, 8.0);
        sim.should_cut(cut, p, v)
    };
    assert!(!check(-5.0), "tailwind leaves time for the tag");
    assert!(check(5.0), "headwind makes the same play too late");
}

#[test]
fn relay_lead_accounts_for_wind_and_wet_stopping_distance() {
    let lead = |wind_y, wet, gap| {
        let mut fx = fixture(&[]);
        fx.env.wind = Vec3::Y * wind_y;
        fx.field.wet = wet;
        let inp = input(&fx, vec![d24_batter(&fx)]);
        let mut st = fx.st.clone();
        let mut sim = new_sim(&inp, &mut st);
        let from = Vec3::Y * 90.0;
        held_at(&mut sim, CF, from);
        let spot = Sim::relay_spot(from, 4, true);
        let man = sim.deep_relay_man(from, 4);
        sim.f[man].pos = spot - Vec3::Y * gap;
        sim.f[man].vel = Vec3::Y * 6.0;
        sim.return_aim(CF, man, 4, 1.0).y - spot.y
    };
    // The throw travels toward home, the infielder runs toward centre.
    assert!(lead(5.0, false, 14.0) > lead(-5.0, false, 14.0));
    assert!(lead(0.0, false, 3.0).abs() < 1e-8);
    assert!(lead(0.0, true, 3.0) > 1.0);
}

// The path past the fence is for the picture only. Exercise both calls through
// the live rules engine, using crossing times independent of the tick clock.
#[test]
fn dead_ball_cut_at_the_fence_after_a_bounce() {
    let mut fx = fixture(&[]);
    fx.field.fence_heights = [1.2; 3];
    let mut inp = input(
        &fx,
        vec![RunnerIn {
            id: fx.st.batter,
            base: 0,
            speed: 8.2,
            tau_s: bb_agents::running::LEAGUE_TAU_S,
        }],
    );
    inp.record = true;
    let mut checked = 0;
    for speed in 35..=50 {
        // A steep descent just short of the wall, already fair.
        let state = BallState {
            r: Vec3::new(0.0, fx.field.fence_cf - 12.0, 2.0),
            v: Vec3::new(0.0, f64::from(speed), -30.0),
            w: Vec3::ZERO,
        };
        let path = batted_path(&fx.env, &fx.field, state, 2.0, |_, _| (0.0, 0.0));
        if path.bounces.is_empty() || !matches!(path.end(), SegmentEnd::OverFence { .. }) {
            continue;
        }
        let mut st = fx.st.clone();
        let mut sim = new_sim(&inp, &mut st);
        let exit = path.t_end();
        let point = path.at(exit).0;
        sim.ball = Ball::Free {
            path,
            next_touch: 0,
            next_wall: 0,
            settled_sent: false,
        };
        sim.t = exit - 1e-5;
        sim.ball_facts();
        assert!(!sim.done);
        sim.t += DT;
        sim.ball_facts();
        check_dead_cut(&sim, exit, point, bb_rules::DeadBall::GroundRuleDouble);
        assert!(sim.out.beyond.is_some());
        checked += 1;
    }
    assert!(checked > 0);
}

fn check_dead_cut(sim: &Sim<'_>, exit: f64, point: Vec3, reason: bb_rules::DeadBall) {
    assert!(sim.done);
    let calls: Vec<_> = sim
        .out
        .events
        .iter()
        .filter(|e| matches!(e, Event::BallDead { .. }))
        .collect();
    assert_eq!(calls, [&Event::BallDead { reason }]);
    let mut crosses = 0;
    for f in &sim.out.facts {
        if let Input::BallTouched {
            t,
            what: Touch::OutOfPlay { x, y, z, .. },
        } = *f
        {
            assert!((t - exit).abs() < 1e-8);
            assert!((Vec3::new(x, y, z) - point).norm() < 1e-5);
            crosses += 1;
        }
    }
    assert_eq!(crosses, 1);
}

#[test]
fn dead_ball_cut_on_throws_into_the_seats() {
    let fx = fixture(&[(2, 1)]);
    for side in [-1.0, 1.0] {
        for rise in [3.0, 4.0, 5.0] {
            let mut sim = fielded_by_ss(&fx);
            let fielder = sim.f[5].id;
            sim.emit(Input::BallReleasedFromGlove {
                t: sim.t,
                fielder,
                kind: ReleaseKind::Throw,
                infielder: true,
            });
            let state = BallState {
                r: Vec3::new(side * 15.0, 25.0, 2.5),
                v: Vec3::new(side, -1.0, 0.0).normalized() * 30.0 + Vec3::new(0.0, 0.0, rise),
                w: Vec3::ZERO,
            };
            sim.launch_throw(state, Vec3::new(side * 40.0, 0.0, 0.0), 1, 2, false);
            let Ball::Thrown { path, .. } = &sim.ball else {
                panic!("expected a throw")
            };
            let k = *path.last();
            assert_eq!(path.stop, Some(1));
            sim.t = k.t - 1e-5;
            sim.update_thrown();
            assert!(!sim.done);
            sim.t += DT;
            sim.update_thrown();
            check_dead_cut(&sim, k.t, k.s.r, bb_rules::DeadBall::OutOfPlay);
            let Ball::Free { path, .. } = &sim.ball else {
                panic!("missing flight into seats")
            };
            assert!(path.t_end() > k.t);
        }
    }
}
