//! The stats engine's numbers for the league screens (stats-engine-spec §7): OPS+, wRC+,
//! ERA+, FIP, wins above replacement, a club's totals, a player's seasons and his splits.
//! Every number comes from `bb_league::statbook` (the engine's own functions); nothing is
//! computed here but the shape of the JSON. Statistics are public, so none of it depends on the
//! scouting fog.
use bb_league::{
    player::{PlayerId, TeamId},
    season::League,
    statbook::{
        Book, Level, QUALIFY_INNINGS, QUALIFY_PA, bat_value, pit_value, split_name,
    },
};
use bb_stats::{
    line::{BatLine, PitLine},
    rates::{self, Constants},
};
use serde_json::{Map, Value, json};

/// The three periods of a player's JSON, and the book each one reads.
pub const PERIODS: [(&str, Level); 3] = [
    ("season", Level::Big),
    ("farm", Level::Farm),
    ("post", Level::Post),
];

/// A number for the screens. A finite one is a number. A rate that is infinite (ERA+ of a
/// pitcher who allowed no earned run) is the text "inf", which the client prints and ranks
/// first or last by the statistic. One that does not exist (NaN) is left out, and the screen
/// prints a dash.
pub(crate) fn put(obj: &mut Map<String, Value>, key: &str, x: f64) {
    if x.is_finite() {
        obj.insert(key.into(), json!(x));
    } else if x.is_infinite() {
        obj.insert(key.into(), json!(if x > 0.0 { "inf" } else { "-inf" }));
    }
}

fn put_all(
    obj: &mut Map<String, Value>,
    keys: &[(&str, &str)],
    mut value: impl FnMut(&str) -> f64,
) {
    for (json_key, key) in keys {
        put(obj, json_key, value(key));
    }
}

/// The columns of the advanced batting table: the screen's key, the engine's key.
pub const BAT_KEYS: [(&str, &str); 12] = [
    ("OPS+", "ops+"),
    ("wRC+", "wrc+"),
    ("wOBA", "woba"),
    ("ISO", "iso"),
    ("BABIP", "babip"),
    ("K%", "k%"),
    ("BB%", "bb%"),
    ("wRAA", "wraa"),
    ("BsR", "bsr"),
    ("EV", "ev"),
    ("HH%", "hard%"),
    ("WAR", "war"),
];

/// The columns of the advanced pitching table.
pub const PIT_KEYS: [(&str, &str); 11] = [
    ("ERA", "era"),
    ("ERA+", "era+"),
    ("FIP", "fip"),
    ("WHIP", "whip"),
    ("K/9", "k/9"),
    ("BB/9", "bb/9"),
    ("HR/9", "hr/9"),
    ("K%", "pk%"),
    ("BB%", "pbb%"),
    ("oAVG", "oavg"),
    ("WAR", "pwar"),
];

fn bat_adv(book: &Book, id: PlayerId, c: &Constants, games: f64) -> Option<Value> {
    let b = book.player_bat(id);
    if b.pa == 0 {
        return None;
    }
    let fld = book.player_fld(id);
    let mut o = Map::new();
    o.insert("G".into(), json!(b.g));
    o.insert("PA".into(), json!(b.pa));
    put_all(&mut o, &BAT_KEYS, |k| bat_value(k, &b, &fld, c));
    o.insert(
        "qualified".into(),
        json!(b.pa as f64 >= QUALIFY_PA * games),
    );
    Some(Value::Object(o))
}

pub(crate) fn pit_adv(book: &Book, id: PlayerId, c: &Constants, games: f64) -> Option<Value> {
    let p = book.player_pit(id);
    if p.bf == 0 {
        return None;
    }
    let mut o = Map::new();
    o.insert("G".into(), json!(p.g));
    o.insert("IP".into(), json!(rates::innings_text(p.outs)));
    put_all(&mut o, &PIT_KEYS, |k| pit_value(k, &p, c));
    o.insert(
        "qualified".into(),
        json!(rates::innings(&p) >= QUALIFY_INNINGS * games),
    );
    Some(Value::Object(o))
}

/// A player's advanced lines for the three periods, to merge into each period's object of the
/// snapshot: `{"season":{"batAdv":..,"pitAdv":..},"farm":..,"post":..}`. `books` is
/// [`books`], made once for the whole snapshot.
pub fn player_periods(books: &[Option<PeriodBook<'_>>; 3], id: PlayerId) -> [Value; 3] {
    [0, 1, 2].map(|i| {
        let mut o = Map::new();
        if let Some(pb) = &books[i] {
            let games = pb.book.clubs_of(id).iter().map(|t| pb.book.team_games.get(t).copied().unwrap_or(0)).max().unwrap_or(0) as f64;
            if let Some(v) = bat_adv(pb.book, id, &pb.constants, games) {
                o.insert("batAdv".into(), v);
            }
            if let Some(v) = pit_adv(pb.book, id, &pb.constants, games) {
                o.insert("pitAdv".into(), v);
            }
        }
        Value::Object(o)
    })
}

/// A book and its league constants, made once for a snapshot.
pub struct PeriodBook<'a> {
    pub book: &'a Book,
    pub constants: Constants,
    teams: Vec<bb_league::statbook::TeamRow>,
}

pub fn books(l: &League) -> [Option<PeriodBook<'_>>; 3] {
    PERIODS.map(|(_, level)| {
        l.stat_book(l.season, level).map(|book| PeriodBook {
            constants: book.constants(),
            teams: l.stat_teams(l.season, level).unwrap_or_default(),
            book,
        })
    })
}

/// A club's totals for the club table of the Stats screen: counts, rates, OPS+ and ERA+ of the
/// whole club, defensive efficiency, and the wins above replacement of its hitters and of its
/// pitchers (each one's own, added up: those the player screens show, a hitter with a plate
/// appearance and a pitcher who faced a batter).
pub fn team_periods(books: &[Option<PeriodBook<'_>>; 3], team: TeamId) -> Value {
    let mut out = Map::new();
    for (i, (name, _)) in PERIODS.iter().enumerate() {
        let Some(pb) = &books[i] else {
            continue;
        };
        let Some(row) = pb.teams.iter().find(|r| r.team == team) else {
            continue;
        };
        if row.games == 0 {
            continue;
        }
        let (c, book) = (&pb.constants, pb.book);
        let (b, p) = (&row.bat, &row.pit);
        let mut o = Map::new();
        o.insert("G".into(), json!(row.games));
        for (key, n) in [("R", b.r), ("H", b.h), ("HR", b.hr), ("BB", b.bb), ("K", b.k), ("RA", p.r), ("SB", b.sb)] {
            o.insert(key.into(), json!(n));
        }
        put_all(
            &mut o,
            &[("AVG", "avg"), ("OBP", "obp"), ("SLG", "slg"), ("OPS", "ops"), ("OPS+", "ops+"), ("wRC+", "wrc+"), ("wOBA", "woba")],
            |k| bat_value(k, b, &[], c),
        );
        put_all(
            &mut o,
            &[("ERA", "era"), ("ERA+", "era+"), ("FIP", "fip"), ("WHIP", "whip"), ("K/9", "k/9"), ("BB/9", "bb/9")],
            |k| pit_value(k, p, c),
        );
        put(&mut o, "DER", row.der);
        let bat_war: f64 = book
            .bat
            .iter()
            .filter(|((_, t), line)| *t == team && line.pa > 0)
            .map(|((id, t), line)| {
                let fld: Vec<_> = book.fld.range((*id, *t, 0)..=(*id, *t, u8::MAX)).map(|(k, f)| (k.2, *f)).collect();
                rates::batter_war(line, &fld, c).war
            })
            .sum();
        let pit_war: f64 = book.pit.iter().filter(|((_, t), line)| *t == team && line.bf > 0).map(|(_, line)| rates::pitcher_war(line, c)).sum();
        put(&mut o, "bWAR", bat_war);
        put(&mut o, "pWAR", pit_war);
        put(&mut o, "WAR", bat_war + pit_war);
        out.insert((*name).into(), Value::Object(o));
    }
    Value::Object(out)
}

// ---- A player's page: his seasons, his career and the splits of the season in progress -------

fn level_label(level: Level) -> &'static str {
    match level {
        Level::Big => "Season",
        Level::Post => "Playoffs",
        Level::Farm => "Farm",
    }
}

fn row_bat(b: &BatLine, c: &Constants, adj: &bb_league::statbook::Adjusted, war: f64) -> Value {
    let mut o = Map::new();
    for (key, n) in [("G", b.g), ("PA", b.pa), ("AB", b.ab), ("R", b.r), ("H", b.h), ("HR", b.hr), ("RBI", b.rbi), ("BB", b.bb), ("K", b.k), ("SB", b.sb)] {
        o.insert(key.into(), json!(n));
    }
    put_all(&mut o, &[("AVG", "avg"), ("OBP", "obp"), ("SLG", "slg"), ("OPS", "ops")], |k| bat_value(k, b, &[], c));
    put(&mut o, "OPS+", adj.ops_plus);
    put(&mut o, "wRC+", adj.wrc_plus);
    put(&mut o, "wOBA", adj.woba);
    put(&mut o, "WAR", war);
    Value::Object(o)
}

fn row_pit(p: &PitLine, c: &Constants, adj: &bb_league::statbook::Adjusted, war: f64) -> Value {
    let mut o = Map::new();
    for (key, n) in [("G", p.g), ("GS", p.gs), ("W", p.w), ("L", p.l), ("SV", p.sv), ("H", p.h), ("R", p.r), ("HR", p.hr), ("BB", p.bb), ("K", p.k)] {
        o.insert(key.into(), json!(n));
    }
    o.insert("IP".into(), json!(rates::innings_text(p.outs)));
    put_all(&mut o, &[("ERA", "era"), ("WHIP", "whip"), ("oAVG", "oavg"), ("K/9", "k/9"), ("BB/9", "bb/9")], |k| pit_value(k, p, c));
    put(&mut o, "ERA+", adj.era_plus);
    put(&mut o, "FIP", adj.fip);
    put(&mut o, "WAR", war);
    Value::Object(o)
}

/// A player's page for the card: `rows` (each season at each level; a player with two clubs
/// has a row for each and one for both), `career` (the totals by level) and `splits` (the
/// season in progress, big-league level).
pub fn player_page(l: &League, id: PlayerId) -> Value {
    let page = l.stat_player(id);
    let abbr = |t: Option<TeamId>, clubs: usize| match t {
        Some(t) => l.teams.get(t as usize).map_or("-".to_string(), |x| x.abbr.clone()),
        None => bb_league::statbook::clubs_label(clubs),
    };
    let row = |r: &bb_league::statbook::CareerRow, career: bool| {
        let mut o = Map::new();
        o.insert("season".into(), json!(r.season));
        o.insert("career".into(), json!(career));
        o.insert("level".into(), json!(level_label(r.level)));
        o.insert("team".into(), json!(if career { String::new() } else { abbr(r.team, r.clubs) }));
        if let Some(age) = r.age {
            o.insert("age".into(), json!(age));
        }
        if r.bat.pa > 0 {
            o.insert("bat".into(), row_bat(&r.bat, &r.constants, &r.adjusted, r.war.war));
        }
        if r.pit.bf > 0 {
            o.insert("pit".into(), row_pit(&r.pit, &r.constants, &r.adjusted, r.pitching_war));
        }
        Value::Object(o)
    };
    let rows: Vec<_> = page.rows.iter().map(|r| row(r, false)).filter(|v| v.get("bat").is_some() || v.get("pit").is_some()).collect();
    let career: Vec<_> = page.career.iter().map(|r| row(r, true)).filter(|v| v.get("bat").is_some() || v.get("pit").is_some()).collect();
    // The splits are measured against the season's big-league averages.
    let constants = l.stat_book(l.season, Level::Big).map(Book::constants);
    let splits: Vec<_> = constants
        .map(|c| {
            page.splits
                .iter()
                .map(|(s, b, p)| {
                    let mut o = Map::new();
                    o.insert("name".into(), json!(split_name(*s)));
                    if b.pa > 0 {
                        let mut bat = Map::new();
                        for (key, n) in [("PA", b.pa), ("AB", b.ab), ("H", b.h), ("HR", b.hr), ("RBI", b.rbi), ("BB", b.bb), ("K", b.k)] {
                            bat.insert(key.into(), json!(n));
                        }
                        put_all(&mut bat, &[("AVG", "avg"), ("OBP", "obp"), ("SLG", "slg"), ("OPS", "ops"), ("OPS+", "ops+"), ("wOBA", "woba")], |k| bat_value(k, b, &[], &c));
                        o.insert("bat".into(), Value::Object(bat));
                    }
                    if p.bf > 0 {
                        let mut pit = Map::new();
                        for (key, n) in [("BF", p.bf), ("H", p.h), ("R", p.r), ("HR", p.hr), ("BB", p.bb), ("K", p.k)] {
                            pit.insert(key.into(), json!(n));
                        }
                        pit.insert("IP".into(), json!(rates::innings_text(p.outs)));
                        put_all(&mut pit, &[("ERA", "era"), ("ERA+", "era+"), ("WHIP", "whip"), ("oAVG", "oavg"), ("K/9", "k/9")], |k| pit_value(k, p, &c));
                        o.insert("pit".into(), Value::Object(pit));
                    }
                    Value::Object(o)
                })
                .filter(|v| v.get("bat").is_some() || v.get("pit").is_some())
                .collect()
        })
        .unwrap_or_default();
    json!({"schema":1,"id":id,"name":page.name,"rows":rows,"career":career,"splits":splits})
}
