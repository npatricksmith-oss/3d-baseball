//! The startup history and the startup draft (league-spec §5.6, L16).
//!
//! The starting league is year 21 of a history nobody watched, built with the same career
//! code as every later season: virtual draft classes are made, each class's best turn pro,
//! every pro ages once a year, the weakest leave. No game is played in that history, so every
//! player starts with blank career stats (D3).
//!
//! An automatic snake draft shares the players out before the last [`BootConfig::winters`]
//! years. Those years are real offseasons ([`crate::offseason::turn_over`]) of clubs with
//! general managers and money, and the league starts with the clubs and the contracts that they
//! leave. So its players are as old and as good as in later seasons (GitHub issues #315 and
//! #319), and its clubs are as far apart (#966): a draft just before the first season makes
//! them nearly equal. A history without such winters ends with the draft.

use crate::attr::Attrs;
use crate::develop::{DevConfig, develop, scheduled};
use crate::farm::farm_lineups;
use crate::generate::{GenConfig, generate};
use crate::gm::{Gm, GmConfig, Mode, personalities, strengths};
use crate::lineup::{auto_active, auto_lineup_of};
use crate::money::{Books, Market, MoneyConfig, startup_books};
use crate::names::NameSet;
use crate::offseason::{Front, OffConfig, min_of, turn_over};
use crate::player::{Blueprint, Enc, Player, PlayerId, TeamId};
use crate::role::{CLUB_SHAPE, ROLE_COUNT, Role};
use crate::scout::{FogConfig, Lens, PUBLIC, startup_exposure};
use crate::stream::{Seeds, rng, shuffle};
use crate::value::ValueModel;
use bb_math::Purpose;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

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
        model.value(
            self.player.role,
            &self.attrs.grades(self.player.role),
            self.player.arsenal.len(),
        )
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
    /// Virtual draft classes in all.
    pub classes: u32,
    /// The last of those years that the clubs' own offseasons run (module header).
    pub winters: u32,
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
        Self {
            classes: 40,
            winters: 12,
            class_size: 9 * t,
            pros_per_class: 5 * t,
            club_size: 46,
            pool_extra: 5 * t,
            low_share: 0.6,
            retire_age: 35,
        }
    }
}

/// One club's startup roster entry: the player and the role slot he was drafted for. A player
/// whom the club brings from the history's winters has his own role and no pick number (0).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pick {
    pub player: PlayerId,
    pub slot: Role,
    /// Overall pick number, from 1 (0: not from the startup draft).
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
    /// The contracts that the clubs bring from the history's winters. `None`: the clubs come
    /// from a draft just before the season, and their contracts are still to be made.
    pub books: Option<Books>,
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
        if let Some(books) = &self.books {
            books.encode(&mut e);
        }
        blake3::hash(&e.0)
    }
}

/// (id, Value) of every player of each role, best first; an exact tie goes to the lower id.
fn ranked_by_role<'a>(
    people: impl Iterator<Item = &'a Person>,
    model: &ValueModel,
) -> Vec<Vec<(PlayerId, f64)>> {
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
    let mut rest: Vec<(u32, usize)> = (0..ROLE_COUNT)
        .map(|i| (total * CLUB_SHAPE[i] as u32 % whole, i))
        .collect();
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
pub fn replacement_levels<'a>(
    people: impl Iterator<Item = &'a Person>,
    teams: u16,
    model: &ValueModel,
) -> [f64; ROLE_COUNT] {
    let by = ranked_by_role(people, model);
    core::array::from_fn(|r| {
        let n = CLUB_SHAPE[r] as usize * teams as usize;
        by[r]
            .get(n.saturating_sub(1))
            .or(by[r].last())
            .map_or(0.0, |x| x.1)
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
pub fn history(
    seeds: &Seeds,
    teams: u16,
    first_season: i32,
    cfg: &BootConfig,
    generator: &GenConfig,
    dev: &DevConfig,
    model: &ValueModel,
) -> (BTreeMap<PlayerId, Person>, PlayerId, Vec<u32>) {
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
                (
                    g.player.id,
                    Person {
                        player: g.player,
                        blueprint: g.blueprint,
                        attrs,
                    },
                )
            })
            .collect();
        let by = ranked_by_role(class.values(), model);
        let mut pros: Vec<PlayerId> = Vec::new();
        let mut spare: Vec<(PlayerId, f64, bool)> = Vec::new();
        let mut short = [0u32; 2];
        for (r, list) in by.iter().enumerate() {
            let q = pro_quota[r] as usize;
            pros.extend(list.iter().take(q).map(|x| x.0));
            spare.extend(
                list.iter()
                    .skip(q)
                    .map(|x| (x.0, x.1, Role::ALL[r].is_pitcher())),
            );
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
            let farm = list
                .get(typical_farm_rank(rostered))
                .map_or(f64::NEG_INFINITY, |x| x.1);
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

/// The clubs that the history's last winters leave.
struct Settled {
    clubs: Vec<Vec<PlayerId>>,
    /// Their contracts. `None`: there was no winter.
    books: Option<Books>,
    /// Did every winter pass? A winter that the league refuses ends the history early, at the
    /// players before it.
    whole: bool,
    /// How many players left the game in each year.
    left: Vec<u32>,
}

/// The history's last years, [`BootConfig::winters`] of them: clubs drafted from `people` in
/// `order` play their winters up to `first_season` (module header), with no games. Their general
/// managers judge players through `fog`, as in the league: scouts' mistakes too set clubs apart.
/// A hitter in a lineup of his club or of its farm club plays, and so does every
/// pitcher; the other hitters sit. The weakest club picks first in each year's draft: with no
/// games there is no record to go by.
#[allow(clippy::too_many_arguments)]
fn settle(
    order: &[TeamId],
    people: &mut BTreeMap<PlayerId, Person>,
    next_id: &mut PlayerId,
    seeds: &Seeds,
    teams: u16,
    first_season: i32,
    winters: u32,
    generator: &GenConfig,
    dev: &DevConfig,
    model: &ValueModel,
    fog: FogConfig,
) -> Settled {
    let (cfg, money, gm_cfg) = (
        OffConfig::default(),
        MoneyConfig::default(),
        GmConfig::default(),
    );
    let mut season = first_season - winters as i32;
    let repl = replacement_levels(people.values(), teams, model);
    let candidates: Vec<(PlayerId, Role, f64)> = people
        .values()
        .map(|p| {
            (
                p.player.id,
                p.player.role,
                p.value(model) - repl[p.player.role.index()],
            )
        })
        .collect();
    let (picks, mut pool) = snake_draft(order, &candidates, &CLUB_SHAPE);
    let mut clubs: Vec<Vec<PlayerId>> = picks
        .iter()
        .map(|c| c.iter().map(|p| p.player).collect())
        .collect();
    let mut gms: Vec<Gm> = personalities(seeds.stream(), teams)
        .into_iter()
        .map(|personality| Gm {
            personality,
            mode: Mode::Balanced,
        })
        .collect();
    let mut books = None;
    let mut left = Vec::new();
    while season < first_season {
        let lineups: Option<Vec<_>> = clubs
            .iter()
            .map(|c| auto_lineup_of(people, c, model))
            .collect();
        let Some(lineups) = lineups else { break };
        let active: Vec<Vec<PlayerId>> = clubs
            .iter()
            .zip(&lineups)
            .map(|(c, l)| auto_active(people, c, l, model, season))
            .collect();
        let Ok(farm) = farm_lineups(people, &clubs, &active, model) else {
            break;
        };
        let plays: BTreeSet<PlayerId> = lineups.iter().chain(&farm).flat_map(|l| l.order).collect();
        let pitchers: BTreeSet<PlayerId> = people
            .values()
            .filter(|p| p.player.role.is_pitcher())
            .map(|p| p.player.id)
            .collect();
        let exposure = startup_exposure(people, &active, season);
        let books = books.get_or_insert_with(|| {
            let seen = exposure.clone();
            let lens = Lens::new(people, &clubs, seen, seeds.stream(), fog, season);
            startup_books(seeds, &lens, &clubs, &active, season, model, &money)
        });
        for id in active.iter().flatten() {
            if let Some(c) = books.contracts.get_mut(id) {
                c.start_clock(season, &money);
            }
        }
        let (mut people_next, mut clubs_next) = (people.clone(), clubs.clone());
        let (mut pool_next, mut id_next) = (pool.clone(), *next_id);
        let draft_market = {
            let lens = Lens::new(
                people,
                &clubs,
                exposure.clone(),
                seeds.stream(),
                fog,
                season,
            );
            Market::new(&lens, teams, model, &money)
        };
        let mut front = Front {
            offices: &BTreeMap::new(),
            picks: &BTreeMap::new(),
            draft_market: &draft_market,
            books,
            gms: &mut gms,
            win_pct: &vec![None; teams as usize],
            leagues: &vec![0; teams as usize],
            money: &money,
            gm_cfg: &gm_cfg,
            fog,
            exposure: &exposure,
            pause: None,
            played_for: None,
        };
        let lens = Lens::truth(people, season);
        let market = Market::new(&lens, teams, model, &money);
        let strength = strengths(&lens, &clubs, &market, model);
        let mut worst_first: Vec<TeamId> = (0..teams).collect();
        worst_first.sort_by(|a, b| {
            strength[*a as usize]
                .total_cmp(&strength[*b as usize])
                .then(a.cmp(b))
        });
        let share = |id| {
            if plays.contains(&id) || pitchers.contains(&id) {
                1.0
            } else {
                0.0
            }
        };
        let Ok(rep) = turn_over(
            &mut people_next,
            &mut clubs_next,
            &mut pool_next,
            &|_| false,
            &mut id_next,
            seeds,
            season,
            &share,
            &worst_first,
            &cfg,
            generator,
            dev,
            model,
            &mut front,
        ) else {
            break;
        };
        left.push((rep.retired_unsigned.len() + rep.retired_old.len()) as u32);
        (*people, clubs, pool, *next_id) = (people_next, clubs_next, pool_next, id_next);
        season += 1;
    }
    Settled {
        clubs,
        books,
        whole: season == first_season,
        left,
    }
}

/// The automatic snake draft when every club shares one board: `rounds` rounds, the order
/// reversing each round. Each pick is the best Value available at a role the club still needs
/// (`shape`). If no player of a needed role is left, the club takes the best left of the same
/// kind (pitcher or hitter), then the best left of any kind: there is no position eligibility
/// (§3.1), so a starter can fill a reliever's place. The last players of a scarce role go to
/// the clubs that have too few of it to field a side. `candidates` is (player, role, Value over
/// his role's replacement level).
pub fn snake_draft(
    order: &[u16],
    candidates: &[(PlayerId, Role, f64)],
    shape: &[u8; ROLE_COUNT],
) -> (Vec<Vec<Pick>>, Vec<PlayerId>) {
    let boards: Vec<Vec<(PlayerId, Role, f64)>> =
        (0..order.len()).map(|_| candidates.to_vec()).collect();
    snake_draft_by_club(order, &boards, candidates, shape)
}

/// The automatic snake draft when each club ranks players on its own scouting board (§5.6
/// item 4, §8). `boards` is indexed by club id and `public` orders the leftover free agents,
/// best first. When every board and `public` agree, the picks match [`snake_draft`] exactly.
pub fn snake_draft_by_club(
    order: &[u16],
    boards: &[Vec<(PlayerId, Role, f64)>],
    public: &[(PlayerId, Role, f64)],
    shape: &[u8; ROLE_COUNT],
) -> (Vec<Vec<Pick>>, Vec<PlayerId>) {
    let teams = order.len();
    let rounds: u32 = shape.iter().map(|x| *x as u32).sum();
    let mut queues: Vec<Vec<VecDeque<(PlayerId, f64)>>> = Vec::with_capacity(boards.len());
    for board in boards {
        let mut by_role: Vec<Vec<(PlayerId, f64)>> = vec![Vec::new(); ROLE_COUNT];
        for &(id, role, v) in board {
            by_role[role.index()].push((id, v));
        }
        for q in &mut by_role {
            q.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        }
        queues.push(by_role.into_iter().map(VecDeque::from).collect());
    }
    let mut taken: std::collections::BTreeSet<PlayerId> = std::collections::BTreeSet::new();
    let mut need: Vec<[u8; ROLE_COUNT]> = vec![*shape; boards.len()];
    let mut clubs: Vec<Vec<Pick>> = vec![Vec::new(); boards.len()];
    let mut overall = 0u32;
    // The players left at each role, and how many of each role each club has.
    let mut left_at = [0usize; ROLE_COUNT];
    for (_, role, _) in boards.first().into_iter().flatten() {
        left_at[role.index()] += 1;
    }
    let role_of: BTreeMap<PlayerId, Role> = boards
        .first()
        .into_iter()
        .flatten()
        .map(|&(id, role, _)| (id, role))
        .collect();
    let mut has = vec![[0usize; ROLE_COUNT]; boards.len()];
    for round in 0..rounds {
        for k in 0..teams {
            let club = order[if round % 2 == 0 { k } else { teams - 1 - k }] as usize;
            overall += 1;
            let best_of = |roles: &mut dyn Iterator<Item = Role>,
                           club_queues: &mut [VecDeque<(PlayerId, f64)>],
                           taken: &std::collections::BTreeSet<PlayerId>|
             -> Option<(Role, PlayerId)> {
                let mut best: Option<(Role, PlayerId, f64)> = None;
                for r in roles {
                    let q = &mut club_queues[r.index()];
                    while q.front().is_some_and(|(id, _)| taken.contains(id)) {
                        q.pop_front();
                    }
                    if let Some(&(id, v)) = q.front()
                        && best.is_none_or(|(_, bid, bv)| v > bv || (v == bv && id < bid))
                    {
                        best = Some((r, id, v));
                    }
                }
                best.map(|(r, id, _)| (r, id))
            };
            let needed: Vec<Role> = Role::ALL
                .iter()
                .copied()
                .filter(|r| need[club][r.index()] > 0)
                .collect();
            if needed.is_empty() {
                continue;
            }
            // A club may take a player of this role: it has too few of them itself, or the
            // clubs that have too few do not need the last ones.
            let least = |r: Role| min_of(r).min(shape[r.index()] as usize);
            let open = |r: &Role| {
                let i = r.index();
                let wanted = has
                    .iter()
                    .map(|h| least(*r).saturating_sub(h[i]))
                    .sum::<usize>();
                has[club][i] < least(*r) || left_at[i] > wanted
            };
            let club_queues = &mut queues[club];
            let (slot, player) = if let Some((r, id)) = best_of(
                &mut needed.iter().copied().filter(open),
                club_queues,
                &taken,
            ) {
                (r, id)
            } else {
                // The best of the same kind for the club's most-needed open slot, then anyone.
                let slot = *needed
                    .iter()
                    .max_by_key(|r| (need[club][r.index()], core::cmp::Reverse(r.index())))
                    .expect("a need");
                let same_kind = best_of(
                    &mut Role::ALL
                        .iter()
                        .copied()
                        .filter(|r| r.is_pitcher() == slot.is_pitcher() && open(r)),
                    club_queues,
                    &taken,
                );
                match same_kind
                    .or_else(|| best_of(&mut Role::ALL.iter().copied(), club_queues, &taken))
                {
                    Some((_, id)) => (slot, id),
                    None => continue, // nobody is left at all
                }
            };
            taken.insert(player);
            let role = role_of[&player].index();
            left_at[role] -= 1;
            has[club][role] += 1;
            need[club][slot.index()] -= 1;
            clubs[club].push(Pick {
                player,
                slot,
                overall,
            });
        }
    }
    let mut left: Vec<(PlayerId, f64)> = public
        .iter()
        .filter(|(id, _, _)| !taken.contains(id))
        .map(|&(id, _, v)| (id, v))
        .collect();
    left.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    (clubs, left.into_iter().map(|x| x.0).collect())
}

/// The whole startup (§5.6) using true ratings for the snake draft (fog off).
pub fn startup(
    seeds: &Seeds,
    teams: u16,
    first_season: i32,
    cfg: &BootConfig,
    generator: &GenConfig,
    dev: &DevConfig,
    model: &ValueModel,
) -> Startup {
    startup_with_fog(
        seeds,
        teams,
        first_season,
        cfg,
        generator,
        dev,
        model,
        FogConfig::off(),
    )
}

/// The whole startup (§5.6): the virtual history, with the snake draft of `teams`
/// clubs in an order drawn from the `Bootstrap` stream (subject 0, facet 0). The clubs, their
/// contracts and the free agents are those of the history's last winter; the free agents are
/// ordered by the public view.
///
/// A history without winters has no clubs yet, and one whose winter was refused has none that
/// can go on. Then the draft comes at the end, and when `fog.on` is true each club drafts from
/// its own scouting view (with pre-club exposure from [`startup_exposure`] and public
/// replacement levels). With fog off this matches [`startup`] identically.
#[allow(clippy::too_many_arguments)]
pub fn startup_with_fog(
    seeds: &Seeds,
    teams: u16,
    first_season: i32,
    cfg: &BootConfig,
    generator: &GenConfig,
    dev: &DevConfig,
    model: &ValueModel,
    fog: FogConfig,
) -> Startup {
    let winters = cfg.winters.min(cfg.classes);
    let early = BootConfig {
        classes: cfg.classes - winters,
        ..*cfg
    };
    let settled_from = first_season - winters as i32;
    let (mut people, mut next_player_id, mut left_by_year) =
        history(seeds, teams, settled_from, &early, generator, dev, model);
    let mut draft_order: Vec<u16> = (0..teams).collect();
    shuffle(
        &mut rng(seeds.stream(), Purpose::Bootstrap, 0, 0, 0),
        &mut draft_order,
    );
    let settled = settle(
        &draft_order,
        &mut people,
        &mut next_player_id,
        seeds,
        teams,
        first_season,
        winters,
        generator,
        dev,
        model,
        fog,
    );
    left_by_year.extend(settled.left);
    let held: BTreeSet<PlayerId> = settled.clubs.iter().flatten().copied().collect();
    // Before clubs exist, nobody is owned by any club; each survivor has one farm season of
    // exposure per season since his draft class (build rule [C], league-spec §12.1 B7).
    let exposure = startup_exposure(&people, &[], first_season);
    let lens = Lens::new(&people, &[], exposure, seeds.stream(), fog, first_season);
    let public_raw: Vec<(PlayerId, Role, f64)> = people
        .values()
        .map(|p| {
            (
                p.player.id,
                p.player.role,
                lens.view(PUBLIC, p.player.id).value(model),
            )
        })
        .collect();
    let mut by_role: [Vec<f64>; ROLE_COUNT] = Default::default();
    for &(_, role, v) in &public_raw {
        by_role[role.index()].push(v);
    }
    let repl: [f64; ROLE_COUNT] = core::array::from_fn(|r| {
        let v = &mut by_role[r];
        v.sort_by(|a, b| b.total_cmp(a));
        let n = CLUB_SHAPE[r] as usize * teams as usize;
        v.get(n.saturating_sub(1))
            .or(v.last())
            .copied()
            .unwrap_or(0.0)
    });
    let public: Vec<(PlayerId, Role, f64)> = public_raw
        .into_iter()
        .map(|(id, role, v)| (id, role, v - repl[role.index()]))
        .collect();
    if let (true, Some(books)) = (settled.whole, settled.books) {
        let club = |c: Vec<PlayerId>| {
            c.into_iter()
                .map(|player| Pick {
                    player,
                    slot: people[&player].player.role,
                    overall: 0,
                })
                .collect()
        };
        let mut free: Vec<(PlayerId, f64)> = public
            .iter()
            .filter(|p| !held.contains(&p.0))
            .map(|p| (p.0, p.2))
            .collect();
        free.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        return Startup {
            first_season,
            clubs: settled.clubs.into_iter().map(club).collect(),
            people,
            next_player_id,
            draft_order,
            books: Some(books),
            free_agents: free.into_iter().map(|x| x.0).collect(),
            left_by_year,
        };
    }
    // The clubs draft the club shape: the last winter's players of each role, best first, then
    // its best free agents.
    let mut ranked = public.clone();
    ranked.sort_by(|a, b| {
        let first = held.contains(&b.0).cmp(&held.contains(&a.0));
        first.then(b.2.total_cmp(&a.2)).then(a.0.cmp(&b.0))
    });
    let mut in_draft: BTreeSet<PlayerId> = BTreeSet::new();
    for role in Role::ALL {
        let places = CLUB_SHAPE[role.index()] as usize * teams as usize;
        let of_role = ranked.iter().filter(|p| p.1 == role);
        in_draft.extend(of_role.take(places).map(|p| p.0));
    }
    // A role with too few players left is filled by the best of the same kind.
    for pitcher in [true, false] {
        let kind = |id: &PlayerId| people[id].player.role.is_pitcher() == pitcher;
        let places: usize = Role::ALL
            .iter()
            .filter(|r| r.is_pitcher() == pitcher)
            .map(|r| CLUB_SHAPE[r.index()] as usize * teams as usize)
            .sum();
        let short = places - in_draft.iter().filter(|id| kind(id)).count();
        let spare = ranked
            .iter()
            .map(|p| p.0)
            .filter(|id| kind(id) && !in_draft.contains(id));
        let fill: Vec<PlayerId> = spare.take(short).collect();
        in_draft.extend(fill);
    }
    // In a small league a whole kind can have too few players. The best others fill its places,
    // so that every club is full.
    let places = CLUB_SHAPE.iter().map(|n| *n as usize).sum::<usize>() * teams as usize;
    let spare = ranked
        .iter()
        .map(|p| p.0)
        .filter(|id| !in_draft.contains(id));
    let fill: Vec<PlayerId> = spare.take(places - in_draft.len()).collect();
    in_draft.extend(fill);
    let boards: Vec<Vec<(PlayerId, Role, f64)>> = (0..teams)
        .map(|t| {
            people
                .values()
                .filter(|p| in_draft.contains(&p.player.id))
                .map(|p| {
                    (
                        p.player.id,
                        p.player.role,
                        lens.view(t, p.player.id).value(model) - repl[p.player.role.index()],
                    )
                })
                .collect()
        })
        .collect();
    let (clubs, free_agents) = snake_draft_by_club(&draft_order, &boards, &public, &CLUB_SHAPE);
    Startup {
        first_season,
        people,
        next_player_id,
        draft_order,
        books: None,
        clubs,
        free_agents,
        left_by_year,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn small(seed: u64, teams: u16) -> Startup {
        with_winters(seed, teams, BootConfig::for_teams(teams).winters)
    }

    /// A startup whose clubs play `winters` offseasons after the draft (0: they come straight
    /// from it).
    fn with_winters(seed: u64, teams: u16, winters: u32) -> Startup {
        startup(
            &Seeds::new(seed),
            teams,
            1,
            &BootConfig {
                winters,
                ..BootConfig::for_teams(teams)
            },
            &GenConfig::default(),
            &DevConfig::default(),
            &ValueModel::first(),
        )
    }

    #[test]
    fn the_same_seed_gives_the_same_league() {
        let a = small(5, 8);
        assert_eq!(a.digest(), small(5, 8).digest());
        assert_ne!(a.digest(), small(6, 8).digest());
    }

    /// §5.6: the draft gives every club 46 players in the club shape, nobody twice, and the rest
    /// are the free-agent pool.
    #[test]
    fn the_draft_gives_every_club_a_full_legal_roster() {
        for (seed, teams) in [(1u64, 8u16), (2, 30)] {
            let s = with_winters(seed, teams, 0);
            assert!(s.books.is_none(), "drafted clubs have no contracts yet");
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
            assert!(
                s.free_agents.len() >= 3 * teams as usize,
                "{} free agents",
                s.free_agents.len()
            );
            // Few players fill another role's slot.
            assert!(off_role <= 4 * teams as u32, "{off_role} off-role picks");
            // Snake order: the first two rounds mirror each other.
            let n = teams as usize;
            let first: Vec<u32> = s
                .draft_order
                .iter()
                .map(|t| s.clubs[*t as usize][0].overall)
                .collect();
            assert_eq!(first, (1..=n as u32).collect::<Vec<_>>());
            let second: Vec<u32> = s
                .draft_order
                .iter()
                .map(|t| s.clubs[*t as usize][1].overall)
                .collect();
            assert_eq!(
                second,
                (1..=n as u32)
                    .map(|k| 2 * n as u32 + 1 - k)
                    .collect::<Vec<_>>()
            );
        }
    }

    /// After the winters every club still has its 46, enough of each role for both levels, a
    /// contract for each player and a legal payroll. Nobody is in two places.
    #[test]
    fn the_winters_leave_every_club_whole_and_under_the_cap() {
        let money = MoneyConfig::default();
        for (seed, teams) in [(1u64, 8u16), (2, 30), (3, 30)] {
            let s = small(seed, teams);
            let books = s.books.as_ref().expect("the clubs bring their contracts");
            let mut seen = BTreeSet::new();
            for (t, c) in s.clubs.iter().enumerate() {
                let club: Vec<PlayerId> = c.iter().map(|p| p.player).collect();
                assert_eq!(club.len(), 46, "seed {seed}, club {t}");
                assert!(club.iter().all(|id| books.contracts[id].pays(1)));
                assert!(books.payroll(t as TeamId, &club, 1) <= money.cap);
                assert!(club.into_iter().all(|id| seen.insert(id)));
            }
            assert_eq!(books.contracts.len(), seen.len());
            assert!(s.free_agents.iter().all(|id| seen.insert(*id)));
            assert_eq!(seen.len(), s.people.len());
        }
        for (seed, teams) in (1..=12).map(|seed| (seed, 2 + 2 * (seed as u16 % 4))) {
            let l = crate::season::League::new(seed, teams, 10).expect("a schedule");
            assert!(
                (0..teams).all(|t| l.levels_whole(t)),
                "seed {seed}, {teams} clubs"
            );
        }
    }

    /// GitHub issue #966: straight from a draft the clubs are nearly equal, and no real league
    /// is. The winters set them apart.
    #[test]
    fn the_winters_set_the_clubs_apart() {
        let model = ValueModel::first();
        let spread = |s: &Startup| {
            let clubs: Vec<Vec<PlayerId>> = s
                .clubs
                .iter()
                .map(|c| c.iter().map(|p| p.player).collect())
                .collect();
            let lens = Lens::truth(&s.people, 1);
            let market = Market::new(&lens, 30, &model, &MoneyConfig::default());
            let x = strengths(&lens, &clubs, &market, &model);
            let mean = x.iter().sum::<f64>() / x.len() as f64;
            (x.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / x.len() as f64).sqrt()
        };
        let mean = |winters: u32| {
            let all = (1..=6).map(|seed| spread(&with_winters(seed, 30, winters)));
            all.sum::<f64>() / 6.0
        };
        let (drafted, settled) = (mean(0), mean(12));
        assert!(
            settled > 1.4 * drafted,
            "clubs are {settled:.1} runs apart after the winters, {drafted:.1} after a draft"
        );
    }

    /// In a small league the hitters or the pitchers can run short after the history's winters.
    /// The clubs are full all the same.
    #[test]
    fn small_leagues_have_full_clubs() {
        let mut short = 0;
        for (seed, teams) in (1..=30).flat_map(|seed| [(seed, 2u16), (seed, 4)]) {
            let s = small(seed, teams);
            let pitchers = |id: &&PlayerId| s.people[*id].player.role.is_pitcher();
            let all = s.people.keys().filter(pitchers).count();
            let hitters = s.people.len() - all;
            short += usize::from(all.min(hitters) < 23 * teams as usize);
            for (t, club) in s.clubs.iter().enumerate() {
                assert_eq!(club.len(), 46, "seed {seed}, club {t} of {teams}");
            }
        }
        assert!(short > 0, "no league was short of hitters or pitchers");
    }

    /// The league that comes out: ages from 18 up (this year's draft class too), most players in their twenties, and a flow
    /// near the size of a draft class once the history is full (§5.1 item 5).
    #[test]
    fn the_history_gives_a_mature_league() {
        let teams = 30;
        let s = small(3, teams);
        let ages: Vec<i32> = s.people.values().map(|p| p.player.age(1)).collect();
        let mean = ages.iter().sum::<i32>() as f64 / ages.len() as f64;
        assert!(*ages.iter().min().unwrap() >= 18);
        assert!((24.0..30.0).contains(&mean), "mean age {mean:.1}");
        assert!(*ages.iter().max().unwrap() >= 33, "no veterans");
        let n = s.left_by_year.len();
        let late: f64 = s.left_by_year[n - 5..].iter().sum::<u32>() as f64 / 5.0;
        assert!(
            (100.0..=160.0).contains(&late),
            "{late} leave a year, 150 enter"
        );
        // The rostered players are better than the free agents.
        let m = ValueModel::first();
        let rostered: Vec<f64> = s
            .clubs
            .iter()
            .flatten()
            .map(|p| s.people[&p.player].value(&m))
            .collect();
        let fa: Vec<f64> = s
            .free_agents
            .iter()
            .map(|p| s.people[p].value(&m))
            .collect();
        let avg = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
        assert!(avg(&rostered) > avg(&fa) + 3.0);
    }

    /// The clubs' own offseasons end every history, also in the smallest leagues: no winter is
    /// refused, and the players come from every class to this season's.
    #[test]
    fn the_last_years_are_real_offseasons() {
        for (seed, teams) in (1..=12).map(|seed| (seed, 2 + 2 * (seed as u16 % 3))) {
            let s = small(seed, teams);
            let cfg = BootConfig::for_teams(teams);
            assert_eq!(
                s.left_by_year.len(),
                cfg.classes as usize,
                "seed {seed}, {teams} clubs"
            );
            assert_eq!(s.next_player_id, 1 + cfg.classes * cfg.class_size);
            let classes: BTreeSet<i32> = s.people.values().map(|p| p.player.class_season).collect();
            assert_eq!(classes.last(), Some(&1));
        }
    }

    #[test]
    fn startup_draft_uses_each_clubs_scouting_view_and_matches_truth_with_fog_off() {
        let seeds = Seeds::new(5);
        let teams = 6;
        let (cfg, generator, dev, model) = (
            BootConfig {
                winters: 0,
                ..BootConfig::for_teams(teams)
            },
            GenConfig::default(),
            DevConfig::default(),
            ValueModel::first(),
        );
        let truth = startup(&seeds, teams, 1, &cfg, &generator, &dev, &model);
        let off = startup_with_fog(
            &seeds,
            teams,
            1,
            &cfg,
            &generator,
            &dev,
            &model,
            FogConfig::off(),
        );
        let zero = startup_with_fog(
            &seeds,
            teams,
            1,
            &cfg,
            &generator,
            &dev,
            &model,
            FogConfig::default().scaled(0.0),
        );
        assert_eq!(truth.digest(), off.digest());
        assert_eq!(truth.digest(), zero.digest());

        let foggy = startup_with_fog(
            &seeds,
            teams,
            1,
            &cfg,
            &generator,
            &dev,
            &model,
            FogConfig::default(),
        );
        assert_eq!(foggy.people, truth.people);
        assert_eq!(foggy.draft_order, truth.draft_order);
        assert_ne!(
            foggy.clubs, truth.clubs,
            "scouting fog did not change any startup draft pick"
        );
        // Every club stays whole and unique under fog, and picks match its own board.
        let mut seen = std::collections::BTreeSet::new();
        for c in &foggy.clubs {
            assert_eq!(c.len(), 46);
            let mut count = [0u8; ROLE_COUNT];
            for p in c {
                assert!(seen.insert(p.player));
                count[p.slot.index()] += 1;
            }
            assert_eq!(count, CLUB_SHAPE);
        }
        assert!(foggy.free_agents.iter().all(|id| seen.insert(*id)));
        assert_eq!(seen.len(), foggy.people.len());

        // Verify the first pick of the draft is the club's own top-ranked player, not necessarily
        // truth's or another club's.
        let lens = Lens::new(
            &foggy.people,
            &[],
            startup_exposure(&foggy.people, &[], 1),
            seeds.stream(),
            FogConfig::default(),
            1,
        );
        let mut by_role: [Vec<f64>; ROLE_COUNT] = Default::default();
        for p in foggy.people.values() {
            by_role[p.player.role.index()].push(lens.view(PUBLIC, p.player.id).value(&model));
        }
        let repl: [f64; ROLE_COUNT] = core::array::from_fn(|r| {
            let v = &mut by_role[r];
            v.sort_by(|a, b| b.total_cmp(a));
            v.get(CLUB_SHAPE[r] as usize * teams as usize - 1)
                .or(v.last())
                .copied()
                .unwrap_or(0.0)
        });
        let first_club = foggy.draft_order[0];
        let want_first = foggy
            .people
            .values()
            .max_by(|a, b| {
                let sa =
                    lens.view(first_club, a.player.id).value(&model) - repl[a.player.role.index()];
                let sb =
                    lens.view(first_club, b.player.id).value(&model) - repl[b.player.role.index()];
                sa.total_cmp(&sb).then(b.player.id.cmp(&a.player.id))
            })
            .unwrap()
            .player
            .id;
        assert_eq!(foggy.clubs[first_club as usize][0].player, want_first);
        let truth_first = truth.clubs[first_club as usize][0].player;
        let _ = truth_first;

        // Synthetic test: disagreeing club boards each pick their own top player, and leftovers
        // follow the public order.
        let mut shape = [0u8; ROLE_COUNT];
        shape[Role::CF.index()] = 1;
        let boards = [
            vec![
                (10, Role::CF, 1.0),
                (20, Role::CF, 9.0),
                (30, Role::CF, 5.0),
            ],
            vec![
                (10, Role::CF, 9.0),
                (20, Role::CF, 1.0),
                (30, Role::CF, 8.0),
            ],
        ];
        let public = vec![
            (10, Role::CF, 2.0),
            (20, Role::CF, 1.0),
            (30, Role::CF, 10.0),
        ];
        let (clubs, fa) = snake_draft_by_club(&[0, 1], &boards, &public, &shape);
        assert_eq!(clubs[0][0].player, 20);
        assert_eq!(clubs[1][0].player, 10);
        assert_eq!(fa, vec![30]);
    }
}
