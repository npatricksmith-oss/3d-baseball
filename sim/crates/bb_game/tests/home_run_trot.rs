//! A home run on screen (A16): after the ball clears the fence, the timeline has the batter and
//! every runner trot round to home, touching each base still ahead of them in order (OBR 5.06(b)(4)(A):
//! the batter and runners must touch the bases in order on a home run), at a trot, and the clip
//! lasts until the last of them scores. Checked against the rules and the timeline's own tracks.

use bb_agents::running::{LEAGUE_TAU_S, LEAGUE_TOP_SPEED_MPS};
use bb_game::{
    game::{Game, PitchStep},
    live::{LiveInput, simulate_live},
    play::{FielderAttrs, RunnerIn},
};
use bb_math::Vec3;
use bb_observe::Hand;
use bb_physics::{
    BallState, FlightEnv,
    flight::Crossing,
    ground::{Field, Segment, WallKind, batted_path},
};
use bb_rules::{Event, Half, Input, PaResult, PlayState, Touch, step};

const H: f32 = 19.397_3; // 27.432 / √2: first base is at (H, H), second (0, 2H), third (−H, H)

#[test]
fn home_run_trots_touch_every_base_ahead_and_end_at_home() {
    let bases = [(H, H), (0.0, 2.0 * H), (-H, H), (0.0, 0.0)];
    let (mut homers, mut runners) = (0, 0);
    // Sample enough games for several home runs.
    for seed in 0..80u64 {
        if homers >= 8 {
            break;
        }
        let mut g = Game::new(seed, true);
        while let Some(s) = g.step_pitch() {
            if !s.rules_events.iter().any(|e| matches!(e, Event::PlateAppearanceEnded { result: PaResult::HomeRun, .. })) {
                continue;
            }
            homers += 1;
            let bytes = bb_game::timeline::encode(&s, &g.st, &g.rosters);
            let tl = flatbuffers::root::<bb_schema::tl::PlayTimeline>(&bytes).unwrap();
            let dead = tl.markers().unwrap().iter().find(|m| m.kind() == bb_schema::tl::MarkerKind::BallDead).map(|m| m.t()).expect("a home run's BallDead marker");
            // Everyone who scored: the batter and the runners on base (RunScored).
            let scorers: Vec<u16> = s.rules_events.iter().filter_map(|e| if let Event::RunScored { runner } = e { Some(*runner) } else { None }).collect();
            for track in tl.actors().unwrap().iter().filter(|a| scorers.contains(&a.agent())) {
                runners += 1;
                let knots: Vec<_> = track.root().unwrap().iter().filter(|k| k.t() >= dead).map(|k| (k.t(), k.p().x(), k.p().y())).collect();
                let (t_last, x, y) = *knots.last().unwrap();
                assert!(x.hypot(y) < 0.3, "seed {seed} play {}: {:#x} ends at ({x:.2}, {y:.2}), not home", s.play, track.agent());
                assert!(t_last <= tl.duration_s() + 1e-3, "the clip covers the trot");
                // The bases he passes after the ball is gone, in order, ending at home: each
                // touched (within 0.3 m of its centre) after the one before.
                let mut next = 0usize;
                let first = knots[0];
                // Bases already behind him: those nearer home along the path than where he starts.
                let along = |x: f32, y: f32| -> f32 {
                    // Progress round the bases, 0..4, from the nearest leg.
                    let mut best = (f32::INFINITY, 0.0);
                    let pts = [(0.0f32, 0.0f32), bases[0], bases[1], bases[2], bases[3]];
                    for k in 0..4 {
                        let (ax, ay, bx, by) = (pts[k].0, pts[k].1, pts[k + 1].0, pts[k + 1].1);
                        let (dx, dy) = (bx - ax, by - ay);
                        let u = (((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
                        let d = (x - ax - dx * u).hypot(y - ay - dy * u);
                        if d < best.0 {
                            best = (d, k as f32 + u);
                        }
                    }
                    best.1
                };
                let start = along(first.1, first.2);
                while next < 4 && (next as f32 + 1.0) <= start + 0.02 {
                    next += 1;
                }
                let mut t_touch = Vec::new();
                for &(t, x, y) in &knots {
                    if next < 4 && (x - bases[next].0).hypot(y - bases[next].1) < 0.3 {
                        t_touch.push(t);
                        next += 1;
                    }
                }
                assert_eq!(
                    next,
                    4,
                    "seed {seed} play {}: {:#x} from progress {start:.2} missed a base",
                    s.play,
                    track.agent()
                );
                // At a trot: from his first base touch to home his usual pace is 4.8 m/s (the
                // middle one of his speeds between knots). Over the whole stretch he averages
                // a little less or more, 4–5.3 m/s: he slows to a stop on the plate, and a man
                // who was running when the ball left eases down to the trot (2026-12-20).
                if t_touch.len() >= 2 {
                    let legs = (t_touch.len() - 1) as f32 * 27.432;
                    let v = legs / (t_touch.last().unwrap() - t_touch[0]);
                    assert!(
                        (4.0..=5.3).contains(&v),
                        "seed {seed} play {}: trot {v:.2} m/s",
                        s.play
                    );
                    let mut paces: Vec<f32> = knots
                        .windows(2)
                        .filter(|w| w[0].0 >= t_touch[0])
                        .map(|w| (w[1].1 - w[0].1).hypot(w[1].2 - w[0].2) / (w[1].0 - w[0].0))
                        .collect();
                    paces.sort_by(f32::total_cmp);
                    let usual = paces[paces.len() / 2];
                    assert!(
                        (4.7..=4.9).contains(&usual),
                        "seed {seed} play {}: he trots at {usual:.2} m/s",
                        s.play
                    );
                }
            }
        }
    }
    assert!(homers >= 5 && runners >= homers, "{homers} home runs, {runners} trots");
}

// The owner's saved play, seed 29344 play 9: the ball's track stopped as it cleared the fence,
// so there was nothing to watch after the wall. It now flies on to where it comes down. The
// check is independent of that flight: the swing's own projected distance (the batted ball
// flown from contact with no park, `bb_world::pitch`) is where it must land.
#[test]
fn a_home_run_ball_flies_on_past_the_fence_to_where_it_comes_down() {
    let field = bb_physics::ground::Field::default();
    let r = 0.036_888;
    let (mut homers, mut clean) = (0, 0);
    let mut by_the_pole = 0;
    // Scan games until we have checked multiple fence home runs and clean flights (no pinned
    // seed; AGENTS.md rule 9). A beside-the-pole home run keeps its own track down into the
    // seats with no flight on. Games have about one in 300, so each clean home run is also
    // struck again, turned toward each pole until it leaves there.
    for seed in 0..1000u64 {
        if homers >= 8 && clean >= 5 {
            break;
        }
        let mut g = Game::new(seed, true);
        while let Some(s) = g.step_pitch() {
            if !s.rules_events.iter().any(|e| matches!(e, Event::PlateAppearanceEnded { result: PaResult::HomeRun, .. })) {
                continue;
            }
            homers += 1;
            let at = format!("seed {seed} play {}", s.play);
            let bytes = bb_game::timeline::encode(&s, &g.st, &g.rosters);
            let tl = flatbuffers::root::<bb_schema::tl::PlayTimeline>(&bytes).unwrap();
            let dead = tl.markers().unwrap().iter().find(|m| m.kind() == bb_schema::tl::MarkerKind::BallDead).expect("a home run's BallDead marker");
            let (t_dead, p_dead) = (dead.t(), dead.p().unwrap());
            let segs = tl.ball().unwrap().segments().unwrap();
            // Over the fence, or over another wall beside a pole: by where it left the field.
            let over_fence = field.ball_clearance(p_dead.x() as f64, p_dead.y() as f64, r).kind == bb_physics::ground::WallKind::Fence;
            assert_eq!(segs.len(), if over_fence { 3 } else { 2 }, "{at}: the pitch, the batted ball, and a flight on only over the fence");
            if !over_fence {
                by_the_pole += 1;
                continue;
            }
            let last = segs.get(segs.len() - 1).knots().unwrap();
            let (k0, k1) = (last.get(0), last.get(last.len() - 1));
            // It starts where and when the ball's own track ended (no jump on screen), still
            // going out. (For a ball that touched nothing that is where it cleared the fence,
            // the marker's place: checked below.)
            let before = segs.get(segs.len() - 2).knots().unwrap();
            let kp = before.get(before.len() - 1);
            assert!((k0.t() - t_dead).abs() < 1e-3 && (kp.t() - k0.t()).abs() < 0.02, "{at}: flight on from {} s, track to {} s, dead at {t_dead} s", k0.t(), kp.t());
            let gap = ((k0.r().x() - kp.r().x()).powi(2) + (k0.r().y() - kp.r().y()).powi(2) + (k0.r().z() - kp.r().z()).powi(2)).sqrt();
            assert!(gap < 0.01, "{at}: it starts {gap} m from where the track ended");
            assert!(k0.r().x() * k0.v().x() + k0.r().y() * k0.v().y() > 0.0, "{at}: not going out");
            // It ends down at the field's level, outside the fence, later, inside the clip.
            let (x1, y1) = (k1.r().x() as f64, k1.r().y() as f64);
            assert!((k1.r().z() as f64 - r).abs() < 1e-3, "{at}: ends {} m up", k1.r().z());
            assert!(field.ball_clearance(x1, y1, r).dist < 0.0, "{at}: ends inside the park");
            assert!(k1.t() > t_dead && k1.t() <= tl.duration_s() + 1e-3, "{at}: ends at {} s", k1.t());
            // A ball that touched nothing on its way out comes down where the swing projected it.
            let touched = s.facts.iter().any(|f| matches!(f, bb_rules::Input::BallTouched { what, .. } if !matches!(what, bb_rules::Touch::OutOfPlay { .. })));
            if !touched {
                clean += 1;
                by_the_pole += turned_out_beside_a_pole(&s, seed, &field, r);
                let gap = ((k0.r().x() - p_dead.x()).powi(2) + (k0.r().y() - p_dead.y()).powi(2) + (k0.r().z() - p_dead.z()).powi(2)).sqrt();
                assert!(gap < 0.01, "{at}: it starts {gap} m from where it cleared the fence");
                let want = s.record.projected_distance_m.unwrap();
                // The track stops at first contact with the ground (centre at radius r).
                // The swing projects to centre height zero. Continue the last few milliseconds
                // at landing velocity to compare at the same height, even on a shallow drive.
                let dt = -(k1.r().z() as f64) / k1.v().z() as f64;
                let distance = (x1 + dt * k1.v().x() as f64).hypot(y1 + dt * k1.v().y() as f64);
                assert!((distance - want).abs() < 0.05, "{at}: lands {distance:.3} m out, projected {want:.3} m");
            }
            // The ball sampled across the fence does not jump or stop: 0.1 s either side of
            // the wall it has moved as far as its speed there says, within a tenth.
            let v0 = ((k0.v().x().powi(2) + k0.v().y().powi(2) + k0.v().z().powi(2)) as f64).sqrt();
            if k1.t() - t_dead > 0.1 {
                let before = ball_at(&tl, t_dead - 0.1);
                let after = ball_at(&tl, t_dead + 0.1);
                let d = ((after[0] - before[0]).powi(2) + (after[1] - before[1]).powi(2) + (after[2] - before[2]).powi(2)).sqrt();
                assert!((d / (0.2 * v0) - 1.0).abs() < 0.1, "{at}: {d:.2} m across the wall in 0.2 s at {v0:.1} m/s");
            }
        }
    }
    assert!(homers >= 5 && clean >= 5 && by_the_pole >= 5, "{homers} home runs, {clean} that touched nothing, {by_the_pole} over the wall beside a pole");
}

/// Strikes a home run's contact again, turned about home until it leaves beside each pole: over
/// the wall next to the fence there, with part of the ball still fair. Each of those is a home
/// run too, and must have the pitch and its own track only. Returns how many there were.
fn turned_out_beside_a_pole(s: &PitchStep, seed: u64, field: &Field, r: f64) -> usize {
    let env = FlightEnv::default_env();
    let (tc, struck) = s.record.contact_state.unwrap();
    let spray = struck.v.x.atan2(struck.v.y);
    let side = s.batter >> 8;
    let turned_to = |aim: f64| {
        let (sin, cos) = (aim - spray).sin_cos();
        let about_home = |v: Vec3| Vec3::new(v.x * cos + v.y * sin, v.y * cos - v.x * sin, v.z);
        BallState {
            r: struck.r,
            v: about_home(struck.v),
            w: about_home(struck.w),
        }
    };
    let mut found = 0;
    for pole in [-1.0, 1.0] {
        // Between straightaway and well foul, halve the range: over the fence is not far
        // enough round, foul is too far.
        let (mut fair_aim, mut foul_aim) = (0.0, pole * 80f64.to_radians());
        for _ in 0..24 {
            let aim = 0.5 * (fair_aim + foul_aim);
            let ball = turned_to(aim);
            let path = batted_path(&env, field, ball, tc, |_, _| (0.0, 0.0));
            let Some(Segment::Flight { tr, .. }) = path.segments.first() else {
                break;
            };
            let Some(t) = tr.find(Crossing::Boundary { field: *field, r }) else {
                break;
            };
            let at = tr.at(t).0;
            if !Field::fair_in_air(at.x, at.y, r) {
                foul_aim = aim;
                continue;
            }
            if field.ball_clearance(at.x, at.y, r).kind == WallKind::Fence {
                fair_aim = aim;
                continue;
            }
            let g = Game::new(seed, false);
            let mut st = g.st.clone();
            st.half = if side == 0 { Half::Top } else { Half::Bottom };
            st.batter = s.batter;
            st.runs_by_inning = [vec![0], vec![0]];
            st.play = PlayState::Dead;
            step(&mut st, &Input::PitchDelivered { t: 0.0 });
            step(&mut st, &Input::BatContact { t: tc });
            let runner = RunnerIn {
                id: s.batter,
                base: 0,
                speed: LEAGUE_TOP_SPEED_MPS,
                tau_s: LEAGUE_TAU_S,
            };
            let input = LiveInput {
                env: &env,
                field,
                ball,
                t_contact: tc,
                runners: vec![runner],
                fielders: core::array::from_fn(|i| ((1 - side) << 8) | 0x80 | (i as u16 + 1)),
                fattrs: core::array::from_fn(FielderAttrs::average),
                bodies: Default::default(),
                batter_box: Vec3::new(0.0, 0.0, 0.0),
                bats: Hand::Right,
                pitch_x: None,
                bat_yaw: None,
                swing_lead: None,
                seed,
                play: s.play,
                record: true,
                runner_start: Default::default(),
                tag_up: Default::default(),
                advance: Default::default(),
                of_home: None,
                sun: None,
            };
            let out = simulate_live(&input, &mut st);
            let left_at = out.facts.iter().find_map(|f| match f {
                Input::BallTouched {
                    what: Touch::OutOfPlay { x, y, .. },
                    ..
                } => Some((*x, *y)),
                _ => None,
            });
            let homer = out.events.iter().any(|e| {
                matches!(
                    e,
                    Event::PlateAppearanceEnded {
                        result: PaResult::HomeRun,
                        ..
                    }
                )
            });
            let Some((x, y)) = left_at.filter(|_| homer) else {
                break;
            };
            assert_ne!(field.ball_clearance(x, y, r).kind, WallKind::Fence);
            found += 1;
            let mut turned = s.clone();
            turned.viz.batted = out
                .ball_track
                .iter()
                .map(|(t, p)| [*t, p.x, p.y, p.z])
                .collect();
            turned.viz.beyond = out.beyond;
            turned.batted = Some(out.path);
            turned.rules_events = out.events;
            turned.facts = out.facts;
            let bytes = bb_game::timeline::encode(&turned, &st, &g.rosters);
            let tl = flatbuffers::root::<bb_schema::tl::PlayTimeline>(&bytes).unwrap();
            assert_eq!(
                tl.ball().unwrap().segments().unwrap().len(),
                2,
                "seed {seed} play {} turned to {:.2} degrees: over a wall beside the pole at ({x:.1}, {y:.1}), so no flight on",
                s.play,
                aim.to_degrees()
            );
            break;
        }
    }
    found
}

/// The ball at time `t` as a client reads it (`bb_ffi::bb_timeline_sample`): the last segment
/// begun by then, a cubic Hermite between its knots, held at its ends.
fn ball_at(tl: &bb_schema::tl::PlayTimeline, t: f32) -> [f64; 3] {
    let mut best = None;
    for seg in tl.ball().unwrap().segments().unwrap().iter() {
        if let Some(k) = seg.knots().filter(|k| !k.is_empty()) {
            if best.is_none() || k.get(0).t() <= t {
                best = Some(k);
            }
        }
    }
    let k = best.unwrap();
    let n = k.len();
    let i = (0..n).take_while(|&i| k.get(i).t() <= t).count();
    let v = |p: &bb_schema::Vec3f| [p.x() as f64, p.y() as f64, p.z() as f64];
    if i == 0 {
        return v(k.get(0).r());
    }
    if i >= n {
        return v(k.get(n - 1).r());
    }
    let (a, b) = (k.get(i - 1), k.get(i));
    let h = ((b.t() - a.t()) as f64).max(1e-6);
    let u = (t - a.t()) as f64 / h;
    let (p0, m0, p1, m1) = (v(a.r()), v(a.v()), v(b.r()), v(b.v()));
    let (u2, u3) = (u * u, u * u * u);
    core::array::from_fn(|j| (2.0 * u3 - 3.0 * u2 + 1.0) * p0[j] + (u3 - 2.0 * u2 + u) * h * m0[j] + (-2.0 * u3 + 3.0 * u2) * p1[j] + (u3 - u2) * h * m1[j])
}
