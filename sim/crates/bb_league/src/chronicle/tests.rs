use super::*;
use crate::season::League;
use pages::{Block, Page};

/// The rules hold for every history, so each test looks at several.
const SEEDS: [u64; 3] = [1, 2, 42];

/// Every text of a page: where it stands ("open" and "key" are keys of pages), and what it says.
fn texts(v: &serde_json::Value, field: &str, see: &mut impl FnMut(&str, &str)) {
    match v {
        serde_json::Value::String(s) => see(field, s),
        serde_json::Value::Array(a) => a.iter().for_each(|x| texts(x, field, see)),
        serde_json::Value::Object(o) => o.iter().for_each(|(k, x)| texts(x, k, see)),
        _ => {}
    }
}

fn links(text: &str) -> impl Iterator<Item = String> + '_ {
    text.match_indices("[[")
        .map(|(i, _)| text[i + 2..].split('|').next().unwrap().to_string())
}

/// Every page that a reader can reach: by a search for a person, or by a link from the front.
fn walk(h: &History) -> Vec<Page> {
    let mut seen = std::collections::BTreeSet::new();
    let mut out = Vec::new();
    let mut next: Vec<String> = [
        "home", "talks", "hall", "seasons", "clubs", "people", "records", "legends",
    ]
    .map(String::from)
    .into();
    next.extend((FIRST_YEAR..=LAST_YEAR).map(|y| format!("papers{y}")));
    next.extend((0..h.people.len()).map(|i| format!("p{i}")));
    while let Some(key) = next.pop() {
        if !seen.insert(key.clone()) {
            continue;
        }
        let page = h
            .page(&key)
            .unwrap_or_else(|| panic!("a link leads to {key}, and there is no such page"));
        for b in &page.blocks {
            if let Block::Row { items } = b {
                next.extend(items.iter().map(|i| i.0.clone()));
            }
        }
        texts(
            &serde_json::to_value(&page).unwrap(),
            "",
            &mut |field, s| {
                if field == "open" {
                    next.push(s.to_string());
                    return;
                }
                next.extend(links(s));
                let plain = tell::plain(s);
                assert!(
                    !press::is_unfinished(&plain) && !plain.contains("[[") && !plain.contains("]]"),
                    "{key}: {plain}"
                );
            },
        );
        out.push(page);
    }
    out
}

#[test]
fn a_seed_gives_one_history_and_its_bytes_keep_all_of_it() {
    let h = History::generate(7);
    assert_eq!(h, History::generate(7));
    assert_ne!(h.people, History::generate(8).people);
    let bytes = h.encode();
    assert_eq!(History::decode(&bytes).unwrap(), h);
    assert_eq!(bytes, h.encode());
}

#[test]
fn a_damaged_or_newer_file_is_refused() {
    let h = History::generate(3);
    let bytes = h.encode();
    for bad in [&b""[..], b"no history", &bytes[..bytes.len() / 2]] {
        assert_eq!(History::decode(bad), Err(HistoryError::Unreadable));
    }
    let changed = |change: &dyn Fn(&mut History)| {
        let mut h = h.clone();
        change(&mut h);
        History::decode(&h.encode())
    };
    let nobody = h.people.len() as PersonId;
    let last = h.events.len() - 1;
    assert_eq!(
        changed(&|h| h.version = VERSION + 1),
        Err(HistoryError::Newer(VERSION + 1))
    );
    let wrong: [&dyn Fn(&mut History); 10] = [
        &|h| h.seasons[0].table.clear(),
        &|h| h.events[last].who.push(nobody),
        &|h| h.events[last].clubs.push(CLUBS as u8),
        &|h| h.events[0].why = Some(last as EventId),
        &|h| h.events[last].y = LAST_YEAR + 1,
        &|h| h.talks[0].who = nobody,
        &|h| h.seasons[5].champion = Some(200),
        &|h| drop(h.seasons.pop()),
        &|h| drop(h.clubs.pop()),
        &|h| h.people[0].living = Some((1, None)),
    ];
    for (i, change) in wrong.iter().enumerate() {
        assert_eq!(changed(change), Err(HistoryError::Unreadable), "change {i}");
    }
    // Any one event that lost what it is about.
    for i in (0..h.events.len()).step_by(h.events.len() / 12) {
        let cut = changed(&|h| {
            h.events[i].who.clear();
            h.events[i].clubs.clear();
            h.events[i].n.clear();
            h.events[i].s.clear();
        });
        // Some kinds need nothing. The others are refused. None may stop the pages.
        if let Ok(h) = cut {
            walk(&h);
        }
    }
}

#[test]
fn the_books_balance() {
    for seed in SEEDS {
        let h = History::generate(seed);
        for s in &h.seasons {
            let sum = |f: fn(&Row) -> u16| s.table.iter().map(|r| f(r) as u32).sum::<u32>();
            assert_eq!(
                sum(|r| r.1),
                sum(|r| r.2),
                "seed {seed}: wins and losses of {}",
                s.y
            );
            assert_eq!(sum(|r| r.3), sum(|r| r.4), "seed {seed}: runs of {}", s.y);
            let clubs: std::collections::BTreeSet<u8> = s.table.iter().map(|r| r.0).collect();
            assert_eq!(clubs.len(), s.table.len());
            for x in &s.series {
                let (w, l) = x.wins();
                assert!(
                    w > l && x.games.iter().all(|g| g.0 != g.1 && g.2 >= 9),
                    "seed {seed}: a series of {}",
                    s.y
                );
                assert!(clubs.contains(&x.winner) && clubs.contains(&x.loser));
            }
            let last = s.series.iter().find(|x| x.round == 2).map(|x| x.winner);
            assert_eq!(s.champion, last, "seed {seed}: the champion of {}", s.y);
        }
        for p in &h.people {
            for l in p.lines.iter() {
                assert!(
                    p.died.is_none_or(|d| l.0 <= d),
                    "seed {seed}: {} played after his death",
                    p.name()
                );
                assert!(
                    h.season(l.0).table.iter().any(|r| r.0 == l.1),
                    "seed {seed}: {} played for a club that did not",
                    p.name()
                );
                let n = l.2;
                if p.is_pitcher() {
                    assert!(n[1] + n[2] <= n[0] && n[7] <= n[6]);
                } else {
                    assert!(n[4] + n[5] + n[6] <= n[3] && n[3] <= n[1] && n[6] <= n[2]);
                }
            }
            if let Some((y, ..)) = p.hall {
                assert!(
                    p.lines.last().is_some_and(|l| l.0 < y),
                    "seed {seed}: {} was still playing",
                    p.name()
                );
            }
        }
    }
}

#[test]
fn a_season_names_each_division_as_the_league_does() {
    let h = History::generate(4);
    let teams = crate::teams::default_teams();
    let mut parts = std::collections::BTreeSet::new();
    for s in &h.seasons {
        let page = h.page(&format!("y{}", s.y)).unwrap();
        let divisions: std::collections::BTreeSet<u8> = s.table.iter().map(|r| r.5).collect();
        let mut place = "";
        for b in &page.blocks {
            match b {
                Block::Head { text } => place = text,
                Block::Table { head, rows, .. } if head.first().is_some_and(|x| x == "Club") => {
                    let part = ["East", "Central", "West"]
                        .iter()
                        .position(|p| place.ends_with(p));
                    assert_eq!(part.is_some(), divisions.len() > 1, "{}: {place}", s.y);
                    parts.extend(part);
                    for row in rows.iter().filter(|_| divisions.len() == 3) {
                        let key = links(&row[0]).next().unwrap();
                        let team = &teams[key[1..].parse::<usize>().unwrap()];
                        assert_eq!(part, Some(team.division as usize), "{}: {key}", s.y);
                    }
                }
                _ => {}
            }
        }
    }
    assert_eq!(parts.len(), 3);
}

#[test]
fn a_cause_comes_before_its_effect() {
    for seed in SEEDS {
        let h = History::generate(seed);
        let day = |e: &Event| (e.y, e.m, e.d);
        assert!(h.events.windows(2).all(|w| w[0].y <= w[1].y));
        let mut caused = 0;
        for e in &h.events {
            if let Some(w) = e.why {
                assert!(day(&h.events[w as usize]) <= day(e), "seed {seed}: {e:?}");
                caused += 1;
            }
        }
        assert!(
            caused > 100,
            "seed {seed}: only {caused} events have a cause"
        );
        for k in [
            Kind::Curse,
            Kind::Feud,
            Kind::RelicMade,
            Kind::Trade,
            Kind::Goat,
            Kind::HallClass,
            Kind::OddGame,
            Kind::Fan,
        ] {
            assert!(h.events.iter().any(|e| e.k == k), "seed {seed}: no {k:?}");
        }
        // One star has at most one curse, so a name stands for one story.
        let names: Vec<&String> = h
            .events
            .iter()
            .filter(|e| e.k == Kind::Curse)
            .map(|e| &e.s[0])
            .collect();
        assert_eq!(
            names.len(),
            names
                .iter()
                .collect::<std::collections::BTreeSet<_>>()
                .len(),
            "{names:?}"
        );
    }
}

#[test]
fn every_page_is_finished_and_every_link_leads_somewhere() {
    std::thread::scope(|s| {
        for seed in SEEDS {
            s.spawn(move || {
                let h = History::generate(seed);
                let pages = walk(&h);
                let of =
                    |f: fn(&Block) -> bool| pages.iter().filter(|p| p.blocks.iter().any(f)).count();
                assert!(
                    of(|b| matches!(b, Block::Paper { .. })) > 500
                        && of(|b| matches!(b, Block::Interview { .. })) > 50
                );
                let open = |start: &str| {
                    pages
                        .iter()
                        .filter(|p| {
                            p.key
                                .strip_prefix(start)
                                .is_some_and(|n| n.parse::<u32>().is_ok())
                        })
                        .count()
                };
                assert_eq!(
                    (open("p"), open("y"), open("c")),
                    (h.people.len(), h.seasons.len(), CLUBS),
                    "seed {seed}"
                );
                assert_eq!(pages::years_in_short(&h).len(), h.seasons.len());
            });
        }
    });
    let h = History::generate(1);
    for key in [
        "",
        "p",
        "p99999999",
        "y1900",
        "c30",
        "talk9999",
        "papers",
        "papere999999",
        "a0x",
        "r999",
        "nothing",
        "é",
    ] {
        assert!(h.page(key).is_none(), "{key}");
    }
    let name = h.people[0].name();
    let found = serde_json::to_string(
        &h.page(&format!("find:{}", h.people[0].family.to_lowercase()))
            .unwrap(),
    )
    .unwrap();
    assert!(found.contains("[[p0|"), "{name}");
}

#[test]
fn a_league_puts_its_own_players_in_the_last_places() {
    let h = History::generate(5);
    // The same history in two leagues: other players, the same past.
    let mut casts = Vec::new();
    for seed in [5, 6] {
        let league = League::new(seed, CLUBS as u16, 162).unwrap();
        let cast = h.cast(&league).unwrap();
        assert_eq!(cast, h.cast(&league).unwrap());
        assert!(cast.parts.len() > 200, "{}", cast.parts.len());
        let ids: std::collections::BTreeSet<_> = cast.parts.iter().map(|p| p.player).collect();
        assert_eq!(ids.len(), cast.parts.len(), "one player has two pasts");
        for part in &cast.parts {
            let (was, is) = (
                &h.people[part.person as usize],
                &league.people[&part.player].player,
            );
            assert_eq!(was.role, Some(is.role.index() as u8));
            assert_eq!(part.born as i32, LAST_YEAR as i32 - is.age(0));
            assert!(was.first().unwrap() >= part.born + 19);
            // A free agent has no club yet.
            assert!(
                part.club
                    .is_none_or(|c| league.clubs[c as usize].contains(&part.player))
            );
        }
        let joined = h.clone().with(&cast).unwrap();
        assert_eq!(
            joined.people.iter().filter(|p| p.open).count(),
            cast.parts.len()
        );
        assert_eq!(
            walk(&joined).iter().filter(|p| p.player.is_some()).count(),
            cast.parts.len()
        );
        casts.push(cast);
    }
    assert_ne!(casts[0], casts[1]);
    let mut wrong = casts.pop().unwrap();
    wrong.parts[0].person = h.people.iter().position(|p| !p.open).unwrap() as PersonId;
    assert_eq!(h.clone().with(&wrong), Err(HistoryError::Unreadable));
    assert_eq!(
        h.cast(&League::new(5, 4, 6).unwrap()),
        Err(HistoryError::WrongLeague)
    );
}
