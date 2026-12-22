//! One local launcher command per process. Each success writes a fresh league
//! view or a verified recording to stdout. Only public player data leaves
//! the simulation. The launcher owns the save path and serializes writers.
use bb_game::game::Game;
use bb_game::orders::{PlayerView, StealSign};
use bb_league::{
    player::TeamId,
    save::Save,
    schedule::{PLAYOFF_N, game_id},
    season::{GameRecord, League},
    teams::{DIVISION_NAMES, LEAGUE_NAMES},
};
use bb_observe::{Bats, Hand};
use serde_json::{Value, json};
use std::{
    env,
    io::{BufRead, Write},
    path::Path,
    process::ExitCode,
};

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
    let mut data = json!({
        "kits": kits(league, g.away, g.home), "game": id, "day": g.day, "away": g.away, "home": g.home,
        "seed": league.seeds.game(league.season as u32, id).to_string(), "park": park
    });
    data["plays"] = Value::Array(plays);
    Ok(data)
}

fn kits(league: &League, away: TeamId, home: TeamId) -> [Value; 2] {
    [away, home].map(|club| {
        let kit = league.teams[club as usize].uniform();
        json!({"primary": kit.primary, "accent": kit.accent, "home": kit.home})
    })
}

fn person(p: &PlayerView) -> Value {
    json!({
        "id": p.id, "name": p.name, "bats": p.bats, "position": p.position,
        "bat": p.bat, "speed": p.speed, "glove": p.glove
    })
}

/// From this inning on, a runner in a close game stops the game for the manager.
const LATE_INNING: u32 = 7;
/// A game is close while the clubs are this many runs apart, or fewer.
const CLOSE_RUNS: i32 = 2;

/// How long the computer manages My club.
#[derive(Clone, Copy, PartialEq)]
enum Auto {
    Off,
    /// While this inning lasts.
    Inning(u32),
    End,
}

/// A practice game that waits for its manager. It only read the save, so nothing in it counts.
struct Practice {
    game: Game,
    side: usize,
    /// Actions played so far. Each request names the count it saw, so a repeated or late one
    /// never plays a second pitch or lands on the wrong pitch.
    played: usize,
    last: Value,
    /// The game before the last action, until an order takes that action back.
    before: Option<(Game, Auto)>,
    auto: Auto,
}

impl Practice {
    /// Reasons to stop here for the manager, each with a key. The viewer stops once for a key.
    fn stops(&self) -> Vec<Value> {
        let g = &self.game;
        let mut stops = Vec::new();
        let mut stop = |key: String, text: String| stops.push(json!({"key": key, "text": text}));
        let new_batter = g.st.balls == 0 && g.st.strikes == 0;
        if g.finished() || self.auto != Auto::Off || !new_batter {
            return stops;
        }
        let batting = g.st.half.batting() == self.side;
        let inning = u32::from(g.st.inning);
        let half = format!("{inning}:{}", g.st.half.batting());
        if self.played > 0 && g.at_half_start() {
            stop(
                format!("half:{half}"),
                format!(
                    "Inning {inning}: your club is {}.",
                    if batting { "at bat" } else { "in the field" }
                ),
            );
        }
        let mound = g.mound_view(self.side);
        if !batting && mound.condition == "Tired" && g.pitcher_must_stay(self.side).is_none() {
            stop(
                format!("tired:{}", mound.id),
                format!("{} is tired.", mound.name),
            );
        }
        let on_base = g.st.bases.iter().any(Option::is_some);
        if inning >= LATE_INNING && on_base && g.lead(self.side).abs() <= CLOSE_RUNS {
            let up = g.batter_view().map_or(0, |b| b.id);
            stop(
                format!("late:{half}:{up}"),
                "A runner is on base late in a close game.".into(),
            );
        }
        stops
    }

    /// The computer's time as manager may be over.
    fn end_auto(&mut self) {
        if matches!(self.auto, Auto::Inning(i) if u32::from(self.game.st.inning) != i) {
            self.manage(Auto::Off);
        }
    }

    fn manage(&mut self, auto: Auto) {
        if auto == Auto::Off {
            self.game.person_manages(self.side);
        } else {
            self.game.computer_manages(self.side);
        }
        self.auto = auto;
    }

    /// What the manager knows before the next pitch.
    fn state(&self) -> Value {
        let g = &self.game;
        let mound = g.mound_view(self.side);
        let pen: Vec<_> = g
            .pen_view(self.side)
            .into_iter()
            .map(|p| {
                json!({
                    "id": p.id, "name": p.name, "throws": p.throws, "role": p.role,
                    "condition": p.condition, "yesterday": p.pitches_yesterday
                })
            })
            .collect();
        json!({
            "at": self.played, "over": g.finished(),
            "fielding": g.st.half.batting() != self.side,
            "pitcher": {
                "id": mound.id, "name": mound.name, "pitches": mound.pitches,
                "batters": mound.batters, "runs": mound.runs, "condition": mound.condition
            },
            "stays": g.pitcher_must_stay(self.side), "pen": pen,
            "batter": g.batter_view().map(|b| person(&b)),
            "runners": g.runners_view().iter().map(|(base, r)| {
                let mut runner = person(r);
                runner["base"] = json!(base);
                runner
            }).collect::<Vec<_>>(),
            "bench": g.bench_view(self.side).iter().map(person).collect::<Vec<_>>(),
            "sign": match g.steal_sign(self.side) {
                StealSign::Free => "free",
                StealSign::Steal => "steal",
                StealSign::Hold => "hold",
            },
            "noSteal": g.cannot_steal(self.side), "noWalk": g.cannot_walk(self.side),
            "field": g.field_view(self.side).iter().map(|(position, p)| {
                let mut fielder = person(p);
                fielder["at"] = json!(position);
                fielder
            }).collect::<Vec<_>>(),
            "auto": match self.auto {
                Auto::Off => "off",
                Auto::Inning(_) => "inning",
                Auto::End => "end",
            },
            "stops": self.stops(),
            "advice": if self.auto == Auto::Off { g.advice(self.side) } else { None }
        })
    }

    fn answer(&mut self, line: &str) -> Result<Value, String> {
        let order: Value = serde_json::from_str(line).map_err(|_| "Unreadable order.")?;
        let at = order["at"].as_u64().ok_or("Unreadable order.")? as usize;
        if order["do"] == "next" && at + 1 == self.played {
            return Ok(self.last.clone());
        }
        // An action is computed before anyone sees it. Until the pitch leaves the hand, the
        // manager may still give an order: it takes the action back. A refusal changes nothing.
        if order["takeBack"] == true && at + 1 == self.played {
            let (mut game, mut auto) = self
                .before
                .clone()
                .ok_or("That pitch cannot be taken back.")?;
            std::mem::swap(&mut self.game, &mut game);
            std::mem::swap(&mut self.auto, &mut auto);
            self.played = at;
            let answer = self.give(&order);
            if answer.is_ok() {
                self.before = None;
                self.last = Value::Null;
            } else {
                self.game = game;
                self.auto = auto;
                self.played = at + 1;
            }
            return answer;
        }
        if at != self.played {
            return Err("That order was for another pitch.".into());
        }
        if order["do"] == "next" {
            let before = (self.game.clone(), self.auto);
            let play = export::inning::next(&mut self.game)
                .map_err(|e| e.to_string())?
                .ok_or("The game is over.")?;
            self.before = Some(before);
            self.played += 1;
            self.end_auto();
            self.last = json!({"play": play, "state": self.state()});
            return Ok(self.last.clone());
        }
        self.give(&order)
    }

    /// Give one order to the game as it stands.
    fn give(&mut self, order: &Value) -> Result<Value, String> {
        let id = |key: &str| {
            let id = order[key].as_u64().and_then(|id| u32::try_from(id).ok());
            id.ok_or("Unreadable order.")
        };
        if self.auto != Auto::Off && order["do"] != "auto" {
            return Err("The computer manages your club. Take over first.".into());
        }
        let position = || u8::try_from(id("position")?).map_err(|_| "Unreadable order.");
        match order["do"].as_str() {
            Some("auto") => {
                let auto = match order["until"].as_str() {
                    Some("off") => Auto::Off,
                    Some("inning") => Auto::Inning(u32::from(self.game.st.inning)),
                    Some("end") => Auto::End,
                    _ => return Err("Unreadable order.".into()),
                };
                self.manage(auto);
            }
            Some("fielder") => self
                .game
                .order_fielder(self.side, id("player")?, position()?)?,
            Some("switch") => self
                .game
                .order_switch(self.side, id("player")?, position()?)?,
            Some("pitcher") => self.game.order_pitcher(self.side, id("player")?)?,
            Some("hitter") => self.game.order_hitter(self.side, id("player")?)?,
            Some("runner") => {
                let base = u8::try_from(id("base")?).map_err(|_| "Unreadable order.")?;
                self.game.order_runner(self.side, base, id("player")?)?;
            }
            Some("walk") => self.game.order_walk(self.side, id("batter")?)?,
            Some("sign") => {
                let sign = match order["sign"].as_str() {
                    Some("free") => StealSign::Free,
                    Some("steal") => StealSign::Steal,
                    Some("hold") => StealSign::Hold,
                    _ => return Err("Unreadable order.".into()),
                };
                self.game.order_sign(self.side, sign)?;
            }
            _ => return Err("Unknown order.".into()),
        }
        Ok(json!({"state": self.state()}))
    }
}

/// Set up My club's practice game and play its first pitch.
fn practice(
    path: &Path,
    opponent: &str,
    place: &str,
    seed: &str,
) -> Result<(Practice, Value), String> {
    let opponent = opponent.parse().map_err(|_| "Invalid club number.")?;
    let seed: u64 = seed.parse().map_err(|_| "Invalid game seed.")?;
    let (save, league) = Save::open_read_only(path).map_err(|e| e.to_string())?;
    let club = save
        .my_club()
        .map_err(|e| e.to_string())?
        .ok_or("Choose My club.")?;
    save.close().map_err(|e| e.to_string())?;
    let (away, home, side) = match place {
        "home" => (opponent, club, 1),
        "away" => (club, opponent, 0),
        _ => return Err(USAGE.into()),
    };
    let mut game = league
        .practice_game(away, home, seed)
        .ok_or("Choose another club in this league.")?;
    game.person_manages(side);
    let park = export::park(&game);
    let mut live = Practice {
        game,
        side,
        played: 0,
        last: Value::Null,
        before: None,
        auto: Auto::Off,
    };
    let before = live.state();
    let first = live.answer(r#"{"do":"next","at":0}"#)?;
    let opening = json!({
        "recording": {
            "kits": kits(&league, away, home), "practice": true, "day": league.next_day(),
            "away": away, "home": home, "seed": seed.to_string(), "park": park,
            "plays": [first["play"]]
        },
        "before": before, "state": first["state"]
    });
    Ok((live, opening))
}

/// One JSON order a line in, one JSON answer a line out, until the launcher hangs up.
fn serve(mut live: Practice, opening: Value) -> std::io::Result<()> {
    let mut out = std::io::stdout().lock();
    writeln!(out, "{opening}")?;
    out.flush()?;
    for line in std::io::stdin().lock().lines() {
        let answer = live
            .answer(&line?)
            .unwrap_or_else(|error| json!({"error": error}));
        writeln!(out, "{answer}")?;
        out.flush()?;
    }
    Ok(())
}

const USAGE: &str = "Expected create <file> <seed>, open <file>, club <file> <id>, day <file> <day>, watch <file> <game>, replay <file> <game> or practice <file> <opponent> <home|away> <seed>.";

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
        [cmd, path, opponent, place, seed] if cmd == "practice" => {
            let text = |arg: &std::ffi::OsString| arg.to_string_lossy().into_owned();
            match practice(Path::new(path), &text(opponent), &text(place), &text(seed)) {
                // The launcher has gone if a line cannot be read or written.
                Ok((live, opening)) => {
                    return serve(live, opening).map_or(ExitCode::FAILURE, |()| ExitCode::SUCCESS);
                }
                Err(message) => Err(message),
            }
        }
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

#[test]
fn a_practice_game_takes_orders_once_and_leaves_the_league_alone() {
    let dir = env::temp_dir().join(format!("three-practice-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let file = dir.join("league.bbl");
    let league = League::new(42, 4, 6).unwrap();
    Save::create(&file, &league).unwrap().close().unwrap();
    let [club, other] = [league.teams[0].id, league.teams[1].id].map(|id| id.to_string());
    assert!(practice(&file, &other, "home", "5").is_err(), "no club yet");
    run("club", &file, Some(&club)).unwrap();
    let before = std::fs::read(&file).unwrap();
    assert!(
        practice(&file, &club, "home", "5").is_err(),
        "not against itself"
    );
    assert!(practice(&file, "999", "home", "5").is_err());

    // Change the pitcher as soon as the rules allow it, twice, then play the game out.
    let play = |place: &str| {
        let (mut live, opening) = practice(&file, &other, place, "5").unwrap();
        let side = usize::from(place == "home");
        assert_eq!(
            opening["recording"][["away", "home"][side]].to_string(),
            club
        );
        let mut state = opening["state"].clone();
        let mut last = opening["recording"]["plays"][0].clone();
        let (mut changes, mut refused) = (Vec::new(), 0);
        while state["over"] == false {
            let at = state["at"].as_u64().unwrap();
            if changes.len() < 2 && state["fielding"] == true {
                let id = state["pen"][0]["id"].as_u64().unwrap();
                let order = json!({"do": "pitcher", "at": at, "player": id}).to_string();
                let answer = live.answer(&order);
                assert_eq!(answer.is_ok(), state["stays"].is_null());
                match answer {
                    Ok(answer) => {
                        assert_eq!(answer["state"]["pitcher"]["id"], id);
                        assert_eq!(live.answer(&order).unwrap(), answer, "a repeat");
                        changes.push(answer["state"]["pitcher"]["name"].clone());
                        let next = json!({"do": "next", "at": at}).to_string();
                        let step = live.answer(&next).unwrap();
                        assert_eq!(live.answer(&next).unwrap(), step, "a repeat");
                        assert_eq!(step["play"]["pitch"]["pitcher"], *changes.last().unwrap());
                        assert!(live.answer(&order).is_err(), "a late order");
                        (last, state) = (step["play"].clone(), step["state"].clone());
                        continue;
                    }
                    Err(_) => refused += 1,
                }
            }
            let step = live
                .answer(&json!({"do": "next", "at": at}).to_string())
                .unwrap();
            assert_eq!(step["state"]["at"], at + 1);
            (last, state) = (step["play"].clone(), step["state"].clone());
        }
        assert_eq!(changes.len(), 2);
        assert!(refused > 0, "the rules refused an early change");
        assert_eq!(last["pitch"]["lineScore"]["final"], true);
        assert!(
            live.answer(&json!({"do": "next", "at": state["at"]}).to_string())
                .is_err()
        );
        let words = ["Fresh", "Working", "Tiring", "Tired"];
        assert!(words.iter().any(|w| state["pitcher"]["condition"] == *w));
        last
    };
    assert_eq!(
        play("home"),
        play("home"),
        "same seed and orders, same game"
    );
    play("away");

    // An order may take back a pitch that nobody has seen, the first one included.
    let (mut live, opening) = practice(&file, &other, "home", "5").unwrap();
    assert_eq!(opening["before"]["at"], 0);
    let mut state = opening["before"].clone();
    let mut play = opening["recording"]["plays"][0].clone();
    let (mut same, mut refused, mut changed) = (0, 0, false);
    while state["over"] == false && !(changed && same > 0 && refused > 0) {
        let at = state["at"].as_u64().unwrap();
        let mut ask = |mut order: Value| {
            order["at"] = json!(at);
            live.answer(&order.to_string())
        };
        if state["fielding"] == true {
            let id = state["pen"][0]["id"].clone();
            let order = json!({"do": "pitcher", "player": id, "takeBack": true});
            if state["stays"].is_null() {
                let answer = ask(order.clone()).unwrap();
                assert_eq!(answer["state"]["at"], at, "the pitch is taken back");
                assert_eq!(answer["state"]["pitcher"]["id"], id);
                assert_eq!(ask(order).unwrap(), answer, "a repeat");
                let again = ask(json!({"do": "next"})).unwrap();
                assert_eq!(
                    again["play"]["pitch"]["pitcher"],
                    answer["state"]["pitcher"]["name"]
                );
                changed = true;
            } else {
                assert!(ask(order).is_err());
                refused += 1;
            }
        } else {
            // The same signs give the same pitch.
            let order = json!({"do": "sign", "sign": state["sign"], "takeBack": true});
            assert_eq!(ask(order).unwrap()["state"], state);
            assert_eq!(ask(json!({"do": "next"})).unwrap()["play"], play);
            same += 1;
        }
        let next = json!({"do": "next", "at": at + 1}).to_string();
        state = live.state();
        play = live.answer(&next).unwrap()["play"].clone();
    }
    assert!(changed && same > 0 && refused > 0);

    // The computer manages for the rest of an inning, and then the manager is asked again.
    let (mut live, _) = practice(&file, &other, "home", "5").unwrap();
    let auto = json!({"do": "auto", "at": 0, "until": "inning", "takeBack": true});
    let mut state = live.answer(&auto.to_string()).unwrap()["state"].clone();
    assert_eq!(
        (&state["auto"], &state["at"]),
        (&json!("inning"), &json!(0))
    );
    let walk = json!({"do": "walk", "at": 0, "batter": state["batter"]["id"]});
    assert!(live.answer(&walk.to_string()).is_err(), "take over first");
    let (mut keys, mut autos) = (std::collections::HashSet::new(), 0);
    let mut moved = false;
    while state["over"] == false {
        for stop in state["stops"].as_array().unwrap() {
            keys.insert(stop["key"].as_str().unwrap().to_owned());
        }
        if state["auto"] == "off" && state["fielding"] == true && !moved {
            let field = state["field"].as_array().unwrap();
            assert_eq!(field.len(), 8);
            let (a, b) = (&field[5], &field[7]);
            let order =
                json!({"do": "switch", "at": state["at"], "player": a["id"], "position": b["at"]});
            let after = live.answer(&order.to_string()).unwrap()["state"].clone();
            assert_eq!(after["field"][7]["id"], a["id"]);
            let order = json!({"do": "fielder", "at": state["at"], "player": after["bench"][0]["id"], "position": 7});
            let last = live.answer(&order.to_string()).unwrap()["state"].clone();
            assert_eq!(last["field"][5]["id"], after["bench"][0]["id"]);
            moved = true;
        }
        autos += usize::from(state["auto"] == "inning");
        assert!(state["auto"] == "off" || state["stops"] == json!([]));
        let next = json!({"do": "next", "at": state["at"]}).to_string();
        state = live.answer(&next).unwrap()["state"].clone();
    }
    assert!(moved && autos > 1);
    assert!(!keys.contains("half:1:1"), "the computer managed inning 1");
    for inning in 2..=9 {
        assert!(keys.contains(&format!("half:{inning}:0")), "{keys:?}");
    }

    // A tired pitcher who may leave and a runner on base late in a close game stop it. With the computer as manager,
    // nothing does.
    let (mut late, mut tired) = (0, 0);
    for (seed, until) in [
        ("5", "off"),
        ("6", "off"),
        ("7", "off"),
        ("8", "off"),
        ("5", "end"),
    ] {
        let (mut live, _) = practice(&file, &other, "home", seed).unwrap();
        let auto = json!({"do": "auto", "at": 0, "until": until, "takeBack": true});
        let mut state = live.answer(&auto.to_string()).unwrap()["state"].clone();
        while state["over"] == false {
            let g = &live.game;
            let due = until == "off"
                && g.st.inning >= 7
                && (g.st.balls, g.st.strikes) == (0, 0)
                && g.st.bases != [None; 3]
                && g.lead(1).abs() <= 2;
            let stops = state["stops"].as_array().unwrap();
            let told = |kind: &str| {
                let key = |s: &Value| s["key"].as_str().unwrap().starts_with(kind);
                stops.iter().any(key)
            };
            assert_eq!(told("late:"), due);
            let spent = until == "off"
                && (g.st.balls, g.st.strikes) == (0, 0)
                && state["fielding"] == true
                && state["pitcher"]["condition"] == "Tired"
                && state["stays"].is_null();
            assert_eq!(told("tired:"), spent);
            tired += usize::from(spent);
            assert!(until == "off" || stops.is_empty());
            late += usize::from(due);
            let next = json!({"do": "next", "at": state["at"]}).to_string();
            state = live.answer(&next).unwrap()["state"].clone();
        }
        assert_eq!(state["auto"], until);
    }
    assert!(late > 0 && tired > 0);

    // The other orders go through the same door: one walk, one pinch hitter and one steal sign.
    let (mut live, opening) = practice(&file, &other, "home", "6").unwrap();
    let mut state = opening["state"].clone();
    let (mut walked, mut hit, mut signed) = (false, false, false);
    while state["over"] == false && !(walked && hit && signed) {
        let at = state["at"].clone();
        let mut order = |fields: Value| {
            let mut order = json!({"at": at});
            order
                .as_object_mut()
                .unwrap()
                .extend(fields.as_object().unwrap().clone());
            live.answer(&order.to_string())
        };
        if !walked && state["noWalk"].is_null() {
            let walk = json!({"do": "walk", "batter": state["batter"]["id"]});
            let after = order(walk.clone()).unwrap()["state"].clone();
            assert_eq!(after["runners"][0]["base"], 1);
            assert_eq!(after["runners"][0]["id"], state["batter"]["id"]);
            assert!(order(walk).is_err(), "a repeat walks nobody");
            walked = true;
        } else if state["fielding"] == false {
            if !hit {
                let player = state["bench"][0]["id"].clone();
                let after = order(json!({"do": "hitter", "player": player})).unwrap();
                assert_eq!(after["state"]["batter"]["id"], player);
                hit = true;
            }
            if state["noSteal"].is_null() {
                let after = order(json!({"do": "sign", "sign": "steal"})).unwrap();
                assert_eq!(after["state"]["sign"], "steal");
                signed = true;
            }
        }
        assert!(order(json!({"do": "sign", "sign": "bunt"})).is_err());
        state = order(json!({"do": "next"})).unwrap()["state"].clone();
    }
    assert!(walked && hit && signed);
    assert_eq!(std::fs::read(&file).unwrap(), before);
    std::fs::remove_dir_all(dir).unwrap();
}
