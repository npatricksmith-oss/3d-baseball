//! One local launcher command per process. Each success writes a fresh league
//! view or a verified recording to stdout. Only public player data leaves
//! the simulation. The launcher owns the save path and serializes writers.
use bb_league::{
    player::TeamId,
    save::Save,
    schedule::{PLAYOFF_N, game_id},
    season::{GameRecord, League},
    teams::{DIVISION_NAMES, LEAGUE_NAMES},
};
use bb_observe::{Bats, Hand};
use serde_json::{Value, json};
use std::{env, path::Path, process::ExitCode};

const LEAGUE_ROSTERS: bool = true;

#[path = "../../bb_game/examples/three_replay/export.rs"]
mod export;

fn order(league: &League, club: TeamId, facing: Hand) -> Vec<Value> {
    let lineup = &league.lineups[club as usize];
    lineup
        .order_against(facing)
        .iter()
        .map(|id| {
            let player = &league.people[id].player;
            let bats = match player.bats {
                Bats::Left => "L",
                Bats::Right => "R",
                Bats::Switch => "S",
            };
            let position = lineup
                .field
                .iter()
                .position(|p| p == id)
                .map_or("DH", |i| ["C", "1B", "2B", "3B", "SS", "LF", "CF", "RF"][i]);
            let stats = league.stats.bat.get(id).copied().unwrap_or_default();
            json!({
                "id": id, "name": player.full_name(), "bats": bats, "position": position,
                "ab": stats.ab, "h": stats.h, "hr": stats.hr, "rbi": stats.rbi,
                "avg": (stats.ab > 0).then(|| stats.avg())
            })
        })
        .collect()
}

fn upcoming(league: &League, day: u16) -> Vec<Value> {
    if !league.regular_season_over() {
        return league
            .schedule
            .games_on(day)
            .iter()
            .map(|g| {
                json!({
                    "id": g.game_id, "day": day, "away": g.away, "home": g.home,
                    "runs": null, "playoff": false
                })
            })
            .collect();
    }
    // A new playoff round also consumes a rest day. Use the league's
    // preview and the same numbering as League::playoff_day.
    let first = PLAYOFF_N + league.games.iter().filter(|g| g.playoff).count() as u32;
    (first..)
        .zip(league.next_playoff_games())
        .map(|(n, (home, away))| {
            json!({
                "id": game_id(league.season, n), "day": day, "home": home, "away": away,
                "runs": null, "playoff": true
            })
        })
        .collect()
}

fn view(league: &League, my_club: Option<TeamId>) -> Value {
    let ids: Vec<_> = league.teams.iter().map(|t| t.id).collect();
    // Resolve head-to-head ties among the clubs in each division.
    let standings: Vec<_> = league
        .standings()
        .into_iter()
        .flat_map(|(_, _, clubs)| clubs)
        .collect();
    let clubs: Vec<_> = league
        .teams
        .iter()
        .map(|t| {
            let r = league.records[t.id as usize];
            json!({
                "id": t.id, "name": t.name(), "city": t.city, "nickname": t.nickname,
                "code": t.abbr, "league": LEAGUE_NAMES[t.league as usize],
                "division": DIVISION_NAMES[t.division as usize],
                "w": r.w, "l": r.l, "rs": r.rs, "ra": r.ra
            })
        })
        .collect();
    let games: Vec<_> = league
        .games
        .iter()
        .filter(|g| g.day == league.day)
        .map(|g| {
            json!({
                "id": g.game_id, "day": g.day, "away": g.away, "home": g.home,
                "runs": g.runs, "playoff": g.playoff
            })
        })
        .collect();
    let next = (!league.season_over()).then(|| league.next_day());
    let my_club = my_club.filter(|id| ids.contains(id));
    json!({
        "season": league.season, "day": league.day, "nextDay": next,
        "complete": league.season_over(), "myClub": my_club,
        "clubs": clubs, "standings": standings,
        "games": games, "nextGames": next.map(|day| upcoming(league, day)).unwrap_or_default(),
        "capRoom": my_club.map(|id| {
            let payroll = league.books.payroll(id, &league.clubs[id as usize], league.season);
            bb_league::money::show(league.money.cap.saturating_sub(payroll))
        }),
        "lineup": my_club.map(|id| json!({
            "vsLeft": order(league, id, Hand::Left), "vsRight": order(league, id, Hand::Right)
        }))
    })
}

fn todays_game(league: &League, club: TeamId) -> Option<&GameRecord> {
    league
        .games
        .iter()
        .find(|g| g.day == league.day && (g.away == club || g.home == club))
}

// Read both sides from the committed log, including substitutes. A club's
// current depth chart alone cannot tell us who actually played.
fn box_score(save: &Save, game: &GameRecord) -> Result<Value, String> {
    let score = save.box_score(game.game_id).map_err(|e| e.to_string())?;
    Ok(json!([0, 1].map(|side: usize| {
        let batters: Vec<_> = score.batting[side].iter().map(|b| json!({
            "id": b.player_id, "name": b.name, "slot": b.batting_order, "position": b.position_code(),
            "ab": b.ab, "r": b.runs, "h": b.h, "hr": b.hr, "rbi": b.rbi
        })).collect();
        let pitchers: Vec<_> = score.pitching[side].iter().map(|p| json!({
            "id": p.player_id, "name": p.name, "starter": p.starter, "outs": p.outs,
            "h": p.h, "r": p.r, "bb": p.bb, "k": p.k
        })).collect();
        json!({"batters": batters, "pitchers": pitchers})
    })))
}

// The day is already final. Never run a second league day to get another
// copy of a recording, even if the first response was lost.
fn replay(league: &League, club: TeamId, id: u32) -> Result<Value, String> {
    let g = todays_game(league, club)
        .filter(|g| g.game_id == id)
        .ok_or("That game is not My club’s latest day.")?;
    let mut game = league
        .replay_today(club)
        .ok_or("Cannot reconstruct this game.")?;
    let mut park = export::park(&game);
    // Legacy games can use fallback conditions for reconstruction. Only
    // display weather actually saved with the game.
    if g.weather.is_none() {
        park.as_object_mut().unwrap().remove("weather");
    }
    let plays = export::whole_game(&mut game).map_err(|e| e.to_string())?;
    let result = game.finish();
    if !result.complete
        || result.digest != g.digest
        || result.runs != g.runs
        || result.innings != g.innings
    {
        return Err("The replay does not match the saved game.".into());
    }
    let kits = [g.away, g.home].map(|club| {
        let kit = league.teams[club as usize].uniform();
        json!({"primary": kit.primary, "accent": kit.accent, "home": kit.home})
    });
    let mut data = json!({
        "kits": kits, "game": id, "day": g.day, "away": g.away, "home": g.home,
        "seed": league.seeds.game(league.season as u32, id).to_string(), "park": park
    });
    data["plays"] = Value::Array(plays);
    Ok(data)
}

const USAGE: &str = "Expected create <file> <seed>, open <file>, club <file> <id>, day <file> <day>, watch <file> <game> or replay <file> <game>.";

fn run(command: &str, path: &Path, arg: Option<&str>) -> Result<Value, String> {
    let (save, league) = match (command, arg) {
        ("create", Some(seed)) => {
            let seed = seed.parse().map_err(|_| "Invalid league seed.")?;
            if path.exists() {
                return Err("The save file already exists.".into());
            }
            let league = League::new(seed, 30, 162)
                .map_err(|e| format!("Could not create the schedule. {e:?}"))?;
            (
                Save::create(path, &league).map_err(|e| e.to_string())?,
                league,
            )
        }
        ("open", None) => Save::open_read_only(path).map_err(|e| e.to_string())?,
        ("club", Some(id)) => {
            let id = id.parse().map_err(|_| "Invalid club number.")?;
            let (mut save, league) = Save::open(path).map_err(|e| e.to_string())?;
            if !league.teams.iter().any(|team| team.id == id) {
                return Err("That club does not play in this league.".into());
            }
            save.set_my_club(id).map_err(|e| e.to_string())?;
            (save, league)
        }
        ("day" | "watch", Some(target)) => {
            let target = target.parse::<u32>().map_err(|_| "Invalid target.")?;
            let (mut save, mut league) = Save::open(path).map_err(|e| e.to_string())?;
            // Check the intent inside the save, independently of the launcher's
            // filesystem revision. A retry can never play tomorrow by mistake.
            let day = league.next_day();
            let matches = if command == "watch" {
                let club = save
                    .my_club()
                    .map_err(|e| e.to_string())?
                    .ok_or("Choose My club.")?;
                upcoming(&league, day)
                    .iter()
                    .any(|g| g["id"] == target && (g["home"] == club || g["away"] == club))
            } else {
                u32::from(day) == target
            };
            if !matches
                || !save
                    .advance_day(&mut league, 2)
                    .map_err(|e| e.to_string())?
            {
                return Err("The schedule has changed.".into());
            }
            (save, league)
        }
        ("replay", Some(id)) => {
            let id = id.parse().map_err(|_| "Invalid game number.")?;
            let (save, league) = Save::open_read_only(path).map_err(|e| e.to_string())?;
            let club = save
                .my_club()
                .map_err(|e| e.to_string())?
                .ok_or("Choose My club.")?;
            return replay(&league, club, id);
        }
        _ => return Err(USAGE.into()),
    };
    let club = save.my_club().map_err(|e| e.to_string())?;
    let mut data = view(&league, club);
    if let Some(game) = club.and_then(|id| todays_game(&league, id)) {
        data["box"] = box_score(&save, game)?;
    }
    save.close().map_err(|e| e.to_string())?;
    Ok(data)
}

fn main() -> ExitCode {
    let args = env::args_os().skip(1).collect::<Vec<_>>();
    let result = match args.as_slice() {
        [cmd, path] => run(cmd.to_str().unwrap_or_default(), Path::new(path), None),
        [cmd, path, arg] => run(
            cmd.to_str().unwrap_or_default(),
            Path::new(path),
            Some(arg.to_str().unwrap_or_default()),
        ),
        _ => Err(USAGE.into()),
    };
    match result {
        Ok(data) => {
            println!("{data}");
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

#[test]
fn the_league_view_round_trips_the_selected_club_and_scheduled_day() {
    let dir = env::temp_dir().join(format!("three-league-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let file = dir.join("test league.bbl");
    let league = League::new(42, 4, 6).unwrap();
    Save::create(&file, &league).unwrap().close().unwrap();
    let initial = run("open", &file, None).unwrap();
    assert!(initial["myClub"].is_null() && initial["lineup"].is_null());
    assert!(run("create", &file, Some("5")).is_err());
    let id = league.teams.iter().map(|t| t.id).min().unwrap();
    let selected = run("club", &file, Some(&id.to_string())).unwrap();
    assert_eq!(selected["myClub"], id);
    assert_eq!(selected["standings"], initial["standings"]);
    assert!(run("club", &file, Some("65535")).is_err());
    assert_eq!(run("open", &file, None).unwrap(), selected);
    for (key, hand) in [("vsLeft", Hand::Left), ("vsRight", Hand::Right)] {
        let order = league.lineups[id as usize].order_against(hand);
        let players = selected["lineup"][key].as_array().unwrap();
        assert_eq!(players.len(), order.len());
        for (row, expected) in players.iter().zip(order) {
            assert_eq!(row["id"], *expected);
            assert!(row["avg"].is_null());
            let public = [
                "id", "name", "bats", "position", "ab", "h", "hr", "rbi", "avg",
            ];
            assert!(
                row.as_object()
                    .unwrap()
                    .keys()
                    .all(|k| public.contains(&k.as_str()))
            );
        }
    }
    let slate = selected["nextGames"].as_array().unwrap();
    let scheduled = slate
        .iter()
        .find(|g| g["home"] == id || g["away"] == id)
        .unwrap();
    let game = scheduled["id"].to_string();
    for other in slate.iter().filter(|g| g["id"] != scheduled["id"]) {
        assert!(run("watch", &file, Some(&other["id"].to_string())).is_err());
    }
    assert!(run("replay", &file, Some(&game)).is_err());
    let played = run("watch", &file, Some(&game)).unwrap();
    assert!(run("watch", &file, Some(&game)).is_err());
    assert!(run("day", &file, Some(&selected["nextDay"].to_string())).is_err());
    assert_eq!(played["day"], selected["nextDay"]);
    assert_eq!(played["myClub"], id);
    let games = played["games"].as_array().unwrap();
    let expected = selected["nextGames"].as_array().unwrap();
    assert!(!expected.is_empty());
    assert_eq!(games.len(), expected.len());
    for game in games {
        assert_eq!(game["runs"].as_array().unwrap().len(), 2);
        let mut previous = game.clone();
        previous["runs"] = Value::Null;
        assert!(expected.contains(&previous));
    }
    let (save, mut loaded) = Save::open_read_only(&file).unwrap();
    let report = save.verify().unwrap();
    assert!(report.faults.is_empty());
    assert_eq!(report.days, 1);
    let digest = save.state_digest().unwrap();
    save.close().unwrap();
    let recording = run("replay", &file, Some(&game)).unwrap();
    assert_eq!(recording, run("replay", &file, Some(&game)).unwrap());
    let actions = recording["plays"].as_array().unwrap();
    let result = todays_game(&loaded, id).unwrap();
    let site = bb_game::park::get(result.home);
    let park = &recording["park"];
    assert_eq!(park["id"], result.home);
    assert_eq!(park["name"], site.name);
    assert_eq!(park["elevationFt"], site.elevation_ft);
    let weather = result.weather.unwrap();
    assert_eq!(park["weather"]["tempF"], weather.temp_f);
    assert_eq!(park["weather"]["windMph"], weather.wind_mph);
    assert_eq!(park["weather"]["towardDeg"], weather.toward_deg);
    assert_eq!(park["weather"]["rain"], weather.rain);
    let tops = park["heights"].as_array().unwrap();
    let fence = park["fence"].as_array().unwrap();
    assert!(!fence.is_empty());
    assert_eq!(fence.len(), tops.len());
    for (point, top) in fence.iter().zip(tops) {
        let x = point[0].as_f64().unwrap();
        let y = point[1].as_f64().unwrap();
        let bearing = x.atan2(y);
        assert!((site.field.fence_at(bearing) - x.hypot(y)).abs() < 1e-6);
        assert!((site.field.fence_height_at(bearing) - top.as_f64().unwrap()).abs() < 1e-6);
    }
    assert!(!park["foulWalls"].as_array().unwrap().is_empty());
    let mut numbers = std::collections::BTreeMap::new();
    for actor in actions.iter().flat_map(|a| a["actors"].as_array().unwrap()) {
        let player = actor["playerId"].as_u64().unwrap() as u32;
        let number = actor["number"].as_u64().unwrap();
        assert!(loaded.people.contains_key(&player));
        assert_eq!(*numbers.entry(player).or_insert(number), number);
    }
    assert!(!numbers.is_empty());
    assert_eq!(
        actions.last().unwrap()["pitch"]["after"]["score"],
        json!(result.runs)
    );
    for (side, club) in [result.away, result.home].into_iter().enumerate() {
        let lines = &played["box"][side];
        let batters = lines["batters"].as_array().unwrap();
        let facing = loaded.people[&result.starters[1 - side]].player.throws;
        for (slot, player) in loaded.lineups[club as usize]
            .order_against(facing)
            .iter()
            .enumerate()
        {
            assert!(
                batters
                    .iter()
                    .any(|b| b["id"] == *player && b["slot"] == slot + 1)
            );
        }
        assert_eq!(
            recording["kits"][side]["primary"],
            loaded.teams[club as usize].uniform().primary
        );
        for batter in batters {
            let stats = &loaded.stats.bat[&(batter["id"].as_u64().unwrap() as u32)];
            assert_eq!(batter["h"], stats.h);
            assert_eq!(batter["ab"], stats.ab);
        }
        let pitchers = lines["pitchers"].as_array().unwrap();
        assert!(
            pitchers
                .iter()
                .any(|p| p["starter"] == true && p["id"] == result.starters[side])
        );
        let batting: Vec<_> = actions
            .iter()
            .map(|a| &a["pitch"])
            .filter(|p| p["before"]["top"] == (side == 0))
            .collect();
        assert!(!batting.is_empty());
        for pitch in batting {
            assert!(batters.iter().any(|b| b["name"] == pitch["batter"]));
            assert!(
                played["box"][1 - side]["pitchers"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|p| p["name"] == pitch["pitcher"])
            );
        }
    }
    assert_eq!(run("open", &file, None).unwrap(), played);
    assert_eq!(
        Save::open_read_only(&file)
            .unwrap()
            .0
            .state_digest()
            .unwrap(),
        digest
    );
    let record = loaded
        .games
        .iter_mut()
        .find(|g| g.game_id == scheduled["id"].as_u64().unwrap() as u32)
        .unwrap();
    record.digest[0] ^= 1;
    assert!(replay(&loaded, id, game.parse().unwrap()).is_err());
    std::fs::remove_dir_all(dir).unwrap();
}
