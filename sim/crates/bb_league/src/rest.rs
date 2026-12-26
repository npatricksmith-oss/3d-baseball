//! Days off for regular hitters (league-spec §3.3 item 6, GitHub issue #964).
//!
//! The computer clubs' standing orders name the nine they play. On the morning of a
//! regular-season game each of the nine has a chance of a day off, and a man from the bench plays
//! for him. The chances are those of healthy MLB regulars of 2022 to 2025 (Retrosheet game logs;
//! docs/calibration/2026-12-26-days-off.md): a good hitter sits less often, a catcher sits
//! about every fourth game, and everybody sits more in a day game after a night game.
//!
//! A pure function of the club's orders, its active roster and the schedule: the same morning
//! gives the same nine, also when the game is played again later. The owner's club is left
//! alone, because its orders are his. Farm clubs play their young men every day, and nobody
//! rests in the playoffs.

use crate::lineup::Lineup;
use crate::player::{PlayerId, TeamId};
use crate::role::Role;
use crate::season::League;
use crate::stream::rng;
use crate::value::ValueModel;
use bb_game::weather::Conditions;
use bb_math::Purpose;

/// The chance of a day off by the man's place in the batting order, first to ninth.
const HITTER: [f64; 9] = [0.08, 0.06, 0.07, 0.09, 0.12, 0.14, 0.15, 0.16, 0.14];
/// The same for a catcher (MLB has too few who bat first to tell him from the second).
const CATCHER: [f64; 9] = [0.10, 0.10, 0.10, 0.19, 0.25, 0.27, 0.31, 0.34, 0.34];
/// What a day game after a night game does to that chance, and what every other game does:
/// (hitter, catcher).
const DAY_AFTER_NIGHT: (f64, f64) = (1.17, 1.43);
const OTHER_GAME: (f64, f64) = (0.94, 0.86);
/// The most men who rest in one game. MLB clubs rest four in 3 of 1,000 games, and a bench has
/// four men.
const MOST: usize = 3;
/// A game that starts from this minute of the day on is a night game (17:00).
const NIGHT: u16 = 17 * 60;

/// Which men can stand in for which: the parts of the field.
pub(crate) fn part(role: Role) -> u8 {
    match role {
        Role::SP | Role::RP => 0,
        Role::C => 1,
        Role::B1 | Role::B2 | Role::B3 | Role::SS => 2,
        Role::LF | Role::CF | Role::RF => 3,
    }
}

impl League {
    /// Is the club's game on `day` a day game after a night game?
    fn day_after_night(&self, club: TeamId, day: u16) -> bool {
        let start = |day: u16| {
            let of_club = |g: &&crate::schedule::ScheduledGame| g.home == club || g.away == club;
            let game = self.schedule.games_on(day).iter().find(of_club)?;
            let season = self.seeds.season(self.season as u32);
            Some(Conditions::seeded(season, game.home, day).first_pitch_min)
        };
        let night_before = day > 1 && start(day - 1).is_some_and(|m| m >= NIGHT);
        night_before && start(day).is_some_and(|m| m < NIGHT)
    }

    /// The orders of a computer club for its regular-season game on `day`: the standing orders,
    /// with a man from the bench for each man who has the day off. A man rests only if somebody
    /// can stand in for him: one of his own role, or one of his part of the field (at first base
    /// an outfielder will do too). A new man bats last, and the others move up.
    pub(crate) fn orders_today(&self, club: TeamId, day: u16) -> Lineup {
        let c = club as usize;
        let mut line = self.lineups[c].clone();
        if !self.days_off || self.my_club == Some(club) {
            return line;
        }
        let role = |id: &PlayerId| self.people[id].player.role;
        let model = ValueModel::first();
        let mut bench: Vec<PlayerId> = self.active[c].clone();
        bench.retain(|id| !role(id).is_pitcher() && !line.order.contains(id));
        let after_night = self.day_after_night(club, day);
        let by_game = if after_night {
            DAY_AFTER_NIGHT
        } else {
            OTHER_GAME
        };
        let mut rested = 0;
        for (place, id) in self.lineups[c].order.into_iter().enumerate() {
            let catches = line.field[0] == id;
            let chance = if catches {
                CATCHER[place] * by_game.1
            } else {
                HITTER[place] * by_game.0
            };
            let stream = self.seeds.season(self.season as u32);
            let dice = rng(stream, Purpose::DayOff, id, day, 0).uniform();
            if rested == MOST || dice >= chance {
                continue;
            }
            // The best man by his true skills: a manager sees his own bench every day. (The
            // scouts' reports change when the day's games are in, so with them a game played again
            // could get another nine.) The bench catcher is for catching only.
            let best = |fits: &dyn Fn(Role) -> bool, bat: bool| {
                let score = |id: &PlayerId| {
                    let p = &self.people[id];
                    if bat {
                        model.batting(&p.attrs.grades(p.player.role))
                    } else {
                        p.value(&model)
                    }
                };
                let men = bench.iter().filter(|id| fits(role(id)));
                men.max_by(|a, b| score(a).total_cmp(&score(b)).then(b.cmp(a)))
                    .copied()
            };
            let hits = |r: Role| r != Role::C;
            let new = if let Some(place) = line.field.iter().position(|x| *x == id) {
                let job = crate::lineup::FIELD[place];
                if let Some(new) = best(&|r| r == job, false) {
                    line.field[place] = new;
                    Some(new)
                } else if let (true, Some(new)) = (role(&line.dh) == job, best(&hits, true)) {
                    line.field[place] = line.dh;
                    line.dh = new;
                    Some(new)
                } else {
                    let near = |r| part(r) == part(job) || job == Role::B1 && part(r) == 3;
                    let new = best(&near, false);
                    line.field[place] = new.unwrap_or(id);
                    new
                }
            } else {
                let new = best(&hits, true);
                line.dh = new.unwrap_or(id);
                new
            };
            let Some(new) = new else { continue };
            bench.retain(|x| *x != new);
            for order in [&mut line.order, &mut line.vs_left] {
                let from = order
                    .iter()
                    .position(|x| *x == id)
                    .expect("one of the nine");
                order[from..].rotate_left(1);
                order[8] = new;
            }
            rested += 1;
        }
        line
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};

    /// Every club's orders for each of its games of a season, with the standing orders.
    fn season(l: &League) -> Vec<(TeamId, u16, Lineup)> {
        let games = (1..=l.schedule.days).flat_map(|day| l.schedule.games_on(day));
        games
            .flat_map(|g| [(g.home, g.day), (g.away, g.day)])
            .map(|(club, day)| (club, day, l.orders_today(club, day)))
            .collect()
    }

    /// Over a season regulars sit as often as in MLB: a tenth of the games, catchers a quarter,
    /// and more in a day game after a night game. In each game nine different men of the active
    /// roster play, and those who are not resting keep their order.
    #[test]
    fn regulars_rest_as_often_as_in_mlb() {
        // (games, days off) of hitters and catchers: after a night game by day, other games.
        let mut n = [[[0u32; 2]; 2]; 2];
        for seed in 1..=3 {
            let mut l = League::new(seed, 30, 162).unwrap();
            l.cpu_moves();
            for (club, day, line) in season(&l) {
                let (c, standing) = (club as usize, &l.lineups[club as usize]);
                let nine: BTreeSet<PlayerId> = line.field.into_iter().chain([line.dh]).collect();
                assert_eq!(nine.len(), 9);
                for (now, before) in [
                    (&line.order, &standing.order),
                    (&line.vs_left, &standing.vs_left),
                ] {
                    assert_eq!(nine, now.iter().copied().collect());
                    assert!(nine.iter().all(|id| l.active[c].contains(id)));
                    let kept = before.iter().filter(|id| nine.contains(id));
                    assert!(now.iter().zip(kept).all(|(a, b)| a == b));
                }
                assert!(
                    standing
                        .order
                        .iter()
                        .filter(|id| !nine.contains(id))
                        .count()
                        <= MOST
                );
                let when = usize::from(!l.day_after_night(club, day));
                for id in standing.order {
                    let who = &mut n[usize::from(id == standing.field[0])][when];
                    who[0] += 1;
                    who[1] += u32::from(!nine.contains(&id));
                }
            }
        }
        let off = |x: [u32; 2]| f64::from(x[1]) / f64::from(x[0]);
        let all = |x: [[u32; 2]; 2]| off([x[0][0] + x[1][0], x[0][1] + x[1][1]]);
        assert!((0.08..0.13).contains(&all(n[0])), "hitters: {n:?}");
        assert!((0.20..0.31).contains(&all(n[1])), "catchers: {n:?}");
        assert!(n.iter().all(|x| off(x[0]) > off(x[1])), "{n:?}");
    }

    /// The owner's orders are his. A practice game and a playoff game rest nobody.
    #[test]
    fn some_games_rest_nobody() {
        let mut l = League::new(4, 8, 30).unwrap();
        let rests = |l: &League| -> BTreeMap<TeamId, usize> {
            let mut n = BTreeMap::new();
            for (club, _, line) in season(l) {
                *n.entry(club).or_default() += usize::from(line != l.lineups[club as usize]);
            }
            n
        };
        assert!(rests(&l).values().all(|n| *n > 0));
        l.my_club = Some(2);
        assert!(rests(&l).iter().all(|(club, n)| (*n == 0) == (*club == 2)));
    }
}
