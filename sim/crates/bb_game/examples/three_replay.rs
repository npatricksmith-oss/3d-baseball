//! Export a short reel from the same BBTL timelines consumed by the native client.
use bb_game::{
    game::{Game, PitchStep},
    park,
    roster::Rosters,
    timeline,
};
use bb_physics::ground::*;
use bb_schema::{Vec3f, tl};
use serde_json::{Value, json};
use std::{error::Error, f64::consts::FRAC_PI_4, fs, io::Write};

#[path = "three_replay/inning.rs"]
mod inning;

fn xyz(p: &Vec3f) -> [f32; 3] {
    [p.x(), p.y(), p.z()]
}

fn replay(play: tl::PlayTimeline<'_>, catches: Vec<Value>, rosters: &Rosters) -> Value {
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
        let track: Vec<_> = actor
            .root()
            .unwrap()
            .iter()
            .map(|k| (k.t(), xyz(k.p()), k.yaw()))
            .collect();
        let id = actor.agent();
        let side = rosters.player(id).map(|p| {
            if p.throws == bb_observe::Hand::Left {
                -1
            } else {
                1
            }
        });
        actors.push(
            json!({"id": id, "fielding": id & 128 != 0, "track": track, "throwingSide": side}),
        );
    }
    let mut bat = vec![];
    if let Some(samples) = play.bat().and_then(|b| b.samples()) {
        for s in samples {
            let q = s.rot();
            bat.push((s.t(), xyz(s.knob()), [q.x(), q.y(), q.z(), q.w()]));
        }
    }
    let setup = play.markers().and_then(|markers| {
        markers
            .iter()
            .find(|m| m.kind() == tl::MarkerKind::DeliveryStart)
            .map(|m| m.t())
    });
    json!({
        "deliveryStart": setup,
        "index": play.play_index(), "summary": play.summary(), "duration": play.duration_s(),
        "speed": play.telemetry().map(|t| t.release_speed_mps()),
        "catches": catches, "ball": ball, "actors": actors, "bat": bat, "batter": play.batter()
    })
}

fn pitch_catches(step: &PitchStep) -> Vec<Value> {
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
            .find(|&&(t, by)| by == id && t >= at && t < next);
        // Keep the original catch-time base for older viewers. A carry can
        // touch a bag later, without another catch or a throw.
        let mut base = None;
        let mut touches = vec![];
        let mut tags = vec![];
        let end = release.map_or(next, |r| r.0);
        // Steal rules stop at the winning touch or tag. Replay the full
        // physical contest, including a glove arriving after the touch.
        let owns = |fielder, t| fielder == id && t >= at && t < next && t <= end;
        for c in &step.viz.contests {
            if c.t_tag.is_finite() && owns(c.cover, c.t_tag) {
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
        let pitch = step.record.contact_state.is_none() && !step.record.bounced && id & 127 == 2;
        catches.push(
            json!({"id": id, "at": at as f32, "base": base, "touches": touches, "diving": diving,
            "tags": tags, "caughtInAir": i == 0 && (fly || pitch),
            "throwAt": release.map(|r| r.0 as f32)}),
        );
    }
    catches
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1).peekable();
    // The launcher supplies an exclusively opened file as stdout. Keep the
    // existing npm export command independent of the launcher's workspace.
    let stdout = args.next_if(|arg| arg == "--stdout").is_some();
    let seed = args.next().unwrap_or_else(|| "1".into()).parse::<u64>()?;
    let index = if args.next_if(|a| a == "--park").is_some() {
        let id = args.next().ok_or("missing park number")?.parse::<u16>()?;
        if id >= park::COUNT {
            return Err("expected a club park from 0 to 29".into());
        }
        id
    } else {
        park::REFERENCE
    };
    let mut game = Game::with_park(seed, true, &Default::default(), Default::default(), index);
    let plays = match args.next().as_deref() {
        None => reel(&mut game)?,
        Some("--whole-game") if args.next().is_none() => whole_game(&mut game)?,
        Some("--inning") => {
            let n = args.next().ok_or("missing inning number")?.parse()?;
            let half = args.next().unwrap_or_else(|| "both".into());
            if args.next().is_some() || !matches!(half.as_str(), "both" | "top" | "bottom") {
                return Err("expected --inning N [top|bottom|both]".into());
            }
            inning::export(&mut game, n, &half)?
        }
        _ => {
            return Err(
                "expected SEED [--park ID] [--inning N [top|bottom|both] | --whole-game]".into(),
            );
        }
    };
    let park = park_data(&game);
    let replay =
        serde_json::to_vec(&json!({"seed": seed.to_string(), "park": park, "plays": plays}))?;
    if stdout {
        std::io::stdout().lock().write_all(&replay)?;
    } else {
        fs::create_dir_all("public")?;
        fs::write("public/replay.json", replay)?;
    }
    Ok(())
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
fn park_data(game: &Game) -> Value {
    let site = park::get(game.park_index());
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
        "foulWalls": foul_walls(field), "elevationFt": game.weather().elevation_ft,
        "fence": fence, "heights": heights, "height": field.tallest_fence(), "dirt": field.dirt_radius,
        "base": BASE_LINE_M, "rubber": PLATE_CENTER_M, "mound": MOUND_CENTER_M,
        "moundRadius": MOUND_R_M, "homeRadius": HOME_CIRCLE_R_M, "cut": BASE_CUT_R_M
    })
}

#[test]
fn every_exported_wall_follows_the_playing_boundary() {
    for index in (0..park::COUNT).chain([park::REFERENCE]) {
        let site = park::get(index);
        let game = Game::with_park(1, true, &Default::default(), Default::default(), index);
        let p = park_data(&game);
        assert_eq!(p["name"], site.name);
        assert_eq!(p["wallColor"], site.colors[0]);
        let fence = p["fence"].as_array().unwrap();
        let heights = p["heights"].as_array().unwrap();
        assert_eq!(heights.len(), fence.len());
        assert!(fence.len() >= 3);
        assert_eq!(p["id"], index);
        assert_eq!(p["height"], site.field.tallest_fence());
        assert_eq!(p["elevationFt"], site.elevation_ft);
        let mut dugouts = 0;
        let mut previous = fence.last().unwrap();
        for panel in p["foulWalls"].as_array().unwrap() {
            let from = &panel["from"];
            let to = &panel["to"];
            for axis in 0..2 {
                assert!(
                    (previous[axis].as_f64().unwrap() - from[axis].as_f64().unwrap()).abs() < 1e-9
                );
            }
            previous = to;
            for t in [0.001, 0.5, 0.999] {
                let mix = |axis: usize| {
                    (1. - t) * from[axis].as_f64().unwrap() + t * to[axis].as_f64().unwrap()
                };
                let w = site.field.ball_clearance(mix(0), mix(1), 0.);
                assert!(w.dist.abs() < 1e-9);
                assert_eq!(panel["height"], site.field.wall_top(&w));
                assert_eq!(panel["roof"].is_number(), site.field.is_dugout(&w));
            }
            if panel["roof"].is_number() {
                dugouts += 1;
                assert_eq!(panel["roof"], site.field.dugout_roof_m);
            }
        }
        assert_eq!(dugouts, 2);
        for axis in 0..2 {
            assert!(
                (previous[axis].as_f64().unwrap() - fence[0][axis].as_f64().unwrap()).abs() < 1e-9
            );
        }
        // Compare every front edge and its midpoint to the continuous curves.
        for (points, tops) in fence.windows(2).zip(heights.windows(2)) {
            for t in [0., 0.5, 1.] {
                let mix =
                    |a: &Value, b: &Value| (1. - t) * a.as_f64().unwrap() + t * b.as_f64().unwrap();
                let x = mix(&points[0][0], &points[1][0]);
                let y = mix(&points[0][1], &points[1][1]);
                let angle = x.atan2(y);
                assert!((site.field.fence_at(angle) - x.hypot(y)).abs() < 0.001);
                assert!(
                    (site.field.fence_height_at(angle) - mix(&tops[0], &tops[1])).abs() < 0.0001
                );
            }
        }
    }
}

fn reel(game: &mut Game) -> Result<Vec<Value>, Box<dyn Error>> {
    let mut plays = vec![];
    while let Some(step) = game.step_pitch() {
        let bytes = timeline::encode(&step, &game.st, &game.rosters);
        let play = flatbuffers::root::<tl::PlayTimeline>(&bytes)?;
        if play.telemetry().is_some_and(|t| t.pitch_call() == 6) {
            plays.push(replay(play, pitch_catches(&step), &game.rosters));
            if plays.len() == 6 {
                break;
            }
        }
    }
    if plays.is_empty() {
        return Err("no balls in play".into());
    }
    Ok(plays)
}

fn whole_game(game: &mut Game) -> Result<Vec<Value>, Box<dyn Error>> {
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
fn seed_7_walks_off_in_the_eleventh() {
    let mut game = Game::new(7, true);
    let plays = whole_game(&mut game).unwrap();
    assert_eq!(plays.len(), 288);
    let mut pitches = 0;
    let mut expected = json!({"inning": 1, "top": true, "outs": 0, "score": [0, 0],
        "balls": 0, "strikes": 0, "bases": [null, null, null]});
    for (index, play) in plays.iter().enumerate() {
        let pitch = &play["pitch"];
        if pitch["call"] == "Pickoff" {
            assert_eq!(index, 168);
            assert_eq!(play["index"], Value::Null);
            assert_eq!(pitch["beforePitch"], pitches);
        } else {
            assert_eq!(play["index"], pitches);
            pitches += 1;
        }
        assert_eq!(pitch["before"], expected, "pitch {index}");
        assert_eq!(pitch["after"]["inning"], expected["inning"]);
        assert_eq!(pitch["after"]["top"], expected["top"]);
        expected = pitch["after"].clone();
        // The viewer holds the third out on screen until the next pitch.
        if expected["outs"] == 3 {
            let bottom = expected["top"] == false;
            if bottom {
                expected["inning"] = json!(expected["inning"].as_u64().unwrap() + 1);
            }
            expected["top"] = json!(bottom);
            expected["outs"] = json!(0);
        }
    }
    assert_eq!(pitches, 287);
    let last = &plays.last().unwrap()["pitch"];
    assert_eq!(last["before"]["inning"], 11);
    assert_eq!(last["before"]["top"], false);
    assert_eq!(last["before"]["score"], json!([2, 2]));
    assert_eq!(last["after"]["score"], json!([2, 3]));
    assert_eq!(game.st.status, bb_rules::Status::Final);
    assert!(game.st.walk_off);

    let tenth = inning::export(&mut Game::new(7, true), 10, "both").unwrap();
    assert!(
        plays
            .iter()
            .filter(|p| p["pitch"]["before"]["inning"] == 10)
            .eq(&tenth)
    );
}

#[test]
fn whole_game_continues_past_thirty() {
    let mut game = Game::new(42, true);
    game.st.inning = 31;
    for runs in &mut game.st.runs_by_inning {
        runs.resize(31, 0);
    }
    let plays = whole_game(&mut game).unwrap();
    assert_eq!(plays[0]["pitch"]["before"]["inning"], 31);
    assert!(game.finished());
    assert_ne!(game.st.score()[0], game.st.score()[1]);
}
