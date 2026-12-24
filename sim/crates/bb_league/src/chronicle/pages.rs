//! The pages of the history: what a reader opens. A page has a key ("y1953", "p12", "hall"), and
//! its text has links to other keys, written `[[key|text]]`. The client draws the blocks and
//! knows nothing about baseball.

use super::press::{Paper, headline, issues, paper, printed_by, times};
use super::talk::{Interview, interview, talked};
use super::tell::{
    PLACES, capital, career_line, club, comma, date, line, list, number, person, season_line,
    short, tenths, year,
};
use super::*;
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Page {
    pub key: String,
    /// The line above the title.
    pub kicker: String,
    pub title: String,
    /// The league's own player that this page is about.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub player: Option<u32>,
    pub blocks: Vec<Block>,
}

/// One line of a list: when, what, and the page that tells more.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Item {
    pub when: String,
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub open: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "t", rename_all = "snake_case")]
pub enum Block {
    Head {
        text: String,
    },
    Text {
        text: String,
    },
    List {
        items: Vec<Item>,
    },
    /// The first `left` columns hold words, the others numbers.
    Table {
        left: usize,
        head: Vec<String>,
        rows: Vec<Vec<String>>,
    },
    /// Buttons to the next and the last page of a kind.
    Row {
        items: Vec<(String, String)>,
    },
    Paper {
        paper: Box<Paper>,
    },
    Interview {
        talk: Box<Interview>,
    },
}

fn head(text: impl Into<String>) -> Block {
    Block::Head { text: text.into() }
}

fn text(text: impl Into<String>) -> Block {
    Block::Text { text: text.into() }
}

fn table<const N: usize>(left: usize, names: [&str; N], rows: Vec<Vec<String>>) -> Block {
    Block::Table {
        left,
        head: names.iter().map(|s| s.to_string()).collect(),
        rows,
    }
}

fn page(key: &str, kicker: &str, title: impl Into<String>, blocks: Vec<Block>) -> Page {
    Page {
        key: key.into(),
        kicker: kicker.into(),
        title: title.into(),
        player: None,
        blocks,
    }
}

fn rounded(x: f64) -> String {
    format!(".{:03}", (x * 1000.0).round() as i32)
}

impl History {
    /// The page of a key, or nothing if there is no such page.
    pub fn page(&self, key: &str) -> Option<Page> {
        let after = |start: &str| key.strip_prefix(start);
        let id = |start: &str| after(start).and_then(|n| n.parse::<usize>().ok());
        match key {
            "home" => return Some(home(self)),
            "talks" => return Some(talks(self)),
            "hall" => return Some(hall(self)),
            "seasons" => return Some(seasons(self)),
            "clubs" => return Some(clubs(self)),
            "people" => return Some(people(self, "")),
            "records" => return Some(records(self)),
            "legends" => return Some(legends(self)),
            _ => {}
        }
        if let Some(words) = after("find:") {
            return Some(people(self, words));
        }
        if let Some(e) = after("papere") {
            let (n, loser) = e.strip_suffix('x').map_or((e, false), |n| (n, true));
            return front_page(self, n.parse().ok()?, loser);
        }
        let years = FIRST_YEAR as usize..=LAST_YEAR as usize;
        if let Some(y) = id("papers") {
            return years.contains(&y).then(|| papers(self, y as u16));
        }
        if let Some(i) = id("talk") {
            let talk = interview(self, i)?;
            let nearby = [
                i.checked_sub(1)
                    .map(|p| (format!("talk{p}"), "Earlier interview".into())),
                (i + 1 < self.talks.len())
                    .then(|| (format!("talk{}", i + 1), "Later interview".into())),
            ];
            let who = self.talks[i].who;
            let title = talk.title.clone();
            return Some(page(
                key,
                "Interview",
                title,
                vec![
                    Block::Interview {
                        talk: Box::new(talk),
                    },
                    text(format!("Read about the life of {}.", person(self, who))),
                    Block::Row {
                        items: nearby.into_iter().flatten().collect(),
                    },
                ],
            ));
        }
        if let Some(y) = id("y") {
            return years.contains(&y).then(|| season(self, y as u16));
        }
        if let Some(c) = id("c") {
            return (c < CLUBS).then(|| club_page(self, c as u8));
        }
        if let Some(p) = id("p") {
            return (p < self.people.len()).then(|| person_page(self, p as PersonId));
        }
        if let Some(r) = id("r") {
            return (r < self.relics.len()).then(|| relic_page(self, r));
        }
        let e = id("a").filter(|e| *e < self.events.len())?;
        arc(self, e as EventId)
    }
}

/// The events as list lines. An event with a front page opens it.
fn items(h: &History, ids: impl IntoIterator<Item = EventId>, with_year: bool) -> Block {
    let papers: std::collections::BTreeSet<EventId> = issues(h).into_iter().map(|i| i.0).collect();
    Block::List {
        items: ids
            .into_iter()
            .map(|i| {
                let e = &h.events[i as usize];
                Item {
                    when: if with_year { year(e.y) } else { date(e) },
                    text: line(h, i),
                    open: papers.contains(&i).then(|| format!("papere{i}")),
                }
            })
            .collect(),
    }
}

fn events_where(h: &History, f: impl Fn(&Event) -> bool) -> Vec<EventId> {
    (0..h.events.len())
        .filter(|i| f(&h.events[*i]))
        .map(|i| i as EventId)
        .collect()
}

// ---- The story of the league ----

fn home(h: &History) -> Page {
    let mut b = vec![text(format!(
        "One hundred seasons, {} ballplayers and {} champions: this is what happened before Season 1. {}",
        comma(h.people.iter().filter(|p| p.role.is_some()).count() as i32),
        h.seasons.iter().filter(|s| s.champion.is_some()).count(),
        "Names, years and clubs are links. Follow one and see where it takes you."
    ))];
    b.push(head("Stories to start with"));
    let mut best: Vec<(usize, EventId)> = Vec::new();
    for kinds in [
        &[Kind::Curse][..],
        &[Kind::Feud],
        &[Kind::Goat],
        &[Kind::RelicMade],
    ] {
        // The longest one of each sort.
        let longest = events_where(h, |e| kinds.contains(&e.k))
            .into_iter()
            .map(|i| (chain(h, i).len(), i))
            .max_by_key(|x| (x.0, std::cmp::Reverse(x.1)));
        best.extend(longest.filter(|x| x.0 > 1));
    }
    let mut starts: Vec<Item> = best.iter().map(|(_, i)| arc_item(h, *i)).collect();
    if let Some(p) = greatest(h, FIRST_YEAR, LAST_YEAR) {
        starts.push(Item {
            when: "The greatest".into(),
            text: format!("{}: {}.", person(h, p), career_line(&h.people[p as usize])),
            open: Some(format!("p{p}")),
        });
    }
    b.push(Block::List { items: starts });
    for (i, (from, name)) in h.eras.iter().enumerate() {
        let to = h.eras.get(i + 1).map_or(LAST_YEAR, |n| n.0 - 1);
        b.push(head(format!("{name}, {from} to {to}")));
        b.extend(era_story(h, *from, to).into_iter().map(text));
    }
    page("home", "1927 to 2026", "The First Hundred Years", b)
}

/// The best player between two years.
fn greatest(h: &History, from: u16, to: u16) -> Option<PersonId> {
    let score = |p: &Person| {
        p.lines
            .iter()
            .filter(|l| (from..=to).contains(&l.0))
            .map(|l| l.3 as i32)
            .sum::<i32>()
    };
    (0..h.people.len() as PersonId)
        .max_by_key(|p| (score(&h.people[*p as usize]), std::cmp::Reverse(*p)))
}

fn era_story(h: &History, from: u16, to: u16) -> Vec<String> {
    let mut out = Vec::new();
    let mut won: BTreeMap<u8, Vec<u16>> = BTreeMap::new();
    h.seasons
        .iter()
        .filter(|s| (from..=to).contains(&s.y))
        .for_each(|s| {
            if let Some(c) = s.champion {
                won.entry(c).or_default().push(s.y);
            }
        });
    let mut order: Vec<(&u8, &Vec<u16>)> = won.iter().collect();
    order.sort_by_key(|(c, y)| (std::cmp::Reverse(y.len()), **c));
    let ruled = match order.first() {
        Some((c, y)) if y.len() >= 3 => format!(
            "These were the years of the {}, who won {} {} between {} and {}.",
            club(h, **c, y[0]),
            number(y.len() as i32),
            "titles",
            year(y[0]),
            year(*y.last().unwrap_or(&to))
        ),
        Some((c, y)) if y.len() == 2 => {
            let pairs = order.iter().filter(|x| x.1.len() == 2).count();
            if pairs > 1 {
                let names: Vec<String> = order
                    .iter()
                    .take_while(|x| x.1.len() == 2)
                    .take(3)
                    .map(|x| club(h, *x.0, x.1[0]))
                    .collect();
                format!(
                    "Nobody ruled for long. The {} won two titles each{}.",
                    list(&names)
                        .replace(", ", ", the ")
                        .replace(" and ", " and the "),
                    if pairs > 3 {
                        ", and they were not alone"
                    } else {
                        ""
                    }
                )
            } else {
                format!(
                    "Only the {} won more than once, in {} and {}.",
                    club(h, **c, y[0]),
                    year(y[0]),
                    year(y[1])
                )
            }
        }
        _ => "Nobody won twice. Every October had a new parade.".to_string(),
    };
    let star = greatest(h, from, to).map_or(String::new(), |p| {
        let q = &h.people[p as usize];
        format!(
            " The player whom people paid to see was {}, a {} from {}.",
            person(h, p),
            PLACES[q.role.unwrap_or(0) as usize],
            q.home
        )
    });
    out.push(ruled + &star);
    // How the league itself changed.
    let news = events_where(h, |e| {
        (from..=to).contains(&e.y)
            && matches!(
                e.k,
                Kind::Founding
                    | Kind::Rule
                    | Kind::Strike
                    | Kind::War
                    | Kind::HallOpens
                    | Kind::LastWinter
            )
    });
    let mut said: Vec<String> = news
        .into_iter()
        .take(5)
        .map(|i| format!("{}: {}", year(h.events[i as usize].y), line(h, i)))
        .collect();
    let new: Vec<EventId> =
        events_where(h, |e| (from..=to).contains(&e.y) && e.k == Kind::Expansion);
    if !new.is_empty() {
        let names: Vec<String> = new
            .iter()
            .map(|i| {
                let e = &h.events[*i as usize];
                club(h, e.clubs[0], e.y)
            })
            .collect();
        let shown = names.len().min(4);
        said.push(format!(
            "New clubs joined: the {}{}.",
            names[..shown].join(", the "),
            if names.len() > 4 {
                format!(" and {} more", number((names.len() - 4) as i32))
            } else {
                String::new()
            }
        ));
    }
    if !said.is_empty() {
        out.push(said.join(" "));
    }
    // What people still talk about.
    let mut talk: Vec<(u32, EventId)> = events_where(h, |e| (from..=to).contains(&e.y))
        .into_iter()
        .map(|i| (weight(h, i), i))
        .filter(|x| x.0 > 0)
        .collect();
    talk.sort_by_key(|x| (std::cmp::Reverse(x.0), x.1));
    // Of each sort only one.
    let mut sorts = std::collections::BTreeSet::new();
    talk.retain(|x| sorts.insert(h.events[x.1 as usize].k));
    talk.truncate(4);
    talk.sort_by_key(|x| x.1);
    if !talk.is_empty() {
        out.push(
            talk.iter()
                .map(|x| {
                    format!(
                        "In {}, {}",
                        year(h.events[x.1 as usize].y),
                        lower(&line(h, x.1))
                    )
                })
                .collect::<Vec<_>>()
                .join(" "),
        );
    }
    out
}

/// A sentence that goes on after "In 1953,".
fn lower(s: &str) -> String {
    for word in ["The ", "A ", "Fire ", "Nobody ", "People "] {
        if let Some(rest) = s.strip_prefix(word) {
            return word.to_lowercase() + rest;
        }
    }
    s.to_string()
}

/// How much people still talk about an event.
pub(super) fn weight(h: &History, i: EventId) -> u32 {
    use Kind::*;
    let e = &h.events[i as usize];
    match e.k {
        CurseBroken => 95,
        Curse | Pardon => 88,
        Redemption => 84,
        CalledShot => 82,
        Hit400 => 80,
        Scandal if e.s[0] == "gambling" => 79,
        Move => 76,
        Title if e.n[2] > 40 => 74,
        NoHitter if e.n[2] == 1 => 72,
        Goat => 60,
        Feud => 55,
        RelicMade => 52,
        Streak => e.n[0].clamp(0, 50) as u32,
        FourHomers => 40,
        OddGame => 35,
        _ => 0,
    }
}

// ---- Stories of more than one event ----

/// Everything that followed from an event, itself first.
fn chain(h: &History, root: EventId) -> Vec<EventId> {
    let mut out = vec![root];
    let k = h.events[root as usize].k;
    for i in root + 1..h.events.len() as EventId {
        let e = &h.events[i as usize];
        // Two people can have two feuds, and a relic passes through many hands.
        let same = k == Kind::RelicMade
            && matches!(e.k, Kind::RelicPassed | Kind::RelicLost | Kind::RelicFound)
            && e.n[0] == h.events[root as usize].n[0];
        if same || e.why.is_some_and(|w| out.contains(&w)) {
            out.push(i);
        }
    }
    // What led to it, if one thing did.
    if let Some(w) = h.events[root as usize].why {
        out.insert(0, w);
    }
    out
}

fn arc_title(h: &History, i: EventId) -> (&'static str, String) {
    let e = &h.events[i as usize];
    let family = |n: usize| h.people[e.who[n] as usize].family.clone();
    match e.k {
        Kind::Curse => ("A curse", capital(&e.s[0])),
        Kind::Feud => ("A feud", format!("{} and {}", family(0), family(1))),
        Kind::Goat => (
            "One bad play",
            format!("The Long Winter of {}", h.people[e.who[0] as usize].name()),
        ),
        Kind::RelicMade => ("A lucky thing", capital(&h.relics[e.n[0] as usize].name)),
        _ => ("A story", format!("What Happened in {}", e.y)),
    }
}

fn arc_item(h: &History, i: EventId) -> Item {
    let (sort, title) = arc_title(h, i);
    let e = &h.events[i as usize];
    let open = if e.k == Kind::RelicMade {
        format!("r{}", e.n[0])
    } else {
        format!("a{i}")
    };
    let all = chain(h, i);
    let last = h.events[*all.last().unwrap_or(&i) as usize].y;
    let unbroken = e.k == Kind::Curse
        && !all
            .iter()
            .any(|x| h.events[*x as usize].k == Kind::CurseBroken);
    let span = match last {
        _ if unbroken => format!("{} to this day", e.y),
        last if last > e.y => format!("{} to {last}", e.y),
        _ => e.y.to_string(),
    };
    // The name says that it is a curse. What brought it on says more.
    let told = if e.k == Kind::Curse {
        e.why.unwrap_or(i)
    } else {
        i
    };
    Item {
        when: sort.into(),
        text: format!("[[{open}|{title}]], {span}. {}", line(h, told)),
        open: Some(open),
    }
}

fn arc(h: &History, i: EventId) -> Option<Page> {
    let e = &h.events[i as usize];
    if !matches!(e.k, Kind::Curse | Kind::Feud | Kind::Goat) {
        return None;
    }
    let (sort, title) = arc_title(h, i);
    let all = chain(h, i);
    let mut b = vec![
        text(arc_story(h, i, &all)),
        items(h, all.iter().copied(), true),
    ];
    let told: Vec<String> = h
        .talks
        .iter()
        .enumerate()
        .filter(|(_, t)| t.about.is_some_and(|a| all.contains(&a)))
        .map(|(n, t)| format!("[[talk{n}|{}, {}]]", h.people[t.who as usize].name(), t.y))
        .collect();
    if !told.is_empty() {
        b.push(text(format!("In their own words: {}.", list(&told))));
    }
    Some(page(&format!("a{i}"), sort, title, b))
}

fn arc_story(h: &History, i: EventId, all: &[EventId]) -> String {
    let e = &h.events[i as usize];
    let has = |k: Kind| {
        all.iter()
            .map(|x| &h.events[*x as usize])
            .filter(|x| x.k == k)
            .collect::<Vec<_>>()
    };
    match e.k {
        Kind::Curse => {
            let (echoes, end) = (has(Kind::CurseEcho).len(), has(Kind::CurseBroken));
            let c = club(h, e.clubs[0], e.y);
            let hurt = match echoes {
                0 => {
                    "It never needed to show itself. People saw it in every bad bounce.".to_string()
                }
                n => format!(
                    "{} the {c} came to the final, and {} they lost it.",
                    capital(&times(n)),
                    if n == 1 { "then" } else { "each time" }
                ),
            };
            match end.first() {
                Some(x) => format!(
                    "It began in {} and lasted {} years. {hurt} Then, in {}, it was over.",
                    year(e.y),
                    x.y - e.y,
                    year(x.y)
                ),
                None => format!(
                    "It began in {}. {hurt} It has not been broken. The {} go into Season 1 with it.",
                    year(e.y),
                    club(h, e.clubs[0], LAST_YEAR)
                ),
            }
        }
        Kind::Feud => {
            let (a, b) = (person(h, e.who[0]), person(h, e.who[1]));
            let (fights, peace, grave) = (
                has(Kind::Brawl).len(),
                has(Kind::MadeUp),
                has(Kind::ToTheGrave),
            );
            let mut s = format!(
                "{a} and {b} were friends and teammates on the {} until {}. Then they fell out over {}.",
                club(h, e.clubs[0], e.y),
                year(e.y),
                e.s[0]
            );
            if fights > 0 {
                s += &format!(" They came to blows {}.", times(fights));
            }
            if let Some(x) = peace.first() {
                s += &format!(" It took them {} years to say hello.", x.n[0]);
            } else if !grave.is_empty() {
                s += " They never made up.";
            } else {
                s += " If they have spoken since, nobody has heard it.";
            }
            s
        }
        _ => {
            let a = person(h, e.who[0]);
            match has(Kind::Redemption).first() {
                Some(x) => format!(
                    "For {} years {a} was the man who lost the final of {}. He carried it to every ballpark. Then he got one more October.",
                    x.y - e.y,
                    year(e.y)
                ),
                None => format!(
                    "{a} played {} seasons. People remember one play.",
                    h.people[e.who[0] as usize].lines.len()
                ),
            }
        }
    }
}

fn legends(h: &History) -> Page {
    let mut b = vec![text(
        "Some stories take more than one season. These are the ones that people still argue about.",
    )];
    let of = |k: Kind, least: usize| -> Vec<Item> {
        events_where(h, |e| e.k == k)
            .into_iter()
            .filter(|i| chain(h, *i).len() >= least)
            .map(|i| arc_item(h, i))
            .collect()
    };
    for (name, list) in [
        ("Curses", of(Kind::Curse, 1)),
        ("Feuds", of(Kind::Feud, 2)),
        ("Men who lost the final", of(Kind::Goat, 2)),
        ("Lucky things", of(Kind::RelicMade, 1)),
    ] {
        if !list.is_empty() {
            b.push(head(name));
            b.push(Block::List { items: list });
        }
    }
    let odd = events_where(h, |e| e.k == Kind::OddGame);
    if !odd.is_empty() {
        b.push(head("Days that nobody can explain"));
        b.push(items(h, odd, true));
    }
    let fans = events_where(h, |e| e.k == Kind::Fan);
    if !fans.is_empty() {
        b.push(head("Voices in the crowd"));
        b.push(items(h, fans, true));
    }
    page(
        "legends",
        "Tall tales, mostly true",
        "Curses, Feuds and Lucky Bats",
        b,
    )
}

fn relic_page(h: &History, r: usize) -> Page {
    let of = events_where(h, |e| {
        matches!(
            e.k,
            Kind::RelicMade | Kind::RelicPassed | Kind::RelicLost | Kind::RelicFound
        ) && e.n[0] as usize == r
    });
    let x = &h.relics[r];
    let hands: Vec<String> = of
        .iter()
        .filter(|i| {
            h.events[**i as usize].k == Kind::RelicMade
                || h.events[**i as usize].k == Kind::RelicPassed
        })
        .map(|i| {
            let e = &h.events[*i as usize];
            person(
                h,
                if e.k == Kind::RelicMade {
                    e.who[0]
                } else {
                    *e.who.get(1).unwrap_or(&e.who[0])
                },
            )
        })
        .collect();
    let last = of.last().map(|i| h.events[*i as usize].k);
    let now = match last {
        Some(Kind::RelicLost) => {
            "Nobody knows where it is now. If you find it, the Hall of Fame would like a word."
                .to_string()
        }
        Some(Kind::RelicFound) => format!("It lies under glass in {}.", h.hall_town),
        _ => format!(
            "It was last seen with {}.",
            hands
                .last()
                .cloned()
                .unwrap_or_else(|| "a collector".into())
        ),
    };
    let made = if x.made.is_empty() {
        String::new()
    } else {
        format!(" It is {}.", x.made)
    };
    page(
        &format!("r{r}"),
        "A lucky thing",
        capital(&x.name),
        vec![
            text(format!(
                "A {}.{made} It belonged to {}. {now}",
                x.what,
                list(&hands)
            )),
            items(h, of, true),
        ],
    )
}

// ---- Newspapers and interviews ----

fn papers(h: &History, y: u16) -> Page {
    let list = issues(h)
        .into_iter()
        .filter(|(i, _)| h.events[*i as usize].y == y)
        .map(|(i, loser)| {
            let e = &h.events[i as usize];
            let at = printed_by(h, i, loser);
            let key = format!("papere{i}{}", if loser { "x" } else { "" });
            Item {
                when: date(e),
                text: format!(
                    "[[{key}|{}]] The {} {}",
                    headline(h, i, loser),
                    h.club_name(at, y).0,
                    h.paper(at, y)
                ),
                open: Some(key),
            }
        });
    let mut b = vec![Block::List {
        items: list.collect(),
    }];
    b.push(Block::Row {
        items: step(y, "papers"),
    });
    page(
        &format!("papers{y}"),
        "Newspaper archive",
        format!("The Front Pages of {y}"),
        b,
    )
}

fn step(y: u16, start: &str) -> Vec<(String, String)> {
    let at = |y: u16| {
        (FIRST_YEAR..=LAST_YEAR)
            .contains(&y)
            .then(|| (format!("{start}{y}"), y.to_string()))
    };
    [at(y - 1), at(y + 1)].into_iter().flatten().collect()
}

fn front_page(h: &History, i: EventId, loser: bool) -> Option<Page> {
    let all = issues(h);
    let at = all.iter().position(|x| *x == (i, loser))?;
    let p = paper(h, i, loser)?;
    let key = |x: &(EventId, bool)| format!("papere{}{}", x.0, if x.1 { "x" } else { "" });
    let mut near = Vec::new();
    if at > 0 {
        near.push((key(&all[at - 1]), "Earlier front page".to_string()));
    }
    if let Some(n) = all.get(at + 1) {
        near.push((key(n), "Later front page".to_string()));
    }
    let y = h.events[i as usize].y;
    near.push((format!("papers{y}"), format!("All of {y}")));
    Some(page(
        &key(&all[at]),
        "Newspaper archive",
        p.name.clone(),
        vec![
            Block::Paper { paper: Box::new(p) },
            Block::Row { items: near },
        ],
    ))
}

fn talks(h: &History) -> Page {
    let mut b = vec![text(
        "What they said, in their own words. Some of it is even true.",
    )];
    let mut by: BTreeMap<u16, Vec<Item>> = BTreeMap::new();
    for i in 0..h.talks.len() {
        if let Some(t) = interview(h, i) {
            let y = h.talks[i].y;
            by.entry(y / 10 * 10).or_default().push(Item {
                when: year(y),
                text: format!("[[talk{i}|{}]]", t.title),
                open: Some(format!("talk{i}")),
            });
        }
    }
    for (decade, list) in by {
        b.push(head(format!("The {decade}s")));
        b.push(Block::List { items: list });
    }
    page("talks", "Interviews", "In Their Own Words", b)
}

// ---- Seasons ----

fn seasons(h: &History) -> Page {
    let rows = h.seasons.iter().rev().map(|s| {
        let last = s.series.iter().find(|x| x.round == 2);
        let mvp = s
            .awards
            .iter()
            .filter(|a| a.0 == 0)
            .map(|a| person(h, a.2))
            .collect::<Vec<_>>()
            .join(", ");
        vec![
            year(s.y),
            s.champion.map_or("No champion".into(), |c| club(h, c, s.y)),
            last.map_or(String::new(), |x| club(h, x.loser, s.y)),
            mvp,
            last.map_or(String::new(), |x| {
                let (w, l) = x.wins();
                format!("{w}-{l}")
            }),
        ]
    });
    page(
        "seasons",
        "Year by year",
        "One Hundred Seasons",
        vec![table(
            4,
            [
                "Year",
                "Champion",
                "Runner-up",
                "Most valuable players",
                "Final",
            ],
            rows.collect(),
        )],
    )
}

const LEAGUES: [&str; 2] = ["Liberty League", "Frontier League"];
const AWARDS: [&str; 3] = [
    "Most valuable player",
    "Pitcher of the year",
    "Rookie of the year",
];

/// The best of a year in one number: name, how to read it, for hitters, smallest first.
fn leaders(h: &History, y: u16) -> Vec<Vec<String>> {
    let games = h.season(y).games as f64;
    let men: Vec<(PersonId, &Line)> = (0..h.people.len())
        .flat_map(|i| {
            h.people[i]
                .lines
                .iter()
                .filter(move |l| l.0 == y)
                .map(move |l| (i as PersonId, l))
        })
        .collect();
    let best = |name: &str,
                hitters: bool,
                value: &dyn Fn(&[u16; 11]) -> Option<f64>,
                show: &dyn Fn(f64) -> String,
                least: bool| {
        let sign = if least { -1.0 } else { 1.0 };
        men.iter()
            .filter(|(i, _)| h.people[*i as usize].is_pitcher() != hitters)
            .filter_map(|(i, l)| value(&l.2).map(|v| (v, *i, l.1)))
            .max_by(|a, b| (a.0 * sign).total_cmp(&(b.0 * sign)).then(b.1.cmp(&a.1)))
            .map(|(v, i, c)| {
                vec![
                    name.to_string(),
                    person(h, i),
                    h.club_name(c, y).1.to_string(),
                    show(v),
                ]
            })
    };
    let count = |i: usize| move |l: &[u16; 11]| Some(l[i] as f64);
    let whole = |v: f64| comma(v as i32);
    [
        best(
            "Average",
            true,
            &|l| (l[1] as f64 >= games * 2.7).then(|| l[3] as f64 / l[1] as f64),
            &rounded,
            false,
        ),
        best("Home runs", true, &count(6), &whole, false),
        best("Runs batted in", true, &count(7), &whole, false),
        best("Hits", true, &count(3), &whole, false),
        best("Stolen bases", true, &count(10), &whole, false),
        best("Wins", false, &count(1), &whole, false),
        best("Strikeouts", false, &count(10), &whole, false),
        best(
            "Earned run average",
            false,
            &|l| (l[4] as f64 >= games * 3.0).then(|| l[7] as f64 * 27.0 / l[4] as f64),
            &|v| format!("{v:.2}"),
            true,
        ),
        best("Saves", false, &count(3), &whole, false).filter(|_| y >= 1960),
    ]
    .into_iter()
    .flatten()
    .collect()
}

fn season(h: &History, y: u16) -> Page {
    let s = h.season(y);
    let mut b = Vec::new();
    let title = events_where(h, |e| {
        e.y == y && matches!(e.k, Kind::Title | Kind::NoTitle)
    });
    b.push(text(
        title
            .iter()
            .map(|i| line(h, *i))
            .collect::<Vec<_>>()
            .join(" "),
    ));
    let mut groups: BTreeMap<(u8, u8), Vec<Vec<String>>> = BTreeMap::new();
    for (c, w, l, r, ra, div) in &s.table {
        groups
            .entry((h.clubs[*c as usize].league, *div))
            .or_default()
            .push(vec![
                club(h, *c, y),
                w.to_string(),
                l.to_string(),
                rounded(*w as f64 / (*w + *l).max(1) as f64),
                comma(*r as i32),
                comma(*ra as i32),
            ]);
    }
    // Before the divisions, a league is one group.
    let split = groups.keys().any(|g| g.1 > 0);
    for ((league, div), rows) in groups {
        let part = match div {
            _ if !split => "",
            0 => " East",
            1 => " Central",
            _ => " West",
        };
        b.push(head(format!("{}{part}", LEAGUES[league as usize % 2])));
        b.push(table(1, ["Club", "W", "L", "Pct", "R", "RA"], rows));
    }
    if !s.series.is_empty() {
        b.push(head("October"));
        let round = ["Division round", "League championship", "The final"];
        b.push(Block::List {
            items: s
                .series
                .iter()
                .map(|x| {
                    let (w, l) = x.wins();
                    Item {
                        when: round[x.round.min(2) as usize].into(),
                        text: format!(
                            "{} beat {}, {w} games to {l}.",
                            capital(&club(h, x.winner, y)),
                            club(h, x.loser, y)
                        ),
                        open: None,
                    }
                })
                .collect(),
        });
    }
    b.push(head("Best of the year"));
    b.push(table(3, ["", "Player", "Club", ""], leaders(h, y)));
    if !s.awards.is_empty() {
        b.push(table(
            4,
            ["Award", "League", "Player", "Season"],
            s.awards
                .iter()
                .map(|a| {
                    let p = &h.people[a.2 as usize];
                    vec![
                        AWARDS[a.0 as usize].into(),
                        LEAGUES[a.1 as usize].into(),
                        person(h, a.2),
                        season_line(p, y).unwrap_or_default(),
                    ]
                })
                .collect(),
        ));
    }
    b.push(head("What happened"));
    b.push(items(
        h,
        events_where(h, |e| e.y == y && !matches!(e.k, Kind::Title)),
        false,
    ));
    b.push(Block::Row {
        items: [
            vec![(format!("papers{y}"), format!("Newspapers of {y}"))],
            step(y, "y"),
        ]
        .concat(),
    });
    page(&format!("y{y}"), h.era(y), format!("The Season of {y}"), b)
}

// ---- Clubs ----

fn clubs(h: &History) -> Page {
    let mut rows: Vec<(usize, u8)> = (0..CLUBS as u8).map(|c| (h.titles(c).len(), c)).collect();
    rows.sort_by_key(|x| (std::cmp::Reverse(x.0), x.1));
    let rows = rows.into_iter().map(|(n, c)| {
        let (w, l) = record(h, c);
        vec![
            club(h, c, LAST_YEAR),
            h.clubs[c as usize].names[0].0.to_string(),
            h.titles(c).last().map_or("Never".into(), |y| year(*y)),
            n.to_string(),
            comma(w as i32),
            comma(l as i32),
            rounded(w as f64 / (w + l).max(1) as f64),
        ]
    });
    page(
        "clubs",
        "Thirty clubs",
        "The Clubs",
        vec![table(
            1,
            ["Club", "Since", "Last title", "Titles", "W", "L", "Pct"],
            rows.collect(),
        )],
    )
}

fn record(h: &History, c: u8) -> (u32, u32) {
    h.seasons
        .iter()
        .flat_map(|s| &s.table)
        .filter(|r| r.0 == c)
        .fold((0, 0), |a, r| (a.0 + r.1 as u32, a.1 + r.2 as u32))
}

/// The best players of a club, by what they did there.
fn heroes(h: &History, c: u8) -> Vec<(i32, PersonId)> {
    let mut v: Vec<(i32, PersonId)> = (0..h.people.len() as PersonId)
        .map(|p| {
            (
                h.people[p as usize]
                    .lines
                    .iter()
                    .filter(|l| l.1 == c)
                    .map(|l| l.3 as i32)
                    .sum::<i32>(),
                p,
            )
        })
        .filter(|x| x.0 > 0)
        .collect();
    v.sort_by_key(|x| (std::cmp::Reverse(x.0), x.1));
    v
}

fn club_story(h: &History, c: u8) -> Vec<String> {
    let me = &h.clubs[c as usize];
    let now = club(h, c, LAST_YEAR);
    let first = me.names[0].0;
    let mut out = Vec::new();
    let mut s = if first == FIRST_YEAR {
        format!(
            "They were there on the first day, as the {} {}.",
            me.names[0].1, me.names[0].2
        )
    } else {
        format!(
            "They came into the league in {} as the {} {}.",
            year(first),
            me.names[0].1,
            me.names[0].2
        )
    };
    for w in me.names.windows(2) {
        s += &if w[0].1 == w[1].1 {
            format!(" In {} they became the {}.", year(w[1].0), w[1].2)
        } else {
            format!(
                " In {} they left {} for {} and became the {}.",
                year(w[1].0),
                w[0].1,
                w[1].1,
                w[1].2
            )
        };
    }
    let park = h.park(c, LAST_YEAR);
    s += &format!(" They play in {}, opened in {}.", park.name, park.from);
    out.push(s);
    let titles = h.titles(c);
    let lost: Vec<u16> = h
        .seasons
        .iter()
        .filter(|s| s.series.iter().any(|x| x.round == 2 && x.loser == c))
        .map(|s| s.y)
        .collect();
    let mut s = match titles.as_slice() {
        [] if lost.is_empty() => format!(
            "The {now} have never won a title. They have never played in a final. Their fans will tell you that this builds character."
        ),
        [] => format!(
            "The {now} have never won a title. They got as far as the final {}, the last time in {}.",
            times(lost.len()),
            year(*lost.last().unwrap_or(&first))
        ),
        [y] => format!(
            "They have won it all once, in {}. Everybody in town was there, if you ask them.",
            year(*y)
        ),
        [.., last] => format!(
            "They have won {} titles, the last one in {}.",
            number(titles.len() as i32),
            year(*last)
        ),
    };
    // Their best run: the most titles in ten years.
    let run = titles
        .iter()
        .map(|y| titles.iter().filter(|t| (*y..*y + 10).contains(t)).count())
        .zip(&titles)
        .max_by_key(|x| (x.0, std::cmp::Reverse(x.1)));
    if let Some((n, y)) = run.filter(|x| x.0 >= 3) {
        let end = titles
            .iter()
            .rfind(|t| (*y..*y + 10).contains(t))
            .unwrap_or(y);
        s += &format!(
            " Between {} and {} they won {}, and children in {} grew up thinking that a parade was a season.",
            year(*y),
            year(*end),
            number(n as i32),
            h.club_name(c, *y).0
        );
    }
    // Their longest wait.
    let mut marks = vec![first];
    marks.extend(&titles);
    marks.push(LAST_YEAR);
    if let Some(w) = marks
        .windows(2)
        .max_by_key(|w| w[1] - w[0])
        .filter(|w| w[1] - w[0] >= 25)
    {
        let open = w[1] == LAST_YEAR && titles.last() != Some(&LAST_YEAR);
        s += &if open {
            format!(" They have waited since {}.", year(w[0]))
        } else {
            format!(" The long wait went from {} to {}.", year(w[0]), year(w[1]))
        };
    }
    out.push(s);
    let best = heroes(h, c);
    if best.len() > 2 {
        let p = &h.people[best[0].1 as usize];
        out.push(format!(
            "Ask who was the greatest of them, and most people will say {}, a {} who gave them {}. The others will say {} or {}, and then you will need to find a chair.",
            person(h, best[0].1),
            PLACES[p.role.unwrap_or(0) as usize],
            seasons_here(p, c),
            person(h, best[1].1),
            person(h, best[2].1)
        ));
    }
    // The club that they met most often in October.
    let mut met: BTreeMap<u8, (u32, u32)> = BTreeMap::new();
    for x in h.seasons.iter().flat_map(|s| &s.series) {
        if x.winner == c {
            met.entry(x.loser).or_default().0 += 1;
        } else if x.loser == c {
            met.entry(x.winner).or_default().1 += 1;
        }
    }
    if let Some((o, (w, l))) = met
        .iter()
        .max_by_key(|x| (x.1.0 + x.1.1, std::cmp::Reverse(x.0)))
        .filter(|x| x.1.0 + x.1.1 >= 4)
    {
        out.push(format!("Their oldest enemy is the {}. They have met {} in October: {} for the {}, {} for the other side.", club(h, *o, LAST_YEAR), times((w + l) as usize), number(*w as i32), h.club_name(c, LAST_YEAR).1, number(*l as i32)));
    }
    out
}

fn seasons_here(p: &Person, c: u8) -> String {
    match p.lines.iter().filter(|l| l.1 == c).count() {
        1 => "one season".into(),
        n => format!("{} seasons", number(n as i32)),
    }
}

fn club_page(h: &History, c: u8) -> Page {
    let me = &h.clubs[c as usize];
    let mut b: Vec<Block> = club_story(h, c).into_iter().map(text).collect();
    let titles = h.titles(c);
    if !titles.is_empty() {
        b.push(text(format!(
            "Champions: {}.",
            titles
                .iter()
                .map(|y| year(*y))
                .collect::<Vec<_>>()
                .join(", ")
        )));
    }
    b.push(head("The greatest players"));
    b.push(table(
        3,
        ["Player", "Place", "Years", "Career"],
        heroes(h, c)
            .into_iter()
            .take(12)
            .map(|(_, p)| {
                let q = &h.people[p as usize];
                let here: Vec<u16> = q.lines.iter().filter(|l| l.1 == c).map(|l| l.0).collect();
                vec![
                    person(h, p),
                    capital(PLACES[q.role.unwrap_or(0) as usize]),
                    span(here[0], here[here.len() - 1]),
                    career_line(q),
                ]
            })
            .collect(),
    ));
    b.push(head("Their story"));
    let told = events_where(h, |e| {
        e.clubs.contains(&c)
            && match e.k {
                Kind::Title
                | Kind::CurseEcho
                | Kind::CurseBroken
                | Kind::OddGame
                | Kind::Collapse => true,
                Kind::Expansion
                | Kind::Move
                | Kind::Rename
                | Kind::NewPark
                | Kind::Fire
                | Kind::Curse
                | Kind::Goat
                | Kind::Redemption
                | Kind::Doormat
                | Kind::Feud
                | Kind::Scandal
                | Kind::Owner
                | Kind::Hired
                | Kind::Fan
                | Kind::CalledShot
                | Kind::Pardon
                | Kind::Trade
                | Kind::RelicMade => e.clubs[0] == c,
                Kind::NoHitter => e.clubs[0] == c && e.n[2] == 1,
                _ => false,
            }
    });
    b.push(items(h, told, true));
    b.push(head("Ballparks"));
    b.push(Block::List {
        items: me
            .parks
            .iter()
            .map(|p| Item {
                when: p.from.to_string(),
                text: format!("{}. {}", p.name, words::PARK_NOTES[p.note as usize]),
                open: None,
            })
            .collect(),
    });
    for (job, name) in [
        (Job::Manager, "Managers"),
        (Job::Owner, "Owners"),
        (Job::Writer, "They wrote about it"),
    ] {
        let mut had: Vec<(u16, u16, PersonId)> = (0..h.people.len() as PersonId)
            .flat_map(|p| {
                h.people[p as usize]
                    .stints
                    .iter()
                    .filter(move |s| s.0 == job && s.1 == c)
                    .map(move |s| (s.2, s.3.min(LAST_YEAR), p))
            })
            .collect();
        had.sort();
        b.push(head(name));
        b.push(text(
            had.iter()
                .map(|(a, z, p)| format!("{} ({a} to {z})", person(h, *p)))
                .collect::<Vec<_>>()
                .join(", ")
                + ".",
        ));
    }
    let rows = h.seasons.iter().rev().filter_map(|s| {
        let at = s.table.iter().find(|r| r.0 == c)?;
        let place = 1 + s
            .table
            .iter()
            .filter(|r| {
                r.0 != c && r.5 == at.5 && h.clubs[r.0 as usize].league == me.league && r.1 > at.1
            })
            .count();
        let far = s
            .series
            .iter()
            .filter(|x| x.winner == c || x.loser == c)
            .max_by_key(|x| x.round);
        let end = match far {
            Some(x) if x.round == 2 && x.winner == c => "Champions".to_string(),
            Some(x) if x.round == 2 => "Lost the final".into(),
            Some(x) if x.round == 1 => "Lost the league championship".into(),
            Some(_) => "Lost in the division round".into(),
            None => String::new(),
        };
        Some(vec![
            year(s.y),
            h.club_name(c, s.y).1.to_string(),
            end,
            at.1.to_string(),
            at.2.to_string(),
            place.to_string(),
        ])
    });
    b.push(head("Every season"));
    b.push(table(
        3,
        ["Year", "As the", "October", "W", "L", "Place"],
        rows.collect(),
    ));
    let (city, nick) = h.club_name(c, LAST_YEAR);
    page(
        &format!("c{c}"),
        &format!(
            "{}, since {}",
            LEAGUES[me.league as usize % 2],
            me.names[0].0
        ),
        format!("{city} {nick}"),
        b,
    )
}

// ---- People ----

fn job_name(j: Job) -> &'static str {
    match j {
        Job::Manager => "manager",
        Job::Owner => "owner",
        Job::Writer => "newspaper writer",
        Job::Commissioner => "commissioner",
        Job::Fan => "fan",
    }
}

fn what(h: &History, p: &Person) -> String {
    let y = p.last().unwrap_or(LAST_YEAR);
    match (p.role, p.stints.first()) {
        (Some(r), _) => format!(
            "{}, {}",
            capital(PLACES[r as usize]),
            p.main_club()
                .map_or("no club".into(), |c| h.club_name(c, y).1.to_string())
        ),
        (None, Some(s)) if s.0 == Job::Commissioner => "Commissioner".into(),
        (None, Some(s)) => format!("{}, {}", capital(job_name(s.0)), h.club_name(s.1, s.2).1),
        _ => "Known to all".into(),
    }
}

fn span(a: u16, z: u16) -> String {
    if a == z {
        a.to_string()
    } else {
        format!("{a} to {z}")
    }
}

fn years(p: &Person) -> String {
    match (p.first(), p.last(), p.stints.first()) {
        (Some(a), Some(z), _) => span(a, z),
        (_, _, Some(s)) => span(
            s.2,
            p.stints
                .iter()
                .map(|s| s.3)
                .max()
                .unwrap_or(s.3)
                .min(LAST_YEAR),
        ),
        _ => String::new(),
    }
}

fn people(h: &History, words: &str) -> Page {
    let words = words.trim().to_lowercase();
    let row = |i: PersonId| {
        let p = &h.people[i as usize];
        vec![
            person(h, i),
            what(h, p),
            years(p),
            if p.hall.is_some() {
                "Hall of Fame".into()
            } else {
                String::new()
            },
        ]
    };
    let names = ["Name", "Known as", "Years", ""];
    if !words.is_empty() {
        let mut found: Vec<PersonId> = (0..h.people.len() as PersonId)
            .filter(|i| {
                h.people[*i as usize]
                    .full()
                    .to_lowercase()
                    .replace(['“', '”'], "")
                    .contains(&words)
                    || h.people[*i as usize].name().to_lowercase().contains(&words)
            })
            .collect();
        found.sort_by_key(|i| (std::cmp::Reverse(h.people[*i as usize].score()), *i));
        let n = found.len();
        found.truncate(80);
        let note = match n {
            0 => "Nobody of that name. Try a part of the name.".to_string(),
            1 => "One person.".into(),
            n if n > 80 => format!("{} people. The 80 best known are here.", comma(n as i32)),
            n => format!("{n} people."),
        };
        let mut b = vec![text(note)];
        if n > 0 {
            b.push(table(4, names, found.into_iter().map(row).collect()));
        }
        return page("people", "Search", "People", b);
    }
    let mut best: Vec<PersonId> = (0..h.people.len() as PersonId)
        .filter(|i| h.people[*i as usize].role.is_some())
        .collect();
    best.sort_by_key(|i| (std::cmp::Reverse(h.people[*i as usize].score()), *i));
    best.truncate(40);
    let mut b = vec![
        text(format!(
            "{} people have a page: players, managers, owners, writers and a few very loud fans.",
            comma(h.people.len() as i32)
        )),
        head("The forty greatest players"),
        table(4, names, best.into_iter().map(row).collect()),
    ];
    for (job, name) in [
        (Job::Commissioner, "Commissioners"),
        (Job::Fan, "Famous fans"),
    ] {
        let list: Vec<PersonId> = (0..h.people.len() as PersonId)
            .filter(|i| h.people[*i as usize].stints.iter().any(|s| s.0 == job))
            .collect();
        if !list.is_empty() {
            b.push(head(name));
            b.push(table(4, names, list.into_iter().map(row).collect()));
        }
    }
    page("people", "Players and other characters", "People", b)
}

fn life(h: &History, id: PersonId) -> Vec<String> {
    let p = &h.people[id as usize];
    let he = if p.she { "She" } else { "He" };
    let mut out = Vec::new();
    let mut s = format!("{} was born in {} in {}.", p.name(), p.home, p.born);
    if let Some(n) = p.nick {
        s += &format!(
            " People called {} {} because {}.",
            if p.she { "her" } else { "him" },
            short(p),
            words::NICKNAMES[n as usize].1
        );
    }
    for (other, kin) in &p.kin {
        let q = person(h, *other);
        s += &match kin {
            Kin::Father => format!(" {he} is the son of {q}."),
            Kin::Son => format!(" {he} is the father of {q}."),
            Kin::Brother => format!(" {he} is a brother of {q}."),
            Kin::Grandfather => format!(" {he} is a grandson of {q}."),
            Kin::Grandson => format!(" {he} is the grandfather of {q}."),
        };
    }
    out.push(s);
    if let (Some(first), Some(last)) = (p.first(), p.last()) {
        let place = PLACES[p.role.unwrap_or(0) as usize];
        let c0 = p.lines[0].1;
        let mut s = format!(
            "He came up as a {place} with the {} in {}, at the age of {}.",
            club(h, c0, first),
            year(first),
            first - p.born
        );
        let mut moves: Vec<String> = Vec::new();
        for w in p.lines.windows(2) {
            if w[0].1 != w[1].1 {
                moves.push(format!(
                    "the {} in {}",
                    club(h, w[1].1, w[1].0),
                    year(w[1].0)
                ));
            }
        }
        if moves.is_empty() && p.lines.len() > 9 {
            s += " He never played for anyone else.";
        } else if !moves.is_empty() {
            let more = moves.len().saturating_sub(4);
            moves.truncate(4);
            s += &format!(
                " Later he played for {}{}.",
                list(&moves),
                if more > 0 {
                    ", and then for others"
                } else {
                    ""
                }
            );
        }
        if let Some(b) = p.lines.iter().max_by_key(|l| (l.3, std::cmp::Reverse(l.0))) {
            s += &format!(
                " His best year was {}: {}.",
                year(b.0),
                season_line(p, b.0).unwrap_or_default()
            );
        }
        out.push(s);
        let won: Vec<String> = p
            .lines
            .iter()
            .filter(|l| h.season(l.0).champion == Some(l.1))
            .map(|l| year(l.0))
            .collect();
        let mut s = match won.len() {
            0 if p.lines.len() >= 12 => format!(
                "He played {} seasons and never won a title.",
                number(p.lines.len() as i32)
            ),
            0 => String::new(),
            _ => format!("He was a champion in {}.", list(&won)),
        };
        for (k, name) in AWARDS.iter().enumerate() {
            let y: Vec<String> = h
                .seasons
                .iter()
                .filter(|s| s.awards.iter().any(|a| a.0 as usize == k && a.2 == id))
                .map(|s| year(s.y))
                .collect();
            if !y.is_empty() {
                s += &format!(" He was {} in {}.", name.to_lowercase(), list(&y));
            }
        }
        if !s.is_empty() {
            out.push(s.trim().to_string());
        }
        if last < LAST_YEAR || !p.open {
            let mut s = format!(
                "He played his last game in {} and left behind {}.",
                year(last),
                career_line(p)
            );
            if let Some((y, vote, tries)) = p.hall {
                s += &if vote == 0 {
                    format!(
                        " The old-timers' committee put him in the [[hall|Hall of Fame]] in {}, long after the writers had said no.",
                        year(y)
                    )
                } else {
                    format!(
                        " The writers voted him into the [[hall|Hall of Fame]] in {} with {}%{}.",
                        year(y),
                        tenths(vote as i32),
                        if tries > 1 {
                            format!(", on the ballot number {tries}")
                        } else {
                            ", at the first time of asking".into()
                        }
                    )
                };
            }
            out.push(s);
        }
    }
    let jobs: Vec<String> = p
        .stints
        .iter()
        .map(|s| {
            let to = s.3.min(LAST_YEAR);
            let when = if s.2 == to {
                format!("in {}", s.2)
            } else {
                format!("from {} to {to}", s.2)
            };
            match s.0 {
                Job::Commissioner => format!("commissioner of baseball {when}"),
                Job::Writer => format!(
                    "a writer for the {} {} {when}",
                    h.club_name(s.1, s.2).0,
                    h.paper(s.1, s.2)
                ),
                Job::Fan => format!("the most famous fan of the {} {when}", club(h, s.1, s.2)),
                j => format!("{} of the {} {when}", job_name(j), club(h, s.1, s.2)),
            }
        })
        .collect();
    if !jobs.is_empty() {
        out.push(format!("{he} was {}.", list(&jobs)));
        if let Some(s) = p.stints.iter().find(|s| s.0 == Job::Manager) {
            let _ = s;
            let won = p
                .stints
                .iter()
                .filter(|s| s.0 == Job::Manager)
                .flat_map(|s| {
                    h.titles(s.1)
                        .into_iter()
                        .filter(|y| (s.2..=s.3).contains(y))
                })
                .count();
            if won > 0 {
                out.push(format!(
                    "As a manager {} won {}.",
                    he.to_lowercase(),
                    if won == 1 {
                        "one title".into()
                    } else {
                        format!("{} titles", number(won as i32))
                    }
                ));
            }
        }
    }
    match (p.died, p.living) {
        (Some(d), _) => out.push(format!("{he} died in {} at the age of {}.", year(d), d - p.born)),
        (None, Some((_, Some(c)))) => out.push(format!("He was still playing when the hundred years ended. In the great draft of that winter the {} chose him. The rest of his story is being played now.", h.club_name(c, LAST_YEAR).1)),
        (None, None) if p.open => out.push("He was still playing when the hundred years ended.".into()),
        (None, Some(_)) => out.push("He was still playing when the hundred years ended. The rest of his story is being played now.".into()),
        _ => out.push(format!("{he} was {} years old when the hundred years ended.", LAST_YEAR - p.born)),
    }
    out
}

fn person_page(h: &History, id: PersonId) -> Page {
    let p = &h.people[id as usize];
    let mut b: Vec<Block> = life(h, id).into_iter().map(text).collect();
    let said: Vec<String> = talked(h, id)
        .into_iter()
        .map(|i| format!("[[talk{i}|{}]]", h.talks[i].y))
        .collect();
    if !said.is_empty() {
        b.push(text(format!("Interview: {}.", said.join(", "))));
    }
    let about = events_where(h, |e| e.who.contains(&id));
    if !about.is_empty() {
        b.push(head("What people remember"));
        b.push(items(h, about, true));
    }
    if !p.lines.is_empty() {
        b.push(head("Every season"));
        b.push(numbers(h, p));
    }
    let title = p.full();
    let mut out = page(
        &format!("p{id}"),
        &format!("{}, {}", what(h, p), years(p)),
        title,
        b,
    );
    out.player = p.living.map(|x| x.0);
    out
}

fn numbers(h: &History, p: &Person) -> Block {
    let mut total = [0u32; 11];
    let pitcher = p.is_pitcher();
    let row = |v: [u32; 11]| -> Vec<String> {
        let rate = if pitcher {
            format!("{:.2}", v[7] as f64 * 27.0 / v[4].max(1) as f64)
        } else {
            rounded(v[3] as f64 / v[1].max(1) as f64)
        };
        let mut r: Vec<String> = v
            .iter()
            .enumerate()
            .map(|(i, x)| {
                if pitcher && i == 4 {
                    format!("{}.{}", comma((x / 3) as i32), x % 3)
                } else {
                    comma(*x as i32)
                }
            })
            .collect();
        r.push(rate);
        r
    };
    let mut rows: Vec<Vec<String>> = p
        .lines
        .iter()
        .map(|l| {
            let v = l.2.map(u32::from);
            total.iter_mut().zip(v).for_each(|(t, x)| *t += x);
            [
                vec![
                    year(l.0),
                    format!("[[c{}|{}]]", l.1, h.club_name(l.1, l.0).1),
                ],
                row(v),
            ]
            .concat()
        })
        .collect();
    rows.push([vec!["Career".to_string(), String::new()], row(total)].concat());
    if pitcher {
        table(
            2,
            [
                "Year", "Club", "G", "W", "L", "SV", "IP", "H", "R", "ER", "HR", "BB", "K", "ERA",
            ],
            rows,
        )
    } else {
        table(
            2,
            [
                "Year", "Club", "G", "AB", "R", "H", "2B", "3B", "HR", "RBI", "BB", "K", "SB",
                "AVG",
            ],
            rows,
        )
    }
}

// ---- Hall of Fame and records ----

fn hall(h: &History) -> Page {
    let mut men: Vec<(u16, PersonId)> = (0..h.people.len() as PersonId)
        .filter_map(|i| h.people[i as usize].hall.map(|x| (x.0, i)))
        .collect();
    men.sort();
    let opened = h
        .events
        .iter()
        .find(|e| e.k == Kind::HallOpens)
        .map_or(FIRST_YEAR, |e| e.y);
    let mut b = vec![text(format!(
        "The Hall of Fame opened in {} in {}. It has {} members. A player needs three votes of every four from the writers, or else a very long life and friends on the old-timers' committee.",
        h.hall_town,
        year(opened),
        men.len()
    ))];
    for (class, list) in men
        .chunk_by(|a, b| a.0 == b.0)
        .map(|c| (c[0].0, c))
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
    {
        b.push(head(format!("Class of {class}")));
        b.push(Block::List {
            items: list
                .iter()
                .map(|(_, i)| {
                    let p = &h.people[*i as usize];
                    let (_, vote, tries) = p.hall.unwrap_or_default();
                    let how = if vote == 0 {
                        "Chosen by the old-timers' committee".to_string()
                    } else {
                        format!("{}%, ballot {tries}", tenths(vote as i32))
                    };
                    Item {
                        when: how,
                        text: format!(
                            "{}. {}, {}. {}.",
                            person(h, *i),
                            what(h, p),
                            years(p),
                            capital(&career_line(p))
                        ),
                        open: Some(format!("p{i}")),
                    }
                })
                .collect(),
        });
    }
    let waiting: Vec<EventId> = events_where(h, |e| {
        e.k == Kind::Snub && h.people[e.who[0] as usize].hall.is_none()
    });
    if !waiting.is_empty() {
        b.push(head("Still waiting"));
        b.push(items(h, waiting, true));
    }
    page("hall", h.hall_town.as_str(), "The Hall of Fame", b)
}

fn records(h: &History) -> Page {
    let players: Vec<PersonId> = (0..h.people.len() as PersonId)
        .filter(|i| h.people[*i as usize].role.is_some())
        .collect();
    let mut b = vec![text(
        "Numbers that children know by heart. They belong to the first hundred years. The league's own books start again at zero in Season 1.",
    )];
    let kinds: [(&str, bool, usize); 9] = [
        ("home runs", true, 6),
        ("hits", true, 3),
        ("runs batted in", true, 7),
        ("stolen bases", true, 10),
        ("wins", false, 1),
        ("strikeouts", false, 10),
        ("saves", false, 3),
        ("runs", true, 2),
        ("walks", true, 8),
    ];
    for (name, hitters, i) in kinds {
        let of: Vec<PersonId> = players
            .iter()
            .copied()
            .filter(|p| h.people[*p as usize].is_pitcher() != hitters)
            .collect();
        let mut career: Vec<(u32, PersonId)> = of
            .iter()
            .map(|p| (h.people[*p as usize].total(i), *p))
            .collect();
        career.sort_by_key(|x| (std::cmp::Reverse(x.0), x.1));
        let mut one: Vec<(u16, u16, PersonId)> = of
            .iter()
            .flat_map(|p| {
                h.people[*p as usize]
                    .lines
                    .iter()
                    .map(move |l| (l.2[i], l.0, *p))
            })
            .collect();
        one.sort_by_key(|x| (std::cmp::Reverse(x.0), x.1, x.2));
        b.push(head(format!("Most {name}")));
        let rows = career
            .iter()
            .zip(&one)
            .take(10)
            .enumerate()
            .map(|(n, (c, s))| {
                vec![
                    (n + 1).to_string(),
                    person(h, c.1),
                    comma(c.0 as i32),
                    format!("{}, {}", person(h, s.2), year(s.1)),
                    comma(s.0 as i32),
                ]
            });
        b.push(Block::Table {
            left: 2,
            head: ["", "In a career", "", "In a season", ""]
                .map(String::from)
                .to_vec(),
            rows: rows.collect(),
        });
    }
    page("records", "The book", "Records", b)
}

/// What to show while a new history is made: one line for each year, the biggest news of it.
/// News of a kind that was just told gives way to other news.
pub fn years_in_short(h: &History) -> Vec<(u16, String)> {
    let league = [
        Kind::Rule,
        Kind::War,
        Kind::Founding,
        Kind::Strike,
        Kind::LastWinter,
    ];
    let mut told: Vec<(Kind, u16)> = Vec::new();
    let mut out = Vec::new();
    for y in FIRST_YEAR..=LAST_YEAR {
        let of = events_where(h, |e| e.y == y);
        let kind = |i: EventId| h.events[i as usize].k;
        let title = of
            .iter()
            .copied()
            .find(|i| matches!(kind(*i), Kind::Title | Kind::NoTitle));
        let news = |i: EventId| {
            let again = told.iter().rev().find(|t| t.0 == kind(i));
            let stale = again.map_or(0, |t| 100u32.saturating_sub(12 * u32::from(y - t.1)));
            (weight(h, i) + u32::from(league.contains(&kind(i))) * 90).saturating_sub(stale)
        };
        let big = of
            .iter()
            .copied()
            .filter(|i| Some(*i) != title)
            .filter(|i| weight(h, *i) >= 35 || kind(*i) <= Kind::LastWinter)
            .max_by_key(|i| (news(*i), std::cmp::Reverse(*i)));
        told.extend(big.map(|i| (kind(i), y)));
        let lines: Vec<String> = [big, title]
            .into_iter()
            .flatten()
            .map(|i| line(h, i))
            .collect();
        out.push((y, tell::plain(&lines.join(" "))));
    }
    out
}
