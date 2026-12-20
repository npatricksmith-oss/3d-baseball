use super::*;
use bb_game::running::{Action, Pickoff};
use bb_rules::{Event, Half, PitchCall, RulesState};

fn snapshot(st: &RulesState) -> Value {
    json!({"inning": st.inning, "top": st.half == Half::Top,
        "balls": st.balls, "strikes": st.strikes, "outs": st.outs,
        "bases": st.bases, "score": st.score()})
}

// Infer a receive only when an untouched pitch reaches glove depth. Steals
// already have possession markers, and a strike can still hit the batter.
fn ordinary_receive(step: &PitchStep, call: PitchCall) -> Option<f32> {
    if step.record.hit_batter
        || step.record.contact_state.is_some()
        || !step.viz.secured.is_empty()
        || !matches!(
            call,
            PitchCall::Ball | PitchCall::CalledStrike | PitchCall::SwingingStrike
        )
    {
        return None;
    }
    step.pitch_flight
        .knots
        .iter()
        .find(|k| k.s.r.y <= -0.4)
        .map(|k| k.t as f32)
}

pub fn export(game: &mut Game, n: u8, half: &str) -> Result<Vec<Value>, Box<dyn Error>> {
    let mut plays = vec![];
    while game.st.inning <= n && !game.finished() {
        let side = game.st.half.batting();
        let inning = game.st.inning;
        let selected = game.st.inning == n && (half == "both" || half == ["top", "bottom"][side]);
        let before = selected.then(|| snapshot(&game.st));
        // A pickoff can end the half or the game before another pitch.
        let Some(action) = game.step_action() else {
            break;
        };
        let Some(before) = before else { continue };
        let mut after = snapshot(&game.st);
        // The rules may have already set up the next half. Hold the third out on screen.
        if game.st.half.batting() != side {
            after["outs"] = json!(3);
            after["inning"] = json!(n);
            after["top"] = json!(side == 0);
        }
        let mut play = match action {
            Action::Pitch(step) => pitch_replay(game, &step, side, before, after)?,
            Action::ThrowOver(pick) => pickoff_replay(game, &pick, before, after)?,
        };
        // The play that ends a half, or the game, carries the line score for the card shown after it.
        if game.st.half.batting() != side || game.finished() {
            play["pitch"]["lineScore"] = line_score(game, inning, side)?;
        }
        plays.push(play);
    }
    if plays.is_empty() {
        return Err("that inning or half was not played".into());
    }
    Ok(plays)
}

/// The line score as the sim's box score reads it from the event log so far: runs by inning
/// (a home half not batted has no entry, which the viewer shows as X once the game is final),
/// hits and errors. Read only; the game is not touched. The log already holds the start of the
/// next half, so while the game goes on each side is cut to the halves played, `inning` for the
/// side that just batted and for the home side after it, one fewer for the home side before it.
fn line_score(game: &Game, inning: u8, side: usize) -> Result<Value, Box<dyn Error>> {
    let box_score = bb_stats::box_score(&game.log_through(u32::MAX))
        .map_err(|e| format!("line score: {e:?}"))?;
    let mut runs = box_score.linescore;
    if !game.finished() {
        let played = [inning as usize, inning as usize - (side == 0) as usize];
        for (side_runs, n) in runs.iter_mut().zip(played) {
            side_runs.truncate(n);
        }
    }
    Ok(json!({
        "runs": runs,
        "total": box_score.teams.each_ref().map(|t| t.runs),
        "hits": box_score.teams.each_ref().map(|t| t.h),
        "errors": box_score.teams.each_ref().map(|t| t.errors),
        "final": game.finished(),
    }))
}

fn pickoff_replay(
    game: &Game,
    pick: &Pickoff,
    before: Value,
    after: Value,
) -> Result<Value, Box<dyn Error>> {
    let bytes = timeline::encode_pickoff(pick, &game.st);
    let play = flatbuffers::root::<tl::PlayTimeline>(&bytes)?;
    let c = &pick.contest;
    let mut catches = vec![];
    if !c.wild {
        let (at, point) = c.ball.last().unwrap();
        catches.push(json!({
            "id": c.cover, "at": *at as f32, "caughtInAir": point.z > 0.05,
            "tags": [{"at": c.t_tag as f32, "runner": c.runner}]
        }));
    }
    let mut p = replay(play, catches, &game.rosters, None);
    // The root stops behind the reaching hand. Keep the actual end of the
    // glide, including a tag that cut it short, on the replay clock.
    if let Some(d) = pick.viz.runner_dives.first() {
        p["dive"] = json!({
            "runner": d.agent, "leave": d.t_leave as f32, "end": d.t_end as f32,
            "up": d.t_up as f32, "touch": c.t_touch as f32,
            "from": [d.hand_leave.x, d.hand_leave.y, d.hand_leave.z],
            "to": [d.hand_end.x, d.hand_end.y, d.hand_end.z]
        });
    }
    // Keep pitch indices stable even on consecutive throws to the same base.
    p["index"] = Value::Null;
    p["pitch"] = json!({
        "call": "Pickoff", "beforePitch": pick.before_pitch, "before": before, "after": after,
        "batter": game.rosters.player(pick.batter).unwrap().full_name(),
        "pitcher": game.rosters.player(c.thrower).unwrap().full_name()
    });
    Ok(p)
}

fn pitch_replay(
    game: &Game,
    step: &PitchStep,
    side: usize,
    before: Value,
    after: Value,
) -> Result<Value, Box<dyn Error>> {
    let bytes = timeline::encode(step, &game.st, &game.rosters);
    let play = flatbuffers::root::<tl::PlayTimeline>(&bytes)?;
    let mut p = replay(
        play,
        pitch_catches(step),
        &game.rosters,
        step.viz.pivot_slide,
    );
    let name = |id| game.rosters.player(id).unwrap().full_name();
    let rec = &step.record;
    // The landing estimate in rec.call can be reversed on the field.
    // A caught foul is in play but still has a foul ruling.
    let call = step
        .rules_events
        .iter()
        .find_map(|e| match e {
            Event::PitchResult { call, .. } => Some(*call),
            _ => None,
        })
        .ok_or("missing pitch result")?;
    let fair = step.rules_events.iter().find_map(|e| match e {
        Event::FairFoulDecided { fair } => Some(*fair),
        _ => None,
    });
    p["pitch"] = json!({
        "before": before, "after": after, "batter": name(step.batter),
        "pitcher": name(((1 - side as u16) << 8) | 0x81),
        "call": format!("{call:?}"), "fair": fair, "hitBatter": rec.hit_batter,
        "decision": rec.t_decide,
        "swing": rec.swing.as_ref().map(|s| [s.t_start(), s.t_c]),
        "contact": rec.contact_state.map(|c| c.0 as f32)
    });
    if let Some(at) = ordinary_receive(step, call) {
        let catcher = ((1 - side as u16) << 8) | 0x82;
        p["catches"] = json!([{"id": catcher, "at": at, "caughtInAir": true, "receive": true}]);
    }
    // The timeline already names every steal, tag and throwing error.
    // Keep only the pitch call if a contradictory record has body contact.
    if rec.hit_batter && !step.viz.contests.is_empty() {
        p["summary"] = json!(bb_game::describe::describe(
            rec.call,
            None,
            &step.rules_events,
            &step.facts,
            Some(&game.rosters)
        ));
    }
    if let Some(bat) = play.bat().and_then(|b| b.samples()) {
        p["duration"] = json!(play.duration_s().max(bat.get(bat.len() - 1).t()));
    }
    Ok(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steal_receiver_keeps_one_tag_at_the_timeline_time_even_when_late() {
        for (seed, index, safe) in [(150, 21, true), (219, 16, false)] {
            let mut game = Game::new(seed, true);
            for _ in 0..index {
                game.step_pitch().unwrap();
            }
            let step = game.step_pitch().unwrap();
            let c = &step.viz.contests[0];
            assert_eq!(c.t_touch <= c.t_tag, safe);
            let bytes = timeline::encode(&step, &game.st, &game.rosters);
            let clip = flatbuffers::root::<tl::PlayTimeline>(&bytes).unwrap();
            let tag = clip
                .markers()
                .unwrap()
                .iter()
                .find(|m| m.kind() == tl::MarkerKind::Tag && m.agent() == c.cover)
                .unwrap();
            let catches = pitch_catches(&step);
            let receiver = catches.iter().find(|v| v["id"] == c.cover).unwrap();
            assert_eq!(
                receiver["tags"],
                json!([{"at": tag.t(), "runner": c.runner}])
            );
        }
    }

    #[test]
    fn body_contact_preserves_the_record_but_does_not_announce_a_steal() {
        for (seed, index, result) in [
            (150, 21, "stole second"),
            (219, 16, "caught stealing second"),
        ] {
            let mut game = Game::new(seed, true);
            for _ in 0..index {
                game.step_pitch().unwrap();
            }
            let before = snapshot(&game.st);
            let side = game.st.half.batting();
            let mut step = game.step_pitch().unwrap();
            let export = |step: &PitchStep| {
                pitch_replay(&game, step, side, before.clone(), snapshot(&game.st)).unwrap()
            };
            let live = export(&step);
            assert!(live["summary"].as_str().unwrap().contains(result));
            assert!(live["catches"][0]["throwAt"].is_number());
            assert!(live["catches"][1]["at"].is_number());
            step.record.hit_batter = true;
            let dead = export(&step);
            assert_eq!(dead["catches"], live["catches"]);
            assert_eq!(dead["pitch"]["after"], live["pitch"]["after"]);
            assert!(!dead["summary"].as_str().unwrap().contains(result));
            assert!(dead["summary"].as_str().unwrap().contains("Strikeout"));
        }
    }

    #[test]
    fn swinging_strike_can_hit_the_batter_before_the_glove() {
        let mut game = Game::new(23, true);
        let before = snapshot(&game.st);
        let mut step = game.step_pitch().unwrap();
        let export = |step: &PitchStep| {
            pitch_replay(&game, step, 0, before.clone(), snapshot(&game.st)).unwrap()
        };
        assert_eq!(export(&step)["catches"][0]["receive"], true);
        // Same call as a miss, with the independent body contact flag set.
        step.record.hit_batter = true;
        let play = export(&step);
        assert_eq!(play["pitch"]["hitBatter"], true);
        assert_eq!(play["pitch"]["call"], "SwingingStrike");
        assert_eq!(play["pitch"]["after"]["strikes"], 1);
        assert_eq!(play["catches"], json!([]));
    }

    #[test]
    fn inning_matches_box_score_and_pitch_log() {
        let mut game = Game::new(1, true);
        let plays = export(&mut game, 2, "both").unwrap();
        let mut reference = Game::new(1, true);
        let mut index = 0;
        while reference.st.inning < 2 {
            reference.step_pitch().unwrap();
            index += 1;
        }
        // Box scores are cumulative. Subtract the previous inning and check
        // each pitch against the corresponding prefix of the event log.
        let score = |end| bb_stats::box_score(&game.log_through(end)).unwrap();
        let prior = score(index);
        let full = score(u32::MAX);
        for side in 0..2 {
            let count = plays
                .iter()
                .filter(|p| p["pitch"]["before"]["top"] == (side == 0))
                .count();
            assert_eq!(
                count as u32,
                full.teams[side].pitches_seen - prior.teams[side].pitches_seen
            );
        }
        for p in plays {
            let pitch = &p["pitch"];
            let side = reference.st.half.batting();
            assert_eq!(p["index"], index);
            assert_eq!(pitch["before"], snapshot(&reference.st));
            let step = reference.step_pitch().unwrap();
            assert_eq!(p["batter"], step.batter);
            assert!(step.rules_events.iter().any(|e| matches!(e,
                Event::PitchResult { call, .. } if pitch["call"] == format!("{call:?}")
            )));
            for event in &step.rules_events {
                if let Event::FairFoulDecided { fair } = event {
                    assert_eq!(pitch["fair"], *fair);
                }
            }
            assert_eq!(pitch["before"]["balls"], step.record.count.balls);
            assert_eq!(pitch["before"]["strikes"], step.record.count.strikes);
            index += 1;
            assert_eq!(pitch["after"]["outs"], score(index).outs_by_half[2 + side]);
            assert_eq!(pitch["after"]["score"], json!(reference.st.score()));
            if pitch["after"]["outs"] != 3 {
                assert_eq!(pitch["after"], snapshot(&reference.st));
            }
        }
        assert_eq!(reference.st.inning, 3);
    }

    #[test]
    fn pickoff_ends_the_sixth_without_consuming_the_first_pitch_of_the_seventh() {
        let mut game = Game::new(98, true);
        let plays = export(&mut game, 6, "bottom").unwrap();
        let last = plays.last().unwrap();
        assert_eq!(last["summary"], "Picked off");
        let pick = &last["pitch"];
        assert_eq!(pick["before"], plays[plays.len() - 2]["pitch"]["after"]);
        assert_eq!(pick["before"]["outs"], 2);
        assert_eq!(pick["after"]["outs"], 3);
        assert_eq!(pick["after"]["inning"], 6);
        assert_eq!(pick["after"]["top"], false);
        assert_eq!(
            last["catches"][0]["tags"][0]["runner"],
            pick["before"]["bases"][0]
        );
        assert_eq!((game.st.inning, game.st.half), (7, Half::Top));
        let first = game.step_pitch().unwrap();
        assert_eq!(pick["beforePitch"], first.play);
        assert_eq!(first.play, 187);
    }

    #[test]
    fn halves_join_without_losing_the_third_out_or_first_pitch() {
        let half = |h| export(&mut Game::new(1, true), 1, h).unwrap();
        let top = half("top");
        let bottom = half("bottom");
        assert_eq!(top.last().unwrap()["pitch"]["after"]["outs"], 3);
        assert_eq!(bottom[0]["pitch"]["before"]["outs"], 0);
        assert_eq!(bottom[0]["pitch"]["before"]["balls"], 0);
        assert_eq!(bottom[0]["pitch"]["before"]["strikes"], 0);
        assert_eq!(top[0]["pitch"]["after"]["balls"], 1);
        assert_eq!(top[0]["catches"][0]["receive"], true);
        assert_eq!(top[3]["pitch"]["after"]["bases"][0], top[0]["batter"]);
        assert_eq!([top, bottom].concat(), half("both"));
    }
}
