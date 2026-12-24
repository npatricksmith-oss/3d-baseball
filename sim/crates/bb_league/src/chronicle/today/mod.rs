//! Newspapers and interviews about the seasons that the league plays (docs/league-history.md §7).
//!
//! The made-up century stops at Season 1. From there the news is real: every story comes from
//! the results, the box scores, the trades and the awards in the save, and nothing is stored. A
//! front page knows only what a reader of that day could know. If the league has a history,
//! the same newspapers, writers, curses and feuds go on.

mod copy;
mod desk;
mod game;
mod quotes;
mod story;
mod talk;
#[cfg(test)]
mod tests;

use super::pages::{Block, Item, Page};
use super::{History, LAST_YEAR};
use crate::player::TeamId;
use crate::save::{Save, SaveError};
use crate::schedule::is_farm;
use crate::season::{League, PlayoffSeries};
use crate::statbook::month_of;
use crate::statstore::GameRow;
use crate::teams::Team;
use crate::trade::TradeRecord;
use desk::Desk;
use game::Game;
use std::collections::BTreeMap;
use std::ops::RangeInclusive;
use story::{Kind, Story, of_day};

/// Where the news of the league is written.
pub struct Newsroom<'a> {
    pub save: &'a Save,
    pub league: &'a League,
    pub past: Option<&'a History>,
    /// My club has a newspaper of its own beside the one for the league.
    pub mine: Option<TeamId>,
    pub threads: usize,
}

/// A season as far as it is played.
struct Season<'a> {
    number: i32,
    teams: &'a [Team],
    games_each: u16,
    /// The big-league games, by day.
    rows: Vec<GameRow>,
    series: Vec<PlayoffSeries>,
    trades: Vec<TradeRecord>,
    /// The awards are given.
    closed: bool,
}

/// The clubs after a day.
struct Table {
    won: Vec<u32>,
    lost: Vec<u32>,
    /// Wins in a row, or losses in a row below zero.
    run: Vec<i32>,
}

/// A playoff series after one of its games.
struct Stand {
    name: String,
    high: TeamId,
    low: TeamId,
    wins: [u8; 2],
}

const MONTHS: [&str; 7] = [
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
];
/// Days in a week, for the interviews.
const WEEK: u16 = 7;

/// A number that depends on all the parts, always in the same way.
fn mix(parts: &[u64]) -> u64 {
    parts.iter().fold(0x9e37_79b9_7f4a_7c15, |h, p| {
        let x = (h ^ p).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        (x ^ (x >> 29)).wrapping_mul(0x94d0_49bb_1331_11eb) ^ (x >> 32)
    })
}

/// The first and last league day of a month (0 April; October has no end).
fn days_of(month: u8) -> RangeInclusive<u16> {
    let first = (1..=u16::MAX).find(|d| month_of(*d) == month).unwrap_or(1);
    let next = (first..first + 31).find(|d| month_of(*d) != month);
    first..=next.map_or(u16::MAX, |d| d - 1)
}

/// "April 9".
fn date(day: u16) -> String {
    let m = month_of(day);
    let n = day - days_of(m).start() + 1;
    match n {
        // A long October goes on into November.
        32.. if m == 6 => format!("November {}", n - 31),
        _ => format!("{} {n}", MONTHS[m as usize]),
    }
}

/// The year of a season: the made-up century ends the year before Season 1.
fn year(season: i32) -> i32 {
    LAST_YEAR as i32 + season
}

impl Season<'_> {
    fn first_day(&self) -> Option<u16> {
        self.rows.first().map(|r| r.day)
    }

    fn last_day(&self) -> u16 {
        self.rows.last().map_or(0, |r| r.day)
    }

    fn table(&self, day: u16) -> Table {
        let n = self.teams.len();
        let mut t = Table {
            won: vec![0; n],
            lost: vec![0; n],
            run: vec![0; n],
        };
        for r in self.rows.iter().filter(|r| r.day <= day && !r.playoff) {
            let (w, l) = if r.runs[1] > r.runs[0] {
                (r.home as usize, r.away as usize)
            } else {
                (r.away as usize, r.home as usize)
            };
            t.won[w] += 1;
            t.lost[l] += 1;
            t.run[w] = t.run[w].max(0) + 1;
            t.run[l] = t.run[l].min(0) - 1;
        }
        t
    }

    /// The series of a playoff game as it stood after that game, and if that ended it.
    fn series_after(&self, game_id: u32) -> Option<(Stand, bool)> {
        let s = self.series.iter().find(|s| s.games.contains(&game_id))?;
        let mut wins = [0u8; 2];
        for id in &s.games {
            let r = self.rows.iter().find(|r| r.game_id == *id)?;
            let winner = if r.runs[1] > r.runs[0] {
                r.home
            } else {
                r.away
            };
            wins[usize::from(winner != s.high)] += 1;
            if *id == game_id {
                break;
            }
        }
        let over = wins.contains(&(s.best_of / 2 + 1));
        let stand = Stand {
            name: s.name.clone(),
            high: s.high,
            low: s.low,
            wins,
        };
        Some((stand, over))
    }

    /// The final: the last series, once no other can follow it.
    fn last_series(&self) -> Option<&PlayoffSeries> {
        let two = self.teams.iter().any(|t| t.league > 0);
        let name = if two {
            "Championship"
        } else {
            "League Championship Series"
        };
        self.series.last().filter(|s| s.name == name)
    }

    /// The champion, if the last game of the final was on this day.
    fn champion_on(&self, day: u16) -> Option<TeamId> {
        let s = self.last_series()?;
        let last = self
            .rows
            .iter()
            .find(|r| Some(&r.game_id) == s.games.last())?;
        s.winner().filter(|_| last.day == day)
    }
}

/// What a page about played seasons is called.
enum Key {
    Month(i32, u8),
    /// A day, and the club whose city prints it (none: the paper with the day's best story).
    Issue(i32, u16, Option<TeamId>),
    /// The interview of a week, with a man of a club or of any club.
    Week(i32, u16, Option<TeamId>),
    Winter(i32),
    /// An interview of the winter edition.
    Guest(i32, usize),
}

fn key_of(key: &str) -> Option<Key> {
    let cut = key.find(|c: char| c.is_ascii_digit())?;
    let (name, rest) = key.split_at(cut);
    let numbers: Option<Vec<u16>> = rest.split('-').map(|n| n.parse().ok()).collect();
    let numbers = numbers?;
    let season = i32::from(numbers[0]);
    Some(match (name, &numbers[1..]) {
        ("news", [month]) if *month < 7 => Key::Month(season, *month as u8),
        ("issue", [day]) => Key::Issue(season, *day, None),
        ("issue", [day, club]) => Key::Issue(season, *day, Some(*club)),
        ("chat", [week]) if (1..200).contains(week) => Key::Week(season, *week, None),
        ("chat", [week, club]) if (1..200).contains(week) => Key::Week(season, *week, Some(*club)),
        ("winter", []) => Key::Winter(season),
        ("guest", [i]) => Key::Guest(season, *i as usize),
        _ => return None,
    })
}

impl<'a> Newsroom<'a> {
    /// The page of a key, or nothing if there is no such page. "news" opens the newest news.
    pub fn page(&self, key: &str) -> Result<Option<Page>, SaveError> {
        let key = if key == "news" {
            match self.newest()? {
                Some(key) => key,
                None => return Ok(Some(nothing_yet())),
            }
        } else {
            match key_of(key) {
                Some(key) => key,
                None => return Ok(None),
            }
        };
        let (Key::Month(number, _)
        | Key::Issue(number, ..)
        | Key::Week(number, ..)
        | Key::Winter(number)
        | Key::Guest(number, _)) = key;
        if !(1..=self.league.season).contains(&number) {
            return Ok(None);
        }
        let season = self.season(number)?;
        let known = |club: &Option<TeamId>| club.is_none_or(|c| (c as usize) < season.teams.len());
        match key {
            Key::Month(_, month) => self.month(&season, month),
            Key::Issue(_, day, club) if known(&club) => self.issue(&season, day, club),
            Key::Week(_, week, club) if known(&club) => self.week(&season, week, club),
            Key::Winter(_) => Ok(desk::winter(&self.desk(&season))),
            Key::Guest(_, i) => Ok(talk::guest(&self.desk(&season), i)),
            _ => Ok(None),
        }
    }

    /// The month of the last day played.
    fn newest(&self) -> Result<Option<Key>, SaveError> {
        let now = self.season(self.league.season)?;
        Ok(match (now.last_day(), now.number) {
            (0, 1) => None,
            (0, n) => Some(Key::Winter(n - 1)),
            (day, n) => Some(Key::Month(n, month_of(day))),
        })
    }

    fn season(&self, number: i32) -> Result<Season<'a>, SaveError> {
        let mut rows = self.save.game_rows(number, None)?;
        rows.retain(|r| !is_farm(r.game_id));
        rows.sort_by_key(|r| (r.day, r.game_id));
        Ok(Season {
            number,
            teams: &self.league.teams,
            games_each: self.league.games_each,
            rows,
            series: self.save.playoff_series(number)?,
            trades: self.save.trades(number)?,
            closed: self.league.history.iter().any(|h| h.season == number),
        })
    }

    fn desk<'s>(&'s self, season: &'s Season<'a>) -> Desk<'s> {
        Desk::new(self.league, self.past, season)
    }

    /// The games of some days, read from their logs.
    fn games(
        &self,
        season: &Season,
        days: RangeInclusive<u16>,
    ) -> Result<BTreeMap<u16, Vec<Game>>, SaveError> {
        let rows = season.rows.iter().filter(|r| days.contains(&r.day));
        let rows: Vec<GameRow> = rows.copied().collect();
        let mut out: BTreeMap<u16, Vec<Game>> = BTreeMap::new();
        self.save.read_logs(&rows, self.threads, Game::read, |g| {
            out.entry(g.row.day).or_default().push(g);
        })?;
        Ok(out)
    }

    /// The front pages and the interviews of a month.
    fn month(&self, season: &Season<'a>, month: u8) -> Result<Option<Page>, SaveError> {
        let days = days_of(month);
        // An interview belongs to the last day of its week, which can begin a month earlier.
        let from = days.start().saturating_sub(WEEK - 1).max(1);
        let read = self.games(season, from..=*days.end())?;
        let desk = self.desk(season);
        let news: BTreeMap<u16, Vec<Story>> = read
            .iter()
            .map(|(day, games)| (*day, of_day(season, *day, games)))
            .collect();
        let mut list = Vec::new();
        for (day, stories) in news.range(days.clone()).rev() {
            let games = &read[day];
            // The first line of a day has the date.
            let mut when = date(*day);
            let mut line = |open: String, words: String| {
                list.push(Item {
                    when: std::mem::take(&mut when),
                    text: words,
                    open: Some(open),
                });
            };
            let ended = desk::week_ending(season, *day);
            let lead = desk.lead(stories, None);
            if let Some(lead) = &lead {
                let key = format!("issue{}-{day}", season.number);
                let head = desk.headline(*day, games, lead, None, 0);
                line(
                    key.clone(),
                    format!("[[{key}|{head}]] {}", desk.paper_name(lead.a)),
                );
            }
            let home = self
                .mine
                .and_then(|c| Some((c, desk.lead(stories, Some(c))?)));
            if let Some((club, story)) = home.filter(|(_, s)| Some(s) != lead.as_ref()) {
                let key = format!("issue{}-{day}-{club}", season.number);
                let head = desk.headline(*day, games, &story, Some(club), 0);
                line(
                    key.clone(),
                    format!("[[{key}|{head}]] {}", desk.paper_name(club)),
                );
            }
            if let Some(week) = ended {
                for club in [None].into_iter().chain(self.mine.map(Some)) {
                    if let Some((_, story)) = talk::choice(week, &news, club) {
                        let mut key = format!("chat{}-{week}", season.number);
                        if let Some(c) = club {
                            key += &format!("-{c}");
                        }
                        let who = desk.league.name_of(story.star);
                        line(
                            key.clone(),
                            format!(
                                "Interview: [[{key}|{}]]",
                                talk::title(&desk, &story, &who, week, club)
                            ),
                        );
                    }
                }
            }
        }
        if list.is_empty() {
            return Ok(None);
        }
        let mut blocks = Vec::new();
        blocks.push(Block::Row {
            items: self.near(season),
        });
        blocks.push(Block::List { items: list });
        Ok(Some(Page {
            key: format!("news{}-{month}", season.number),
            kicker: format!("Season {}", season.number),
            title: format!(
                "The News of {} {}",
                MONTHS[month as usize],
                year(season.number)
            ),
            player: None,
            blocks,
        }))
    }

    /// The other months of a season, its winter, and the seasons beside it.
    fn near(&self, season: &Season) -> Vec<(String, String)> {
        let n = season.number;
        let mut out: Vec<(String, String)> = Vec::new();
        if n > 1 {
            out.push((
                format!("winter{}", n - 1),
                format!("Winter after Season {}", n - 1),
            ));
        }
        let mut months: Vec<u8> = season.rows.iter().map(|r| month_of(r.day)).collect();
        months.dedup();
        out.extend(
            months
                .iter()
                .map(|m| (format!("news{n}-{m}"), MONTHS[*m as usize].to_string())),
        );
        if season.closed {
            out.push((format!("winter{n}"), format!("Winter after Season {n}")));
        }
        if n + 1 < self.league.season || (n < self.league.season && self.league.day > 0) {
            out.push((format!("news{}-0", n + 1), format!("Season {}", n + 1)));
        }
        out
    }

    fn issue(
        &self,
        season: &Season<'a>,
        day: u16,
        club: Option<TeamId>,
    ) -> Result<Option<Page>, SaveError> {
        let read = self.games(season, day..=day)?;
        let Some(games) = read.get(&day) else {
            return Ok(None);
        };
        let stories = of_day(season, day, games);
        let desk = self.desk(season);
        let Some(lead) = desk.lead(&stories, club) else {
            return Ok(None);
        };
        let paper = desk.paper(day, games, &stories, &lead, club);
        let mut days: Vec<u16> = season.rows.iter().map(|r| r.day).collect();
        days.dedup();
        let at = days.iter().position(|d| *d == day).unwrap_or(0);
        let tail = club.map_or(String::new(), |c| format!("-{c}"));
        let key = |d: &u16| format!("issue{}-{d}{tail}", season.number);
        // A club has no paper on a day off.
        let prints = |d: &&u16| {
            club.is_none_or(|c| {
                let mut on = season.rows.iter().filter(|r| r.day == **d);
                on.any(|r| r.home == c || r.away == c)
            })
        };
        let mut near = Vec::new();
        if let Some(d) = days[..at].iter().rev().find(prints) {
            near.push((key(d), "Day before".to_string()));
        }
        if let Some(d) = days[at + 1..].iter().find(prints) {
            near.push((key(d), "Day after".to_string()));
        }
        let other = match club {
            Some(_) => Some((None, "The league's front page")),
            None => self.mine.map(|c| (Some(c), "Your club's paper")),
        };
        if let Some((to, label)) = other
            && let Some(story) = desk.lead(&stories, to)
            && story != lead
        {
            let tail = to.map_or(String::new(), |c| format!("-{c}"));
            near.push((
                format!("issue{}-{day}{tail}", season.number),
                label.to_string(),
            ));
        }
        let month = month_of(day);
        near.push((
            format!("news{}-{month}", season.number),
            format!("All of {}", MONTHS[month as usize]),
        ));
        Ok(Some(Page {
            key: key(&day),
            kicker: format!("Season {}", season.number),
            title: paper.name.clone(),
            player: None,
            blocks: vec![
                Block::Paper {
                    paper: Box::new(paper),
                },
                Block::Row { items: near },
            ],
        }))
    }

    fn week(
        &self,
        season: &Season<'a>,
        week: u16,
        club: Option<TeamId>,
    ) -> Result<Option<Page>, SaveError> {
        let days = (week - 1) * WEEK + 1..=week * WEEK;
        let read = self.games(season, days)?;
        let Some(last) = read.keys().last().copied() else {
            return Ok(None);
        };
        if desk::week_ending(season, last) != Some(week) {
            return Ok(None);
        }
        let news: BTreeMap<u16, Vec<Story>> = read
            .iter()
            .map(|(day, games)| (*day, of_day(season, *day, games)))
            .collect();
        let Some((day, story)) = talk::choice(week, &news, club) else {
            return Ok(None);
        };
        let desk = self.desk(season);
        let talk = talk::after_game(&desk, (day, last), &read[&day], &story, week, club);
        let month = month_of(last);
        let paper = club.map_or(format!("issue{}-{day}", season.number), |c| {
            format!("issue{}-{day}-{c}", season.number)
        });
        let mut items = Vec::new();
        if club.is_none_or(|c| desk.lead(&news[&day], Some(c)).is_some()) {
            items.push((paper, format!("The front page of {}", date(day))));
        }
        items.push((
            format!("news{}-{month}", season.number),
            format!("All of {}", MONTHS[month as usize]),
        ));
        let key = club.map_or(format!("chat{}-{week}", season.number), |c| {
            format!("chat{}-{week}-{c}", season.number)
        });
        Ok(Some(talk::page(key, talk, story.star, items)))
    }
}

fn nothing_yet() -> Page {
    Page {
        key: "news".into(),
        kicker: "Season 1".into(),
        title: "The Presses Are Warm".into(),
        player: None,
        blocks: vec![Block::Text {
            text: "The reporters have sharpened their pencils, and nothing has happened yet. Play the first day of the season, and come back for the front page.".into(),
        }],
    }
}

/// Is it the kind of news that somebody can be asked about after a game?
fn is_feat(kind: Kind) -> bool {
    use Kind::*;
    !matches!(kind, Trade | Lost | LoseStreak)
}
