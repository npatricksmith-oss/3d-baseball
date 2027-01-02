//! Shared BBTL to Three.js conversion for exhibitions and scheduled league games.
use bb_game::{
    game::{Game, PitchStep},
    roster::Rosters,
    timeline,
};
use bb_physics::ground::*;
use bb_schema::{Vec3f, tl};
use serde_json::{Value, json};
use std::{error::Error, f64::consts::FRAC_PI_4};

#[path = "inning.rs"]
pub mod inning;
#[path = "physical.rs"]
mod physical;

fn xyz(p: &Vec3f) -> [f32; 3] {
    [p.x(), p.y(), p.z()]
}

// Start and end on the replay clock, and the initial angular velocity in rad/s.
type Spin = (f32, f32, [f32; 3]);

// The timeline flattens live hits, catches and throws into one position track
// without spin. The original batted path is valid only until the first glove
// touch, including a deflection that never became a catch.
fn batted_spin(step: &PitchStep, start: f32, end: f32, spin: &mut Vec<Spin>) {
    let Some(path) = &step.batted else { return };
    let stop = step
        .facts
        .iter()
        .find_map(|fact| match fact {
            bb_rules::Input::GloveSecured { t, .. }
            | bb_rules::Input::BallTouched {
                t,
                what: bb_rules::Touch::Fielder { .. },
            } => Some(*t as f32),
            _ => None,
        })
        .unwrap_or(end)
        .min(end);
    for segment in &path.segments {
        if let Segment::Flight { tr, .. } = segment {
            let first = tr.first();
            let from = start.max(first.t as f32);
            let to = stop.min(tr.last().t as f32);
            if from < to {
                spin.push((from, to, first.s.w.to_array().map(|x| x as f32)));
            }
        }
    }
}

pub fn ball_spin(play: tl::PlayTimeline<'_>, step: Option<&PitchStep>) -> Vec<Spin> {
    let mut spin: Vec<Spin> = vec![];
    for segment in play.ball().unwrap().segments().unwrap() {
        let knots = segment.knots().unwrap();
        // A steal takes over at plate crossing, before free flight ends.
        if let Some(first) = knots.iter().next() {
            let start = first.t();
            spin.truncate(spin.partition_point(|s| s.0 < start));
            if let Some(last) = spin.last_mut() {
                last.1 = last.1.min(start);
            }
            let end = knots.get(knots.len() - 1).t();
            if segment.mode() == tl::BallMode::Flight && start < end {
                if let Some(w) = segment.spin_radps() {
                    spin.push((start, end, xyz(w)));
                } else if let Some(step) = step {
                    batted_spin(step, start, end, &mut spin);
                }
            }
        }
    }
    spin
}

pub fn replay(
    play: tl::PlayTimeline<'_>,
    catches: Vec<Value>,
    spin: Vec<Spin>,
    rosters: &Rosters,
    slide: Option<bb_game::live::PivotSlide>,
) -> Value {
    let mut ball: Vec<(f32, _, _)> = vec![];
    for segment in play.ball().unwrap().segments().unwrap() {
        let knots = segment.knots().unwrap();
        // A steal takes over at plate crossing, before free flight ends.
        // Keep equal-time incoming and outgoing velocities at bat contact.
        if let Some(first) = knots.iter().next() {
            ball.truncate(ball.partition_point(|k| k.0 <= first.t()));
        }
        for k in knots {
            ball.push((k.t(), xyz(k.r()), xyz(k.v())));
        }
    }
    let mut actors = vec![];
    for actor in play.actors().unwrap() {
        let mut track: Vec<_> = actor
            .root()
            .unwrap()
            .iter()
            .map(|k| (k.t(), xyz(k.p()), k.yaw()))
            .collect();
        let id = actor.agent();
        // The live play has the pitcher where his delivery leaves him. The pitch before it has
        // him on the rubber, so he would jump there as the ball is hit. The viewer draws the
        // delivery from the rubber to this place itself.
        let jump = |w: &[(f32, [f32; 3], f32)]| {
            let far = (w[1].1[0] - w[0].1[0]).hypot(w[1].1[1] - w[0].1[1]);
            f64::from(far) > 0.9 * bb_game::play::PITCHER_LANDS_M && w[1].0 - w[0].0 < 0.05
        };
        if id & 128 != 0
            && id & 127 == 1
            && let Some(i) = track.windows(2).position(jump)
        {
            let lands = track[i + 1].1;
            track[..=i].iter_mut().for_each(|k| k.1 = lands);
        }
        let player = rosters.player(id);
        let side = player.map(|p| {
            if p.throws == bb_observe::Hand::Left {
                -1
            } else {
                1
            }
        });
        let mut actor =
            json!({"id": id, "fielding": id & 128 != 0, "track": track, "throwingSide": side});
        // An agent id is a slot. Read its occupant on every action so the
        // same player can bat and field, and a reliever takes over the slot.
        if let Some(p) = player {
            actor["playerId"] = json!(p.player_id);
            actor["number"] = json!(p.number);
            actor["family"] = json!(p.family);
        }
        actors.push(actor);
    }
    let mut bat = vec![];
    if let Some(samples) = play.bat().and_then(|b| b.samples()) {
        for s in samples {
            let q = s.rot();
            bat.push((s.t(), xyz(s.knob()), [q.x(), q.y(), q.z(), q.w()]));
        }
    }
    let home_decisions: Vec<_> = play
        .beliefs()
        .and_then(|b| b.runners())
        .into_iter()
        .flatten()
        .filter(|r| matches!(r.coach_signal(), 1 | 2) && matches!(r.option(), 1 | 2))
        .map(|r| {
            json!({"at": r.t(), "runner": r.agent(), "go": r.coach_signal() == 2,
                "runnerGo": r.option() == 2})
        })
        .collect();
    // The first-base coach's sign, and the batter's own choice when he reaches the bag.
    let rows = play.beliefs().and_then(|b| b.runners());
    let first_sign = rows
        .and_then(|rows| rows.iter().find(|r| matches!(r.coach_signal(), 3 | 4)))
        .map(|s| {
            let choice = rows
                .into_iter()
                .flatten()
                .find(|r| r.coach_signal() == 0 && r.option() > 0 && r.agent() == s.agent());
            json!({"at": s.t(), "runner": s.agent(), "go": s.coach_signal() == 4,
                "choice": choice.map(|c| json!({"at": c.t(), "go": c.option() == 2}))})
        });
    let setup = play.markers().and_then(|markers| {
        markers
            .iter()
            .find(|m| m.kind() == tl::MarkerKind::DeliveryStart)
            .map(|m| (m.agent(), m.t()))
    });
    // With men on he stops first. His step after the stop starts the pitch.
    let commit = setup.and_then(|(pitcher, start)| {
        let step = play
            .markers()?
            .iter()
            .find(|m| m.kind() == tl::MarkerKind::FirstStep && m.agent() == pitcher);
        Some(step.map_or(start, |m| m.t()))
    });
    let setup = setup.map(|(_, start)| start);
    json!({
        "deliveryStart": setup, "deliveryCommit": commit, "homeDecisions": home_decisions,
        "firstSign": first_sign,
        "pivotSlide": slide.map(|s| json!({"at": s.at as f32, "end": s.end as f32,
            "runner": s.runner, "fielder": s.fielder})),
        "index": play.play_index(), "summary": play.summary(), "duration": play.duration_s(),
        "speed": play.telemetry().map(|t| t.release_speed_mps()),
        "catches": catches, "ball": ball, "ballSpin": spin,
        "actors": actors, "bat": bat, "batter": play.batter()
    })
}

/// Runners' slides into second, third or home on a live play: when each left his feet, touched
/// the bag with his foot, came to a stop and was up again. A slide cut short by an out or
/// the end of the play has no touch. A slide home goes on past the plate: `to` is where it
/// ends, which can be after the play has.
pub fn slides(step: &PitchStep) -> Value {
    step.viz
        .runner_slides
        .iter()
        .map(|s| {
            let mut slide = json!({"runner": s.agent, "base": s.base, "start": s.t_leave as f32,
                "at": s.t_touch.is_finite().then_some(s.t_touch as f32),
                "end": s.t_end as f32, "up": s.t_up as f32, "headFirst": s.head_first});
            if s.base == 4 && s.t_touch.is_finite() {
                slide["to"] = json!([s.at_end.x, s.at_end.y, s.at_end.z]);
            } else if s.t_touch.is_finite() {
                slide["spot"] = json!([s.at_end.x, s.at_end.y, s.at_end.z]);
            }
            slide
        })
        .collect()
}

/// The runners who slide head first into the base they steal. The race of a steal chooses it.
pub fn head_first(step: &PitchStep) -> Vec<u16> {
    step.viz
        .contests
        .iter()
        .filter(|c| c.head_first)
        .map(|c| c.runner)
        .collect()
}

/// Runners' dives back to their base on a live play: when each left his feet, when his hand
/// stopped and when he was up again, and where his hand left from and ended. A dive cut
/// short by an out or the end of the play has no touch.
fn dives_back(step: &PitchStep) -> Vec<Value> {
    step.viz
        .runner_dives
        .iter()
        .filter(|d| d.t_up.is_finite())
        .map(|d| {
            json!({"runner": d.agent, "base": d.base, "leave": d.t_leave as f32,
                "end": d.t_end as f32, "up": d.t_up as f32,
                "touch": d.touched.then_some(d.t_end as f32),
                "from": [d.hand_leave.x, d.hand_leave.y, d.hand_leave.z],
                "to": [d.hand_end.x, d.hand_end.y, d.hand_end.z]})
        })
        .collect()
}

pub fn pitch_catches(step: &PitchStep) -> Vec<Value> {
    // The timeline's possession markers come from these same lists. Join
    // base touches and tags before rounding the simulation clock to timeline seconds.
    let fly = step.rules_events.iter().any(|e| {
        matches!(
            e,
            bb_rules::Event::RunnerOut {
                kind: bb_rules::OutKind::FlyOut,
                ..
            }
        )
    });
    let mut catches = vec![];
    for (i, &(at, id)) in step.viz.secured.iter().enumerate() {
        let next = step.viz.secured.get(i + 1).map_or(f64::INFINITY, |c| c.0);
        let release = step
            .viz
            .released
            .iter()
            .enumerate()
            .find(|&(_, &(t, by))| by == id && t >= at && t < next);
        // Keep the original catch-time base for older viewers. A carry can
        // touch a bag later, without another catch or a throw.
        let mut base = None;
        let mut touches = vec![];
        let mut tags = vec![];
        let end = release.map_or(next, |(_, r)| r.0);
        // How hurried the throw is: 0 when he is set, 1 as early as he can let it go. The throw
        // on a steal attempt has none.
        let hurry = release
            .and_then(|(k, _)| step.viz.hurry.get(k))
            .map(|h| h.0 as f32);
        // Steal rules stop at the winning touch or tag. Replay the full
        // physical contest, including a glove arriving after the touch.
        let owns = |fielder, t| fielder == id && t >= at && t < next && t <= end;
        for c in &step.viz.contests {
            if c.tagged() && owns(c.cover, c.t_tag) {
                tags.push(json!({"at": c.t_tag as f32, "runner": c.runner}));
            }
        }
        for fact in &step.facts {
            if let bb_rules::Input::TagContact {
                t,
                fielder,
                runner,
                holding_ball: true,
            } = fact
                && step.viz.contests.is_empty()
                && owns(*fielder, *t)
            {
                tags.push(json!({"at": *t as f32, "runner": runner}));
            }
            if let bb_rules::Input::BaseTouched {
                t,
                agent,
                base: bag,
                holding_ball: true,
            } = fact
                && *agent == id
            {
                if *t == at {
                    base = Some(*bag);
                } else if *t > at && *t < end {
                    touches.push(json!({"at": *t as f32, "base": bag}));
                }
            }
        }
        // A last-out dive has no low held-ball segment to identify the slide.
        let diving = step
            .viz
            .dives
            .iter()
            .any(|&(t, by, _, _)| by == id && t <= at && at < t + bb_game::live::DIVE_GETUP_S);
        let pitch = step.record.contact_state.is_none()
            && !step.record.bounced
            && step.viz.loose.is_none()
            && id & 127 == 2;
        let mut catch = json!({"id": id, "at": at as f32, "base": base, "touches": touches, "diving": diving,
            "tags": tags, "caughtInAir": i == 0 && (fly || pitch),
            "throwAt": release.map(|(_, r)| r.0 as f32), "hurry": hurry});
        if step.viz.bare_hands.contains(&(at, id)) {
            catch["bare"] = json!(true);
        }
        if release.is_some_and(|(_, r)| step.viz.jump_throws.contains(&(r.0, id))) {
            catch["jump"] = json!(true);
        }
        let kinds = &step.viz.throw_kinds;
        if let Some(k) = release.and_then(|(_, r)| kinds.iter().find(|k| (k.0, k.1) == (r.0, id))) {
            catch["throw"] = json!(k.2.name());
            catch["effort"] = json!((k.3 * 100.0).round() / 100.0);
        }
        catches.push(catch);
    }
    catches
}

/// Fielders' dives that did not get the ball: when he left his feet, when he is up again, and
/// where his glove reached (his own spot if his body did not move: then it is at the ball). A dive
/// with the ball in his glove at once is in the catches. One who gets the ball from the ground,
/// before he is up, has both: this dive, and the catch later.
fn missed_dives(step: &PitchStep) -> Vec<Value> {
    use bb_game::live::{DIVE_GETUP_S, REACH_M};
    let v = &step.viz;
    v.dives
        .iter()
        .filter(|&&(t, by, _, _)| {
            !v.secured
                .iter()
                .any(|&(at, id)| id == by && (at - t).abs() < 1e-6)
        })
        .map(|&(t, by, from, land)| {
            let (dx, dy) = (land.x - from.x, land.y - from.y);
            let d = dx.hypot(dy);
            // With the ball within his arm's reach his body stays where it is.
            let reach = if d > 1e-6 { REACH_M / d } else { 0.0 };
            let glove = [land.x + dx * reach, land.y + dy * reach];
            json!({"id": by, "at": t as f32, "up": (t + DIVE_GETUP_S) as f32, "glove": glove})
        })
        .collect()
}

/// Tries with the bare hand that did not hold the ball: the man, and when. One that held it is in
/// the catches (`bare`).
fn missed_bare_hands(step: &PitchStep) -> Vec<Value> {
    let v = &step.viz;
    v.bare_hands
        .iter()
        .filter(|&&try_| !v.secured.contains(&try_))
        .map(|&(at, id)| json!({"id": id, "at": at as f32}))
        .collect()
}

/// Write the dives of runners and fielders, and the balls that a bare hand did not hold, into a
/// play, if it has any.
pub fn add_tries(p: &mut Value, step: &PitchStep) {
    if let Some(recording) = physical::recording(step) {
        p["physicalFirst"] = recording;
    }
    if let Some(recording) = physical::outfield(step) {
        p["physicalOutfield"] = recording;
    }
    for (name, tries) in [
        ("divesBack", dives_back(step)),
        ("missedDives", missed_dives(step)),
        ("missedBareHands", missed_bare_hands(step)),
    ] {
        if !tries.is_empty() {
            p[name] = json!(tries);
        }
    }
}

// Continue clockwise from the right pole to the left, splitting at every
// height change. Store the endpoints so the viewer needs no field equations.
fn foul_walls(f: &Field) -> Vec<Value> {
    let root = std::f64::consts::SQRT_2;
    let side = |sign: f64| {
        let c = f.foul_clear_m;
        let at = |s: f64| [sign * (s + c) / root, (s - c) / root];
        [
            [sign * (root * c - f.backstop_m), -f.backstop_m],
            at(0.),
            at(f.dugout_from_m),
            at(f.dugout_to_m),
            at(f.foul_taper_m),
        ]
    };
    let points: Vec<_> = [[f.fence_rf / root, f.fence_rf / root]]
        .into_iter()
        .chain(side(1.).into_iter().rev())
        .chain(side(-1.))
        .chain([[-f.fence_lf / root, f.fence_lf / root]])
        .collect();
    points
        .windows(2)
        .map(|pair| {
            let [x, y] = pair[0];
            let [u, v] = pair[1];
            let w = f.ball_clearance((x + u) / 2., (y + v) / 2., 0.);
            let mut panel = json!({"from": pair[0], "to": pair[1], "height": f.wall_top(&w)});
            if f.is_dugout(&w) {
                panel["roof"] = json!(f.dugout_roof_m);
            }
            panel
        })
        .collect()
}

// Sample both curves at the same angles, including centre and the two poles.
// Four subdivisions of each original panel also keep near-pole chords short.
pub fn park(game: &Game) -> Value {
    let site = bb_game::park::get(game.park_index());
    let weather = game.weather();
    let field = game.field();
    const HALF: i32 = 192;
    let (fence, heights): (Vec<_>, Vec<_>) = (-HALF..=HALF)
        .map(|i| {
            let angle = FRAC_PI_4 * f64::from(i) / f64::from(HALF);
            let r = field.fence_at(angle);
            (
                [r * angle.sin(), r * angle.cos()],
                field.fence_height_at(angle),
            )
        })
        .unzip();
    json!({
        "id": site.index, "name": site.name, "wallColor": site.colors[0],
        "foulWalls": foul_walls(field), "elevationFt": weather.elevation_ft,
        "weather": {
            "tempF": weather.temp_f, "rain": weather.rain,
            "windMph": weather.wind_mph, "towardDeg": weather.toward_deg,
            // Minutes after midnight by the park's clock; 0 when not known.
            "firstPitchMin": weather.first_pitch_min, "sunny": weather.sunny
        },
        "fence": fence, "heights": heights, "height": field.tallest_fence(), "dirt": field.dirt_radius,
        "base": BASE_LINE_M, "rubber": PLATE_CENTER_M, "mound": MOUND_CENTER_M,
        "moundRadius": MOUND_R_M, "homeRadius": HOME_CIRCLE_R_M, "cut": BASE_CUT_R_M
    })
}

pub fn whole_game(game: &mut Game) -> Result<Vec<Value>, Box<dyn Error>> {
    let mut plays = vec![];
    while !game.finished() {
        let n = game.st.inning;
        plays.extend(inning::export(game, n, "both")?);
    }
    if game.st.status == bb_rules::Status::InProgress {
        return Err("game still tied at the simulator limit".into());
    }
    Ok(plays)
}

#[test]
fn replay_preserves_pitch_and_batted_spin_until_a_fielder_intervenes() {
    use bb_game::running::Action;
    let (mut pitches, mut hits, mut hops) = (0, 0, 0);
    let mut game = Game::new(1, true);
    while let Some(action) = game.step_action() {
        let Action::Pitch(mut step) = action else {
            continue;
        };
        let bytes = timeline::encode(&step, &game.st, &game.rosters);
        let play = flatbuffers::root::<tl::PlayTimeline>(&bytes).unwrap();
        let json = replay(
            play,
            pitch_catches(&step),
            ball_spin(play, Some(&step)),
            &game.rosters,
            step.viz.pivot_slide,
        );
        let spin: Vec<Spin> = serde_json::from_value(json["ballSpin"].clone()).unwrap();
        let pitch = spin.first().unwrap();
        assert_eq!(pitch.2, step.record.release.w.to_array().map(|x| x as f32));
        assert!(spin.iter().all(|s| s.0 < s.1));
        assert!(spin.windows(2).all(|pair| pair[0].1 <= pair[1].0));
        pitches += 1;

        let Some(path) = &step.batted else {
            // An unmeasured throw on a steal must not inherit the pitch's spin.
            assert_eq!(spin.len(), 1);
            if let Some(sample) = step.viz.batted.first() {
                assert!(pitch.1 <= sample[0] as f32);
            }
            continue;
        };
        let contact = path.t_start() as f32;
        assert_eq!(pitch.1, contact);
        if step.viz.batted.len() < 2 {
            continue;
        }
        let end = step.viz.batted.last().unwrap()[0] as f32;
        let stop = step.facts.iter().fold(end, |stop, fact| match fact {
            bb_rules::Input::GloveSecured { t, .. }
            | bb_rules::Input::BallTouched {
                t,
                what: bb_rules::Touch::Fielder { .. },
            } => stop.min(*t as f32),
            _ => stop,
        });
        for segment in &path.segments {
            let Segment::Flight { tr, .. } = segment else {
                continue;
            };
            let at = tr.first().t as f32;
            let to = stop.min(tr.last().t as f32);
            if to > at {
                let w = tr.first().s.w.to_array().map(|x| x as f32);
                assert!(
                    spin.contains(&(at, to, w)),
                    "missing flight {at}..{to} in {spin:?}"
                );
                hops += usize::from(at > contact);
            }
        }
        if step.viz.beyond.is_some() {
            continue;
        }
        assert!(spin.iter().all(|s| s.1 <= stop));
        let Some(flight) = spin.iter().find(|s| s.0 == contact) else {
            continue;
        };
        hits += 1;
        // Deflect each hit in mid-flight. The rest of its original path is hypothetical.
        let t = (flight.0 + flight.1) / 2.;
        step.facts.insert(
            0,
            bb_rules::Input::BallTouched {
                t: t.into(),
                what: bb_rules::Touch::Fielder {
                    x: 0.,
                    y: 0.,
                    on_ground: false,
                },
            },
        );
        let clipped = ball_spin(play, Some(&step));
        assert_eq!(clipped.last().unwrap().1, t);
    }
    assert!(
        pitches > 0 && hits > 0 && hops > 0,
        "{pitches} pitches, {hits} hits, {hops} hops"
    );
}
