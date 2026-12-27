//! Moves between the active roster and the farm (league-spec §3.1 item 3), and the computer
//! clubs' daily job of making them (§7.3 item 2).
//!
//! Each morning of the regular season a general manager looks at every farm player he may call
//! up and every active player he could send down for him. Two reasons make a move:
//!
//! 1. **The staff has a hole.** A trade can leave a club with four starters, one catcher or a
//!    short bullpen, or nobody on the bench who can play for a regular infielder or outfielder
//!    on his day off ([`crate::rest`]). He fills it with the best man for it.
//! 2. **A farm player is clearly better.** He compares what the club puts on the field with and
//!    without the move: the nine of the automatic lineup, the rotation, the bullpen, and the
//!    bench for a share. The club must gain [`GmConfig::call_up_gain`]. A prospect must bring
//!    more, or he stays down, where he plays every day and grows.
//!
//! He sees his players only as his scouts and their big-league results show them (§7.2, §8), so
//! he can be wrong, and he changes his mind as they play. The rosters stand in the playoffs.

use crate::gm::{GmConfig, Personality};
use crate::lineup::{
    ACTIVE, ACTIVE_PITCHERS, FIELD, GROWING_AGE, Jobs, ROTATION, Rated, Seen, auto_jobs,
};
use crate::player::{PlayerId, TeamId};
use crate::rest::part;
use crate::role::Role;
use crate::scout::Lens;
use crate::season::League;
use crate::value::ValueModel;

/// One player came up from the farm in the place of one who went down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Move {
    /// The first league day that it counts for.
    pub day: u16,
    pub club: TeamId,
    pub up: PlayerId,
    pub down: PlayerId,
}

impl Move {
    pub fn encode(&self, e: &mut crate::player::Enc) {
        e.u16(self.day);
        e.u16(self.club);
        e.u32(self.up);
        e.u32(self.down);
    }
}

/// A player of the club as its general manager sees him.
#[derive(Clone, Copy)]
pub(crate) struct Man {
    /// What the automatic lineup goes by: his grades alone.
    pub(crate) rated: Rated,
    /// What his grades are worth at each place in the field.
    at: [f64; 8],
    age: i32,
    /// What his big-league results add to his Value.
    results: f64,
}

impl Man {
    pub(crate) fn id(&self) -> PlayerId {
        self.rated.id
    }

    pub(crate) fn pitches(&self) -> bool {
        self.rated.role.is_pitcher()
    }

    pub(crate) fn value(&self) -> f64 {
        self.rated.value + self.results
    }
}

/// The club's players as `lens` shows them to its general manager.
pub(crate) fn men(lens: &Lens, club: TeamId, players: &[PlayerId], model: &ValueModel) -> Vec<Man> {
    let man = |id: &PlayerId| {
        let view = lens.view(club, *id);
        let p = view.player;
        let seen = Seen {
            id: *id,
            role: p.role,
            bats: p.bats,
            grades: &view.grades,
            pitches: p.arsenal.len(),
            number: p.wants_number(),
        };
        Man {
            rated: Rated::new(&seen, model),
            at: FIELD.map(|role| model.value(role, &view.grades, p.arsenal.len())),
            age: p.age(lens.season()),
            results: model.stat_adjust(&view),
        }
    };
    players.iter().map(man).collect()
}

/// What 26 players are to their club.
pub(crate) struct Side {
    /// How much is missing: 3 for each job with nobody for it, and 1 for each part of the field
    /// without a spare man. So a second catcher comes before both spare men.
    pub(crate) holes: usize,
    /// What the players do in their jobs, in Value runs a season.
    pub(crate) worth: f64,
    jobs: Jobs,
}

/// `None`: these players cannot field a side.
pub(crate) fn side(men: &[Man], model: &ValueModel, cfg: &GmConfig) -> Option<Side> {
    let rated: Vec<Rated> = men.iter().map(|m| m.rated).collect();
    let jobs = auto_jobs(&rated)?;
    let count = |role: Role| men.iter().filter(|m| m.rated.role == role).count();
    let pitchers = men.iter().filter(|m| m.pitches()).count();
    let nine = |id: PlayerId| jobs.dh == id || jobs.field.contains(&id);
    let spare = |like: Role| {
        let bench = men.iter().filter(|m| !nine(m.id()));
        bench.map(|m| part(m.rated.role)).any(|p| p == part(like))
    };
    // Five starters, two catchers, and seven or eight relievers.
    let jobs_open = ROTATION.saturating_sub(count(Role::SP))
        + 2usize.saturating_sub(count(Role::C))
        + (ACTIVE_PITCHERS - 1).saturating_sub(pitchers)
        + pitchers.saturating_sub(ACTIVE_PITCHERS);
    let spares_missing = usize::from(!spare(Role::SS)) + usize::from(!spare(Role::CF));
    let holes = 3 * jobs_open + spares_missing;
    let worth = |m: &Man| {
        let id = m.id();
        if id == jobs.dh {
            m.rated.bat + m.results
        } else if let Some(place) = jobs.field.iter().position(|x| *x == id) {
            m.at[place] + m.results
        } else if jobs.rotation.contains(&id) {
            m.value()
        } else if m.rated.role == Role::SP {
            // A starter who relieves is worth what a reliever's innings are.
            model.reliever_scale * m.value() + model.role_adjust[Role::RP.index()]
        } else if m.pitches() {
            m.value()
        } else {
            cfg.bench_share * m.value()
        }
    };
    let worth = men.iter().map(worth).sum();
    Some(Side { holes, worth, jobs })
}

impl League {
    /// The moves the general manager of `club` makes this morning, in order: who comes up, and
    /// who goes down for him.
    fn wanted_moves(
        &self,
        club: TeamId,
        lens: &Lens,
        model: &ValueModel,
    ) -> Vec<(PlayerId, PlayerId)> {
        let (c, cfg) = (club as usize, &self.gm_cfg);
        let men = men(lens, club, &self.clubs[c], model);
        let next_day = self.next_day();
        let held = |id| self.return_day.get(&id).is_some_and(|d| *d > next_day);
        // Nobody goes down again on the morning he comes up.
        let mut today: Vec<PlayerId> = (self.moves.iter())
            .filter(|m| m.club == club && m.day == next_day)
            .map(|m| m.up)
            .collect();
        let youth = self.gms[c].personality == Personality::YouthBuilder;
        let (mut active, mut farm): (Vec<Man>, Vec<Man>) = men
            .into_iter()
            .partition(|m| self.active[c].contains(&m.id()));
        let mut made: Vec<(PlayerId, PlayerId)> = Vec::new();
        while let Some(now) = side(&active, model, cfg) {
            // The best move so far: the holes it leaves, and how good it is: the worth of the side
            // if it fills a hole, and how far it is over what it must bring if not.
            let mut best: Option<(usize, f64, usize, usize)> = None;
            for (u, up) in farm.iter().enumerate() {
                if held(up.id()) || made.iter().any(|m| m.1 == up.id()) {
                    continue;
                }
                for d in 0..active.len() {
                    let down = active[d];
                    // Pitchers for pitchers and hitters for hitters, but to fill a hole.
                    if today.contains(&down.id())
                        || now.holes == 0 && up.pitches() != down.pitches()
                    {
                        continue;
                    }
                    active[d] = *up;
                    let then = side(&active, model, cfg);
                    active[d] = down;
                    let Some(then) = then.filter(|s| s.holes <= now.holes) else {
                        continue;
                    };
                    let regular = then.jobs.field.contains(&up.id())
                        || then.jobs.dh == up.id()
                        || then.jobs.rotation.contains(&up.id());
                    // A man who still grows by playing comes up to play, or to fill a hole.
                    let need = if up.age <= GROWING_AGE && !regular {
                        f64::INFINITY
                    } else if up.age < cfg.prospect_age && !youth {
                        cfg.call_up_gain * cfg.prospect_gain
                    } else {
                        cfg.call_up_gain
                    };
                    let over = then.worth - now.worth - need;
                    let fills = then.holes < now.holes;
                    let good = if fills { then.worth } else { over };
                    let better = best.is_none_or(|b| (then.holes, -good) < (b.0, -b.1));
                    if (fills || over >= 0.0)
                        && better
                        && self.whole_after(club, &made, up.id(), down.id())
                    {
                        best = Some((then.holes, good, u, d));
                    }
                }
            }
            let Some((_, _, u, d)) = best else { break };
            made.push((farm[u].id(), active[d].id()));
            today.push(farm[u].id());
            std::mem::swap(&mut farm[u], &mut active[d]);
        }
        made
    }

    /// Do both levels of the club keep their shape after the moves `made` and this one?
    fn whole_after(
        &self,
        club: TeamId,
        made: &[(PlayerId, PlayerId)],
        up: PlayerId,
        down: PlayerId,
    ) -> bool {
        let active: Vec<PlayerId> = self.active[club as usize]
            .iter()
            .copied()
            .chain(made.iter().map(|m| m.0).chain([up]))
            .filter(|id| *id != down && made.iter().all(|m| m.1 != *id))
            .collect();
        active.len() == ACTIVE && self.levels_fit(club, &active)
    }

    /// The morning's roster moves of every club that the computer runs. Nathan's own club makes
    /// its own, unless he gave the job to his assistant.
    pub(crate) fn cpu_moves(&mut self) {
        let model = self.stat_model();
        let clubs = (0..self.clubs.len() as TeamId).filter(|t| {
            self.my_club != Some(*t) || self.offices.get(t).is_some_and(|o| o.auto_moves)
        });
        let wanted: Vec<_> = {
            let lens = self.lens();
            clubs
                .map(|t| (t, self.wanted_moves(t, &lens, &model)))
                .collect()
        };
        for (club, moves) in wanted {
            for (up, down) in moves {
                // The assistant keeps the orders that Nathan has set.
                let made = if self.my_club == Some(club) {
                    self.assistant_call_up(club, up, down)
                } else {
                    self.swap_levels(club, up, down)
                };
                debug_assert!(made.is_ok(), "{made:?}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::offseason::Office;

    /// The clubs' first morning in several leagues: each move is a legal one that the same
    /// general manager would not take back, and the owner's club is left alone.
    #[test]
    fn the_computer_clubs_call_up_better_players_and_keep_the_rules() {
        let mut made = 0;
        for seed in 1..=5 {
            let mut l = League::new(seed, 12, 12).unwrap();
            l.my_club = Some(3);
            let before = l.clone();
            l.cpu_moves();
            made += l.moves.len();
            assert_eq!(l.active[3], before.active[3], "seed {seed}");
            let model = l.stat_model();
            for t in 0..12 {
                let (c, now) = (t as usize, &l.active[t as usize]);
                assert_eq!(now.len(), ACTIVE);
                assert!(l.levels_whole(t));
                let line = &l.lineups[c];
                assert!(
                    line.order
                        .iter()
                        .chain(&line.rotation)
                        .all(|id| now.contains(id))
                );
                let of = |active: &[PlayerId]| {
                    side(&men(&l.lens(), t, active, &model), &model, &l.gm_cfg).unwrap()
                };
                let (was, is) = (of(&before.active[c]), of(now));
                assert!(is.holes <= was.holes, "seed {seed} club {t}");
                let moves: Vec<Move> = l.moves.iter().copied().filter(|m| m.club == t).collect();
                if is.holes == was.holes {
                    let least = l.gm_cfg.call_up_gain * moves.len() as f64;
                    assert!(is.worth >= was.worth + least - 1e-9, "seed {seed} club {t}");
                }
                for m in moves {
                    assert_eq!(m.day, 1);
                    assert!(before.farm_players(t).contains(&m.up) && now.contains(&m.up));
                    assert!(before.active[c].contains(&m.down) && !now.contains(&m.down));
                    assert_eq!(l.return_day.get(&m.down), Some(&11));
                }
            }
            // The job is done: nobody has a second thought on the same morning.
            let after = l.digest();
            l.cpu_moves();
            assert_eq!(l.digest(), after, "seed {seed}");
        }
        assert!(made > 0);
    }

    /// A trade can leave a club without a job's man. He is called up whatever he is worth.
    #[test]
    fn a_hole_is_filled_the_same_morning() {
        for seed in 1..=5 {
            let mut l = League::new(seed, 4, 12).unwrap();
            // Only a hole can make a move.
            l.gm_cfg.call_up_gain = f64::INFINITY;
            let kind = |l: &League, id: &PlayerId| l.people[id].player.role;
            let catchers = |l: &League| {
                l.active[0]
                    .iter()
                    .filter(|id| kind(l, id) == Role::C)
                    .count()
            };
            let down = *l.active[0]
                .iter()
                .find(|id| kind(&l, id) == Role::C)
                .unwrap();
            let farm = l.farm_players(0);
            let up = *farm
                .iter()
                .find(|id| !matches!(kind(&l, id), Role::C | Role::SP | Role::RP))
                .unwrap();
            let had = catchers(&l);
            l.swap_levels(0, up, down).unwrap();
            // Without the ten-day rule the same man may come back.
            l.return_day.clear();
            assert_eq!(catchers(&l), had - 1);
            l.cpu_moves();
            assert!(catchers(&l) >= had.min(2), "seed {seed}");
            // And the best one for it.
            let model = l.stat_model();
            let worth = |active: &[PlayerId]| {
                let men = men(&l.lens(), 0, active, &model);
                side(&men, &model, &l.gm_cfg).unwrap().worth
            };
            let filled = |m: &&Move| m.club == 0 && kind(&l, &m.up) == Role::C;
            if let Some(m) = l.moves[1..].iter().find(filled) {
                for other in farm.iter().filter(|id| kind(&l, id) == Role::C) {
                    let mut active = l.active[0].clone();
                    let place = active.iter().position(|id| *id == m.up).unwrap();
                    active[place] = *other;
                    let twice = *other != m.up && l.active[0].contains(other);
                    assert!(twice || worth(&active) <= worth(&l.active[0]) + 1e-9);
                }
            }
            assert!(l.levels_whole(0));
        }
    }

    /// The assistant does the owner's job only when he is told to, and he keeps the orders
    /// that the owner set.
    #[test]
    fn the_assistant_moves_players_only_when_told_to() {
        let mut l = (1..=20)
            .map(|seed| League::new(seed, 4, 12).unwrap())
            .find(|l| {
                let mut l = l.clone();
                l.cpu_moves();
                l.moves.iter().any(|m| m.club == 0)
            })
            .expect("a league whose first club makes a move");
        l.my_club = Some(0);
        let mut alone = l.clone();
        alone.cpu_moves();
        assert!(alone.moves.iter().all(|m| m.club != 0));
        let plan = Office {
            auto_moves: true,
            ..Default::default()
        };
        l.offices.insert(0, plan);
        // He left all to the computer: the lineup is made again.
        let mut auto = l.clone();
        auto.cpu_moves();
        assert!(auto.moves.iter().any(|m| m.club == 0));
        let made = auto.lineups[0].clone();
        assert!(auto.automatic_orders(0));
        assert_eq!(auto.lineups[0], made);
        // His own rotation stays, but for a man who went down.
        let mut own = l.clone();
        own.lineups[0].rotation.reverse();
        let set = own.lineups[0].clone();
        own.cpu_moves();
        let gone = |l: &League, id: &PlayerId| !l.active[0].contains(id);
        let now = &own.lineups[0];
        let kept = |(a, b): (&PlayerId, &PlayerId)| a == b || gone(&own, a);
        assert!(set.rotation.iter().zip(&now.rotation).all(kept));
        // So do his batting orders when they are all that he set.
        let mut own = l;
        own.lineups[0].order.reverse();
        own.lineups[0].vs_left.swap(0, 8);
        let set = own.lineups[0].clone();
        own.cpu_moves();
        let now = &own.lineups[0];
        assert_eq!(now.field, made.field);
        for (set, now) in [(set.order, now.order), (set.vs_left, now.vs_left)] {
            let kept = |(a, b): (&PlayerId, &PlayerId)| a == b || !now.contains(a);
            assert!(set.iter().zip(&now).all(kept));
            let nine: std::collections::BTreeSet<_> = now.iter().collect();
            assert_eq!(nine, made.field.iter().chain([&made.dh]).collect());
        }
    }
}
