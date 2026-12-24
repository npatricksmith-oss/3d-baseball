use super::super::press::is_unfinished;
use super::super::{History, tell};
use super::copy::{PASTS, TURNS, TURNS_FIRST, TURNS_LAST, copy};
use super::desk::{Facts, fill};
use super::quotes::{Talk, quote, said};
use super::*;
use crate::honors::AwardKind;
use std::collections::BTreeSet;
use std::path::PathBuf;

/// A league of two clubs with one finished season, from the test files of the save.
fn played(name: &str) -> (PathBuf, Save, League) {
    let dir = std::env::temp_dir().join(format!("bbl-today-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let packed = include_bytes!("../../../tests/fixtures/scorer-v1.bbl.zst");
    let path = dir.join("league.bbl");
    std::fs::write(&path, zstd::decode_all(&packed[..]).unwrap()).unwrap();
    let (save, league) = Save::open(&path).unwrap();
    (dir, save, league)
}

/// A history in which every player of this small league has a past.
fn past(seed: u64, league: &League) -> History {
    let mut h = History::generate(seed);
    for (person, id) in h.people.iter_mut().rev().zip(league.people.keys()) {
        person.living = Some((*id, None));
    }
    h
}

fn room<'a>(save: &'a Save, league: &'a League, past: Option<&'a History>) -> Newsroom<'a> {
    Newsroom {
        save,
        league,
        past,
        mine: Some(1),
        threads: 2,
    }
}

/// Every text of a page, and the pages that it leads to.
fn read(page: &Page) -> (Vec<String>, BTreeSet<String>) {
    fn texts(v: &serde_json::Value, field: &str, out: &mut Vec<String>, to: &mut BTreeSet<String>) {
        match v {
            serde_json::Value::String(s) if field == "open" => drop(to.insert(s.clone())),
            serde_json::Value::String(s) => out.push(s.clone()),
            serde_json::Value::Array(a) => a.iter().for_each(|x| texts(x, field, out, to)),
            serde_json::Value::Object(o) => o.iter().for_each(|(k, x)| texts(x, k, out, to)),
            _ => {}
        }
    }
    let (mut out, mut to) = (Vec::new(), BTreeSet::new());
    texts(&serde_json::to_value(page).unwrap(), "", &mut out, &mut to);
    for b in &page.blocks {
        if let Block::Row { items } = b {
            to.extend(items.iter().map(|i| i.0.clone()));
        }
    }
    for s in &out {
        to.extend(
            s.split("[[")
                .skip(1)
                .map(|l| l.split('|').next().unwrap().to_string()),
        );
    }
    (out, to)
}

/// Open every page that the news leads to. All the links must work, and no text may show a
/// brace or an empty place.
fn walk(news: &Newsroom) -> BTreeMap<String, Page> {
    let mut seen = BTreeMap::new();
    let mut next = vec!["news".to_string()];
    while let Some(key) = next.pop() {
        if seen.contains_key(&key) {
            continue;
        }
        if let Some(id) = key.strip_prefix("card") {
            let id: u32 = id.parse().unwrap();
            assert_ne!(news.league.name_of(id), "", "{key}");
            continue;
        }
        let Some(page) = news.page(&key).unwrap() else {
            let past = news
                .past
                .unwrap_or_else(|| panic!("{key}: a link without a page"));
            assert!(past.page(&key).is_some(), "{key}: a link without a page");
            continue;
        };
        let (texts, to) = read(&page);
        for t in texts {
            let t = tell::plain(&t);
            assert!(
                !is_unfinished(&t) && !t.contains("[[") && !t.contains("]]"),
                "{key}: {t}"
            );
        }
        next.extend(to);
        seen.insert(key, page);
    }
    seen
}

#[test]
fn every_page_of_a_played_season_opens_with_and_without_a_history() {
    let (dir, save, league) = played("walk");
    let plain = walk(&room(&save, &league, None));
    let past = past(3, &league);
    let told = walk(&room(&save, &league, Some(&past)));
    for pages in [&plain, &told] {
        let all = |start: &str| pages.keys().filter(|k| k.starts_with(start)).count();
        assert!(all("news1-") > 0 && all("issue1-") > 0 && all("chat1-") > 0);
        assert!(pages.contains_key("winter1") && pages.contains_key("guest1-0"));
    }
    // The number of threads changes nothing, and wrong keys open nothing.
    let mut news = room(&save, &league, Some(&past));
    news.threads = 1;
    let month = told.keys().find(|k| k.starts_with("news1-")).unwrap();
    assert_eq!(news.page(month).unwrap().as_ref(), Some(&told[month]));
    for key in [
        "",
        "news0-0",
        "news1-7",
        "news9-1",
        "issue1",
        "issue1-0",
        "issue1-1-2",
        "issue1-999",
        "chat1-0",
        "chat1-199",
        "chat1-1-9",
        "winter2",
        "guest1-99",
        "newsx",
        "news1-1-1",
        "issue1-70000",
        "home",
        "p1",
    ] {
        assert!(news.page(key).unwrap().is_none(), "{key}");
    }
    std::fs::remove_dir_all(dir).unwrap();
}

/// A reader of the day after sees the same front page as a reader years later.
#[test]
fn a_front_page_knows_nothing_of_the_days_after_it() {
    let (dir, save, league) = played("then");
    let past = past(4, &league);
    let news = room(&save, &league, Some(&past));
    let whole = news.season(1).unwrap();
    let print = |season: &Season, day: u16, club| {
        let page = news.issue(season, day, club).unwrap()?;
        Some(serde_json::to_value(&page.blocks[0]).unwrap())
    };
    let mut days: Vec<u16> = whole.rows.iter().map(|r| r.day).collect();
    days.dedup();
    for day in days {
        let mut then = news.season(1).unwrap();
        then.closed = false;
        then.rows.retain(|r| r.day <= day);
        then.trades.retain(|t| t.day <= day);
        for s in &mut then.series {
            s.games
                .retain(|id| then.rows.iter().any(|r| r.game_id == *id));
            s.wins = [0, 0];
            for id in &s.games {
                let r = then.rows.iter().find(|r| r.game_id == *id).unwrap();
                let home = r.runs[1] > r.runs[0];
                s.wins[usize::from(home != (r.home == s.high))] += 1;
            }
        }
        then.series.retain(|s| !s.games.is_empty());
        for club in [None, Some(0), Some(1)] {
            let now = print(&then, day, club);
            assert!(
                now.is_some() && now == print(&whole, day, club),
                "day {day}"
            );
        }
    }
    std::fs::remove_dir_all(dir).unwrap();
}

/// A man who wins two prizes is in the winter edition with both, and gives one interview.
#[test]
fn the_winter_edition_has_every_prize() {
    let (dir, save, mut league) = played("prizes");
    let mvp = AwardKind::Mvp;
    let mut second = *league.awards.iter().find(|a| a.kind == mvp).unwrap();
    second.kind = AwardKind::Pitcher;
    league
        .awards
        .retain(|a| (a.league, a.kind) != (second.league, second.kind));
    league.awards.push(second);
    let news = room(&save, &league, None);
    let (texts, to) = read(&news.page("winter1").unwrap().unwrap());
    let main = [mvp, AwardKind::Pitcher, AwardKind::Rookie];
    let prizes: Vec<_> = league
        .awards
        .iter()
        .filter(|a| main.contains(&a.kind))
        .collect();
    for a in &prizes {
        let told = texts
            .iter()
            .filter(|t| t.contains(&format!("is the {}", a.kind.name())));
        let all = prizes.iter().filter(|b| b.kind == a.kind).count();
        assert_eq!(told.count(), all, "{:?}", a.kind);
    }
    let men: BTreeSet<_> = prizes.iter().map(|a| a.player).collect();
    let talks = to.iter().filter(|k| k.starts_with("guest1-")).count();
    assert_eq!(talks, men.len() + league.hall.len());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_new_league_has_warm_presses_and_no_news() {
    let league = League::new(5, 4, 6).unwrap();
    let dir = std::env::temp_dir().join(format!("bbl-today-{}-new", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let save = Save::create(&dir.join("league.bbl"), &league).unwrap();
    assert_eq!(walk(&room(&save, &league, None)).len(), 1);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn the_scoring_plays_add_up_to_the_final_score() {
    let (dir, save, league) = played("plays");
    let news = room(&save, &league, None);
    let season = news.season(1).unwrap();
    let games = news.games(&season, 1..=u16::MAX).unwrap();
    assert_eq!(
        games.values().map(Vec::len).sum::<usize>(),
        season.rows.len()
    );
    for g in games.values().flatten() {
        let mut sum = [0, 0];
        for s in &g.scores {
            sum[s.side] += s.runs;
            assert_eq!(sum, s.after);
            assert!(u32::from(s.inning) <= g.book.innings);
            // The man of the play is on that side.
            let lines = &g.book.batting[s.side];
            assert!(lines.iter().any(|b| b.player_id == s.by), "{s:?}");
        }
        assert_eq!(sum, g.row.runs.map(u32::from));
        let (s, before) = g.decider().unwrap();
        assert_eq!(s.side, g.winner);
        assert!(before[g.winner] <= before[1 - g.winner]);
        let (won, lost) = g.runs();
        assert!(won > lost && g.deficit() <= lost);
    }
    // The table after the last day is the one that the league keeps.
    let t = season.table(season.last_day());
    let regular = season.rows.iter().filter(|r| !r.playoff).count() as u32;
    assert_eq!(t.won.iter().sum::<u32>(), regular);
    assert_eq!(t.lost.iter().sum::<u32>(), regular);
    std::fs::remove_dir_all(dir).unwrap();
}

/// What the desk knows for a kind of story.
fn known(kind: Kind) -> Facts {
    use Kind::*;
    let mut keys = vec![
        "season", "games", "clubs", "a", "a.l", "A", "A.n", "A.c", "B", "B.n", "B.c", "n", "nw",
        "cup", "w", "l", "div", "divh",
    ];
    if kind == Trade {
        keys.extend(["gives", "gets", "b.l"]);
    } else {
        keys.extend([
            "sa", "sb", "s", "t", "all", "res", "resh", "inn", "def", "defw", "np", "line",
        ]);
    }
    if matches!(
        kind,
        Perfect | NoHitter | Together | Strikeouts | Gem | Duel | Arm
    ) {
        keys.extend(["k", "kw", "h", "hw", "hwh", "iph", "rw", "ipw"]);
    }
    if matches!(kind, FourHomers | ThreeHomers | Cycle | BigBat | Bat) {
        keys.extend(["hr", "hrw", "rbi", "rbiw"]);
    }
    if kind == Lost {
        keys.push("x.l");
    }
    if kind == WalkOff {
        keys.extend(["inning", "inningh", "did"]);
    }
    if matches!(kind, Champion | SeriesWon | Playoff) {
        keys.extend(["sname", "gno", "series", "stand"]);
    }
    keys.into_iter().map(|k| (k, "x".to_string())).collect()
}

#[test]
fn every_way_to_tell_a_story_has_its_facts() {
    for kind in Kind::ALL {
        let c = copy(kind);
        for text in [c.heads, c.decks, c.leads, c.ends].into_iter().flatten() {
            let out = fill(text, &known(kind));
            assert!(!out.contains(['{', '}']), "{kind:?}: {out}");
        }
        for (what, longest) in [(c.heads, 70), (c.decks, 80)] {
            assert!(
                what.iter().all(|t| t.len() <= longest),
                "{kind:?}: {what:?}"
            );
        }
    }
    let of = |keys: &[&'static str]| -> Facts { keys.iter().map(|k| (*k, "x".into())).collect() };
    let turn = of(&["W.n", "x", "xdid", "turn", "before"]);
    let past = of(&["a.l", "py", "pline"]);
    for (texts, facts) in [
        (TURNS, &turn),
        (TURNS_FIRST, &turn),
        (TURNS_LAST, &turn),
        (PASTS, &past),
    ] {
        for t in texts {
            assert!(!fill(t, facts).contains('{'), "{t}");
        }
    }
}

/// The desk gives each story the facts that [`known`] promises.
#[test]
fn the_desk_knows_what_the_stories_need() {
    let (dir, save, league) = played("facts");
    let news = room(&save, &league, None);
    let season = news.season(1).unwrap();
    let games = news.games(&season, 1..=u16::MAX).unwrap();
    let desk = news.desk(&season);
    let mut met = BTreeSet::new();
    for (day, games) in &games {
        for s in of_day(&season, *day, games) {
            met.insert(s.kind);
            let facts = desk.facts(*day, games, &s);
            for key in known(s.kind).keys() {
                assert!(facts.contains_key(key), "{:?}: {key}", s.kind);
            }
        }
    }
    use Kind::*;
    for kind in [Champion, Playoff, Opening, Arm, Bat, Lost] {
        assert!(met.contains(&kind), "{kind:?}");
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn everybody_has_something_to_say() {
    use Talk::*;
    for voice in 0..8 {
        for talk in [Feat, Day, Title, Down, Moved, Prize, Hall] {
            for k in 0..12 {
                for pitcher in [false, true] {
                    let q = quote(talk, voice, pitcher, k);
                    assert!(
                        q.ends_with(['.', '!', '?', '\'']) && !q.contains(['{', '“']),
                        "{q}"
                    );
                }
                assert_eq!(said(voice, k).matches("{}").count(), 1);
            }
        }
    }
}

#[test]
fn the_days_have_their_dates() {
    for (day, name) in [
        (1, "April 1"),
        (30, "April 30"),
        (31, "May 1"),
        (184, "October 1"),
    ] {
        assert_eq!(date(day), name);
    }
    for month in 0..7 {
        let days = days_of(month);
        assert!(month_of(*days.start()) == month);
        assert!(month == 0 || month_of(days.start() - 1) == month - 1);
    }
    assert_eq!(date(*days_of(6).start() + 31), "November 1");
}
