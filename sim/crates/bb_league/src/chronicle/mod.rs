//! A hundred years of made-up baseball before Season 1 (docs/league-history.md).
//!
//! **What it is.** Legend, not books. The league never invents a result (league-spec §1.3
//! item 2), and nothing here goes into a player's statistics, an award or a record of the league
//! itself. The history ends in the winter before Season 1, when the clubs put every player into
//! one draft (the startup draft of §5.6). It has a table of its own in the save, and only the
//! history pages read it.
//!
//! **How it is made.** [`world`] plays 1927 to 2026 quickly, with a statistical season in place
//! of a simulated game. Players age, clubs win and lose, and feuds, curses, trades and lucky bats
//! follow from one another. Everything that matters becomes an [`Event`], and an event knows the
//! one that caused it. The text is not stored: [`tell`], [`press`], [`talk`] and [`pages`] write
//! it from the events, so a name, a score or a date is the same wherever it appears.
//!
//! **A history can be used again.** [`History::generate`] needs only a seed. [`History::cast`]
//! gives the players of the last season the identities of a league's own players, so the same
//! history fits any league.

mod join;
pub mod pages;
mod press;
mod talk;
mod tell;
pub mod today;
mod words;
mod world;

pub use join::{Cast, Part};

#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

/// The first and the last year. Season 1 of the league is the year after the last.
pub const FIRST_YEAR: u16 = 1927;
pub const LAST_YEAR: u16 = 2026;
/// The format of the stored history. A reader refuses a newer one.
pub const VERSION: u32 = 1;
/// The history is about today's thirty clubs (league-spec §2.1).
pub const CLUBS: usize = 30;

pub type PersonId = u32;
pub type EventId = u32;

/// Something that happened. What the lists hold depends on the kind; [`tell`] reads them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Event {
    pub y: u16,
    pub m: u8,
    pub d: u8,
    pub k: Kind,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub who: Vec<PersonId>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub clubs: Vec<u8>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub n: Vec<i32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub s: Vec<String>,
    /// The earlier event that caused this one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<EventId>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Kind {
    // The league.
    Founding,
    Expansion,
    Move,
    Rename,
    NewPark,
    Fire,
    Rule,
    Strike,
    War,
    HallOpens,
    Commissioner,
    LastWinter,
    // Seasons.
    Title,
    NoTitle,
    Collapse,
    Doormat,
    // Feats.
    NoHitter,
    FourHomers,
    Strikeouts,
    Streak,
    LongGame,
    TripleCrown,
    Hit400,
    ThirtyWins,
    Milestone,
    Record,
    Rookie,
    CalledShot,
    // People.
    Feud,
    Brawl,
    FeudFinal,
    MadeUp,
    ToTheGrave,
    Trade,
    Holdout,
    Service,
    Injury,
    Comeback,
    Scandal,
    Pardon,
    Mentor,
    Goat,
    Redemption,
    Kin,
    Prank,
    Habit,
    Fired,
    Hired,
    Owner,
    Retirement,
    HallClass,
    Snub,
    Death,
    Fan,
    // Things.
    Curse,
    CurseEcho,
    CurseBroken,
    RelicMade,
    RelicPassed,
    RelicLost,
    RelicFound,
    OddGame,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Job {
    Manager,
    Owner,
    Writer,
    Commissioner,
    Fan,
}

/// Years in a job, both included. A commissioner has no club.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stint(pub Job, pub u8, pub u16, pub u16);

/// How somebody is related to the person it is written on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kin {
    Father,
    Son,
    Brother,
    Grandfather,
    Grandson,
}

/// A season of a player: the year, the club, his numbers and his runs above a replacement
/// player. A hitter: games, at-bats, runs, hits, doubles, triples, home runs, runs batted in,
/// walks, strikeouts, stolen bases. A pitcher: games, wins, losses, saves, outs, hits, runs,
/// earned runs, home runs, walks, strikeouts.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Line(pub u16, pub u8, pub [u16; 11], pub i16);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Person {
    pub given: String,
    pub family: String,
    /// The nickname, and where it came from (an index of `words::NICKNAMES`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nick: Option<u8>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub she: bool,
    pub born: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub died: Option<u16>,
    pub home: String,
    /// The name pool (data-formats §2.4): 1 English, 2 Spanish, 3 Japanese, 4 Korean.
    pub origin: u8,
    /// The place he played (`Role` as a number), if he was a player.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<u8>,
    /// How he talks ([`talk`]), and his temper: below zero calm, above zero hot (-100 to 100).
    pub voice: u8,
    pub temper: i8,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lines: Vec<Line>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stints: Vec<Stint>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub kin: Vec<(PersonId, Kin)>,
    /// Hall of Fame: the year, the vote in tenths of a percent (0: by the old-timers'
    /// committee) and the number of ballots it took.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hall: Option<(u16, u16, u8)>,
    /// He still played when the history ended, and so becomes one of a league's own players.
    #[serde(default, skip_serializing_if = "is_false")]
    pub open: bool,
    /// The league's own player he is (`PlayerId`), and the club that chose him before Season 1.
    /// Only [`History::with`] sets it; a stored history never has it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub living: Option<(u32, Option<u8>)>,
}

fn is_false(b: &bool) -> bool {
    !*b
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Park {
    pub from: u16,
    pub name: String,
    /// An index of `words::PARK_NOTES`.
    pub note: u8,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Club {
    /// Its names, oldest first: from which year, the city, the nickname.
    pub names: Vec<(u16, String, String)>,
    pub parks: Vec<Park>,
    /// The newspapers of its cities, one for each city it played in.
    pub papers: Vec<(u16, String)>,
    pub league: u8,
    pub division: u8,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Series {
    /// 0 division round, 1 league championship, 2 the final.
    pub round: u8,
    pub winner: u8,
    pub loser: u8,
    /// Each game: the winner's runs, the loser's runs, the innings.
    pub games: Vec<(u8, u8, u8)>,
}

impl Series {
    pub fn wins(&self) -> (usize, usize) {
        let w = self.games.iter().filter(|g| g.0 > g.1).count();
        (w, self.games.len() - w)
    }
}

/// A club's year: the club, wins, losses, runs, runs allowed, and its division (0 when the
/// league had none).
pub type Row = (u8, u16, u16, u16, u16, u8);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Season {
    pub y: u16,
    pub games: u16,
    /// The best club first.
    pub table: Vec<Row>,
    pub series: Vec<Series>,
    pub champion: Option<u8>,
    /// Award (0 most valuable player, 1 pitcher, 2 rookie), league, person.
    pub awards: Vec<(u8, u8, PersonId)>,
}

/// An object with a story. Its travels are the relic events that name it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Relic {
    pub name: String,
    /// "bat", "glove" and so on.
    pub what: String,
    /// How it was made, for a bat.
    pub made: String,
}

/// An interview: who, when, for which club's newspaper, and what about.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Talk {
    pub who: PersonId,
    pub y: u16,
    pub club: u8,
    pub about: Option<EventId>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct History {
    pub version: u32,
    pub seed: u64,
    /// The champions' prize, for example "the Winslow Cup".
    pub cup: String,
    pub hall_town: String,
    /// From which year, and the name of the period.
    pub eras: Vec<(u16, String)>,
    pub clubs: Vec<Club>,
    pub people: Vec<Person>,
    pub relics: Vec<Relic>,
    pub seasons: Vec<Season>,
    /// In the order they happened.
    pub events: Vec<Event>,
    pub talks: Vec<Talk>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum HistoryError {
    /// It is not a history, or it is damaged.
    Unreadable,
    /// A newer program made it.
    Newer(u32),
    /// Only a league of the thirty clubs can have one.
    WrongLeague,
}

impl std::fmt::Display for HistoryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            HistoryError::Unreadable => {
                write!(f, "This is not a league history, or it is damaged.")
            }
            HistoryError::Newer(v) => write!(
                f,
                "A newer version of the game made this history (format {v})."
            ),
            HistoryError::WrongLeague => write!(
                f,
                "Only a league of all thirty clubs can have this history."
            ),
        }
    }
}

/// The largest history that [`History::decode`] unpacks. A real one is about 5 MB.
const MOST_BYTES: u64 = 64 << 20;

impl History {
    /// The history of a seed. The same seed gives the same history.
    pub fn generate(seed: u64) -> History {
        world::generate(seed)
    }

    /// The bytes to store: compressed JSON.
    pub fn encode(&self) -> Vec<u8> {
        let text = serde_json::to_vec(self).expect("a history has only plain fields");
        zstd::encode_all(&text[..], 9).expect("compressing in memory")
    }

    /// Read stored bytes. Every number that points at something is checked, so that a changed
    /// file is refused here and cannot stop the program later.
    pub fn decode(bytes: &[u8]) -> Result<History, HistoryError> {
        use std::io::Read;
        #[derive(Deserialize)]
        struct Stamp {
            version: u32,
        }
        let mut text = Vec::new();
        zstd::Decoder::new(bytes)
            .and_then(|d| d.take(MOST_BYTES).read_to_end(&mut text))
            .map_err(|_| HistoryError::Unreadable)?;
        let stamp: Stamp = serde_json::from_slice(&text).map_err(|_| HistoryError::Unreadable)?;
        if stamp.version > VERSION {
            return Err(HistoryError::Newer(stamp.version));
        }
        let h: History = serde_json::from_slice(&text).map_err(|_| HistoryError::Unreadable)?;
        if h.is_sound() {
            Ok(h)
        } else {
            Err(HistoryError::Unreadable)
        }
    }

    fn is_sound(&self) -> bool {
        let person = |id: &PersonId| (*id as usize) < self.people.len();
        let club = |c: &u8| (*c as usize) < CLUBS;
        let year = |y: u16| (FIRST_YEAR..=LAST_YEAR).contains(&y);
        self.clubs.len() == CLUBS
            && self.clubs.iter().all(|c| {
                !c.names.is_empty()
                    && !c.parks.is_empty()
                    && !c.papers.is_empty()
                    && c.parks
                        .iter()
                        .all(|p| (p.note as usize) < words::PARK_NOTES.len())
            })
            && !self.eras.is_empty()
            && self.seasons.len() == (LAST_YEAR - FIRST_YEAR + 1) as usize
            && self.seasons.iter().zip(FIRST_YEAR..).all(|(s, y)| {
                s.y == y
                    && !s.table.is_empty()
                    && s.table.iter().all(|r| club(&r.0))
                    && s.series.iter().all(|x| club(&x.winner) && club(&x.loser))
                    && s.champion.iter().all(club)
                    && s.awards.iter().all(|a| a.0 < 3 && a.1 < 2 && person(&a.2))
            })
            && self.people.iter().all(|p| {
                p.living.is_none()
                    && p.nick.is_none_or(|n| (n as usize) < words::NICKNAMES.len())
                    && p.role
                        .is_none_or(|r| (r as usize) < crate::role::ROLE_COUNT)
                    && p.lines.iter().all(|l| year(l.0) && club(&l.1))
                    && p.lines.windows(2).all(|w| w[0].0 < w[1].0)
                    && p.first().is_none_or(|y| p.born < y)
                    && p.died.is_none_or(|y| p.born < y)
                    && p.stints.iter().all(|s| club(&s.1))
                    && p.kin.iter().all(|(id, _)| person(id))
            })
            && self.events.iter().enumerate().all(|(i, e)| {
                year(e.y)
                    && (1..=12).contains(&e.m)
                    && (1..=31).contains(&e.d)
                    && e.who.iter().all(person)
                    && e.clubs.iter().all(club)
                    && e.why.is_none_or(|w| (w as usize) < i)
                    && tell::fits(self, e)
            })
            && self.talks.iter().all(|t| {
                person(&t.who)
                    && club(&t.club)
                    && year(t.y)
                    && t.about.is_none_or(|e| (e as usize) < self.events.len())
            })
    }

    pub fn season(&self, y: u16) -> &Season {
        &self.seasons[(y - FIRST_YEAR) as usize]
    }

    /// The city and the nickname of a club in a year (before it began: its first).
    pub fn club_name(&self, club: u8, y: u16) -> (&str, &str) {
        let names = &self.clubs[club as usize].names;
        let n = names.iter().rev().find(|n| n.0 <= y).unwrap_or(&names[0]);
        (&n.1, &n.2)
    }

    pub fn paper(&self, club: u8, y: u16) -> &str {
        let papers = &self.clubs[club as usize].papers;
        &papers
            .iter()
            .rev()
            .find(|p| p.0 <= y)
            .unwrap_or(&papers[0])
            .1
    }

    pub fn park(&self, club: u8, y: u16) -> &Park {
        let parks = &self.clubs[club as usize].parks;
        parks
            .iter()
            .rev()
            .find(|p| p.from <= y)
            .unwrap_or(&parks[0])
    }

    /// Who had a job at a club in a year.
    pub fn holder(&self, job: Job, club: u8, y: u16) -> Option<PersonId> {
        self.people
            .iter()
            .position(|p| {
                p.stints
                    .iter()
                    .any(|s| s.0 == job && s.1 == club && (s.2..=s.3).contains(&y))
            })
            .map(|i| i as PersonId)
    }

    pub fn era(&self, y: u16) -> &str {
        &self
            .eras
            .iter()
            .rev()
            .find(|e| e.0 <= y)
            .unwrap_or(&self.eras[0])
            .1
    }

    /// The titles of a club, in years.
    pub fn titles(&self, club: u8) -> Vec<u16> {
        self.seasons
            .iter()
            .filter(|s| s.champion == Some(club))
            .map(|s| s.y)
            .collect()
    }
}

impl Person {
    pub fn is_pitcher(&self) -> bool {
        matches!(self.role, Some(0 | 1))
    }

    pub fn name(&self) -> String {
        format!("{} {}", self.given, self.family)
    }

    /// Name with the nickname in it: Walt "Moose" Kowalczyk.
    pub fn full(&self) -> String {
        match self.nick {
            Some(n) => format!(
                "{} “{}” {}",
                self.given,
                words::NICKNAMES[n as usize].0,
                self.family
            ),
            None => self.name(),
        }
    }

    pub fn score(&self) -> i32 {
        self.lines.iter().map(|l| l.3 as i32).sum()
    }

    /// The sum of one number over his seasons.
    pub fn total(&self, i: usize) -> u32 {
        self.lines.iter().map(|l| l.2[i] as u32).sum()
    }

    /// The club of most of his seasons (the first, if two are level).
    pub fn main_club(&self) -> Option<u8> {
        let mut count = [0u8; CLUBS];
        self.lines.iter().for_each(|l| count[l.1 as usize] += 1);
        let most = *count.iter().max()?;
        self.lines
            .iter()
            .map(|l| l.1)
            .find(|c| count[*c as usize] == most)
    }

    pub fn first(&self) -> Option<u16> {
        self.lines.first().map(|l| l.0)
    }

    pub fn last(&self) -> Option<u16> {
        self.lines.last().map(|l| l.0)
    }

    pub fn club_in(&self, y: u16) -> Option<u8> {
        self.lines.iter().find(|l| l.0 == y).map(|l| l.1)
    }
}
