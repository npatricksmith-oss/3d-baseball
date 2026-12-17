use super::*;
use bb_game::pa::Call;
use bb_rules::{Half, RulesState};

fn snapshot(st: &RulesState) -> Value {
    json!({"inning": st.inning, "top": st.half == Half::Top,
        "balls": st.balls, "strikes": st.strikes, "outs": st.outs,
        "bases": st.bases, "score": st.score()})
}

pub fn export(game: &mut Game, n: u8, half: &str) -> Result<Vec<Value>, Box<dyn Error>> {
    let mut plays = vec![];
    while game.st.inning <= n && !game.finished() {
        let side = game.st.half.batting();
        let selected = game.st.inning == n && (half == "both" || half == ["top", "bottom"][side]);
        let before = selected.then(|| snapshot(&game.st));
        let Some(step) = game.step_pitch() else { break };
        let Some(before) = before else { continue };
        let bytes = timeline::encode(&step, &game.st, &game.rosters);
        let play = flatbuffers::root::<tl::PlayTimeline>(&bytes)?;
        let mut p = replay(play, &step, &game.rosters);
        let mut after = snapshot(&game.st);
        // The rules may have already set up the next half. Hold the third out on screen.
        if step
            .rules_events
            .iter()
            .any(|e| matches!(e, bb_rules::Event::HalfInningEnded { .. }))
        {
            after["outs"] = json!(3);
            after["inning"] = json!(n);
            after["top"] = json!(side == 0);
        }
        let name = |id| game.rosters.player(id).unwrap().full_name();
        let rec = &step.record;
        p["pitch"] = json!({
            "before": before, "after": after, "batter": name(step.batter),
            "pitcher": name(((1 - side as u16) << 8) | 0x81),
            "call": format!("{:?}", rec.call), "decision": rec.t_decide,
            "swing": rec.swing.as_ref().map(|s| [s.t_start(), s.t_c]),
            "contact": rec.contact_state.map(|c| c.0 as f32)
        });
        // Ordinary receives aren't live-ball possession markers. Use the pitch
        // sample at glove depth, preserving actual catches and throws on steals.
        if matches!(
            rec.call,
            Call::Ball | Call::CalledStrike | Call::SwingingStrike | Call::FoulTip
        ) && step.viz.secured.is_empty()
        {
            let catcher = ((1 - side as u16) << 8) | 0x82;
            let knots = play
                .ball()
                .unwrap()
                .segments()
                .unwrap()
                .get(0)
                .knots()
                .unwrap();
            let at = knots
                .iter()
                .find(|k| k.r().y() <= -0.4)
                .unwrap_or_else(|| knots.get(knots.len() - 1))
                .t();
            p["catches"] = json!([{"id": catcher, "at": at, "caughtInAir": true, "receive": true}]);
        }
        if let Some(bat) = play.bat().and_then(|b| b.samples()) {
            p["duration"] = json!(play.duration_s().max(bat.get(bat.len() - 1).t()));
        }
        plays.push(p);
    }
    if plays.is_empty() {
        return Err("that inning or half was not played".into());
    }
    Ok(plays)
}

#[cfg(test)]
mod tests {
    use super::*;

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
            assert_eq!(pitch["call"], format!("{:?}", step.record.call));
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
