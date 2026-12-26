//! Tables of a league as CSV, for a spreadsheet (league-spec §9.10 item 3). Reading them never
//! changes a save: open it with [`Save::open_read_only`].
//!
//! The columns are what everyone in the league can see. A player's true ratings are not here
//! (§8). The transactions are the trades, with the cuts and signings that came with them, the
//! signings, cuts, renewals and draft picks, the call-ups, and the players who joined or left
//! the league. A save from before 2026-12-25 has no list of its earlier signings and cuts.

use crate::codec::Dec;
use crate::ledger::Kind as Deal;
use crate::money::{MILLION, Money};
use crate::parks::Yardstick;
use crate::player::{Player, PlayerId, TeamId};
use crate::save::{Save, SaveError};
use crate::schedule::is_farm;
use crate::season::League;
use crate::statbook::{Book, Kind, Level, STATS, bat_value, pit_value};
use crate::trade::Item;
use bb_observe::{Bats, Hand};
use bb_stats::line::{BatLine, FldLine, PitLine};
use rusqlite::params;

/// A table that can be exported.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Table {
    /// One row for each batter, club and level of play.
    Batting,
    /// One row for each pitcher, club and level of play.
    Pitching,
    /// Every game played, both levels.
    Games,
    Transactions,
    /// Everyone who was in the league that season.
    Players,
}

impl Table {
    pub const ALL: [Table; 5] = [
        Table::Batting,
        Table::Pitching,
        Table::Games,
        Table::Transactions,
        Table::Players,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Table::Batting => "batting",
            Table::Pitching => "pitching",
            Table::Games => "games",
            Table::Transactions => "transactions",
            Table::Players => "players",
        }
    }
}

/// CSV text: commas, `\r\n`, and quotes only where a cell needs them (RFC 4180).
struct Csv(String);

impl Csv {
    fn new(header: &str) -> Csv {
        Csv(header.to_string() + "\r\n")
    }

    fn row(&mut self, cells: impl IntoIterator<Item = String>) {
        for (i, cell) in cells.into_iter().enumerate() {
            if i > 0 {
                self.0.push(',');
            }
            if cell.contains([',', '"', '\r', '\n']) {
                self.0 += &format!("\"{}\"", cell.replace('"', "\"\""));
            } else {
                self.0 += &cell;
            }
        }
        self.0 += "\r\n";
    }
}

/// A count as it is, a rate to three digits, and nothing for a rate that does not exist (the
/// earned run average of a pitcher who got nobody out).
fn number(value: f64, digits: usize) -> String {
    match (value.is_finite(), digits) {
        (false, _) => String::new(),
        (true, 0) => format!("{value:.0}"),
        (true, _) => format!("{value:.3}"),
    }
}

/// The name a counter has in the statistics tables; `None`: it means nothing by itself.
fn column(counter: &'static str) -> Option<&'static str> {
    match counter {
        "d2" => Some("2b"),
        "d3" => Some("3b"),
        // Sums of speeds: the averages are there as "ev" and "velo".
        "ev_dms" | "fbv_dms" => None,
        // Not counted yet (`PitLine`).
        "sv" | "hld" => None,
        other => Some(other),
    }
}

/// The counters of a line under their names, then the statistics made from them. A batter's
/// strikeouts are "so" in the statistics tables and a pitcher's are "k".
struct Columns {
    counters: Vec<(usize, &'static str)>,
    rates: Vec<(&'static str, usize)>,
}

impl Columns {
    fn of(kind: Kind, fields: &[&'static str]) -> Columns {
        let counters: Vec<_> = fields
            .iter()
            .enumerate()
            .filter_map(|(i, f)| Some((i, column(f)?)))
            .map(|(i, name)| match (kind, name) {
                (Kind::Bat, "k") => (i, "so"),
                _ => (i, name),
            })
            .collect();
        let rates = STATS
            .iter()
            .filter(|s| s.kind == kind && counters.iter().all(|(_, name)| *name != s.key))
            .map(|s| (s.key, s.digits))
            .collect();
        Columns { counters, rates }
    }

    fn header(&self) -> String {
        let names = self.counters.iter().map(|(_, name)| *name);
        let names: Vec<_> = names
            .chain(self.rates.iter().map(|(key, _)| *key))
            .collect();
        "season,level,player_id,player,age,position,club,".to_string() + &names.join(",")
    }

    fn cells(&self, values: &[u32], rate: impl Fn(&str) -> f64) -> Vec<String> {
        let counters = self.counters.iter().map(|(i, _)| values[*i].to_string());
        let rates = self
            .rates
            .iter()
            .map(|(key, digits)| number(rate(key), *digits));
        counters.chain(rates).collect()
    }
}

/// A player as the save keeps him for good, also after he left.
struct Man {
    player: Player,
    /// The last season he was in the league, if he left.
    left: Option<i32>,
}

fn everyone(save: &Save) -> Result<Vec<Man>, SaveError> {
    let mut q = save
        .conn()
        .prepare("SELECT identity, left_season FROM player ORDER BY id")?;
    let rows = q.query_map([], |r| Ok((r.get::<_, Vec<u8>>(0)?, r.get(1)?)))?;
    rows.map(|row| {
        let (identity, left) = row?;
        let player = Player::decode(&mut Dec::new(&identity))?;
        Ok(Man { player, left })
    })
    .collect()
}

fn abbr(league: &League, club: TeamId) -> String {
    let team = league.teams.get(usize::from(club));
    team.map_or_else(String::new, |t| t.abbr.clone())
}

/// A sum in dollars.
fn dollars(m: Money) -> String {
    (u64::from(m) * 1_000_000 / u64::from(MILLION)).to_string()
}

/// `table` of `season` as CSV text. A season that has not begun has only its header.
pub fn csv(save: &Save, league: &League, season: i32, table: Table) -> Result<String, SaveError> {
    match table {
        Table::Batting => lines(save, league, season, Kind::Bat),
        Table::Pitching => lines(save, league, season, Kind::Pit),
        Table::Games => games(save, league, season),
        Table::Transactions => transactions(save, league, season),
        Table::Players => players(save, league, season),
    }
}

fn books(save: &Save, season: i32) -> Result<Vec<(Level, Book)>, SaveError> {
    let mut found = Vec::new();
    for level in Level::ALL {
        found.extend(save.stat_book(season, level)?.map(|book| (level, book)));
    }
    Ok(found)
}

fn lines(save: &Save, league: &League, season: i32, kind: Kind) -> Result<String, SaveError> {
    let columns = Columns::of(
        kind,
        if kind == Kind::Bat {
            BatLine::FIELDS
        } else {
            PitLine::FIELDS
        },
    );
    let mut out = Csv::new(&columns.header());
    let men = everyone(save)?;
    let mut row = |level: Level, id: PlayerId, club: TeamId, cells: Vec<String>| {
        let man = men.binary_search_by_key(&id, |m| m.player.id);
        let man = man.ok().map(|i| &men[i].player);
        let who = [
            season.to_string(),
            level.name().to_string(),
            id.to_string(),
            league.name_of(id),
            man.map_or_else(String::new, |p| p.age(season).to_string()),
            man.map_or_else(String::new, |p| p.role.code().to_string()),
            abbr(league, club),
        ];
        out.row(who.into_iter().chain(cells));
    };
    for (level, book) in books(save, season)? {
        let yard = league
            .yardstick(season, level)
            .unwrap_or_else(|| Yardstick::new(&book, Default::default()));
        if kind == Kind::Bat {
            for (&(id, club), b) in &book.bat {
                let c = yard.club(club);
                // A pitcher or a late fielder who neither batted nor ran has no batting line.
                if b.pa + b.r + b.sb + b.cs + b.pickoffs == 0 {
                    continue;
                }
                let fld = book.fld.range((id, club, 0)..=(id, club, u8::MAX));
                let fld: Vec<(u8, FldLine)> = fld.map(|(k, f)| (k.2, *f)).collect();
                let rate = |key: &str| bat_value(key, b, &fld, &c);
                row(level, id, club, columns.cells(&b.values(), rate));
            }
        } else {
            for (&(id, club), p) in &book.pit {
                let c = yard.club(club);
                let rate = |key: &str| pit_value(key, p, &c);
                row(level, id, club, columns.cells(&p.values(), rate));
            }
        }
    }
    Ok(out.0)
}

fn games(save: &Save, league: &League, season: i32) -> Result<String, SaveError> {
    let mut out = Csv::new(
        "season,game_id,level,day,away,home,runs_away,runs_home,innings,starter_away,starter_home",
    );
    let mut q = save.conn().prepare(
        "SELECT game_id, playoff, day, away, home, runs_away, runs_home, innings, starter_away, starter_home
         FROM game_result WHERE season = ?1 ORDER BY game_id",
    )?;
    let mut rows = q.query(params![season])?;
    while let Some(r) = rows.next()? {
        let id: u32 = r.get(0)?;
        let level = match (is_farm(id), r.get(1)?) {
            (true, _) => Level::Farm,
            (false, true) => Level::Post,
            (false, false) => Level::Big,
        };
        let count = |i: usize| r.get::<_, u32>(i).map(|n| n.to_string());
        out.row([
            season.to_string(),
            id.to_string(),
            level.name().to_string(),
            count(2)?,
            abbr(league, r.get(3)?),
            abbr(league, r.get(4)?),
            count(5)?,
            count(6)?,
            count(7)?,
            league.name_of(r.get(8)?),
            league.name_of(r.get(9)?),
        ]);
    }
    Ok(out.0)
}

fn transactions(save: &Save, league: &League, season: i32) -> Result<String, SaveError> {
    let mut out = Csv::new("season,after_day,type,player_id,player,from,to");
    // A draft pick has no player number.
    let mut row = |day: String, what: &str, who: Item, from: String, to: String| {
        let (id, name) = match who {
            Item::Player(id) => (id.to_string(), league.name_of(id)),
            Item::Pick(p) => (
                String::new(),
                format!("{} {}", abbr(league, p.club), p.name()),
            ),
        };
        out.row([
            season.to_string(),
            day,
            what.to_string(),
            id,
            name,
            from,
            to,
        ]);
    };
    let free = || "free agent".to_string();
    let club = |t: TeamId| abbr(league, t);
    let men = everyone(save)?;
    // Season 1 has the league's first players, who all came at once.
    for man in men
        .iter()
        .filter(|m| season > 1 && m.player.class_season == season)
    {
        row(
            "0".into(),
            "joined the league",
            Item::Player(man.player.id),
            String::new(),
            String::new(),
        );
    }
    for t in save.trades(season)? {
        let day = t.day.to_string();
        let (a, b) = (t.offer.a, t.offer.b);
        let o = &t.offer;
        for (ids, picks, from, to) in [
            (&o.a_gives, &o.a_picks, a, b),
            (&o.b_gives, &o.b_picks, b, a),
        ] {
            let ids = ids.iter().map(|id| Item::Player(*id));
            for good in ids.chain(picks.iter().map(|p| Item::Pick(*p))) {
                row(day.clone(), "trade", good, club(from), club(to));
            }
        }
        for (from, id) in &t.cut {
            row(day.clone(), "cut", Item::Player(*id), club(*from), free());
        }
        for (to, id) in &t.signed {
            row(day.clone(), "signed", Item::Player(*id), free(), club(*to));
        }
    }
    for x in save.ledger(season)? {
        // It counts from its day, so it was made after the day before.
        let day = x.day.saturating_sub(1).to_string();
        let own = || club(x.club);
        let (what, from, to) = match x.kind {
            Deal::Signed => ("signed", free(), own()),
            Deal::Released => ("cut", own(), free()),
            Deal::Kept => ("kept", own(), own()),
            Deal::LetGo => ("let go", own(), free()),
            Deal::Drafted => ("drafted", String::new(), own()),
        };
        row(day, what, Item::Player(x.player), from, to);
    }
    let farm = |t: TeamId| format!("{} farm", club(t));
    for m in save.moves(season)? {
        // It counts from its day, so it was made after the day before.
        let day = m.day.saturating_sub(1).to_string();
        row(
            day.clone(),
            "called up",
            Item::Player(m.up),
            farm(m.club),
            club(m.club),
        );
        row(
            day,
            "sent down",
            Item::Player(m.down),
            club(m.club),
            farm(m.club),
        );
    }
    for man in men.iter().filter(|m| m.left == Some(season)) {
        let last = "end".to_string();
        row(
            last,
            "left the league",
            Item::Player(man.player.id),
            String::new(),
            String::new(),
        );
    }
    Ok(out.0)
}

fn players(save: &Save, league: &League, season: i32) -> Result<String, SaveError> {
    let mut out = Csv::new(
        "season,player_id,player,position,bats,throws,country,age,first_season,last_season,club,level,salary,signed_through",
    );
    let books = books(save, season)?;
    let here = |m: &&Man| m.player.class_season <= season && m.left.is_none_or(|l| l >= season);
    for Man { player, left } in everyone(save)?.iter().filter(here) {
        let id = player.id;
        // The save knows today's rosters and contracts. For a finished season it knows whom
        // each player played for.
        let (club, level, contract) = if season == league.season {
            let club = league.clubs.iter().position(|ids| ids.contains(&id));
            let level = match club {
                Some(c) if league.active[c].contains(&id) => "active",
                Some(_) => "farm",
                None => "free agent",
            };
            let club = club.map_or_else(String::new, |c| league.teams[c].abbr.clone());
            (club, level, league.books.contracts.get(&id))
        } else {
            let clubs = books.iter().flat_map(|(_, book)| book.clubs_of(id));
            let clubs: std::collections::BTreeSet<TeamId> = clubs.collect();
            let clubs: Vec<String> = clubs.into_iter().map(|c| abbr(league, c)).collect();
            (clubs.join(" "), "", None)
        };
        out.row([
            season.to_string(),
            id.to_string(),
            player.full_name(),
            player.role.code().to_string(),
            match player.bats {
                Bats::Left => "L",
                Bats::Right => "R",
                Bats::Switch => "S",
            }
            .to_string(),
            match player.throws {
                Hand::Left => "L",
                Hand::Right => "R",
            }
            .to_string(),
            league.nationality(player).name().to_string(),
            player.age(season).to_string(),
            player.class_season.to_string(),
            left.map_or_else(String::new, |s| s.to_string()),
            club,
            level.to_string(),
            contract.map_or_else(String::new, |c| dollars(c.salary)),
            contract.map_or_else(String::new, |c| c.last().to_string()),
        ]);
    }
    Ok(out.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};

    #[test]
    fn a_cell_is_quoted_only_where_it_must_be() {
        let mut out = Csv::new("a,b,c");
        out.row(["plain", "one, two", "a \"b\""].map(String::from));
        assert_eq!(out.0, "a,b,c\r\nplain,\"one, two\",\"a \"\"b\"\"\"\r\n");
        assert_eq!(number(f64::INFINITY, 2) + &number(f64::NAN, 0), "");
        assert_eq!([number(0.3126, 3), number(7.0, 0)], ["0.313", "7"]);
    }

    /// The rows of a table by column. No name in this league needs a quote.
    fn read(text: &str) -> Vec<BTreeMap<String, String>> {
        assert!(!text.contains('"'));
        let mut lines = text.split_terminator("\r\n").map(|l| l.split(','));
        let header: Vec<String> = lines.next().unwrap().map(String::from).collect();
        let unique: BTreeSet<_> = header.iter().collect();
        assert_eq!(unique.len(), header.len(), "{header:?}");
        let row = |cells: std::str::Split<char>| {
            let cells: Vec<String> = cells.map(String::from).collect();
            assert_eq!(cells.len(), header.len());
            header.iter().cloned().zip(cells).collect()
        };
        lines.map(row).collect()
    }

    #[test]
    fn every_table_agrees_with_the_games_and_leaves_the_save_alone() {
        // A finished season, its winter and the next season's start (`statstore` tests).
        let dir = std::env::temp_dir().join(format!("bbl-export-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("league.bbl");
        let fixture = std::fs::read("tests/fixtures/scorer-v1.bbl.zst").unwrap();
        let bytes = zstd::decode_all(&fixture[..]).unwrap();
        std::fs::write(&file, &bytes).unwrap();
        let (save, league) = Save::open_read_only(&file).unwrap();
        assert_eq!(league.season, 2);
        let table = |season, table| read(&csv(&save, &league, season, table).unwrap());
        let of = |rows: &[BTreeMap<String, String>], level: Level, column: &str| -> u32 {
            let rows = rows.iter().filter(|r| r["level"] == level.name());
            rows.map(|r| r[column].parse::<u32>().unwrap()).sum()
        };

        let [games, batting, pitching] =
            [Table::Games, Table::Batting, Table::Pitching].map(|t| table(1, t));
        assert_eq!(games.len(), save.game_rows(1, None).unwrap().len());
        for level in Level::ALL {
            let runs = of(&games, level, "runs_away") + of(&games, level, "runs_home");
            let played = of(&games, level, "innings");
            assert_eq!(of(&batting, level, "r"), runs, "{}", level.name());
            assert_eq!(of(&pitching, level, "r"), runs);
            assert_eq!(of(&batting, level, "so"), of(&pitching, level, "k"));
            assert_eq!(of(&batting, level, "2b"), of(&pitching, level, "2b"));
            assert_eq!(played == 0, of(&pitching, level, "outs") == 0);
        }
        for r in batting.iter().chain(&pitching) {
            for (key, value) in r.iter().filter(|(k, _)| k.ends_with("war") || *k == "avg") {
                assert!(value.parse::<f64>().unwrap().is_finite(), "{key}");
            }
        }

        // Everyone who played is in the list, with the name that the tables use.
        let players = table(1, Table::Players);
        let names: BTreeMap<_, _> = players
            .iter()
            .map(|p| (&p["player_id"], &p["player"]))
            .collect();
        assert_eq!(names.len(), players.len());
        for r in batting.iter().chain(&pitching) {
            assert_eq!(names[&r["player_id"]], &r["player"]);
        }
        // The winter is in the transactions: who left after season 1 and who came for season 2.
        let kinds = |rows: &[BTreeMap<String, String>], kind: &str| -> BTreeSet<String> {
            let rows = rows.iter().filter(|r| r["type"] == kind);
            rows.map(|r| r["player_id"].clone()).collect()
        };
        let left = kinds(&table(1, Table::Transactions), "left the league");
        let new = kinds(&table(2, Table::Transactions), "joined the league");
        assert!(!left.is_empty() && !new.is_empty());
        let now = table(2, Table::Players);
        let ids = |rows: &[BTreeMap<String, String>]| -> BTreeSet<String> {
            rows.iter().map(|r| r["player_id"].clone()).collect()
        };
        let stayed = &ids(&players) - &left;
        assert_eq!(ids(&now), &stayed | &new);
        assert_eq!(now.len(), league.people.len());
        // Every club player has a contract, and only he.
        for p in &now {
            assert_eq!(p["level"] == "free agent", p["salary"].is_empty());
            assert_eq!(p["club"].is_empty(), p["salary"].is_empty());
        }
        assert!(table(2, Table::Games).is_empty() && table(2, Table::Batting).is_empty());
        drop(save);
        assert!(std::fs::read(&file).unwrap() == bytes);
    }
}
