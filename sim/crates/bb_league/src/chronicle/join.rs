//! Which of the league's own players are the last players of the history.
//!
//! A history has only made-up people. Those who still play in its last year are `open`: a league
//! gives each of them the name, the age and the home of one of its own players, who then has a
//! past with stories in it. The stored history stays as it was, so another league can use it
//! with other players. What this league chose is the [`Cast`], stored beside it.

use super::*;
use crate::nationality::{Nationality, nationality};
use crate::player::PlayerId;
use crate::season::League;
use std::collections::BTreeSet;

/// One of the league's players in the place of one of the history's.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Part {
    pub person: PersonId,
    pub player: PlayerId,
    /// The club that chose him in the draft before Season 1, when the league is that new.
    pub club: Option<u8>,
    pub given: String,
    pub family: String,
    pub born: u16,
    pub home: String,
    pub origin: u8,
    /// A great player of the past with his family name, who could be his father or grandfather.
    pub elder: Option<(PersonId, Kin)>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Cast {
    pub parts: Vec<Part>,
}

/// How many players of a league may have a famous father or grandfather.
const ELDERS: usize = 8;

impl History {
    /// Choose the league's players for the open places. The choice sees only what everybody in
    /// the league knows (the public scouting view), so a player's past gives nothing away.
    pub fn cast(&self, league: &League) -> Result<Cast, HistoryError> {
        let same = league.teams.len() == CLUBS
            && league.teams.iter().enumerate().all(|(i, t)| {
                self.club_name(i as u8, LAST_YEAR) == (t.city.as_str(), t.nickname.as_str())
            });
        if !same {
            return Err(HistoryError::WrongLeague);
        }
        let (lens, model) = (league.lens(), crate::value::ValueModel::first());
        // The players who were old enough before Season 1, the best first.
        let mut men: Vec<(f64, PlayerId)> = league
            .people
            .iter()
            .filter(|(_, p)| p.player.class_season <= 0)
            .map(|(id, _)| (lens.view(crate::scout::PUBLIC, *id).value(&model), *id))
            .collect();
        men.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        let mut open: Vec<(i32, PersonId)> = (0..self.people.len() as PersonId)
            .filter(|i| self.can_be_cast(*i))
            .map(|i| {
                (
                    self.people[i as usize]
                        .lines
                        .iter()
                        .rev()
                        .take(3)
                        .map(|l| l.3 as i32)
                        .sum(),
                    i,
                )
            })
            .collect();
        open.sort_by_key(|x| (std::cmp::Reverse(x.0), x.1));
        let mut out = Cast::default();
        let mut used = BTreeSet::new();
        let mut elders = 0;
        for (rank, (_, person)) in open.iter().enumerate() {
            let p = &self.people[*person as usize];
            let Some(first) = p.first() else { continue };
            let best = men
                .iter()
                .enumerate()
                .filter(|(_, (_, id))| !used.contains(id))
                .filter_map(|(at, (_, id))| {
                    let q = &league.people[id].player;
                    let born = LAST_YEAR as i32 - q.age(0);
                    // He cannot have played before his class, or as a boy.
                    let could = Some(q.role.index() as u8) == p.role
                        && LAST_YEAR as i32 + q.class_season <= first as i32
                        && first as i32 - born >= 19;
                    let apart = (born - p.born as i32).abs() as f64
                        + (at as f64 * open.len() as f64 / men.len() as f64 - rank as f64).abs()
                            / 25.0;
                    could.then_some((apart, *id, born as u16))
                })
                .filter(|x| x.0 < 12.0)
                .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            let Some((_, id, born)) = best else { continue };
            used.insert(id);
            let q = &league.people[&id].player;
            let elder = (elders < ELDERS)
                .then(|| self.elder(q.family, q.origin as u8, born))
                .flatten();
            elders += usize::from(elder.is_some());
            out.parts.push(Part {
                person: *person,
                player: id,
                club: (league.season <= 1)
                    .then(|| {
                        league
                            .clubs
                            .iter()
                            .position(|c| c.contains(&id))
                            .map(|c| c as u8)
                    })
                    .flatten(),
                given: q.given.to_string(),
                family: q.family.to_string(),
                born,
                home: town(nationality(league.seeds.stream(), id, q.origin), id),
                origin: q.origin as u8,
                elder,
            });
        }
        Ok(out)
    }

    /// Still playing at the end, and nobody else's story holds his name.
    fn can_be_cast(&self, id: PersonId) -> bool {
        let p = &self.people[id as usize];
        p.open
            && p.kin.is_empty()
            && !self.events.iter().any(|e| {
                e.why.is_some() && e.who.contains(&id) && e.s.iter().any(|s| s.contains(&p.family))
            })
            && !self
                .events
                .iter()
                .any(|e| e.k == Kind::Curse && e.who.contains(&id))
    }

    fn elder(&self, family: &str, origin: u8, born: u16) -> Option<(PersonId, Kin)> {
        (0..self.people.len() as PersonId)
            .filter(|i| {
                let p = &self.people[*i as usize];
                p.family == family && p.origin == origin && !p.open && p.score() > 120
            })
            .filter_map(|i| match born.checked_sub(self.people[i as usize].born)? {
                22..=38 => Some((i, Kin::Father)),
                46..=70 => Some((i, Kin::Grandfather)),
                _ => None,
            })
            .max_by_key(|(i, _)| self.people[*i as usize].score())
    }

    /// The history as this league tells it. Those who got no part gave up the game that winter.
    pub fn with(mut self, cast: &Cast) -> Result<History, HistoryError> {
        for part in &cast.parts {
            let fits = self.people.get(part.person as usize).is_some_and(|p| {
                p.open && p.living.is_none() && p.first().is_some_and(|f| part.born < f)
            }) && part.club.is_none_or(|c| (c as usize) < CLUBS)
                && part
                    .elder
                    .is_none_or(|(e, _)| (e as usize) < self.people.len());
            if !fits {
                return Err(HistoryError::Unreadable);
            }
            let p = &mut self.people[part.person as usize];
            p.given.clone_from(&part.given);
            p.family.clone_from(&part.family);
            p.born = part.born;
            p.home.clone_from(&part.home);
            p.origin = part.origin;
            p.living = Some((part.player, part.club));
            if let Some((elder, kin)) = part.elder {
                p.kin.push((elder, kin));
                let back = if kin == Kin::Father {
                    Kin::Son
                } else {
                    Kin::Grandson
                };
                self.people[elder as usize].kin.push((part.person, back));
            }
        }
        for p in &mut self.people {
            p.open &= p.living.is_some();
        }
        Ok(self)
    }
}

/// A town in a player's own country.
pub(super) fn town(from: Nationality, id: PlayerId) -> String {
    let country = from.name();
    let canada = |t: &str| words::PROVINCES.iter().any(|p| t.ends_with(p));
    let list: Vec<String> = match from {
        Nationality::UnitedStates => words::TOWNS
            .iter()
            .filter(|t| !canada(t))
            .map(|t| t.to_string())
            .collect(),
        Nationality::Canada => words::TOWNS
            .iter()
            .filter(|t| canada(t))
            .map(|t| t.to_string())
            .collect(),
        Nationality::Australia => words::TOWNS_AUSTRALIA
            .iter()
            .map(|t| format!("{t}, {country}"))
            .collect(),
        Nationality::Japan => words::TOWNS_JAPAN.iter().map(|t| t.to_string()).collect(),
        Nationality::SouthKorea => words::TOWNS_KOREA.iter().map(|t| t.to_string()).collect(),
        _ => words::TOWNS_SPANISH
            .iter()
            .filter(|t| t.0 == country)
            .map(|t| format!("{}, {}", t.1, t.0))
            .collect(),
    };
    list.get(id as usize * 7 % list.len().max(1))
        .cloned()
        .unwrap_or_else(|| country.to_string())
}
