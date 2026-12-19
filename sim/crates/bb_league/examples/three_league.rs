//! One local launcher command per process. Each success writes a fresh league
//! view to stdout. Only public roster details and regular-season totals leave
//! the simulation. The launcher owns the save path and serializes writers.
use bb_league::{
    player::TeamId,
    save::Save,
    schedule::{PLAYOFF_N, game_id},
    season::League,
    teams::{DIVISION_NAMES, LEAGUE_NAMES},
};
use bb_observe::{Bats, Hand};
use serde_json::{Value, json};
use std::{env, path::Path, process::ExitCode};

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
        "clubs": clubs, "standings": league.standing_order(&ids),
        "games": games, "nextGames": next.map(|day| upcoming(league, day)).unwrap_or_default(),
        "lineup": my_club.map(|id| json!({
            "vsLeft": order(league, id, Hand::Left), "vsRight": order(league, id, Hand::Right)
        }))
    })
}

const USAGE: &str = "Expected create <file> <seed>, open <file>, club <file> <id> or day <file>.";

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
        ("day", None) => {
            let (mut save, mut league) = Save::open(path).map_err(|e| e.to_string())?;
            save.advance_day(&mut league, 2)
                .map_err(|e| e.to_string())?;
            (save, league)
        }
        _ => return Err(USAGE.into()),
    };
    let club = save.my_club().map_err(|e| e.to_string())?;
    save.close().map_err(|e| e.to_string())?;
    Ok(view(&league, club))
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
    let played = run("day", &file, None).unwrap();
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
    assert_eq!(run("open", &file, None).unwrap(), played);
    std::fs::remove_dir_all(dir).unwrap();
}
