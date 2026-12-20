//! Export an exhibition from the same BBTL timelines consumed by the native client.
use bb_game::{game::Game, timeline};
use bb_schema::tl;
use serde_json::{Value, json};
use std::{error::Error, fs, io::Write};

// Retain the existing exhibition format, including archived viewer compatibility.
const LEAGUE_ROSTERS: bool = false;

#[path = "three_replay/export.rs"]
mod export;
use export::{inning, pitch_catches, replay, whole_game};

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
    let park = export::park(&game);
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
            plays.push(replay(
                play,
                pitch_catches(&step),
                &game.rosters,
                step.viz.pivot_slide,
            ));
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
