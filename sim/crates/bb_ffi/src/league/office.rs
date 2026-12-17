//! One front office per open save. Commands refer to the scouting club,
//! never the last club the user happened to browse.
use super::*;
use bb_league::{
    farm::MoveError,
    generate::GenConfig,
    offseason::{OffConfig, worth_of},
    save::SaveError,
    scout::Lens,
    trade::{Offer, Verdict},
    value::ValueModel,
};
use serde::Deserialize;

pub(super) fn open(
    path: &CStr,
    viewer: TeamId,
    writable: bool,
) -> Result<(*mut BbLeague, Value), String> {
    let path = Path::new(path.to_str().map_err(|_| "Invalid UTF-8 path")?);
    let (mut save, league) = if writable {
        Save::open(path)
    } else {
        Save::open_read_only(path)
    }
    .map_err(|e| format!("Close other copies of the league and retry. {e}"))?;
    let explicit = viewer != TeamId::MAX;
    let viewer = if explicit { viewer } else { saved(save.my_club())?.unwrap_or(0) };
    if viewer as usize >= league.teams.len() {
        return Err(format!("No club {viewer} in this league"));
    }
    if explicit && writable {
        saved(save.set_my_club(viewer))?;
    }
    let handle = Box::new(BbLeague {
        save,
        league,
        viewer,
        writable,
        path: path.into(),
        watch: None,
    });
    let doc = handle.document();
    Ok((Box::into_raw(handle), doc))
}

/// # Safety
/// Same requirements as bb_league_open.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bb_league_manage(
    path: *const c_char,
    viewer: u16,
    out: *mut *mut u8,
    len: *mut usize,
) -> *mut BbLeague {
    if path.is_null() {
        return ptr::null_mut();
    }
    let path = unsafe { CStr::from_ptr(path) };
    unsafe { query(out, len, || open(path, viewer, true)) }
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", deny_unknown_fields)]
enum Command {
    MyClub {
        club: TeamId,
    },
    Sim,
    Play {
        club: TeamId,
    },
    Swap {
        up: u32,
        down: u32,
    },
    Lineup {
        a: u32,
        b: u32,
        field: bool,
        // Old clients edit the vs-right order.
        #[serde(default, rename = "vsLeft")]
        vs_left: bool,
    },
    Shop {
        id: u32,
    },
    Offer {
        partner: TeamId,
        give: Vec<u32>,
        get: Vec<u32>,
        commit: bool,
    },
    Rank {
        id: u32,
    },
    AutoDraft,
    AutoTrades,
    Fog,
    Offseason,
    Save,
    Copy,
}

fn saved<T>(r: Result<T, SaveError>) -> Result<T, String> {
    r.map_err(|e| e.to_string())
}

impl BbLeague {
    fn document(&self) -> Value {
        let l = &self.league;
        let viewer = self.viewer;
        let office = l.offices.get(&viewer).cloned().unwrap_or_default();
        let mut doc = snapshot(l, viewer);
        let class = l.prospects();
        let lens = Lens::new(
            &class,
            &[],
            Default::default(),
            l.seeds.stream(),
            l.fog,
            l.season + 1,
        )
        .with_fog();
        let mut board: Vec<_> = lens.players().map(|p| {
            let id = p.id;
            let score = worth_of(&lens.view(viewer,id),l.season+1,&OffConfig::default(),&GenConfig::default(),&ValueModel::first());
            let grades: Vec<_> = Attr::ALL.into_iter().filter(|a| a.applies(p.role)).map(|a|
                json!({"name":a.name(),"now":lens.reading(viewer,id,a).show(),"peak":lens.potential(viewer,id,a).show()})
            ).collect();
            let rank = office.priority.iter().position(|x| *x==id).map_or(0,|i|i+1);
            (score,json!({"id":id, "name":p.full_name(), "role":p.role.code(), "age":p.age(l.season+1),
                "pitcher":p.role.is_pitcher(), "grades":grades, "rank":rank}))
        }).collect();
        board.sort_by(|a, b| b.0.total_cmp(&a.0));
        doc["prospects"] = Value::Array(board.into_iter().map(|x| x.1).collect());
        doc["office"] = json!({"writable":self.writable, "fog":l.fog.on,
            "file":self.path.file_name().unwrap_or_default().to_string_lossy(),
            "autoTrades":!office.manual_trades,"autoDraft":office.auto_draft,
            "nextDay":l.next_day(),"pick":l.draft_order().iter().position(|t| *t==viewer).unwrap()+1,
            "tradeOpen":l.trade_window_open(),"deadline":l.trade_cfg.deadline(l.schedule.days)});
        doc
    }

    fn command(&mut self, cmd: Command) -> Result<Value, String> {
        if !self.writable {
            return Err("This session is read-only.".into());
        }
        let viewer = self.viewer;
        let l = &mut self.league;
        let db = &mut self.save;
        let mut feedback = json!({});
        self.watch = None;
        let note: String = match cmd {
            Command::MyClub { club } => {
                if club as usize >= l.teams.len() {
                    return Err(format!("No club {club} in this league"));
                }
                saved(db.set_my_club(club))?;
                self.viewer = club;
                "My club saved. Moves, trades and draft picks now use this club.".into()
            }
            Command::Sim | Command::Play { .. } => {
                if let Command::Play { club } = cmd {
                    let scheduled = schedule(l).iter().any(|g| {
                        g["day"] == l.next_day()
                            && g["farm"] == false
                            && g["final"] == false
                            && (g["home"] == club || g["away"] == club)
                    });
                    if !scheduled {
                        return Err("No game for this club today.".into());
                    }
                }
                if !saved(db.advance_day(l, 6))? {
                    return Err("The season has ended.".into());
                }
                if let Command::Play { club } = cmd {
                    self.watch = l
                        .replay_today(club)
                        .map(|game| crate::BbGame { game: Some(game) });
                    feedback["watch"] = json!(self.watch.is_some());
                }
                format!("Day {} saved.", l.day)
            }
            Command::Swap { up, down } => {
                saved(db.swap_levels(l, viewer, up, down))?.map_err(|e| match e {
                    MoveError::TooSoon { day } => format!("Eligible for recall on day {day}."),
                    MoveError::ActiveShape => "Keep 11 to 15 pitchers on the active roster.".into(),
                    MoveError::FarmShape => {
                        "Keep at least eight pitchers and eight hitters on the farm.".into()
                    }
                    _ => "Choose one active player and one farm player during the season.".into(),
                })?;
                format!(
                    "Called up {} for {}. Lineups reset.",
                    l.name_of(up),
                    l.name_of(down)
                )
            }
            Command::Lineup { a, b, field, vs_left } => {
                let hand = if vs_left { bb_observe::Hand::Left } else { bb_observe::Hand::Right };
                if !saved(db.edit_lineup(l, viewer, a, b, field, hand))? {
                    return Err("Choose two starting hitters for defense, or a starter and another player of the same kind for the lineup.".into());
                }
                "Lineup saved.".into()
            }
            Command::Shop { id } => {
                if !l.trade_window_open() || !l.clubs[viewer as usize].contains(&id) {
                    return Err("Select one of your players while trading is open.".into());
                }
                let offers: Vec<_> = l
                    .floor()
                    .shop(viewer, id)
                    .into_iter()
                    .map(|(o, _)| json!({"partner":o.b,"id":o.b_gives[0]}))
                    .collect();
                let count = offers.len();
                feedback["offers"] = Value::Array(offers);
                format!("{count} offers for {}.", l.name_of(id))
            }
            Command::Offer {
                partner,
                give,
                get,
                commit,
            } => {
                if !l.trade_window_open() {
                    return Err("Trading has closed.".into());
                }
                let o = Offer {
                    a: viewer,
                    b: partner,
                    a_gives: give,
                    b_gives: get,
                };
                if commit {
                    saved(db.trade(l, &o))?.map_err(|e| e.sentence())?;
                    "Trade complete. Both clubs have new lineups.".into()
                } else {
                    let floor = l.floor();
                    let mut answer = floor.answer(partner, &o);
                    let mut consequences = String::new();
                    if answer == Verdict::Yes {
                        // Include automatic cuts and pool signings in the
                        // preview, before the user commits to the offer.
                        match l.clone().trade(&o) {
                            Err(reason) => answer = Verdict::No(reason),
                            Ok(record) => {
                                for (action, moves) in
                                    [("release", record.cut), ("sign", record.signed)]
                                {
                                    for (club, id) in moves {
                                        if club == viewer {
                                            consequences.push_str(&format!(
                                                "  You will {action} {}.",
                                                l.name_of(id)
                                            ));
                                        }
                                    }
                                }
                            }
                        }
                    }
                    feedback["yes"] = json!(answer == Verdict::Yes);
                    if answer != Verdict::Yes
                        && let Some(id) = floor.what_would_it_take(viewer, &o)
                    {
                        feedback["add"] = json!(id);
                    }
                    format!("{}{consequences}", answer.sentence())
                }
            }
            Command::Rank { .. } | Command::AutoDraft | Command::AutoTrades | Command::Fog => {
                let mut plan = l.offices.get(&viewer).cloned().unwrap_or_default();
                let mut fog = l.fog.on;
                match cmd {
                    Command::Rank { id } => {
                        if !l.prospects().contains_key(&id) {
                            return Err("Unknown prospect.".into());
                        }
                        if plan.priority.contains(&id) {
                            plan.priority.retain(|x| *x != id);
                        } else if plan.priority.len() < 15 {
                            plan.priority.push(id);
                        } else {
                            return Err("Your board is full. Unpin a prospect first.".into());
                        }
                    }
                    Command::AutoDraft => plan.auto_draft = !plan.auto_draft,
                    Command::AutoTrades => plan.manual_trades = !plan.manual_trades,
                    Command::Fog => fog = !fog,
                    _ => unreachable!(),
                }
                saved(db.set_office(l, viewer, plan, fog))?;
                "Saved.".into()
            }
            Command::Offseason => {
                let report = saved(db.offseason(l, &OffConfig::default()))?;
                let picks: Vec<_> = report
                    .drafted
                    .iter()
                    .filter(|(t, _)| *t == viewer)
                    .map(|(_, id)| json!({"name":l.name_of(*id)}))
                    .collect();
                feedback["picks"] = Value::Array(picks);
                format!("Draft complete. Season {} is ready.", l.season)
            }
            Command::Save => {
                saved(db.checkpoint())?;
                "Saved and checkpointed.".into()
            }
            Command::Copy => {
                let name = self.path.file_stem().unwrap_or_default().to_string_lossy();
                let file = (1..=999)
                    .map(|i| self.path.with_file_name(format!("{name}-copy-{i}.bbl")))
                    .find(|p| !p.exists())
                    .ok_or("Choose another save folder.")?;
                saved(db.copy_to(&file))?;
                format!(
                    "Saved {}. Still managing the original.",
                    file.file_name().unwrap().to_string_lossy()
                )
            }
        };
        feedback["note"] = json!(note);
        let mut doc = self.document();
        doc["result"] = feedback;
        Ok(doc)
    }
}

/// # Safety
/// The handle must be exclusively held. Pass a NUL-terminated UTF-8
/// command and two writable outputs. Free the result with bb_blob_free.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bb_league_command(
    handle: *mut BbLeague,
    command: *const c_char,
    out: *mut *mut u8,
    len: *mut usize,
) -> i32 {
    if handle.is_null() || command.is_null() {
        return 0;
    }
    let (h, s) = unsafe { (&mut *handle, CStr::from_ptr(command)) };
    unsafe {
        query(out, len, || {
            let cmd =
                serde_json::from_slice(s.to_bytes()).map_err(|_| "Invalid league command.")?;
            h.command(cmd).map(|v| (1, v))
        })
    }
}

/// # Safety
/// Exclusively hold a live handle. Free a non-null result with bb_game_free.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bb_league_take_game(handle: *mut BbLeague) -> *mut crate::BbGame {
    unsafe { handle.as_mut() }
        .and_then(|h| h.watch.take())
        .map_or(ptr::null_mut(), |g| Box::into_raw(Box::new(g)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::CString;

    fn fixture(l: &League) -> CString {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let file =
            std::env::temp_dir().join(format!("bb-office-{}-{stamp}.bbl", std::process::id()));
        Save::create(&file, l).unwrap().close().unwrap();
        CString::new(file.to_str().unwrap()).unwrap()
    }

    // Inspect every object, including future nesting in news, teams, results
    // and stats. Only the scout report may carry a peak.
    fn check_keys(v: &Value) {
        match v {
            Value::Object(obj) => {
                for (key, value) in obj {
                    let lower = key.to_ascii_lowercase();
                    for forbidden in [
                        "archetype",
                        "lean",
                        "style",
                        "blueprint",
                        "bloom",
                        "longevity",
                        "truth",
                        "truegrade",
                        "attribute",
                        "attrs",
                        "potential",
                        "ceiling",
                        "peakage",
                        "seed",
                    ] {
                        assert!(!lower.contains(forbidden), "unexpected field {key}");
                    }
                    if lower == "peak" || lower == "now" {
                        assert!(
                            obj.len() == 3
                                && obj.contains_key("name")
                                && obj.contains_key("now")
                                && obj.contains_key("peak")
                        );
                    }
                    check_keys(value);
                }
            }
            Value::Array(a) => a.iter().for_each(check_keys),
            _ => (),
        }
    }

    fn check_fog(on: bool) {
        let mut l = League::new(14, 4, 6).unwrap();
        l.fog.on = on;
        let path = fixture(&l);
        let (handle, doc) = open(&path, 1, false).unwrap();
        let mut h = unsafe { Box::from_raw(handle) };
        assert_eq!(doc["office"]["fog"], on);
        check_keys(&doc);
        // A different hidden lean must not change a single byte anywhere.
        for p in h.league.people.values_mut() {
            p.player.archetype = bb_league::player::Archetype::Slugger;
        }
        assert_eq!(doc, h.document());
        l.fog.on = true;
        let class = l.prospects();
        let prospects = Lens::new(&class, &[], Default::default(), l.seeds.stream(), l.fog, 2);
        for (key, lens, expected) in [
            ("players", l.lens(), l.people.len()),
            ("prospects", prospects, class.len()),
        ] {
            let rows = doc[key].as_array().unwrap();
            assert_eq!(rows.len(), expected);
            let mut seen = std::collections::BTreeSet::new();
            for p in rows {
                let id = p["id"].as_u64().unwrap() as u32;
                assert!(seen.insert(id));
                let grades: Vec<_> = Attr::ALL
                    .into_iter()
                    .filter(|a| a.applies(lens.player(id).role))
                    .map(|a| {
                        let now = lens.reading(1, id, a);
                        let peak = lens.potential(1, id, a);
                        assert_eq!(now.half == 0.0, a.measurable());
                        assert!(peak.half > 0.0);
                        json!({"name":a.name(),"now":now.show(),"peak":peak.show()})
                    })
                    .collect();
                assert_eq!(p["grades"], Value::Array(grades));
            }
        }
    }

    #[test]
    fn whole_snapshot_only_contains_scout_reports() {
        check_fog(true);
    }
    #[test]
    fn fog_off_research_save_still_returns_scout_reports() {
        check_fog(false);
    }

    #[test]
    fn my_club_survives_reopening_and_keeps_each_offices_decisions() {
        let path = fixture(&League::new(4, 4, 6).unwrap());
        let load = |viewer, writable| unsafe { Box::from_raw(open(&path, viewer, writable).unwrap().0) };
        let mut h = load(TeamId::MAX, true);
        assert_eq!(h.viewer, 0);
        h.command(Command::AutoTrades).unwrap();
        h.command(Command::AutoDraft).unwrap();
        let doc = h.command(Command::MyClub { club: 2 }).unwrap();
        assert_eq!(doc["viewer"], 2);
        assert_eq!(doc["office"]["autoTrades"], true);
        assert_eq!(doc["office"]["autoDraft"], false);
        assert_eq!(doc["players"], snapshot(&h.league, 2)["players"]);
        assert!(h.command(Command::MyClub { club: 4 }).is_err());
        assert_eq!(h.viewer, 2);
        let [a, b, ..] = h.league.lineups[2].order;
        h.command(Command::Lineup { a, b, field: false, vs_left: false }).unwrap();
        drop(h);
        let mut reader = load(1, false);
        assert_eq!(reader.viewer, 1);
        assert!(reader.command(Command::MyClub { club: 3 }).is_err());
        drop(reader);
        let h = load(TeamId::MAX, true);
        assert_eq!(h.viewer, 2);
        assert_eq!(h.league.lineups[2].order[0], b);
        assert!(h.league.offices[&0].manual_trades && h.league.offices[&0].auto_draft);
        assert!(h.save.verify().unwrap().faults.is_empty());
        drop(h);
        assert!(open(&path, 4, true).is_err());
        assert_eq!(load(TeamId::MAX, false).viewer, 2);
        assert_eq!(load(3, true).viewer, 3);
        assert_eq!(load(TeamId::MAX, false).viewer, 3);
    }

    #[test]
    fn spectators_share_a_committed_view_but_never_write_or_bypass_a_writer() {
        let path = fixture(&League::new(4, 2, 3).unwrap());
        let file = Path::new(path.to_str().unwrap());
        let before = std::fs::read(file).unwrap();
        let (other, _) = Save::open_read_only(file).unwrap();
        let (handle, doc) = open(&path, 0, false).unwrap();
        let mut h = unsafe { Box::from_raw(handle) };
        assert_eq!(doc["day"], 0);
        assert!(h.command(Command::Sim).is_err());
        assert!(h.command(Command::Fog).is_err());
        assert_eq!(h.document(), doc);
        drop(h);
        drop(other);
        assert_eq!(std::fs::read(file).unwrap(), before);
        let (writer, _) = Save::open(file).unwrap();
        assert!(open(&path, 0, false).is_err());
        writer.close().unwrap();
        drop(unsafe { Box::from_raw(open(&path, 0, false).unwrap().0) });
    }

    #[test]
    fn trade_preview_is_nonbinding_and_only_a_yes_can_be_saved() {
        let path = fixture(&League::new(4, 6, 12).unwrap());
        let (mut bytes, mut len) = (ptr::null_mut(), 0);
        let handle = unsafe { bb_league_manage(path.as_ptr(), 0, &mut bytes, &mut len) };
        assert!(!handle.is_null());
        unsafe { crate::bb_blob_free(bytes, len) };
        let command = |v: Value| {
            let request = CString::new(v.to_string()).unwrap();
            let (mut bytes, mut len) = (ptr::null_mut(), 0);
            unsafe {
                let ok = bb_league_command(handle, request.as_ptr(), &mut bytes, &mut len);
                let doc: Value =
                    serde_json::from_slice(std::slice::from_raw_parts(bytes, len)).unwrap();
                crate::bb_blob_free(bytes, len);
                assert_eq!(ok == 0, doc.get("error").is_some());
                doc
            }
        };
        let members = unsafe { (*handle).league.clubs.first().unwrap().clone() };
        let mut deal = None;
        for id in members {
            let shop = command(json!({"op":"shop","id":id}));
            if let Some(first) = shop["result"]["offers"].as_array().unwrap().first() {
                deal = Some((id, first.clone()));
                break;
            }
        }
        let (id, offer) = deal.expect("a willing club");
        let mut request = json!({"op":"offer","partner":offer["partner"],"give":[id],"get":[offer["id"]],"commit":false});
        let preview = command(request.clone());
        assert_eq!(preview["result"]["yes"], true);
        let owner = |doc: &Value| {
            doc["players"]
                .as_array()
                .unwrap()
                .iter()
                .find(|p| p["id"] == id)
                .unwrap()["team"]
                .clone()
        };
        assert_eq!(owner(&preview), 0);
        let refused = command(
            json!({"op":"offer","partner":offer["partner"],"give":[id,id],"get":[offer["id"]],"commit":true}),
        );
        assert!(refused["error"].is_string());
        request["commit"] = json!(true);
        let after = command(request.clone());
        assert_eq!(owner(&after), offer["partner"]);
        assert!(command(request)["error"].is_string());
        unsafe { bb_league_close(handle) };
        let (db, l) = Save::open(Path::new(path.to_str().unwrap())).unwrap();
        assert_eq!(l.trades.len(), 1);
        assert!(db.verify().unwrap().faults.is_empty());
    }

    #[test]
    fn the_two_orders_edit_independently_and_share_the_same_nine() {
        let path = fixture(&League::new(6, 2, 3).unwrap());
        let mut h = unsafe { Box::from_raw(open(&path, 0, true).unwrap().0) };
        let initial = h.league.lineups[0].clone();
        let [a, b, ..] = initial.vs_left;
        let left = |a, b| Command::Lineup { a, b, field: false, vs_left: true };
        let doc = h.command(serde_json::from_value(json!({
            "op":"lineup", "a":a, "b":b, "field":false, "vsLeft":true
        })).unwrap()).unwrap();
        let mut expected = initial.clone();
        expected.vs_left.swap(0, 1);
        assert_eq!(h.league.lineups[0], expected);
        for (key, order) in [("slot", expected.order), ("slotLeft", expected.vs_left)] {
            for (i, id) in order.iter().enumerate() {
                let row = doc["players"].as_array().unwrap().iter().find(|p| p["id"] == *id).unwrap();
                assert!(row[key].as_str().unwrap().starts_with(&(i + 1).to_string()));
            }
        }
        // Existing commands omit vsLeft and edit the right-hand order.
        let [c, d, ..] = initial.order;
        h.command(serde_json::from_value(json!({
            "op":"lineup", "a":c, "b":d, "field":false
        })).unwrap()).unwrap();
        expected.order.swap(0, 1);
        assert_eq!(h.league.lineups[0], expected);
        let bench: Vec<_> = h.league.active[0].iter().copied()
            .filter(|id| !initial.order.contains(id) && !h.league.people[id].player.role.is_pitcher()).collect();
        for cmd in [left(a, a), left(a, initial.rotation[0]), left(a, h.league.active[1][0]),
                    left(bench[0], bench[1]), Command::Lineup { a, b: bench[0], field: true, vs_left: false }] {
            assert!(h.command(cmd).is_err());
        }
        assert_eq!(h.league.lineups[0], expected);
        let (dh, catcher) = (initial.dh, initial.field[0]);
        h.command(Command::Lineup { a: dh, b: catcher, field: true, vs_left: false }).unwrap();
        expected.field[0] = dh;
        expected.dh = catcher;
        assert_eq!(h.league.lineups[0], expected);
        h.command(left(catcher, bench[0])).unwrap();
        expected.dh = bench[0];
        for order in [&mut expected.order, &mut expected.vs_left] {
            *order.iter_mut().find(|id| **id == catcher).unwrap() = bench[0];
        }
        assert_eq!(h.league.lineups[0], expected);
        drop(h);
        let (db, league) = Save::open(Path::new(path.to_str().unwrap())).unwrap();
        assert_eq!(league.lineups[0], expected);
        assert!(db.verify().unwrap().faults.is_empty());
    }

    #[test]
    fn manage_play_reload_and_draft() {
        let path = fixture(&League::new(6, 2, 3).unwrap());
        let mut h = unsafe { Box::from_raw(open(&path, 0, true).unwrap().0) };
        let [a, b, ..] = h.league.lineups[0].order;
        h.command(Command::Lineup { a, b, field: false, vs_left: false }).unwrap();
        h.command(Command::Lineup { a, b, field: true, vs_left: false }).unwrap();
        assert!(
            h.command(Command::Lineup {
                a,
                b: h.league.active[1][0],
                field: false,
                vs_left: true,
            })
            .is_err()
        );
        h.command(Command::AutoTrades).unwrap();
        h.command(Command::Fog).unwrap();
        let ids: Vec<_> = h.league.prospects().keys().take(2).copied().collect();
        for &id in &ids {
            h.command(Command::Rank { id }).unwrap();
        }
        h.command(Command::Save).unwrap();
        h.command(Command::Copy).unwrap();
        let line = h.league.lineups[0].clone();
        drop(h);
        let mut h = unsafe { Box::from_raw(open(&path, 0, true).unwrap().0) };
        assert_eq!(line, h.league.lineups[0]);
        assert!(!h.league.fog.on && h.league.offices[&0].manual_trades);
        assert_eq!(h.league.offices[&0].priority, ids);
        let doc = h.command(Command::Play { club: 0 }).unwrap();
        check_keys(&doc);
        assert_eq!(doc["day"], 1);
        let g = unsafe { Box::from_raw(bb_league_take_game(&mut *h)) };
        assert!(unsafe { bb_league_take_game(&mut *h) }.is_null());
        let mut game = g.game.unwrap();
        while game.step_pitch().is_some() {}
        assert_eq!(game.finish().digest, h.league.games[0].digest);
        let down = h.league.active[0][0];
        let up = h
            .league
            .farm_players(0)
            .into_iter()
            .find(|id| {
                h.league.people[id].player.role.is_pitcher()
                    == h.league.people[&down].player.role.is_pitcher()
            })
            .unwrap();
        h.command(Command::Swap { up, down }).unwrap();
        assert!(h.command(Command::Swap { up: down, down: up }).is_err());
        while !h.league.regular_season_over() {
            h.command(Command::Sim).unwrap();
        }
        let opener = h.league.day + 2;
        let post = h.command(Command::Play { club: 0 }).unwrap();
        assert_eq!(post["day"], opener);
        assert_eq!(post["result"]["watch"], true);
        while !h.league.season_over() {
            h.command(Command::Sim).unwrap();
        }
        let names: Vec<_> = h
            .league
            .prospects()
            .values()
            .take(2)
            .map(|p| p.player.full_name())
            .collect();
        let next = h.command(Command::Offseason).unwrap();
        assert_eq!(next["season"], 2);
        assert!(
            names
                .iter()
                .any(|name| next["result"]["picks"][0]["name"] == *name)
        );
        assert!(h.league.offices[&0].priority.is_empty());
        assert_eq!(h.save.verify().unwrap().faults, Vec::<String>::new());
    }
}
