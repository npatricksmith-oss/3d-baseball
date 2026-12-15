//! The startup history and the startup draft (league-spec §5.6, L16).
//!
//! The starting league is year 21 of a history nobody watched, built with the same career
//! code as every later season: 20 virtual draft classes are made, each class's best turn pro,
//! every pro ages once a year, the weakest leave. No game is played in that history, so every
//! player starts with blank career stats (D3). The survivors are shared out by an automatic
//! snake draft.

use crate::attr::Attrs;
use crate::develop::{DevConfig, develop, scheduled};
use crate::generate::{GenConfig, generate};
use crate::names::NameSet;
use crate::player::{Blueprint, Enc, Player, PlayerId};
use crate::role::{CLUB_SHAPE, ROLE_COUNT, Role};
use crate::stream::{Seeds, rng, shuffle};
use crate::value::ValueModel;
use bb_math::Purpose;
use std::collections::{BTreeMap, VecDeque};

/// A live player with his truth: identity, blueprint, and current true attributes.
#[derive(Clone, Debug, PartialEq)]
pub struct Person {
    pub player: Player,
    pub blueprint: Blueprint,
    pub attrs: Attrs,
}

impl Person {
    /// His Value on the truth (the view with the fog off).
    pub fn value(&self, model: &ValueModel) -> f64 {
        model.value(self.player.role, &self.attrs.grades(self.player.role), self.player.arsenal.len())
    }

    pub fn encode(&self, e: &mut Enc) {
        self.player.encode(e);
        self.blueprint.encode(e);
        self.attrs.encode(e);
    }
}

/// The sizes of the startup history [E] (league-spec §5.1, §5.6). All scale with the number
/// of clubs, so a small test league is built the same way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BootConfig {
    /// Virtual draft classes (about 20).
    pub classes: u32,
    /// Players made per class (about 270: 9 a club) and how many turn pro (150: 5 a club).
    pub class_size: u32,
    pub pros_per_class: u32,
    /// Contracts a club holds (46) and the size of the leftover free-agent pool (about 150).
    pub club_size: u32,
    pub pool_extra: u32,
    /// Assumed playing-time share of a pro outside the rostered ranks.
    pub low_share: f64,
    /// From this age a pro whose Value is below a typical farm player's retires (§5.4).
    pub retire_age: i32,
}

impl BootConfig {
    pub fn for_teams(teams: u16) -> Self {
        let t = teams as u32;
        Self { classes: 40, class_size: 9 * t, pros_per_class: 5 * t, club_size: 46, pool_extra: 5 * t, low_share: 0.6, retire_age: 35 }
    }
}

/// One club's startup roster entry: the player and the role slot he was drafted for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pick {
    pub player: PlayerId,
    pub slot: Role,
    /// Overall pick number, from 1.
    pub overall: u32,
}

/// The league at the start of its first season.
#[derive(Clone, Debug, PartialEq)]
pub struct Startup {
    pub first_season: i32,
    /// Every live player (rostered and free agent), by id.
    pub people: BTreeMap<PlayerId, Person>,
    /// The next unused PlayerId.
    pub next_player_id: PlayerId,
    /// The startup draft's first-round order (club indices).
    pub draft_order: Vec<u16>,
    /// Each club's 46, in pick order.
    pub clubs: Vec<Vec<Pick>>,
    /// The players no club took, best first: the first free-agent pool.
    pub free_agents: Vec<PlayerId>,
    /// How many pros left the game in each virtual year (the flow check of §5.1).
    pub left_by_year: Vec<u32>,
}

impl Startup {
    /// Canonical digest of the whole startup state.
    pub fn digest(&self) -> blake3::Hash {
        let mut e = Enc::new();
        e.i32(self.first_season);
        e.u32(self.next_player_id);
        for p in self.people.values() {
            p.encode(&mut e);
        }
        self.draft_order.iter().for_each(|t| e.u16(*t));
        for c in &self.clubs {
            for p in c {
                e.u32(p.player);
                e.u8(p.slot as u8);
                e.u32(p.overall);
            }
        }
        self.free_agents.iter().for_each(|p| e.u32(*p));
        blake3::hash(&e.0)
    }
}

/// (id, Value) of every player of each role, best first; an exact tie goes to the lower id.
fn ranked_by_role<'a>(people: impl Iterator<Item = &'a Person>, model: &ValueModel) -> Vec<Vec<(PlayerId, f64)>> {
    let mut by: Vec<Vec<(PlayerId, f64)>> = vec![Vec::new(); ROLE_COUNT];
    for p in people {
        by[p.player.role.index()].push((p.player.id, p.value(model)));
    }
    for v in &mut by {
        v.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    }
    by
}

/// `total` places shared among the roles in the club shape (largest remainders; a tie goes to
/// the earlier role).
pub fn role_quota(total: u32) -> [u32; ROLE_COUNT] {
    let whole: u32 = CLUB_SHAPE.iter().map(|x| *x as u32).sum();
    let mut q: [u32; ROLE_COUNT] = core::array::from_fn(|i| total * CLUB_SHAPE[i] as u32 / whole);
    let mut rest: Vec<(u32, usize)> = (0..ROLE_COUNT).map(|i| (total * CLUB_SHAPE[i] as u32 % whole, i)).collect();
    rest.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let short = total - q.iter().sum::<u32>();
    for (_, i) in rest.into_iter().take(short as usize) {
        q[i] += 1;
    }
    q
}

/// A typical farm player's place among the rostered players of his role: the middle of the
/// farm ranks (the active players are the first 26 of every 46).
pub(crate) fn typical_farm_rank(rostered: usize) -> usize {
    rostered * (26 + 46) / (2 * 46)
}

/// The Value of the last rostered player of each role: the replacement level. Value over it
/// compares a hitter with a pitcher (the first weights are not on one scale, and a young
/// hitter is further below his peak than a young pitcher).
pub fn replacement_levels<'a>(people: impl Iterator<Item = &'a Person>, teams: u16, model: &ValueModel) -> [f64; ROLE_COUNT] {
    let by = ranked_by_role(people, model);
    core::array::from_fn(|r| {
        let n = CLUB_SHAPE[r] as usize * teams as usize;
        by[r].get(n.saturating_sub(1)).or(by[r].last()).map_or(0.0, |x| x.1)
    })
}

/// Build the startup history (§5.6 items 1–3): the survivors at the start of `first_season`.
/// Returns the live players, the next PlayerId and the number who left in each virtual year.
///
/// Every "best by Value" of §5.6 is taken **within each role, in the club shape** [C]: the
/// pros of a class, the rostered ranks and the pool's size. A plain best-by-Value list fills
/// with pitchers, because a young hitter is further below his peak than a young pitcher and
/// the first Value weights do not put the two on one scale; the league needs 23 of each per
/// club (§3.1).
pub fn history(seeds: &Seeds, teams: u16, first_season: i32, cfg: &BootConfig, generator: &GenConfig, dev: &DevConfig, model: &ValueModel) -> (BTreeMap<PlayerId, Person>, PlayerId, Vec<u32>) {
    let stream = seeds.stream();
    let pro_quota = role_quota(cfg.pros_per_class);
    let cap = role_quota(cfg.club_size * teams as u32 + cfg.pool_extra);
    let mut pool: BTreeMap<PlayerId, Person> = BTreeMap::new();
    let mut names = NameSet::new();
    let mut next_id: PlayerId = 1;
    let mut left_by_year = Vec::new();
    for c in 0..cfg.classes {
        let season = first_season - cfg.classes as i32 + c as i32;
        // The class, made for this season; its best by public Value at each role turn pro,
        // the rest are discarded (§5.1 item 5) and their names freed.
        let class: BTreeMap<PlayerId, Person> = (0..cfg.class_size)
            .map(|_| {
                let g = generate(stream, next_id, season, generator, &mut names);
                next_id += 1;
                let attrs = scheduled(g.player.role, &g.blueprint, g.player.draft_age as i32);
                (g.player.id, Person { player: g.player, blueprint: g.blueprint, attrs })
            })
            .collect();
        let by = ranked_by_role(class.values(), model);
        let mut pros: Vec<PlayerId> = Vec::new();
        let mut spare: Vec<(PlayerId, f64, bool)> = Vec::new();
        let mut short = [0u32; 2];
        for (r, list) in by.iter().enumerate() {
            let q = pro_quota[r] as usize;
            pros.extend(list.iter().take(q).map(|x| x.0));
            spare.extend(list.iter().skip(q).map(|x| (x.0, x.1, Role::ALL[r].is_pitcher())));
            short[Role::ALL[r].is_pitcher() as usize] += q.saturating_sub(list.len()) as u32;
        }
        // A role the class is short of is filled by the best left of the same kind.
        spare.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        for (id, _, pitcher) in &spare {
            if short[*pitcher as usize] > 0 {
                short[*pitcher as usize] -= 1;
                pros.push(*id);
            }
        }
        // A set: the class is tested player by player (GitHub issue #11 item 9).
        let kept: std::collections::BTreeSet<PlayerId> = pros.iter().copied().collect();
        for (id, p) in class {
            if kept.contains(&id) {
                pool.insert(id, p);
            } else {
                names.remove(&(p.player.given, p.player.family));
            }
        }
        // The season passes: a pro in the rostered ranks of his role plays (share 1), the
        // rest less.
        for (r, list) in ranked_by_role(pool.values(), model).iter().enumerate() {
            let rostered = CLUB_SHAPE[r] as usize * teams as usize;
            for (rank, (id, _)) in list.iter().enumerate() {
                let p = pool.get_mut(id).expect("ranked from the pool");
                let share = if rank < rostered { 1.0 } else { cfg.low_share };
                let age = p.player.age(season);
                develop(p.player.role, &p.blueprint, &mut p.attrs, age, share, dev);
            }
        }
        // Who leaves: an old pro below a typical farm player of his role (§5.4), then
        // everyone beyond the role's place in the pool (unsigned for a full season).
        let mut left = 0u32;
        for (r, list) in ranked_by_role(pool.values(), model).iter().enumerate() {
            let rostered = CLUB_SHAPE[r] as usize * teams as usize;
            let farm = list.get(typical_farm_rank(rostered)).map_or(f64::NEG_INFINITY, |x| x.1);
            let mut kept = 0usize;
            for (id, v) in list {
                let old = pool[id].player.age(season + 1) >= cfg.retire_age && *v < farm;
                if old || kept >= cap[r] as usize {
                    let p = pool.remove(id).expect("in the pool");
                    names.remove(&(p.player.given, p.player.family));
                    left += 1;
                } else {
                    kept += 1;
                }
            }
        }
        left_by_year.push(left);
    }
    (pool, next_id, left_by_year)
}

/// The automatic snake draft (§5.6 item 4): `rounds` rounds, the order reversing each round.
/// Each pick is the best Value available at a role the club still needs (`shape`). If no
/// player of a needed role is left, the club takes the best left of the same kind (pitcher or
/// hitter), then the best left of any kind: there is no position eligibility (§3.1), so a
/// starter can fill a reliever's place. `candidates` is (player, role, Value over his role's
/// replacement level).
pub fn snake_draft(order: &[u16], candidates: &[(PlayerId, Role, f64)], shape: &[u8; ROLE_COUNT]) -> (Vec<Vec<Pick>>, Vec<PlayerId>) {
    let teams = order.len();
    let rounds: u32 = shape.iter().map(|x| *x as u32).sum();
    let mut queues: Vec<VecDeque<(PlayerId, f64)>> = vec![VecDeque::new(); ROLE_COUNT];
    let mut sorted = candidates.to_vec();
    sorted.sort_by(|a, b| b.2.total_cmp(&a.2).then(a.0.cmp(&b.0)));
    for (id, role, v) in &sorted {
        queues[role.index()].push_back((*id, *v));
    }
    let mut need: Vec<[u8; ROLE_COUNT]> = vec![*shape; teams];
    let mut clubs: Vec<Vec<Pick>> = vec![Vec::new(); teams];
    let mut overall = 0u32;
    for round in 0..rounds {
        for k in 0..teams {
            let club = order[if round % 2 == 0 { k } else { teams - 1 - k }] as usize;
            overall += 1;
            // The role slot to fill and the queue to take from.
            let best_of = |roles: &mut dyn Iterator<Item = Role>, queues: &Vec<VecDeque<(PlayerId, f64)>>| -> Option<Role> {
                let mut best: Option<(Role, PlayerId, f64)> = None;
                for r in roles {
                    if let Some(&(id, v)) = queues[r.index()].front()
                        && best.is_none_or(|(_, bid, bv)| v > bv || (v == bv && id < bid))
                    {
                        best = Some((r, id, v));
                    }
                }
                best.map(|b| b.0)
            };
            let needed: Vec<Role> = Role::ALL.iter().copied().filter(|r| need[club][r.index()] > 0).collect();
            if needed.is_empty() {
                continue;
            }
            let (slot, from) = if let Some(r) = best_of(&mut needed.iter().copied(), &queues) {
                (r, r)
            } else {
                // The best of the same kind for the club's most-needed open slot, then anyone.
                let slot = *needed.iter().max_by_key(|r| (need[club][r.index()], core::cmp::Reverse(r.index()))).expect("a need");
                let same_kind = best_of(&mut Role::ALL.iter().copied().filter(|r| r.is_pitcher() == slot.is_pitcher()), &queues);
                match same_kind.or_else(|| best_of(&mut Role::ALL.iter().copied(), &queues)) {
                    Some(from) => (slot, from),
                    None => continue, // nobody is left at all
                }
            };
            let (player, _) = queues[from.index()].pop_front().expect("a head");
            need[club][slot.index()] -= 1;
            clubs[club].push(Pick { player, slot, overall });
        }
    }
    let mut left: Vec<(PlayerId, f64)> = queues.into_iter().flatten().collect();
    left.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    (clubs, left.into_iter().map(|x| x.0).collect())
}

/// The whole startup (§5.6): the history, then the snake draft of `teams` clubs in an order
/// drawn from the `Bootstrap` stream (subject 0, facet 0).
pub fn startup(seeds: &Seeds, teams: u16, first_season: i32, cfg: &BootConfig, generator: &GenConfig, dev: &DevConfig, model: &ValueModel) -> Startup {
    let (people, next_player_id, left_by_year) = history(seeds, teams, first_season, cfg, generator, dev, model);
    let mut draft_order: Vec<u16> = (0..teams).collect();
    shuffle(&mut rng(seeds.stream(), Purpose::Bootstrap, 0, 0, 0), &mut draft_order);
    // Clubs compare players of different roles by Value over the role's replacement level.
    let repl = replacement_levels(people.values(), teams, model);
    let candidates: Vec<(PlayerId, Role, f64)> = people.values().map(|p| (p.player.id, p.player.role, p.value(model) - repl[p.player.role.index()])).collect();
    let (clubs, free_agents) = snake_draft(&draft_order, &candidates, &CLUB_SHAPE);
    Startup { first_season, people, next_player_id, draft_order, clubs, free_agents, left_by_year }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn small(seed: u64, teams: u16) -> Startup {
        startup(&Seeds::new(seed), teams, 1, &BootConfig::for_teams(teams), &GenConfig::default(), &DevConfig::default(), &ValueModel::first())
    }

    #[test]
    fn the_same_seed_gives_the_same_league() {
        let a = small(5, 8);
        assert_eq!(a.digest(), small(5, 8).digest());
        assert_ne!(a.digest(), small(6, 8).digest());
    }

    /// §5.6: every club gets 46 players in the club shape, nobody twice, and the rest are the
    /// free-agent pool.
    #[test]
    fn every_club_gets_a_full_legal_roster() {
        for (seed, teams) in [(1u64, 8u16), (2, 30)] {
            let s = small(seed, teams);
            let cfg = BootConfig::for_teams(teams);
            assert_eq!(s.clubs.len(), teams as usize);
            let mut seen = std::collections::BTreeSet::new();
            let mut off_role = 0;
            for c in &s.clubs {
                assert_eq!(c.len(), 46);
                let mut count = [0u8; ROLE_COUNT];
                for p in c {
                    assert!(seen.insert(p.player), "player {} twice", p.player);
                    count[p.slot.index()] += 1;
                    let person = &s.people[&p.player];
                    // A slot is filled by a man of that kind (pitcher or hitter).
                    assert_eq!(person.player.role.is_pitcher(), p.slot.is_pitcher());
                    off_role += (person.player.role != p.slot) as u32;
                }
                assert_eq!(count, CLUB_SHAPE);
            }
            for p in &s.free_agents {
                assert!(seen.insert(*p));
            }
            assert_eq!(seen.len(), s.people.len());
            assert!(s.people.len() <= (cfg.club_size * teams as u32 + cfg.pool_extra) as usize);
            assert!(s.free_agents.len() >= 3 * teams as usize, "{} free agents", s.free_agents.len());
            // Few players fill another role's slot.
            assert!(off_role <= 4 * teams as u32, "{off_role} off-role picks");
            // Snake order: the first two rounds mirror each other.
            let n = teams as usize;
            let first: Vec<u32> = s.draft_order.iter().map(|t| s.clubs[*t as usize][0].overall).collect();
            assert_eq!(first, (1..=n as u32).collect::<Vec<_>>());
            let second: Vec<u32> = s.draft_order.iter().map(|t| s.clubs[*t as usize][1].overall).collect();
            assert_eq!(second, (1..=n as u32).map(|k| 2 * n as u32 + 1 - k).collect::<Vec<_>>());
        }
    }

    /// The league that comes out: ages from 19 up, most players in their twenties, and a flow
    /// near the size of a draft class once the history is full (§5.1 item 5).
    #[test]
    fn the_history_gives_a_mature_league() {
        let teams = 30;
        let s = small(3, teams);
        let ages: Vec<i32> = s.people.values().map(|p| p.player.age(1)).collect();
        let mean = ages.iter().sum::<i32>() as f64 / ages.len() as f64;
        assert!(*ages.iter().min().unwrap() >= 19);
        assert!((24.0..30.0).contains(&mean), "mean age {mean:.1}");
        assert!(*ages.iter().max().unwrap() >= 33, "no veterans");
        let n = s.left_by_year.len();
        let late: f64 = s.left_by_year[n - 5..].iter().sum::<u32>() as f64 / 5.0;
        assert!((100.0..=160.0).contains(&late), "{late} leave a year, 150 enter");
        // The rostered players are better than the free agents.
        let m = ValueModel::first();
        let rostered: Vec<f64> = s.clubs.iter().flatten().map(|p| s.people[&p.player].value(&m)).collect();
        let fa: Vec<f64> = s.free_agents.iter().map(|p| s.people[p].value(&m)).collect();
        let avg = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
        assert!(avg(&rostered) > avg(&fa) + 3.0);
        // Clubs are close in total Value (a snake draft): the best is not far above the worst.
        let totals: Vec<f64> = s.clubs.iter().map(|c| c.iter().map(|p| s.people[&p.player].value(&m)).sum()).collect();
        let (lo, hi) = (totals.iter().cloned().fold(f64::MAX, f64::min), totals.iter().cloned().fold(f64::MIN, f64::max));
        let spread = (hi - lo) / 46.0;
        assert!(spread < 1.5, "club totals differ by {spread:.2} runs a player");
    }
}
