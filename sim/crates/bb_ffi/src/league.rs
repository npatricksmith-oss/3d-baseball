//! League snapshots and spectator API. Build an allow-list of public fields, never serialize a Person.
//! The client gets one versioned document and can fetch individual boxes from the same
//! read transaction without retaining all game logs in memory.
use bb_league::{
    attr::Attr,
    lineup::Lineup,
    player::TeamId,
    save::Save,
    season::{League, Stats},
    teams::{DIVISION_NAMES, LEAGUE_NAMES},
};
use serde_json::{Value, json};
use std::{
    ffi::{CStr, c_char},
    panic::{AssertUnwindSafe, catch_unwind},
    path::Path,
    ptr,
};

use crate::league_stats;

mod office;
pub use office::*;

pub struct BbLeague {
    save: Save,
    league: League,
    viewer: TeamId,
    path: std::path::PathBuf,
    writable: bool,
    watch: Option<crate::BbGame>,
}

/// Add the basic lines to the engine's period. Both views use the same
/// qualification thresholds, based on the clubs this player appeared for.
fn stats(s: &Stats, id: u32, mut lines: Value) -> Value {
    if let Some(b) = s.bat.get(&id) {
        lines["bat"] = json!({"G":b.g,"PA":b.pa,"AB":b.ab,"H":b.h,"2B":b.doubles,"3B":b.triples,
            "HR":b.hr,"R":b.runs,"RBI":b.rbi,"BB":b.bb,"K":b.k,"HBP":b.hbp,"SF":b.sf,
            "AVG":b.avg(),"OBP":b.obp(),"SLG":b.slg(),"OPS":b.ops(),"qualified":lines["batAdv"]["qualified"].as_bool().unwrap_or(false)});
    }
    if let Some(p) = s.pit.get(&id) {
        let mut line = json!({"G":p.g,"W":p.w,"L":p.l,"IP":p.innings(),"BF":p.bf,"H":p.h,
            "R":p.runs,"BB":p.bb,"K":p.k,"HR":p.hr,"HBP":p.hbp,"P":p.pitches,
            "qualified":lines["pitAdv"]["qualified"].as_bool().unwrap_or(false)});
        // A reliever can allow runs without recording an out.
        let pit = bb_stats::line::PitLine { outs: p.outs, r: p.runs, ..Default::default() };
        league_stats::put(line.as_object_mut().unwrap(), "RA9", bb_stats::rates::ra9(&pit));
        lines["pit"] = line;
    }
    if let Some(f) = s.field.get(&id) {
        lines["field"] = json!({"G":f.g,"BIP":f.chances,"PLAYS":f.plays});
    }
    lines
}

fn lineup_slot(line: &Lineup, id: u32) -> String {
    if let Some(i) = line.order.iter().position(|&p| p == id) {
        let pos = line
            .field
            .iter()
            .position(|&p| p == id)
            .map_or("DH", |k| ["C", "1B", "2B", "3B", "SS", "LF", "CF", "RF"][k]);
        format!("{}   {pos}", i + 1)
    } else if let Some(i) = line.rotation.iter().position(|&p| p == id) {
        format!("SP {}", i + 1)
    } else {
        "Bench".into()
    }
}

fn players(l: &League, viewer: TeamId, books: &[Option<league_stats::PeriodBook<'_>>; 3]) -> Vec<Value> {
    let lens = l.lens().with_fog();
    let mut result = Vec::new();
    for (i, ids) in l.clubs.iter().chain([&l.free_agents]).enumerate() {
        let fa = i == l.clubs.len();
        for &id in ids {
            let p = lens.player(id);
            let active = !fa && l.active[i].contains(&id);
            let slot = if fa {
                "FA".into()
            } else {
                lineup_slot(
                    if active {
                        &l.lineups[i]
                    } else {
                        &l.farm.lineups[i]
                    },
                    id,
                )
            };
            let grades: Vec<_> = Attr::ALL.into_iter().filter(|a|a.applies(p.role)).map(|a| {
                json!({"name":a.name(),"now":lens.reading(viewer,id,a).show(),"peak":lens.potential(viewer,id,a).show()})
            }).collect();
            let deal = l.books.contracts.get(&id);
            let [season_adv, farm_adv, post_adv] = league_stats::player_periods(books, id);
            let hands = format!(
                "{}/{}",
                &format!("{:?}", p.bats)[..1],
                &format!("{:?}", p.throws)[..1]
            );
            result.push(json!({
                "id":id,"team":if fa {-1} else {i as i32},"active":active,"slot":slot,
                "name":p.full_name(),"role":p.role.code(),"pitcher":p.role.is_pitcher(),"age":p.age(l.season),
                "hands":hands,"traits":p.traits.names().join(", "),
                "grades":grades,"salary":deal.map_or(0,|c|c.salary),"first":deal.map_or(0,|c|c.first),
                "last":deal.map_or(0,|c|c.last()),"rookie":deal.is_some_and(|c|c.rookie),
                "unclocked":deal.is_some_and(|c|c.unclocked()),"ask":l.books.asks.get(&id).copied().unwrap_or_default(),
                "season":stats(&l.stats,id,season_adv),"farm":stats(&l.farm.stats,id,farm_adv),
                "post":stats(&l.post,id,post_adv)
            }));
        }
    }
    result
}

fn schedule(l: &League) -> Vec<Value> {
    let mut rows = Vec::new();
    for g in l.games.iter().chain(&l.farm.games) {
        rows.push(json!({"id":g.game_id,"day":g.day,"home":g.home,"away":g.away,"final":true,
            "homeRuns":g.runs[1],"awayRuns":g.runs[0],"innings":g.innings,"post":g.playoff,
            "farm":bb_league::schedule::is_farm(g.game_id),"starters":g.starters.map(|id|l.name_of(id))}));
    }
    for (farm, schedule) in [(false, &l.schedule), (true, &l.farm.schedule)] {
        for g in schedule.games.iter().filter(|g| g.day > l.day) {
            rows.push(
                json!({"id":g.game_id,"day":g.day,"home":g.home,"away":g.away,"final":false,
                "farm":farm,"post":false}),
            );
        }
    }
    for (home, away) in l.next_playoff_games() {
        rows.push(json!({"id":0,"day":l.next_day(),"home":home,"away":away,"final":false,"farm":false,"post":true}));
    }
    rows.sort_by_key(|g| g["day"].as_u64());
    rows
}

fn snapshot(l: &League, viewer: TeamId) -> Value {
    let mut teams = vec![Value::Null; l.teams.len()];
    let books = league_stats::books(l);
    for (lg, dv, order) in l.standings() {
        let division = if l.games_each == 162 && l.teams.len() == 30 {
            format!(
                "{}   /   {}",
                LEAGUE_NAMES[lg as usize], DIVISION_NAMES[dv as usize]
            )
        } else {
            "League".into()
        };
        let lead = l.records[order[0] as usize];
        for (rank, t) in order.into_iter().enumerate() {
            let i = t as usize;
            let team = &l.teams[i];
            let r = l.records[i];
            let payroll = l.books.payroll(t, &l.clubs[i], l.season);
            let kit = team.uniform();
            teams[i] = json!({"id":t,"name":team.name(),"abbr":team.abbr,"city":team.city,"nickname":team.nickname,
                "uniform":{"primary":kit.primary,"accent":kit.accent,"home":kit.home,"cut":kit.cut},
                "division":division,"rank":rank+1,"wins":r.w,"losses":r.l,"pct":r.pct(),"rs":r.rs,"ra":r.ra,
                "gb":((lead.w+r.l) as f64 - (lead.l+r.w) as f64)/2.0,
                "home":format!("{}-{}",r.home_w,r.home_l),"road":format!("{}-{}",r.w-r.home_w,r.l-r.home_l),
                "payroll":payroll,"room":i64::from(l.money.cap)-i64::from(payroll),
                "dead":l.books.dead.get(&(t,l.season)).copied().unwrap_or_default(),
                "starter":l.name_of(l.lineups[i].starter(l.turn[i] as usize)),
                "farmWins":l.farm.records[i].w,"farmLosses":l.farm.records[i].l,
                "mode":l.gms[i].mode.name(),"news":l.news(Some(t)),
                "stats":league_stats::team_periods(&books,t)});
        }
    }
    let awards: Vec<_> = l
        .awards
        .iter()
        .map(|a| {
            json!({"season":a.season,"title":a.title(),
        "name":l.name_of(a.player),"team":a.team,"score":a.score as f64/10.0})
        })
        .collect();
    let history: Vec<_> = l.history.iter().map(|h|json!({"season":h.season,"games":h.games,
        "champion":h.champion.map_or_else(||"None".into(),|t|l.teams[t as usize].name()),"runs":h.runs_per_team_game})).collect();
    let records: Vec<_> = l
        .records()
        .iter()
        .map(|r| {
            json!({"season":r.season.unwrap_or_default(),"name":r.name,
        "title":r.title,"value":format!("{:.*}",r.digits,r.value)})
        })
        .collect();
    let hall: Vec<_> = l
        .hall
        .iter()
        .map(|h| {
            json!({"season":h.inducted,"name":l.name_of(h.player),
        "seasons":h.seasons,"score":h.score as f64/10.0})
        })
        .collect();
    let phase = if l.season_over() {
        "Season complete"
    } else if l.regular_season_over() {
        "Postseason"
    } else {
        "Regular season"
    };
    json!({"schema":1,"viewer":viewer,"season":l.season,"day":l.day,"phase":phase,"days":l.schedule.days,
        "cap":l.money.cap,"teams":teams,"players":players(l,viewer,&books),"games":schedule(l),
        "awards":awards,"history":history,"records":records,"hall":hall,"news":l.news(None),
        "champion":l.playoffs.as_ref().and_then(|p|p.champion).map_or_else(String::new,|t|l.teams[t as usize].name())})
}

fn box_view(b: &bb_stats::BoxScore) -> Value {
    let sides = [0, 1].map(|i| {
        let hitters: Vec<_> = b.batting[i]
            .iter()
            .map(|p| {
                json!({"name":p.name,"pos":p.position_code(),
            "AB":p.ab,"R":p.runs,"H":p.h,"RBI":p.rbi,"HR":p.hr,"BB":p.bb,"K":p.k})
            })
            .collect();
        let pitchers: Vec<_> = b.pitching[i]
            .iter()
            .map(|p| json!({"name":p.name,"pitches":p.pitches}))
            .collect();
        json!({"bat":hitters,"pit":pitchers,"line":b.linescore[i],"hits":b.teams[i].h,
            "runs":b.teams[i].runs,"lob":b.teams[i].left_on_base})
    });
    let weather = b.weather.map(|w| json!({
        "windMph":w.wind_mph, "windTowardDeg":w.toward_deg, "temperatureF":w.temp_f,
        "humidityPct":w.humidity_pct, "elevationFt":w.elevation_ft, "rain":w.rain,
        "airDensityKgM3":w.density_mg_m3 as f64 / 1e6
    }));
    let mut view = json!({"schema":1,"sides":sides,"weather":weather});
    if let Some(index) = b.weather.and_then(|w| w.park_index) {
        view["park"] = json!({"index": index, "name": bb_game::park::get(index).name});
    }
    view
}

// Panic containment for malformed save data; no Rust unwinding across the C boundary.
unsafe fn query<T: Default>(
    out: *mut *mut u8,
    len: *mut usize,
    read: impl FnOnce() -> Result<(T, Value), String>,
) -> T {
    if out.is_null() || len.is_null() {
        return T::default();
    }
    let (status, doc) = catch_unwind(AssertUnwindSafe(read))
        .unwrap_or_else(|_| Err("Could not decode the league save".into()))
        .unwrap_or_else(|e| (T::default(), json!({"error":e})));
    let bytes = doc.to_string().into_bytes().into_boxed_slice();
    unsafe {
        *len = bytes.len();
        *out = Box::into_raw(bytes).cast();
    }
    status
}

/// # Safety
/// Pass a NUL-terminated UTF-8 path and two writable outputs. See bb_ffi.h for ownership.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bb_league_open(
    path: *const c_char,
    viewer: u16,
    out: *mut *mut u8,
    len: *mut usize,
) -> *mut BbLeague {
    if path.is_null() {
        return ptr::null_mut();
    }
    let path = unsafe { CStr::from_ptr(path) };
    let read = || office::open(path, viewer, false);
    unsafe { query(out, len, read) }
}

/// # Safety
/// Use a live, exclusively accessed handle and writable outputs.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bb_league_box(
    handle: *mut BbLeague,
    game: u32,
    out: *mut *mut u8,
    len: *mut usize,
) -> i32 {
    let Some(handle) = (unsafe { handle.as_mut() }) else {
        return 0;
    };
    let read = || {
        handle
            .save
            .box_score(game)
            .map(|b| (1, box_view(&b)))
            .map_err(|e| e.to_string())
    };
    unsafe { query(out, len, read) }
}

/// One player's statistics page: his seasons, his career and the splits of this season (the
/// engine's `stat_player`). Returns 1 and the page, or 0 and `{"error":..}`.
///
/// # Safety
/// Use a live, exclusively accessed handle and writable outputs.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bb_league_player(
    handle: *mut BbLeague,
    player: u32,
    out: *mut *mut u8,
    len: *mut usize,
) -> i32 {
    let Some(handle) = (unsafe { handle.as_mut() }) else {
        return 0;
    };
    let read = || {
        if !handle.league.clubs.iter().chain([&handle.league.free_agents]).any(|ids| ids.contains(&player))
            && !handle.league.people.contains_key(&player)
            && !handle.league.alumni.contains_key(&player)
        {
            return Err(format!("No player {player} in this league"));
        }
        Ok((1, league_stats::player_page(&handle.league, player)))
    };
    unsafe { query(out, len, read) }
}

/// # Safety
/// Pass NULL or an open handle once, after all reads finish.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bb_league_close(handle: *mut BbLeague) {
    if !handle.is_null() {
        drop(unsafe { Box::from_raw(handle) });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{ffi::CString, fs};

    unsafe fn take(bytes: *mut u8, n: usize) -> Value {
        let doc = serde_json::from_slice(unsafe { std::slice::from_raw_parts(bytes, n) }).unwrap();
        unsafe { crate::bb_blob_free(bytes, n) };
        doc
    }

    #[test]
    fn spectator_reads_a_committed_day_and_box_then_releases_the_file() {
        let file = std::env::temp_dir().join(format!("bb-ffi-{}.bbl", std::process::id()));
        let path = CString::new(file.to_str().unwrap()).unwrap();
        let mut l = League::new(6, 2, 3).unwrap();
        let mut db = Save::create(&file, &l).unwrap();
        assert!(db.advance_day(&mut l, 1).unwrap());
        db.close().unwrap();
        let before = fs::read(&file).unwrap();
        let (mut bytes, mut n) = (ptr::null_mut(), 0);
        unsafe {
            let handle = bb_league_open(path.as_ptr(), 1, &mut bytes, &mut n);
            let doc = take(bytes, n);
            assert!(!handle.is_null(), "{doc}");
            assert_eq!(doc["day"], 1);
            for team in &l.teams {
                let kit = team.uniform();
                let got = &doc["teams"][team.id as usize]["uniform"];
                assert_eq!(got["primary"], kit.primary);
                assert_eq!(got["accent"], kit.accent);
                assert_eq!(got["home"], kit.home);
                assert_eq!(got["cut"], kit.cut);
            }
            assert_eq!(doc["teams"][0]["wins"], l.records[0].w);
            assert_eq!(
                doc["teams"][0]["room"],
                l.money.cap - l.books.payroll(0, &l.clubs[0], 1)
            );
            let roster: Vec<_> = doc["players"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|p| p["team"] == 0)
                .collect();
            assert_eq!(roster.len(), 46);
            assert_eq!(roster.iter().filter(|p| p["active"] == true).count(), 26);
            let lens = l.lens();
            for p in roster {
                let id = p["id"].as_u64().unwrap() as u32;
                assert_eq!(p["salary"], l.books.contracts[&id].salary);
                for g in p["grades"].as_array().unwrap() {
                    let a = Attr::ALL
                        .into_iter()
                        .find(|a| a.name() == g["name"])
                        .unwrap();
                    assert_eq!(g["now"], lens.reading(1, id, a).show());
                    assert_eq!(g["peak"], lens.potential(1, id, a).show());
                }
                if let Some(b) = l.stats.bat.get(&id) {
                    assert_eq!(p["season"]["bat"]["H"], b.h);
                }
            }
            let g = l.games[0];
            let games = doc["games"].as_array().unwrap();
            assert!(
                games
                    .iter()
                    .any(|x| x["id"] == g.game_id && x["homeRuns"] == g.runs[1])
            );
            assert!(games.iter().any(|x| x["final"] == false));
            assert_eq!(bb_league_box(handle, g.game_id, &mut bytes, &mut n), 1);
            let b = take(bytes, n);
            let w = g.weather.unwrap();
            assert_eq!(b["park"]["index"], g.home);
            assert_eq!(b["park"]["name"], bb_game::park::get(g.home).name);
            assert_eq!(b["weather"]["windMph"], w.wind_mph);
            assert_eq!(b["weather"]["temperatureF"], w.temp_f);
            assert_eq!(b["weather"]["rain"], w.rain);
            for (side, runs) in g.runs.into_iter().enumerate() {
                assert_eq!(b["sides"][side]["runs"], runs);
                // The nine who started, and any who came in after them (pinch hitters, runners
                // and defensive replacements are lines of their own); the runs are theirs.
                let bat = b["sides"][side]["bat"].as_array().unwrap();
                assert!(bat.len() >= 9);
                assert_eq!(bat.iter().map(|p| p["R"].as_u64().unwrap()).sum::<u64>(), runs as u64);
                assert!(!b["sides"][side]["pit"].as_array().unwrap().is_empty());
            }
            assert_eq!(bb_league_box(handle, 0, &mut bytes, &mut n), 0);
            assert!(take(bytes, n)["error"].is_string());
            bb_league_close(handle);
            assert!(bb_league_open(path.as_ptr(), 2, &mut bytes, &mut n).is_null());
            assert!(take(bytes, n)["error"].is_string());
        }
        assert_eq!(fs::read(&file).unwrap(), before);
        Save::open(&file).unwrap().0.close().unwrap();
        fs::remove_file(file).unwrap();
    }

    #[test]
    fn pitching_rates_with_no_outs_or_no_earned_runs() {
        use bb_league::statbook::Book;
        use bb_stats::line::PitLine;

        let mut basic = Stats::default();
        let mut book = Book::default();
        for (outs, runs) in [(0, 0), (0, 1), (1, 0)] {
            basic.pit.insert(1, bb_league::season::PitchStat {
                bf: 1, outs, runs, ..Default::default()
            });
            book.pit.insert((1, 0), PitLine {
                bf: 1, outs, r: runs, er: runs, ..Default::default()
            });
            let c = book.constants();
            let adv = league_stats::pit_adv(&book, 1, &c, 1.0).unwrap();
            let period = stats(&basic, 1, json!({"pitAdv": adv}));
            assert_eq!(period["pit"].get("RA9"), adv.get("ERA"));
            assert_eq!(period["pit"]["qualified"], false);
            assert!(adv["WAR"].as_f64().unwrap().is_finite());
            if outs > 0 {
                assert_eq!(adv["ERA"], 0.0);
                assert_eq!(adv["ERA+"], "inf");
            } else if runs > 0 {
                assert_eq!(adv["ERA"], "inf");
                assert_eq!(adv["ERA+"], 0.0);
                assert_eq!(adv["WAR"], -1.0 / c.rpw);
            } else {
                assert!(adv.get("ERA").is_none() && adv.get("ERA+").is_none());
            }
        }
    }

    /// The stats engine's numbers on the screens are the engine's own: each player's OPS+, ERA+
    /// and WAR in the snapshot equal `statbook`'s; a club's WAR is the sum of its players'; a
    /// player's page has his seasons, his career and splits that add up to his total.
    #[test]
    fn the_screens_show_the_stats_engines_numbers() {
        use bb_league::statbook::{Level, bat_value, pit_value};
        use std::collections::BTreeSet;
        let file = std::env::temp_dir().join(format!("bb-ffi-stats-{}.bbl", std::process::id()));
        let path = CString::new(file.to_str().unwrap()).unwrap();
        let mut l = League::new(6, 2, 4).unwrap();
        let mut db = Save::create(&file, &l).unwrap();
        for _ in 0..4 {
            assert!(db.advance_day(&mut l, 2).unwrap());
        }
        db.close().unwrap();
        let book = l.stat_book(l.season, Level::Big).unwrap();
        let c = book.constants();
        let (mut bytes, mut n) = (ptr::null_mut(), 0);
        unsafe {
            let handle = bb_league_open(path.as_ptr(), 1, &mut bytes, &mut n);
            let doc = take(bytes, n);
            assert!(!handle.is_null(), "{doc}");
            let (mut batters, mut pitchers, mut war_sum) = (BTreeSet::new(), BTreeSet::new(), 0.0);
            let mut one_batter = None;
            for p in doc["players"].as_array().unwrap() {
                let id = p["id"].as_u64().unwrap() as u32;
                let adv = &p["season"];
                let b = book.player_bat(id);
                match adv.get("batAdv") {
                    Some(a) => {
                        assert!(batters.insert(id));
                        assert!(b.pa > 0);
                        for (shown, key) in [("OPS+", "ops+"), ("wRC+", "wrc+"), ("WAR", "war")] {
                            let want = bat_value(key, &b, &book.player_fld(id), &c);
                            assert!((a[shown].as_f64().unwrap() - want).abs() < 1e-9, "{shown} of {id}");
                        }
                        assert_eq!(a["PA"], b.pa);
                        war_sum += a["WAR"].as_f64().unwrap();
                        one_batter.get_or_insert(id);
                    }
                    None => assert_eq!(b.pa, 0, "a hitter without advanced numbers: {id}"),
                }
                let pl = book.player_pit(id);
                match adv.get("pitAdv") {
                    Some(a) => {
                        assert!(pitchers.insert(id));
                        assert_eq!(a["IP"], rates_text(pl.outs));
                        for (shown, key) in [("ERA", "era"), ("ERA+", "era+"), ("FIP", "fip"), ("WAR", "pwar")] {
                            let want = pit_value(key, &pl, &c);
                            match &a[shown] {
                                Value::String(s) => assert!(s == "inf" && want == f64::INFINITY),
                                Value::Number(x) => assert!((x.as_f64().unwrap() - want).abs() < 1e-9, "{shown} of {id}"),
                                other => assert!(want.is_nan(), "{shown} {other} of {id}"),
                            }
                        }
                        war_sum += a["WAR"].as_f64().unwrap();
                    }
                    None => assert_eq!(pl.bf, 0),
                }
            }
            // Substitutions vary with the play. Check everyone with a plate appearance or batter faced.
            assert_eq!(batters, book.bat.iter().filter(|(_, b)| b.pa > 0).map(|(&(id, _), _)| id).collect());
            assert_eq!(pitchers, book.pit.iter().filter(|(_, p)| p.bf > 0).map(|(&(id, _), _)| id).collect());
            // Each club's WAR is its hitters' and pitchers' added up; the clubs add up to the players.
            let clubs: f64 = doc["teams"]
                .as_array()
                .unwrap()
                .iter()
                .map(|t| {
                    let s = &t["stats"]["season"];
                    assert_eq!(s["G"], book.team_games[&(t["id"].as_u64().unwrap() as u16)]);
                    let (b, p) = (s["bWAR"].as_f64().unwrap(), s["pWAR"].as_f64().unwrap());
                    assert!((s["WAR"].as_f64().unwrap() - (b + p)).abs() < 1e-9);
                    let team = t["id"].as_u64().unwrap() as u16;
                    let ops = bat_value("ops+", &book.team_bat(team), &[], &c);
                    let era = pit_value("era+", &book.team_pit(team), &c);
                    assert!((s["OPS+"].as_f64().unwrap() - ops).abs() < 1e-9);
                    if era.is_infinite() {
                        assert_eq!(s["ERA+"], "inf");
                    } else {
                        assert!((s["ERA+"].as_f64().unwrap() - era).abs() < 1e-9);
                    }
                    s["WAR"].as_f64().unwrap()
                })
                .sum();
            assert!((clubs - war_sum).abs() < 1e-6, "clubs {clubs} players {war_sum}");
            // A club's runs scored in the table are the scorer's.
            assert_eq!(doc["teams"][0]["stats"]["season"]["R"], book.team_bat(0).r);
            // The card's page.
            let id = one_batter.unwrap();
            assert_eq!(bb_league_player(handle, id, &mut bytes, &mut n), 1);
            let page = take(bytes, n);
            assert_eq!(page["id"], id);
            let want = l.stat_player(id);
            let rows = page["rows"].as_array().unwrap();
            assert!((rows[0]["bat"]["OPS+"].as_f64().unwrap() - want.rows[0].adjusted.ops_plus).abs() < 1e-9);
            assert!((rows[0]["bat"]["WAR"].as_f64().unwrap() - want.rows[0].war.war).abs() < 1e-9);
            assert_eq!(page["career"][0]["bat"]["PA"], want.career[0].bat.pa);
            let splits = page["splits"].as_array().unwrap();
            let pa = |name: &str| splits.iter().find(|s| s["name"] == name).map_or(0, |s| s["bat"]["PA"].as_u64().unwrap_or(0));
            assert_eq!(pa("home") + pa("away"), u64::from(book.player_bat(id).pa));
            assert!(splits.iter().any(|s| s["name"] == "vs left") && splits.iter().any(|s| s["name"] == "vs right"));
            // No such player, no handle.
            assert_eq!(bb_league_player(handle, 999_999, &mut bytes, &mut n), 0);
            assert!(take(bytes, n)["error"].is_string());
            assert_eq!(bb_league_player(ptr::null_mut(), id, &mut bytes, &mut n), 0);
            bb_league_close(handle);
        }
        fs::remove_file(file).unwrap();
    }

    fn rates_text(outs: u32) -> String {
        bb_stats::rates::innings_text(outs)
    }

    #[test]
    fn invalid_inputs_never_create_a_save() {
        let path = CString::new("/no/such/league.bbl").unwrap();
        let (mut bytes, mut n) = (ptr::null_mut(), 0);
        unsafe {
            assert!(bb_league_open(ptr::null(), 0, &mut bytes, &mut n).is_null());
            assert!(bb_league_open(path.as_ptr(), 0, ptr::null_mut(), &mut n).is_null());
            assert_eq!(bb_league_box(ptr::null_mut(), 123, &mut bytes, &mut n), 0);
            bb_league_close(ptr::null_mut());
            assert!(bb_league_open(path.as_ptr(), 0, &mut bytes, &mut n).is_null());
            assert!(take(bytes, n)["error"].is_string());
        }
    }
}
