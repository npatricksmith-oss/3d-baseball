//! Plays the hundred years. A season here is a set of statistical draws around each player's
//! strength in that year, not a simulated game. All numbers are estimates [E], set so that a
//! season looks like the big-league seasons of its period; every league gets its own version.

use super::*;
use crate::stream::{index, rng, shuffle, weighted};
use bb_game::roster::{NAME_POOLS, NameOrigin};
use bb_math::{KeyedRng, Purpose};
use std::collections::{BTreeMap, BTreeSet};

/// One stream of draws. Each year has one for every part of the work, so a change in one part
/// does not move the others.
struct Dice(KeyedRng);

impl Dice {
    fn new(seed: u64, year: u16, part: u16) -> Dice {
        Dice(rng(seed, Purpose::Chronicle, year as u32, part, 0))
    }
    fn chance(&mut self, p: f64) -> bool {
        self.0.uniform() < p
    }
    /// A whole number from `lo` to `hi`, both included.
    fn range(&mut self, lo: i32, hi: i32) -> i32 {
        lo + index(&mut self.0, (hi - lo + 1).max(1) as usize) as i32
    }
    fn normal(&mut self, mu: f64, sigma: f64) -> f64 {
        self.0.gauss(mu, sigma)
    }
    fn pick<'a, T>(&mut self, from: &'a [T]) -> &'a T {
        &from[index(&mut self.0, from.len())]
    }
    /// A count around `mean`, with about the spread of rare events.
    fn count(&mut self, mean: f64) -> f64 {
        (mean + self.0.normal() * mean.max(0.0).sqrt())
            .max(0.0)
            .round()
    }
    fn weighted(&mut self, w: &[f64]) -> usize {
        weighted(&mut self.0, w)
    }
}

/// What baseball was like in a period, for each plate appearance and pitcher.
#[derive(Clone, Copy)]
struct Env {
    runs: f64,
    hr: f64,
    k: f64,
    bb: f64,
    babip: f64,
    steals: f64,
    starter: f64,
    reliever: f64,
}

const ERAS: [(u16, &str, Env); 7] = [
    (
        1927,
        "The Lively Years",
        Env {
            runs: 4.9,
            hr: 0.0145,
            k: 0.076,
            bb: 0.084,
            babip: 0.298,
            steals: 7.0,
            starter: 238.0,
            reliever: 78.0,
        },
    ),
    (
        1942,
        "The Lean Years",
        Env {
            runs: 4.05,
            hr: 0.0115,
            k: 0.083,
            bb: 0.09,
            babip: 0.279,
            steals: 6.0,
            starter: 232.0,
            reliever: 80.0,
        },
    ),
    (
        1947,
        "The Golden Years",
        Env {
            runs: 4.5,
            hr: 0.0225,
            k: 0.11,
            bb: 0.095,
            babip: 0.279,
            steals: 5.0,
            starter: 222.0,
            reliever: 88.0,
        },
    ),
    (
        1963,
        "The Years of the Arm",
        Env {
            runs: 3.75,
            hr: 0.0205,
            k: 0.153,
            bb: 0.08,
            babip: 0.274,
            steals: 8.0,
            starter: 246.0,
            reliever: 92.0,
        },
    ),
    (
        1973,
        "The Running Years",
        Env {
            runs: 4.3,
            hr: 0.021,
            k: 0.14,
            bb: 0.086,
            babip: 0.284,
            steals: 16.0,
            starter: 230.0,
            reliever: 88.0,
        },
    ),
    (
        1994,
        "The Thunder Years",
        Env {
            runs: 4.95,
            hr: 0.029,
            k: 0.17,
            bb: 0.09,
            babip: 0.298,
            steals: 12.0,
            starter: 202.0,
            reliever: 68.0,
        },
    ),
    (
        2008,
        "The Radar Years",
        Env {
            runs: 4.4,
            hr: 0.0285,
            k: 0.21,
            bb: 0.083,
            babip: 0.297,
            steals: 11.0,
            starter: 180.0,
            reliever: 62.0,
        },
    ),
];

/// The places of a club that the history follows: four starters, the late reliever, eight
/// fielders and the designated hitter.
const SLOTS: usize = 14;
const RP: usize = 4;
const DH: usize = 13;
/// The role of each place (`Role` numbers). A designated hitter is a first baseman or a corner
/// outfielder by trade.
const SLOT_ROLE: [u8; SLOTS] = [0, 0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 3];

/// What the simulation knows of a player and does not store.
#[derive(Clone)]
struct Form {
    peak: f64,
    decline: f64,
    /// Contact, power, eye, speed, glove for a hitter; strikeouts, control, stamina for a pitcher.
    shape: [f64; 5],
    /// He is away until this year (service, a ban).
    away: u16,
    /// He does not play after this year.
    until: u16,
    club: Option<u8>,
    hurt: bool,
}

struct Feud {
    a: PersonId,
    b: PersonId,
    event: EventId,
    since: u16,
}

struct Spell {
    club: u8,
    event: EventId,
    since: u16,
    name: String,
    echo: u16,
}

struct Keepsake {
    relic: usize,
    holder: PersonId,
    event: EventId,
    lost: Option<u16>,
}

struct ClubState {
    slots: [Option<PersonId>; SLOTS],
    manager: PersonId,
    owner: PersonId,
    writer: PersonId,
    /// Quarrels and scandals, in runs.
    mood: f64,
    last_title: Option<u16>,
    began: u16,
    losing: u8,
}

/// Season records that make news: the statistic, the value, who, when and the record event.
type Mark = (i32, PersonId, u16, Option<EventId>);

struct World {
    seed: u64,
    h: History,
    form: BTreeMap<PersonId, Form>,
    clubs: Vec<Option<ClubState>>,
    names: BTreeSet<(String, String)>,
    feuds: Vec<Feud>,
    spells: Vec<Spell>,
    keepsakes: Vec<Keepsake>,
    goats: BTreeMap<PersonId, EventId>,
    commissioner: PersonId,
    marks: BTreeMap<i32, Mark>,
    ballots: BTreeMap<PersonId, u8>,
    reached: BTreeSet<(PersonId, i32, i32)>,
    /// Shuffled orders of the word lists, so that nothing comes back until all have been used.
    decks: BTreeMap<&'static str, Vec<usize>>,
    rules: Vec<(u16, &'static str)>,
    dh_from: u16,
    playoffs_from: u16,
    wild_from: u16,
    free_from: u16,
    strike: (u16, bool),
    hall_from: u16,
}

pub(super) fn generate(seed: u64) -> History {
    let mut w = World::new(seed);
    for y in FIRST_YEAR..=LAST_YEAR {
        w.year(y);
    }
    w.finish()
}

fn origin_of(code: u8) -> NameOrigin {
    match code {
        2 => NameOrigin::Spanish,
        3 => NameOrigin::Japanese,
        4 => NameOrigin::Korean,
        _ => NameOrigin::English,
    }
}

/// The number of a season's record: what it counts, and whether a hitter holds it.
pub(super) const MARKS: [(i32, bool, usize, &str); 6] = [
    (0, true, 6, "home runs"),
    (1, true, 3, "hits"),
    (2, true, 7, "runs batted in"),
    (3, true, 10, "stolen bases"),
    (4, false, 1, "wins"),
    (5, false, 10, "strikeouts"),
];

/// Career milestones: hitters or pitchers, which number, its values, its name.
pub(super) const MILESTONES: [(bool, usize, &[i32], &str); 4] = [
    (true, 6, &[500, 600, 700], "home runs"),
    (true, 3, &[3000, 3500], "hits"),
    (false, 1, &[300], "wins"),
    (false, 10, &[3000, 4000], "strikeouts"),
];

impl World {
    fn new(seed: u64) -> World {
        let mut d = Dice::new(seed, 0, 0);
        let mut eras: Vec<(u16, String)> = Vec::new();
        for (i, (from, name, _)) in ERAS.iter().enumerate() {
            let shift = if i == 0 || i == 1 { 0 } else { d.range(-2, 2) };
            eras.push(((*from as i32 + shift) as u16, name.to_string()));
        }
        let at = |d: &mut Dice, lo: i32, hi: i32| d.range(lo, hi) as u16;
        let rules = vec![
            (at(&mut d, 1929, 1933), "radio"),
            (at(&mut d, 1935, 1940), "night"),
            (at(&mut d, 1948, 1952), "tv"),
            (at(&mut d, 1953, 1958), "helmets"),
            (1969, "divisions"),
            (at(&mut d, 1970, 1973), "mound"),
            (at(&mut d, 1974, 1977), "dh"),
            (at(&mut d, 1978, 1980), "freedom"),
            (at(&mut d, 1995, 1997), "wildcard"),
            (1998, "interleague"),
            (at(&mut d, 2008, 2013), "video"),
            (at(&mut d, 2021, 2023), "clock"),
        ];
        let when = |code: &str| rules.iter().find(|r| r.1 == code).unwrap().0;
        let mut w = World {
            seed,
            form: BTreeMap::new(),
            clubs: (0..CLUBS).map(|_| None).collect(),
            names: BTreeSet::new(),
            feuds: Vec::new(),
            spells: Vec::new(),
            keepsakes: Vec::new(),
            goats: BTreeMap::new(),
            commissioner: 0,
            marks: BTreeMap::new(),
            ballots: BTreeMap::new(),
            reached: BTreeSet::new(),
            decks: BTreeMap::new(),
            dh_from: when("dh"),
            playoffs_from: when("divisions"),
            wild_from: when("wildcard"),
            free_from: when("freedom"),
            strike: (d.range(1981, 1993) as u16, d.chance(0.4)),
            hall_from: d.range(1936, 1940) as u16,
            rules,
            h: History {
                version: VERSION,
                seed,
                cup: String::new(),
                hall_town: d.pick(words::HALL_TOWNS).to_string(),
                eras,
                clubs: Vec::new(),
                people: Vec::new(),
                relics: Vec::new(),
                seasons: Vec::new(),
                events: Vec::new(),
                talks: Vec::new(),
            },
        };
        w.lay_out_clubs(&mut d);
        let boss = w.make_person(&mut d, 1927, (50, 62), false);
        w.commissioner = boss;
        w.h.people[boss as usize]
            .stints
            .push(Stint(Job::Commissioner, 0, 1927, LAST_YEAR));
        w.h.cup = format!(
            "the {} {}",
            w.h.people[boss as usize].family,
            d.pick(words::CUP_WORDS)
        );
        w
    }

    /// Who begins when and where: sixteen founding clubs, eight in each league, then fourteen
    /// more. Today's name is always the last one.
    fn lay_out_clubs(&mut self, d: &mut Dice) {
        const OLD: [usize; 15] = [0, 1, 3, 5, 6, 7, 8, 15, 16, 18, 20, 21, 22, 23, 24];
        let today = crate::teams::default_teams();
        let mut begins = [0u16; CLUBS];
        for league in 0..2 {
            let mut left: Vec<usize> = (league * 15..league * 15 + 15).collect();
            for (year, n) in [
                (1927u16, 8),
                (d.range(1960, 1962) as u16, 2),
                (1969, 2),
                (1977, 2),
                (1998, 1),
            ] {
                for _ in 0..n {
                    let w: Vec<f64> = left
                        .iter()
                        .map(|c| if OLD.contains(c) { 6.0 } else { 1.0 })
                        .collect();
                    let c = left.remove(d.weighted(&w));
                    begins[c] = year;
                }
            }
        }
        // Both leagues grow in the same year.
        let grow = begins
            .iter()
            .copied()
            .filter(|y| (1960..=1962).contains(y))
            .min()
            .unwrap();
        begins
            .iter_mut()
            .filter(|y| (1960..=1962).contains(*y))
            .for_each(|y| *y = grow);
        let (mut cities, mut nicks, mut papers) = (
            words::OLD_CITIES.to_vec(),
            words::OLD_NICKNAMES.to_vec(),
            words::PAPERS.to_vec(),
        );
        shuffle(&mut d.0, &mut cities);
        shuffle(&mut d.0, &mut nicks);
        shuffle(&mut d.0, &mut papers);
        let mut park_names: Vec<String> = words::PARK_A
            .iter()
            .flat_map(|a| words::PARK_B.iter().map(move |b| format!("{a} {b}")))
            .collect();
        shuffle(&mut d.0, &mut park_names);
        let mut notes: Vec<u8> = Vec::new();
        for (c, t) in today.iter().enumerate() {
            let from = begins[c];
            let mut names = Vec::new();
            let mut move_year = None;
            if from == FIRST_YEAR {
                let stays = OLD.contains(&c) && d.chance(0.8);
                if !stays && let Some(city) = cities.pop() {
                    let y = d.range(1952, 1974) as u16;
                    names.push((
                        from,
                        city.to_string(),
                        nicks.pop().unwrap_or("Nine").to_string(),
                    ));
                    move_year = Some(y);
                } else if d.chance(0.5)
                    && let Some(nick) = nicks.pop()
                {
                    names.push((from, t.city.clone(), nick.to_string()));
                    names.push((
                        d.range(1931, 1958) as u16,
                        t.city.clone(),
                        t.nickname.clone(),
                    ));
                }
            } else if from < 1990
                && d.chance(0.18)
                && let Some(city) = cities.pop()
            {
                names.push((
                    from,
                    city.to_string(),
                    nicks.pop().unwrap_or("Nine").to_string(),
                ));
                move_year = Some(from + d.range(7, 18) as u16);
            }
            if let Some(y) = move_year {
                names.push((y, t.city.clone(), t.nickname.clone()));
            }
            if names.is_empty() {
                names.push((from, t.city.clone(), t.nickname.clone()));
            }
            // Ballparks last forty years or so; a move always needs a new one.
            let mut parks = Vec::new();
            let mut y = from;
            while y <= 2015 {
                if notes.is_empty() {
                    notes = (0..words::PARK_NOTES.len() as u8).collect();
                    shuffle(&mut d.0, &mut notes);
                }
                parks.push(Park {
                    from: y,
                    name: park_names.pop().unwrap(),
                    note: notes.pop().unwrap(),
                });
                let next = y + d.range(26, 52) as u16;
                y = match move_year {
                    Some(m) if y < m && next + 4 > m => m,
                    _ => next,
                };
            }
            // The last one is the ballpark that the club plays in now.
            if let Some(last) = parks.last_mut() {
                last.name = bb_game::park::get(c as u16).name.to_string();
            }
            let mut p = vec![(from, papers.pop().unwrap_or("News").to_string())];
            if let Some(m) = move_year {
                p.push((
                    m,
                    words::PAPERS[(c * 7 + 3) % words::PAPERS.len()].to_string(),
                ));
            }
            self.h.clubs.push(Club {
                names,
                parks,
                papers: p,
                league: t.league,
                division: t.division,
            });
        }
    }

    // ---- People ----

    /// The next item of a word list. Nothing repeats until the whole list has been used.
    fn deal(&mut self, d: &mut Dice, deck: &'static str, n: usize) -> usize {
        let cards = self.decks.entry(deck).or_default();
        if cards.is_empty() {
            cards.extend(0..n);
            shuffle(&mut d.0, cards);
        }
        cards.pop().unwrap()
    }

    fn make_person(&mut self, d: &mut Dice, y: u16, age: (i32, i32), she: bool) -> PersonId {
        let born = y - d.range(age.0, age.1) as u16;
        let period = if born < 1935 {
            0
        } else if born < 1968 {
            1
        } else {
            2
        };
        let family = loop {
            let f = d.pick(words::FAMILY).to_string();
            let g = if she {
                d.pick(&words::WOMEN[[0..15, 11..22, 19..30][period].clone()])
            } else {
                d.pick(words::GIVEN[period])
            }
            .to_string();
            if self.names.insert((g.clone(), f.clone())) {
                break (g, f);
            }
        };
        self.add(d, family, born, she, 1, None)
    }

    fn add(
        &mut self,
        d: &mut Dice,
        name: (String, String),
        born: u16,
        she: bool,
        origin: u8,
        home: Option<String>,
    ) -> PersonId {
        let home = home.unwrap_or_else(|| match origin {
            2 => {
                let (country, town) = d.pick(words::TOWNS_SPANISH);
                format!("{town}, {country}")
            }
            3 => d.pick(words::TOWNS_JAPAN).to_string(),
            4 => d.pick(words::TOWNS_KOREA).to_string(),
            _ => d.pick(words::TOWNS).to_string(),
        });
        let id = self.h.people.len() as PersonId;
        let died = born + d.normal(80.0, 9.0).clamp(58.0, 101.0) as u16;
        self.h.people.push(Person {
            given: name.0,
            family: name.1,
            nick: None,
            she,
            born,
            died: (died <= LAST_YEAR).then_some(died),
            home,
            origin,
            role: None,
            voice: d.range(0, 7) as u8,
            temper: (d.normal(0.0, 45.0).clamp(-100.0, 100.0)) as i8,
            lines: Vec::new(),
            stints: Vec::new(),
            kin: Vec::new(),
            hall: None,
            open: false,
            living: None,
        });
        id
    }

    /// A new player for a role. `edge` moves his level: the first players of 1927 are grown men.
    fn make_player(
        &mut self,
        d: &mut Dice,
        y: u16,
        role: u8,
        age: (i32, i32),
        relation: Option<(PersonId, Kin)>,
    ) -> PersonId {
        let t = ((y as f64 - 1935.0) / 65.0).clamp(0.0, 1.0);
        let shares = [
            1.0 - 0.36 * t,
            0.03 + 0.24 * t,
            if y >= 1965 { 0.05 * t } else { 0.0 },
            if y >= 1994 { 0.03 } else { 0.0 },
        ];
        let mut origin = d.weighted(&shares) as u8 + 1;
        let born = y - d.range(age.0, age.1) as u16;
        let mut home = None;
        if let Some((kin, _)) = relation {
            origin = self.h.people[kin as usize].origin;
            home = Some(self.h.people[kin as usize].home.clone());
        }
        let pool = NAME_POOLS
            .iter()
            .find(|p| p.origin == origin_of(origin))
            .unwrap();
        let period = if born < 1935 {
            0
        } else if born < 1968 {
            1
        } else {
            2
        };
        let mut tries = 0;
        let name = loop {
            let (g, f) = if origin == 1 {
                (
                    d.pick(words::GIVEN[period]).to_string(),
                    d.pick(words::FAMILY).to_string(),
                )
            } else {
                (
                    d.pick(pool.given).to_string(),
                    d.pick(pool.family).to_string(),
                )
            };
            let f = relation.map_or(f, |(kin, _)| self.h.people[kin as usize].family.clone());
            tries += 1;
            let real = words::REAL_NAMES.iter().any(|(a, b)| *a == g && *b == f);
            if (!real && self.names.insert((g.clone(), f.clone()))) || tries > 400 {
                break (g, f);
            }
        };
        let id = self.add(d, name, born, false, origin, home);
        self.h.people[id as usize].role = Some(role);
        let bias: [f64; 5] = match role {
            2 => [-0.2, 0.1, 0.0, -1.2, 0.5],
            3 => [0.0, 0.7, 0.3, -0.8, -0.3],
            4 => [0.3, -0.7, 0.0, 0.5, 0.3],
            5 => [0.0, 0.3, 0.0, -0.3, 0.1],
            6 => [0.1, -0.7, -0.2, 0.7, 0.7],
            7 => [0.0, 0.5, 0.2, 0.0, -0.4],
            8 => [0.2, -0.3, 0.0, 1.0, 0.6],
            9 => [0.0, 0.5, 0.1, 0.0, 0.0],
            _ => [0.0; 5],
        };
        let star = if d.chance(0.035) { 1.15 } else { 0.0 };
        self.form.insert(
            id,
            Form {
                peak: (d.normal(0.25, 0.8) + star).min(3.1),
                decline: d.normal(0.22, 0.06).clamp(0.1, 0.4),
                shape: std::array::from_fn(|i| bias[i] + d.normal(0.0, 0.65)),
                away: 0,
                until: u16::MAX,
                club: None,
                hurt: false,
            },
        );
        id
    }

    fn rating(&self, id: PersonId, y: u16) -> f64 {
        let f = &self.form[&id];
        let age = (y - self.h.people[id as usize].born) as f64;
        let youth = (26.5 - age).max(0.0);
        let old = (age - 30.0).max(0.0);
        // The last ten years hurry the men who must be gone before the clubs of today begin.
        f.peak - 0.17 * youth - f.decline * old - 0.013 * old * old
    }

    fn playing(&self, id: PersonId) -> bool {
        self.form.get(&id).is_some_and(|f| f.club.is_some())
    }

    fn event(&mut self, y: u16, m: u8, d: u8, k: Kind) -> &mut Event {
        self.h.events.push(Event {
            y,
            m,
            d,
            k,
            who: vec![],
            clubs: vec![],
            n: vec![],
            s: vec![],
            why: None,
        });
        self.h.events.last_mut().unwrap()
    }

    fn last_event(&self) -> EventId {
        self.h.events.len() as EventId - 1
    }

    fn env(&self, y: u16) -> Env {
        let i = self.h.eras.iter().rposition(|e| e.0 <= y).unwrap_or(0);
        let now = ERAS[i].2;
        let since = (y - self.h.eras[i].0) as f64;
        if i == 0 || since >= 3.0 {
            return now;
        }
        let (was, t) = (ERAS[i - 1].2, (since + 1.0) / 4.0);
        let mix = |a: f64, b: f64| a + (b - a) * t;
        Env {
            runs: mix(was.runs, now.runs),
            hr: mix(was.hr, now.hr),
            k: mix(was.k, now.k),
            bb: mix(was.bb, now.bb),
            babip: mix(was.babip, now.babip),
            steals: mix(was.steals, now.steals),
            starter: mix(was.starter, now.starter),
            reliever: mix(was.reliever, now.reliever),
        }
    }

    fn active(&self) -> Vec<u8> {
        (0..CLUBS as u8)
            .filter(|c| self.clubs[*c as usize].is_some())
            .collect()
    }

    fn state(&mut self, c: u8) -> &mut ClubState {
        self.clubs[c as usize].as_mut().unwrap()
    }

    fn men(&self) -> Vec<(u8, usize, PersonId)> {
        let mut out = Vec::new();
        for (c, s) in self.clubs.iter().enumerate() {
            if let Some(s) = s {
                out.extend(
                    s.slots
                        .iter()
                        .enumerate()
                        .filter_map(|(i, p)| p.map(|p| (c as u8, i, p))),
                );
            }
        }
        out
    }

    // ---- A year ----

    fn year(&mut self, y: u16) {
        self.before_the_season(y);
        self.fill(y);
        let (scores, games) = self.play(y);
        self.stories(y);
        self.standings(y, games, &scores);
        self.awards(y);
        self.feats(y, games);
        self.winter(y);
    }

    fn before_the_season(&mut self, y: u16) {
        let mut d = Dice::new(self.seed, y, 1);
        if y == FIRST_YEAR {
            let (boss, cup) = (self.commissioner, self.h.cup.clone());
            let e = self.event(y, 2, 11, Kind::Founding);
            e.who = vec![boss];
            e.n = vec![16];
            e.s = vec![cup];
        }
        for c in 0..CLUBS as u8 {
            let club = self.h.clubs[c as usize].clone();
            let from = club.names[0].0;
            if from == y {
                let owner = self.make_person(&mut d, y, (42, 66), false);
                let she = d.chance(0.05 + 0.3 * ((y as f64 - 1950.0) / 70.0).max(0.0));
                let writer = self.make_person(&mut d, y, (28, 45), she);
                let manager = self.make_person(&mut d, y, (40, 58), false);
                for (id, job) in [
                    (owner, Job::Owner),
                    (writer, Job::Writer),
                    (manager, Job::Manager),
                ] {
                    self.h.people[id as usize]
                        .stints
                        .push(Stint(job, c, y, LAST_YEAR));
                }
                self.clubs[c as usize] = Some(ClubState {
                    slots: [None; SLOTS],
                    manager,
                    owner,
                    writer,
                    mood: 0.0,
                    last_title: None,
                    began: y,
                    losing: 0,
                });
                if y > FIRST_YEAR {
                    let e = self.event(y, 1, 20 + c % 9, Kind::Expansion);
                    e.clubs = vec![c];
                    e.who = vec![owner];
                }
            }
            if let Some(i) = club.names.iter().skip(1).position(|n| n.0 == y) {
                let (old, new) = (&club.names[i], &club.names[i + 1]);
                let owner = self.state(c).owner;
                let moved = old.1 != new.1;
                let e = self.event(
                    y,
                    1,
                    5 + c % 20,
                    if moved { Kind::Move } else { Kind::Rename },
                );
                e.clubs = vec![c];
                e.who = vec![owner];
                e.s = vec![old.1.clone(), old.2.clone(), new.1.clone(), new.2.clone()];
            }
            if club.parks.iter().skip(1).any(|p| p.from == y)
                && !club.names.iter().any(|n| n.0 == y)
            {
                let i = club.parks.iter().position(|p| p.from == y).unwrap();
                let mut why = None;
                if y > 1930 && y < 1975 && d.chance(0.4) {
                    let day = d.range(1, 28) as u8;
                    let e = self.event(y - 1, 11, day, Kind::Fire);
                    e.clubs = vec![c];
                    e.s = vec![club.parks[i - 1].name.clone()];
                    why = Some(self.last_event());
                }
                let e = self.event(y, 4, 10 + c % 5, Kind::NewPark);
                e.clubs = vec![c];
                e.s = vec![club.parks[i].name.clone(), club.parks[i - 1].name.clone()];
                e.why = why;
            }
        }
        for (_, code) in self.rules.clone().iter().filter(|r| r.0 == y) {
            let boss = self.commissioner;
            let e = self.event(y, 2, 3 + (code.len() as u8) * 2, Kind::Rule);
            e.who = vec![boss];
            e.s = vec![code.to_string()];
        }
        if y == self.hall_from {
            let town = self.h.hall_town.clone();
            self.event(y, 1, 3, Kind::HallOpens).s = vec![town];
        }
        // The commissioner's chair.
        let boss = &self.h.people[self.commissioner as usize];
        let since = boss.stints[0].2;
        if y > since + 9
            && (y - boss.born > 76 || boss.died.is_some_and(|x| x <= y + 1) || d.chance(0.06))
        {
            let old = self.commissioner;
            self.h.people[old as usize].stints[0].3 = y - 1;
            let she = y > 1990 && d.chance(0.4);
            let new = self.make_person(&mut d, y, (45, 60), she);
            self.h.people[new as usize]
                .stints
                .push(Stint(Job::Commissioner, 0, y, LAST_YEAR));
            self.commissioner = new;
            self.event(y, 1, 9, Kind::Commissioner).who = vec![new, old];
        }
        // Years of service: many men go for one to three seasons.
        if (1942..=1945).contains(&y) {
            let mut gone = 0;
            for (c, slot, id) in self.men() {
                let age = y - self.h.people[id as usize].born;
                if self.h.people[id as usize].origin == 1
                    && age < 36
                    && d.chance([0.24, 0.3, 0.22, 0.08][y as usize - 1942])
                {
                    let back = d.range(1944, 1946).max(y as i32 + 1) as u16;
                    self.form.get_mut(&id).unwrap().away = back;
                    self.state(c).slots[slot] = None;
                    gone += 1;
                    if self.h.people[id as usize].score() > 170 {
                        let e = self.event(y, 2, d.range(1, 28) as u8, Kind::Service);
                        e.who = vec![id];
                        e.clubs = vec![c];
                        e.n = vec![(back - y) as i32];
                    }
                }
            }
            if y == 1942 {
                self.event(y, 1, 15, Kind::War).n = vec![gone];
            }
        }
    }

    /// Fill every open place with the best man there is: one who comes back, a free agent from
    /// another club, or the best of a few newcomers. A man who has slipped too far loses his.
    fn fill(&mut self, y: u16) {
        let mut d = Dice::new(self.seed, y, 2);
        let mut back: Vec<PersonId> = self
            .form
            .iter()
            .filter(|(id, f)| {
                f.club.is_some()
                    && f.away == y
                    && self.h.people[**id as usize].last().is_some_and(|l| l < y)
            })
            .map(|(id, _)| *id)
            .collect();
        for id in back.drain(..) {
            let club = self.form[&id].club.unwrap();
            let role = self.h.people[id as usize].role.unwrap();
            let r = self.rating(id, y);
            let places: Vec<usize> = (0..SLOTS)
                .filter(|i| SLOT_ROLE[*i] == role && *i != DH)
                .collect();
            let worst = places.iter().copied().min_by(|a, b| {
                let rate = |i: usize| {
                    self.clubs[club as usize].as_ref().unwrap().slots[i]
                        .map_or(-9.0, |p| self.rating(p, y))
                };
                rate(*a).total_cmp(&rate(*b))
            });
            let place = worst.unwrap();
            let now = self.clubs[club as usize].as_ref().unwrap().slots[place];
            if r > now.map_or(-9.0, |p| self.rating(p, y)) && r > -1.0 {
                if let Some(p) = now {
                    self.release(p, y);
                }
                self.state(club).slots[place] = Some(id);
            } else {
                self.form.get_mut(&id).unwrap().club = None;
            }
        }
        for c in self.active() {
            let slots = if y >= self.dh_from { SLOTS } else { DH };
            for (slot, usual) in SLOT_ROLE.iter().enumerate().take(slots) {
                if slot == RP && y < 1947 {
                    continue;
                }
                let now = self.clubs[c as usize].as_ref().unwrap().slots[slot];
                if let Some(p) = now {
                    let f = &self.form[&p];
                    if self.rating(p, y) + d.normal(0.0, 0.2) > -0.3 && f.until >= y && f.away <= y
                    {
                        continue;
                    }
                    if f.away <= y {
                        self.release(p, y);
                    }
                }
                let role = if slot == DH {
                    *d.pick(&[3u8, 3, 7, 9])
                } else {
                    *usual
                };
                let first = y == FIRST_YEAR || self.clubs[c as usize].as_ref().unwrap().began == y;
                let id = self.newcomer(&mut d, y, role, first, c);
                self.form.get_mut(&id).unwrap().club = Some(c);
                self.state(c).slots[slot] = Some(id);
            }
        }
    }

    fn release(&mut self, id: PersonId, _y: u16) {
        self.form.get_mut(&id).unwrap().club = None;
    }

    fn newcomer(&mut self, d: &mut Dice, y: u16, role: u8, first: bool, c: u8) -> PersonId {
        // The son or brother of a man in this history, now and then.
        if !first && (1945..=2006).contains(&y) && d.chance(0.012) {
            let fathers: Vec<PersonId> = (0..self.h.people.len() as u32)
                .filter(|i| {
                    let p = &self.h.people[*i as usize];
                    p.lines.len() >= 7
                        && p.score() > 90
                        && (22..=36).contains(&(y as i32 - 22 - p.born as i32))
                        && p.kin.is_empty()
                })
                .collect();
            if !fathers.is_empty() {
                let father = *d.pick(&fathers);
                let id = self.make_player(d, y, role, (21, 23), Some((father, Kin::Father)));
                // The father was at least twenty.
                let born = self.h.people[father as usize].born + 21;
                let p = &mut self.h.people[id as usize];
                p.born = p.born.max(born);
                p.kin.push((father, Kin::Father));
                self.h.people[father as usize].kin.push((id, Kin::Son));
                let f = self.form.get_mut(&id).unwrap();
                f.peak = f.peak.max(0.5);
                let day = d.range(3, 27) as u8;
                let e = self.event(y, 4, day, Kind::Kin);
                e.who = vec![id, father];
                e.clubs = vec![c];
                e.n = vec![0];
                return id;
            }
        }
        if !first && (1930..=2004).contains(&y) && d.chance(0.012) {
            let brothers: Vec<PersonId> = self
                .men()
                .into_iter()
                .filter(|(_, _, p)| {
                    let p = &self.h.people[*p as usize];
                    p.kin.is_empty() && (23..=28).contains(&(y - p.born))
                })
                .map(|m| m.2)
                .collect();
            if !brothers.is_empty() {
                let brother = *d.pick(&brothers);
                let id = self.make_player(d, y, role, (20, 22), Some((brother, Kin::Brother)));
                self.h.people[id as usize].kin.push((brother, Kin::Brother));
                self.h.people[brother as usize].kin.push((id, Kin::Brother));
                let day = d.range(1, 30) as u8;
                let e = self.event(y, 5, day, Kind::Kin);
                e.who = vec![id, brother];
                e.clubs = vec![c];
                e.n = vec![1];
                return id;
            }
        }
        let tries = if first { 2 } else { 3 };
        let ages = if first { (22, 33) } else { (20, 25) };
        let mut best: Option<(PersonId, f64)> = None;
        for _ in 0..tries {
            let id = self.make_player(d, y, role, ages, None);
            let r = self.rating(id, y);
            match best {
                Some((_, b)) if b >= r => self.forget(id),
                _ => {
                    if let Some((old, _)) = best {
                        // `old` is not the last person, so swap the better one into its place.
                        let n = self.h.people.len() - 1;
                        self.h.people.swap(old as usize, n);
                        let f = self.form.remove(&id).unwrap();
                        self.form.insert(old, f);
                        let gone = self.h.people.pop().unwrap();
                        self.names.remove(&(gone.given, gone.family));
                        best = Some((old, r));
                    } else {
                        best = Some((id, r));
                    }
                }
            }
        }
        let id = best.unwrap().0;
        if d.chance(0.16) {
            let nick = self.deal(d, "nick", words::NICKNAMES.len());
            self.h.people[id as usize].nick = Some(nick as u8);
        }
        id
    }

    /// Take back the last person made.
    fn forget(&mut self, id: PersonId) {
        debug_assert_eq!(id as usize, self.h.people.len() - 1);
        let gone = self.h.people.pop().unwrap();
        self.names.remove(&(gone.given, gone.family));
        self.form.remove(&id);
    }

    // ---- The season's numbers ----

    /// Every man's season, and from them each club's runs above the average. Also the length of
    /// the season.
    fn play(&mut self, y: u16) -> (Vec<f64>, u16) {
        let mut d = Dice::new(self.seed, y, 3);
        let games: u16 = if y == self.strike.0 {
            108
        } else if y < 1961 {
            154
        } else {
            162
        };
        let env = self.env(y);
        let season = games as f64 / 162.0;
        let mut offense: Vec<(PersonId, u8, usize, [f64; 11], f64, f64)> = Vec::new();
        let mut runs = vec![0.0; CLUBS];
        for (c, slot, id) in self.men() {
            let form = self.form[&id].clone();
            let r = self.rating(id, y) + d.normal(0.0, 0.28);
            let mut share = d.normal(0.93, 0.05).clamp(0.6, 1.0);
            if form.hurt || d.chance(0.07) {
                share *= d.normal(0.5, 0.15).clamp(0.2, 0.85);
            }
            if slot > RP {
                let [contact, power, eye, speed, glove] = form.shape;
                let pa = 4.25 * games as f64 * share * d.normal(1.0, 0.02);
                let bb = env.bb * (0.27 * (eye + 0.5 * r)).exp();
                let k = env.k * (-0.24 * (contact + 0.4 * r) + 0.12 * power).exp();
                let hr =
                    env.hr * soft(0.52 * (power + 0.5 * r), 1.75 - (env.hr - 0.0145) * 38.0).exp();
                let babip = env.babip + 0.0125 * (contact * 0.8 + 0.75 * r) + 0.004 * speed;
                let (walks, ks, homers) = (
                    d.count(pa * bb),
                    d.count(pa * k.min(0.36)),
                    d.count(pa * hr),
                );
                let ab = (pa - walks) * 0.985;
                let in_play = (ab - ks - homers).max(1.0);
                let hits = (in_play * babip + d.normal(0.0, (in_play * 0.2).sqrt())).max(1.0);
                let doubles = d.count(hits * (0.21 + 0.015 * power));
                let triples = d.count(
                    hits * (0.032 * (0.45 * speed).exp()) * if y < 1945 { 1.5 } else { 0.85 },
                );
                let singles = (hits - doubles - triples).max(0.0);
                let steals =
                    d.count(env.steals * soft(0.95 * speed, 2.0).exp() * share * season * 0.8);
                let value = 0.32 * walks
                    + 0.47 * singles
                    + 0.78 * doubles
                    + 1.05 * triples
                    + 1.4 * homers
                    + 0.15 * steals
                    - 0.27 * (ab - hits - homers);
                let level = (env.runs / 4.5).sqrt();
                let rbi = (1.72 * homers + 0.27 * hits * level) * d.normal(1.0, 0.08);
                let scored =
                    homers + 0.29 * level * (hits + walks) * d.normal(1.0, 0.07) + 0.12 * steals;
                let line = [
                    games as f64 * share,
                    ab,
                    scored,
                    hits + homers,
                    doubles,
                    triples,
                    homers,
                    rbi,
                    walks,
                    ks,
                    steals,
                ];
                offense.push((
                    id,
                    c,
                    slot,
                    line,
                    value,
                    5.5 * (glove + 0.3 * r) * share * season,
                ));
            } else {
                let [stuff, control, stamina, ..] = form.shape;
                let ip = if slot == RP {
                    env.reliever
                } else {
                    env.starter * (1.0 - 0.05 * slot as f64)
                };
                let ip = ip * share * season * (0.05 * stamina + 0.05 * r).exp();
                let era = env.runs
                    * 0.92
                    * (-0.165 * (r + 0.25) - 0.04 * (stuff + control)).exp()
                    * d.normal(1.0, if slot == RP { 0.17 } else { 0.095 });
                let era = era.max(0.6);
                let er = (era * ip / 9.0).round();
                let allowed = er + d.count(er * 0.09);
                let batters = ip * 4.2;
                let ks = d.count(batters * env.k * soft(0.27 * stuff + 0.1 * r, 0.62).exp());
                let walks = d.count(batters * env.bb * (-0.28 * control - 0.05 * r).exp());
                let homers = d.count(batters * env.hr * (-0.12 * r).exp());
                let hits = d
                    .count((batters - ks - walks - homers).max(1.0) * (env.babip - 0.006 * r))
                    + homers;
                let starts = if slot == RP {
                    ip / 1.35
                } else {
                    ip / if y < 1975 { 6.9 } else { 6.3 }
                };
                let line = [
                    starts.round(),
                    0.0,
                    0.0,
                    0.0,
                    (ip * 3.0).round(),
                    hits,
                    allowed,
                    er,
                    homers,
                    walks,
                    ks,
                ];
                let above = env.runs * ip / 9.0 - allowed;
                runs[c as usize] += above;
                let worth = above + env.runs * 0.22 * ip / 9.0;
                self.write(y, id, c, line, if slot == RP { worth * 1.5 } else { worth });
            }
        }
        let (sum, count) = offense
            .iter()
            .fold((0.0, 0.0), |(v, n), o| (v + o.4, n + o.3[1] + o.3[8]));
        for (id, c, slot, line, value, glove) in offense {
            let pa = line[1] + line[8];
            let bat = value - sum / count * pa;
            let place = [
                0.0, 0.0, 0.0, 0.0, 0.0, 8.0, -9.0, 3.0, 2.0, 7.0, -5.0, 3.0, -5.0, -13.0,
            ][slot];
            let glove = if slot == DH { 0.0 } else { glove };
            runs[c as usize] += bat + glove;
            self.write(y, id, c, line, bat + glove + (place + 19.0) * pa / 680.0);
        }
        for id in self.form.keys().copied().collect::<Vec<_>>() {
            self.form.get_mut(&id).unwrap().hurt = false;
        }
        for c in self.active() {
            let mood = self.state(c).mood;
            self.state(c).mood = 0.0;
            runs[c as usize] += mood + d.normal(0.0, 24.0);
        }
        // Growth keeps the new clubs poor for a time.
        for c in self.active() {
            let age = y - self.state(c).began;
            if self.state(c).began > FIRST_YEAR && age < 6 {
                runs[c as usize] -= 60.0 - 10.0 * age as f64;
            }
        }
        (runs, games)
    }

    fn write(&mut self, y: u16, id: PersonId, c: u8, line: [f64; 11], score: f64) {
        let v = line.map(|x| x.round().clamp(0.0, 9999.0) as u16);
        self.h.people[id as usize]
            .lines
            .push(Line(y, c, v, score.round() as i16));
    }

    // ---- Standings, series and the final ----

    /// How many games each pair plays: everybody the same number, as in the league of that time.
    fn pairs(&self, games: u16) -> Vec<(u8, u8, u16)> {
        let mut out = Vec::new();
        let by: [Vec<u8>; 2] = [0, 1].map(|l| {
            self.active()
                .into_iter()
                .filter(|c| self.h.clubs[*c as usize].league == l)
                .collect()
        });
        if by[0].len() == 15 {
            for (l, clubs) in by.iter().enumerate() {
                for i in 0..15usize {
                    for j in i + 1..15 {
                        let n = if i / 5 == j / 5 {
                            13
                        } else if (i + 10 - j % 5) % 5 < 2 {
                            7
                        } else {
                            6
                        };
                        out.push((clubs[i], clubs[j], n));
                    }
                    if l == 0 {
                        by[1].iter().enumerate().for_each(|(j, b)| {
                            out.push((clubs[i], *b, if i == j { 4 } else { 3 }))
                        });
                    }
                }
            }
            return out;
        }
        for clubs in &by {
            // The circle method: each round gives everybody one opponent, and the first rounds
            // carry the games that do not divide evenly.
            let n = clubs.len();
            let (base, extra) = (games as usize / (n - 1), games as usize % (n - 1));
            for round in 0..n - 1 {
                let count = base + usize::from(round < extra);
                out.push((clubs[n - 1], clubs[round], count as u16));
                for k in 1..n / 2 {
                    out.push((
                        clubs[(round + k) % (n - 1)],
                        clubs[(round + n - 1 - k) % (n - 1)],
                        count as u16,
                    ));
                }
            }
        }
        out
    }

    fn standings(&mut self, y: u16, games: u16, runs: &[f64]) {
        let mut d = Dice::new(self.seed, y, 4);
        let clubs = self.active();
        let env = self.env(y);
        let mean = clubs.iter().map(|c| runs[*c as usize]).sum::<f64>() / clubs.len() as f64;
        let strength: BTreeMap<u8, f64> = clubs
            .iter()
            .map(|c| {
                (
                    *c,
                    (0.5 + 0.92 * (runs[*c as usize] - mean) / (9.6 * games as f64))
                        .clamp(0.24, 0.72),
                )
            })
            .collect();
        let beats = |a: u8, b: u8| {
            let (p, q) = (strength[&a], strength[&b]);
            p * (1.0 - q) / (p * (1.0 - q) + q * (1.0 - p))
        };
        let mut won: BTreeMap<u8, u16> = clubs.iter().map(|c| (*c, 0)).collect();
        for (a, b, n) in self.pairs(games) {
            for _ in 0..n {
                *won.get_mut(if d.chance(beats(a, b)) { &a } else { &b })
                    .unwrap() += 1;
            }
        }
        let mut table: Vec<Row> = Vec::new();
        for c in &clubs {
            let w = won[c];
            let total = env.runs * games as f64;
            // The runs agree with the wins, as they nearly do in life.
            let diff = (w as f64 - games as f64 / 2.0) * 9.6 + d.normal(0.0, 26.0);
            let tilt = d.normal(0.0, 28.0);
            table.push((
                *c,
                w,
                games - w,
                (total + diff / 2.0 + tilt).round() as u16,
                (total - diff / 2.0 + tilt).round() as u16,
                self.division(*c, y),
            ));
        }
        // Every run that a club scored, another club allowed. All share the difference.
        let n = table.len() as i32;
        let over: i32 = table.iter().map(|r| r.3 as i32 - r.4 as i32).sum();
        for (i, row) in table.iter_mut().enumerate() {
            row.4 = row.4.saturating_add_signed(
                (over.div_euclid(n) + i32::from((i as i32) < over.rem_euclid(n))) as i16,
            );
        }
        // The regular season's best first; a level pair keeps the order of a drawn lot.
        let lots: BTreeMap<u8, f64> = clubs.iter().map(|c| (*c, d.0.uniform())).collect();
        table.sort_by(|a, b| b.1.cmp(&a.1).then(lots[&a.0].total_cmp(&lots[&b.0])));
        let mut season = Season {
            y,
            games,
            table: table.clone(),
            series: vec![],
            champion: None,
            awards: vec![],
        };
        let no_final = y == self.strike.0 && self.strike.1;
        if y == self.strike.0 {
            self.event(y, 6, 12, Kind::Strike).n = vec![games as i32, i32::from(!no_final)];
        }
        let field: [Vec<u8>; 2] = [0, 1].map(|l| {
            let of: Vec<_> = table
                .iter()
                .filter(|r| self.h.clubs[r.0 as usize].league == l)
                .collect();
            let mut first: Vec<u8> = Vec::new();
            for division in 0..3 {
                first.extend(of.iter().find(|r| r.5 == division).map(|r| r.0));
            }
            if y >= self.wild_from {
                first.extend(of.iter().find(|r| !first.contains(&r.0)).map(|r| r.0));
            }
            first.sort_by_key(|c| of.iter().position(|r| r.0 == *c));
            first
        });
        if !no_final {
            let mut pennants = Vec::new();
            for mut left in field {
                let mut round = if left.len() > 2 { 0 } else { 1 };
                while left.len() > 1 {
                    let n = left.len();
                    let next: Vec<u8> = (0..n / 2)
                        .map(|i| {
                            let need = if round == 0 || y < 1985 { 3 } else { 4 };
                            let s = self.series(
                                &mut d,
                                (y, round),
                                (left[i], left[n - 1 - i]),
                                need,
                                &beats,
                                env,
                            );
                            let winner = s.winner;
                            season.series.push(s);
                            winner
                        })
                        .collect();
                    left = next;
                    round += 1;
                }
                pennants.push(left[0]);
            }
            let s = self.series(&mut d, (y, 2), (pennants[0], pennants[1]), 4, &beats, env);
            season.champion = Some(s.winner);
            season.series.push(s);
        }
        self.h.seasons.push(season);
        self.decisions(y, &mut d);
        self.the_final(y, &mut d);
        self.pennant_races(y, &mut d);
    }

    /// The pitchers' wins, losses and saves, out of what the club won.
    fn decisions(&mut self, y: u16, d: &mut Dice) {
        let env = self.env(y);
        for (c, w, l, ..) in self.h.season(y).table.clone() {
            let share = w as f64 / (w + l) as f64;
            let staff: Vec<PersonId> = self.state(c).slots[..=RP]
                .iter()
                .flatten()
                .copied()
                .collect();
            let mut left = [w as f64 * 0.92, l as f64 * 0.92];
            for id in staff {
                let relief = self.h.people[id as usize].role == Some(1);
                let Some(line) = self.h.people[id as usize]
                    .lines
                    .last_mut()
                    .filter(|x| x.0 == y)
                else {
                    continue;
                };
                let v = &mut line.2;
                let era = v[7] as f64 * 27.0 / v[4].max(1) as f64;
                let good = (share + (env.runs * 0.92 - era) * 0.085).clamp(0.12, 0.88);
                let starts = v[0] as f64;
                let decided = if relief {
                    v[4] as f64 / 27.0
                } else {
                    starts * if y < 1975 { 0.8 } else { 0.7 }
                };
                let wins = (decided * good + d.normal(0.0, (decided * 0.12).sqrt()))
                    .round()
                    .clamp(0.0, decided.min(left[0]));
                let losses = (decided - wins).round().clamp(0.0, left[1].max(0.0));
                left[0] -= wins;
                left[1] -= losses;
                (v[1], v[2]) = (wins as u16, losses as u16);
                if relief {
                    let chances = if y < 1970 {
                        0.17
                    } else if y < 1988 {
                        0.28
                    } else {
                        0.42
                    };
                    v[3] = d.count(w as f64 * chances * (0.9 + 0.1 * good)) as u16;
                }
            }
        }
    }

    fn division(&self, c: u8, y: u16) -> u8 {
        let club = &self.h.clubs[c as usize];
        if y >= self.wild_from {
            return club.division;
        }
        if y < self.playoffs_from {
            return 0;
        }
        // Two divisions: the eastern half of the league and the western half.
        let of: Vec<u8> = self
            .active()
            .into_iter()
            .filter(|x| self.h.clubs[*x as usize].league == club.league)
            .collect();
        u8::from(of.iter().position(|x| *x == c).unwrap() >= of.len() / 2) * 2
    }

    fn series(
        &self,
        d: &mut Dice,
        (y, round): (u16, u8),
        (a, b): (u8, u8),
        need: usize,
        beats: &dyn Fn(u8, u8) -> f64,
        env: Env,
    ) -> Series {
        // A curse makes October harder, and one that ends in a few years is no story.
        let cursed = |c: u8| match self.spells.iter().find(|s| s.club == c) {
            Some(s) if round == 2 && y < s.since + 9 => 1.0,
            Some(_) if round > 0 => 0.09,
            _ => 0.0,
        };
        let p = beats(a, b) - cursed(a) + cursed(b);
        let mut wins = [0, 0];
        let mut games = Vec::new();
        while wins[0] < need && wins[1] < need {
            let first = d.chance(p);
            wins[usize::from(!first)] += 1;
            let lose = (d.normal(env.runs - 1.7, 1.7)).clamp(0.0, 11.0).round() as u8;
            let extra = d.chance(0.1);
            let margin = if extra {
                1
            } else {
                1 + d.0.uniform().powi(2).mul_add(6.0, 0.0) as u8
            };
            let innings = if extra {
                10 + (d.0.uniform().powi(3) * 7.0) as u8
            } else {
                9
            };
            games.push((first, lose + margin, lose, innings));
        }
        let a_won = wins[0] == need;
        Series {
            round,
            winner: if a_won { a } else { b },
            loser: if a_won { b } else { a },
            games: games
                .into_iter()
                .map(|(f, w, l, i)| if f == a_won { (w, l, i) } else { (l, w, i) })
                .collect(),
        }
    }

    /// The best man of a club for a part in a story: better players come up more often.
    fn someone(
        &self,
        d: &mut Dice,
        c: u8,
        slots: std::ops::Range<usize>,
        y: u16,
    ) -> Option<PersonId> {
        let men: Vec<PersonId> = self.clubs[c as usize].as_ref()?.slots[slots]
            .iter()
            .flatten()
            .copied()
            .collect();
        let men: Vec<PersonId> = men
            .into_iter()
            .filter(|p| self.h.people[*p as usize].last() == Some(y))
            .collect();
        if men.is_empty() {
            return None;
        }
        let w: Vec<f64> = men
            .iter()
            .map(|p| (0.7 * self.rating(*p, y)).exp())
            .collect();
        Some(men[d.weighted(&w)])
    }

    fn the_final(&mut self, y: u16, d: &mut Dice) {
        let day = if y < self.playoffs_from {
            d.range(5, 14)
        } else if y < self.wild_from {
            d.range(14, 23)
        } else {
            d.range(24, 31)
        } as u8;
        let Some(s) = self
            .h
            .season(y)
            .series
            .last()
            .filter(|s| s.round == 2)
            .cloned()
        else {
            self.event(y, 9, 14, Kind::NoTitle);
            return;
        };
        let (win, lose) = (s.winner, s.loser);
        let last = *s.games.last().unwrap();
        // How it ended decides whose day it was.
        let how = if last.1 == 0 && d.chance(0.8) {
            "shutout"
        } else {
            ["homer", "single", "steal", "relief", "homer", "double"]
                [d.weighted(&[3.0, 2.0, 0.8, 1.4, 2.0, 1.6])]
        };
        let how =
            if how == "relief" && self.clubs[win as usize].as_ref().unwrap().slots[RP].is_none() {
                "double"
            } else {
                how
            };
        let hero = match how {
            "shutout" => self.someone(d, win, 0..4, y),
            "relief" => self.someone(d, win, RP..RP + 1, y),
            _ => self.someone(d, win, 5..SLOTS, y),
        }
        .or_else(|| self.someone(d, win, 0..SLOTS, y))
        .expect("a champion has players");
        let drought = {
            let st = self.state(win);
            st.last_title.map_or(-1, |t| (y - t) as i32)
        };
        let (w, l) = s.wins();
        let e = self.event(y, 10, day, Kind::Title);
        e.who = vec![hero];
        e.clubs = vec![win, lose];
        e.n = vec![w as i32, l as i32, drought];
        e.s = vec![how.to_string()];
        let title = self.last_event();
        // An old goat may have his day.
        if let Some(goat) = self.goats.remove(&hero) {
            let e = self.event(y, 10, day, Kind::Redemption);
            e.who = vec![hero];
            e.clubs = vec![win];
            e.why = Some(goat);
        }
        if let Some(i) = self.spells.iter().position(|x| x.club == win) {
            let spell = self.spells.remove(i);
            let e = self.event(y, 10, day, Kind::CurseBroken);
            e.who = vec![hero];
            e.clubs = vec![win, lose];
            e.n = vec![(y - spell.since) as i32];
            e.s = vec![spell.name];
            e.why = Some(spell.event);
        }
        self.state(win).last_title = Some(y);
        // The other side of the ledger: a man whose mistake lost it.
        let close = last.0 - last.1 <= 1;
        let cursed = self.spells.iter().position(|x| x.club == lose);
        let mut fell = None;
        if close
            && l >= 2
            && d.chance(if cursed.is_some() { 0.9 } else { 0.4 })
            && let Some(who) = self.someone(d, lose, 0..DH, y)
            && !self.goats.contains_key(&who)
        {
            let pitcher = self.h.people[who as usize].is_pitcher();
            let what = if pitcher {
                ["pitch", "throw", "bag"][d.range(0, 2) as usize]
            } else {
                ["grounder", "fly", "throw", "base"][d.range(0, 3) as usize]
            };
            let e = self.event(y, 10, day, Kind::Goat);
            e.who = vec![who];
            e.clubs = vec![lose, win];
            e.s = vec![what.to_string()];
            e.why = Some(title);
            let id = self.last_event();
            self.goats.insert(who, id);
            fell = Some(who);
        }
        if let Some(i) = cursed {
            self.spells[i].echo = y;
            let (since, name, cause) = (
                self.spells[i].since,
                self.spells[i].name.clone(),
                self.spells[i].event,
            );
            let e = self.event(y, 10, day, Kind::CurseEcho);
            e.who = fell.into_iter().collect();
            e.clubs = vec![lose, win];
            e.n = vec![(y - since) as i32];
            e.s = vec![name];
            e.why = Some(cause);
        }
        // Two old enemies on opposite sides.
        let on = |w: &World, p: PersonId| w.form.get(&p).and_then(|f| f.club);
        if let Some(f) = self.feuds.iter().find(|f| {
            let (a, b) = (on(self, f.a), on(self, f.b));
            (a == Some(win) && b == Some(lose)) || (a == Some(lose) && b == Some(win))
        }) {
            let (a, b, cause) = (f.a, f.b, f.event);
            let up = on(self, a) == Some(win);
            let e = self.event(y, 10, day, Kind::FeudFinal);
            e.who = if up { vec![a, b] } else { vec![b, a] };
            e.clubs = vec![win, lose];
            e.why = Some(cause);
        }
        if y > 1928 && how == "homer" && d.chance(0.07) {
            let pitcher = self.someone(d, lose, 0..4, y);
            if let Some(p) = pitcher {
                let e = self.event(y, 10, day, Kind::CalledShot);
                e.who = vec![hero, p];
                e.clubs = vec![win, lose];
                e.why = Some(title);
            }
        }
    }

    fn pennant_races(&mut self, y: u16, d: &mut Dice) {
        let table = self.h.season(y).table.clone();
        for l in 0..2 {
            for division in 0..3 {
                let of: Vec<_> = table
                    .iter()
                    .filter(|r| self.h.clubs[r.0 as usize].league == l && r.5 == division)
                    .collect();
                if of.len() > 1 && of[0].1 - of[1].1 <= 2 && of[1].1 > of[1].2 + 14 && d.chance(0.2)
                {
                    let e = self.event(y, 9, 28, Kind::Collapse);
                    e.clubs = vec![of[1].0, of[0].0];
                    e.n = vec![d.range(7, 12), (of[0].1 - of[1].1) as i32];
                }
            }
        }
        for r in &table {
            let st = self.state(r.0);
            st.losing = if r.1 < r.2 { st.losing + 1 } else { 0 };
        }
        let last = table.last().unwrap();
        if (last.1 as f64) < 0.335 * (last.1 + last.2) as f64 {
            let e = self.event(y, 9, 29, Kind::Doormat);
            e.clubs = vec![last.0];
            e.n = vec![last.1 as i32, last.2 as i32];
        }
    }

    // ---- Awards and feats ----

    fn awards(&mut self, y: u16) {
        if y < 1931 {
            return;
        }
        let mut awards = Vec::new();
        for l in 0..2u8 {
            let mut of: Vec<(PersonId, i16, bool, bool)> = self
                .men()
                .into_iter()
                .filter(|m| self.h.clubs[m.0 as usize].league == l)
                .filter_map(|(_, slot, id)| {
                    let p = &self.h.people[id as usize];
                    let line = p.lines.last().filter(|x| x.0 == y)?;
                    Some((
                        id,
                        line.3,
                        slot <= RP,
                        p.lines.len() == 1 && y - p.born < 29,
                    ))
                })
                .collect();
            of.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
            for kind in 0..3 {
                let fits = |m: &&(PersonId, i16, bool, bool)| match kind {
                    0 => !m.2 || m.1 > 95,
                    1 => m.2,
                    _ => m.3,
                };
                if let Some(m) = of.iter().find(fits) {
                    awards.push((kind, l, m.0));
                }
            }
        }
        self.h.seasons.last_mut().unwrap().awards = awards;
    }

    fn feats(&mut self, y: u16, games: u16) {
        let mut d = Dice::new(self.seed, y, 5);
        let men = self.men();
        let line = |w: &World, id: PersonId| *w.h.people[id as usize].lines.last().unwrap();
        // From the numbers: the triple crown, .400, thirty wins, milestones and records.
        for l in 0..2u8 {
            let hitters: Vec<(PersonId, u8, Line)> = men
                .iter()
                .filter(|m| m.1 > RP && self.h.clubs[m.0 as usize].league == l)
                .map(|m| (m.2, m.0, line(self, m.2)))
                .filter(|m| m.2.2[1] + m.2.2[8] >= games * 31 / 10)
                .collect();
            let avg = |x: &Line| x.2[3] as f64 / x.2[1] as f64;
            let top = |f: &dyn Fn(&Line) -> f64| {
                hitters
                    .iter()
                    .max_by(|a, b| f(&a.2).total_cmp(&f(&b.2)).then(b.0.cmp(&a.0)))
                    .map(|m| m.0)
            };
            let best = [top(&avg), top(&|x| x.2[6] as f64), top(&|x| x.2[7] as f64)];
            for (id, c, x) in &hitters {
                let points = (avg(x) * 1000.0).round() as i32;
                if best.iter().all(|b| *b == Some(*id)) {
                    let e = self.event(y, 9, 30, Kind::TripleCrown);
                    e.who = vec![*id];
                    e.clubs = vec![*c];
                    e.n = vec![points, x.2[6] as i32, x.2[7] as i32];
                }
                if points >= 400 {
                    let e = self.event(y, 9, 29, Kind::Hit400);
                    e.who = vec![*id];
                    e.clubs = vec![*c];
                    e.n = vec![points];
                }
            }
        }
        for (c, slot, id) in &men {
            let x = line(self, *id);
            if *slot < RP && x.2[1] >= 30 {
                let e = self.event(y, 9, 27, Kind::ThirtyWins);
                e.who = vec![*id];
                e.clubs = vec![*c];
                e.n = vec![x.2[1] as i32, x.2[2] as i32];
            }
        }
        for (stat, (hitter, i, values, _)) in MILESTONES.iter().enumerate() {
            for (c, slot, id) in &men {
                if (*slot > RP) != *hitter {
                    continue;
                }
                let total = self.h.people[*id as usize].total(*i) as i32;
                for v in values.iter().filter(|v| total >= **v) {
                    if self.reached.insert((*id, stat as i32, *v)) {
                        let (m, day) = (d.range(5, 9) as u8, d.range(1, 28) as u8);
                        let e = self.event(y, m, day, Kind::Milestone);
                        e.who = vec![*id];
                        e.clubs = vec![*c];
                        e.n = vec![stat as i32, *v];
                    }
                }
            }
        }
        for (stat, hitter, i, _) in MARKS {
            let best = men
                .iter()
                .filter(|m| (m.1 > RP) == hitter)
                .map(|m| (line(self, m.2).2[i] as i32, m.2, m.0))
                .max_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)));
            let Some((value, id, c)) = best else { continue };
            let old = self.marks.get(&stat).copied();
            if old.is_some_and(|o| o.0 >= value) {
                continue;
            }
            let mut event = None;
            if let Some((was, holder, when, why)) = old
                && y >= FIRST_YEAR + 6
                && holder != id
            {
                let e = self.event(y, 9, d.range(8, 28) as u8, Kind::Record);
                e.who = vec![id, holder];
                e.clubs = vec![c];
                e.n = vec![stat, value, was, when as i32];
                e.why = why;
                event = Some(self.last_event());
            }
            self.marks.insert(stat, (value, id, y, event));
        }
        // Single days.
        let clubs = self.active();
        let rival = |d: &mut Dice, w: &World, c: u8| loop {
            let o = *d.pick(&clubs);
            if o != c && w.h.clubs[o as usize].league == w.h.clubs[c as usize].league {
                break o;
            }
        };
        let share = clubs.len() as f64 / 30.0;
        let weight = |w: &World, id: PersonId| (0.9 * w.rating(id, y)).exp();
        let pitchers: Vec<_> = men.iter().filter(|m| m.1 < RP).collect();
        let hitters: Vec<_> = men.iter().filter(|m| m.1 > RP).collect();
        let pw: Vec<f64> = pitchers
            .iter()
            .map(|m| weight(self, m.2) * (0.5 * self.form[&m.2].shape[0]).exp())
            .collect();
        let hw: Vec<f64> = hitters.iter().map(|m| weight(self, m.2)).collect();
        let dated = |w: &mut World, d: &mut Dice, k: Kind| {
            let (m, day) = (d.range(4, 9) as u8, d.range(1, 30) as u8);
            w.event(y, m, if m == 4 { day.max(14) } else { day.min(27) }, k);
        };
        let shut = 4.5 / self.env(y).runs;
        for _ in 0..d.count(1.5 * share * shut) as usize {
            let m = pitchers[d.weighted(&pw)];
            let opp = rival(&mut d, self, m.0);
            dated(self, &mut d, Kind::NoHitter);
            let perfect = d.chance(0.08);
            let n = vec![
                d.normal(self.env(y).k * 38.0, 2.6).clamp(2.0, 17.0) as i32,
                if perfect { 0 } else { d.range(1, 5) },
                i32::from(perfect),
            ];
            let e = self.h.events.last_mut().unwrap();
            (e.who, e.clubs, e.n) = (vec![m.2], vec![m.0, opp], n);
        }
        if d.chance(0.16 * share) {
            let pw: Vec<f64> = hitters
                .iter()
                .zip(&hw)
                .map(|(m, w)| w * self.form[&m.2].shape[1].exp())
                .collect();
            let m = hitters[d.weighted(&pw)];
            let opp = rival(&mut d, self, m.0);
            dated(self, &mut d, Kind::FourHomers);
            let (runs, other) = (d.range(8, 17), d.range(1, 7));
            let e = self.h.events.last_mut().unwrap();
            (e.who, e.clubs, e.n) = (
                vec![m.2],
                vec![m.0, opp],
                vec![d.range(5, runs.min(11)), runs, other],
            );
        }
        if y > 1955 && d.chance(0.13) {
            let m = pitchers[d.weighted(&pw)];
            let opp = rival(&mut d, self, m.0);
            dated(self, &mut d, Kind::Strikeouts);
            let e = self.h.events.last_mut().unwrap();
            (e.who, e.clubs, e.n) = (
                vec![m.2],
                vec![m.0, opp],
                vec![d.weighted(&[5.0, 3.0, 2.0]) as i32 + 18],
            );
        }
        if d.chance(0.34) {
            let hw: Vec<f64> = hitters
                .iter()
                .zip(&hw)
                .map(|(m, w)| w * self.form[&m.2].shape[0].exp())
                .collect();
            let m = hitters[d.weighted(&hw)];
            let n = 28 + (d.0.uniform().powi(3) * 24.0) as i32;
            let old = self.marks.get(&9).copied();
            dated(self, &mut d, Kind::Streak);
            let e = self.h.events.last_mut().unwrap();
            e.m = e.m.max(6);
            (e.who, e.clubs, e.n) = (vec![m.2], vec![m.0], vec![n, old.map_or(0, |o| o.0)]);
            if old.is_none_or(|o| o.0 < n) {
                let id = self.last_event();
                self.marks.insert(9, (n, m.2, y, Some(id)));
            }
        }
        if d.chance(0.3) {
            let m = hitters[d.weighted(&hw)];
            let opp = rival(&mut d, self, m.0);
            dated(self, &mut d, Kind::LongGame);
            let lose = d.range(0, 6);
            let e = self.h.events.last_mut().unwrap();
            (e.who, e.clubs, e.n) = (
                vec![m.2],
                vec![m.0, opp],
                vec![d.range(18, 26), lose + 1, lose],
            );
        }
        // A rookie nobody expected.
        let mut rookies: Vec<_> = men
            .iter()
            .filter(|m| self.h.people[m.2 as usize].lines.len() == 1)
            .map(|m| (line(self, m.2).3, m.2, m.0))
            .collect();
        rookies.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        if y > FIRST_YEAR
            && let Some((score, id, c)) = rookies.first()
            && *score > 52
        {
            let e = self.event(y, 7, d.range(1, 28) as u8, Kind::Rookie);
            e.who = vec![*id];
            e.clubs = vec![*c];
        }
    }

    // ---- Quarrels, curses, bats and the rest ----

    fn stories(&mut self, y: u16) {
        let mut d = Dice::new(self.seed, y, 6);
        let clubs = self.active();
        let men = self.men();
        let known = |w: &World, id: PersonId| w.h.people[id as usize].score();
        let date = |d: &mut Dice| (d.range(5, 9) as u8, d.range(1, 28) as u8);
        // A feud begins between two regulars of one club, most often two hot heads.
        if d.chance(0.62) {
            let pairs: Vec<(u8, PersonId, PersonId)> = (0..60)
                .filter_map(|_| {
                    let c = *d.pick(&clubs);
                    let (a, b) = (
                        self.someone(&mut d, c, 0..SLOTS, y)?,
                        self.someone(&mut d, c, 0..SLOTS, y)?,
                    );
                    (a != b
                        && !self
                            .feuds
                            .iter()
                            .any(|f| [f.a, f.b].contains(&a) || [f.a, f.b].contains(&b)))
                    .then_some((c, a, b))
                })
                .collect();
            let heat = |w: &World, p: PersonId| {
                w.h.people[p as usize].temper as f64 / 60.0 + known(w, p) as f64 / 300.0
            };
            if let Some((c, a, b)) = pairs.into_iter().max_by(|x, z| {
                (heat(self, x.1) + heat(self, x.2)).total_cmp(&(heat(self, z.1) + heat(self, z.2)))
            }) {
                let cause = words::FEUD_CAUSES[self.deal(&mut d, "feud", words::FEUD_CAUSES.len())];
                let (m, day) = date(&mut d);
                let e = self.event(y, m, day, Kind::Feud);
                e.who = vec![a, b];
                e.clubs = vec![c];
                e.s = vec![cause.to_string()];
                let event = self.last_event();
                self.feuds.push(Feud {
                    a,
                    b,
                    event,
                    since: y,
                });
                self.state(c).mood -= 14.0;
            }
        }
        // Old feuds flare when the two meet on the field.
        for i in 0..self.feuds.len() {
            let f = &self.feuds[i];
            let (a, b, cause) = (f.a, f.b, f.event);
            let (ca, cb) = (
                self.form.get(&a).and_then(|f| f.club),
                self.form.get(&b).and_then(|f| f.club),
            );
            if let (Some(ca), Some(cb)) = (ca, cb)
                && ca != cb
                && (self.h.clubs[ca as usize].league == self.h.clubs[cb as usize].league
                    || y >= 1998)
                && d.chance(0.22)
            {
                let (m, day) = date(&mut d);
                let e = self.event(y, m, day, Kind::Brawl);
                e.who = vec![a, b];
                e.clubs = vec![ca, cb];
                e.n = vec![d.range(3, 11)];
                e.why = Some(cause);
            }
        }
        if d.chance(0.3) {
            let c = *d.pick(&clubs);
            let o = *d.pick(&clubs);
            let i = self.deal(&mut d, "odd", words::ODD_GAMES.len());
            let (code, _, _) = words::ODD_GAMES[i];
            // No headlamps before cars were common at night games, no pizza before pizza.
            let too_early = matches!(code, "lights" | "phone" | "sprinklers") && y < 1950;
            if o != c
                && !too_early
                && (y >= 1998 || self.h.clubs[o as usize].league == self.h.clubs[c as usize].league)
            {
                let (mut m, mut day) = date(&mut d);
                if code == "snow" {
                    (m, day) = (4, d.range(13, 24) as u8);
                }
                let a = d.range(1, 9);
                let b = d.range(0, a - 1);
                let e = self.event(y, m, day, Kind::OddGame);
                e.clubs = vec![c, o];
                e.n = if d.chance(0.5) && code != "uniforms" {
                    vec![i as i32, a, b]
                } else {
                    vec![i as i32, b, a]
                };
            }
        }
        if d.chance(0.22) {
            let c = *d.pick(&clubs);
            if let (Some(a), Some(b)) = (
                self.someone(&mut d, c, 0..SLOTS, y),
                self.someone(&mut d, c, 0..SLOTS, y),
            ) && a != b
            {
                let i = self.deal(&mut d, "prank", words::PRANKS.len());
                let (m, day) = date(&mut d);
                let e = self.event(y, m, day, Kind::Prank);
                e.who = vec![a, b];
                e.clubs = vec![c];
                e.s = vec![words::PRANKS[i].to_string()];
            }
        }
        if d.chance(0.22) {
            let c = *d.pick(&clubs);
            if let Some(a) = self.someone(&mut d, c, 0..SLOTS, y) {
                let i = self.deal(&mut d, "habit", words::SUPERSTITIONS.len());
                let (m, day) = date(&mut d);
                let e = self.event(y, m, day, Kind::Habit);
                e.who = vec![a];
                e.clubs = vec![c];
                e.s = vec![words::SUPERSTITIONS[i].to_string()];
            }
        }
        if d.chance(0.16) {
            let c = *d.pick(&clubs);
            let she = d.chance(0.55);
            let fan = self.make_person(&mut d, y, (30, 60), she);
            let i = self.deal(&mut d, "fan", words::FAN_ACTS.len());
            let end = (y + d.range(12, 35) as u16)
                .min(self.h.people[fan as usize].died.unwrap_or(LAST_YEAR))
                .min(LAST_YEAR);
            self.h.people[fan as usize]
                .stints
                .push(Stint(Job::Fan, c, y, end));
            let (m, day) = date(&mut d);
            let e = self.event(y, m, day, Kind::Fan);
            e.who = vec![fan];
            e.clubs = vec![c];
            e.s = vec![words::FAN_ACTS[i].to_string()];
        }
        self.relics(y, &mut d, &men);
        if d.chance(0.16) {
            let c = *d.pick(&clubs);
            let codes: &[&str] = if y < 1985 {
                &["spitball", "cork", "signs", "gambling"]
            } else {
                &["cork", "signs", "paste", "gambling"]
            };
            let code = codes[d.weighted(&[3.0, 3.0, 2.0, 1.0])];
            let who = match code {
                "spitball" | "paste" => self.someone(&mut d, c, 0..4, y),
                _ => self.someone(&mut d, c, 5..SLOTS, y),
            };
            if let Some(a) = who {
                let ban = match code {
                    "gambling" => 999,
                    "signs" => d.range(30, 80),
                    _ => d.range(8, 20),
                };
                let (m, day) = (d.range(7, 9) as u8, d.range(1, 28) as u8);
                let e = self.event(y, m, day, Kind::Scandal);
                e.who = vec![a];
                e.clubs = vec![c];
                e.n = vec![ban];
                e.s = vec![code.to_string()];
                self.state(c).mood -= 10.0;
                let id = self.last_event();
                if ban == 999 {
                    // Out of the game this winter. Some are cleared, usually too late.
                    self.form.get_mut(&a).unwrap().until = y;
                    if d.chance(0.55) {
                        let when = y + d.range(9, 40) as u16;
                        if when < LAST_YEAR {
                            let e = self.event(when, 3, d.range(1, 28) as u8, Kind::Pardon);
                            e.who = vec![a];
                            e.clubs = vec![c];
                            e.why = Some(id);
                        }
                    }
                }
            }
        }
        // An old hand takes a young one under his wing.
        if d.chance(0.25) {
            let c = *d.pick(&clubs);
            let on: Vec<PersonId> = men
                .iter()
                .filter(|m| m.0 == c && self.playing(m.2))
                .map(|m| m.2)
                .collect();
            let age = |w: &World, p: PersonId| y - w.h.people[p as usize].born;
            let old = on
                .iter()
                .copied()
                .filter(|p| age(self, *p) >= 32)
                .max_by_key(|p| known(self, *p));
            if let Some(old) = old {
                let kind = self.h.people[old as usize].is_pitcher();
                let young = on.iter().copied().find(|p| {
                    age(self, *p) <= 23 && self.h.people[*p as usize].is_pitcher() == kind
                });
                if let Some(young) = young {
                    let e = self.event(y, 4, d.range(14, 28) as u8, Kind::Mentor);
                    e.who = vec![old, young];
                    e.clubs = vec![c];
                    let f = self.form.get_mut(&young).unwrap();
                    f.peak = (f.peak + 0.35).min(3.1);
                }
            }
        }
        // Three at most: a league full of curses has none.
        if self.spells.len() < 3 && d.chance(0.05) {
            let c = *d.pick(&clubs);
            if !self.spells.iter().any(|s| s.club == c) {
                let i = self.deal(&mut d, "curse", words::CURSE_ACTS.len());
                let (name, act) = words::CURSE_ACTS[i];
                let (m, day) = date(&mut d);
                let e = self.event(y, m, day, Kind::Curse);
                e.clubs = vec![c];
                e.s = vec![name.to_string(), act.to_string()];
                let event = self.last_event();
                self.spells.push(Spell {
                    club: c,
                    event,
                    since: y,
                    name: name.to_string(),
                    echo: y,
                });
            }
        }
    }

    fn relics(&mut self, y: u16, d: &mut Dice, men: &[(u8, usize, PersonId)]) {
        if self.keepsakes.iter().filter(|k| k.lost.is_none()).count() < 5
            && d.chance(0.2)
            && self.h.relics.len() < 26
        {
            let stars: Vec<&(u8, usize, PersonId)> = men
                .iter()
                .filter(|m| {
                    self.rating(m.2, y) > 1.0 && !self.keepsakes.iter().any(|k| k.holder == m.2)
                })
                .collect();
            if !stars.is_empty() {
                let (c, slot, id) = **d.pick(&stars);
                let bat = slot > RP && d.chance(0.75);
                let relic = if bat {
                    let i = self.deal(d, "bat", words::BAT_NAMES.len());
                    let w = self.deal(d, "wood", words::BAT_WOOD.len());
                    Relic {
                        name: words::BAT_NAMES[i].into(),
                        what: "bat".into(),
                        made: words::BAT_WOOD[w].into(),
                    }
                } else {
                    let i = self.deal(d, "relic", words::OTHER_RELICS.len());
                    let (what, name) = words::OTHER_RELICS[i];
                    Relic {
                        name: name.into(),
                        what: what.into(),
                        made: String::new(),
                    }
                };
                if !self.h.relics.iter().any(|r| r.name == relic.name) {
                    let n = self.h.relics.len();
                    self.h.relics.push(relic);
                    let e = self.event(y, 4, d.range(15, 28) as u8, Kind::RelicMade);
                    e.who = vec![id];
                    e.clubs = vec![c];
                    e.n = vec![n as i32];
                    let event = self.last_event();
                    self.keepsakes.push(Keepsake {
                        relic: n,
                        holder: id,
                        event,
                        lost: None,
                    });
                }
            }
        }
        for i in 0..self.keepsakes.len() {
            let k = &self.keepsakes[i];
            let (relic, holder, event) = (k.relic, k.holder, k.event);
            let what = self.h.relics[relic].what.clone();
            match k.lost {
                None if self.playing(holder)
                    && self.h.events[event as usize].y < y
                    && d.chance(0.05) =>
                {
                    let how = match what.as_str() {
                        "bat" => [
                            "left on a night train",
                            "stolen from the bat rack during a brawl",
                            "sent home by mistake with a visiting club",
                            "traded to a boy for a sandwich by a new clubhouse man",
                        ],
                        _ => [
                            "left on a night train",
                            "taken from the clubhouse on the last day of the season",
                            "carried off by a stray dog",
                            "sold by mistake at a church fair",
                        ],
                    };
                    let club = self.form[&holder].club.unwrap();
                    let e = self.event(
                        y,
                        d.range(5, 9) as u8,
                        d.range(1, 28) as u8,
                        Kind::RelicLost,
                    );
                    e.who = vec![holder];
                    e.clubs = vec![club];
                    e.n = vec![relic as i32];
                    e.s = vec![d.pick(&how).to_string()];
                    e.why = Some(event);
                    let id = self.last_event();
                    (self.keepsakes[i].lost, self.keepsakes[i].event) = (Some(y), id);
                }
                Some(when) if y > when + 6 && when > 0 && d.chance(0.06) => {
                    let places = [
                        "in the wall of a demolished hotel",
                        "under the seat of a retired team bus",
                        "in the attic of a barber",
                        "holding up a tomato plant",
                        "at a yard sale, marked fifty cents",
                        "behind the boiler of the old ballpark",
                    ];
                    let she = d.chance(0.5);
                    let finder = self.make_person(d, y, (12, 70), she);
                    let e = self.event(
                        y,
                        d.range(3, 11) as u8,
                        d.range(1, 28) as u8,
                        Kind::RelicFound,
                    );
                    e.who = vec![finder, holder];
                    e.n = vec![relic as i32, (y - when) as i32];
                    e.s = vec![d.pick(&places).to_string()];
                    e.why = Some(event);
                    self.keepsakes[i].lost = Some(0); // It is in the Hall now.
                }
                _ => {}
            }
        }
    }

    // ---- The winter ----

    fn winter(&mut self, y: u16) {
        let mut d = Dice::new(self.seed, y, 7);
        self.retirements(y, &mut d);
        self.trades(y, &mut d);
        self.injuries(y, &mut d);
        self.benches(y, &mut d);
        if y >= self.hall_from {
            self.hall(y, &mut d);
        }
        self.deaths(y, &mut d);
        if y == LAST_YEAR {
            let boss = self.commissioner;
            self.event(y, 12, 15, Kind::LastWinter).who = vec![boss];
        }
    }

    fn retirements(&mut self, y: u16, d: &mut Dice) {
        for (c, slot, id) in self.men() {
            let age = y - self.h.people[id as usize].born;
            let next = self.rating(id, y + 1);
            let kin = !self.h.people[id as usize].kin.is_empty();
            // The last seasons empty the places of men who must not outlive the history: the
            // rest become a league's own players (`join`).
            let done = age >= 41
                || (age >= 33 && next < -0.1)
                || self.form[&id].until <= y
                || (y == LAST_YEAR && (age >= 38 || kin));
            if !done {
                continue;
            }
            self.release(id, y);
            self.state(c).slots[slot] = None;
            let p = &self.h.people[id as usize];
            let (score, seasons) = (p.score(), p.lines.len());
            // A bat or a glove goes to a younger man, if there is one.
            if let Some(i) = self
                .keepsakes
                .iter()
                .position(|k| k.holder == id && k.lost.is_none())
            {
                let heirs: Vec<PersonId> = self.state(c).slots.iter().flatten().copied().collect();
                let heirs: Vec<PersonId> = heirs
                    .into_iter()
                    .filter(|h| y - self.h.people[*h as usize].born < 30 && (y < LAST_YEAR))
                    .collect();
                if heirs.is_empty() {
                    self.keepsakes[i].lost = Some(0);
                } else {
                    let heir = *d.pick(&heirs);
                    let (relic, why) = (self.keepsakes[i].relic, self.keepsakes[i].event);
                    let e = self.event(y, 11, d.range(12, 28) as u8, Kind::RelicPassed);
                    e.who = vec![id, heir];
                    e.clubs = vec![c];
                    e.n = vec![relic as i32];
                    e.why = Some(why);
                    let event = self.last_event();
                    (self.keepsakes[i].holder, self.keepsakes[i].event) = (heir, event);
                }
            }
            if score > 430 {
                let e = self.event(y, 11, d.range(1, 11) as u8, Kind::Retirement);
                e.who = vec![id];
                e.clubs = vec![c];
                e.n = vec![seasons as i32];
            }
        }
    }

    /// A star changes clubs: over a feud, over money, or because the club starts again. Lesser
    /// moves happen too; only their lines show them.
    fn trades(&mut self, y: u16, d: &mut Dice) {
        if y == LAST_YEAR {
            return;
        }
        let men = self.men();
        let place = |w: &World, c: u8, id: PersonId| {
            w.clubs[c as usize]
                .as_ref()
                .unwrap()
                .slots
                .iter()
                .position(|s| *s == Some(id))
        };
        let swap = |w: &mut World, a: (u8, usize, PersonId), b: (u8, usize, PersonId)| {
            w.state(a.0).slots[a.1] = Some(b.2);
            w.state(b.0).slots[b.1] = Some(a.2);
            w.form.get_mut(&a.2).unwrap().club = Some(b.0);
            w.form.get_mut(&b.2).unwrap().club = Some(a.0);
        };
        let mut moved = BTreeSet::new();
        for i in 0..self.feuds.len() {
            let f = &self.feuds[i];
            let (a, b, cause, since) = (f.a, f.b, f.event, f.since);
            let club = self.form.get(&a).and_then(|f| f.club);
            if club.is_none()
                || club != self.form.get(&b).and_then(|f| f.club)
                || !d.chance(if since == y { 0.5 } else { 0.3 })
            {
                continue;
            }
            let from = club.unwrap();
            // The club keeps the better man, as far as it can tell.
            let gone = if self.rating(a, y + 1) + d.normal(0.0, 0.5) < self.rating(b, y + 1) {
                a
            } else {
                b
            };
            let Some(slot) = place(self, from, gone) else {
                continue;
            };
            let others: Vec<_> = men
                .iter()
                .filter(|m| m.0 != from && m.1 == slot && self.playing(m.2))
                .collect();
            if others.is_empty() {
                continue;
            }
            let to = **d.pick(&others);
            if place(self, to.0, to.2) != Some(to.1) {
                continue;
            }
            swap(self, (from, slot, gone), to);
            moved.insert(gone);
            self.trade_news(y, d, gone, to.2, from, to.0, 0, Some(cause));
        }
        let rate = if y < self.free_from { 0.055 } else { 0.115 };
        for (c, slot, id) in &men {
            if moved.contains(id) || place(self, *c, *id) != Some(*slot) || !d.chance(rate) {
                continue;
            }
            let others: Vec<_> = men
                .iter()
                .filter(|m| m.0 != *c && m.1 == *slot && !moved.contains(&m.2))
                .collect();
            if others.is_empty() {
                continue;
            }
            let to = **d.pick(&others);
            if place(self, to.0, to.2) != Some(to.1) {
                continue;
            }
            swap(self, (*c, *slot, *id), to);
            moved.insert(*id);
            moved.insert(to.2);
            // The better man of the two is the story.
            let (star, other, from, dest) = if self.rating(*id, y) >= self.rating(to.2, y) {
                (*id, to.2, *c, to.0)
            } else {
                (to.2, *id, to.0, *c)
            };
            if self.rating(star, y + 1) > 1.5
                && self.h.people[star as usize].score() > 170
                && self.h.people[star as usize].lines.len() > 3
            {
                let reason = if y >= self.free_from && d.chance(0.6) {
                    3
                } else {
                    d.range(1, 2)
                };
                let mut why = None;
                if reason == 2 {
                    let e = self.event(y, 3, d.range(1, 28) as u8, Kind::Holdout);
                    e.who = vec![star];
                    e.clubs = vec![from];
                    e.n = vec![d.range(2, 7)];
                    why = Some(self.last_event());
                }
                self.trade_news(y, d, star, other, from, dest, reason, why);
            }
        }
        // Feuds cool in time, or one of the two takes it with him.
        let mut i = 0;
        while i < self.feuds.len() {
            let f = &self.feuds[i];
            let (a, b, cause, since) = (f.a, f.b, f.event, f.since);
            let gone = |p: PersonId| self.h.people[p as usize].died.is_some_and(|x| x <= y);
            let both_done = !self.playing(a) && !self.playing(b);
            if gone(a) || gone(b) {
                let (dead, other) = if gone(a) { (a, b) } else { (b, a) };
                if !gone(other) || a != b {
                    let e = self.event(y, 12, d.range(1, 27) as u8, Kind::ToTheGrave);
                    e.who = vec![dead, other];
                    e.n = vec![(y - since) as i32];
                    e.why = Some(cause);
                }
                self.feuds.remove(i);
            } else if both_done && y > since + 4 && d.chance(0.03) && y < LAST_YEAR {
                let e = self.event(y, d.range(6, 8) as u8, d.range(1, 28) as u8, Kind::MadeUp);
                e.who = vec![a, b];
                e.n = vec![(y - since) as i32];
                e.why = Some(cause);
                self.feuds.remove(i);
            } else {
                i += 1;
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn trade_news(
        &mut self,
        y: u16,
        d: &mut Dice,
        star: PersonId,
        other: PersonId,
        from: u8,
        to: u8,
        reason: i32,
        why: Option<EventId>,
    ) {
        let e = self.event(y, 12, d.range(2, 22) as u8, Kind::Trade);
        e.who = vec![star, other];
        e.clubs = vec![from, to];
        e.n = vec![reason];
        e.why = why;
        let trade = self.last_event();
        let p = &self.h.people[star as usize];
        // Sending a great man away is the surest way to a curse.
        let great = p.score() > 260 && self.rating(star, y + 1) > 1.4;
        if great
            && reason != 3
            && self.spells.len() < 3
            && !self.spells.iter().any(|s| s.club == from)
            && d.chance(0.55)
        {
            let name = match p.nick.map(|n| words::NICKNAMES[n as usize].0) {
                Some(n) => n
                    .strip_prefix("The ")
                    .map_or(format!("the Curse of {n} {}", p.family), |n| {
                        format!("the Curse of the {n}")
                    }),
                None => format!("the Curse of {}", p.name()),
            };
            // One man, one curse, however often he is sent away.
            if self
                .h
                .events
                .iter()
                .any(|e| e.k == Kind::Curse && e.who == [star])
            {
                return;
            }
            let e = self.event(y, 12, 24, Kind::Curse);
            e.who = vec![star];
            e.clubs = vec![from, to];
            e.s = vec![name.clone(), String::new()];
            e.why = Some(trade);
            let event = self.last_event();
            self.spells.push(Spell {
                club: from,
                event,
                since: y,
                name,
                echo: y,
            });
        }
    }

    fn injuries(&mut self, y: u16, d: &mut Dice) {
        if y == LAST_YEAR || !d.chance(0.33) {
            return;
        }
        let stars: Vec<_> = self
            .men()
            .into_iter()
            .filter(|m| self.rating(m.2, y) > 0.9)
            .collect();
        if stars.is_empty() {
            return;
        }
        let (c, _, id) = *d.pick(&stars);
        let i = self.deal(d, "injury", words::ODD_INJURIES.len());
        let e = self.event(y, 11, d.range(12, 28) as u8, Kind::Injury);
        e.who = vec![id];
        e.clubs = vec![c];
        e.s = vec![words::ODD_INJURIES[i].to_string()];
        let cause = self.last_event();
        self.form.get_mut(&id).unwrap().hurt = true;
        if d.chance(0.5) && y + 2 <= LAST_YEAR && self.rating(id, y + 2) > 0.8 {
            // Told as it happens: the event waits until he is there to have it.
            self.h.events.push(Event {
                y: y + 2,
                m: 5,
                d: 20,
                k: Kind::Comeback,
                who: vec![id],
                clubs: vec![c],
                n: vec![],
                s: vec![],
                why: Some(cause),
            });
        }
    }

    /// Managers, owners and newspaper writers come and go.
    fn benches(&mut self, y: u16, d: &mut Dice) {
        let table = self.h.season(y).table.clone();
        if y == LAST_YEAR {
            return;
        }
        for c in self.active() {
            let row = *table.iter().find(|r| r.0 == c).unwrap();
            let (manager, owner, writer) = {
                let s = self.state(c);
                (s.manager, s.owner, s.writer)
            };
            let since = |w: &World, p: PersonId, job: Job| {
                w.h.people[p as usize]
                    .stints
                    .iter()
                    .rev()
                    .find(|s| s.0 == job && s.1 == c)
                    .unwrap()
                    .2
            };
            let old = |w: &World, p: PersonId, limit: u16| {
                y - w.h.people[p as usize].born >= limit
                    || w.h.people[p as usize].died.is_some_and(|x| x <= y + 1)
            };
            let losing = self.state(c).losing;
            let patience = if row.1 > row.2 {
                0.03
            } else {
                0.12 + 0.09 * losing.min(4) as f64
            };
            let fired = d.chance(patience) && y > since(self, manager, Job::Manager);
            if fired || old(self, manager, 72) {
                self.end_stint(manager, Job::Manager, c, y);
                if fired && d.chance(0.22) {
                    let e = self.event(y, 10, d.range(3, 28) as u8, Kind::Fired);
                    e.who = vec![manager, owner];
                    e.clubs = vec![c];
                    e.n = vec![row.1 as i32, row.2 as i32];
                }
                // Old players first; the club's own if it has one.
                let mut old_men: Vec<(PersonId, f64)> = (0..self.h.people.len() as u32)
                    .filter_map(|i| {
                        let p = &self.h.people[i as usize];
                        let last = p.last()?;
                        let free = !p.stints.iter().any(|s| s.0 == Job::Manager && s.3 >= y);
                        let fit = p.lines.len() >= 8
                            && !self.form[&i].club.is_some()
                            && last + 1 < y
                            && (39..=60).contains(&(y - p.born))
                            && self.form[&i].until > last;
                        let alive = p.died.is_none_or(|x| x > y + 4);
                        (free && fit && alive).then(|| {
                            (
                                i,
                                1.0 + if p.main_club() == Some(c) { 14.0 } else { 0.0 }
                                    + (p.score() as f64 / 150.0).max(0.0),
                            )
                        })
                    })
                    .collect();
                old_men.truncate(4000);
                let new = if old_men.is_empty() || d.chance(0.2) {
                    self.make_person(d, y, (40, 55), false)
                } else {
                    old_men[d.weighted(&old_men.iter().map(|m| m.1).collect::<Vec<_>>())].0
                };
                self.h.people[new as usize]
                    .stints
                    .push(Stint(Job::Manager, c, y + 1, LAST_YEAR));
                self.state(c).manager = new;
                self.state(c).losing = 0;
                let p = &self.h.people[new as usize];
                if p.score() > 380 {
                    let home = p.main_club() == Some(c);
                    let e = self.event(y, 11, d.range(12, 28) as u8, Kind::Hired);
                    e.who = vec![new];
                    e.clubs = vec![c];
                    e.n = vec![i32::from(home)];
                }
            }
            if old(self, owner, 86) || (y > since(self, owner, Job::Owner) + 8 && d.chance(0.022)) {
                let heir = self.h.people[owner as usize]
                    .died
                    .is_some_and(|x| x <= y + 1)
                    || d.chance(0.4);
                self.end_stint(owner, Job::Owner, c, y);
                let she = d.chance(if heir { 0.4 } else { 0.1 });
                let new = self.make_person(d, y, (32, 52), she);
                if heir {
                    let family = self.h.people[owner as usize].family.clone();
                    let after = self.h.people[owner as usize].born + 22;
                    let p = &mut self.h.people[new as usize];
                    p.family = family;
                    // An heir is younger than the one who leaves the club to him.
                    p.born = p.born.max(after);
                }
                self.h.people[new as usize]
                    .stints
                    .push(Stint(Job::Owner, c, y + 1, LAST_YEAR));
                self.state(c).owner = new;
                let e = self.event(y, 12, d.range(1, 28) as u8, Kind::Owner);
                e.who = vec![new, owner];
                e.clubs = vec![c];
                e.n = vec![i32::from(heir)];
            }
            if old(self, writer, 70)
                || (y > since(self, writer, Job::Writer) + 12 && d.chance(0.05))
            {
                self.end_stint(writer, Job::Writer, c, y);
                let she = d.chance(0.05 + 0.4 * ((y as f64 - 1950.0) / 70.0).max(0.0));
                let new = self.make_person(d, y, (26, 40), she);
                self.h.people[new as usize]
                    .stints
                    .push(Stint(Job::Writer, c, y + 1, LAST_YEAR));
                self.state(c).writer = new;
            }
        }
    }

    fn end_stint(&mut self, id: PersonId, job: Job, c: u8, y: u16) {
        if let Some(s) = self.h.people[id as usize]
            .stints
            .iter_mut()
            .rev()
            .find(|s| s.0 == job && s.1 == c)
        {
            s.3 = y;
        }
    }

    /// The writers vote in the winter; the class is announced the next January, so the vote of
    /// year `y` stands in January of `y`. Five years after the last game, ten ballots at most.
    fn hall(&mut self, y: u16, d: &mut Dice) {
        let mut class = Vec::new();
        let mut snubs = Vec::new();
        for id in 0..self.h.people.len() as PersonId {
            let p = &self.h.people[id as usize];
            let (Some(role), Some(last)) = (p.role, p.last()) else {
                continue;
            };
            if p.hall.is_some()
                || self.playing(id)
                || last + 5 > y
                || p.lines.len() < 9
                || self.form[&id].until <= last
            {
                continue;
            }
            // The best seven seasons count twice. A reliever's bar is lower, a catcher's too.
            let mut best: Vec<i32> = p.lines.iter().map(|l| l.3 as i32).collect();
            best.sort_unstable_by(|a, b| b.cmp(a));
            let worth = (p.score() + best.iter().take(7).sum::<i32>()) as f64 / 2.0
                * match role {
                    1 => 1.75,
                    2 => 1.12,
                    _ => 1.0,
                };
            if worth < 390.0 {
                continue;
            }
            let tries = self.ballots.entry(id).or_insert(0);
            if *tries >= 10 {
                // The old-timers' committee, years later.
                if worth > 440.0 && y > last + 18 && d.chance(0.03) {
                    self.h.people[id as usize].hall = Some((y, 0, 0));
                    class.push(id);
                }
                continue;
            }
            *tries += 1;
            let tries = *tries;
            // The writers remember bad manners.
            let manners = p.temper as f64 / 100.0 * 22.0;
            let vote = 100.0
                / (1.0 + (-(worth - manners - 515.0 + 5.0 * tries as f64) / 34.0).exp())
                + d.normal(0.0, 3.0);
            let tenths = (vote.clamp(1.0, 99.4) * 10.0) as u16;
            if tenths >= 750 {
                self.h.people[id as usize].hall = Some((y, tenths, tries));
                class.push(id);
            } else if (tries == 10 && tenths > 550) || (tenths > 715 && d.chance(0.5)) {
                snubs.push((id, tenths, tries));
            }
        }
        if !class.is_empty() {
            class.sort_by_key(|id| std::cmp::Reverse(self.h.people[*id as usize].score()));
            self.event(y, 1, 16, Kind::HallClass).who = class;
        }
        for (id, tenths, tries) in snubs.into_iter().take(1) {
            let club = self.h.people[id as usize].main_club().unwrap();
            let writer = self.state(club).writer;
            let e = self.event(y, 1, 17, Kind::Snub);
            e.who = vec![id, writer];
            e.clubs = vec![club];
            e.n = vec![tenths as i32, tries as i32];
        }
    }

    fn deaths(&mut self, y: u16, d: &mut Dice) {
        for id in 0..self.h.people.len() as PersonId {
            let p = &self.h.people[id as usize];
            if p.died != Some(y) {
                continue;
            }
            let titles = p.stints.iter().filter(|s| s.0 == Job::Manager).count();
            if p.hall.is_some() || p.score() > 480 || (p.score() > 330 && titles > 0) {
                let (club, age) = (p.main_club().unwrap(), (y - p.born) as i32);
                let (m, day) = (d.range(1, 12) as u8, d.range(1, 28) as u8);
                let e = self.event(y, m, day, Kind::Death);
                e.who = vec![id];
                e.clubs = vec![club];
                e.n = vec![age];
            }
        }
    }

    // ---- The end ----

    fn finish(mut self) -> History {
        // Events that were told ahead of time and did not come true.
        let ok: Vec<bool> = self
            .h
            .events
            .iter()
            .map(|e| match e.k {
                Kind::Comeback => {
                    let p = &self.h.people[e.who[0] as usize];
                    p.club_in(e.y) == Some(e.clubs[0])
                        && p.lines.iter().any(|l| l.0 == e.y && l.3 > 30)
                }
                _ => true,
            })
            .collect();
        for (_, _, id) in self.men() {
            self.h.people[id as usize].open = true;
        }
        // Nobody's life ends before his work does. A man who played or managed to the end lives.
        for p in &mut self.h.people {
            let busy = p
                .last()
                .into_iter()
                .chain(p.stints.iter().map(|s| s.3))
                .max()
                .unwrap_or(0);
            if p.died.is_some_and(|x| x <= busy) {
                p.died = (busy < LAST_YEAR)
                    .then_some(busy + 1)
                    .filter(|_| p.born + 55 < busy);
            }
        }
        // In the order of the calendar. A cause stays before what it caused.
        let mut order: Vec<usize> = (0..self.h.events.len()).filter(|i| ok[*i]).collect();
        order.sort_by_key(|i| {
            let e = &self.h.events[*i];
            (e.y, e.m, e.d, *i)
        });
        let mut place = vec![None; self.h.events.len()];
        order
            .iter()
            .enumerate()
            .for_each(|(new, old)| place[*old] = Some(new as EventId));
        let mut events: Vec<Event> = order.iter().map(|i| self.h.events[*i].clone()).collect();
        for (i, e) in events.iter_mut().enumerate() {
            e.why = e
                .why
                .and_then(|w| place[w as usize])
                .filter(|w| (*w as usize) < i);
        }
        self.h.events = events;
        self.book_talks();
        self.h
    }

    /// Who sat down with a reporter, and when.
    fn book_talks(&mut self) {
        let mut d = Dice::new(self.seed, 0, 9);
        let mut talks: Vec<Talk> = Vec::new();
        let mut spoke = BTreeSet::new();
        for (i, e) in self.h.events.iter().enumerate() {
            let p = match e.k {
                Kind::HallClass => 1.0,
                Kind::Scandal | Kind::CurseBroken | Kind::Redemption | Kind::MadeUp => 0.8,
                Kind::Feud
                | Kind::Goat
                | Kind::Record
                | Kind::NoHitter
                | Kind::Fan
                | Kind::Hit400 => 0.4,
                Kind::Title | Kind::Retirement | Kind::Fired => 0.12,
                _ => 0.0,
            };
            if !d.chance(p) {
                continue;
            }
            let Some(&who) = e.who.first() else { continue };
            let person = &self.h.people[who as usize];
            if person.died.is_some_and(|x| x <= e.y) || !spoke.insert(who) {
                continue;
            }
            let club = e
                .clubs
                .first()
                .copied()
                .or_else(|| person.main_club())
                .unwrap_or(0);
            talks.push(Talk {
                who,
                y: e.y,
                club,
                about: Some(i as EventId),
            });
            // The other side of a feud gets its say.
            if matches!(e.k, Kind::Feud)
                && let Some(&b) = e.who.get(1)
                && spoke.insert(b)
            {
                talks.push(Talk {
                    who: b,
                    y: e.y,
                    club,
                    about: Some(i as EventId),
                });
            }
        }
        self.h.talks = talks;
    }
}

/// `x`, but never past `most`: the best are far ahead of the rest, and no farther.
fn soft(x: f64, most: f64) -> f64 {
    if x > 0.0 { most * (x / most).tanh() } else { x }
}
