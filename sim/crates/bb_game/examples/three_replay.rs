//! Export a short reel from the same BBTL timelines consumed by the native client.
use bb_game::{
    game::{Game, PitchStep},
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
    let mut game = Game::new(seed, true);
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
        _ => return Err("expected SEED [--inning N [top|bottom|both] | --whole-game]".into()),
    };
    let field = game.field();
    let fence: Vec<_> = (-48..=48)
        .map(|i| {
            let angle = FRAC_PI_4 * i as f64 / 48.;
            let r = field.fence_at(angle);
            [r * angle.sin(), r * angle.cos()]
        })
        .collect();
    let park = json!({
        "fence": fence, "height": field.wall_height, "dirt": field.dirt_radius,
        "base": BASE_LINE_M, "rubber": PLATE_CENTER_M, "mound": MOUND_CENTER_M,
        "moundRadius": MOUND_R_M, "homeRadius": HOME_CIRCLE_R_M, "cut": BASE_CUT_R_M
    });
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
fn whole_games_keep_pitch_numbers_and_run_through_walk_offs_and_extra_innings() {
    // A short regulation length gives the exporter games that can go to
    // extras or end on a walk-off without fixing any result in advance.
    let start = |seed| {
        let mut g = Game::new(seed, true);
        g.st.options.innings = 1;
        g
    };
    let (mut extras, mut walk_offs) = (0, 0);
    for seed in 0..8 {
        let mut game = start(seed);
        let plays = whole_game(&mut game).unwrap();
        let mut pitches = 0;
        let mut expected = json!({"inning": 1, "top": true, "outs": 0, "score": [0, 0],
            "balls": 0, "strikes": 0, "bases": [null, null, null]});
        for (index, play) in plays.iter().enumerate() {
            let pitch = &play["pitch"];
            if pitch["call"] == "Pickoff" {
                assert_eq!(play["index"], Value::Null);
                assert_eq!(pitch["beforePitch"], pitches);
            } else {
                assert_eq!(play["index"], pitches);
                pitches += 1;
            }
            assert_eq!(pitch["before"], expected, "seed {seed}, action {index}");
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
        assert_eq!(game.st.status, bb_rules::Status::Final);
        let last = &plays.last().unwrap()["pitch"];
        let inning = last["before"]["inning"].as_u64().unwrap() as u8;
        if inning > game.st.options.innings {
            extras += 1;
            let separate = inning::export(&mut start(seed), inning, "both").unwrap();
            assert!(
                plays
                    .iter()
                    .filter(|p| p["pitch"]["before"]["inning"] == inning)
                    .eq(&separate)
            );
        }
        let result = game.finish();
        assert_eq!(pitches, result.pitches);
        assert_eq!(plays.len(), pitches as usize + result.pickoffs.len());
        assert_eq!(last["after"]["score"], json!(result.runs));
        if result.walk_off {
            walk_offs += 1;
            let before = &last["before"]["score"];
            assert_eq!(last["before"]["top"], false);
            assert!(before[1].as_u64().unwrap() <= before[0].as_u64().unwrap());
            assert!(result.runs[1] > result.runs[0]);
        }
    }
    assert!(walk_offs > 0, "no walk-offs");
    assert!(extras > 0, "no extra innings");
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
