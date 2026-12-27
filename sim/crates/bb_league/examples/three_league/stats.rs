//! The League Hub's statistics (stats-engine-spec §7): the season tables, a player's page, and
//! what has to be read from every game's log. One process holds the save open for reading and
//! answers a line of JSON for each request, so only the first one waits for the league to load.
//! Every figure comes from the statistics engine. A rate that does not exist, or is infinite, is
//! null. Players' measurements are the ones league-spec §8 shows exactly, never a hidden skill.
use super::{bat_row, club_name, front, growth_row, pitch_row, scouting};
use bb_league::{
    attr::Attr,
    bootstrap::Person,
    chronicle::{History, today::Newsroom},
    gamelog::{GameDay, Streaks},
    parks::Yardstick,
    player::{PlayerId, TeamId},
    runner::all_threads,
    save::Save,
    season::League,
    statbook::{
        Book, CareerRow, Level, MLB_REFERENCE, POSITION_CODES, QUALIFY_INNINGS, QUALIFY_PA,
        SPLIT_COUNT, bat_value, clubs_label, pit_value, split_name,
    },
};
use bb_observe::{Bats, Hand};
use bb_stats::{
    line::{BatLine, FldLine, PitLine},
    rates::{self, Constants},
    streak::Streak,
    tracking::{PitchBook, pitch_code},
};
use serde_json::{Value, json};
use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// A number, or null for one that does not exist.
fn number(value: f64) -> Value {
    json!(Some(value).filter(|v| v.is_finite()))
}

/// `part` in a hundred of `whole`, or null of nothing.
fn percent(part: u32, whole: u32) -> Value {
    number(100.0 * f64::from(part) / f64::from(whole))
}

/// A batter's whole line. `fielding` is what his wins above replacement count.
fn batting(b: &BatLine, fielding: &[(u8, FldLine)], c: &Constants) -> Value {
    let mut row = bat_row(b, fielding, c);
    for (name, n) in [
        ("cs", b.cs),
        ("ibb", b.ibb),
        ("hbp", b.hbp),
        ("sf", b.sf),
        ("gidp", b.gidp),
        ("tb", rates::total_bases(b)),
        ("xb", b.xb_taken),
        ("oob", b.outs_on_bases),
    ] {
        row[name] = json!(n);
    }
    let any = |n: u32, key: &str| {
        if n > 0 {
            number(bat_value(key, b, fielding, c))
        } else {
            Value::Null
        }
    };
    for (name, key) in [
        ("iso", "iso"),
        ("babip", "babip"),
        ("kPct", "k%"),
        ("bbPct", "bb%"),
        ("woba", "woba"),
        ("wrcPlus", "wrc+"),
        ("wraa", "wraa"),
        ("bsr", "bsr"),
    ] {
        row[name] = any(b.pa, key);
    }
    row["xbtPct"] = any(b.xb_chances, "xbt%");
    row["ev"] = any(b.bbe, "ev");
    row["hardPct"] = any(b.bbe, "hard%");
    row["gbPct"] = percent(b.gb, b.bbe);
    row["ldPct"] = percent(b.ld, b.bbe);
    row["fbPct"] = percent(b.fb, b.bbe);
    row["chasePct"] = any(b.pitches, "chase%");
    row["whiffPct"] = any(b.swings, "whiff%");
    row
}

/// A pitcher's whole line.
fn pitching(p: &PitLine, c: &Constants) -> Value {
    let mut row = pitch_row(p, c);
    for (name, n) in [
        ("cg", p.cg),
        ("sho", p.sho),
        ("hld", p.hld),
        ("qs", p.qs),
        ("bf", p.bf),
        ("hbp", p.hbp),
        ("pitches", p.pitches),
    ] {
        row[name] = json!(n);
    }
    let any = |n: u32, key: &str| {
        if n > 0 {
            number(pit_value(key, p, c))
        } else {
            Value::Null
        }
    };
    for (name, key) in [
        ("fip", "fip"),
        ("k9", "k/9"),
        ("bb9", "bb/9"),
        ("hr9", "hr/9"),
        ("kPct", "pk%"),
        ("bbPct", "pbb%"),
        ("oavg", "oavg"),
        ("fwar", "fwar"),
    ] {
        row[name] = any(p.bf, key);
    }
    row["velo"] = any(p.fbv_n, "velo");
    row["whiffPct"] = percent(p.whiffs, p.swings);
    row["gbPct"] = percent(p.gb, p.bbe);
    row["hardPct"] = percent(p.hard, p.bbe);
    row
}

/// A fielder's line at one position. Games from before the log said who made each out have no
/// putouts, assists or errors to show.
fn fielding(f: &FldLine, position: u8, c: &Constants) -> Value {
    let credit = |count: u32| c.credited.then_some(count);
    json!({
        "position": POSITION_CODES[usize::from(position).min(10)],
        "g": f.g, "gs": f.gs, "outs": f.outs, "bip": f.bip, "plays": f.plays,
        "range": number(rates::range_runs(f, position, c)),
        "putouts": credit(f.putouts), "assists": credit(f.assists), "errors": credit(f.errors),
        "fieldingPct": number(if c.credited { rates::fielding_pct(f) } else { f64::NAN }),
        "sbAgainst": f.sb, "caught": f.cs
    })
}

/// The measurements league-spec §8 shows exactly, in the units of a broadcast. A pitcher has no
/// bat speed and a hitter no fastball.
pub fn measured(person: &Person) -> Value {
    let get = |attr: Attr| {
        assert!(attr.measurable());
        person.attrs.get(attr)
    };
    let (feet, mph) = (|m: f64| m / 0.3048, |mps: f64| mps / 0.44704);
    let pitcher = person.player.role.is_pitcher();
    json!({
        "height": feet(get(Attr::Height)) * 12.0, "weight": get(Attr::Mass) / 0.453_592_37,
        "sprint": feet(get(Attr::Speed)), "arm": mph(get(Attr::ArmStrength)),
        "bat": (!pitcher).then(|| mph(get(Attr::BatSpeed))),
        "fastball": pitcher.then(|| mph(get(Attr::ArmSpeed))),
        "extension": pitcher.then(|| feet(get(Attr::Extension)))
    })
}

fn position(league: &League, id: PlayerId) -> &'static str {
    let role = league.people.get(&id).map(|p| p.player.role);
    let role = role.or_else(|| league.alumni.get(&id).map(|a| a.role));
    role.map_or("", |r| r.code())
}

fn abbreviation(league: &League, id: TeamId) -> &str {
    league.teams.get(id as usize).map_or("", |t| &t.abbr)
}

/// Who a row is about: the player, and the clubs he played for in that book.
fn who(league: &League, book: &Book, id: PlayerId) -> Value {
    let clubs = book.clubs_of(id);
    let club = match clubs[..] {
        [one] => abbreviation(league, one).to_string(),
        _ => clubs_label(clubs.len()),
    };
    json!({
        "id": id, "name": league.name_of(id), "position": position(league, id),
        "club": club, "clubs": clubs
    })
}

fn joined(mut left: Value, right: Value) -> Value {
    if let (Value::Object(left), Value::Object(right)) = (&mut left, right) {
        left.extend(right);
    }
    left
}

/// Where each player of the league is now: his club, and if he is on its active roster.
pub fn homes(league: &League) -> BTreeMap<PlayerId, (TeamId, bool)> {
    let mut homes = BTreeMap::new();
    for (club, ids) in league.clubs.iter().enumerate() {
        for id in ids {
            homes.insert(*id, (club as TeamId, league.active[club].contains(id)));
        }
    }
    homes
}

fn threads() -> usize {
    // Leave a core for the viewer, as a league day does.
    all_threads().saturating_sub(1).max(1)
}

/// The league open for reading.
pub struct Browser {
    save: Save,
    league: League,
    /// The hundred years before Season 1, read when somebody first asks.
    past: OnceCell<Option<History>>,
}

impl Browser {
    pub fn open(path: &Path) -> Result<Browser, String> {
        let (save, league) = Save::open_read_only(path).map_err(|e| e.to_string())?;
        Ok(Browser {
            save,
            league,
            past: OnceCell::new(),
        })
    }

    /// Answer one request. An error is a sentence for the reader.
    pub fn answer(&self, line: &str) -> Result<Value, String> {
        let ask: Value = serde_json::from_str(line).map_err(|_| "Unreadable request.")?;
        if let Some(answer) = self.front(&ask) {
            return answer;
        }
        if ask["do"] == "past" {
            return self.past(ask["page"].as_str().unwrap_or_default());
        }
        let whole = |key: &str| {
            ask[key]
                .as_i64()
                .and_then(|n| i32::try_from(n).ok())
                .ok_or("Unreadable request.")
        };
        let level = usize::try_from(whole("level")?)
            .ok()
            .and_then(|n| Level::ALL.get(n).copied())
            .ok_or("Choose the regular season, the playoffs or the farm league.")?;
        let season = whole("season")?;
        let book = self
            .league
            .stat_book(season, level)
            .ok_or("The league has not played that season.")?;
        match ask["do"].as_str() {
            Some("stats") => Ok(self.tables(season, level, book)),
            Some("logs") => self.logs(season, level, book),
            Some("scouting") => {
                let club = self.my_club()?.ok_or("Choose My club.")?;
                Ok(scouting::screen(&self.league, club, &homes(&self.league)))
            }
            Some("player") => {
                let id = u32::try_from(whole("player")?).map_err(|_| "Choose a player.")?;
                self.player(id, season, level, book)
            }
            _ => Err("Unknown request.".into()),
        }
    }

    /// The questions of the Front office screen, which need no season.
    fn front(&self, ask: &Value) -> Option<Result<Value, String>> {
        type Answer = fn(&League, TeamId, &Value) -> Result<Value, String>;
        // Each question reads its own shape out of one field.
        macro_rules! read {
            ($ask:expr, $key:expr) => {
                serde_json::from_value($ask[$key].clone()).map_err(|_| "Unreadable request.")?
            };
        }
        let answer: Answer = match ask["do"].as_str()? {
            "market" => |league, club, _| Ok(front::market(league, club)),
            "deal" => |league, club, ask| front::deal(league, club, read!(ask, "deal")),
            "shop" => |league, club, ask| front::shop(league, club, read!(ask, "player")),
            "signing" => |league, club, ask| {
                let [id, cut]: [PlayerId; 2] = read!(ask, "players");
                front::signing(league, club, id, cut)
            },
            "winter" => |league, club, _| front::winter(league, club),
            "check" => |league, club, ask| front::check(league, club, read!(ask, "choice")),
            _ => return None,
        };
        let club = self
            .my_club()
            .and_then(|club| club.ok_or("Choose My club.".into()));
        Some(club.and_then(|club| answer(&self.league, club, ask)))
    }

    /// A page of the league's history before Season 1, or of the news since then.
    fn past(&self, page: &str) -> Result<Value, String> {
        if self.past.get().is_none() {
            let past = self.save.history().map_err(|e| e.to_string())?;
            let _ = self.past.set(past);
        }
        let past = self.past.get().and_then(Option::as_ref);
        let news = Newsroom {
            save: &self.save,
            league: &self.league,
            past,
            mine: self.my_club()?,
            threads: threads(),
        };
        if let Some(page) = news.page(page).map_err(|e| e.to_string())? {
            return Ok(json!(page));
        }
        let page = past.ok_or("This league has no history.")?.page(page);
        Ok(json!(page.ok_or("There is no such page.")?))
    }

    fn my_club(&self) -> Result<Option<TeamId>, String> {
        self.save.my_club().map_err(|e| e.to_string())
    }

    /// How a player of My club changed in each winter that he spent there, the latest first. A
    /// save from before the winter reports has none.
    fn winters(&self, id: PlayerId, club: TeamId) -> Result<Vec<Value>, String> {
        let mut winters = Vec::new();
        let Some(person) = self.league.people.get(&id) else {
            return Ok(winters);
        };
        for finished in (1..self.league.season).rev() {
            let report = self.save.development(finished).map_err(|e| e.to_string())?;
            if let Some(growth) = report.get(&id).filter(|g| g.team == Some(club)) {
                let mut row = growth_row(growth, person.player.role);
                row["season"] = json!(finished + 1);
                winters.push(row);
            }
        }
        Ok(winters)
    }

    /// The seasons and levels there are numbers for, the newest first.
    fn seasons(&self) -> Vec<Value> {
        let past = self.league.book.past.iter().map(|p| p.season);
        let mut seasons: Vec<i32> = past.chain([self.league.season]).collect();
        seasons.sort_unstable_by(|a, b| b.cmp(a));
        let levels = |season| {
            Level::ALL.map(|l| {
                self.league
                    .stat_book(season, l)
                    .is_some_and(|b| b.games > 0)
            })
        };
        seasons
            .into_iter()
            .map(|season| json!({ "season": season, "levels": levels(season) }))
            .collect()
    }

    /// The batting, pitching, fielding and club tables of a season, and the league's own page.
    fn tables(&self, season: i32, level: Level, book: &Book) -> Value {
        let league = &self.league;
        let yard = league.yardstick(season, level);
        let yard = yard.unwrap_or_else(|| Yardstick::new(book, BTreeMap::new()));
        // A rate leader needs his playing time for each game of his club (OBR 9.22). A man with
        // two clubs needs the most of them.
        let games = |id| {
            let clubs = book.clubs_of(id);
            let games = clubs.iter().filter_map(|t| book.team_games.get(t));
            f64::from(games.copied().max().unwrap_or(0))
        };
        let batters: BTreeSet<_> = book.bat.keys().map(|k| k.0).collect();
        let batters: Vec<_> = batters
            .into_iter()
            .map(|id| (id, book.player_bat(id)))
            .filter(|(_, b)| b.pa > 0)
            .map(|(id, b)| {
                let mut row = joined(
                    who(league, book, id),
                    batting(&b, &book.player_fld(id), &yard.player(book, id)),
                );
                row["qualified"] = json!(f64::from(b.pa) >= QUALIFY_PA * games(id));
                row
            })
            .collect();
        let pitchers: BTreeSet<_> = book.pit.keys().map(|k| k.0).collect();
        let pitchers: Vec<_> = pitchers
            .into_iter()
            .map(|id| (id, book.player_pit(id)))
            .map(|(id, p)| {
                let mut row = joined(who(league, book, id), pitching(&p, &yard.player(book, id)));
                row["qualified"] = json!(rates::innings(&p) >= QUALIFY_INNINGS * games(id));
                row
            })
            .collect();
        let mut spots: BTreeMap<(PlayerId, u8), FldLine> = BTreeMap::new();
        for ((id, _, position), line) in &book.fld {
            spots.entry((*id, *position)).or_default().add(line);
        }
        let fielders: Vec<_> = spots
            .iter()
            .map(|((id, position), line)| {
                joined(
                    who(league, book, *id),
                    fielding(line, *position, &yard.league),
                )
            })
            .collect();
        json!({
            "season": season, "level": level as u8, "games": book.games, "day": league.day,
            "seasons": self.seasons(),
            "batting": batters, "pitching": pitchers, "fielding": fielders,
            "clubs": self.clubs(season, level, &yard),
            "league": self.overview(season, level, &yard.league),
            "measured": self.measurements()
        })
    }

    /// Every club that has played: its record in the regular season, and its totals.
    fn clubs(&self, season: i32, level: Level, yard: &Yardstick) -> Vec<Value> {
        let league = &self.league;
        let finished = league.history.iter().find(|h| h.season == season);
        let records = finished.map_or(&league.records, |h| &h.records);
        league
            .stat_teams(season, level)
            .unwrap_or_default()
            .into_iter()
            .filter(|t| t.games > 0)
            .map(|t| {
                // Wins above replacement belong to players.
                let c = yard.club(t.team);
                let mut bat = batting(&t.bat, &[], &c);
                let mut pit = pitching(&t.pit, &c);
                for row in [&mut bat, &mut pit] {
                    row["war"] = Value::Null;
                    row["g"] = json!(t.games);
                }
                pit["fwar"] = Value::Null;
                let park = yard.parks.get(&t.team);
                let record = records.get(t.team as usize).filter(|_| level == Level::Big);
                json!({
                    "id": t.team, "name": t.name, "club": abbreviation(league, t.team),
                    "g": t.games, "w": record.map(|r| r.w), "l": record.map(|r| r.l),
                    "der": number(100.0 * t.der),
                    "parkRuns": park.map(|p| number(100.0 * p.runs)),
                    "parkHr": park.map(|p| number(100.0 * p.homers)), "batting": bat, "pitching": pit
                })
            })
            .collect()
    }

    /// The league's rates, with recent MLB beside the ones the spec has a number for.
    fn overview(&self, season: i32, level: Level, c: &Constants) -> Vec<Value> {
        let Some(o) = self
            .league
            .stat_overview(season, level)
            .filter(|o| o.games > 0)
        else {
            return Vec::new();
        };
        let (errors, fielding) = o.fielding.unwrap_or((f64::NAN, f64::NAN));
        let mlb = |name: &str| MLB_REFERENCE.iter().find(|r| r.0 == name).map(|r| r.1);
        [
            ("Runs per club per game", o.runs_per_team_game, 2, mlb("runs a team a game")),
            ("Home runs per club per game", o.hr_per_team_game, 2, mlb("home runs a team a game")),
            ("Stolen bases per club per game", o.sb_per_team_game, 2, None),
            ("Batting average", c.avg, 3, mlb("AVG")),
            ("On-base percentage", c.obp, 3, mlb("OBP")),
            ("Slugging percentage", c.slg, 3, mlb("SLG")),
            ("Average on balls in play", o.babip, 3, mlb("BABIP")),
            ("Strikeouts, % of plate appearances", o.k_pct, 1, mlb("K%")),
            ("Walks, % of plate appearances", o.bb_pct, 1, mlb("BB%")),
            ("Earned run average", c.era, 2, mlb("ERA")),
            ("Walks and hits per inning", o.whip, 2, None),
            ("Balls in play turned into outs, %", 100.0 * o.der, 1, None),
            ("Errors per club per game", errors, 2, mlb("errors a team a game")),
            ("Fielding percentage", fielding, 3, mlb("fielding percentage")),
            ("Extra bases taken, % of chances", o.running.0, 1, mlb("extra bases taken, % of chances")),
            ("Outs on the bases per club per game", o.running.1, 2, mlb("outs on the bases a team a game")),
            ("Runs that win one more game", c.rpw, 1, None),
        ]
        .map(|(title, value, digits, mlb)| {
            json!({ "title": title, "value": number(value), "digits": digits, "mlb": mlb })
        })
        .to_vec()
    }

    /// Everyone in the league today, as a stopwatch and a radar gun see him.
    fn measurements(&self) -> Vec<Value> {
        let homes = homes(&self.league);
        let mut rows = Vec::new();
        for (id, person) in &self.league.people {
            let home = homes.get(id);
            let row = json!({
                "id": id, "name": person.player.full_name(), "position": person.player.role.code(),
                "club": home.map_or("FA", |(club, _)| abbreviation(&self.league, *club)),
                "clubs": home.map(|(club, _)| *club).into_iter().collect::<Vec<_>>(),
                "level": home.map_or("Free agent", |(_, active)| if *active { "Active" } else { "Farm" }),
                "age": person.player.age(self.league.season)
            });
            rows.push(joined(row, measured(person)));
        }
        rows
    }

    /// Everyone's pitches and streaks, from every game's log.
    fn logs(&self, season: i32, level: Level, book: &Book) -> Result<Value, String> {
        let logs = self
            .save
            .season_logs(season, level, threads())
            .map_err(|e| e.to_string())?;
        let streaks: Vec<_> = logs
            .streaks
            .iter()
            .map(|(id, s)| joined(who(&self.league, book, *id), streaks(s)))
            .collect();
        let pitches: Vec<_> = pitch_rows(&logs.pitches)
            .into_iter()
            .map(|(id, row)| joined(who(&self.league, book, id), row))
            .collect();
        Ok(json!({
            "season": season, "level": level as u8, "games": logs.games,
            "streaks": streaks, "pitches": pitches
        }))
    }

    /// One player: who he is, his seasons and career, and one season in detail.
    fn player(
        &self,
        id: PlayerId,
        season: i32,
        level: Level,
        book: &Book,
    ) -> Result<Value, String> {
        let league = &self.league;
        let person = league.people.get(&id);
        let alumnus = league.alumni.get(&id);
        if person.is_none() && alumnus.is_none() {
            return Err("That player is not in this league.".into());
        }
        let page = league.stat_player(id);
        let homes = homes(league);
        let home = homes.get(&id);
        let bats = person.map(|p| match p.player.bats {
            Bats::Left => "L",
            Bats::Right => "R",
            Bats::Switch => "S",
        });
        let throws = person.map(|p| match p.player.throws {
            Hand::Left => "L",
            Hand::Right => "R",
        });
        let age = person.map(|p| p.player.age(league.season));
        let country = match person {
            Some(p) => Some(league.nationality(&p.player)),
            None => league.alumnus_nationality(id),
        };
        // My club's scouts and staff report on him. Without a club nobody does.
        let club = self.my_club()?;
        let scouts = club.filter(|_| person.is_some());
        let winters = club.map(|club| self.winters(id, club)).transpose()?;
        Ok(json!({
            "scouting": scouts.map(|club| scouting::card(league, club, id)),
            "winters": winters.unwrap_or_default(),
            "id": id, "name": league.name_of(id), "position": position(league, id),
            "bats": bats, "throws": throws, "country": country.map(|c| c.name()),
            "club": home.map(|(club, _)| club_name(league, *club)),
            "farm": home.is_some_and(|(_, active)| !active),
            "age": age.or_else(|| alumnus.and_then(|a| a.age(league.season))),
            "retired": alumnus.filter(|_| person.is_none()).map(|a| a.last_season),
            "measured": person.map(measured),
            "seasons": page.rows.iter().map(|r| self.career_row(r)).collect::<Vec<_>>(),
            "career": page.career.iter().map(|r| self.career_row(r)).collect::<Vec<_>>(),
            "detail": self.detail(id, season, level, book)?
        }))
    }

    /// One line of a player's page. A career's league-relative rates are each season against its
    /// own league, so they are the engine's own and not the last season's.
    fn career_row(&self, row: &CareerRow) -> Value {
        let c = &row.constants;
        let club = match row.team {
            Some(club) => abbreviation(&self.league, club).to_string(),
            None if row.clubs > 1 => clubs_label(row.clubs),
            None => String::new(),
        };
        let bat = (row.bat.pa > 0).then(|| {
            let mut line = batting(&row.bat, &row.fld, c);
            line["woba"] = number(row.adjusted.woba);
            line["opsPlus"] = number(row.adjusted.ops_plus);
            line["wrcPlus"] = number(row.adjusted.wrc_plus);
            line["war"] = number(row.war.war);
            line
        });
        let pit = (row.pit.g > 0).then(|| {
            let mut line = pitching(&row.pit, c);
            line["fip"] = number(row.adjusted.fip);
            line["eraPlus"] = number(row.adjusted.era_plus);
            line["war"] = number(row.pitching_war);
            line
        });
        json!({
            "season": row.season, "level": row.level as u8, "club": club, "clubs": row.clubs,
            "age": row.age, "batting": bat, "pitching": pit,
            "fielding": row.fld.iter().map(|(position, line)| fielding(line, *position, c)).collect::<Vec<_>>()
        })
    }

    /// A player's splits, games, streaks and pitches in one season at one level.
    fn detail(
        &self,
        id: PlayerId,
        season: i32,
        level: Level,
        book: &Book,
    ) -> Result<Value, String> {
        let clubs = book.clubs_of(id);
        if clubs.is_empty() {
            return Ok(Value::Null);
        }
        let yard = self.league.yardstick(season, level);
        let yard = yard.unwrap_or_else(|| Yardstick::new(book, BTreeMap::new()));
        // The league keeps a finished season's totals. Its splits are in the save alone.
        let stored;
        let split_book = if season == self.league.season {
            book
        } else {
            let read = self.save.stat_book(season, level);
            stored = read.map_err(|e| e.to_string())?;
            stored.as_ref().unwrap_or(book)
        };
        let splits: Vec<_> = (1..SPLIT_COUNT)
            .filter_map(|split| {
                let bat = split_book.player_bat_split(id, split);
                let pit = split_book.player_pit_split(id, split);
                (bat.pa > 0 || pit.bf > 0).then(|| {
                    let c = yard.split(book, id, split);
                    json!({
                        "name": split_name(split),
                        "batting": (bat.pa > 0).then(|| batting(&bat, &[], &c)),
                        "pitching": (pit.bf > 0).then(|| pitching(&pit, &c))
                    })
                })
            })
            .collect();
        let pitched = book.player_pit(id).g > 0;
        let (mut games, mut runs, mut thrown) =
            (Vec::new(), Streaks::default(), PitchBook::default());
        self.save
            .game_days(season, level, Some(&clubs), pitched, threads(), |day| {
                let line = game_line(&self.league, id, &day, &mut runs, &yard);
                games.extend(line);
                for (key, sum) in day.pitches.iter().filter(|(key, _)| key.0 == id) {
                    thrown.entry(*key).or_default().add(sum);
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(json!({
            "season": season, "level": level as u8, "splits": splits, "log": games,
            "streaks": streaks(&runs),
            "pitches": pitch_rows(&thrown).into_iter().map(|(_, row)| row).collect::<Vec<_>>()
        }))
    }
}

/// His line in one game, if he played in it, and the game's part in his streaks.
fn game_line(
    league: &League,
    id: PlayerId,
    day: &GameDay,
    runs: &mut Streaks,
    yard: &Yardstick,
) -> Option<Value> {
    let bat = day.batting.iter().find(|(player, ..)| *player == id);
    let pit = day.pitching.iter().find(|(player, ..)| *player == id);
    let club = bat.map(|b| b.1).or(pit.map(|p| p.1))?;
    if let Some((_, _, line)) = bat {
        runs.bat(day.row.day, line);
    }
    if let Some((_, _, line)) = pit {
        runs.pitch(day.row.day, line);
    }
    let home = club == day.row.home;
    let c = &yard.game(day.row.home);
    let [away_runs, home_runs] = day.row.runs;
    Some(json!({
        "game": day.row.game_id, "day": day.row.day, "home": home,
        "club": abbreviation(league, club),
        "against": abbreviation(league, if home { day.row.away } else { day.row.home }),
        "runs": if home { [home_runs, away_runs] } else { [away_runs, home_runs] },
        "batting": bat.filter(|b| b.2.pa > 0).map(|b| batting(&b.2, &[], c)),
        "pitching": pit.map(|p| pitching(&p.2, c))
    }))
}

fn streaks(s: &Streaks) -> Value {
    let one = |s: &Streak| json!({ "now": s.now, "best": s.best, "from": s.from, "to": s.to });
    json!({
        "hitting": one(&s.hitting), "onBase": one(&s.on_base), "scoreless": one(&s.scoreless)
    })
}

/// A row for each pitcher and pitch type, his most used first: averages in mph, rpm and inches.
fn pitch_rows(book: &PitchBook) -> Vec<(PlayerId, Value)> {
    let mut all: BTreeMap<PlayerId, u32> = BTreeMap::new();
    for ((id, _), sum) in book {
        *all.entry(*id).or_default() += sum.n;
    }
    let mut order: Vec<_> = book.iter().collect();
    order.sort_by_key(|((id, ty), sum)| (*id, std::cmp::Reverse(sum.n), *ty));
    order
        .into_iter()
        .map(|((id, ty), sum)| {
            let mean = |total: i64, n: u32| total as f64 / f64::from(n);
            let inches = |um: i64| number(mean(um, sum.tracked) / 25_400.0);
            let row = json!({
                "pitch": pitch_code(*ty), "n": sum.n, "share": percent(sum.n, all[id]),
                "mph": number(mean(sum.speed_mmps, sum.n) / 447.04),
                "rpm": number(mean(sum.spin_rpm, sum.n)),
                "rise": inches(sum.rise_um), "run": inches(sum.run_um),
                "whiffPct": percent(sum.whiffs, sum.swings)
            });
            (*id, row)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A league of two clubs after one season, from the test files of the save.
    fn browser(name: &str) -> (std::path::PathBuf, Browser) {
        let dir = std::env::temp_dir().join(format!("three-stats-{}-{name}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let packed = include_bytes!("../../tests/fixtures/scorer-v1.bbl.zst");
        let path = dir.join("league.bbl");
        std::fs::write(&path, zstd::decode_all(&packed[..]).unwrap()).unwrap();
        let browser = Browser::open(&path).unwrap();
        (dir, browser)
    }

    fn ask(browser: &Browser, request: Value) -> Result<Value, String> {
        browser.answer(&request.to_string())
    }

    fn total<'a>(rows: impl IntoIterator<Item = &'a Value>, key: &str) -> u64 {
        rows.into_iter().map(|r| r[key].as_u64().unwrap()).sum()
    }

    #[test]
    fn a_played_season_has_its_newspapers_without_a_history() {
        let (dir, browser) = browser("news");
        let page = |key: &str| ask(&browser, json!({ "do": "past", "page": key }));
        assert_eq!(page("news").unwrap()["key"], "winter1");
        let paper = page("issue1-1").unwrap();
        assert_eq!(paper["blocks"][0]["t"], "paper");
        assert!(page("issue1-999").is_err() && page("home").is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_tables_agree_with_each_other() {
        let (dir, browser) = browser("tables");
        let all = ask(&browser, json!({ "do": "stats", "season": 1, "level": 0 })).unwrap();
        let rows = |key: &str| all[key].as_array().unwrap();
        let (batting, pitching, clubs) = (rows("batting"), rows("pitching"), rows("clubs"));
        assert!(!batting.is_empty() && !rows("fielding").is_empty() && !rows("league").is_empty());
        for (key, club_key) in [
            ("hr", "hr"),
            ("k", "k"),
            ("bb", "bb"),
            ("h", "h"),
            ("r", "r"),
        ] {
            assert_eq!(total(batting, key), total(pitching, key), "{key}");
            assert_eq!(
                total(batting, key),
                total(clubs.iter().map(|c| &c["batting"]), club_key)
            );
        }
        // These games are from before the log said who made each out: no figure, not a zero.
        for row in rows("fielding") {
            assert!(
                row["putouts"].is_null() && row["errors"].is_null() && row["fieldingPct"].is_null()
            );
        }
        assert_eq!(total(clubs, "w"), all["games"].as_u64().unwrap());
        assert_eq!(total(clubs, "w"), total(clubs, "l"));
        let logs = ask(&browser, json!({ "do": "logs", "season": 1, "level": 0 })).unwrap();
        assert_eq!(logs["games"], all["games"]);
        let thrown = logs["pitches"].as_array().unwrap();
        assert_eq!(total(thrown, "n"), total(pitching, "pitches"));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_page_shows_only_the_measurements_that_everyone_may_see() {
        let (dir, browser) = browser("public");
        let all = ask(&browser, json!({ "do": "stats", "season": 1, "level": 0 })).unwrap();
        let people = all["measured"].as_array().unwrap();
        assert_eq!(people.len(), browser.league.people.len());
        let public = [
            "age",
            "arm",
            "bat",
            "club",
            "clubs",
            "extension",
            "fastball",
            "height",
            "id",
            "level",
            "name",
            "position",
            "sprint",
            "weight",
        ];
        for row in people {
            let mut keys: Vec<_> = row
                .as_object()
                .unwrap()
                .keys()
                .map(String::as_str)
                .collect();
            keys.sort_unstable();
            assert_eq!(keys, public);
            assert_ne!(row["bat"].is_null(), row["fastball"].is_null());
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_players_games_and_splits_add_up_to_his_season() {
        let (dir, browser) = browser("player");
        for level in [0, 1] {
            let all = ask(
                &browser,
                json!({ "do": "stats", "season": 1, "level": level }),
            )
            .unwrap();
            for (kind, key) in [("batting", "pa"), ("pitching", "bf")] {
                let rows = all[kind].as_array().unwrap();
                let most = rows.iter().max_by_key(|r| r[key].as_u64()).unwrap();
                let page =
                    json!({ "do": "player", "player": most["id"], "season": 1, "level": level });
                let page = ask(&browser, page).unwrap();
                assert_eq!(page["name"], most["name"]);
                let seasons = page["seasons"].as_array().unwrap();
                let season = seasons
                    .iter()
                    .find(|s| s["season"] == 1 && s["level"] == level);
                let season = &season.unwrap()[kind];
                let detail = &page["detail"];
                let games = detail["log"].as_array().unwrap().iter().map(|g| &g[kind]);
                let games: Vec<_> = games.filter(|g| !g.is_null()).collect();
                let hands = detail["splits"].as_array().unwrap().iter();
                let hands = hands.filter(|s| s["name"].as_str().unwrap().starts_with("vs"));
                let hands: Vec<_> = hands.map(|s| &s[kind]).filter(|s| !s.is_null()).collect();
                for stat in [key, "h", "hr", "bb", "k"] {
                    assert_eq!(season[stat], most[stat]);
                    assert_eq!(
                        total(games.iter().copied(), stat),
                        most[stat].as_u64().unwrap()
                    );
                    assert_eq!(
                        total(hands.iter().copied(), stat),
                        most[stat].as_u64().unwrap()
                    );
                }
                assert_eq!(
                    detail["pitches"].as_array().unwrap().is_empty(),
                    kind == "batting"
                );
            }
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_retired_player_keeps_his_page_and_grows_older() {
        let (dir, mut browser) = browser("retired");
        let league = &browser.league;
        let gone = league.alumni.iter().find(|(id, a)| {
            !league.people.contains_key(id) && a.last_season == 1 && a.age(league.season).is_some()
        });
        let id = *gone.expect("nobody retired after the season").0;
        let mut look = || {
            browser.league.season += 1;
            ask(
                &browser,
                json!({ "do": "player", "player": id, "season": 1, "level": 0 }),
            )
            .unwrap()
        };
        let (now, later) = (look(), look());
        assert_eq!(
            (&now["retired"], &now["club"], &now["measured"]),
            (&json!(1), &Value::Null, &Value::Null)
        );
        assert!(now["country"].is_string());
        assert_eq!(
            later["age"].as_i64().unwrap(),
            now["age"].as_i64().unwrap() + 1
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_wrong_request_gets_a_sentence() {
        let (dir, browser) = browser("wrong");
        for request in [
            json!({ "do": "stats", "season": 9, "level": 0 }),
            json!({ "do": "stats", "season": 1, "level": 3 }),
            json!({ "do": "stats", "level": 0 }),
            json!({ "do": "player", "player": 99_999_999, "season": 1, "level": 0 }),
            json!({ "do": "everything", "season": 1, "level": 0 }),
        ] {
            assert!(
                ask(&browser, request.clone()).unwrap_err().ends_with('.'),
                "{request}"
            );
        }
        assert!(browser.answer("nonsense").is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
