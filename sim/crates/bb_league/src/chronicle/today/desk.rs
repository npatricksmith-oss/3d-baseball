//! Puts a front page together from a story, the box score behind it, the table of the clubs
//! and the made-up century.

use super::super::press::{self, Paper};
use super::super::tell::{self, capital, list, number, plain};
use super::super::{EventId, History, Job, Kin, LAST_YEAR, PersonId, pages, words};
use super::copy::{Copy, PASTS, TURNS, TURNS_FIRST, TURNS_LAST, copy};
use super::game::{Game, How, Score};
use super::quotes::{Talk, quote, said};
use super::story::{Kind, Story, innings};
use super::{Block, Season, WEEK, date, mix, year};
use crate::honors::{Award, AwardKind, SeasonLine};
use crate::picks::Pick;
use crate::player::{PlayerId, TeamId};
use crate::season::League;
use crate::teams::{DIVISION_NAMES, LEAGUE_NAMES};
use bb_stats::{BatterLine, PitcherLine};
use std::collections::{BTreeMap, BTreeSet};

/// The words that go into the braces of a template.
pub(super) type Facts = BTreeMap<&'static str, String>;

/// A season at a reporter's desk.
pub(super) struct Desk<'s> {
    pub league: &'s League,
    pub past: Option<&'s History>,
    pub season: &'s Season<'s>,
}

/// If a day is the last one of an interview week: the week, from 1.
pub(super) fn week_ending(season: &Season, day: u16) -> Option<u16> {
    let week = (day - 1) / WEEK + 1;
    let next = season.rows.iter().map(|r| r.day).find(|d| *d > day);
    match next {
        Some(d) => (d > week * WEEK).then_some(week),
        // The week goes on, unless it is full or the season is over.
        None => (day == week * WEEK || season.closed || season.champion_on(day).is_some())
            .then_some(week),
    }
}

impl<'s> Desk<'s> {
    pub fn new(league: &'s League, past: Option<&'s History>, season: &'s Season<'s>) -> Self {
        Desk {
            league,
            past,
            season,
        }
    }

    // ---- Names ----

    /// A player with a link to his card.
    pub fn man(&self, id: PlayerId) -> String {
        format!("[[card{id}|{}]]", self.league.name_of(id))
    }

    /// What club `giver` gave in a trade: its men, then its draft picks.
    fn goods(&self, giver: TeamId, ids: &[PlayerId], picks: &[Pick]) -> String {
        let picks = picks.iter().map(|p| {
            if p.club == giver {
                format!("a {}", p.name())
            } else {
                format!("the {} of the {}", p.name(), self.club(p.club))
            }
        });
        let men = ids.iter().map(|id| self.man(*id));
        list(&men.chain(picks).collect::<Vec<_>>())
    }

    pub fn family(&self, id: PlayerId) -> String {
        let name = self.league.name_of(id);
        let person = self.league.people.get(&id);
        person.map_or_else(
            || name.rsplit(' ').next().unwrap_or(&name).to_string(),
            |p| p.player.family.to_string(),
        )
    }

    pub fn city(&self, c: TeamId) -> &str {
        &self.season.teams[c as usize].city
    }

    pub fn nick(&self, c: TeamId) -> &str {
        &self.season.teams[c as usize].nickname
    }

    /// A club with a link to its page, if the league has a history.
    pub fn club(&self, c: TeamId) -> String {
        let name = format!("{} {}", self.city(c), self.nick(c));
        match self.past {
            Some(_) => format!("[[c{c}|{name}]]"),
            None => name,
        }
    }

    /// The person of the made-up century that a player is.
    pub fn before(&self, id: PlayerId) -> Option<PersonId> {
        let mut people = self.past?.people.iter();
        let at = people.position(|p| p.living.is_some_and(|l| l.0 == id));
        at.map(|i| i as PersonId)
    }

    /// How he talks: as he did in the history, or always in the same one of the eight ways.
    pub fn voice(&self, id: PlayerId) -> u8 {
        self.before(id)
            .zip(self.past)
            .map(|(p, h)| h.people[p as usize].voice % 8)
            .unwrap_or((self.chance(&[1, id.into()]) % 8) as u8)
    }

    /// A number that is always the same for the same league and parts.
    pub fn chance(&self, parts: &[u64]) -> usize {
        let league = mix(&[self.league.seeds.league_seed]);
        (mix(parts) ^ league) as usize >> 8
    }

    /// Where a player comes from.
    pub fn home(&self, id: PlayerId) -> String {
        if let Some((p, h)) = self.before(id).zip(self.past) {
            return h.people[p as usize].home.clone();
        }
        let Some(p) = self.league.people.get(&id) else {
            return "his home town".into();
        };
        let from = crate::nationality::nationality(self.league.seeds.stream(), id, p.player.origin);
        super::super::join::town(from, id)
    }

    /// "The Boston Courier".
    pub fn paper_name(&self, c: TeamId) -> String {
        let paper = match self.past {
            Some(h) => h.paper(c as u8, LAST_YEAR),
            None => {
                let seed = self.league.seeds.league_seed as usize % words::PAPERS.len();
                words::PAPERS[(c as usize * 7 + seed) % words::PAPERS.len()]
            }
        };
        format!("The {} {paper}", self.city(c))
    }

    /// Who writes for that paper, and if it is a woman.
    pub fn writer(&self, c: TeamId) -> (String, bool) {
        let known = self.past.and_then(|h| {
            let id = h.holder(Job::Writer, c as u8, LAST_YEAR)?;
            Some((tell::person(h, id), h.people[id as usize].she))
        });
        known.unwrap_or_else(|| {
            let mut k = self.chance(&[2, c.into()]);
            let she = k.is_multiple_of(3);
            loop {
                let from = if she { words::WOMEN } else { words::GIVEN[2] };
                let given = from[k / 3 % from.len()];
                let family = words::FAMILY[k / 300 % words::FAMILY.len()];
                if !words::REAL_NAMES.contains(&(given, family)) {
                    return (format!("{given} {family}"), she);
                }
                k += 3;
            }
        })
    }

    // ---- Facts ----

    /// The news on top of the front page: of any club, or of one club in its own city.
    pub fn lead(&self, stories: &[Story], club: Option<TeamId>) -> Option<Story> {
        let about =
            |s: &&Story| club.is_none_or(|c| s.a == c || (s.kind == Kind::Trade && s.b == c));
        stories.iter().find(about).copied()
    }

    /// One of the ways to say something: all the others come before the same one again.
    fn pick<'x>(&self, from: &[&'x str], day: u16, club: Option<TeamId>, slot: usize) -> &'x str {
        let paper = club.map_or(0, |c| 1 + c as usize * 3);
        let seed = self.league.seeds.league_seed as usize % 97;
        let n = day as usize + self.season.number as usize * 5 + slot * 7 + paper + seed;
        from[n % from.len()]
    }

    /// What the templates can use about a story.
    pub fn facts(&self, day: u16, games: &[Game], s: &Story) -> Facts {
        let mut f = Facts::new();
        let mut put = |key, value: String| {
            f.insert(key, value);
        };
        put("season", self.season.number.to_string());
        put("games", games.len().to_string());
        put("clubs", self.season.teams.len().to_string());
        put("a", self.man(s.star));
        put("a.l", self.family(s.star));
        for (club, whole, nick, city) in [(s.a, "A", "A.n", "A.c"), (s.b, "B", "B.n", "B.c")] {
            put(whole, self.club(club));
            put(nick, self.nick(club).to_string());
            put(city, self.city(club).to_string());
        }
        put("n", s.n.to_string());
        put("nw", number(s.n as i32));
        put(
            "cup",
            self.past
                .map_or("the championship".into(), |h| h.cup.clone()),
        );
        let t = self.season.table(day);
        put("w", t.won[s.a as usize].to_string());
        put("l", t.lost[s.a as usize].to_string());
        put("div", self.division(s.a));
        put("divh", capital(&self.division(s.a)));
        if s.kind == Kind::Trade {
            let offer = &self.season.trades[s.at].offer;
            put("gives", self.goods(offer.a, &offer.a_gives, &offer.a_picks));
            put("gets", self.goods(offer.b, &offer.b_gives, &offer.b_picks));
            put("b.l", self.family(offer.b_gives[0]));
            return f;
        }
        let g = &games[s.at];
        let side = usize::from(g.row.home == s.a);
        let (ours, theirs) = (g.row.runs[side], g.row.runs[1 - side]);
        let won = ours > theirs;
        put("sa", ours.to_string());
        put("sb", theirs.to_string());
        put("s", format!("{ours} to {theirs}"));
        put("t", format!("{theirs} to {ours}"));
        put("all", (ours + theirs).to_string());
        if won {
            put(
                "res",
                format!("beat the {}, {ours} to {theirs}", self.club(s.b)),
            );
            put(
                "resh",
                format!("Beat {}, {ours} to {theirs}", self.nick(s.b)),
            );
        } else {
            put(
                "res",
                format!("lost to the {}, {theirs} to {ours}", self.club(s.b)),
            );
            put(
                "resh",
                format!("Fall to {}, {theirs} to {ours}", self.nick(s.b)),
            );
        }
        put("inn", g.book.innings.to_string());
        put("def", g.deficit().to_string());
        put("defw", number(g.deficit() as i32));
        put("np", number(g.book.pitching[side].len() as i32));
        if let Some(best) = g.bat(1 - side) {
            put("x.l", self.family(best.player_id));
        }
        put("line", self.line(g, s.star).unwrap_or_default());
        if let Some(p) = g.book.pitching[side].iter().find(|p| p.player_id == s.star) {
            put("k", p.k.to_string());
            put("kw", number(p.k as i32));
            put("h", p.h.to_string());
            put("hw", count(p.h, "hit"));
            put("hwh", title_case(&count(p.h, "hit")));
            put("iph", title_case(&innings(p)));
            put("rw", count(p.r, "run"));
            put("ipw", innings(p));
        }
        if let Some(b) = g.book.batting[side].iter().find(|b| b.player_id == s.star) {
            put("hr", b.hr.to_string());
            put("hrw", number(b.hr as i32));
            put("rbi", b.rbi.to_string());
            put("rbiw", number(b.rbi as i32));
        }
        if let Some(last) = g.walk_off() {
            put("inning", nth(last.inning.into()));
            put("inningh", capital(&nth(last.inning.into())));
            put("did", did(last));
        }
        if let Some((stand, _)) = self.season.series_after(g.row.game_id) {
            let high = usize::from(stand.high != s.a);
            put("sname", stand.name.clone());
            put("gno", (stand.wins[0] + stand.wins[1]).to_string());
            put(
                "series",
                format!("{} games to {}", stand.wins[high], stand.wins[1 - high]),
            );
            let [h, l] = stand.wins;
            put(
                "stand",
                match h.cmp(&l) {
                    std::cmp::Ordering::Equal => format!("{h} to {l}"),
                    std::cmp::Ordering::Greater => {
                        format!("{h} to {l} for the {}", self.nick(stand.high))
                    }
                    std::cmp::Ordering::Less => {
                        format!("{l} to {h} for the {}", self.nick(stand.low))
                    }
                },
            );
        }
        f
    }

    /// "Liberty League East", or "league" when it has no divisions.
    fn division(&self, c: TeamId) -> String {
        let me = &self.season.teams[c as usize];
        let split = self.season.teams.iter().any(|t| t.division > 0);
        if split {
            let league = LEAGUE_NAMES[me.league as usize % 2];
            format!("{league} {}", DIVISION_NAMES[me.division as usize % 3])
        } else {
            "league".into()
        }
    }

    /// What a man did in a game: "went 3 for 4 with a home run and two runs batted in".
    pub fn line(&self, g: &Game, id: PlayerId) -> Option<String> {
        let arm = g
            .book
            .pitching
            .iter()
            .flatten()
            .find(|p| p.player_id == id && p.outs > 0);
        let bat = g
            .book
            .batting
            .iter()
            .flatten()
            .find(|b| b.player_id == id && b.pa > 0);
        match (arm, bat) {
            (Some(p), _) => Some(pitched(p)),
            (_, Some(b)) => Some(batted(b)),
            _ => None,
        }
    }

    // ---- Paragraphs ----

    /// How the lead changed hands for good.
    fn turning(&self, day: u16, g: &Game, club: Option<TeamId>) -> Option<String> {
        let (s, before) = g.decider()?;
        let mut f = Facts::new();
        let clubs = g.clubs();
        let w = clubs[g.winner];
        f.insert("W.n", self.nick(w).to_string());
        f.insert("x", self.man(s.by));
        f.insert("xdid", did(s));
        f.insert("turn", format!("{} inning", nth(s.inning.into())));
        let [a, b] = before;
        f.insert(
            "before",
            if a == b {
                format!("{a} to {b}")
            } else {
                let ahead = clubs[usize::from(b > a)];
                format!("{} to {} for the {}", a.max(b), a.min(b), self.nick(ahead))
            },
        );
        let ways = match before {
            _ if g.walk_off().is_some() => TURNS_LAST,
            [0, 0] => TURNS_FIRST,
            _ => TURNS,
        };
        Some(fill(self.pick(ways, day, club, 3), &f))
    }

    /// The other people of the game: the winning and the losing pitcher, and the best bat that
    /// the story did not name.
    fn others(&self, g: &Game, star: PlayerId) -> String {
        let mut out = Vec::new();
        let (w, l) = (g.winner, 1 - g.winner);
        if let Some(p) = g.decision(w, 'W').filter(|p| p.player_id != star) {
            out.push(format!(
                "{} {}, and got the win.",
                self.man(p.player_id),
                pitched(p)
            ));
        }
        if let Some(b) = g.bat(w).filter(|b| b.player_id != star && b.h > 0) {
            out.push(format!(
                "{} {} for the {}.",
                self.man(b.player_id),
                batted(b),
                self.nick(g.clubs()[w])
            ));
        }
        if let Some(p) = g.decision(l, 'L').filter(|p| p.player_id != star) {
            out.push(format!("{} took the loss.", self.man(p.player_id)));
        }
        if let Some(b) = g
            .bat(l)
            .filter(|b| b.h > 1 || b.hr > 0)
            .filter(|b| b.player_id != star)
        {
            out.push(format!(
                "The best of the {} was {}, who {}.",
                self.nick(g.clubs()[l]),
                self.man(b.player_id),
                batted(b)
            ));
        }
        out.join(" ")
    }

    /// Where the club stands in its division that day.
    pub fn place(&self, day: u16, c: TeamId) -> Option<String> {
        let t = self.season.table(day);
        let me = &self.season.teams[c as usize];
        let (w, l) = (t.won[c as usize] as i32, t.lost[c as usize] as i32);
        if w + l < 5 {
            return None;
        }
        // Twice the games ahead of a level record.
        let level = |o: TeamId| t.won[o as usize] as i32 - t.lost[o as usize] as i32;
        let mine = level(c);
        let mut rivals: Vec<(i32, TeamId)> = self
            .season
            .teams
            .iter()
            .filter(|o| o.id != c && (o.league, o.division) == (me.league, me.division))
            .map(|o| (level(o.id), o.id))
            .collect();
        rivals.sort_by_key(|x| (std::cmp::Reverse(x.0), x.1));
        let best = rivals.first()?;
        let better = rivals.iter().filter(|r| r.0 > mine).count();
        let gap = |n: i32| match (n / 2, n % 2) {
            (0, _) => "half a game".to_string(),
            (1, 0) => "one game".into(),
            (n, 0) => format!("{} games", number(n)),
            (n, _) => format!("{} and a half games", number(n)),
        };
        let where_ = if mine > best.0 {
            format!(
                "first in the {}, {} ahead of the {}",
                self.division(c),
                gap(mine - best.0),
                self.nick(best.1)
            )
        } else if mine == best.0 {
            format!(
                "level with the {} at the top of the {}",
                self.nick(best.1),
                self.division(c)
            )
        } else {
            let place = nth(better as u32 + 1);
            format!(
                "{place} in the {}, {} behind the {}",
                self.division(c),
                gap(best.0 - mine),
                self.nick(best.1)
            )
        };
        Some(format!("The {} are {w} and {l}, {where_}.", self.nick(c)))
    }

    /// The curse that the club took into Season 1 and has not lost since: the event.
    fn curse(&self, c: TeamId) -> Option<EventId> {
        let h = self.past?;
        let won = |s: &crate::offseason::SeasonSummary| {
            s.season < self.season.number && s.champion == Some(c)
        };
        if self.league.history.iter().any(won) {
            return None;
        }
        let i = h.events.iter().rposition(|e| {
            e.k == super::super::Kind::Curse && e.clubs.first() == Some(&(c as u8))
        })?;
        let broken = h
            .events
            .iter()
            .any(|e| e.k == super::super::Kind::CurseBroken && e.why == Some(i as EventId));
        (!broken).then_some(i as EventId)
    }

    /// The year of the club's last title before this season.
    fn last_title(&self, c: TeamId) -> Option<i32> {
        let seasons = self.league.history.iter();
        let since = seasons
            .filter(|s| s.season < self.season.number && s.champion == Some(c))
            .map(|s| year(s.season))
            .max();
        since.or_else(|| Some((*self.past?.titles(c as u8).last()?).into()))
    }

    /// What the made-up century, or the seasons since, have to do with the club's news.
    fn echo(&self, s: &Story) -> Option<String> {
        use Kind::*;
        let h = self.past?;
        let (now, nick) = (year(self.season.number), self.nick(s.a));
        if let Some(i) = self.curse(s.a) {
            let e = &h.events[i as usize];
            let (name, age) = (capital(&e.s[0]), now - i32::from(e.y));
            match s.kind {
                Champion => {
                    return Some(format!(
                        "{name} is over. It held for {age} years, and people in {} are leaving flowers for it. {}",
                        self.city(s.a),
                        tell::line(h, i)
                    ));
                }
                SeriesWon | Playoff | Clinch => {
                    return Some(format!(
                        "Nobody in the clubhouse will say it, so we will. {name} is {age} years old this year, and it has never cared how well the {nick} were playing."
                    ));
                }
                Lost | LoseStreak
                    if s.kind == LoseStreak
                        || self.chance(&[3, s.star.into()]).is_multiple_of(3) =>
                {
                    return Some(format!(
                        "You do not have to believe in {}. It only asks that you look at the score. {}",
                        e.s[0],
                        tell::line(h, i)
                    ));
                }
                _ => {}
            }
        }
        if !matches!(s.kind, Champion | SeriesWon | Clinch) {
            return None;
        }
        match (self.last_title(s.a), s.kind) {
            (Some(y), Champion) if now - y == 1 => {
                Some(format!("It is the second title in a row for the {nick}."))
            }
            (Some(y), Champion) => Some(format!(
                "The last time was {}, {} years ago.",
                self.dated(y),
                number(now - y)
            )),
            (None, Champion) => Some(format!("The {nick} had never won it before. Not once.")),
            (Some(y), _) if now - y >= 10 => Some(format!(
                "They have not won it all since {}. That is {} years, and in {} they can tell you the days as well.",
                self.dated(y),
                number(now - y),
                self.city(s.a)
            )),
            (None, _) => Some(format!(
                "The {nick} have never won it all. They would rather that you did not bring it up."
            )),
            _ => None,
        }
    }

    /// A year, with its page if it is in the made-up century.
    fn dated(&self, y: i32) -> String {
        if y <= LAST_YEAR.into() {
            tell::year(y as u16)
        } else {
            y.to_string()
        }
    }

    /// Something from the years before Season 1 about the man of the story.
    pub fn memory(&self, id: PlayerId, k: usize) -> Option<(EventId, String)> {
        let h = self.past?;
        let p = self.before(id)?;
        let mut all: Vec<EventId> = (0..h.events.len() as EventId)
            .filter(|i| {
                let e = &h.events[*i as usize];
                // Not the days when half the league was there.
                e.who.contains(&p) && e.who.len() < 4
            })
            .collect();
        all.sort_by_key(|i| (std::cmp::Reverse(pages::weight(h, *i)), *i));
        all.truncate(3);
        let i = *all.get(k % all.len().max(1))?;
        Some((i, tell::line(h, i)))
    }

    /// The hero's own story: what he did before Season 1, or his famous father.
    fn past_of_star(&self, day: u16, s: &Story, club: Option<TeamId>) -> Option<String> {
        let h = self.past?;
        let p = &h.people[self.before(s.star)? as usize];
        let k = self.chance(&[4, s.star.into(), day.into()]);
        let elder = p
            .kin
            .iter()
            .find(|x| matches!(x.1, Kin::Father | Kin::Grandfather));
        if let Some((elder, kin)) = elder.filter(|_| k.is_multiple_of(2)) {
            let what = if *kin == Kin::Father {
                "son"
            } else {
                "grandson"
            };
            return Some(format!(
                "{} is the {what} of {}. He says that people have mentioned it.",
                self.family(s.star),
                tell::person(h, *elder)
            ));
        }
        let (i, line) = self.memory(s.star, k / 7)?;
        let mut f = Facts::new();
        f.insert("a.l", self.family(s.star));
        f.insert("py", tell::year(h.events[i as usize].y));
        f.insert("pline", line);
        Some(fill(self.pick(PASTS, day, club, 4), &f))
    }

    /// What a man says about it, and how.
    pub fn said(&self, id: PlayerId, talk: Talk, pitcher: bool, k: usize) -> String {
        let voice = self.voice(id);
        let mut words = quote(talk, voice, pitcher, k).to_string();
        if words.ends_with('.') {
            words.pop();
            words.push(',');
        }
        format!(
            "“{words}” {}.",
            said(voice, self.chance(&[12, k as u64])).replace("{}", &self.man(id))
        )
    }

    /// The final scores of the day, the game of the story first.
    fn scores(&self, games: &[Game], first: Option<usize>) -> Vec<String> {
        let mut order: Vec<usize> = (0..games.len()).collect();
        order.sort_by_key(|i| Some(*i) != first);
        let one = |g: &Game| {
            let ((w, l), clubs) = (g.runs(), g.clubs());
            let extra = match g.book.innings {
                ..=9 => String::new(),
                n => format!(" ({n} innings)"),
            };
            format!(
                "{} {w}, {} {l}{extra}",
                self.nick(clubs[g.winner]),
                self.nick(clubs[1 - g.winner])
            )
        };
        order.into_iter().map(|i| one(&games[i])).collect()
    }

    /// A story in one sentence or two, for the side of the page.
    fn brief(&self, games: &[Game], s: &Story) -> String {
        if s.kind == Kind::Trade {
            let offer = &self.season.trades[s.at].offer;
            return format!(
                "The {} sent {} to the {} for {}.",
                self.club(s.a),
                self.goods(offer.a, &offer.a_gives, &offer.a_picks),
                self.club(s.b),
                self.goods(offer.b, &offer.b_gives, &offer.b_picks)
            );
        }
        let g = &games[s.at];
        let ((w, l), clubs) = (g.runs(), g.clubs());
        let mut out = format!(
            "The {} beat the {}, {w} to {l}.",
            self.club(clubs[g.winner]),
            self.club(clubs[1 - g.winner])
        );
        // A game that one play decided is told by that play.
        let close = matches!(s.kind, Kind::WalkOff | Kind::Marathon);
        let last = g.decider().filter(|(x, _)| close && x.by == s.star);
        match (last, self.line(g, s.star)) {
            (Some((x, _)), _) => {
                let half = if g.walk_off().is_some() {
                    "bottom of the "
                } else {
                    ""
                };
                let (man, inning) = (self.man(s.star), nth(x.inning.into()));
                out += &format!(" {man} {} in the {half}{inning}.", did(x));
            }
            (_, Some(line)) => out += &format!(" {} {line}.", self.man(s.star)),
            _ => {}
        }
        out
    }

    /// A front page of the made-up century from the same day of the year.
    fn on_this_day(&self, day: u16) -> Option<(String, String)> {
        let h = self.past?;
        let today = date(day);
        let mut old: Vec<_> = press::issues(h)
            .into_iter()
            .filter(|(i, loser)| !loser && tell::date(&h.events[*i as usize]) == today)
            .collect();
        // One of the three biggest; another season can print another one.
        old.sort_by_key(|(i, _)| (std::cmp::Reverse(pages::weight(h, *i)), *i));
        old.truncate(3);
        let k = self.chance(&[5, day.into()]) + self.season.number as usize;
        let (i, _) = *old.get(k % old.len().max(1))?;
        let y = h.events[i as usize].y;
        let ago = year(self.season.number) - i32::from(y);
        Some((
            match ago {
                1 => "One Year Ago Today".into(),
                n => format!("{n} Years Ago Today"),
            },
            format!(
                "From our files for {y}, under [[papere{i}|“{}”]]: {}",
                press::headline(h, i, false),
                tell::line(h, i)
            ),
        ))
    }

    // ---- The page ----

    /// The headline of a story: on top of the page (0), or of the first or second one beside it.
    pub fn headline(
        &self,
        day: u16,
        games: &[Game],
        s: &Story,
        club: Option<TeamId>,
        place: u16,
    ) -> String {
        let f = self.facts(day, games, s);
        let Copy { heads, .. } = copy(s.kind);
        let head = plain(&fill(self.pick(heads, day + place, club, 0), &f));
        if s.kind == Kind::Champion {
            head.to_uppercase()
        } else {
            head
        }
    }

    pub fn paper(
        &self,
        day: u16,
        games: &[Game],
        stories: &[Story],
        s: &Story,
        club: Option<TeamId>,
    ) -> Paper {
        use Kind::*;
        let at = club.unwrap_or(s.a);
        let f = self.facts(day, games, s);
        let c = copy(s.kind);
        let game = (s.kind != Trade).then(|| &games[s.at]);
        let k = self.chance(&[6, self.season.number as u64, day.into(), at.into()]);
        let head = self.headline(day, games, s, club, 0);
        let mut body = vec![fill(self.pick(c.leads, day, club, 1), &f)];
        if let Some(g) = game {
            if s.kind != WalkOff {
                body.extend(self.turning(day, g, club));
            }
            body.push(self.others(g, s.star));
        }
        body.push(self.said(
            s.star,
            c.talk,
            game.is_some_and(|g| g.pitched(s.star)),
            s.star as usize + day as usize,
        ));
        let echo = self.echo(s);
        if echo.is_none() && s.kind != Lost && (s.kind == Trade || k.is_multiple_of(2)) {
            body.extend(self.past_of_star(day, s, club));
        }
        body.extend(echo);
        if game.is_none_or(|g| !g.row.playoff) && s.kind != Clinch {
            body.extend(self.place(day, at));
        }
        body.push(fill(self.pick(c.ends, day, club, 2), &f));
        // The best of the other news, each from a game of its own.
        let mut side = Vec::new();
        let mut told = BTreeSet::from([(s.kind == Trade, s.at)]);
        for o in stories.iter().filter(|o| !matches!(o.kind, Lost | Opening)) {
            if side.len() < 2 && told.insert((o.kind == Trade, o.at)) {
                side.push((
                    self.headline(day, games, o, club, side.len() as u16 + 1),
                    self.brief(games, o),
                ));
            }
        }
        side.extend(self.on_this_day(day));
        let (by, she) = self.writer(at);
        Paper {
            name: self.paper_name(at),
            date: format!("{}, {}", date(day), year(self.season.number)),
            price: "$4.00".into(),
            weather: self.weather(day, game.or(games.first()), k),
            deck: self.deck(c.decks, day, club, &head, &f),
            head,
            by,
            body: self.named_once(body),
            scores: self.scores(games, game.map(|_| s.at)),
            side,
            ad: words::ADS[3][k % words::ADS[3].len()].into(),
            letter: words::LETTERS[k / 64 % words::LETTERS.len()]
                .replace("{them}", if she { "her" } else { "him" }),
        }
    }

    /// The line under the headline. It does not give the score again, and one run batted in is
    /// nothing to print in big letters.
    fn deck(
        &self,
        decks: &[&str],
        day: u16,
        club: Option<TeamId>,
        head: &str,
        f: &Facts,
    ) -> String {
        let fact = |key: &str| f.get(key).map_or("", |x| x.as_str());
        let told = ["s", "t"]
            .into_iter()
            .any(|k| f.contains_key(k) && head.contains(fact(k)));
        let few = matches!(fact("rbi"), "0" | "1");
        let good = |d: &&str| {
            let score = ["{s}", "{t}", "{resh}"].iter().any(|k| d.contains(k));
            !(told && score || few && d.contains("{rbi}"))
        };
        let fit: Vec<&str> = decks.iter().copied().filter(good).collect();
        let from = if fit.is_empty() { decks } else { &fit };
        plain(&fill(self.pick(from, day, club, 0), f))
    }

    /// The weather that the game was played in.
    fn weather(&self, day: u16, g: Option<&Game>, k: usize) -> String {
        match g.and_then(|g| g.book.weather) {
            Some(w) if w.rain => format!("{}°. Rain.", w.temp_f),
            Some(w) if w.wind_mph >= 12 => format!("{}°. Windy; hold your hat.", w.temp_f),
            Some(w) if w.temp_f >= 85 => format!("{}°. Hot; ice extra.", w.temp_f),
            Some(w) if w.temp_f < 55 => format!("{}°. Bring a blanket.", w.temp_f),
            Some(w) => format!("{}°. Fair.", w.temp_f),
            None => press::weather(4 + super::month_of(day), k).into(),
        }
    }

    /// A story gives a full name, with its link, only once. After that a man goes by his family
    /// name and a club by its nickname.
    pub fn named_once(&self, body: Vec<String>) -> Vec<String> {
        let mut seen: BTreeSet<String> = BTreeSet::new();
        let mut families: BTreeMap<String, String> = BTreeMap::new();
        let is_person = |link: &str| {
            link.strip_prefix('p')
                .is_some_and(|n| n.parse::<u32>().is_ok())
        };
        let mut name = |link: &str, words: &str| {
            if link.starts_with("card") || is_person(link) {
                let family = words.rsplit(' ').next().unwrap_or(words);
                families.entry(family.into()).or_insert(link.into());
            }
            if seen.insert(link.to_string()) {
                return format!("[[{link}|{words}]]");
            }
            if let Some(id) = link.strip_prefix("card").and_then(|n| n.parse().ok()) {
                let family = self.family(id);
                // Two men of one name keep their given names.
                return if families.get(&family).is_some_and(|l| l != link) {
                    words.to_string()
                } else {
                    family
                };
            }
            let club = link.strip_prefix('c').and_then(|n| n.parse().ok());
            club.filter(|c| words == format!("{} {}", self.city(*c), self.nick(*c)))
                .map_or(words.to_string(), |c| self.nick(c).to_string())
        };
        let mut one = |text: &String| {
            let mut out = String::new();
            for piece in text.split("[[") {
                match piece.split_once("]]") {
                    Some((link, after)) => {
                        let (link, words) = link.split_once('|').unwrap_or((link, link));
                        out += &name(link, words);
                        out += after;
                    }
                    None => out += piece,
                }
            }
            out
        };
        body.iter()
            .filter(|t| !t.is_empty())
            .map(&mut one)
            .collect()
    }

    // ---- The winter ----

    /// The prizes of the season, without the Gold Gloves: the best players first.
    fn prizes(&self) -> impl Iterator<Item = &Award> {
        let kinds = [AwardKind::Mvp, AwardKind::Pitcher, AwardKind::Rookie].into_iter();
        kinds.flat_map(move |kind| {
            let all = self.league.awards.iter();
            all.filter(move |a| a.season == self.season.number && a.kind == kind)
        })
    }

    /// Who gives an interview in the winter edition: the best players of both leagues, and the
    /// men who go into the Hall of Fame.
    pub fn guests(&self) -> Vec<Guest> {
        let mut out: Vec<Guest> = Vec::new();
        for a in self.prizes() {
            // One man can win two of them. He talks once.
            if !out.iter().any(|g| g.player() == a.player) {
                out.push(Guest::Winner(*a));
            }
        }
        let hall = self
            .league
            .hall
            .iter()
            .filter(|h| h.inducted == self.season.number);
        out.extend(hall.map(|h| Guest::Hall(h.player, h.seasons)));
        out
    }

    pub fn season_line(&self, id: PlayerId) -> Option<&SeasonLine> {
        let lines = self.league.career.get(&id)?;
        lines.iter().find(|l| l.season == self.season.number)
    }
}

/// Somebody with a reason to talk in the winter.
#[derive(Clone, Copy, Debug)]
pub(super) enum Guest {
    Winner(Award),
    /// He goes into the Hall of Fame after this many seasons.
    Hall(PlayerId, u32),
}

impl Guest {
    pub fn player(&self) -> PlayerId {
        match self {
            Guest::Winner(a) => a.player,
            Guest::Hall(id, _) => *id,
        }
    }
}

/// A season in words: the numbers of a man's line.
pub(super) fn season_in_words(l: &SeasonLine) -> String {
    if l.pit.outs > l.bat.pa {
        format!(
            "{}, {}, {} and {:.2} runs allowed for each nine innings",
            count(l.pit.w, "win"),
            count(l.pit.l, "loss"),
            count(l.pit.k, "strikeout"),
            l.pit.ra9()
        )
    } else {
        format!(
            "a .{:03} average, {} and {}",
            (l.bat.avg() * 1000.0).round() as i32,
            count(l.bat.hr, "home run"),
            batted_in(l.bat.rbi)
        )
    }
}

/// The winter edition: the awards and the Hall of Fame.
pub(super) fn winter(d: &Desk) -> Option<super::Page> {
    if !d.season.closed {
        return None;
    }
    let n = d.season.number;
    let guests = d.guests();
    let two = d.season.teams.iter().any(|t| t.league > 0);
    let of = |a: &Award| {
        if two {
            format!(" of the {}", LEAGUE_NAMES[a.league as usize % 2])
        } else {
            String::new()
        }
    };
    let club = |c: TeamId| ((c as usize) < d.season.teams.len()).then(|| d.club(c));
    let best: Vec<&Award> = guests
        .iter()
        .filter_map(|g| match g {
            Guest::Winner(a) if a.kind == AwardKind::Mvp => Some(a),
            _ => None,
        })
        .collect();
    let champion = d.league.history.iter().find(|h| h.season == n)?.champion;
    let mut body = Vec::new();
    if let Some(c) = champion {
        body.push(format!("Snow on the infield, coffee on the stove, and the {} are still champions. It is the time of the year for prizes and for arguments about prizes.", d.club(c)));
    }
    // Each prize is news, also when one man takes two of them. His numbers come once.
    let mut told = BTreeSet::new();
    for a in d.prizes() {
        let numbers = d.season_line(a.player).filter(|_| told.insert(a.player));
        let numbers = numbers.map_or(String::new(), |l| {
            format!(" He had {}.", season_in_words(l))
        });
        let from = club(a.team).map_or(String::new(), |c| format!(" of the {c}"));
        let (man, prize) = (d.man(a.player), a.kind.name());
        body.push(format!("{man}{from} is the {prize}{}.{numbers}", of(a)));
    }
    if let Some(a) = best.first() {
        body.push(d.said(a.player, Talk::Prize, false, a.player as usize + n as usize));
    }
    let gloves: Vec<String> = d
        .league
        .awards
        .iter()
        .filter(|a| a.season == n && a.kind == AwardKind::GoldGlove)
        .map(|a| format!("{}: {}", a.title(), d.league.name_of(a.player)))
        .collect();
    let mut side = Vec::new();
    for g in &guests {
        if let Guest::Hall(id, seasons) = g {
            side.push((
                format!("The Hall of Fame Calls {}", d.family(*id)),
                format!("{} has put his bat bag in the attic after {} here, and his plaque will be on the wall by spring.", d.man(*id), count(*seasons, "season")),
            ));
        }
    }
    let at = champion.unwrap_or(0);
    let k = d.chance(&[7, n as u64]);
    let head = match &best[..] {
        [a, b, ..] => format!(
            "{} and {} Are the Best of the Year",
            d.family(a.player),
            d.family(b.player)
        ),
        [a] => format!("{} Is the Best of the Year", d.family(a.player)),
        [] => "The Prizes of the Year".into(),
    };
    let (by, she) = d.writer(at);
    let paper = Paper {
        name: d.paper_name(at),
        date: format!("December {}, {}", 3 + k % 20, year(n)),
        price: "$4.00".into(),
        weather: press::weather(12, k).into(),
        head,
        deck: format!("Season {n} Hands Out Its Prizes"),
        by,
        body: d.named_once(body),
        scores: gloves,
        side,
        ad: words::ADS[3][k % words::ADS[3].len()].into(),
        letter: words::LETTERS[k / 64 % words::LETTERS.len()]
            .replace("{them}", if she { "her" } else { "him" }),
    };
    let mut near = Vec::new();
    for (i, g) in guests.iter().enumerate() {
        near.push((
            format!("guest{n}-{i}"),
            format!("Interview: {}", d.league.name_of(g.player())),
        ));
    }
    if let Some(m) = d.season.rows.last().map(|r| super::month_of(r.day)) {
        near.push((format!("news{n}-{m}"), format!("The news of Season {n}")));
    }
    Some(super::Page {
        key: format!("winter{n}"),
        kicker: format!("Season {n}"),
        title: paper.name.clone(),
        player: None,
        blocks: vec![
            Block::Paper {
                paper: Box::new(paper),
            },
            Block::Row { items: near },
        ],
    })
}

/// Put the facts into the braces. A sentence begins with a capital.
pub(super) fn fill(template: &str, facts: &Facts) -> String {
    let mut out = String::with_capacity(template.len() * 2);
    let mut rest = template;
    while let Some((before, after)) = rest.split_once('{') {
        out.push_str(before);
        let Some((word, tail)) = after.split_once('}') else {
            break;
        };
        let start = out.is_empty() || [". ", "? ", "! ", ": "].iter().any(|e| out.ends_with(e));
        match facts.get(word) {
            Some(text) if start => out.push_str(&capital(text)),
            Some(text) => out.push_str(text),
            // The tests look for a brace that is left.
            None => out.push_str(&format!("{{{word}}}")),
        }
        rest = tail;
    }
    out + rest
}

/// "Two-Thirds of an Inning", for a headline.
fn title_case(text: &str) -> String {
    let word = |w: &str| match w {
        "a" | "an" | "and" | "of" => w.to_string(),
        _ => w.split('-').map(capital).collect::<Vec<_>>().join("-"),
    };
    capital(&text.split(' ').map(word).collect::<Vec<_>>().join(" "))
}

/// "no hits", "one hit", "three hits".
pub(super) fn count(n: u32, what: &str) -> String {
    let s = match n {
        1 => "",
        _ if what.ends_with('s') => "es",
        _ => "s",
    };
    format!("{} {what}{s}", number(n as i32))
}

fn batted_in(n: u32) -> String {
    format!("{} batted in", count(n, "run"))
}

/// "ninth", "12th".
pub(super) fn nth(n: u32) -> String {
    const SMALL: [&str; 10] = [
        "first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth", "ninth",
        "tenth",
    ];
    if let Some(s) = SMALL.get((n as usize).wrapping_sub(1)) {
        return s.to_string();
    }
    let end = match (n % 100, n % 10) {
        (11..=13, _) => "th",
        (_, 1) => "st",
        (_, 2) => "nd",
        (_, 3) => "rd",
        _ => "th",
    };
    format!("{n}{end}")
}

/// What a man did to bring in a run: "hit a two-run home run".
pub(super) fn did(s: &Score) -> String {
    let runs = count(s.runs, "run");
    match s.how {
        How::Hit(4) => {
            let what = match s.runs {
                1 => "a home run",
                2 => "a two-run home run",
                3 => "a three-run home run",
                _ => "a grand slam",
            };
            let how = s.mph.filter(|v| *v >= 100);
            let hard = how.map_or(String::new(), |v| {
                format!(" that left the bat at {v} miles an hour")
            });
            format!("hit {what}{hard}")
        }
        How::Hit(3) => format!("tripled and brought in {runs}"),
        How::Hit(2) => format!("doubled and brought in {runs}"),
        How::Hit(_) => format!("singled and brought in {runs}"),
        How::Walk => "walked with the bases loaded".into(),
        How::HitByPitch => "was hit by a pitch with the bases loaded".into(),
        How::Fly => "hit a sacrifice fly".into(),
        How::InPlay => format!("put the ball in play and {runs} scored"),
        How::Alone => "ran home without waiting for a hit".into(),
    }
}

fn pitched(p: &PitcherLine) -> String {
    let k = match p.k {
        0 => String::new(),
        1 => ", with one strikeout".into(),
        n => format!(", with {} strikeouts", number(n as i32)),
    };
    let gave = match (p.r, p.h) {
        (0, 0) => "allowed no hits".to_string(),
        (r, h) => format!("allowed {} on {}", count(r, "run"), count(h, "hit")),
    };
    format!("pitched {} and {gave}{k}", innings(p))
}

fn batted(b: &BatterLine) -> String {
    let mut with = Vec::new();
    for (n, one, what) in [
        (b.hr, "a home run", "home run"),
        (b.triples, "a triple", "triple"),
        (b.doubles, "a double", "double"),
    ] {
        match n {
            0 => {}
            1 => with.push(one.to_string()),
            n => with.push(count(n, what)),
        }
    }
    if b.rbi > 0 {
        with.push(batted_in(b.rbi));
    }
    if b.bb > 1 || (b.bb == 1 && with.is_empty()) {
        with.push(count(b.bb, "walk"));
    }
    if with.is_empty() && b.runs > 0 {
        with.push(format!("{} scored", count(b.runs, "run")));
    }
    let base = format!("went {} for {}", b.h, b.ab);
    if with.is_empty() {
        base
    } else {
        format!("{base} with {}", list(&with))
    }
}
