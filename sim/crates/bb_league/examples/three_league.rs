//! One local launcher command per process. Each success writes a fresh league
//! view or a verified recording to stdout. Only public player data leaves
//! the simulation. The launcher owns the save path and serializes writers.
use bb_game::game::Game;
use bb_game::orders::{PlayerView, StealSign, morning_condition};
use bb_game::spec::PenRole;
use bb_game::style::Style;
use bb_game::tactics::{Batting, Infield, Outfield, Pitching, Running, Tactic};
use bb_league::{
    attr::Attr,
    bootstrap::Person,
    chronicle::{History, pages::years_in_short},
    develop::Growth,
    farm::MoveError,
    game_spec::player_spec,
    honors::AwardKind,
    ledger::{Entry, Kind},
    live_game::LiveGame,
    moves::Move,
    offseason::OffConfig,
    parks::Yardstick,
    picks::Pick,
    player::TeamId,
    role::Role,
    runner::all_threads,
    save::{Save, SaveError},
    schedule::{PLAYOFF_N, ScheduledGame, game_id},
    season::{DayError, GameRecord, League, PlayoffSeries},
    skipper::Wanted,
    statbook::{Level, bat_value, pit_value, stat_def},
    teams::{DIVISION_NAMES, LEAGUE_NAMES, Team},
};
use bb_observe::{Bats, Hand};
use bb_stats::{
    game::{GameBook, game_book},
    line::{BatLine, FldLine, PitLine},
    rates::Constants,
};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    env,
    io::{BufRead, Write},
    path::{Path, PathBuf},
    process::ExitCode,
};

#[path = "../../bb_game/examples/three_replay/body.rs"]
mod body;
#[path = "../../bb_game/examples/three_replay/export.rs"]
mod export;
#[path = "three_league/front.rs"]
mod front;
#[path = "three_league/scouting.rs"]
mod scouting;
#[path = "three_league/stats.rs"]
mod stats;

/// A player's body in a league game. Everyone can see how tall and heavy a man is, but only his
/// scouts judge his strength and speed, so those stay out of the recording.
fn league_body(person: &Person) -> Value {
    body::physique(person, body::Athlete::default())
}

/// Everyone's figure for the viewer, by player id.
fn league_figures(league: &League) -> BTreeMap<u32, body::Figure> {
    body::figures(&league.people, league_body, |p| {
        league.nationality(&p.player)
    })
}

fn order(league: &League, club: TeamId, facing: Hand) -> Vec<Value> {
    let lineup = &league.lineups[club as usize];
    lineup
        .order_against(facing)
        .iter()
        .map(|id| hitter(league, club, *id))
        .collect()
}

/// My club's active hitters who do not start.
fn bench(league: &League, club: TeamId) -> Vec<Value> {
    let nine = &league.lineups[club as usize].order;
    league.active[club as usize]
        .iter()
        .filter(|id| !nine.contains(id) && !league.people[id].player.role.is_pitcher())
        .map(|id| hitter(league, club, *id))
        .collect()
}

/// One hitter's public line. `position` is where he plays in the lineup, null on the bench, and
/// `usual` is the position he is listed at.
fn hitter(league: &League, club: TeamId, id: u32) -> Value {
    let lineup = &league.lineups[club as usize];
    let player = &league.people[&id].player;
    let bats = match player.bats {
        Bats::Left => "L",
        Bats::Right => "R",
        Bats::Switch => "S",
    };
    let position = lineup
        .field
        .iter()
        .position(|p| *p == id)
        .map(|i| ["C", "1B", "2B", "3B", "SS", "LF", "CF", "RF"][i])
        .or((id == lineup.dh).then_some("DH"));
    let stats = league.stats.bat.get(&id).copied().unwrap_or_default();
    json!({
        "id": id, "name": player.full_name(), "bats": bats, "position": position,
        "usual": player.role.code(),
        "ab": stats.ab, "h": stats.h, "hr": stats.hr, "rbi": stats.rbi,
        "avg": (stats.ab > 0).then(|| stats.avg())
    })
}

/// The names a manager uses for the bullpen roles, in the game and in the Hub.
const PEN_ROLES: [(PenRole, &str); 4] = [
    (PenRole::Closer, "Closer"),
    (PenRole::Setup, "Setup"),
    (PenRole::Middle, "Middle"),
    (PenRole::Long, "Long"),
];

/// A player's regular season at one level, null if he has not played there.
fn season_line(league: &League, id: u32, level: Level) -> Value {
    let Some(book) = league.stat_book(league.season, level) else {
        return Value::Null;
    };
    let Some(yard) = league.yardstick(league.season, level) else {
        return Value::Null;
    };
    let constants = yard.player(book, id);
    // His line follows him from club to club.
    if league.people[&id].player.role.is_pitcher() {
        let mut line = PitLine::default();
        for (_, part) in book.pit.range((id, 0)..=(id, TeamId::MAX)) {
            line.add(part);
        }
        if line.g == 0 {
            return Value::Null;
        }
        let row = pitch_row(&line, &constants);
        json!({
            "g": row["g"], "gs": row["gs"], "w": row["w"], "l": row["l"], "sv": row["sv"],
            "outs": row["outs"], "k": row["k"], "bb": row["bb"], "era": row["era"]
        })
    } else {
        let mut line = BatLine::default();
        for (_, part) in book.bat.range((id, 0)..=(id, TeamId::MAX)) {
            line.add(part);
        }
        if line.g == 0 {
            return Value::Null;
        }
        let row = bat_row(&line, &[], &constants);
        json!({
            "g": row["g"], "ab": row["ab"], "h": row["h"], "hr": row["hr"],
            "rbi": row["rbi"], "avg": row["avg"], "ops": row["ops"]
        })
    }
}

/// One pitcher on the active roster: who he is, how rested he is for the next game day, and his
/// season so far.
fn pitcher(league: &League, id: u32) -> Value {
    let person = &league.people[&id];
    let day = league.next_day();
    let mut spec = player_spec(person, 1, 0, 0);
    spec.load = league.arm_load(id, day);
    json!({
        "id": id, "name": person.player.full_name(), "usual": person.player.role.code(),
        "throws": if person.player.throws == Hand::Left { "L" } else { "R" },
        "condition": morning_condition(&spec), "yesterday": spec.load.pitches[0],
        "rested": league.rested(id, day), "season": season_line(league, id, Level::Big)
    })
}

/// My club's pitching staff: the rotation in order, the place whose turn is next, and the
/// bullpen with its roles.
fn pitching(league: &League, club: TeamId) -> Value {
    let c = club as usize;
    let lineup = &league.lineups[c];
    let rotation = &lineup.rotation;
    let bullpen: Vec<_> = lineup
        .bullpen(&league.people, &league.active[c])
        .into_iter()
        .map(|(id, role)| {
            let mut row = pitcher(league, id);
            let name = PEN_ROLES.iter().find(|(r, _)| *r == role).map(|(_, n)| *n);
            row["role"] = json!(name);
            row
        })
        .collect();
    json!({
        "rotation": rotation.iter().map(|id| pitcher(league, *id)).collect::<Vec<_>>(),
        "turn": league.turn[c] as usize % rotation.len(),
        "bullpen": bullpen
    })
}

/// My club's players at one level, for call-ups. `back` is the first day a man sent down may
/// return, while that day is still to come. `rookie` is a man whose first big-league contract has
/// not started, and `drafted` one who joined in last winter's draft. The grades are his scouts'.
fn level(league: &League, club: TeamId, ids: &[u32], level: Level) -> Vec<Value> {
    let next = league.day + 1;
    let scouts = scouting::scouts(league);
    let mut ids = ids.to_vec();
    ids.sort_by_key(|id| (league.people[id].player.role.position(), *id));
    ids.iter()
        .map(|id| {
            let player = &league.people[id].player;
            let contract = league.books.contracts.get(id);
            let [overall, potential] = scouting::summary(&scouts, club, *id);
            json!({
                "overall": overall, "potential": potential,
                "drafted": league.season > 1 && player.class_season == league.season,
                "id": id, "name": player.full_name(), "usual": player.role.code(),
                "pitcher": player.role.is_pitcher(), "age": player.age(league.season),
                "back": league.return_day.get(id).filter(|day| **day > next),
                "rookie": contract.is_some_and(|c| c.rookie && c.clock_start.is_none()),
                "season": season_line(league, *id, level)
            })
        })
        .collect()
}

/// A big-league game that has been played.
fn final_score(g: &GameRecord) -> Value {
    json!({
        "id": g.game_id, "day": g.day, "away": g.away, "home": g.home,
        "runs": g.runs, "playoff": g.playoff
    })
}

/// A regular-season game that is still to come.
fn fixture(g: &ScheduledGame) -> Value {
    json!({
        "id": g.game_id, "day": g.day, "away": g.away, "home": g.home,
        "runs": null, "playoff": false
    })
}

/// Every game of the season for the calendar: the finals, then the rest of the regular season.
/// Playoff games join when they have been played.
fn calendar(league: &League) -> Vec<Value> {
    let left = league.schedule.games.iter().filter(|g| g.day > league.day);
    let played = league.games.iter().map(final_score);
    played.chain(left.map(fixture)).collect()
}

/// What My club's manager should know today, in plain words: his front office's trades of the last
/// week, the trade deadline when it is a week away or less, and where the club stands once the
/// regular season is over.
fn alerts(league: &League, club: TeamId) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(x) = league.open_offer() {
        out.push(format!(
            "The {} offer you a trade: {} for {}. Answer it in Front office, Trades.",
            club_name(league, x.offer.a),
            league.goods(x.offer.a, &x.offer.a_gives, &x.offer.a_picks),
            league.goods(club, &x.offer.b_gives, &x.offer.b_picks)
        ));
    }
    for trade in league.trades.iter().rev() {
        let offer = &trade.offer;
        if league.day > trade.day + 7 || (offer.a != club && offer.b != club) {
            continue;
        }
        let a = league.goods(offer.a, &offer.a_gives, &offer.a_picks);
        let b = league.goods(offer.b, &offer.b_gives, &offer.b_picks);
        let (gave, got, other) = if offer.a == club {
            (a, b, offer.b)
        } else {
            (b, a, offer.a)
        };
        let reset = if league.season_over() {
            ""
        } else {
            " The trade set your lineups and pitching staff back to automatic."
        };
        out.push(format!(
            "Your front office traded {gave} to the {} for {got}.{reset}",
            club_name(league, other),
        ));
    }
    if league.offices.get(&club).is_some_and(|o| o.auto_moves) {
        let week = |m: &&Move| m.club == club && league.day < m.day + 7;
        for m in league.moves.iter().rev().filter(week) {
            out.push(format!(
                "Day {}: your club called up {} from the farm and sent {} down.",
                m.day,
                league.name_of(m.up),
                league.name_of(m.down)
            ));
        }
    }
    if !league.regular_season_over() {
        let deadline = league.trade_cfg.deadline(league.schedule.days);
        if (league.day..=league.day + 7).contains(&deadline) {
            out.push(format!("The trade deadline is after day {deadline}."));
        }
        return out;
    }
    let playoffs = league.playoffs.as_ref();
    let field = playoffs.map_or_else(|| league.playoff_field(), |p| p.field.clone());
    let seed = field
        .iter()
        .find_map(|clubs| clubs.iter().position(|id| *id == club));
    let series = playoffs.and_then(|p| {
        let mut own = p.series.iter().rev();
        own.find(|s| s.high == club || s.low == club)
    });
    out.push(match (seed, series) {
        (None, _) => "Your club did not reach the playoffs.".to_string(),
        (Some(seed), None) => format!("Your club is in the playoffs as seed {}.", seed + 1),
        (Some(_), Some(s)) => {
            let (own, other) = if s.high == club {
                (s.wins[0], s.wins[1])
            } else {
                (s.wins[1], s.wins[0])
            };
            let rival = club_name(league, if s.high == club { s.low } else { s.high });
            let state = match s.winner() {
                Some(w) if playoffs.is_some_and(|p| p.champion == Some(w)) && w == club => {
                    "Your club won the championship"
                }
                Some(w) if w == club => "Your club won the series",
                Some(_) => "Your club is out",
                None => "Your club is in the playoffs",
            };
            format!(
                "{state}. {}: you {own}, {rival} {other} (best of {}).",
                s.name, s.best_of
            )
        }
    });
    out
}

fn upcoming(league: &League, day: u16) -> Vec<Value> {
    if !league.regular_season_over() {
        return league.schedule.games_on(day).iter().map(fixture).collect();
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

fn team_by_id(league: &League, id: TeamId) -> Option<&Team> {
    league
        .teams
        .get(id as usize)
        .filter(|t| t.id == id)
        .or_else(|| league.teams.iter().find(|t| t.id == id))
}

fn league_name(index: u8) -> String {
    LEAGUE_NAMES.get(index as usize).map_or_else(
        || format!("League {}", index + 1),
        |name| (*name).to_string(),
    )
}

fn division_label(team: &Team) -> String {
    let league = league_name(team.league);
    let division = DIVISION_NAMES
        .get(team.division as usize)
        .copied()
        .unwrap_or("Division");
    format!("{league} · {division}")
}

fn club_name(league: &League, id: TeamId) -> String {
    team_by_id(league, id).map_or_else(|| "no club".to_string(), Team::name)
}

fn news_scope(league: &League, raw_clubs: &[TeamId]) -> (Vec<TeamId>, Vec<String>, Vec<String>) {
    let mut club_ids = Vec::new();
    let mut divisions = Vec::new();
    let mut leagues = Vec::new();
    for &id in raw_clubs {
        if let Some(team) = team_by_id(league, id) {
            if !club_ids.contains(&id) {
                club_ids.push(id);
            }
            let division = division_label(team);
            if !divisions.contains(&division) {
                divisions.push(division);
            }
            let lg = league_name(team.league);
            if !leagues.contains(&lg) {
                leagues.push(lg);
            }
        }
    }
    (club_ids, divisions, leagues)
}

fn player_refs(league: &League, ids: &[u32]) -> Vec<Value> {
    ids.iter()
        .map(|&id| json!({"id": id, "name": league.name_of(id)}))
        .collect()
}

fn roster_moves(league: &League, moves: &[(TeamId, u32)]) -> Vec<Value> {
    moves
        .iter()
        .map(|&(club, id)| {
            json!({
                "club": club,
                "clubName": club_name(league, club),
                "id": id,
                "name": league.name_of(id)
            })
        })
        .collect()
}

/// The champion of the finished season and the deciding series, before the offseason archives it.
fn finished_championship(league: &League) -> Option<(TeamId, Option<&PlayoffSeries>)> {
    let playoffs = league.playoffs.as_ref()?;
    let winner = playoffs.champion?;
    let series = playoffs
        .series
        .iter()
        .rev()
        .find(|s| s.winner() == Some(winner));
    Some((winner, series))
}

/// Public summary of the just-finished season's champion and deciding series.
fn season_champion(league: &League) -> Value {
    let Some((winner, series)) = finished_championship(league) else {
        return Value::Null;
    };
    let final_series = series.map(|s| {
        let (runner_up, wins, losses) = if s.high == winner {
            (s.low, s.wins[0], s.wins[1])
        } else {
            (s.high, s.wins[1], s.wins[0])
        };
        let clincher = s
            .games
            .last()
            .and_then(|id| league.games.iter().rev().find(|g| g.game_id == *id))
            .map(final_score);
        json!({
            "name": s.name,
            "runnerUpId": runner_up,
            "runnerUp": club_name(league, runner_up),
            "wins": wins,
            "losses": losses,
            "bestOf": s.best_of,
            "game": clincher
        })
    });
    let record = league.records.get(winner as usize);
    let games = league.records.iter().map(|r| r.w + r.l).sum::<u32>() / 2;
    json!({
        "season": league.season,
        "clubId": winner,
        "club": club_name(league, winner),
        "w": record.map(|r| r.w),
        "l": record.map(|r| r.l),
        "games": games,
        "series": final_series
    })
}

/// When a piece of news became known, as a number that grows: the season, then the number of the
/// trade in it. After those come the champion, the trades after the playoffs, and what the
/// off-season decides. The launcher keeps the last one that was read.
fn news_stamp(season: i32, step: usize) -> i64 {
    i64::from(season) * 10_000 + step as i64
}
const CHAMPION_NEWS: usize = 9_000;
const WINTER_NEWS: usize = 9_900;

fn news_items(league: &League) -> Vec<Value> {
    let mut items = Vec::new();
    if let Some((winner, series)) = finished_championship(league) {
        let (text, scope_clubs) = if let Some(s) = series {
            let (runner_up, wins, losses) = if s.high == winner {
                (s.low, s.wins[0], s.wins[1])
            } else {
                (s.high, s.wins[1], s.wins[0])
            };
            (
                format!(
                    "Season {}: the {} won the {} ({wins}\u{2013}{losses} over the {}).",
                    league.season,
                    club_name(league, winner),
                    s.name,
                    club_name(league, runner_up)
                ),
                vec![winner, runner_up],
            )
        } else {
            (
                format!(
                    "Season {}: the {} are the champions.",
                    league.season,
                    club_name(league, winner)
                ),
                vec![winner],
            )
        };
        let (club_ids, divisions, leagues) = news_scope(league, &scope_clubs);
        items.push(json!({
            "kind": "champion",
            "season": league.season,
            "day": league.day,
            "stamp": news_stamp(league.season, CHAMPION_NEWS),
            "text": text,
            "clubIds": club_ids,
            "divisions": divisions,
            "leagues": leagues
        }));
    }
    for (i, r) in league.trades.iter().enumerate().rev() {
        let after = if league.made_after_season(r) {
            CHAMPION_NEWS
        } else {
            0
        };
        let when = if r.day == 0 {
            format!("Season {}, preseason", league.season)
        } else if league.made_after_season(r) {
            format!("Season {}, after the playoffs", league.season)
        } else {
            format!("Season {}, day {}", league.season, r.day)
        };
        let (club_ids, divisions, leagues) = news_scope(league, &[r.offer.a, r.offer.b]);
        items.push(json!({
            "kind": "trade",
            "season": league.season,
            "day": r.day,
            "stamp": news_stamp(league.season, after + i + 1),
            "text": format!(
                "{when}: the {} send {} to the {} for {}.",
                club_name(league, r.offer.a),
                league.goods(r.offer.a, &r.offer.a_gives, &r.offer.a_picks),
                club_name(league, r.offer.b),
                league.goods(r.offer.b, &r.offer.b_gives, &r.offer.b_picks)
            ),
            "clubIds": club_ids,
            "divisions": divisions,
            "leagues": leagues
        }));
    }
    if let Some(last) = league.history.last() {
        if let Some(champion) = last.champion {
            let (club_ids, divisions, leagues) = news_scope(league, &[champion]);
            items.push(json!({
                "kind": "champion",
                "season": last.season,
                "day": Value::Null,
                "stamp": news_stamp(last.season, CHAMPION_NEWS),
                "text": format!(
                    "Season {}: the {} are the champions.",
                    last.season,
                    club_name(league, champion)
                ),
                "clubIds": club_ids,
                "divisions": divisions,
                "leagues": leagues
            }));
        }
        for c in &league.skippers.changes {
            // The owner knows whom he chose himself.
            if c.season != league.season || c.chosen {
                continue;
            }
            let [old, new] = [c.old, c.new].map(|id| &league.skippers.men[id as usize]);
            let club = club_name(league, c.club);
            let record = &last.records[c.club as usize];
            let went = if old.retired {
                format!("{} retires as manager of the {club}", old.name())
            } else if record.w < record.l {
                format!("the {club} dismiss their manager, {}", old.name())
            } else {
                format!("{} leaves the {club} as manager", old.name())
            };
            let (club_ids, divisions, leagues) = news_scope(league, &[c.club]);
            items.push(json!({
                "kind": "manager",
                "season": last.season,
                "day": Value::Null,
                "stamp": news_stamp(last.season, WINTER_NEWS),
                "text": format!(
                    "Season {}: {went} ({}\u{2013}{}). {} is the new manager.",
                    last.season, record.w, record.l, new.name()
                ),
                "clubIds": club_ids,
                "divisions": divisions,
                "leagues": leagues
            }));
        }
        let mut last_awards: Vec<_> = league
            .awards
            .iter()
            .filter(|a| a.season == last.season)
            .collect();
        last_awards.sort_by_key(|a| (a.league, a.kind, a.role.position(), a.player));
        for a in last_awards {
            let (club_ids, divisions, mut leagues) = news_scope(league, &[a.team]);
            let lg = league_name(a.league);
            if !leagues.contains(&lg) {
                leagues.push(lg.clone());
            }
            items.push(json!({
                "kind": "award",
                "season": a.season,
                "day": Value::Null,
                "stamp": news_stamp(a.season, WINTER_NEWS),
                "text": format!(
                    "Season {}: {} of the {} wins the {} ({lg}).",
                    a.season,
                    league.name_of(a.player),
                    club_name(league, a.team),
                    a.title()
                ),
                "clubIds": club_ids,
                "divisions": divisions,
                "leagues": leagues
            }));
        }
        for h in league.hall.iter().filter(|h| h.inducted == last.season) {
            let career_clubs: Vec<TeamId> = league
                .career
                .get(&h.player)
                .map(|lines| lines.iter().map(|l| l.team).collect())
                .unwrap_or_default();
            let (club_ids, divisions, leagues) = news_scope(league, &career_clubs);
            let unit = if h.seasons == 1 { "season" } else { "seasons" };
            items.push(json!({
                "kind": "hall",
                "season": h.inducted,
                "day": Value::Null,
                "stamp": news_stamp(h.inducted, WINTER_NEWS),
                "text": format!(
                    "Season {}: {} retires and enters the Hall of Fame after {} {unit}.",
                    h.inducted,
                    league.name_of(h.player),
                    h.seasons
                ),
                "clubIds": club_ids,
                "divisions": divisions,
                "leagues": leagues
            }));
        }
    }
    items
}

/// What a club gave in a trade: its players, and its picks by name only.
fn goods_refs(league: &League, giver: TeamId, ids: &[u32], picks: &[Pick]) -> Vec<Value> {
    let mut goods = player_refs(league, ids);
    goods.extend(
        picks
            .iter()
            .map(|p| json!({ "name": league.pick_name(giver, *p) })),
    );
    goods
}

fn transactions(league: &League) -> Vec<Value> {
    league
        .trades
        .iter()
        .rev()
        .map(|r| {
            json!({
                "season": league.season,
                "day": r.day,
                "afterSeason": league.made_after_season(r),
                "clubA": r.offer.a,
                "clubB": r.offer.b,
                "clubAName": club_name(league, r.offer.a),
                "clubBName": club_name(league, r.offer.b),
                "aGives": goods_refs(league, r.offer.a, &r.offer.a_gives, &r.offer.a_picks),
                "bGives": goods_refs(league, r.offer.b, &r.offer.b_gives, &r.offer.b_picks),
                "cut": roster_moves(league, &r.cut),
                "signed": roster_moves(league, &r.signed)
            })
        })
        .collect()
}

/// The season's call-ups, the newest first. `day` is the first day each one counts for.
fn call_ups(league: &League) -> Vec<Value> {
    let row = |m: &Move| {
        json!({
            "season": league.season,
            "day": m.day,
            "club": m.club,
            "clubName": club_name(league, m.club),
            "up": player_refs(league, &[m.up])[0],
            "down": player_refs(league, &[m.down])[0]
        })
    };
    league.moves.iter().rev().map(row).collect()
}

/// The season's signings, releases, renewals and draft picks, the newest first, with their terms.
/// Day 0 is the winter before the season.
fn contract_moves(league: &League) -> Vec<Value> {
    let row = |x: &Entry| {
        let money = bb_league::money::show(x.money);
        let terms = match (x.kind, x.years) {
            (Kind::Released, _) if x.money > 0 => format!("{money} stays on the cap"),
            (_, 0) => String::new(),
            (_, 1) => format!("{money} for one season"),
            (_, years) => format!("{money} a season for {years} seasons"),
        };
        json!({
            "season": league.season,
            "day": x.day,
            "club": x.club,
            "clubName": club_name(league, x.club),
            "player": player_refs(league, &[x.player])[0],
            "kind": x.kind.name(),
            "terms": terms
        })
    };
    league.ledger.iter().rev().map(row).collect()
}

fn season_leaders(league: &League) -> Vec<Value> {
    if !league
        .stat_book(league.season, Level::Big)
        .is_some_and(|b| b.games > 0)
    {
        return Vec::new();
    }
    let mut out = Vec::new();
    for key in ["hr", "h", "rbi", "avg", "w", "k", "ra9"] {
        let Some(def) = stat_def(key) else { continue };
        let Some(rows) = league.stat_leaders(league.season, Level::Big, key, 1, false) else {
            continue;
        };
        let Some(top) = rows.into_iter().find(|r| r.value.is_finite()) else {
            continue;
        };
        out.push(json!({
            "key": def.key,
            "title": def.title,
            "season": league.season,
            "playerId": top.player,
            "player": top.name,
            "team": top.team,
            "value": top.value,
            "digits": def.digits
        }));
    }
    out
}

fn history_view(league: &League) -> Value {
    let mut champions: Vec<_> = Vec::new();
    if let Some((winner, _)) = finished_championship(league)
        && league.history.iter().all(|h| h.season != league.season)
    {
        let record = league.records.get(winner as usize);
        let games = league.records.iter().map(|r| r.w + r.l).sum::<u32>() / 2;
        champions.push(json!({
            "season": league.season,
            "clubId": winner,
            "club": club_name(league, winner),
            "games": games,
            "w": record.map(|r| r.w),
            "l": record.map(|r| r.l)
        }));
    }
    champions.extend(league.history.iter().rev().map(|h| {
        let record = h.champion.and_then(|c| h.records.get(c as usize));
        json!({
            "season": h.season,
            "clubId": h.champion,
            "club": h.champion.map(|c| club_name(league, c)),
            "games": h.games,
            "w": record.map(|r| r.w),
            "l": record.map(|r| r.l)
        })
    }));
    let mut sorted_awards: Vec<_> = league.awards.iter().collect();
    sorted_awards.sort_by(|a, b| {
        b.season
            .cmp(&a.season)
            .then(a.league.cmp(&b.league))
            .then(a.kind.cmp(&b.kind))
            .then(a.role.position().cmp(&b.role.position()))
            .then(a.player.cmp(&b.player))
    });
    let awards: Vec<_> = sorted_awards
        .into_iter()
        .map(|a| {
            let kind = match a.kind {
                AwardKind::Mvp => "mvp",
                AwardKind::Pitcher => "pitcher",
                AwardKind::Rookie => "rookie",
                AwardKind::GoldGlove => "goldGlove",
                AwardKind::FarmPlayer => "farmPlayer",
                AwardKind::FarmPitcher => "farmPitcher",
            };
            let position = if a.kind == AwardKind::GoldGlove && a.role.is_pitcher() {
                "P"
            } else {
                a.role.code()
            };
            json!({
                "season": a.season,
                "league": league_name(a.league),
                "leagueIndex": a.league,
                "kind": kind,
                "title": a.title(),
                "position": position,
                "playerId": a.player,
                "player": league.name_of(a.player),
                "clubId": a.team,
                "club": club_name(league, a.team),
                "score": a.score as f64 / 10.0
            })
        })
        .collect();
    let records: Vec<_> = league
        .records()
        .into_iter()
        .map(|r| {
            json!({
                "title": r.title,
                "scope": if r.season.is_some() { "season" } else { "career" },
                "player": r.name,
                "season": r.season,
                "value": r.value,
                "digits": r.digits
            })
        })
        .collect();
    let mut sorted_hall: Vec<_> = league.hall.iter().collect();
    sorted_hall.sort_by(|a, b| {
        b.score
            .cmp(&a.score)
            .then(a.inducted.cmp(&b.inducted))
            .then(a.player.cmp(&b.player))
    });
    let hall_of_fame: Vec<_> = sorted_hall
        .into_iter()
        .map(|h| {
            let position = league
                .alumni
                .get(&h.player)
                .map(|a| a.role.code())
                .or_else(|| league.people.get(&h.player).map(|p| p.player.role.code()))
                .unwrap_or("");
            let last_club = league
                .career
                .get(&h.player)
                .and_then(|lines| {
                    lines
                        .iter()
                        .rev()
                        .find(|l| team_by_id(league, l.team).is_some())
                })
                .map(|l| l.team);
            json!({
                "playerId": h.player,
                "player": league.name_of(h.player),
                "position": position,
                "inducted": h.inducted,
                "seasons": h.seasons,
                "score": h.score as f64 / 10.0,
                "lastClubId": last_club,
                "lastClub": last_club.map(|c| club_name(league, c))
            })
        })
        .collect();
    json!({
        "champions": champions,
        "awards": awards,
        "records": records,
        "leaders": season_leaders(league),
        "hallBar": league.hall_bar() as f64 / 10.0,
        "hallOfFame": hall_of_fame
    })
}

/// How My club's players changed last winter (league-spec §5.2), most improved first. Only the
/// ones who played for the club: another club's winter is its own business. Whole grade points,
/// and never the grades themselves or the potential.
fn development(league: &League, club: TeamId) -> Vec<Value> {
    let total = |id: &u32| -> i32 {
        let changes = noted(&league.development[id], league.people[id].player.role);
        changes.iter().map(|(_, points)| i32::from(*points)).sum()
    };
    let mut ids: Vec<u32> = league.clubs[club as usize]
        .iter()
        .copied()
        .filter(|id| {
            league
                .development
                .get(id)
                .is_some_and(|g| g.team == Some(club))
        })
        .collect();
    ids.sort_by_key(|id| (std::cmp::Reverse(total(id)), *id));
    ids.iter()
        .map(|id| {
            let player = &league.people[id].player;
            let mut row = growth_row(&league.development[id], player.role);
            row["id"] = json!(id);
            row["name"] = json!(player.full_name());
            row["position"] = json!(player.role.code());
            row["age"] = json!(player.age(league.season));
            row
        })
        .collect()
}

/// The changes of one winter that matter for his role, in hundredths of a point, biggest first.
fn noted(growth: &Growth, role: Role) -> Vec<(Attr, i16)> {
    let changes = growth.changes.iter().copied();
    let mut changes: Vec<_> = changes.filter(|(attr, _)| attr.of_note(role)).collect();
    changes.sort_by_key(|(attr, points)| (std::cmp::Reverse(points.abs()), *attr));
    changes
}

/// One player's winter: how much he had played, and each change in whole points.
fn growth_row(growth: &Growth, role: Role) -> Value {
    let changes: Vec<_> = noted(growth, role)
        .iter()
        .map(|(attr, points)| (attr.name(), (f64::from(*points) / 100.0).round() as i32))
        .filter(|(_, points)| *points != 0)
        .map(|(skill, points)| json!({ "skill": skill, "points": points }))
        .collect();
    json!({ "playing": growth.share as f64 / 1000.0, "changes": changes })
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
        .map(final_score)
        .collect();
    let next = (!league.season_over()).then(|| league.next_day());
    let my_club = my_club.filter(|id| ids.contains(id));
    json!({
        "seed": league.seeds.league_seed.to_string(),
        "season": league.season, "day": league.day, "nextDay": next,
        "complete": league.season_over(), "champion": season_champion(league), "myClub": my_club,
        "clubs": clubs, "standings": standings,
        "games": games, "nextGames": next.map(|day| upcoming(league, day)).unwrap_or_default(),
        "schedule": calendar(league),
        "alerts": my_club.map(|id| alerts(league, id)).unwrap_or_default(),
        "capRoom": my_club.map(|id| {
            let payroll = league.books.payroll(id, &league.clubs[id as usize], league.season);
            bb_league::money::show(league.money.cap.saturating_sub(payroll))
        }),
        "lineup": my_club.map(|id| json!({
            "vsLeft": order(league, id, Hand::Left), "vsRight": order(league, id, Hand::Right),
            "bench": bench(league, id)
        })),
        "pitching": my_club.map(|id| pitching(league, id)),
        "roster": my_club.map(|id| json!({
            "active": level(league, id, &league.active[id as usize], Level::Big),
            "farm": level(league, id, &league.farm_players(id), Level::Farm)
        })),
        "office": my_club.map(|id| scouting::office(league, id)),
        "development": my_club.map(|id| development(league, id)).unwrap_or_default(),
        "news": news_items(league),
        "transactions": transactions(league),
        "callUps": call_ups(league),
        "contractMoves": contract_moves(league),
        "history": history_view(league)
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
    Ok(export::inning::box_teams(&score))
}

/// Put back the lineups that started a finished game, from its log. My club's manager can
/// change the standing lineup after the game, and the replay needs the one that played. Newer
/// saves keep the whole club that played (`Save::restore_played`). Call this after that: an older
/// save can have kept a lineup that was edited after the game. The men who started are the ones
/// after the day's days off, so nobody rests again.
fn restore_starters(league: &mut League, game: &GameRecord, score: &bb_stats::BoxScore) {
    let mut both = true;
    for (side, club) in [game.away, game.home].into_iter().enumerate() {
        // A substitute's line comes after the starter's in the same batting place. The numbers
        // in the header are the scorer's: 2-9 in the field and 10 for the designated hitter.
        let lines = &score.batting[side];
        let starters = [1, 2, 3, 4, 5, 6, 7, 8, 9]
            .map(|slot| lines.iter().find(|l| u32::from(l.batting_order) == slot));
        let at = |place: usize| {
            let man = starters
                .iter()
                .flatten()
                .find(|l| usize::from(l.position) == place);
            man.map(|l| l.player_id)
        };
        let field: Option<Vec<u32>> = (2..=9).map(at).collect();
        let (Some(field), Some(dh)) = (field, at(10)) else {
            both = false;
            continue;
        };
        let order = starters.map(|l| l.map_or(0, |l| l.player_id));
        let line = &mut league.lineups[club as usize];
        line.field.copy_from_slice(&field);
        line.dh = dh;
        // Only the order for the opposing starter's hand is read, and this game used one.
        line.order = order;
        line.vs_left = order;
    }
    league.days_off &= !both;
}

// The day is already final. Never run a second league day to get another
// copy of a recording, even if the first response was lost.
fn replay(
    league: &League,
    club: TeamId,
    id: u32,
    managed: Option<(TeamId, String)>,
) -> Result<Value, String> {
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
    let figures = league_figures(league);
    let plays = if let Some((by, orders)) = managed {
        // A person managed this game: his orders make it the same game.
        let mut live = Live::new(game, usize::from(g.home == by), figures);
        let mut plays = Vec::new();
        let mut step = |live: &mut Live| {
            plays.push(live.next()?["play"].take());
            Ok(())
        };
        live.follow(&read_orders(&orders)?, 0, &mut step)?;
        while !live.game.finished() {
            step(&mut live)?;
        }
        game = live.game;
        plays
    } else {
        let mut plays = export::whole_game(&mut game).map_err(|e| e.to_string())?;
        body::dress(&mut plays, &figures);
        plays
    };
    // The season totals already hold this game, unless it is a playoff game.
    let log = game.log_through(u32::MAX);
    let played = bb_stats::box_score(&log).map_err(|e| format!("{e:?}"))?;
    let batting = season_batting(league, &game, (!g.playoff).then_some(&played));
    let book = game_book(&log).map_err(|e| format!("{e:?}"))?;
    let season = season_stats(league, [g.away, g.home], (!g.playoff).then_some(&book));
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
        "seed": league.seeds.game(league.season as u32, id).to_string(), "park": park,
        "batting": batting, "seasonStats": season, "inSeason": !g.playoff
    });
    data["plays"] = Value::Array(plays);
    Ok(data)
}

/// Regular-season hits, at-bats, home runs and runs batted in before this game, by player id,
/// for everyone who can play in it and has any. `counted` is the box score of this game if the season totals include it.
fn season_batting(league: &League, game: &Game, counted: Option<&bb_stats::BoxScore>) -> Value {
    let mut out = serde_json::Map::new();
    for team in &game.rosters.teams {
        for player in team.players.iter().chain(&team.dh).chain(&team.extra) {
            let id = player.player_id;
            let Some(season) = league.stats.bat.get(&id) else {
                continue;
            };
            let mut sums = [season.h, season.ab, season.hr, season.rbi];
            for line in counted.iter().flat_map(|b| b.batting.iter().flatten()) {
                if line.player_id == id {
                    for (sum, today) in sums.iter_mut().zip([line.h, line.ab, line.hr, line.rbi]) {
                        *sum -= today;
                    }
                }
            }
            if sums != [0; 4] {
                out.insert(id.to_string(), json!(sums));
            }
        }
    }
    Value::Object(out)
}

fn bat_row(b: &BatLine, fielding: &[(u8, FldLine)], c: &Constants) -> Value {
    let mut row = json!({
        "g": b.g, "pa": b.pa, "ab": b.ab, "r": b.r, "h": b.h, "doubles": b.d2, "triples": b.d3,
        "hr": b.hr, "rbi": b.rbi, "bb": b.bb, "k": b.k, "sb": b.sb
    });
    for (name, key) in [
        ("avg", "avg"),
        ("obp", "obp"),
        ("slg", "slg"),
        ("ops", "ops"),
        ("opsPlus", "ops+"),
        ("war", "war"),
    ] {
        // A rate with nothing to divide by yet is null.
        let value = (b.pa > 0 || key == "war").then(|| bat_value(key, b, fielding, c));
        row[name] = json!(value.filter(|v| v.is_finite()));
    }
    row
}

fn pitch_row(p: &PitLine, c: &Constants) -> Value {
    let mut row = json!({
        "g": p.g, "gs": p.gs, "w": p.w, "l": p.l, "sv": p.sv, "outs": p.outs, "h": p.h, "r": p.r,
        "er": p.er, "bb": p.bb, "k": p.k, "hr": p.hr
    });
    for (name, key) in [
        ("era", "era"),
        ("whip", "whip"),
        ("eraPlus", "era+"),
        ("war", "pwar"),
    ] {
        row[name] = json!(Some(pit_value(key, p, c)).filter(|v| v.is_finite()));
    }
    row
}

/// Both clubs' regular season before this game: the record, the club's totals and a line for
/// each man who has played for it. `counted` is this game's book if the season includes it.
/// Every figure comes from the league's statistics engine.
fn season_stats(league: &League, clubs: [TeamId; 2], counted: Option<&GameBook>) -> Value {
    let Some(book) = league.stat_book(league.season, Level::Big) else {
        return Value::Null;
    };
    let Some(mut yard) = league.yardstick(league.season, Level::Big) else {
        return Value::Null;
    };
    let before = counted.map(|g| book.without_game(g, clubs));
    if let Some(before) = &before {
        yard = Yardstick::new(before, yard.parks);
    }
    let book = before.as_ref().unwrap_or(book);
    let teams: Vec<_> = clubs
        .into_iter()
        .enumerate()
        .map(|(side, club)| {
            let constants = yard.club(club);
            let mut record = league.records[club as usize];
            if let Some(g) = counted {
                let (scored, allowed) = (g.sides[side].runs, g.sides[1 - side].runs);
                record.rs -= scored;
                record.ra -= allowed;
                if scored > allowed {
                    record.w -= 1;
                } else {
                    record.l -= 1;
                }
            }
            let mut batters = vec![];
            for (&(id, _), line) in book.bat.iter().filter(|((_, t), _)| *t == club) {
                let fielding: Vec<_> = book
                    .fld
                    .range((id, club, 0)..=(id, club, u8::MAX))
                    .map(|(key, line)| (key.2, *line))
                    .collect();
                let mut row = bat_row(line, &fielding, &constants);
                row["id"] = json!(id);
                row["name"] = json!(league.name_of(id));
                batters.push(row);
            }
            let mut pitchers = vec![];
            for (&(id, _), line) in book.pit.iter().filter(|((_, t), _)| *t == club) {
                let mut row = pitch_row(line, &constants);
                row["id"] = json!(id);
                row["name"] = json!(league.name_of(id));
                pitchers.push(row);
            }
            // A club's own games, and no wins above replacement: those belong to its players.
            let games = record.w + record.l;
            let mut batting = bat_row(&book.team_bat(club), &[], &constants);
            let mut pitching = pitch_row(&book.team_pit(club), &constants);
            for row in [&mut batting, &mut pitching] {
                row["g"] = json!(games);
                row["war"] = Value::Null;
            }
            json!({
                "club": club, "w": record.w, "l": record.l, "rs": record.rs, "ra": record.ra,
                "batting": batting, "pitching": pitching,
                "batters": batters, "pitchers": pitchers
            })
        })
        .collect();
    json!({"season": league.season, "teams": teams})
}

fn kits(league: &League, away: TeamId, home: TeamId) -> [Value; 2] {
    [away, home].map(|club| {
        let team = &league.teams[club as usize];
        let kit = team.uniform();
        json!({
            "primary": kit.primary, "accent": kit.accent, "home": kit.home, "cut": kit.cut,
            "city": team.city, "nickname": team.nickname
        })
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

/// Everything a manager can tell his players to try, as `(about, word, instruction)`.
const TACTICS: [(&str, &str, Tactic); 21] = [
    ("pitching", "normal", Tactic::Pitching(Pitching::Normal)),
    ("pitching", "attack", Tactic::Pitching(Pitching::Attack)),
    ("pitching", "around", Tactic::Pitching(Pitching::Around)),
    ("batting", "normal", Tactic::Batting(Batting::Normal)),
    ("batting", "take", Tactic::Batting(Batting::Take)),
    ("batting", "patient", Tactic::Batting(Batting::Patient)),
    ("batting", "protect", Tactic::Batting(Batting::Protect)),
    ("batting", "sacrifice", Tactic::Batting(Batting::Sacrifice)),
    ("batting", "bunt", Tactic::Batting(Batting::BuntForHit)),
    ("infield", "normal", Tactic::Infield(Infield::Auto)),
    ("infield", "in", Tactic::Infield(Infield::In)),
    ("infield", "corners", Tactic::Infield(Infield::Corners)),
    ("infield", "bunt", Tactic::Infield(Infield::Bunt)),
    ("infield", "lines", Tactic::Infield(Infield::Lines)),
    ("infield", "shift", Tactic::Infield(Infield::Shift)),
    ("outfield", "normal", Tactic::Outfield(Outfield::Normal)),
    ("outfield", "shallow", Tactic::Outfield(Outfield::Shallow)),
    ("outfield", "deep", Tactic::Outfield(Outfield::Deep)),
    ("running", "normal", Tactic::Running(Running::Normal)),
    ("running", "careful", Tactic::Running(Running::Careful)),
    ("running", "bold", Tactic::Running(Running::Bold)),
];

/// A game that waits for its manager. A practice game only read the save, so nothing in it
/// counts. A league game (`keeper`) is kept in the save after each pitch and each order.
struct Live {
    game: Game,
    /// How the viewer draws everyone, by player id.
    figures: BTreeMap<u32, body::Figure>,
    side: usize,
    /// Actions played so far. Each request names the count it saw, so a repeated or late one
    /// never plays a second pitch or lands on the wrong pitch.
    played: usize,
    last: Value,
    /// The game before the last action, until an order takes that action back.
    before: Option<(Game, Auto)>,
    auto: Auto,
    /// The orders that counted, each with the number of actions played before it. The same game
    /// with the same orders is this game.
    orders: Vec<Value>,
    keeper: Option<Keeper>,
}

/// Where a league game is kept while it goes on (`bb_league::live_game`).
struct Keeper {
    path: PathBuf,
    season: i32,
    game_id: u32,
    club: TeamId,
    /// This program's name in the save, so that an older window cannot write over it.
    writer: String,
    /// The game has gone on since it was last kept.
    behind: bool,
}

impl Live {
    /// `game` with a person as the manager of one side, before its first pitch.
    fn new(mut game: Game, side: usize, figures: BTreeMap<u32, body::Figure>) -> Live {
        game.person_manages(side);
        Live {
            game,
            figures,
            side,
            played: 0,
            last: Value::Null,
            before: None,
            auto: Auto::Off,
            orders: Vec::new(),
            keeper: None,
        }
    }

    /// Play the game with these orders until `played` actions are done and every order is given.
    /// `step` plays one action. An order that was legal then is legal now in the same game.
    fn follow(
        &mut self,
        orders: &[Value],
        played: usize,
        step: &mut dyn FnMut(&mut Live) -> Result<(), String>,
    ) -> Result<(), String> {
        for order in orders {
            let at = order["at"].as_u64().ok_or("Unreadable order.")? as usize;
            while self.played < at {
                step(self)?;
            }
            self.give(order)?;
        }
        while self.played < played {
            step(self)?;
        }
        Ok(())
    }

    /// Play one action without recording it.
    fn pass(&mut self) -> Result<(), String> {
        self.game.step_action().ok_or("The game is over.")?;
        self.played += 1;
        self.end_auto();
        Ok(())
    }

    /// Play one action and answer with it.
    fn next(&mut self) -> Result<Value, String> {
        let before = (self.game.clone(), self.auto);
        let mut play = export::inning::next(&mut self.game)
            .map_err(|e| e.to_string())?
            .ok_or("The game is over.")?;
        body::dress(std::slice::from_mut(&mut play), &self.figures);
        self.before = Some(before);
        self.played += 1;
        self.end_auto();
        self.last = json!({"play": play, "state": self.state()});
        Ok(self.last.clone())
    }

    /// The game as the save keeps it.
    fn kept(&self, k: &Keeper) -> LiveGame {
        LiveGame {
            season: k.season,
            game_id: k.game_id,
            club: k.club,
            orders: Value::from(self.orders.clone()).to_string(),
            played: self.played as u32,
            digest: self.game.digest(),
            inning: self.game.st.inning,
            top: self.game.st.half.batting() == 0,
            runs: self.game.st.score(),
            over: self.game.finished(),
        }
    }

    /// Keep a league game that has gone on. Nothing more is played until that has worked.
    fn keep(&mut self) -> Result<(), String> {
        if let Some(k) = self.keeper.as_ref().filter(|k| k.behind) {
            let game = self.kept(k);
            Save::keep_game(&k.path, &game, &k.writer)
                .map_err(|e| format!("The game could not be saved: {e}."))?;
            self.keeper.as_mut().unwrap().behind = false;
        }
        Ok(())
    }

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
        // Once for a starter. A reliever nearly always leaves after his inning.
        if g.staff(self.side).on_mound().starter && g.time_to_warm_up(self.side).is_some() {
            stop(
                format!("soon:{}", mound.id),
                format!("{} may be done soon, and nobody is warm.", mound.name),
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

    /// The instructions My club has now, by what they are about.
    fn tactics(&self) -> Value {
        let t = self.game.tactics(self.side);
        let now = [
            Tactic::Pitching(t.pitching),
            Tactic::Batting(t.batting),
            Tactic::Infield(t.field.infield),
            Tactic::Outfield(t.field.outfield),
            Tactic::Running(t.running),
        ];
        TACTICS
            .iter()
            .filter(|(.., tactic)| now.contains(tactic))
            .map(|&(about, word, _)| (about.to_owned(), json!(word)))
            .collect::<serde_json::Map<_, _>>()
            .into()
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
                    "condition": p.condition, "yesterday": p.pitches_yesterday,
                    "throwing": p.warmth.throwing, "wait": p.warmth.wait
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
            "theirPen": their_pen(g, 1 - self.side),
            "visits": g.visits_left(self.side), "noVisit": g.cannot_visit(self.side),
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
                StealSign::HitAndRun => "hitrun",
                StealSign::Hold => "hold",
            },
            "tactics": self.tactics(),
            // The base the pitcher will throw to first, 0 for none, and the throws he can make.
            "throwTo": g.throw_ordered(self.side).unwrap_or(0),
            "throws": g.runners_view().iter().map(|&(base, _)| {
                json!({"base": base, "no": g.cannot_throw_to(self.side, base)})
            }).collect::<Vec<_>>(),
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

    /// The answer to one line of the launcher. A league game is saved before anyone sees it.
    fn answer(&mut self, line: &str) -> Result<Value, String> {
        self.keep()?;
        let stood = (self.played, self.orders.len());
        let answer = self.act(line)?;
        if let Some(k) = &mut self.keeper {
            k.behind = stood != (self.played, self.orders.len());
        }
        self.keep()?;
        Ok(answer)
    }

    fn act(&mut self, line: &str) -> Result<Value, String> {
        let order: Value = serde_json::from_str(line).map_err(|_| "Unreadable order.")?;
        let at = order["at"].as_u64().ok_or("Unreadable order.")? as usize;
        // The viewer lost an answer and asks how the game stands.
        if order["do"] == "look" {
            return Ok(json!({"state": self.state()}));
        }
        if order["do"] == "next" && at + 1 == self.played {
            // A decision after this pitch may have changed the manager's state.
            return Ok(json!({"play": self.last["play"], "state": self.state()}));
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
            return self.next();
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
                    Some("hitrun") => StealSign::HitAndRun,
                    Some("hold") => StealSign::Hold,
                    _ => return Err("Unreadable order.".into()),
                };
                self.game.order_sign(self.side, sign)?;
            }
            Some("warm") => self.game.order_warm_up(self.side, id("player")?, true)?,
            Some("sit") => self.game.order_warm_up(self.side, id("player")?, false)?,
            Some("visit") => self.game.order_visit(self.side)?,
            Some("tactic") => {
                let asked = (order["about"].as_str(), order["tell"].as_str());
                let &(.., tactic) = TACTICS
                    .iter()
                    .find(|&&(about, word, _)| asked == (Some(about), Some(word)))
                    .ok_or("Unreadable order.")?;
                self.game.order_tactic(self.side, tactic)?;
            }
            Some("throw") => {
                let base = u8::try_from(id("base")?).map_err(|_| "Unreadable order.")?;
                let base = Some(base).filter(|&b| b != 0);
                self.game.order_throw(self.side, base)?;
            }
            _ => return Err("Unknown order.".into()),
        }
        let mut kept = order.clone();
        kept["at"] = json!(self.played);
        // Whether it took a pitch back does not matter once that pitch is gone.
        kept.as_object_mut().unwrap().remove("takeBack");
        // No later decision may go behind this one, even during replay.
        self.before = None;
        self.orders.push(kept);
        Ok(json!({"state": self.state()}))
    }
}

/// The hands of the other club's relievers who throw in the bullpen or are ready, as anyone in
/// the park can see them.
fn their_pen(g: &Game, side: usize) -> Value {
    let [warming, ready] = g.seen_warming_up(side).map(|hands| {
        let letter = |h| {
            if h == bb_observe::Hand::Left {
                "L"
            } else {
                "R"
            }
        };
        hands.into_iter().map(letter).collect::<Vec<_>>()
    });
    json!({"warming": warming, "ready": ready})
}

/// Set up My club's practice game and play its first pitch.
fn practice(path: &Path, opponent: &str, place: &str, seed: &str) -> Result<(Live, Value), String> {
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
    let game = league
        .practice_game(away, home, seed, true)
        .ok_or("Choose another club in this league.")?;
    let park = export::park(&game);
    let batting = season_batting(&league, &game, None);
    let mut live = Live::new(game, side, league_figures(&league));
    let before = live.state();
    let first = live.answer(r#"{"do":"next","at":0}"#)?;
    let opening = json!({
        "recording": {
            "kits": kits(&league, away, home), "practice": true, "day": league.next_day(),
            "away": away, "home": home, "seed": seed.to_string(), "park": park,
            "batting": batting, "seasonStats": season_stats(&league, [away, home], None),
            "inSeason": false, "plays": [first["play"]]
        },
        "before": before, "state": first["state"]
    });
    Ok((live, opening))
}

/// Begin My club's next league game, or go on with it. The opening for the viewer has the plays
/// so far, and what the manager knew before each. If this build plays the game in another way than
/// the one it began with, there is no game, and the opening says only that (league-spec §9.7).
fn manage(path: &Path, id: &str, writer: &str) -> Result<(Option<Live>, Value), String> {
    let id: u32 = id.parse().map_err(|_| "Invalid game number.")?;
    let (mut save, mut league, club) = open_my_club(path)?;
    save.give_real_numbers(&mut league)
        .map_err(|e| e.to_string())?;
    let next = league
        .next_game_of(club)
        .map_err(|e| format!("The day could not be played: {e:?}"))?
        .filter(|g| g.game_id == id)
        .ok_or("The schedule has changed.")?;
    let waiting = save.live_game().map_err(|e| e.to_string())?;
    let (away, home, league) = (next.away, next.home, next.league);
    let park = export::park(&next.game);
    let batting = season_batting(&league, &next.game, None);
    let side = usize::from(home == club);
    let mut live = Live::new(next.game, side, league_figures(&league));
    let (mut plays, mut states) = (Vec::new(), Vec::new());
    let mut step = |live: &mut Live| {
        states.push(live.state());
        plays.push(live.next()?["play"].take());
        Ok(())
    };
    if let Some(game) = waiting {
        if (game.game_id, game.club) != (id, club) {
            return Err("Finish the game in progress first.".into());
        }
        let orders = read_orders(&game.orders)?;
        let same = live.follow(&orders, game.played as usize, &mut step);
        if same.is_err() || live.game.digest() != game.digest {
            return Ok((None, json!({"changed": true})));
        }
    }
    // The Hub already exposed the saved score. Only a fresh delivery can be undone.
    let resumed = live.played != 0;
    if resumed {
        live.before = None;
    }
    // The viewer always has a pitch to show.
    if live.played == 0 {
        step(&mut live)?;
    }
    let keeper = Keeper {
        path: path.into(),
        season: league.season,
        game_id: id,
        club,
        writer: writer.into(),
        behind: false,
    };
    save.begin_game(&live.kept(&keeper), writer)
        .map_err(|e| e.to_string())?;
    // An open save is locked, and the Hub reads the league while the game goes on.
    save.close().map_err(|e| e.to_string())?;
    live.keeper = Some(keeper);
    let before = states.pop();
    let opening = json!({
        "recording": {
            "kits": kits(&league, away, home), "game": id, "day": next.day,
            "away": away, "home": home,
            "seed": league.seeds.game(league.season as u32, id).to_string(), "park": park,
            "batting": batting, "seasonStats": season_stats(&league, [away, home], None),
            "inSeason": !next.playoff, "plays": plays
        },
        "resumed": resumed, "earlier": states, "before": before, "state": live.state()
    });
    Ok((Some(live), opening))
}

fn read_orders(orders: &str) -> Result<Vec<Value>, String> {
    serde_json::from_str(orders).map_err(|_| "Unreadable orders.".into())
}

/// Finish the league game in progress and play the rest of its day. If it is not over, the
/// computer manages My club from where it stands. `false`: this build plays the game in another
/// way than the one it began with, and nothing was saved.
fn finish(save: &mut Save, league: &mut League, id: u32, threads: usize) -> Result<bool, String> {
    let waiting = save
        .live_game()
        .map_err(|e| e.to_string())?
        .filter(|g| g.game_id == id)
        .ok_or("The schedule has changed.")?;
    let mut orders = read_orders(&waiting.orders)?;
    let given = orders.len();
    if !waiting.over {
        orders.push(json!({"do": "auto", "until": "end", "at": waiting.played}));
    }
    let hosts = upcoming(league, league.next_day())
        .iter()
        .any(|g| g["id"] == id && g["home"] == waiting.club);
    let play = |game: &mut Game| {
        let mut live = Live::new(game.clone(), usize::from(hosts), BTreeMap::new());
        let same = live.follow(&orders[..given], waiting.played as usize, &mut Live::pass);
        if same.is_err() || live.game.digest() != waiting.digest {
            return false;
        }
        if orders[given..]
            .iter()
            .any(|order| live.give(order).is_err())
        {
            return false;
        }
        while live.pass().is_ok() {}
        *game = live.game;
        true
    };
    let kept = Value::from(orders.clone()).to_string();
    match save.advance_managed_day(league, threads, kept, &play) {
        Ok(played) => Ok(played),
        Err(SaveError::Day(DayError::NotAsManaged { .. })) => Ok(false),
        Err(e) => Err(e.to_string()),
    }
}

/// One JSON order a line in, one JSON answer a line out, until the launcher hangs up.
fn serve(
    opening: Value,
    mut answer: impl FnMut(&str) -> Result<Value, String>,
) -> std::io::Result<()> {
    let mut out = std::io::stdout().lock();
    writeln!(out, "{opening}")?;
    out.flush()?;
    for line in std::io::stdin().lock().lines() {
        let answer = answer(&line?).unwrap_or_else(|error| json!({"error": error}));
        writeln!(out, "{answer}")?;
        out.flush()?;
    }
    Ok(())
}

const USAGE: &str = "Expected create <file> \"<seed> <none|new|history file>\", history <file> <new|history file>, keep <file> <history file>, open <file>, club <file> <id>, lineup <file> <card>, pitching <file> <card>, move <file> <card>, automatic <file>, office <file> <orders>, trade <file> <card>, answer <file> <true|false>, contract <file> <card>, choose <file> <card>, manager <file> <style or number>, day <file> <day>, season <file> <season>, watch <file> <game>, manage <file> <game> <window>, finish <file> <game>, abandon <file> <game>, box <file> <game>, copy <file> <new file>, replay <file> <game>, browse <file> or practice <file> <opponent> <home|away> <seed>.";

/// Open a league to change something of My club's.
fn open_my_club(path: &Path) -> Result<(Save, League, TeamId), String> {
    let (save, league) = Save::open(path).map_err(|e| e.to_string())?;
    let club = save
        .my_club()
        .map_err(|e| e.to_string())?
        .ok_or("Choose My club.")?;
    Ok((save, league, club))
}

/// A new history, a saved one, or none.
fn past_from(from: &str, seed: u64) -> Result<Option<History>, String> {
    match from {
        "none" => Ok(None),
        "new" => Ok(Some(History::generate(seed))),
        file => {
            let bytes = std::fs::read(file).map_err(|_| "The saved history could not be read.")?;
            History::decode(&bytes).map(Some).map_err(|e| e.to_string())
        }
    }
}

fn run(command: &str, path: &Path, arg: Option<&str>) -> Result<Value, String> {
    // What a new history was made of, one line for each year.
    let mut years = None;
    // This build plays the game in progress in another way than the one it began with.
    let mut changed = false;
    let (save, league) = match (command, arg) {
        ("create", Some(card)) => {
            // The seed, then where the history comes from: "none", "new" or a saved history.
            let (seed, from) = card.split_once(' ').unwrap_or((card, "none"));
            let seed = seed.parse().map_err(|_| "Invalid league seed.")?;
            if path.exists() {
                return Err("The save file already exists.".into());
            }
            let past = past_from(from, seed)?;
            let mut league = League::new(seed, 30, 162)
                .map_err(|e| format!("Could not create the schedule. {e:?}"))?;
            if let Some(past) = &past {
                league.skippers.follow(past);
            }
            let save =
                Save::create_with(path, &league, past.as_ref()).map_err(|e| e.to_string())?;
            years = past.as_ref().map(years_in_short);
            (save, league)
        }
        ("history", Some(from)) => {
            // Give a history to a league that has none.
            let (mut save, league) = Save::open(path).map_err(|e| e.to_string())?;
            let past = past_from(from, league.seeds.league_seed)?.ok_or("Choose a history.")?;
            save.add_history(&league, &past)
                .map_err(|e| e.to_string())?;
            years = Some(years_in_short(&past));
            (save, league)
        }
        ("keep", Some(to)) => {
            // Write the league's history to a file of its own, for other leagues.
            let (save, _) = Save::open_read_only(path).map_err(|e| e.to_string())?;
            let bytes = save.history_file().map_err(|e| e.to_string())?;
            let bytes = bytes.ok_or("This league has no history.")?;
            History::decode(&bytes).map_err(|e| e.to_string())?;
            std::fs::write(to, bytes).map_err(|e| e.to_string())?;
            return Ok(json!({}));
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
        ("lineup", Some(card)) => {
            // The fielders at positions 2-9 and the designated hitter, then the batting orders
            // against right- and left-handed starters.
            let [defense, vs_right, vs_left]: [[u32; 9]; 3] =
                serde_json::from_str(card).map_err(|_| "Unreadable lineup.")?;
            let (mut save, mut league, club) = open_my_club(path)?;
            let [field @ .., dh] = defense;
            if !save
                .set_lineup(&mut league, club, field, dh, vs_right, vs_left)
                .map_err(|e| e.to_string())?
            {
                return Err("Choose nine different active hitters.".into());
            }
            (save, league)
        }
        ("pitching", Some(card)) => {
            // The rotation in order, then each other active pitcher with his role.
            let (rotation, bullpen): ([u32; 5], Vec<(u32, String)>) =
                serde_json::from_str(card).map_err(|_| "Unreadable pitching staff.")?;
            let refused = "Give each active pitcher one job, with five starters and one closer.";
            let mut roles = std::collections::BTreeMap::new();
            for (id, name) in bullpen {
                let role = PEN_ROLES.iter().find(|(_, n)| *n == name).ok_or(refused)?.0;
                if roles.insert(id, role).is_some() {
                    return Err(refused.into());
                }
            }
            let (mut save, mut league, club) = open_my_club(path)?;
            if !save
                .set_pitching(&mut league, club, rotation, roles)
                .map_err(|e| e.to_string())?
            {
                return Err(refused.into());
            }
            (save, league)
        }
        ("move", Some(card)) => {
            // The farm player to call up, then the active player to send down.
            let [up, down]: [u32; 2] =
                serde_json::from_str(card).map_err(|_| "Unreadable roster move.")?;
            let (mut save, mut league, club) = open_my_club(path)?;
            save.call_up(&mut league, club, up, down)
                .map_err(|e| e.to_string())?
                .map_err(|e| match e {
                    MoveError::TooSoon { day } => format!("He can come back on day {day}."),
                    MoveError::ActiveShape => {
                        "Keep 11 to 15 pitchers and 11 to 15 hitters active.".into()
                    }
                    MoveError::FarmShape => {
                        "Keep at least eight pitchers and eight hitters on the farm.".into()
                    }
                    _ => "Choose a farm player and an active player during the season.".to_string(),
                })?;
            (save, league)
        }
        ("automatic", None) => {
            let (mut save, mut league, club) = open_my_club(path)?;
            // Orders that are automatic already are no error.
            save.set_automatic(&mut league, club)
                .map_err(|e| e.to_string())?;
            (save, league)
        }
        ("manager", Some(name)) => {
            // A style, or the number of a manager who has no club.
            let style = Style::ALL.into_iter().find(|s| s.name() == name);
            let wanted = style.map(Wanted::Style);
            let wanted = wanted.or_else(|| name.parse().ok().map(Wanted::Man));
            let wanted = wanted.ok_or("Choose a manager from the list.")?;
            let (mut save, mut league, club) = open_my_club(path)?;
            save.hire_manager(&mut league, club, wanted)
                .map_err(|e| e.to_string())?;
            (save, league)
        }
        ("office", Some(card)) => {
            let (mut save, mut league, club) = open_my_club(path)?;
            scouting::order(&mut save, &mut league, club, card)?;
            (save, league)
        }
        ("trade" | "answer" | "contract" | "choose", Some(card)) => {
            let (mut save, mut league, club) = open_my_club(path)?;
            let act = match command {
                "trade" => front::trade,
                "answer" => front::answer,
                "contract" => front::sign,
                _ => front::choose,
            };
            act(&mut save, &mut league, club, card)?;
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
            // The results are the same on any number of threads. Leave a core for the viewer.
            let threads = all_threads().saturating_sub(1).max(2);
            if !matches
                || !save
                    .advance_day(&mut league, threads)
                    .map_err(|e| e.to_string())?
            {
                return Err("The schedule has changed.".into());
            }
            (save, league)
        }
        ("finish", Some(id)) => {
            let id = id.parse().map_err(|_| "Invalid game number.")?;
            let (mut save, mut league, _) = open_my_club(path)?;
            let threads = all_threads().saturating_sub(1).max(2);
            changed = !finish(&mut save, &mut league, id, threads)?;
            (save, league)
        }
        ("abandon", Some(id)) => {
            let id: u32 = id.parse().map_err(|_| "Invalid game number.")?;
            let (save, league, _) = open_my_club(path)?;
            let waiting = save.live_game().map_err(|e| e.to_string())?;
            waiting
                .filter(|g| g.game_id == id)
                .ok_or("The schedule has changed.")?;
            save.drop_game().map_err(|e| e.to_string())?;
            (save, league)
        }
        ("season", Some(target)) => {
            let target = target.parse::<i32>().map_err(|_| "Invalid season.")?;
            let (mut save, mut league) = Save::open(path).map_err(|e| e.to_string())?;
            // A retry finds the new season already there and never runs a second winter.
            if league.season + 1 != target || !league.season_over() {
                return Err("The season has changed.".into());
            }
            save.offseason(&mut league, &OffConfig::default())
                .map_err(|e| e.to_string())?;
            (save, league)
        }
        ("box", Some(id)) => {
            let id: u32 = id.parse().map_err(|_| "Invalid game number.")?;
            let (save, league) = Save::open_read_only(path).map_err(|e| e.to_string())?;
            let mut played = league.games.iter();
            let game = played
                .find(|g| g.game_id == id)
                .ok_or("That game has not been played this season.")?;
            return Ok(json!({ "id": id, "teams": box_score(&save, game)? }));
        }
        ("copy", Some(to)) => {
            let to = Path::new(to);
            let (save, _) = Save::open_read_only(path).map_err(|e| e.to_string())?;
            save.copy_to(to).map_err(|e| e.to_string())?;
            // Read the copy back before anyone relies on it.
            let (copy, _) = Save::open(to).map_err(|e| e.to_string())?;
            copy.close().map_err(|e| e.to_string())?;
            return Ok(json!({}));
        }
        ("replay", Some(id)) => {
            let id = id.parse().map_err(|_| "Invalid game number.")?;
            let (save, mut league) = Save::open_read_only(path).map_err(|e| e.to_string())?;
            let club = save
                .my_club()
                .map_err(|e| e.to_string())?
                .ok_or("Choose My club.")?;
            if let Some(game) = todays_game(&league, club).cloned() {
                let score = save.box_score(game.game_id).map_err(|e| e.to_string())?;
                save.restore_played(&mut league)
                    .map_err(|e| e.to_string())?;
                restore_starters(&mut league, &game, &score);
            }
            let managed = save
                .orders_of(league.season, id)
                .map_err(|e| e.to_string())?;
            return replay(&league, club, id, managed);
        }
        _ => return Err(USAGE.into()),
    };
    let club = save.my_club().map_err(|e| e.to_string())?;
    let mut data = view(&league, club);
    if let Some(g) = save.live_game().map_err(|e| e.to_string())? {
        // The game that My club's manager has begun.
        data["live"] = json!({
            "game": g.game_id, "inning": g.inning, "top": g.top, "score": g.runs,
            "over": g.over, "changed": changed
        });
    }
    if let Some(game) = club.and_then(|id| todays_game(&league, id)) {
        data["box"] = box_score(&save, game)?;
    }
    if let Some(e) = save.restore_fault() {
        let alert = json!(format!(
            "Your league is saved, but it could not keep a copy to go back to: {e}."
        ));
        data["alerts"].as_array_mut().expect("a list").push(alert);
    }
    data["past"] = json!(save.has_history().map_err(|e| e.to_string())?);
    if let Some(years) = years {
        data["years"] = json!(years);
    }
    save.close().map_err(|e| e.to_string())?;
    Ok(data)
}

fn main() -> ExitCode {
    let args = env::args_os().skip(1).collect::<Vec<_>>();
    let result = match args.as_slice() {
        [cmd, path] if cmd == "browse" => match stats::Browser::open(Path::new(path)) {
            Ok(browser) => {
                let served = serve(json!({}), |line| browser.answer(line));
                return served.map_or(ExitCode::FAILURE, |()| ExitCode::SUCCESS);
            }
            Err(message) => Err(message),
        },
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
                Ok((mut live, opening)) => {
                    let served = serve(opening, |line| live.answer(line));
                    return served.map_or(ExitCode::FAILURE, |()| ExitCode::SUCCESS);
                }
                Err(message) => Err(message),
            }
        }
        [cmd, path, game, writer] if cmd == "manage" => {
            let text = |arg: &std::ffi::OsString| arg.to_string_lossy().into_owned();
            match manage(Path::new(path), &text(game), &text(writer)) {
                Ok((Some(mut live), opening)) => {
                    let served = serve(opening, |line| live.answer(line));
                    return served.map_or(ExitCode::FAILURE, |()| ExitCode::SUCCESS);
                }
                Ok((None, opening)) => Ok(opening),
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
    // A league whose first club plays a game in which a man has the day off.
    let league = (42..142)
        .map(|seed| League::new(seed, 4, 6).unwrap())
        .find(|league| {
            let mut league = league.clone();
            let id = league.teams.iter().map(|t| t.id).min().unwrap();
            league.my_club = Some(id);
            let next = league.next_game_of(id).unwrap();
            next.is_some_and(|next| {
                [next.away, next.home].iter().any(|club| {
                    let today = next.league.orders_today(*club, next.day);
                    let standing = &next.league.lineups[*club as usize];
                    let usual = [standing.order, standing.vs_left];
                    !usual.contains(&today.order) && !usual.contains(&today.vs_left)
                })
            })
        })
        .expect("a league with a man who has the day off");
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
                "id", "name", "bats", "position", "usual", "ab", "h", "hr", "rbi", "avg",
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
        // He is drawn to his own height and weight, and nothing his scouts judge is sent.
        assert_eq!(actor["physique"], league_body(&loaded.people[&player]));
        assert_eq!(actor["family"], loaded.people[&player].player.family);
        let country = loaded.nationality(&loaded.people[&player].player);
        assert_eq!(actor["country"], country.code());
        assert_eq!(*numbers.entry(player).or_insert(number), number);
    }
    assert!(!numbers.is_empty());
    assert_eq!(
        actions.last().unwrap()["pitch"]["after"]["score"],
        json!(result.runs)
    );
    // To watch it again, the men who started come back into the orders, and nobody rests twice.
    let (save, mut again) = Save::open_read_only(&file).unwrap();
    save.restore_played(&mut again).unwrap();
    let score = save.box_score(result.game_id).unwrap();
    save.close().unwrap();
    restore_starters(&mut again, result, &score);
    assert!(!again.days_off);
    let rested = [result.away, result.home].iter().any(|club| {
        let started = again.lineups[*club as usize].order;
        let standing = &loaded.lineups[*club as usize];
        started != standing.order && started != standing.vs_left
    });
    assert!(rested, "this game has no man with a day off");
    for (side, club) in [result.away, result.home].into_iter().enumerate() {
        let lines = &played["box"][side];
        let batters = lines["batters"].as_array().unwrap();
        let facing = loaded.people[&result.starters[1 - side]].player.throws;
        for (slot, player) in loaded
            .orders_today(club, result.day)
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
        assert_eq!(
            recording["kits"][side]["nickname"],
            loaded.teams[club as usize].nickname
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
    assert!(replay(&loaded, id, game.parse().unwrap(), None).is_err());
    std::fs::remove_dir_all(dir).unwrap();
}

/// A finished season: the box score of every day's games, where each club ended, and a copy that
/// goes its own way.
#[cfg(test)]
fn older_days_and_a_copy(file: &Path, view: &Value, finals: &[Value]) {
    assert!(finals.iter().any(|g| g["day"] != view["day"]));
    let before = std::fs::read(file).unwrap();
    for game in finals {
        let sheet = run("box", file, Some(&game["id"].to_string())).unwrap();
        assert_eq!(sheet["id"], game["id"]);
        for (side, runs) in game["runs"].as_array().unwrap().iter().enumerate() {
            let batters = sheet["teams"][side]["batters"].as_array().unwrap();
            let scored: u64 = batters.iter().map(|b| b["r"].as_u64().unwrap()).sum();
            assert_eq!(scored, runs.as_u64().unwrap());
        }
    }
    for wrong in ["1", "x"] {
        assert!(run("box", file, Some(wrong)).is_err());
    }

    let (save, league) = Save::open_read_only(file).unwrap();
    save.close().unwrap();
    let playoffs = league.playoffs.as_ref().unwrap();
    let champion = playoffs.champion.unwrap();
    let final_series = playoffs
        .series
        .iter()
        .rev()
        .find(|s| s.winner() == Some(champion))
        .unwrap();
    let (runner_up, wins, losses) = if final_series.high == champion {
        (final_series.low, final_series.wins[0], final_series.wins[1])
    } else {
        (
            final_series.high,
            final_series.wins[1],
            final_series.wins[0],
        )
    };
    let champ_record = league.records[champion as usize];
    let champ_games = league.records.iter().map(|r| r.w + r.l).sum::<u32>() / 2;
    let clincher_id = *final_series.games.last().unwrap();
    // Before offseason runs, league.history is still empty, yet the Hub view announces
    // the finished season's champion, series, clinching game, History > Champions, and News
    // regardless of which club My club follows.
    assert!(league.history.is_empty());
    let expected_champion = &view["champion"];
    assert_eq!(expected_champion["season"], league.season);
    assert_eq!(expected_champion["clubId"], champion);
    assert_eq!(expected_champion["club"], club_name(&league, champion));
    assert_eq!(expected_champion["w"], champ_record.w);
    assert_eq!(expected_champion["l"], champ_record.l);
    assert_eq!(expected_champion["games"], champ_games);
    assert_eq!(expected_champion["series"]["name"], final_series.name);
    assert_eq!(expected_champion["series"]["runnerUpId"], runner_up);
    assert_eq!(
        expected_champion["series"]["runnerUp"],
        club_name(&league, runner_up)
    );
    assert_eq!(expected_champion["series"]["wins"], wins);
    assert_eq!(expected_champion["series"]["losses"], losses);
    assert_eq!(expected_champion["series"]["bestOf"], final_series.best_of);
    assert_eq!(expected_champion["series"]["game"]["id"], clincher_id);
    assert_eq!(expected_champion["series"]["game"]["day"], league.day);
    let pre_offseason_champions = view["history"]["champions"].as_array().unwrap();
    assert_eq!(pre_offseason_champions.len(), 1);
    assert_eq!(
        pre_offseason_champions[0],
        json!({
            "season": league.season,
            "clubId": champion,
            "club": club_name(&league, champion),
            "games": champ_games,
            "w": champ_record.w,
            "l": champ_record.l
        })
    );
    let champ_news = &view["news"][0];
    assert_eq!(champ_news["kind"], "champion");
    assert_eq!(champ_news["season"], league.season);
    assert_eq!(champ_news["day"], league.day);
    let news_text = champ_news["text"].as_str().unwrap();
    assert!(news_text.contains(&club_name(&league, champion)));
    assert!(news_text.contains(&club_name(&league, runner_up)));
    assert_eq!(champ_news["clubIds"], json!([champion, runner_up]));

    let field = league.playoff_field().concat();
    for team in &league.teams {
        let told = alerts(&league, team.id).pop().unwrap();
        assert_eq!(told.contains("won the championship"), team.id == champion);
        assert_eq!(told.contains("did not reach"), !field.contains(&team.id));
        let club_view = self::view(&league, Some(team.id));
        assert_eq!(&club_view["champion"], expected_champion);
        assert_eq!(
            &club_view["history"]["champions"],
            &view["history"]["champions"]
        );
        assert_eq!(&club_view["news"][0], champ_news);
    }

    let copy = file.with_file_name("a copy.bbl");
    let target = copy.to_str().unwrap();
    run("copy", file, Some(target)).unwrap();
    assert!(run("copy", file, Some(target)).is_err(), "a copy was lost");
    assert_eq!(&run("open", &copy, None).unwrap(), view);
    run("season", &copy, Some("2")).unwrap();
    assert_eq!(std::fs::read(file).unwrap(), before);
}

#[test]
fn a_history_is_made_with_the_league_and_can_start_another() {
    let dir = env::temp_dir().join(format!("three-history-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let file = dir.join("first league.bbl");
    let first = run("create", &file, Some("5 new")).unwrap();
    assert_eq!(first["past"], true);
    let years = first["years"].as_array().unwrap();
    assert_eq!(years.len(), 100);
    let opened = run("open", &file, None).unwrap();
    assert!(opened["past"] == true && opened["years"].is_null());
    // The league is the one that the seed gives without a history.
    let second = dir.join("second.bbl");
    let plain = run("create", &second, Some("5")).unwrap();
    assert_eq!(plain["past"], false);
    assert_eq!(plain["clubs"], first["clubs"]);
    assert_eq!(plain["nextGames"], first["nextGames"]);

    let kept = dir.join("old times.history");
    let path = kept.to_str().unwrap();
    run("keep", &file, Some(path)).unwrap();
    assert!(run("keep", &second, Some(path)).is_err());
    assert!(run("history", &second, Some(file.to_str().unwrap())).is_err());
    let given = run("history", &second, Some(path)).unwrap();
    assert!(given["past"] == true && given["years"] == first["years"]);
    assert!(run("history", &second, Some("new")).is_err());
    let third = dir.join("third.bbl");
    let used = run("create", &third, Some(&format!("6 {path}"))).unwrap();
    assert_eq!(used["years"], first["years"]);

    let past = |file: &Path, page: &str| {
        let ask = json!({ "do": "past", "page": page }).to_string();
        stats::Browser::open(file).unwrap().answer(&ask)
    };
    assert_eq!(
        past(&file, "y1940").unwrap(),
        past(&third, "y1940").unwrap()
    );
    assert!(past(&file, "nothing").unwrap_err().ends_with('.'));
    std::fs::remove_dir_all(dir).unwrap();
}

/// The Hub starts the next season once, and shows how My club's own players changed.
#[test]
fn the_next_season_starts_once_with_a_development_report() {
    let dir = env::temp_dir().join(format!("three-season-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let file = dir.join("winter.bbl");
    Save::create(&file, &League::new(42, 4, 6).unwrap())
        .unwrap()
        .close()
        .unwrap();
    let mut view = run("club", &file, Some("0")).unwrap();
    assert_eq!(view["development"], json!([]));
    assert!(view["champion"].is_null());
    // My club wants the last of the prospects on its scouts' list.
    let look = json!({ "do": "scouting", "season": 1, "level": 0 }).to_string();
    let class = stats::Browser::open(&file).unwrap().answer(&look).unwrap();
    let wanted = class["prospects"].as_array().unwrap().last().unwrap()["id"].clone();
    let switches = [false, false, false, true, false, false, true];
    let orders = json!([[wanted], switches, "Easy"]).to_string();
    let ordered = run("office", &file, Some(&orders)).unwrap();
    assert_eq!(ordered["office"]["board"], json!([wanted]));
    assert_eq!(ordered["office"]["scouting"], "Easy");
    let stranger = json!([[1], switches, null]).to_string();
    assert!(run("office", &file, Some(&stranger)).is_err());
    assert!(
        run("season", &file, Some("2")).is_err(),
        "season 1 is not over"
    );
    let fixtures = view["schedule"].as_array().unwrap().clone();
    let mut finals = Vec::new();
    while view["complete"] == false {
        assert!(view["champion"].is_null());
        view = run("day", &file, Some(&view["nextDay"].to_string())).unwrap();
        finals.extend(view["games"].as_array().unwrap().iter().cloned());
        // The calendar holds every final so far, then the games still to come.
        let calendar = view["schedule"].as_array().unwrap();
        assert_eq!(calendar[..finals.len()], finals[..]);
        for game in &calendar[finals.len()..] {
            assert!(game["runs"].is_null() && game["day"].as_u64() > view["day"].as_u64());
            assert!(fixtures.contains(game));
        }
        let regular = calendar.iter().filter(|g| g["playoff"] == false).count();
        assert_eq!(regular, fixtures.len());
    }
    older_days_and_a_copy(&file, &view, &finals);
    for wrong in ["1", "3", "x"] {
        assert!(run("season", &file, Some(wrong)).is_err());
    }
    let next = run("season", &file, Some("2")).unwrap();
    assert!(
        run("season", &file, Some("2")).is_err(),
        "a second winter ran"
    );
    assert_eq!(run("open", &file, None).unwrap(), next);
    assert_eq!(
        (&next["season"], &next["day"], &next["complete"]),
        (&json!(2), &json!(0), &json!(false))
    );
    assert!(next["champion"].is_null());
    // After the offseason archives Season 1, History > Champions keeps the same single entry
    // and News does not duplicate Season 1's champion item.
    assert_eq!(
        next["history"]["champions"], view["history"]["champions"],
        "season 1 champion matches before and after offseason without duplicating"
    );
    let season_one_champ_news = next["news"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|item| item["kind"] == "champion" && item["season"] == 1)
        .count();
    assert_eq!(season_one_champ_news, 1);
    let report = next["development"].as_array().unwrap();
    let (save, league) = Save::open_read_only(&file).unwrap();
    let mut grew = 0;
    for row in report {
        let id = row["id"].as_u64().unwrap() as u32;
        assert!(league.clubs[0].contains(&id));
        assert_eq!(league.development[&id].team, Some(0));
        assert!((0.0..=1.0).contains(&row["playing"].as_f64().unwrap()));
        assert!(row.as_object().unwrap().keys().all(|k| {
            ["id", "name", "position", "age", "playing", "changes"].contains(&k.as_str())
        }));
        for change in row["changes"].as_array().unwrap() {
            assert_ne!(change["points"].as_i64().unwrap(), 0);
            grew += u32::from(change["points"].as_i64() > Some(0));
        }
    }
    assert!(grew > 0);
    save.close().unwrap();
    // The board was used and is empty again. The other orders stay.
    assert_eq!(next["office"]["board"], json!([]));
    assert_eq!(next["office"]["autoTrades"], false);
    assert_eq!(next["office"]["autoCuts"], true);
    assert_eq!(next["office"]["scouting"], "Easy");
    assert!(
        league
            .people
            .contains_key(&(wanted.as_u64().unwrap() as u32))
    );
    let levels = ["active", "farm"].map(|k| next["roster"][k].as_array().unwrap());
    let mut drafted = levels
        .into_iter()
        .flatten()
        .filter(|p| p["drafted"] == true);
    assert!(drafted.all(|p| p["age"].as_i64() <= Some(23)));
    // A player's card tells of the same winter as the report.
    let browser = stats::Browser::open(&file).unwrap();
    for row in report {
        let ask = json!({ "do": "player", "player": row["id"], "season": 1, "level": 0 });
        let page = browser.answer(&ask.to_string()).unwrap();
        let winters = page["winters"].as_array().unwrap();
        assert_eq!(winters.len(), 1);
        assert_eq!(winters[0]["season"], 2);
        assert_eq!(winters[0]["changes"], row["changes"]);
        assert!(page["scouting"]["skills"].as_object().unwrap().len() >= 6);
    }
    drop(browser);
    // The new season plays.
    let day = next["nextDay"].to_string();
    assert_eq!(run("day", &file, Some(&day)).unwrap()["season"], 2);
    std::fs::remove_dir_all(dir).unwrap();
}

/// My club's manager swaps two fielders, starts a bench player and orders each side on its own.
#[test]
fn an_edited_lineup_is_saved_and_starts_the_next_game() {
    let dir = env::temp_dir().join(format!("three-lineup-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let file = dir.join("league.bbl");
    let league = League::new(42, 4, 6).unwrap();
    Save::create(&file, &league).unwrap().close().unwrap();
    let club = league.teams[0].id;
    let line = &league.lineups[club as usize];
    let mut defense: Vec<u32> = line.field.iter().copied().chain([line.dh]).collect();
    let card =
        |defense: &[u32], right: &[u32], left: &[u32]| json!([defense, right, left]).to_string();
    let same = card(&defense, &line.order, &line.vs_left);
    assert!(run("lineup", &file, Some(&same)).is_err(), "no club yet");
    let view = run("club", &file, Some(&club.to_string())).unwrap();
    let bench = view["lineup"]["bench"].as_array().unwrap();
    assert!(!bench.is_empty());
    for man in bench {
        let id = man["id"].as_u64().unwrap() as u32;
        assert!(league.active[club as usize].contains(&id) && !defense.contains(&id));
        assert!(man["position"].is_null());
        assert_eq!(man["usual"], league.people[&id].player.role.code());
    }
    let new = bench[0]["id"].as_u64().unwrap() as u32;
    let out = defense[3];
    let swap = |ids: &[u32]| -> Vec<u32> {
        ids.iter()
            .map(|&id| if id == out { new } else { id })
            .collect()
    };
    let (mut right, mut left) = (swap(&line.order), swap(&line.vs_left));
    defense[3] = new;
    defense.swap(4, 5);
    right.rotate_left(1);
    left.reverse();

    // A refused lineup leaves the file as it was.
    let before = std::fs::read(&file).unwrap();
    let pitcher = line.rotation[0];
    let stranger = league.lineups[league.teams[1].id as usize].dh;
    let put = |id: u32| -> [Vec<u32>; 3] {
        [&defense, &right, &left]
            .map(|ids| ids.iter().map(|&i| if i == new { id } else { i }).collect())
    };
    for bad in [pitcher, stranger, u32::MAX, defense[0]] {
        let [d, r, l] = put(bad);
        assert!(run("lineup", &file, Some(&card(&d, &r, &l))).is_err());
    }
    assert!(
        run(
            "lineup",
            &file,
            Some(&card(&defense, &right, &line.vs_left))
        )
        .is_err()
    );
    assert!(run("lineup", &file, Some("[]")).is_err());
    assert!(std::fs::read(&file).unwrap() == before);

    let wanted = card(&defense, &right, &left);
    let edited = run("lineup", &file, Some(&wanted)).unwrap();
    assert_eq!(run("open", &file, None).unwrap(), edited);
    let ids = |rows: &Value| -> Vec<u32> {
        let rows = rows.as_array().unwrap().iter();
        rows.map(|p| p["id"].as_u64().unwrap() as u32).collect()
    };
    assert_eq!(ids(&edited["lineup"]["vsRight"]), right);
    assert_eq!(ids(&edited["lineup"]["vsLeft"]), left);
    assert!(ids(&edited["lineup"]["bench"]).contains(&out));
    for man in edited["lineup"]["vsRight"].as_array().unwrap() {
        let place = ["C", "1B", "2B", "3B", "SS", "LF", "CF", "RF", "DH"]
            .iter()
            .position(|p| man["position"] == *p)
            .unwrap();
        assert_eq!(man["id"], defense[place]);
    }

    // The next game starts these nine in the order for the opposing starter's hand.
    let mut view = edited;
    while view["box"].is_null() {
        view = run("day", &file, Some(&view["nextDay"].to_string())).unwrap();
    }
    let (save, league) = Save::open_read_only(&file).unwrap();
    assert!(save.verify().unwrap().faults.is_empty());
    save.close().unwrap();
    let game = todays_game(&league, club).unwrap();
    let side = usize::from(game.home == club);
    let facing = league.people[&game.starters[1 - side]].player.throws;
    let order = if facing == Hand::Left { &left } else { &right };
    let batters = view["box"][side]["batters"].as_array().unwrap();
    for (slot, id) in order.iter().enumerate() {
        assert!(
            batters
                .iter()
                .any(|b| b["id"] == *id && b["slot"] == slot + 1)
        );
    }

    // Editing again after the game changes the next one, never the replay of this one, even
    // from the other club's side.
    let id = game.game_id.to_string();
    let recording = run("replay", &file, Some(&id)).unwrap();
    let edited = run("lineup", &file, Some(&same)).unwrap();
    assert_eq!(ids(&edited["lineup"]["vsRight"]), line.order);
    assert_eq!(edited["box"], view["box"]);
    assert!(run("replay", &file, Some(&id)).unwrap() == recording);

    // A save from before `Save::restore_played` holds only the edited lineup. The first change
    // of the staff keeps that one, and the nine in the box score still win.
    let db = rusqlite::Connection::open(&file).unwrap();
    let kept = db.execute("DELETE FROM meta WHERE key LIKE 'played_%'", []);
    assert_eq!(kept.unwrap(), 1);
    drop(db);
    assert!(run("replay", &file, Some(&id)).unwrap() == recording);
    let mut rotation = ids(&edited["pitching"]["rotation"]);
    rotation.rotate_left(2);
    let pen = edited["pitching"]["bullpen"].as_array().unwrap().iter();
    let pen: Vec<Value> = pen.map(|p| json!([p["id"], p["role"]])).collect();
    run("pitching", &file, Some(&json!([rotation, pen]).to_string())).unwrap();
    assert!(run("replay", &file, Some(&id)).unwrap() == recording);
    let other = if side == 0 { game.home } else { game.away };
    run("club", &file, Some(&other.to_string())).unwrap();
    assert!(run("replay", &file, Some(&id)).unwrap() == recording);

    // A new manager starts with the next game, too.
    let manager = || Save::open_read_only(&file).unwrap().1.managers[other as usize];
    let old = manager();
    let new = Style::ALL.into_iter().find(|s| *s != old).unwrap();
    assert!(run("manager", &file, Some("Nobody")).is_err());
    assert_eq!(manager(), old);
    let changed = run("manager", &file, Some(new.name())).unwrap();
    assert_eq!((manager(), &changed["myClub"]), (new, &json!(other)));
    // The man he replaced has no club now, and can come back by his number.
    let league = Save::open_read_only(&file).unwrap().1;
    let market = front::market(&league, other);
    let free = &market["skippers"][0];
    assert_eq!(market["skippers"].as_array().unwrap().len(), 1);
    assert_eq!(free["style"], old.name());
    assert_eq!(
        market["clubs"][other as usize]["skipper"]["style"],
        new.name()
    );
    let number = free["id"].to_string();
    run("manager", &file, Some(&number)).unwrap();
    assert_eq!(manager(), old);
    assert!(
        run("manager", &file, Some(&number)).is_err(),
        "he has a club"
    );
    assert!(run("replay", &file, Some(&id)).unwrap() == recording);
    std::fs::remove_dir_all(dir).unwrap();
}

/// A winter's changes of managers are in the news with the records they had, but not the one
/// that the owner made himself.
#[test]
fn the_news_says_which_clubs_changed_managers() {
    use bb_league::skipper::Change;
    let mut league = League::new(42, 4, 6).unwrap();
    for (record, (w, l)) in league
        .records
        .iter_mut()
        .zip([(1, 5), (5, 1), (2, 4), (4, 2)])
    {
        (record.w, record.l) = (w, l);
    }
    league.history.push(league.summary());
    league.season += 1;
    league.skippers.men[2].retired = true;
    for club in 0..4 {
        league.skippers.changes.push(Change {
            season: league.season,
            club,
            wins: 0,
            losses: 0,
            old: club.into(),
            new: u32::from(3 - club),
            chosen: club == 3,
        });
    }
    let news = news_items(&league);
    let texts: Vec<_> = news.iter().filter(|x| x["kind"] == "manager").collect();
    assert_eq!(texts.len(), 3);
    let name = |id: usize| league.skippers.men[id].name();
    let club = |id| club_name(&league, id);
    let wanted = [
        format!(
            "the {} dismiss their manager, {} (1\u{2013}5). {}",
            club(0),
            name(0),
            name(3)
        ),
        format!(
            "{} leaves the {} as manager (5\u{2013}1). {}",
            name(1),
            club(1),
            name(2)
        ),
        format!(
            "{} retires as manager of the {} (2\u{2013}4). {}",
            name(2),
            club(2),
            name(1)
        ),
    ];
    for (club, (item, text)) in texts.iter().zip(wanted).enumerate() {
        assert_eq!(
            item["text"],
            format!("Season 1: {text} is the new manager.")
        );
        assert_eq!(item["clubIds"], json!([club]));
    }
}

/// My club's manager sets his staff and moves men between the levels. The next game follows him,
/// and nothing he does after it changes its replay.
#[test]
fn the_pitching_staff_and_call_ups_are_saved_and_play() {
    let dir = env::temp_dir().join(format!("three-pitching-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let file = dir.join("league.bbl");
    let league = League::new(42, 4, 6).unwrap();
    Save::create(&file, &league).unwrap().close().unwrap();
    let club = league.teams[0].id;
    assert!(run("automatic", &file, None).is_err(), "no club yet");
    let view = run("club", &file, Some(&club.to_string())).unwrap();
    let ids = |rows: &Value| -> Vec<u32> {
        let rows = rows.as_array().unwrap().iter();
        rows.map(|p| p["id"].as_u64().unwrap() as u32).collect()
    };
    let staff = |view: &Value| -> (Vec<u32>, Vec<(u32, String)>) {
        let pen = view["pitching"]["bullpen"].as_array().unwrap();
        let roles = pen.iter().map(|p| p["role"].as_str().unwrap().to_string());
        let men = ids(&view["pitching"]["bullpen"]);
        (
            ids(&view["pitching"]["rotation"]),
            men.into_iter().zip(roles).collect(),
        )
    };
    let card = |rotation: &[u32], pen: &[(u32, String)]| json!([rotation, pen]).to_string();
    let next_starter = |view: &Value| -> u32 {
        let rotation = view["pitching"]["rotation"].as_array().unwrap();
        let turn = view["pitching"]["turn"].as_u64().unwrap() as usize;
        let mut turns = (0..rotation.len()).map(|k| &rotation[(turn + k) % rotation.len()]);
        turns.find(|p| p["rested"] == true).unwrap()["id"]
            .as_u64()
            .unwrap() as u32
    };

    // The view: 26 active men and a farm, and every active pitcher once on the staff.
    let (mut rotation, mut pen) = staff(&view);
    let roster = &view["roster"];
    let pitchers = |rows: &Value, yes: bool| -> Vec<u32> {
        let rows = rows.as_array().unwrap().iter();
        rows.filter(|p| p["pitcher"] == yes)
            .map(|p| p["id"].as_u64().unwrap() as u32)
            .collect()
    };
    assert_eq!(ids(&roster["active"]).len(), 26);
    let mut listed: Vec<u32> = rotation
        .iter()
        .chain(pen.iter().map(|p| &p.0))
        .copied()
        .collect();
    let mut active = pitchers(&roster["active"], true);
    listed.sort_unstable();
    active.sort_unstable();
    assert_eq!(listed, active);
    let public = [
        "id",
        "name",
        "usual",
        "pitcher",
        "age",
        "back",
        "rookie",
        "season",
        "overall",
        "potential",
        "drafted",
    ];
    for man in roster["active"]
        .as_array()
        .unwrap()
        .iter()
        .chain(roster["farm"].as_array().unwrap())
    {
        assert!(
            man.as_object()
                .unwrap()
                .keys()
                .all(|k| public.contains(&k.as_str()))
        );
        assert!(man["season"].is_null() && man["back"].is_null());
    }

    // A reliever opens the season, and the man he replaces closes.
    let old_closer = pen.iter().position(|p| p.1 == "Closer").unwrap();
    let new_starter = pen.iter().rposition(|p| p.1 == "Middle").unwrap();
    pen[old_closer].1 = "Long".into();
    pen[new_starter].1 = "Closer".into();
    std::mem::swap(&mut rotation[0], &mut pen[new_starter].0);
    rotation.swap(1, 2);

    // A refused staff leaves the file as it was.
    let before = std::fs::read(&file).unwrap();
    let stranger = league.lineups[league.teams[1].id as usize].rotation[0];
    let farmhand = pitchers(&roster["farm"], true)[0];
    let hitter = pitchers(&roster["active"], false)[0];
    for bad in [stranger, farmhand, hitter, rotation[1], pen[0].0, u32::MAX] {
        let mut wrong = rotation.clone();
        wrong[0] = bad;
        assert!(run("pitching", &file, Some(&card(&wrong, &pen))).is_err());
    }
    for (k, role) in [
        (old_closer, "Closer"),
        (new_starter, "Middle"),
        (0, "Spare"),
    ] {
        let mut wrong = pen.clone();
        wrong[k].1 = role.into();
        assert!(run("pitching", &file, Some(&card(&rotation, &wrong))).is_err());
    }
    assert!(run("pitching", &file, Some(&card(&rotation, &pen[1..]))).is_err());
    assert!(run("pitching", &file, Some("[]")).is_err());
    assert!(std::fs::read(&file).unwrap() == before);

    let edited = run("pitching", &file, Some(&card(&rotation, &pen))).unwrap();
    assert_eq!(run("open", &file, None).unwrap(), edited);
    let sorted = |mut pen: Vec<(u32, String)>| {
        pen.sort();
        pen
    };
    let (got, got_pen) = staff(&edited);
    assert_eq!(
        (got, sorted(got_pen)),
        (rotation.clone(), sorted(pen.clone()))
    );
    assert_eq!(edited["lineup"], view["lineup"]);

    // A farm pitcher comes up for the closer and takes his job. Nothing else moves.
    let closer = pen[new_starter].0;
    let up = card_of(farmhand, closer);
    let moved = run("move", &file, Some(&up)).unwrap();
    pen[new_starter].0 = farmhand;
    let (got, got_pen) = staff(&moved);
    assert_eq!(
        (got, sorted(got_pen)),
        (rotation.clone(), sorted(pen.clone()))
    );
    assert_eq!(moved["lineup"], view["lineup"]);
    let sent = moved["roster"]["farm"].as_array().unwrap();
    let sent = sent.iter().find(|p| p["id"] == closer).unwrap();
    assert_eq!(sent["back"], league.day + 11);
    // He may not come straight back, and a move needs one man from each level.
    for bad in [
        card_of(closer, farmhand),
        up,
        card_of(stranger, rotation[0]),
        "[1]".into(),
    ] {
        assert!(run("move", &file, Some(&bad)).is_err());
    }

    // The next game follows the manager, and the club's day is rebuilt from what played.
    let mut view = moved;
    let mut starter = 0;
    while view["box"].is_null() {
        starter = next_starter(&view);
        view = run("day", &file, Some(&view["nextDay"].to_string())).unwrap();
    }
    assert_eq!(starter, rotation[0]);
    let (save, league) = Save::open_read_only(&file).unwrap();
    assert!(save.verify().unwrap().faults.is_empty());
    save.close().unwrap();
    let game = todays_game(&league, club).unwrap();
    let side = usize::from(game.home == club);
    assert_eq!(game.starters[side], starter);
    assert_eq!(view["box"][side]["pitchers"][0]["id"], starter);
    let row = &view["pitching"]["rotation"][0];
    assert!(
        row["rested"] == false && row["season"]["gs"] == 1 && row["yesterday"].as_u64() > Some(0)
    );
    assert_eq!(view["pitching"]["turn"], 1);

    // Every kind of change after the game, for men who played in it.
    let id = game.game_id.to_string();
    let recording = run("replay", &file, Some(&id)).unwrap();
    let replays = |what: &str| {
        let again = run("replay", &file, Some(&id)).unwrap();
        assert!(again == recording, "the replay changed after {what}");
    };
    rotation.rotate_left(2);
    run("pitching", &file, Some(&card(&rotation, &pen))).unwrap();
    replays("a new rotation");
    let farm_hitter = pitchers(&view["roster"]["farm"], false)[0];
    let leadoff = view["lineup"]["vsRight"][0]["id"].as_u64().unwrap() as u32;
    let swapped = run("move", &file, Some(&card_of(farm_hitter, leadoff))).unwrap();
    assert_eq!(swapped["lineup"]["vsRight"][0]["id"], farm_hitter);
    replays("a call-up in the lineup");
    let farm_pitcher = pitchers(&swapped["roster"]["farm"], true);
    let up = farm_pitcher.iter().find(|id| **id != closer).unwrap();
    run("move", &file, Some(&card_of(*up, starter))).unwrap();
    replays("the starter went to the farm");
    let auto = run("automatic", &file, None).unwrap();
    assert_eq!(run("automatic", &file, None).unwrap(), auto);
    replays("the automatic orders");
    let other = if side == 0 { game.home } else { game.away };
    run("club", &file, Some(&other.to_string())).unwrap();
    replays("the other club was chosen");
    let (save, _) = Save::open_read_only(&file).unwrap();
    assert!(save.verify().unwrap().faults.is_empty());
    save.close().unwrap();
    std::fs::remove_dir_all(dir).unwrap();
}

#[cfg(test)]
fn card_of(up: u32, down: u32) -> String {
    json!([up, down]).to_string()
}

/// A replay and a practice game give every player's season as it stood before that game.
/// The season tables of a recording hold the season as it was before the game: each man's
/// counts, and club totals that are the sum of its men.
#[cfg(test)]
fn check_season_stats(
    recording: &Value,
    before: &std::collections::BTreeMap<u32, bb_league::season::BatStat>,
) {
    let teams = recording["seasonStats"]["teams"].as_array().unwrap();
    assert_eq!(teams.len(), 2);
    for (team, side) in teams.iter().zip(["away", "home"]) {
        assert_eq!(team["club"], recording[side]);
        assert_eq!(
            team["batting"]["g"],
            team["w"].as_u64().unwrap() + team["l"].as_u64().unwrap()
        );
        assert_eq!(team["batting"]["r"], team["rs"]);
        assert_eq!(team["pitching"]["r"], team["ra"]);
        for man in team["batters"].as_array().unwrap() {
            let line = &before[&(man["id"].as_u64().unwrap() as u32)];
            assert_eq!(
                [&man["ab"], &man["h"], &man["hr"], &man["rbi"], &man["r"]],
                [line.ab, line.h, line.hr, line.rbi, line.runs]
            );
            assert!(man["name"].as_str().is_some_and(|n| !n.is_empty()));
            // A pinch runner or late fielder is listed too, with no average yet.
            assert_eq!(man["ops"].is_number(), man["pa"] != 0);
        }
        for (table, total, keys) in [
            ("batters", "batting", ["r", "h", "sb", "rbi"]),
            ("pitchers", "pitching", ["outs", "h", "r", "k"]),
        ] {
            for key in keys {
                let men = team[table].as_array().unwrap().iter();
                let sum: u64 = men.map(|m| m[key].as_u64().unwrap()).sum();
                assert_eq!(team[total][key], sum, "{table} {key}");
            }
        }
    }
}

#[test]
fn games_carry_the_season_batting_from_before_them() {
    let dir = env::temp_dir().join(format!("three-batting-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let file = dir.join("league.bbl");
    let league = League::new(42, 4, 6).unwrap();
    Save::create(&file, &league).unwrap().close().unwrap();
    let [club, other] = [0, 1].map(|k| league.teams[k].id);
    run("club", &file, Some(&club.to_string())).unwrap();
    let mut before = league.stats.bat.clone();
    let mut known = 0;
    for _ in 0..3 {
        let (save, league) = Save::open_read_only(&file).unwrap();
        save.close().unwrap();
        run("day", &file, Some(&league.next_day().to_string())).unwrap();
        let (save, league) = Save::open_read_only(&file).unwrap();
        save.close().unwrap();
        let after = league.stats.bat.clone();
        let check = |recording: &Value, season: &std::collections::BTreeMap<u32, _>| {
            let batting = recording["batting"].as_object().unwrap();
            for (id, line) in batting {
                let bat: &bb_league::season::BatStat = &season[&id.parse().unwrap()];
                assert_eq!(
                    *line,
                    json!([bat.h, bat.ab, bat.hr, bat.rbi]),
                    "player {id}"
                );
            }
            check_season_stats(recording, season);
            // Only a regular-season game adds to the totals.
            assert_eq!(recording["inSeason"], recording["practice"] != true);
            // The hitter on every pitch who had batted this season is there.
            for play in recording["plays"].as_array().unwrap() {
                let mut actors = play["actors"].as_array().unwrap().iter();
                let Some(hitter) =
                    actors.find(|a| a["id"] == play["batter"] && a["fielding"] == false)
                else {
                    continue;
                };
                let id = hitter["playerId"].as_u64().unwrap() as u32;
                let batted = season
                    .get(&id)
                    .is_some_and(|b| [b.h, b.ab, b.hr, b.rbi] != [0; 4]);
                assert_eq!(batting.contains_key(&id.to_string()), batted);
            }
            batting.len()
        };
        if let Some(game) = todays_game(&league, club) {
            let recording = run("replay", &file, Some(&game.game_id.to_string())).unwrap();
            known += check(&recording, &before);
        }
        let (_, opening) = practice(&file, &other.to_string(), "home", "5").unwrap();
        assert!(check(&opening["recording"], &after) > 0);
        before = after;
    }
    assert!(known > 0, "no replay after the first day");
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
        let league = Save::open_read_only(&file).unwrap().1;
        // Everyone is drawn to his own height and weight, a new pitcher too.
        let dressed = |play: &Value| {
            let actors = play["actors"].as_array().unwrap();
            assert!(!actors.is_empty());
            for actor in actors {
                let id = actor["playerId"].as_u64().unwrap() as u32;
                assert_eq!(actor["physique"], league_body(&league.people[&id]));
                assert_eq!(actor["family"], league.people[&id].player.family);
                let country = league.nationality(&league.people[&id].player);
                assert_eq!(actor["country"], country.code());
            }
        };
        dressed(&last);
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
                        dressed(&last);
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
            dressed(&last);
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
    // (One game that the computer manages, then the manager's own games, at least four and
    // on until both stops have been seen.)
    for game in 0..40 {
        if game > 4 && late > 0 && tired > 0 {
            break;
        }
        let (seed, until) = match game {
            0 => (5, "end"),
            n => (n + 4, "off"),
        };
        let (mut live, _) = practice(&file, &other, "home", &seed.to_string()).unwrap();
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
    assert!(late > 0 && tired > 0, "{late} late, {tired} tired");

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

    // A reliever warms up, a coach visits the mound, and the ready man comes in.
    let (mut live, opening) = practice(&file, &other, "home", "8").unwrap();
    let mut state = opening["state"].clone();
    let man = state["pen"][0]["id"].clone();
    let (mut visited, mut entered) = (false, false);
    let mut told = false;
    let (mut warming, mut ready) = (0, 0);
    while state["over"] == false && !(visited && entered && warming > 0 && ready > 0) {
        // He sees which hands the other club has throwing, and no names.
        for (key, seen) in [("warming", &mut warming), ("ready", &mut ready)] {
            let hands = state["theirPen"][key].as_array().unwrap();
            assert!(hands.iter().all(|h| h == "L" || h == "R"));
            *seen += hands.len();
        }
        let at = state["at"].clone();
        let mut order = |fields: Value| {
            let mut order = json!({"at": at});
            order
                .as_object_mut()
                .unwrap()
                .extend(fields.as_object().unwrap().clone());
            live.answer(&order.to_string())
        };
        if !told {
            let warm = json!({"do": "warm", "player": man});
            let after = order(warm.clone()).unwrap()["state"].clone();
            assert_eq!(after["pen"][0]["throwing"], true);
            let after = order(json!({"do": "sit", "player": man})).unwrap()["state"].clone();
            assert_eq!(after["pen"][0]["throwing"], false);
            order(warm).unwrap();
            told = true;
        }
        if !visited {
            let visit = order(json!({"do": "visit"}));
            if state["noVisit"].is_null() {
                let after = visit.unwrap()["state"].clone();
                assert_eq!(after["visits"].as_u64().unwrap() + 1, state["visits"]);
                assert!(!after["noVisit"].is_null());
                visited = true;
            } else {
                assert_eq!(visit.unwrap_err(), state["noVisit"].as_str().unwrap());
            }
        }
        if !entered
            && state["pen"][0]["wait"] == 0
            && state["fielding"] == true
            && state["stays"].is_null()
        {
            let after = order(json!({"do": "pitcher", "player": man})).unwrap()["state"].clone();
            assert_eq!(after["pitcher"]["condition"], state["pen"][0]["condition"]);
            entered = true;
        }
        state = order(json!({"do": "next"})).unwrap()["state"].clone();
    }
    assert!(visited && entered && warming > 0 && ready > 0);

    // Every word he can tell his players comes back as what they do now, and each is refused
    // for the side it is not for. So is each throw to a base that cannot be made.
    let (mut live, opening) = practice(&file, &other, "home", "7").unwrap();
    let mut state = opening["state"].clone();
    let (mut told, mut refused) = (std::collections::HashSet::new(), 0);
    let mut thrown = [0, 0];
    while state["over"] == false && !(told.len() == TACTICS.len() && thrown[0] > 0 && thrown[1] > 0)
    {
        let at = state["at"].clone();
        let fielding = state["fielding"] == true;
        for (about, word, _) in TACTICS {
            let order = json!({"do": "tactic", "at": at, "about": about, "tell": word});
            let answer = live.answer(&order.to_string());
            if about == "running" || (about == "batting") != fielding {
                let now = &answer.unwrap()["state"]["tactics"];
                assert_eq!(now[about], word);
                assert_eq!(now.as_object().unwrap().len(), 5);
                told.insert((about, word));
            } else {
                assert!(answer.is_err());
                refused += 1;
            }
        }
        for tell in [("batting", "deep"), ("moon", "in")] {
            let order = json!({"do": "tactic", "at": at, "about": tell.0, "tell": tell.1});
            assert!(live.answer(&order.to_string()).is_err());
        }
        // Leave no order behind that could keep a runner from reaching base.
        for about in ["pitching", "batting"] {
            let order = json!({"do": "tactic", "at": at, "about": about, "tell": "normal"});
            let _ = live.answer(&order.to_string());
        }
        let mut threw = false;
        for throw in state["throws"].as_array().unwrap() {
            let order = json!({"do": "throw", "at": at, "base": throw["base"]});
            let answer = live.answer(&order.to_string());
            if throw["no"].is_null() {
                assert_eq!(answer.unwrap()["state"]["throwTo"], throw["base"]);
                threw = true;
            } else {
                assert_eq!(answer.unwrap_err(), throw["no"].as_str().unwrap());
            }
            thrown[usize::from(threw)] += 1;
        }
        let next = json!({"do": "next", "at": at}).to_string();
        let after = live.answer(&next).unwrap();
        let call = &after["play"]["pitch"]["call"];
        assert!(!threw || call == "Pickoff", "{call}");
        state = after["state"].clone();
        assert_eq!(state["throwTo"], 0);
    }
    assert!(told.len() == TACTICS.len() && refused > 0 && thrown[0] > 0 && thrown[1] > 0);
    assert_eq!(std::fs::read(&file).unwrap(), before);
    std::fs::remove_dir_all(dir).unwrap();
}

/// The viewer asks for a live game one pitch at a time, repeats a request when an answer is lost
/// and takes pitches back. None of that may change the game: every pitch, the box score after it
/// and the final log are those of the same game played straight through without graphics.
#[test]
fn a_live_game_is_the_same_game_as_one_without_graphics() {
    let dir = env::temp_dir().join(format!("three-live-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let file = dir.join("league.bbl");
    let mut league = League::new(42, 4, 6).unwrap();
    // After a day, so that pitchers carry their work into the game.
    let mut save = Save::create(&file, &league).unwrap();
    assert!(save.advance_day(&mut league, 2).unwrap());
    save.close().unwrap();
    let [club, other] = [league.teams[0].id, league.teams[1].id];
    run("club", &file, Some(&club.to_string())).unwrap();
    let check = |seed: &str, place: &str, managed: bool| {
        let (mut live, opening) = practice(&file, &other.to_string(), place, seed).unwrap();
        let mut state = opening["before"].clone();
        let mut plays = vec![opening["recording"]["plays"][0].clone()];
        let ask = |live: &mut Live, order: &Value| live.answer(&order.to_string());
        // The orders that count, with the number of plays before each.
        let mut orders: Vec<(u64, u32)> = Vec::new();
        let (mut repeats, mut taken_back) = (0, 0);
        loop {
            // The newest pitch is computed, and nobody has seen it.
            let at = state["at"].as_u64().unwrap();
            let next = json!({"do": "next", "at": at});
            let relieve = managed && state["fielding"] == true && state["stays"].is_null();
            let mut order = if !managed {
                json!({"do": "auto", "until": "end"})
            } else if relieve && orders.len() < 3 {
                let id = state["pen"][0]["id"].as_u64().unwrap();
                orders.push((at, id as u32));
                json!({"do": "pitcher", "player": id})
            } else {
                json!({"do": "sign", "sign": state["sign"]})
            };
            if at % 3 == 0 || order["do"] == "pitcher" {
                order["at"] = json!(at);
                order["takeBack"] = json!(true);
                let answer = ask(&mut live, &order).unwrap();
                assert_eq!(answer["state"]["at"], at);
                assert_eq!(ask(&mut live, &order).unwrap(), answer, "a repeat");
                let look = json!({"do": "look", "at": at + 1});
                assert_eq!(ask(&mut live, &look).unwrap(), answer, "a lost answer");
                let again = ask(&mut live, &next).unwrap();
                *plays.last_mut().unwrap() = again["play"].clone();
                taken_back += 1;
            }
            let shown = json!({"play": plays.last().unwrap(), "state": live.state()});
            assert_eq!(ask(&mut live, &next).unwrap(), shown, "a repeat");
            assert!(at == 0 || ask(&mut live, &json!({"do": "next", "at": at - 1})).is_err());
            repeats += 1;
            state = shown["state"].clone();
            if state["over"] == true {
                break;
            }
            let step = ask(&mut live, &json!({"do": "next", "at": at + 1})).unwrap();
            plays.push(step["play"].clone());
        }
        assert!(repeats == plays.len() && taken_back > plays.len() / 4);
        assert_eq!(orders.len(), if managed { 3 } else { 0 });

        let side = usize::from(place == "home");
        let clubs = if side == 1 {
            [other, club]
        } else {
            [club, other]
        };
        let mut plain = league
            .practice_game(clubs[0], clubs[1], seed.parse().unwrap(), false)
            .unwrap();
        if managed {
            plain.person_manages(side);
        }
        for (at, play) in plays.iter().enumerate() {
            for (_, player) in orders.iter().filter(|(before, _)| *before == at as u64) {
                plain.order_pitcher(side, *player).unwrap();
            }
            // The computer can walk the batter before this pitch.
            plain.managers_call();
            let pitch = &play["pitch"];
            assert_eq!(pitch["before"], export::inning::snapshot(&plain.st));
            let fielding = 1 - plain.st.half.batting();
            assert!(plain.step_action().is_some(), "a pitch too many");
            assert_eq!(pitch["pitcher"], plain.mound_view(fielding).name);
            assert_eq!(pitch["after"]["score"], json!(plain.st.score()));
            let score = bb_stats::box_score(&plain.log_through(u32::MAX)).unwrap();
            assert_eq!(pitch["box"]["teams"], export::inning::box_teams(&score));
        }
        assert!(plain.finished() && plain.step_action().is_none());
        let (shown, plain) = (live.game.finish(), plain.finish());
        assert!(plain.viz.is_empty() && !shown.viz.is_empty());
        assert_eq!(shown.linescore, plain.linescore);
        assert_eq!(shown.log, plain.log);
        assert_eq!(shown.digest, plain.digest);
    };
    let check = &check;
    std::thread::scope(|games| {
        games.spawn(|| check("5", "home", false));
        games.spawn(|| check("6", "away", false));
        games.spawn(|| check("7", "home", true));
    });
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn news_transactions_and_history_export_public_scoped_fields() {
    use bb_league::{
        honors::{Alumnus, Award, HallMember, SeasonLine},
        offseason::{Level as ClubLevel, Office, SeasonSummary},
        role::Role,
        season::{BatStat, ClubRecord, FieldStat, PitchStat},
        trade::{Offer, TradeRecord},
    };

    let only_keys = |value: &Value, allowed: &[&str]| {
        let obj = value.as_object().expect("JSON object");
        assert!(
            obj.keys().all(|k| allowed.contains(&k.as_str())),
            "unexpected keys in {value}: allowed {allowed:?}"
        );
    };

    // Opening day exposes empty lists and the scaled Hall of Fame bar.
    let mut league = League::new(42, 4, 6).unwrap();
    let opening = view(&league, None);
    assert_eq!(opening["news"].as_array().unwrap().len(), 0);
    assert_eq!(opening["transactions"].as_array().unwrap().len(), 0);
    assert_eq!(opening["history"]["champions"].as_array().unwrap().len(), 0);
    assert_eq!(opening["history"]["awards"].as_array().unwrap().len(), 0);
    assert_eq!(opening["history"]["records"].as_array().unwrap().len(), 0);
    assert_eq!(opening["history"]["leaders"].as_array().unwrap().len(), 0);
    assert_eq!(
        opening["history"]["hallOfFame"].as_array().unwrap().len(),
        0
    );
    assert_eq!(
        opening["history"]["hallBar"].as_f64().unwrap(),
        league.hall_bar() as f64 / 10.0
    );

    // Put clubs in distinct leagues and divisions (including a shared division name)
    // to exercise club, division, and league scope metadata.
    league.teams[0].league = 0;
    league.teams[0].division = 0;
    league.teams[1].league = 1;
    league.teams[1].division = 0;
    league.teams[2].league = 0;
    league.teams[2].division = 1;
    league.season = 2;
    league.day = 4;

    let p0 = league.clubs[0][0];
    let p1 = league.clubs[1][0];
    let p2 = league.clubs[2][0];
    let p3 = league.clubs[0][1];
    league.trades.push(TradeRecord {
        day: 0,
        offer: Offer {
            a: 0,
            b: 2,
            a_gives: vec![p3],
            b_gives: vec![p2],
            ..Offer::default()
        },
        cut: Vec::new(),
        signed: Vec::new(),
    });
    league.trades.push(TradeRecord {
        day: 4,
        offer: Offer {
            a: 0,
            b: 1,
            a_gives: vec![p0],
            b_gives: vec![p1],
            ..Offer::default()
        },
        cut: vec![(0, p3)],
        signed: vec![(1, p2)],
    });

    league.history.push(SeasonSummary {
        season: 1,
        champion: Some(2),
        records: vec![
            ClubRecord {
                w: 3,
                l: 3,
                rs: 20,
                ra: 21,
                home_w: 2,
                home_l: 1,
            },
            ClubRecord {
                w: 2,
                l: 4,
                rs: 18,
                ra: 22,
                home_w: 1,
                home_l: 2,
            },
            ClubRecord {
                w: 5,
                l: 1,
                rs: 30,
                ra: 15,
                home_w: 3,
                home_l: 0,
            },
            ClubRecord {
                w: 2,
                l: 4,
                rs: 17,
                ra: 27,
                home_w: 1,
                home_l: 2,
            },
        ],
        games: 6,
        runs_per_team_game: 4.5,
        k_pct: 20.0,
        bb_pct: 8.0,
        hr_per_team_game: 1.0,
        level: ClubLevel::default(),
    });

    let hall_id = 999_001;
    league.alumni.insert(
        hall_id,
        Alumnus {
            name: "Legend Retired".to_string(),
            role: Role::SS,
            last_season: 1,
            birth_year: Some(-25),
        },
    );
    league.career.insert(
        hall_id,
        vec![SeasonLine {
            season: 1,
            team: 1,
            bat: BatStat {
                g: 6,
                pa: 24,
                ab: 20,
                h: 9,
                hr: 3,
                rbi: 8,
                ..Default::default()
            },
            pit: PitchStat::default(),
            field: FieldStat::default(),
            score: 250,
        }],
    );
    league.hall.push(HallMember {
        player: hall_id,
        inducted: 1,
        seasons: 1,
        score: 250,
    });
    league.awards.push(Award {
        season: 1,
        league: 1,
        kind: AwardKind::GoldGlove,
        role: Role::SP,
        player: p1,
        team: 1,
        score: 12,
    });
    league.awards.push(Award {
        season: 1,
        league: 0,
        kind: AwardKind::Mvp,
        role: Role::SS,
        player: p2,
        team: 2,
        score: 34,
    });

    // Both of club 0's trades are fresh. Club 3 made none. A week later nobody hears of them.
    let deadline = league.trade_cfg.deadline(league.schedule.days);
    let about = |league: &League, club, word: &str| {
        let list = alerts(league, club);
        list.iter().filter(|text| text.contains(word)).count()
    };
    assert_eq!(
        [0, 1, 2, 3].map(|c| about(&league, c, "traded")),
        [2, 1, 1, 0]
    );
    let told = &alerts(&league, 1)[0];
    let (gave, got) = (league.name_of(p1), league.name_of(p0));
    assert!(
        told.contains(&format!("traded {gave} to the")) && told.contains(&format!("for {got}."))
    );
    let mut later = league.clone();
    later.schedule.days = 185;
    later.day = 12;
    assert!(alerts(&later, 0).is_empty());
    let last = later.trade_cfg.deadline(185);
    for (day, shown) in [(last - 8, 0), (last - 7, 1), (last, 1), (last + 1, 0)] {
        later.day = day;
        assert_eq!(about(&later, 0, "deadline"), shown, "day {day}");
    }
    assert_eq!(
        about(&league, 0, "deadline"),
        usize::from(league.day <= deadline)
    );

    let data = view(&league, Some(0));
    let news = data["news"].as_array().unwrap();
    assert_eq!(news.len(), 6);
    for item in news {
        only_keys(
            item,
            &[
                "stamp",
                "kind",
                "season",
                "day",
                "text",
                "clubIds",
                "divisions",
                "leagues",
            ],
        );
    }
    // Latest trade comes first and keeps both leagues/divisions distinct.
    assert_eq!(news[0]["kind"], "trade");
    assert_eq!(news[0]["day"], 4);
    assert_eq!(news[0]["clubIds"], json!([0, 1]));
    assert_eq!(
        news[0]["divisions"],
        json!(["Liberty League · East", "Frontier League · East"])
    );
    assert_eq!(
        news[0]["leagues"],
        json!(["Liberty League", "Frontier League"])
    );
    assert_eq!(news[1]["day"], 0);
    assert!(news[1]["text"].as_str().unwrap().contains("preseason"));
    assert_eq!(news[2]["kind"], "champion");
    assert_eq!(news[2]["clubIds"], json!([2]));
    assert_eq!(news[3]["kind"], "award");
    assert_eq!(news[3]["clubIds"], json!([2]));
    assert_eq!(news[4]["kind"], "award");
    assert_eq!(news[4]["clubIds"], json!([1]));
    assert_eq!(news[5]["kind"], "hall");
    assert_eq!(news[5]["clubIds"], json!([1]));
    assert!(news[5]["text"].as_str().unwrap().contains("1 season."));

    let txns = data["transactions"].as_array().unwrap();
    assert_eq!(txns.len(), 2);
    for tx in txns {
        only_keys(
            tx,
            &[
                "season",
                "day",
                "afterSeason",
                "clubA",
                "clubB",
                "clubAName",
                "clubBName",
                "aGives",
                "bGives",
                "cut",
                "signed",
            ],
        );
        for side in ["aGives", "bGives"] {
            for p in tx[side].as_array().unwrap() {
                only_keys(p, &["id", "name"]);
            }
        }
        for key in ["cut", "signed"] {
            for m in tx[key].as_array().unwrap() {
                only_keys(m, &["club", "clubName", "id", "name"]);
            }
        }
    }
    assert_eq!(txns[0]["cut"].as_array().unwrap().len(), 1);
    assert_eq!(txns[0]["signed"].as_array().unwrap().len(), 1);

    // The call-ups, the newest first, and the assistant's own as an alert for his manager.
    let (up, down) = (league.farm_players(0)[0], league.active[0][0]);
    let old = Move {
        day: 1,
        club: 1,
        up: p1,
        down: p2,
    };
    league.moves = vec![
        old,
        Move {
            day: 5,
            club: 0,
            up,
            down,
        },
    ];
    let quiet = view(&league, Some(0));
    assert!(!quiet["alerts"].to_string().contains("called up"));
    let auto_moves = true;
    let plan = Office {
        auto_moves,
        ..Default::default()
    };
    league.offices.insert(0, plan);
    let shown = view(&league, Some(0));
    assert!(
        shown["alerts"]
            .to_string()
            .contains("Day 5: your club called up")
    );
    assert!(
        !view(&league, Some(1))["alerts"]
            .to_string()
            .contains("called up")
    );
    let rows = shown["callUps"].as_array().unwrap();
    assert_eq!((rows.len(), &rows[0]["day"]), (2, &json!(5)));
    assert_eq!(
        (&rows[0]["up"]["id"], &rows[0]["down"]["id"]),
        (&json!(up), &json!(down))
    );
    for row in rows {
        only_keys(row, &["season", "day", "club", "clubName", "up", "down"]);
        only_keys(&row["up"], &["id", "name"]);
        only_keys(&row["down"], &["id", "name"]);
    }

    // The signings and releases, the newest first.
    let (club, player) = (0, league.clubs[0][0]);
    let (signed, released) = (Kind::Signed, Kind::Released);
    let mut signing = Entry::leaves(6, club, player, signed, 150);
    signing.years = 1;
    league.ledger = vec![signing, Entry::leaves(6, club, player, released, 80)];
    let shown = view(&league, Some(0));
    let rows = shown["contractMoves"].as_array().unwrap();
    let texts = |key: &str| -> Vec<&str> { rows.iter().filter_map(|x| x[key].as_str()).collect() };
    assert_eq!(texts("kind"), ["released", "signed"]);
    assert_eq!(
        texts("terms"),
        ["$0.8M stays on the cap", "$1.5M for one season"]
    );
    for row in rows {
        only_keys(
            row,
            &[
                "season", "day", "club", "clubName", "player", "kind", "terms",
            ],
        );
        only_keys(&row["player"], &["id", "name"]);
        assert_eq!(
            (&row["day"], &row["player"]["id"]),
            (&json!(6), &json!(player))
        );
    }

    let champions = data["history"]["champions"].as_array().unwrap();
    assert_eq!(champions.len(), 1);
    only_keys(
        &champions[0],
        &["season", "clubId", "club", "games", "w", "l"],
    );
    assert_eq!(champions[0]["w"], 5);
    assert_eq!(champions[0]["l"], 1);

    let awards = data["history"]["awards"].as_array().unwrap();
    assert_eq!(awards.len(), 2);
    for a in awards {
        only_keys(
            a,
            &[
                "season",
                "league",
                "leagueIndex",
                "kind",
                "title",
                "position",
                "playerId",
                "player",
                "clubId",
                "club",
                "score",
            ],
        );
    }
    assert_eq!(awards[0]["kind"], "mvp");
    assert_eq!(awards[0]["score"], 3.4);
    assert_eq!(awards[1]["kind"], "goldGlove");
    assert_eq!(awards[1]["position"], "P");

    let records = data["history"]["records"].as_array().unwrap();
    assert!(!records.is_empty());
    for r in records {
        only_keys(
            r,
            &["title", "scope", "player", "season", "value", "digits"],
        );
    }

    let hall = data["history"]["hallOfFame"].as_array().unwrap();
    assert_eq!(hall.len(), 1);
    only_keys(
        &hall[0],
        &[
            "playerId",
            "player",
            "position",
            "inducted",
            "seasons",
            "score",
            "lastClubId",
            "lastClub",
        ],
    );
    assert_eq!(hall[0]["position"], "SS");
    assert_eq!(hall[0]["lastClubId"], 1);
    assert_eq!(hall[0]["score"], 25.0);

    // Real simulated game logs populate public regular-season leaders.
    let mut live = League::new(7, 4, 6).unwrap();
    assert!(live.play_day(1).unwrap());
    let live_view = view(&live, None);
    let leaders = live_view["history"]["leaders"].as_array().unwrap();
    assert!(!leaders.is_empty());
    for row in leaders {
        only_keys(
            row,
            &[
                "key", "title", "season", "playerId", "player", "team", "value", "digits",
            ],
        );
        assert!(row["value"].as_f64().is_some_and(f64::is_finite));
    }
}

/// A new league on the morning of My club's first game: its folder, the save, the view, the game
/// and its day.
#[cfg(test)]
fn before_my_game(name: &str) -> (PathBuf, PathBuf, Value, String, String) {
    let dir = env::temp_dir().join(format!("three-{name}-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let file = dir.join("league.bbl");
    let league = League::new(42, 4, 6).unwrap();
    Save::create(&file, &league).unwrap().close().unwrap();
    let club = league.teams[0].id;
    let mut view = run("club", &file, Some(&club.to_string())).unwrap();
    loop {
        assert!(view["live"].is_null());
        let day = view["nextDay"].to_string();
        let games = view["nextGames"].as_array().unwrap();
        let mine = |g: &&Value| g["home"] == club || g["away"] == club;
        if let Some(game) = games.iter().find(mine).map(|g| g["id"].to_string()) {
            return (dir, file, view, game, day);
        }
        view = run("day", &file, Some(&day)).unwrap();
    }
}

#[cfg(test)]
fn copy_of(file: &Path, name: &str) -> PathBuf {
    let to = file.with_file_name(name);
    run("copy", file, Some(to.to_str().unwrap())).unwrap();
    to
}

/// The digests of a save without faults.
#[cfg(test)]
fn sound(file: &Path) -> ([u8; 32], [u8; 32]) {
    let (save, league) = Save::open(file).unwrap();
    assert_eq!(save.verify().unwrap().faults, Vec::<String>::new());
    (save.state_digest().unwrap(), league.digest().into())
}

#[test]
fn a_late_take_back_cannot_reorder_saved_decisions() {
    let (dir, file, _, game, _) = before_my_game("decisions");
    let (live, _) = manage(&file, &game, "0").unwrap();
    let mut live = live.unwrap();
    while live.state()["fielding"] == true {
        live.answer(&json!({"do":"next", "at":live.played}).to_string())
            .unwrap();
    }
    let at = live.played;
    let decision = |at, about, tell, early| {
        json!({"do":"tactic", "at":at, "about":about, "tell":tell, "takeBack":early}).to_string()
    };
    live.answer(&decision(at, "running", "careful", false))
        .unwrap();
    assert!(
        live.answer(&decision(at - 1, "batting", "take", true))
            .is_err()
    );
    live.answer(&decision(at, "batting", "take", false))
        .unwrap();
    let expected = live.state();
    drop(live);
    let (again, opening) = manage(&file, &game, "1").unwrap();
    assert_eq!(opening["state"], expected);
    assert!(again.is_some());
    drop(again);
    std::fs::remove_dir_all(dir).unwrap();
}

/// A league game that a person manages counts, and he can stop at any pitch and go on later
/// (league-spec §9.7, §9.8 item 2).
#[test]
fn a_managed_league_game_goes_on_after_a_stop_and_counts() {
    let (dir, file, start, game, day) = before_my_game("managed");
    let [plain, whole] = ["plain.bbl", "whole.bbl"].map(|name| copy_of(&file, name));
    let plain_view = run("day", &plain, Some(&day)).unwrap();

    // Manage the game, and close the program after the actions of `stops`. Bring in three
    // pitchers, take back a pitch now and then, and give a sign.
    let play = |file: &Path, stops: &[u64]| {
        let (live, mut opening) = manage(file, &game, "0").unwrap();
        let mut live = live.unwrap();
        let mut plays = opening["recording"]["plays"].as_array().unwrap().clone();
        assert_eq!((plays.len(), &opening["earlier"]), (1, &json!([])));
        let mut states = vec![opening["before"].take(), opening["state"].take()];
        let (mut changes, mut windows, mut taken) = (Vec::new(), 0, 0);
        let mut to_stop = std::collections::BTreeSet::from_iter(stops);
        while states.last().unwrap()["over"] == false {
            let state = states.last().unwrap();
            let at = state["at"].as_u64().unwrap();
            // Once: a pitch that he takes back brings the game to the same point again.
            if to_stop.remove(&at) {
                drop(live);
                let waiting = &run("open", file, None).unwrap()["live"];
                assert_eq!(
                    (&waiting["over"], &waiting["changed"]),
                    (&json!(false), &json!(false))
                );
                assert_eq!(
                    waiting["score"],
                    plays.last().unwrap()["pitch"]["after"]["score"]
                );
                windows += 1;
                let (again, opening) = manage(file, &game, &windows.to_string()).unwrap();
                live = again.unwrap();
                assert_eq!(
                    opening["recording"]["plays"],
                    json!(plays),
                    "the same pitches"
                );
                let mut kept = opening["earlier"].as_array().unwrap().clone();
                kept.extend([opening["before"].clone(), opening["state"].clone()]);
                assert_eq!(kept, states, "he knows what he knew");
            }
            let state = states.last().unwrap();
            let order =
                if state["fielding"] == true && state["stays"].is_null() && changes.len() < 3 {
                    changes.push(at);
                    Some(json!({"do": "pitcher", "at": at, "player": state["pen"][0]["id"]}))
                } else if at >= 7 + 40 * taken {
                    taken += 1;
                    Some(json!({"do": "sign", "at": at - 1, "sign": "hold", "takeBack": true}))
                } else {
                    None
                };
            if let Some(order) = order {
                let answer = live.answer(&order.to_string()).unwrap();
                if order["takeBack"] == true {
                    states.pop();
                    plays.pop();
                }
                *states.last_mut().unwrap() = answer["state"].clone();
            }
            let at = states.last().unwrap()["at"].clone();
            let mut step = live
                .answer(&json!({"do": "next", "at": at}).to_string())
                .unwrap();
            plays.push(step["play"].take());
            states.push(step["state"].take());
        }
        assert_eq!((changes.len(), windows), (3, stops.len()));
        assert!(taken > 0);
        (plays, changes)
    };
    let (straight, changes) = play(&whole, &[]);
    // Stop between two pitches to one batter, right after a new pitcher's first pitch, at the
    // start of the sixth inning and before the last pitch.
    let first = |event: &dyn Fn(&Value) -> bool| {
        let found = straight
            .iter()
            .skip(1)
            .position(|p| event(&p["pitch"]["before"]));
        found.unwrap() as u64 + 1
    };
    let stops = std::collections::BTreeSet::from([
        first(&|before| before["balls"] != 0 || before["strikes"] != 0),
        changes[0] + 1,
        first(&|before| before["inning"] == 6),
        straight.len() as u64 - 1,
    ]);
    let (plays, _) = play(&file, &Vec::from_iter(stops));
    assert_eq!(plays, straight);

    // The game is over and waits. The league allows nothing else until its day is done.
    let view = run("open", &file, None).unwrap();
    assert_eq!(
        (&view["live"]["over"], view["live"]["game"].to_string()),
        (&json!(true), game.clone())
    );
    let busy = SaveError::GameInProgress.to_string();
    let (_, league) = Save::open_read_only(&file).unwrap();
    let club = start["myClub"].as_u64().unwrap() as usize;
    let style = Style::ALL.into_iter().find(|s| *s != league.managers[club]);
    let ids = |row: &Value| Vec::from_iter(row.as_array().unwrap().iter().map(|p| p["id"].clone()));
    let mut rotation = ids(&view["pitching"]["rotation"]);
    rotation.rotate_left(2);
    let pen = view["pitching"]["bullpen"].as_array().unwrap().iter();
    let pen = Vec::from_iter(pen.map(|p| json!([p["id"], p["role"]])));
    for (command, arg) in [
        ("day", &day),
        ("pitching", &json!([rotation, pen]).to_string()),
        ("manager", &style.unwrap().name().to_string()),
        ("club", &league.teams[club + 1].id.to_string()),
    ] {
        let refused = run(command, &file, Some(arg)).err();
        assert_eq!(refused.as_ref(), Some(&busy), "{command}");
    }
    let done = run("finish", &file, Some(&game)).unwrap();
    assert!(done["live"].is_null());
    assert!(
        run("finish", &file, Some(&game)).is_err(),
        "a repeat plays no second day"
    );
    let score = |view: &Value| {
        let games = view["games"].as_array().unwrap().iter();
        games
            .map(|g| (g["id"].to_string(), g["runs"].clone()))
            .collect::<BTreeMap<_, _>>()
    };
    let (managed, computer) = (score(&done), score(&plain_view));
    assert_eq!(
        managed[&game],
        plays.last().unwrap()["pitch"]["after"]["score"]
    );
    assert!(managed.keys().eq(computer.keys()) && managed.len() > 1);
    for (id, runs) in &managed {
        assert!(
            *id == game || *runs == computer[id],
            "the other games are the same"
        );
    }
    assert_eq!(done["box"], plays.last().unwrap()["pitch"]["box"]["teams"]);
    run("finish", &whole, Some(&game)).unwrap();
    assert_eq!(sound(&file), sound(&whole), "stops change nothing");
    let replayed = run("replay", &file, Some(&game)).unwrap();
    assert_eq!(replayed["plays"], json!(plays));

    std::fs::remove_dir_all(dir).unwrap();
}

/// One window has the game, the league stays open to the Hub, and a game that cannot go on
/// leaves the day as it was.
#[test]
fn a_managed_league_game_belongs_to_the_newest_window_and_can_be_forgotten() {
    let (dir, file, _, game, day) = before_my_game("windows");
    let plain = copy_of(&file, "plain.bbl");
    let plain_view = run("day", &plain, Some(&day)).unwrap();

    // The newest window has the game. The older one can play no more of it.
    let (old, _) = manage(&file, &game, "old").unwrap();
    let (new, _) = manage(&file, &game, "new").unwrap();
    let next = r#"{"do":"next","at":1}"#;
    let mut old = old.unwrap();
    // The Hub reads the league while the game is open.
    assert_eq!(
        run("open", &file, None).unwrap()["live"]["over"],
        json!(false)
    );
    assert!(old.answer(next).unwrap_err().contains("another window"));
    assert!(old.answer(next).unwrap_err().contains("another window"));
    new.unwrap().answer(next).unwrap();
    drop(old);

    // A build that plays another game with the same orders says so, and changes nothing.
    let (save, _) = Save::open(&file).unwrap();
    let kept = save.live_game().unwrap().unwrap();
    assert_eq!(kept.played, 2);
    let strange = LiveGame {
        digest: [7; 32],
        ..kept.clone()
    };
    save.begin_game(&strange, "strange").unwrap();
    save.close().unwrap();
    let (none, opening) = manage(&file, &game, "later").unwrap();
    assert!(none.is_none() && opening == json!({"changed": true}));
    let view = run("finish", &file, Some(&game)).unwrap();
    assert_eq!(
        (&view["live"]["changed"], &view["day"]),
        (&json!(true), &json!(day.parse::<u16>().unwrap() - 1))
    );

    // The computer can finish it from where it stands.
    let (save, _) = Save::open(&file).unwrap();
    save.begin_game(&kept, "back").unwrap();
    let finished = dir.join("finished.bbl");
    save.copy_to(&finished).unwrap();
    save.close().unwrap();
    run("finish", &finished, Some(&game)).unwrap();
    let replayed = run("replay", &finished, Some(&game)).unwrap();
    assert!(replayed["plays"].as_array().unwrap().len() > 100);
    sound(&finished);

    // Without the game, the day is the one it was.
    assert!(run("abandon", &file, Some("1")).is_err());
    assert!(run("abandon", &file, Some(&game)).unwrap()["live"].is_null());
    assert_eq!(
        run("day", &file, Some(&day)).unwrap()["games"],
        plain_view["games"]
    );
    assert_eq!(sound(&file), sound(&plain));
    std::fs::remove_dir_all(dir).unwrap();
}

/// A playoff game that a person manages counts in its series.
#[test]
fn a_managed_playoff_game_counts_in_its_series() {
    let (dir, file, mut view, ..) = before_my_game("playoffs");
    while view["nextGames"][0]["playoff"] != true {
        view = run("day", &file, Some(&view["nextDay"].to_string())).unwrap();
    }
    let next = &view["nextGames"][0];
    let id = next["id"].to_string();
    run("club", &file, Some(&next["home"].to_string())).unwrap();
    let (live, opening) = manage(&file, &id, "playoffs").unwrap();
    assert!(live.is_some());
    assert_eq!(opening["recording"]["inSeason"], false);
    run("finish", &file, Some(&id)).unwrap();
    run("replay", &file, Some(&id)).unwrap();
    sound(&file);
    std::fs::remove_dir_all(dir).unwrap();
}
