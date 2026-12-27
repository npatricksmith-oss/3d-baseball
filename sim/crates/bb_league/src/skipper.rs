//! The men who manage the clubs (league-spec §7.3 item 5): each has a name, an age, a style and a
//! record, and a club can let him go.
//!
//! **When.** In the winter, before the next season's lineups. The chance ([`leaves`]) depends on
//! the season he had and on how long he has been there. It is fitted to the big leagues from
//! 1998 to 2018, where 23% of the clubs began the next season with another manager: 40% after a
//! season below .450, 3% after one at .600 or better, and 6% after a manager's first season
//! (docs/calibration/2026-12-26-manager-changes.md). It counts every reason, so some managers of
//! good clubs go too.
//!
//! **Who comes.** Mostly the free manager with the best record, else a new man of any style.
//!
//! **The owner's club** ([`League::my_club`]) never changes its manager by itself.

use crate::chronicle::{History, Job, LAST_YEAR};
use crate::codec::intern;
use crate::offseason::SeasonSummary;
use crate::player::{Enc, TeamId};
use crate::season::League;
use crate::stream::{index, rng, weighted};
use bb_game::roster::NAME_POOLS;
use bb_game::style::Style;
use bb_math::Purpose;
use std::collections::BTreeSet;

/// A manager. His id is his place in [`Skippers::men`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Skipper {
    pub given: &'static str,
    pub family: &'static str,
    /// The season in which he is 0 years old.
    pub born: i32,
    pub style: Style,
    /// `None`: he has no club.
    pub club: Option<TeamId>,
    /// His first season with his club. With no club: the last season before he left one.
    pub since: i32,
    /// His regular seasons so far, without the one that is being played.
    pub wins: u32,
    pub losses: u32,
    /// He has left the game, and no club can hire him.
    pub retired: bool,
}

impl Skipper {
    pub fn name(&self) -> String {
        format!("{} {}", self.given, self.family)
    }

    pub fn age(&self, season: i32) -> i32 {
        season - self.born
    }

    pub fn is_free(&self) -> bool {
        self.club.is_none() && !self.retired
    }

    /// How good he looks to a club: his share of wins, pulled to one half as if he had another
    /// full season of that.
    fn standing(&self) -> f64 {
        (f64::from(self.wins) + 81.0) / (f64::from(self.wins + self.losses) + 162.0)
    }
}

/// A club that got another manager.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Change {
    /// The new man's first season, and the club's wins and losses in it when he came.
    pub season: i32,
    pub club: TeamId,
    pub wins: u32,
    pub losses: u32,
    pub old: u32,
    pub new: u32,
    /// The club's owner is a person, and he chose.
    pub chosen: bool,
}

/// Every manager the league has had, and every change.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Skippers {
    pub men: Vec<Skipper>,
    pub changes: Vec<Change>,
}

/// The facets of the stream `ManagerStyle`; 0 is the clubs' first styles ([`crate::gm::managers`]).
const PERSON: u16 = 1;
const LEAVES: u16 = 2;
const HIRES: u16 = 3;

/// The managers of the big leagues are 44 to 63 years old (10% and 90%), with a median of 53, and
/// a man's first season as one is at 41 to 55, with a median of 48 (1998 to 2018).
const AGES: (f64, f64) = (53.0, 7.0);
const NEW_AGES: (f64, f64) = (48.0, 5.5);

/// Of the managers who replaced another one, 68% had managed in the big leagues before.
const HAS_MANAGED: f64 = 0.68;
/// A man who leaves a club at this age does not look for another \[E\], and nobody waits for a
/// club longer than this many seasons: 93% of those who came back did so within five.
const LAST_AGE: i32 = 68;
const WAITS: i32 = 5;

/// The chance that a manager does not come back for the next season, from the club's share of
/// wins and his seasons with it, this one included.
pub fn leaves(wins: u32, losses: u32, seasons: i32) -> f64 {
    let games = f64::from(wins + losses);
    if games == 0.0 {
        return 0.0;
    }
    // In a short season a bad record says less.
    let share = f64::from(wins) / games - 0.5;
    let share = 0.5 + share * (games / 162.0).min(1.0).sqrt();
    let band = [0.45, 0.5, 0.55, 0.6]
        .iter()
        .filter(|x| share >= **x)
        .count();
    let chances = match seasons {
        ..=1 => [0.10, 0.07, 0.04, 0.0, 0.0],
        2 => [0.31, 0.21, 0.16, 0.10, 0.0],
        _ => [0.57, 0.33, 0.15, 0.15, 0.05],
    };
    chances[band]
}

impl Skippers {
    /// The first managers of a league: one for each club, of the given styles.
    pub fn new(stream: u64, styles: &[Style], season: i32) -> Self {
        let mut all = Self::default();
        for (club, style) in styles.iter().enumerate() {
            let id = all.newcomer(stream, season, AGES);
            let man = &mut all.men[id as usize];
            (man.style, man.club) = (*style, Some(club as TeamId));
        }
        all
    }

    /// The managers of a save from before they had names: the same men for all the seasons
    /// `played`, up to `season`.
    pub fn so_far(stream: u64, styles: &[Style], season: i32, played: &[SeasonSummary]) -> Self {
        let first = played.first().map_or(season, |s| s.season);
        let mut all = Self::new(stream, styles, first);
        for (club, man) in all.men.iter_mut().enumerate() {
            for r in played.iter().filter_map(|s| s.records.get(club)) {
                man.wins += r.w;
                man.losses += r.l;
            }
        }
        all
    }

    /// The managers of the last year before Season 1 stay: the clubs' men take their names and
    /// ages. Only at the start of a league.
    pub fn follow(&mut self, history: &History) {
        for man in &mut self.men {
            let club = man.club.and_then(|c| u8::try_from(c).ok());
            let before = club.and_then(|c| history.holder(Job::Manager, c, LAST_YEAR));
            let Some(before) = before.map(|id| &history.people[id as usize]) else {
                continue;
            };
            if let (Ok(given), Ok(family)) = (intern(&before.given), intern(&before.family)) {
                (man.given, man.family) = (given, family);
                man.born = i32::from(before.born) - i32::from(LAST_YEAR);
            }
        }
    }

    /// A man who has not managed before joins the list, with no club yet. Returns his id.
    fn newcomer(&mut self, stream: u64, season: i32, (age, spread): (f64, f64)) -> u32 {
        let id = self.men.len() as u32;
        let taken: BTreeSet<_> = self.men.iter().map(|m| (m.given, m.family)).collect();
        let mut r = rng(stream, Purpose::ManagerStyle, id, PERSON, 0);
        let age = (age + spread * r.truncated_normal(2.0)).round() as i32;
        let style = Style::ALL[index(&mut r, Style::ALL.len())];
        let from = &NAME_POOLS[weighted(&mut r, &NAME_POOLS.map(|p| p.weight))];
        let mut name = || {
            let given = from.given[index(&mut r, from.given.len())];
            (given, from.family[index(&mut r, from.family.len())])
        };
        // Two men of one name would be hard to tell apart; after many tries it does not matter.
        let mut full = name();
        for _ in 0..500 {
            if !taken.contains(&full) {
                break;
            }
            full = name();
        }
        self.men.push(Skipper {
            given: full.0,
            family: full.1,
            born: season - age,
            style,
            club: None,
            since: season,
            wins: 0,
            losses: 0,
            retired: false,
        });
        id
    }

    /// The id of a club's manager.
    pub fn of(&self, club: TeamId) -> Option<u32> {
        let at = self.men.iter().position(|m| m.club == Some(club));
        at.map(|i| i as u32)
    }

    /// The free manager with the best record whom `fits` accepts; of equals, the one who has
    /// waited longest in the list.
    fn best_free(&self, fits: impl Fn(u32, &Skipper) -> bool) -> Option<u32> {
        let free = self.men.iter().enumerate();
        free.map(|(id, m)| (id as u32, m))
            .filter(|(id, m)| m.is_free() && fits(*id, m))
            .max_by(|a, b| {
                a.1.standing()
                    .total_cmp(&b.1.standing())
                    .then(b.0.cmp(&a.0))
            })
            .map(|(id, _)| id)
    }

    /// Of a club's `[wins, losses]` in `season`, those since its manager came.
    fn his(&self, club: TeamId, season: i32, [wins, losses]: [u32; 2]) -> [u32; 2] {
        let mut changes = self.changes.iter().rev();
        let came = changes.find(|c| c.club == club && c.season == season);
        let [w, l] = came.map_or([0, 0], |c| [c.wins, c.losses]);
        [wins.saturating_sub(w), losses.saturating_sub(l)]
    }

    pub fn encode(&self, e: &mut Enc) {
        for m in &self.men {
            e.str(m.given);
            e.str(m.family);
            e.i32(m.born);
            e.u8(m.style as u8);
            e.u16(m.club.unwrap_or(TeamId::MAX));
            e.i32(m.since);
            e.u32(m.wins);
            e.u32(m.losses);
            e.u8(m.retired as u8);
        }
        for c in &self.changes {
            e.i32(c.season);
            e.u16(c.club);
            for x in [c.wins, c.losses, c.old, c.new, u32::from(c.chosen)] {
                e.u32(x);
            }
        }
    }
}

/// Whom a person wants as his manager.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wanted {
    /// The free manager with this id.
    Man(u32),
    /// The best free manager of this style, or a new man when there is none.
    Style(Style),
}

impl League {
    fn club_record(&self, club: TeamId) -> [u32; 2] {
        let r = &self.records[club as usize];
        [r.w, r.l]
    }

    /// A manager's wins and losses, with those of the season that is being played.
    pub fn manager_record(&self, id: u32) -> [u32; 2] {
        let m = &self.skippers.men[id as usize];
        let now = m.club.map_or([0, 0], |c| {
            self.skippers.his(c, self.season, self.club_record(c))
        });
        [m.wins + now[0], m.losses + now[1]]
    }

    /// A club's manager gets his games of this season on his record, once: at its end, or when he
    /// leaves the club. Returns his id.
    fn book(&mut self, club: TeamId) -> Option<u32> {
        let id = self.skippers.of(club)?;
        let [wins, losses] = self.manager_record(id);
        let man = &mut self.skippers.men[id as usize];
        (man.wins, man.losses) = (wins, losses);
        Some(id)
    }

    fn let_go(&mut self, id: u32) {
        let season = self.season;
        let man = &mut self.skippers.men[id as usize];
        (man.club, man.since) = (None, season);
        man.retired = man.age(season) >= LAST_AGE;
    }

    fn take_on(&mut self, club: TeamId, id: u32, since: i32) {
        let man = &mut self.skippers.men[id as usize];
        (man.club, man.since) = (Some(club), since);
        if let Some(style) = self.managers.get_mut(club as usize) {
            *style = man.style;
        }
    }

    /// Give a club the manager that its owner wants. False when that man is not free, or the
    /// league has no such club.
    pub fn hire_manager(&mut self, club: TeamId, wanted: Wanted) -> bool {
        let men = &self.skippers.men;
        let new = match wanted {
            Wanted::Man(id) if men.get(id as usize).is_some_and(Skipper::is_free) => Some(id),
            Wanted::Man(_) => return false,
            Wanted::Style(style) => self.skippers.best_free(|_, m| m.style == style),
        };
        let Some(old) = self.book(club) else {
            return false;
        };
        self.let_go(old);
        let new = new.unwrap_or_else(|| {
            let stream = self.seeds.stream();
            let id = self.skippers.newcomer(stream, self.season, NEW_AGES);
            if let Wanted::Style(style) = wanted {
                self.skippers.men[id as usize].style = style;
            }
            id
        });
        let [wins, losses] = self.club_record(club);
        self.skippers.changes.push(Change {
            season: self.season,
            club,
            wins,
            losses,
            old,
            new,
            chosen: true,
        });
        self.take_on(club, new, self.season + i32::from(self.season_over()));
        true
    }

    /// The winter after `self.season`: the season goes on every manager's record, some clubs let
    /// theirs go, and each of those finds another.
    pub(crate) fn change_managers(&mut self) {
        let (season, stream) = (self.season, self.seeds.stream());
        let draw = |club: TeamId, facet| {
            rng(
                stream,
                Purpose::ManagerStyle,
                club.into(),
                facet,
                season as u32,
            )
            .uniform()
        };
        let mut open = Vec::new();
        for club in 0..self.clubs.len() as TeamId {
            let Some(id) = self.book(club) else {
                continue;
            };
            let seasons = season - self.skippers.men[id as usize].since + 1;
            let [w, l] = self.club_record(club);
            let goes = seasons > 0 && draw(club, LEAVES) < leaves(w, l, seasons);
            if goes && self.my_club != Some(club) {
                open.push((club, id));
            }
        }
        for man in &mut self.skippers.men {
            if man.is_free() && (season - man.since >= WAITS || man.age(season) >= LAST_AGE) {
                man.retired = true;
            }
        }
        for (_, id) in &open {
            self.let_go(*id);
        }
        for (club, old) in open {
            let known = (draw(club, HIRES) < HAS_MANAGED)
                .then(|| self.skippers.best_free(|id, _| id != old))
                .flatten();
            let new = known.unwrap_or_else(|| self.skippers.newcomer(stream, season, NEW_AGES));
            self.skippers.changes.push(Change {
                season: season + 1,
                club,
                wins: 0,
                losses: 0,
                old,
                new,
                chosen: false,
            });
            self.take_on(club, new, season + 1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::season::ClubRecord;

    /// A league of thirty clubs with records only: nobody plays.
    fn thirty(seed: u64) -> League {
        let mut l = League::new(seed, 2, 3).unwrap();
        l.clubs = vec![Vec::new(); 30];
        l.managers = crate::gm::managers(l.seeds.stream(), 30);
        l.skippers = Skippers::new(l.seeds.stream(), &l.managers, l.season);
        l.records = vec![ClubRecord::default(); 30];
        l
    }

    fn set(l: &mut League, club: usize, w: u32, l_: u32) {
        (l.records[club].w, l.records[club].l) = (w, l_);
    }

    fn whole(l: &League) {
        for club in 0..30 {
            let has = l.skippers.men.iter().filter(|m| m.club == Some(club));
            let styles: Vec<_> = has.map(|m| m.style).collect();
            assert_eq!(styles, [l.managers[club as usize]], "club {club}");
        }
        assert!(
            l.skippers
                .men
                .iter()
                .all(|m| !m.retired || m.club.is_none())
        );
    }

    /// Over many winters the clubs change managers about as often as big-league clubs, more
    /// after bad seasons, and every club always has one man, of the style that it plays.
    #[test]
    fn clubs_change_managers_as_often_as_in_the_big_leagues() {
        let mut l = thirty(6);
        let mut strength = [0.5_f64; 30];
        let mut r = rng(1, Purpose::ManagerStyle, 0, 99, 0);
        let (mut of, mut gone) = ([0; 5], [0; 5]);
        let (mut known, mut most) = (0, 0);
        for winter in 0..200 {
            for (club, x) in strength.iter_mut().enumerate() {
                *x = 0.5 + 0.7 * (*x - 0.5) + 0.04 * r.truncated_normal(2.5);
                let w = (162.0 * (*x + 0.039 * r.truncated_normal(2.5))).round() as u32;
                set(&mut l, club, w, 162 - w);
            }
            let (men, before) = (l.skippers.men.len(), l.skippers.changes.len());
            l.change_managers();
            l.season += 1;
            whole(&l);
            let changes = &l.skippers.changes[before..];
            assert!(changes.iter().all(|c| c.old != c.new && !c.chosen));
            most = most.max(l.skippers.men.iter().filter(|m| m.is_free()).count());
            if winter < 10 {
                continue; // The first managers all start together.
            }
            known += changes.iter().filter(|c| (c.new as usize) < men).count();
            for (club, record) in l.records.iter().enumerate() {
                let share = f64::from(record.w) / 162.0;
                let band = (((share - 0.4) / 0.05).max(0.0) as usize).min(4);
                of[band] += 1;
                gone[band] += usize::from(changes.iter().any(|c| c.club as usize == club));
            }
        }
        let share = |a: usize, b: usize| a as f64 / b as f64;
        let all = share(gone.iter().sum(), of.iter().sum());
        let bands: Vec<f64> = (0..5).map(|i| share(gone[i], of[i])).collect();
        let known = share(known, gone.iter().sum());
        println!("all {all:.3}, by record {bands:.3?} of {of:?}, known {known:.3}, free {most}");
        assert!((0.18..0.28).contains(&all), "{all}");
        assert!(
            bands[0] > 2.0 * bands[2] && bands[4] < bands[2],
            "{bands:?}"
        );
        assert!((0.55..0.8).contains(&known), "{known}");
        assert!(most < 40, "{most} men wait for a club");
        let mut names: Vec<_> = l.skippers.men.iter().map(Skipper::name).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), l.skippers.men.len(), "no two of one name");
    }

    /// A person's club keeps its manager whatever happens, and he gets every season on his record.
    #[test]
    fn a_persons_club_never_changes_its_manager_by_itself() {
        let mut l = thirty(6);
        l.my_club = Some(3);
        let mine = l.skippers.of(3);
        for _ in 0..30 {
            (0..30).for_each(|c| set(&mut l, c, 40, 122));
            l.change_managers();
            l.season += 1;
        }
        assert_eq!(l.skippers.of(3), mine);
        let man = &l.skippers.men[mine.unwrap() as usize];
        assert_eq!((man.wins, man.losses), (30 * 40, 30 * 122));
        assert!(l.skippers.changes.len() > 150, "the others do");
    }

    /// The games of a season go to the man who managed them, each once.
    #[test]
    fn a_season_is_shared_by_the_men_who_managed_it() {
        let mut l = thirty(6);
        l.my_club = Some(0);
        let total = |l: &League| {
            let men = 0..l.skippers.men.len() as u32;
            men.map(|id| l.manager_record(id))
                .fold([0, 0], |a, b| [a[0] + b[0], a[1] + b[1]])
        };
        let first = l.skippers.of(0).unwrap();
        set(&mut l, 0, 10, 20);
        let style = Style::ALL
            .into_iter()
            .find(|s| *s != l.managers[0])
            .unwrap();
        assert!(l.hire_manager(0, Wanted::Style(style)));
        let second = l.skippers.of(0).unwrap();
        assert_eq!((l.managers[0], second), (style, 30), "nobody was free");
        set(&mut l, 0, 15, 22);
        assert_eq!(
            [first, second].map(|id| l.manager_record(id)),
            [[10, 20], [5, 2]]
        );
        // The first man is free, and can come back; nobody can take a man who has a club.
        assert!(!l.hire_manager(0, Wanted::Man(second)));
        assert!(!l.hire_manager(0, Wanted::Man(1)));
        assert!(!l.hire_manager(0, Wanted::Man(99)));
        assert!(l.hire_manager(0, Wanted::Man(first)));
        set(&mut l, 0, 100, 62);
        assert_eq!(
            [first, second].map(|id| l.manager_record(id)),
            [[95, 60], [5, 2]]
        );
        assert_eq!(total(&l), [100, 62]);
        l.change_managers();
        l.season += 1;
        l.records = vec![ClubRecord::default(); 30];
        assert_eq!(l.skippers.of(0), Some(first));
        assert_eq!(total(&l), [100, 62]);
        whole(&l);
    }

    /// Before a game is played nobody has to go, and a short season says less than a long one.
    #[test]
    fn the_chance_to_go_follows_the_record_and_the_years() {
        assert_eq!(leaves(0, 0, 5), 0.0);
        assert!(leaves(60, 102, 4) > leaves(78, 84, 4));
        assert!(leaves(78, 84, 4) > leaves(100, 62, 4));
        assert!(leaves(60, 102, 4) > leaves(60, 102, 1));
        assert!(leaves(2, 4, 4) < leaves(54, 108, 4));
    }

    /// The history's last managers are Season 1's, with the same clubs, names and ages.
    #[test]
    fn the_managers_of_the_history_stay() {
        let history = History::generate(9);
        let mut l = thirty(6);
        l.skippers.follow(&history);
        for club in 0..30 {
            let man = &l.skippers.men[l.skippers.of(club).unwrap() as usize];
            let holder = history.holder(Job::Manager, club as u8, LAST_YEAR).unwrap();
            let was = &history.people[holder as usize];
            assert_eq!((man.given, man.family), (&was.given[..], &was.family[..]));
            assert_eq!(man.age(0), i32::from(LAST_YEAR - was.born));
        }
    }
}
