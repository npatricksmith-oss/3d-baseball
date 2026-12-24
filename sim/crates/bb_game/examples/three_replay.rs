//! Export an exhibition from the same BBTL timelines consumed by the native client.
use bb_game::{game::Game, park, timeline, weather::Conditions};
use bb_schema::tl;
use serde_json::{Value, json};
use std::{error::Error, fs, io::Write};

// Retain the existing exhibition format, including archived viewer compatibility.
const LEAGUE_ROSTERS: bool = false;

#[path = "three_replay/export.rs"]
mod export;
use export::{inning, pitch_catches, replay, slides, whole_game};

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
    let weather = if args.next_if(|a| a == "--weather-seed").is_some() {
        let seed = args.next().ok_or("missing weather seed")?.parse::<u64>()?;
        // Midsummer, using Boston's climate for the reference park (docs/hud.md).
        let climate = if index == park::REFERENCE { 0 } else { index };
        Conditions::seeded(seed, climate, 110)
    } else {
        Conditions::default()
    };
    let mut game = Game::with_park(seed, true, &Default::default(), weather, index);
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
                "expected SEED [--park ID] [--weather-seed N] [--inning N [top|bottom|both] | --whole-game]"
                    .into(),
            );
        }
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

#[test]
fn exports_game_weather_including_calm_and_rain() {
    for weather in [
        Conditions::default(),
        Conditions {
            temp_f: 63,
            wind_mph: 12,
            toward_deg: 225,
            rain: true,
            ..Default::default()
        },
    ] {
        let game = Game::with_weather(1, true, &Default::default(), weather);
        let p = export::park(&game);
        assert_eq!(p["weather"]["tempF"], weather.temp_f);
        assert_eq!(p["weather"]["windMph"], weather.wind_mph);
        assert_eq!(p["weather"]["towardDeg"], weather.toward_deg);
        assert_eq!(p["weather"]["rain"], weather.rain);
    }
}

#[test]
fn every_exported_wall_follows_the_playing_boundary() {
    for index in (0..park::COUNT).chain([park::REFERENCE]) {
        let site = park::get(index);
        let game = Game::with_park(1, true, &Default::default(), Default::default(), index);
        let p = export::park(&game);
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
            let mut p = replay(
                play,
                pitch_catches(&step),
                export::ball_spin(play, Some(&step)),
                &game.rosters,
                step.viz.pivot_slide,
            );
            p["slides"] = slides(&step);
            plays.push(p);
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

/// Every play that ends a half names the next three places in the batting order, and those
/// hitters are the ones who then bat. Checked on every change of sides, not on a chosen play.
#[test]
fn half_ending_plays_name_the_next_three_hitters() {
    let (mut breaks, mut starts, mut names) = (0, std::collections::BTreeSet::new(), 0);
    let mut at_bats = 0;
    for seed in 1..=4 {
        let plays = whole_game(&mut Game::new(seed, true)).unwrap();
        let mut today = std::collections::BTreeMap::new();
        for (i, play) in plays.iter().enumerate() {
            let pitch = &play["pitch"];
            let next = plays.get(i + 1);
            let ends_half =
                next.is_some_and(|n| n["pitch"]["before"]["top"] != pitch["before"]["top"]);
            assert_eq!(
                pitch["dueUp"].is_array(),
                ends_half,
                "seed {seed}, action {i}"
            );
            if !ends_half {
                continue;
            }
            breaks += 1;
            let due = pitch["dueUp"].as_array().unwrap();
            assert_eq!(due.len(), 3);
            starts.insert(due[0]["order"].as_u64().unwrap());
            // Hits and at-bats today only grow, and no man has more hits than his club.
            let club = usize::from(pitch["before"]["top"] == true);
            for hitter in due.iter().filter(|h| !h["today"].is_null()) {
                let [h, ab] = [0, 1].map(|k| hitter["today"][k].as_u64().unwrap());
                assert!(h <= ab && ab > 0);
                assert!(h <= pitch["lineScore"]["hits"][club].as_u64().unwrap());
                let last = today
                    .insert(hitter["playerId"].as_u64().unwrap(), (h, ab))
                    .unwrap_or((0, 0));
                assert!(h >= last.0 && ab >= last.1);
            }
            // The half's hitters in turn, by the order place at the end of the agent id.
            let mut batted: Vec<(u64, &Value)> = vec![];
            for p in &plays[i + 1..] {
                if p["pitch"]["before"]["top"] == pitch["before"]["top"] {
                    break;
                }
                let place = p["batter"].as_u64().unwrap() & 127;
                if batted.last().map(|b| b.0) != Some(place) {
                    batted.push((place, &p["pitch"]["batter"]));
                }
            }
            for (k, (due, (place, name))) in due.iter().zip(&batted).enumerate() {
                assert_eq!(due["order"], *place, "seed {seed}, action {i}, hitter {k}");
                // A pinch hitter can take the place later, so names agree in most halves, not all.
                names += usize::from(due["name"] == **name);
            }
        }
        at_bats += today.len();
    }
    assert!(at_bats > 0, "nobody due up had batted before");
    assert!(
        breaks >= 60 && starts.len() > 1,
        "{breaks} breaks, starts {starts:?}"
    );
    assert!(
        names * 10 >= breaks * 20,
        "{names} names agree over {breaks} breaks"
    );
}

/// Every home run, and no other play, names its hitter's home runs and runs batted in today.
/// Checked on every home run found, not on a chosen play.
#[test]
fn home_runs_carry_the_hitters_figures_for_today() {
    let (mut found, mut earlier) = (0, 0);
    for seed in 1..=12 {
        let plays = whole_game(&mut Game::new(seed, true)).unwrap();
        let mut today = std::collections::BTreeMap::new();
        for (i, play) in plays.iter().enumerate() {
            let pitch = &play["pitch"];
            let summary = play["summary"].as_str().unwrap().to_lowercase();
            let homer = summary.contains("home run");
            assert_eq!(pitch["homeRun"].is_object(), homer, "seed {seed}, {i}");
            if !homer {
                continue;
            }
            found += 1;
            let [hr, rbi] = [0, 1].map(|k| pitch["homeRun"]["today"][k].as_u64().unwrap());
            let id = pitch["homeRun"]["playerId"].as_u64().unwrap();
            let (last_hr, last_rbi) = today.insert(id, (hr, rbi)).unwrap_or((0, 0));
            // Every run on a home run is batted in by the hitter.
            let runs = |when: &str| -> u64 {
                let runs = pitch[when]["score"].as_array().unwrap();
                runs.iter().map(|r| r.as_u64().unwrap()).sum()
            };
            let scored = runs("after") - runs("before");
            assert!((1..=4).contains(&scored));
            earlier += usize::from(rbi > scored);
            assert_eq!(hr, last_hr + 1, "seed {seed}, {i}");
            assert!(rbi >= last_rbi + scored, "seed {seed}, {i}");
            assert!(pitch["projectedDistanceM"].as_f64().unwrap() > 60.0);
        }
    }
    assert!(found >= 10, "{found} home runs");
    assert!(earlier > 0, "nobody had batted in a run before");
}

/// The line score on each play that ends a half, read from the box score, and an X for an
/// unplayed last home half. Checked on every game found, not on a chosen play.
#[test]
fn half_ending_plays_carry_the_line_score() {
    let mut unplayed_home_halves = 0;
    for seed in 1..=40 {
        let plays = whole_game(&mut Game::new(seed, true)).unwrap();
        let cards: Vec<&Value> = plays
            .iter()
            .filter(|p| p["pitch"]["lineScore"].is_object())
            .collect();
        assert!(cards.len() >= 17, "seed {seed}: a card for every half");
        for (n, play) in cards.iter().enumerate() {
            let pitch = &play["pitch"];
            let card = &pitch["lineScore"];
            let (inning, top) = (
                pitch["before"]["inning"].as_u64().unwrap() as usize,
                pitch["before"]["top"] == true,
            );
            let last = n == cards.len() - 1;
            assert_eq!(card["final"] == true, last, "seed {seed}");
            let runs = |side: usize| -> Vec<u64> {
                card["runs"][side]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|r| r.as_u64().unwrap())
                    .collect()
            };
            let (away, home) = (runs(0), runs(1));
            // The sim's own totals agree with the innings and with the score on the pitch.
            assert_eq!(card["total"][0], away.iter().sum::<u64>());
            assert_eq!(card["total"][1], home.iter().sum::<u64>());
            assert_eq!(card["total"], pitch["after"]["score"]);
            if !last {
                assert_eq!(away.len(), inning, "seed {seed} half {n}");
                assert_eq!(home.len(), inning - top as usize, "seed {seed} half {n}");
            } else if home.len() < away.len() {
                // The home side led after the top of the last inning and never batted.
                assert_eq!(away.len(), inning);
                assert!(top && card["total"][1].as_u64() > card["total"][0].as_u64());
                unplayed_home_halves += 1;
            }
            assert_eq!(card["hits"].as_array().unwrap().len(), 2);
            assert_eq!(card["errors"].as_array().unwrap().len(), 2);
        }
        if unplayed_home_halves > 0 {
            break;
        }
    }
    assert!(
        unplayed_home_halves > 0,
        "no game ended without a last home half"
    );
}

/// Every play carries the box score as it stands after it: it agrees with the score on the
/// field, the runs by inning and the pitches thrown, and the last one is the final box score.
#[test]
fn every_play_carries_the_box_score_so_far() {
    let mut checked = 0;
    for seed in 1..=3 {
        let mut game = Game::new(seed, true);
        let plays = whole_game(&mut game).unwrap();
        let sum = |men: &Value, key: &str| -> u64 {
            let men = men.as_array().unwrap().iter();
            men.map(|m| m[key].as_u64().unwrap()).sum()
        };
        for play in &plays {
            let pitch = &play["pitch"];
            let (line, teams) = (&pitch["box"]["line"], &pitch["box"]["teams"]);
            assert_eq!(line["total"], pitch["after"]["score"]);
            for side in 0..2 {
                let innings = line["runs"][side].as_array().unwrap().iter();
                let runs: u64 = innings.map(|r| r.as_u64().unwrap()).sum();
                assert_eq!(line["total"][side], runs);
                assert_eq!(sum(&teams[side]["batters"], "r"), runs);
                assert_eq!(sum(&teams[1 - side]["pitchers"], "r"), runs);
                assert_eq!(line["hits"][side], sum(&teams[side]["batters"], "h"));
            }
            if pitch["lineScore"].is_object() {
                assert_eq!(pitch["lineScore"], *line);
            }
            checked += 1;
        }
        let last = &plays.last().unwrap()["pitch"]["box"];
        assert_eq!(last["line"]["final"], true);
        let log = game.log_through(u32::MAX);
        let final_box = bb_stats::box_score(&log).unwrap();
        assert_eq!(last["teams"], inning::box_teams(&final_box));
    }
    assert!(checked > 0);
}
