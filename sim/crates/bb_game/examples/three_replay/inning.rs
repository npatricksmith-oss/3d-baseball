use super::*;
use bb_game::orders::PlayerView;
use bb_game::roster::POSITION_CODE;
use bb_game::running::{Action, Pickoff};
use bb_rules::{Event, Half, PitchCall, RulesState};

pub fn snapshot(st: &RulesState) -> Value {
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
            PitchCall::Ball
                | PitchCall::CalledStrike
                | PitchCall::SwingingStrike
                | PitchCall::MissedBunt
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
        let walked = game.managers_call();
        let side = game.st.half.batting();
        let inning = game.st.inning;
        let selected = game.st.inning == n && (half == "both" || half == ["top", "bottom"][side]);
        let before = selected.then(|| snapshot(&game.st));
        // A pickoff can end the half or the game before another pitch.
        let Some(action) = game.step_action() else {
            break;
        };
        let Some(before) = before else { continue };
        let mut play = record(game, action, inning, side, before)?;
        tell_walk(walked, &mut play);
        plays.push(play);
    }
    if plays.is_empty() {
        return Err("that inning or half was not played".into());
    }
    Ok(plays)
}

/// Play and record the next action of a live game. `None` once the game is over.
#[allow(dead_code)] // Only the league example plays live games.
pub fn next(game: &mut Game) -> Result<Option<Value>, Box<dyn Error>> {
    if game.finished() {
        return Ok(None);
    }
    let walked = game.managers_call();
    let (inning, side, before) = (game.st.inning, game.st.half.batting(), snapshot(&game.st));
    match game.step_action() {
        Some(action) => {
            let mut play = record(game, action, inning, side, before)?;
            tell_walk(walked, &mut play);
            Ok(Some(play))
        }
        None => Ok(None),
    }
}

/// Name the batter whom a computer manager walked on purpose just before this action. No pitch
/// shows it.
fn tell_walk(walked: Option<PlayerView>, play: &mut Value) {
    if let Some(batter) = walked {
        play["pitch"]["walked"] = json!(batter.name);
    }
}

fn record(
    game: &Game,
    action: Action,
    inning: u8,
    side: usize,
    before: Value,
) -> Result<Value, Box<dyn Error>> {
    let mut after = snapshot(&game.st);
    // The rules may have already set up the next half. Hold the third out on screen.
    if game.st.half.batting() != side {
        after["outs"] = json!(3);
        after["inning"] = json!(inning);
        after["top"] = json!(side == 0);
    }
    let batter = match &action {
        Action::Pitch(step) => step.batter,
        Action::ThrowOver(pick) => pick.batter,
    };
    let mut play = match action {
        Action::Pitch(step) => pitch_replay(game, &step, side, before, after)?,
        Action::ThrowOver(pick) => pickoff_replay(game, &pick, before, after)?,
    };
    if play["summary"]
        .as_str()
        .is_some_and(|s| s.to_lowercase().contains("home run"))
    {
        play["pitch"]["homeRun"] = home_run_line(game, side, &play["batter"])?;
    }
    play["pitch"]["batterPosition"] = json!(position(game, side, batter));
    play["pitch"]["onDeck"] = on_deck(game, side, batter);
    let box_score = bb_stats::box_score(&game.log_through(u32::MAX))
        .map_err(|e| format!("box score: {e:?}"))?;
    // Every play carries the box score as it stands after it, so the viewer counts nothing.
    let line = line_score(game, inning, side, &box_score);
    play["pitch"]["box"] = json!({"line": line, "teams": box_teams(&box_score)});
    // The play that ends a half, or the game, carries the line score for the card shown after it.
    if game.st.half.batting() != side || game.finished() {
        if !game.finished() {
            play["pitch"]["dueUp"] = due_up(game, &box_score);
        }
        play["pitch"]["lineScore"] = line;
    }
    Ok(play)
}

/// Where the batter plays today: "SS", "DH", or "PH" until a pinch hitter has a place in the field.
fn position(game: &Game, side: usize, batter: u16) -> Option<&'static str> {
    let id = game.rosters.player(batter)?.player_id;
    let lineup = &game.st.lineups.as_ref()?.sides[side];
    Some(match lineup.position_of(id) {
        Some(n) => POSITION_CODE[n as usize - 1],
        None if lineup.dh == Some(id) => "DH",
        None => "PH",
    })
}

/// The next three hitters of the club at bat, after the man at the plate. A live game has no later
/// pitches from which the viewer could read them.
fn on_deck(game: &Game, side: usize, batter: u16) -> Value {
    let order = &game.st.lineup[side];
    let Some(slot) = order.iter().position(|&id| id == batter) else {
        return Value::Null;
    };
    (1..=3)
        .map(|k| {
            let player = game.rosters.player(order[(slot + k) % 9]).unwrap();
            json!(player.full_name())
        })
        .collect()
}

/// Both clubs' batters, substitutes included, their pitchers, and the men left on base.
pub fn box_teams(score: &bb_stats::BoxScore) -> Value {
    [0, 1]
        .map(|side: usize| {
            let batters: Vec<_> = score.batting[side]
                .iter()
                .map(|b| {
                    json!({
                        "id": b.player_id, "name": b.name, "slot": b.batting_order,
                        "position": b.position_code(), "ab": b.ab, "r": b.runs, "h": b.h,
                        "doubles": b.doubles, "triples": b.triples, "hr": b.hr, "rbi": b.rbi,
                        "bb": b.bb, "k": b.k, "sf": b.sf, "hbp": b.hbp
                    })
                })
                .collect();
            let pitchers: Vec<_> = score.pitching[side]
                .iter()
                .map(|p| {
                    json!({
                        "id": p.player_id, "name": p.name, "starter": p.starter, "outs": p.outs,
                        "h": p.h, "r": p.r, "er": p.er, "bb": p.bb, "k": p.k, "hr": p.hr,
                        "pitches": p.pitches
                    })
                })
                .collect();
            json!({
                "batters": batters, "pitchers": pitchers,
                "lob": score.teams[side].left_on_base
            })
        })
        .into_iter()
        .collect()
}

/// The hitter of a home run and his home runs and runs batted in today, this one included.
fn home_run_line(game: &Game, side: usize, batter: &Value) -> Result<Value, Box<dyn Error>> {
    let agent = batter.as_u64().ok_or("home run without a batter")? as u16;
    let id = game
        .rosters
        .player(agent)
        .ok_or("unknown batter")?
        .player_id;
    let box_score =
        bb_stats::box_score(&game.log_through(u32::MAX)).map_err(|e| format!("home run: {e:?}"))?;
    let line = box_score.batting[side]
        .iter()
        .find(|b| b.player_id == id)
        .ok_or("home run missing from the box score")?;
    Ok(json!({"playerId": id, "today": [line.hr, line.rbi]}))
}

/// The next three hitters of the club about to bat, from its batting order as the half ends.
/// A live game has only one pitch of the next half, so the viewer cannot read them from the plays.
/// `today` is his hits and at-bats so far, null before his first at-bat.
fn due_up(game: &Game, box_score: &bb_stats::BoxScore) -> Value {
    let side = game.st.half.batting();
    (0..3)
        .map(|k| {
            let slot = (game.st.next_up[side] + k) % 9;
            let player = game.rosters.player(game.st.lineup[side][slot]).unwrap();
            let today = box_score.batting[side]
                .iter()
                .find(|b| b.player_id == player.player_id && b.ab > 0)
                .map(|b| [b.h, b.ab]);
            json!({
                "order": slot + 1, "name": player.full_name(),
                "playerId": player.player_id, "today": today
            })
        })
        .collect()
}

/// The line score as the sim's box score reads it from the event log so far: runs by inning
/// (a home half not batted has no entry, which the viewer shows as X once the game is final),
/// hits and errors. Read only; the game is not touched. The log already holds the start of the
/// next half, so while the game goes on each side is cut to the halves played, `inning` for the
/// side that just batted and for the home side after it, one fewer for the home side before it.
fn line_score(game: &Game, inning: u8, side: usize, box_score: &bb_stats::BoxScore) -> Value {
    let mut runs = box_score.linescore.clone();
    if !game.finished() {
        let played = [inning as usize, inning as usize - (side == 0) as usize];
        for (side_runs, n) in runs.iter_mut().zip(played) {
            side_runs.truncate(n);
        }
    }
    json!({
        "runs": runs,
        "total": box_score.teams.each_ref().map(|t| t.runs),
        "hits": box_score.teams.each_ref().map(|t| t.h),
        "errors": box_score.teams.each_ref().map(|t| t.errors),
        "final": game.finished(),
    })
}

fn pickoff_replay(
    game: &Game,
    pick: &Pickoff,
    before: Value,
    after: Value,
) -> Result<Value, Box<dyn Error>> {
    let bytes = timeline::encode_pickoff(pick, &game.st, &game.rosters);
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
    if let Some((by, at)) = c.picked_up {
        let up = c.ball.last().unwrap().1.z > 0.05;
        catches.push(json!({"id": by, "at": at as f32, "caughtInAir": up, "tags": []}));
    }
    let mut p = replay(play, catches, ball_spin(play, None), &game.rosters, None);
    // The root stops behind the reaching hand. Keep the actual end of the
    // glide, including a tag that cut it short, on the replay clock.
    if let Some(d) = pick.viz.runner_dives.first() {
        p["dive"] = json!({
            "runner": d.agent, "leave": d.t_leave as f32, "end": d.t_end as f32,
            "up": pick.back_up_at(d) as f32, "touch": c.t_touch as f32,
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
        ball_spin(play, Some(step)),
        &game.rosters,
        step.viz.pivot_slide,
    );
    p["slides"] = slides(step);
    let head_first = head_first(step);
    if !head_first.is_empty() {
        p["headFirst"] = json!(head_first);
    }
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
        "call": match call {
            // To everyone on the field they are a foul and a miss; "bunt" says the rest.
            bb_rules::PitchCall::FoulBunt => "Foul".to_string(),
            bb_rules::PitchCall::MissedBunt => "SwingingStrike".to_string(),
            call => format!("{call:?}"),
        },
        "fair": fair, "hitBatter": rec.hit_batter,
        "decision": rec.t_decide,
        "bunt": rec.bunt.as_ref().map(|b| json!({
            "hit": b.kind == bb_agents::bunt::BuntKind::ForHit,
            "turns": b.kind.turns_at(), "contact": b.t_c, "back": b.t_back, "home": b.goes_home(),
        })),
        "swing": rec.swing.as_ref().map(|s| [s.t_start(), s.t_c]),
        "contact": rec.contact_state.map(|c| c.0 as f32),
        "pitchType": format!("{:?}", rec.ty)
    });
    // The live track holds the ball's position every 1/30 s, so a ball beaten into the ground right
    // away has bounced before its next point. These are the figures as it left the bat.
    if let Some((speed, angle, _)) = rec.batted {
        p["pitch"]["exitSpeed"] = json!(speed as f32);
        p["pitch"]["launchAngle"] = json!(angle as f32);
    }
    // The pitch got away from the catcher: when it left him, and when he went after it.
    if let Some(l) = &step.viz.loose {
        p["pitch"]["loose"] =
            json!({"at": l.t_loose as f32, "go": l.track[1].0 as f32, "byHim": l.by_him});
    }
    // When an umpire called an infield fly, whether or not the ball was then caught.
    if let Some(at) = step.rules_events.iter().find_map(|e| match e {
        Event::InfieldFly { t } => Some(*t),
        _ => None,
    }) {
        p["pitch"]["infieldFly"] = json!(at as f32);
    }
    if p["summary"]
        .as_str()
        .is_some_and(|s| s.to_lowercase().contains("home run"))
    {
        // Where it would come down at field level with nothing in its way (physics-spec §12).
        p["pitch"]["projectedDistanceM"] = json!(rec.projected_distance_m);
    }
    add_tries(&mut p, step);
    // The first baseman waves the pitcher off: he takes the ball to the bag himself.
    if let Some((at, id, _)) = step.viz.first_base_call {
        p["firstBaseCall"] = json!({"at": at as f32, "id": id});
    }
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
    fn steal_tags_match_the_timeline_and_body_contact_suppresses_the_steal_call() {
        let (mut early, mut late) = (0, 0);
        // Send runners on marginal attempts too, to exercise both sides of the tag.
        let aggressive = bb_agents::running::AdvanceParams {
            caution_z: -1.0,
            first_to_third_z: -1.0,
            ..Default::default()
        };
        for seed in 0..4 {
            let mut game = Game::new(seed, true).with_advance(aggressive);
            while game.st.inning <= 2 {
                let before = snapshot(&game.st);
                let side = game.st.half.batting();
                let Some(action) = game.step_action() else {
                    break;
                };
                let Action::Pitch(mut step) = action else {
                    continue;
                };
                let tagged: Vec<_> = step.viz.contests.iter().filter(|c| c.tagged()).collect();
                if tagged.is_empty() {
                    continue;
                }
                let export = |s: &PitchStep| {
                    pitch_replay(&game, s, side, before.clone(), snapshot(&game.st)).unwrap()
                };
                let live = export(&step);
                let bytes = timeline::encode(&step, &game.st, &game.rosters);
                let clip = flatbuffers::root::<tl::PlayTimeline>(&bytes).unwrap();
                for c in tagged {
                    let tag = clip
                        .markers()
                        .unwrap()
                        .iter()
                        .find(|m| m.kind() == tl::MarkerKind::Tag && m.agent() == c.cover)
                        .unwrap();
                    let catches = live["catches"].as_array().unwrap();
                    let thrower = catches.iter().find(|v| v["id"] == c.thrower).unwrap();
                    let receiver = catches.iter().find(|v| v["id"] == c.cover).unwrap();
                    assert!(thrower["throwAt"].is_number() && receiver["at"].is_number());
                    assert_eq!(
                        receiver["tags"],
                        json!([{"at": tag.t(), "runner": c.runner}])
                    );
                    let result = if c.t_tag < c.t_touch {
                        early += 1;
                        "caught stealing"
                    } else {
                        late += 1;
                        if step.rules_events.iter().any(|e| matches!(e,
                            Event::RunnerAdvanced { runner, cause: bb_rules::AdvanceCause::Steal, .. }
                                if *runner == c.runner)) {
                            "stole"
                        } else {
                            "advanced to"
                        }
                    };
                    assert!(
                        live["summary"].as_str().unwrap().contains(result),
                        "{:?}",
                        live["summary"]
                    );
                }
                // A contradictory older recording can show the throw even
                // though the ball hit the batter. Keep the action and result.
                step.record.hit_batter = true;
                let dead = export(&step);
                assert_eq!(dead["catches"], live["catches"]);
                assert_eq!(dead["pitch"]["after"], live["pitch"]["after"]);
                let summary = dead["summary"].as_str().unwrap();
                assert!(!summary.contains("stole") && !summary.contains("caught stealing"));
                assert!(
                    !summary.is_empty() && live["summary"].as_str().unwrap().starts_with(summary)
                );
            }
        }
        assert!(
            early > 0 && late > 0,
            "early tags {early}, late tags {late}"
        );
    }

    /// Each throw on a ball in play carries how hurried its own release was, in the order the
    /// fielders let them go. A man who keeps the ball has none.
    #[test]
    fn a_throw_says_how_hurried_it_was() {
        let (mut set, mut hurried) = (0, 0);
        for seed in 0..4 {
            let mut game = Game::new(seed, true);
            loop {
                let before = snapshot(&game.st);
                let side = game.st.half.batting();
                let Some(action) = game.step_action() else {
                    break;
                };
                let Action::Pitch(step) = action else {
                    continue;
                };
                let v = &step.viz;
                if v.hurry.is_empty() {
                    continue;
                }
                assert_eq!(v.hurry.len(), v.released.len());
                let play = pitch_replay(&game, &step, side, before, snapshot(&game.st)).unwrap();
                for c in play["catches"].as_array().unwrap() {
                    let Some(at) = c["throwAt"].as_f64() else {
                        assert!(c["hurry"].is_null());
                        continue;
                    };
                    let k = v
                        .released
                        .iter()
                        .position(|&(t, id)| (t - at).abs() < 1e-4 && c["id"] == id)
                        .unwrap();
                    let hurry = c["hurry"].as_f64().unwrap();
                    assert!((hurry - v.hurry[k].0).abs() < 1e-6);
                    set += u32::from(hurry == 0.0);
                    hurried += u32::from(hurry > 0.5);
                }
            }
        }
        assert!(set > 0 && hurried > 0, "{set} set, {hurried} hurried");
    }

    #[test]
    fn swinging_strike_can_hit_the_batter_before_the_glove() {
        let mut checked = 0;
        for seed in 0..3 {
            let mut game = Game::new(seed, true);
            while game.st.inning == 1 {
                let before = snapshot(&game.st);
                let side = game.st.half.batting();
                let Some(action) = game.step_action() else {
                    break;
                };
                let Action::Pitch(mut step) = action else {
                    continue;
                };
                let miss = step.rules_events.iter().any(|e| {
                    matches!(
                        e,
                        Event::PitchResult {
                            call: PitchCall::SwingingStrike,
                            ..
                        }
                    )
                });
                if !miss
                    || step.record.hit_batter
                    || !step.viz.secured.is_empty()
                    || !step.pitch_flight.knots.iter().any(|k| k.s.r.y <= -0.4)
                {
                    continue;
                }
                let export = |s: &PitchStep| {
                    pitch_replay(&game, s, side, before.clone(), snapshot(&game.st)).unwrap()
                };
                let live = export(&step);
                assert!(
                    live["catches"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|v| v["receive"] == true)
                );
                // Same call as a miss, with the independent body contact flag set.
                step.record.hit_batter = true;
                let play = export(&step);
                assert_eq!(play["pitch"]["hitBatter"], true);
                assert_eq!(play["pitch"]["call"], "SwingingStrike");
                assert_eq!(play["pitch"]["after"], live["pitch"]["after"]);
                assert_eq!(play["catches"], json!([]));
                checked += 1;
            }
        }
        assert!(checked > 0, "no swinging strikes received by the catcher");
    }

    #[test]
    fn inning_matches_box_score_and_pitch_log() {
        let mut game = Game::new(1, true);
        let plays = export(&mut game, 2, "both").unwrap();
        let mut reference = Game::new(1, true);
        let mut index = 0;
        while reference.st.inning < 2 {
            if matches!(reference.step_action().unwrap(), Action::Pitch(_)) {
                index += 1;
            }
        }
        // Box scores are cumulative. Subtract the previous inning and check
        // each pitch against the corresponding prefix of the event log.
        let score = |game: &Game| bb_stats::box_score(&game.log_through(u32::MAX)).unwrap();
        let prior = score(&reference);
        let full = score(&game);
        for side in 0..2 {
            let count = plays
                .iter()
                .filter(|p| {
                    p["pitch"]["before"]["top"] == (side == 0) && p["pitch"]["call"] != "Pickoff"
                })
                .count();
            assert_eq!(
                count as u32,
                full.teams[side].pitches_seen - prior.teams[side].pitches_seen
            );
        }
        for p in plays {
            let pitch = &p["pitch"];
            let side = reference.st.half.batting();
            assert_eq!(pitch["before"], snapshot(&reference.st));
            let Action::Pitch(step) = reference.step_action().unwrap() else {
                assert_eq!(pitch["call"], "Pickoff");
                assert_eq!(pitch["beforePitch"], index);
                assert_eq!(p["index"], Value::Null);
                assert_eq!(pitch["after"]["score"], json!(reference.st.score()));
                continue;
            };
            assert_eq!(p["index"], index);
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
            assert_eq!(
                pitch["after"]["outs"],
                score(&reference).outs_by_half[2 + side]
            );
            assert_eq!(pitch["after"]["score"], json!(reference.st.score()));
            if pitch["after"]["outs"] != 3 {
                assert_eq!(pitch["after"], snapshot(&reference.st));
            }
        }
        assert_eq!(reference.st.inning, 3);
    }

    #[test]
    fn a_pickoff_can_end_the_inning_without_consuming_the_next_pitch() {
        use bb_game::play::FielderAttrs;
        // Give the defense a quick move and a runner to pick off with two
        // outs. Check every inning that ends on that throw.
        let mut checked = 0;
        for seed in 0..12 {
            let mut game = Game::new(seed, true).with_fielders(std::array::from_fn(|i| {
                FielderAttrs::average(i).with_throwing(80.0, 80.0, 80.0)
            }));
            while game.st.half == Half::Top {
                game.step_action().unwrap();
            }
            game.st.outs = 2;
            game.st.bases[0] = Some(game.st.lineup[1][8]);
            let before = snapshot(&game.st);
            let inning = game.st.inning;
            let plays = export(&mut game, inning, "bottom").unwrap();
            let (last, prior) = plays.split_last().unwrap();
            let pick = &last["pitch"];
            if pick["call"] != "Pickoff" {
                continue;
            }
            assert_eq!(last["summary"], "Picked off");
            assert_eq!(
                &pick["before"],
                prior.last().map_or(&before, |p| &p["pitch"]["after"])
            );
            assert_eq!(pick["before"]["outs"], 2);
            assert_eq!(pick["after"]["outs"], 3);
            assert_eq!(pick["after"]["inning"], inning);
            assert_eq!(pick["after"]["top"], false);
            let tags: Vec<_> = last["catches"]
                .as_array()
                .unwrap()
                .iter()
                .flat_map(|c| c["tags"].as_array().unwrap())
                .collect();
            let [tag] = tags.as_slice() else {
                panic!("expected one pickoff tag")
            };
            assert!(
                tag["runner"].is_number()
                    && pick["before"]["bases"]
                        .as_array()
                        .unwrap()
                        .contains(&tag["runner"])
            );
            assert_eq!((game.st.inning, game.st.half), (inning + 1, Half::Top));
            let first = game.step_pitch().unwrap();
            assert_eq!(pick["beforePitch"], first.play);
            checked += 1;
        }
        assert!(checked > 0, "no pickoffs for the third out");
    }

    /// The type is the one in the event log, the position is the box score's, and the hitters
    /// on deck are the next ones to bat unless their manager puts another man in their place.
    #[test]
    fn each_pitch_names_its_type_and_the_hitters_to_come() {
        let (mut turns, mut pinch_hitters) = (0, 0);
        let mut types = std::collections::BTreeSet::new();
        for seed in 0..3 {
            let mut game = Game::new(seed, true);
            let mut plays = vec![];
            while !game.finished() {
                let (inning, side, before) =
                    (game.st.inning, game.st.half.batting(), snapshot(&game.st));
                let Some(action) = game.step_action() else {
                    break;
                };
                let thrown = match &action {
                    Action::Pitch(step) => Some(step.record.ty),
                    Action::ThrowOver(_) => None,
                };
                let play = record(&game, action, inning, side, before).unwrap();
                match thrown {
                    Some(ty) => {
                        assert_eq!(play["pitch"]["pitchType"], format!("{ty:?}"));
                        types.insert(ty as u8);
                    }
                    None => assert!(play["pitch"]["pitchType"].is_null()),
                }
                assert_eq!(play["pitch"]["onDeck"].as_array().unwrap().len(), 3);
                let name = &play["pitch"]["batter"];
                let lines = play["pitch"]["box"]["teams"][side]["batters"].as_array();
                let line = lines.unwrap().iter().find(|b| b["name"] == *name);
                // The box score keeps "PH" for a man who has since taken the field.
                if let Some(line) = line.filter(|b| b["position"] != "PH") {
                    assert_eq!(play["pitch"]["batterPosition"], line["position"]);
                }
                plays.push((side, play));
            }
            for side in 0..2 {
                let ours: Vec<_> = plays
                    .iter()
                    .filter(|p| p.0 == side)
                    .map(|p| &p.1["pitch"])
                    .collect();
                for pair in ours.windows(2) {
                    // A half that ends on the bases brings the same man up again.
                    if pair[0]["batter"] == pair[1]["batter"] {
                        continue;
                    }
                    turns += 1;
                    if pair[1]["batter"] != pair[0]["onDeck"][0] {
                        let lines = pair[1]["box"]["teams"][side]["batters"].as_array();
                        let slot = |name: &serde_json::Value| {
                            let line = lines.unwrap().iter().find(|b| b["name"] == *name);
                            line.unwrap()["slot"].clone()
                        };
                        assert_eq!(slot(&pair[1]["batter"]), slot(&pair[0]["onDeck"][0]));
                        if pair[1]["batterPosition"] == "PH" {
                            pinch_hitters += 1;
                        } else {
                            // A new pitcher or fielder came in while the other side batted.
                            let inning = |p: &serde_json::Value| p["before"]["inning"].as_u64();
                            assert!(inning(pair[1]) > inning(pair[0]));
                        }
                    }
                }
            }
        }
        assert!(types.len() > 3, "{types:?}");
        assert!(
            turns > 150 && pinch_hitters > 0,
            "{turns} turns at bat, {pinch_hitters} pinch hitters"
        );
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
        assert_eq!(
            top.last().unwrap()["pitch"]["after"]["score"],
            bottom[0]["pitch"]["before"]["score"]
        );
        assert_eq!([top, bottom].concat(), half("both"));
    }
}
