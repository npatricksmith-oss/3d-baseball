//! The offseason (league-spec §2.3, §5; build step B3): the league moves from one season to
//! the next. Nothing here is rolled (D1): development is the closed form of §5.2, and the
//! only draws are the new class's creation and exact ties.
//!
//! The steps, in the spec's order:
//!
//! - **O1 development.** Every player ages one year with [`crate::develop::develop`] and his
//!   playing-time share of the season just played (§5.2 item 2).
//! - **O2 retirement** (§5.4). A player who was unsigned for the whole season retires. A
//!   player who will be 35 or older and whose Value is below a typical farm player of his
//!   role retires.
//! - **O4 draft** (§5.1). A class of nine players a club is made; five rounds, the same order
//!   every round, worst record first and the champion last. A club takes the player with the
//!   most worth above his role's level in the class. Undrafted players are discarded.
//! - **O6 cut-down.** Every club cuts its lowest players to 46, and keeps at least 21 pitchers
//!   and 21 hitters (§3.1 item 2). A club that is short (retirements) signs the best of the
//!   cut players into its free places. The players nobody signs are next season's free agents.
//!
//! **Interim rules, until the steps that replace them are built.**
//!
//! - *Playing time* [C]: a hitter's share is real: his plate appearances at the two levels
//!   (§5.2 item 2). The game has no substitutions or bullpen (PLAN M6), so a club's pitchers
//!   outside its two rotations cannot pitch; until then a rostered pitcher's share is never
//!   below [`OffConfig::pitcher_floor`] (1). A free agent did not play: his share is 0.
//! - *No money* (B5): there are no contracts, so O3 (re-sign) and O5 (free agency) are the
//!   cut-down's "sign into a free place" only, and "his contract ends" in §5.4 is ignored.
//! - *One GM* (B5, B6, L28): every club uses the same worth: half his Value now and half the
//!   Value the public aging curve gives him at 27 (or two years on, if he is older), on true
//!   attributes. Modes, personalities and the scouting fog come later.

use crate::attr::ATTR_COUNT;
use crate::bootstrap::{Person, role_quota, typical_farm_rank};
use crate::codec::{Dec, DecodeError};
use crate::develop::{DevConfig, develop, public_projection, scheduled};
use crate::farm::Farm;
use crate::generate::{GenConfig, generate};
use crate::lineup::{auto_active, auto_lineup_of};
use crate::names::NameSet;
use crate::player::{Enc, PlayerId, TeamId};
use crate::role::{CLUB_SHAPE, ROLE_COUNT, Role};
use crate::schedule::{ScheduleError, full_season, small_season};
use crate::season::{ClubRecord, League, Stats};
use crate::stream::Seeds;
use crate::value::ValueModel;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OffConfig {
    /// A rostered hitter's playing-time share is at least this (0: his real share).
    pub hitter_floor: f64,
    /// A rostered pitcher's share is at least this (interim; module header).
    pub pitcher_floor: f64,
    /// From this age a player below a typical farm player of his role retires (§5.4).
    pub retire_age: i32,
    pub draft_rounds: u32,
    /// Players made for each club in a draft class (9: about 270 for 30 clubs).
    pub class_per_club: u32,
    /// Players a club holds after the cut-down (§3.1).
    pub club_size: usize,
    /// The fewest pitchers, and the fewest hitters, a club holds (§3.1 item 2).
    pub min_kind: usize,
    /// How much of a player's worth is his Value now [E] (§7.3 item 1, a Balanced club).
    pub now_weight: f64,
    /// The age his future Value is taken at (two years on if he is older) [E].
    pub project_to_age: i32,
}

impl Default for OffConfig {
    fn default() -> Self {
        Self { hitter_floor: 0.0, pitcher_floor: 1.0, retire_age: 35, draft_rounds: 5, class_per_club: 9, club_size: 46, min_kind: 21, now_weight: 0.5, project_to_age: 27 }
    }
}

/// What the offseason did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OffseasonReport {
    /// Retired after a whole season unsigned.
    pub retired_unsigned: Vec<PlayerId>,
    /// Retired old and below a typical farm player.
    pub retired_old: Vec<(TeamId, PlayerId)>,
    /// In pick order.
    pub drafted: Vec<(TeamId, PlayerId)>,
    pub discarded: u32,
    pub cut: Vec<(TeamId, PlayerId)>,
    pub signed: Vec<(TeamId, PlayerId)>,
}

/// One finished season, kept for the history page and the "level league" check (§5.5).
#[derive(Clone, Debug, PartialEq)]
pub struct SeasonSummary {
    pub season: i32,
    pub champion: Option<TeamId>,
    pub records: Vec<ClubRecord>,
    pub games: u32,
    pub runs_per_team_game: f64,
    pub k_pct: f64,
    pub bb_pct: f64,
    pub hr_per_team_game: f64,
    /// The rostered players in that season: how many, their mean age, and mean physical
    /// values (fastball m/s of pitchers; bat speed and sprint speed m/s of hitters).
    pub level: Level,
}

impl SeasonSummary {
    pub fn encode(&self, e: &mut Enc) {
        e.i32(self.season);
        e.u16(self.champion.unwrap_or(TeamId::MAX));
        e.u32(self.records.len() as u32);
        for r in &self.records {
            [r.w, r.l, r.rs, r.ra, r.home_w, r.home_l].into_iter().for_each(|v| e.u32(v));
        }
        e.u32(self.games);
        let l = &self.level;
        e.u32(l.rostered);
        for v in [self.runs_per_team_game, self.k_pct, self.bb_pct, self.hr_per_team_game, l.mean_age, l.fastball_mps, l.bat_speed_mps, l.sprint_mps, l.hitter_value, l.pitcher_value] {
            e.f64(v);
        }
    }

    pub fn decode(d: &mut Dec) -> Result<SeasonSummary, DecodeError> {
        let season = d.i32()?;
        let champion = Some(d.u16()?).filter(|c| *c != TeamId::MAX);
        let n = d.u32()?;
        let mut records = Vec::new();
        for _ in 0..n {
            records.push(ClubRecord { w: d.u32()?, l: d.u32()?, rs: d.u32()?, ra: d.u32()?, home_w: d.u32()?, home_l: d.u32()? });
        }
        let games = d.u32()?;
        let rostered = d.u32()?;
        let mut f = [0.0; 10];
        for v in f.iter_mut() {
            *v = d.f64()?;
        }
        Ok(SeasonSummary { season, champion, records, games, runs_per_team_game: f[0], k_pct: f[1], bb_pct: f[2], hr_per_team_game: f[3], level: Level { rostered, mean_age: f[4], fastball_mps: f[5], bat_speed_mps: f[6], sprint_mps: f[7], hitter_value: f[8], pitcher_value: f[9] } })
    }
}

/// The league's level on the fixed scale: means over the rostered players.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Level {
    pub rostered: u32,
    pub mean_age: f64,
    pub fastball_mps: f64,
    pub bat_speed_mps: f64,
    pub sprint_mps: f64,
    pub hitter_value: f64,
    pub pitcher_value: f64,
}

/// The level of these clubs in `season`.
pub fn level(people: &BTreeMap<PlayerId, Person>, clubs: &[Vec<PlayerId>], season: i32, model: &ValueModel) -> Level {
    use crate::attr::Attr;
    let all: Vec<&Person> = clubs.iter().flatten().map(|id| &people[id]).collect();
    let mean = |v: Vec<f64>| if v.is_empty() { 0.0 } else { v.iter().sum::<f64>() / v.len() as f64 };
    let of = |pitchers: bool, f: &dyn Fn(&Person) -> f64| mean(all.iter().filter(|p| p.player.role.is_pitcher() == pitchers).map(|p| f(p)).collect());
    Level {
        rostered: all.len() as u32,
        mean_age: mean(all.iter().map(|p| p.player.age(season) as f64).collect()),
        fastball_mps: of(true, &|p| p.attrs.get(Attr::ArmSpeed)),
        bat_speed_mps: of(false, &|p| p.attrs.get(Attr::BatSpeed)),
        sprint_mps: of(false, &|p| p.attrs.get(Attr::Speed)),
        hitter_value: of(false, &|p| p.value(model)),
        pitcher_value: of(true, &|p| p.value(model)),
    }
}

/// A player's worth to a club for `season`: part his Value now, part the Value the public
/// aging curve gives him later (module header). Runs a season against an average regular.
pub fn worth(p: &Person, season: i32, cfg: &OffConfig, generator: &GenConfig, model: &ValueModel) -> f64 {
    let role = p.player.role;
    let age = p.player.age(season);
    let now = p.attrs.grades(role);
    let at = cfg.project_to_age.max(age + 2);
    let later: [f64; ATTR_COUNT] = core::array::from_fn(|i| if crate::attr::Attr::ALL[i].applies(role) { public_projection(crate::attr::Attr::ALL[i], now[i], age, at, &generator.gap_mean) } else { 0.0 });
    let pitches = p.player.arsenal.len();
    cfg.now_weight * model.value(role, &now, pitches) + (1.0 - cfg.now_weight) * model.value(role, &later, pitches)
}

/// The fewest players of a role a club keeps through the cut-down, so it can field a side
/// and a rotation [C].
fn min_of(role: Role) -> usize {
    match role {
        Role::SP => 6,
        Role::RP => 4,
        Role::C => 2,
        _ => 1,
    }
}

/// The league's players move from `season` (just played) to the next: O1, O2, O4 and O6
/// (module header). `share` is each player's playing-time share of `season`; `draft_order`
/// is the order of every draft round. The same inputs give the same league.
#[allow(clippy::too_many_arguments)]
pub fn turn_over(
    people: &mut BTreeMap<PlayerId, Person>,
    clubs: &mut [Vec<PlayerId>],
    free_agents: &mut Vec<PlayerId>,
    next_player_id: &mut PlayerId,
    seeds: &Seeds,
    season: i32,
    share: &dyn Fn(PlayerId) -> f64,
    draft_order: &[TeamId],
    cfg: &OffConfig,
    generator: &GenConfig,
    dev: &DevConfig,
    model: &ValueModel,
) -> OffseasonReport {
    let mut rep = OffseasonReport::default();
    let next = season + 1;
    let teams = clubs.len();

    // O1: development. Ages go up.
    for p in people.values_mut() {
        let age = p.player.age(season);
        develop(p.player.role, &p.blueprint, &mut p.attrs, age, share(p.player.id), dev);
    }

    // O2: retirement.
    for id in free_agents.drain(..) {
        people.remove(&id);
        rep.retired_unsigned.push(id);
    }
    let mut by_role: Vec<Vec<(PlayerId, f64)>> = vec![Vec::new(); ROLE_COUNT];
    for id in clubs.iter().flatten() {
        by_role[people[id].player.role.index()].push((*id, people[id].value(model)));
    }
    let mut farm_level = [f64::NEG_INFINITY; ROLE_COUNT];
    for (r, list) in by_role.iter_mut().enumerate() {
        list.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        farm_level[r] = list.get(typical_farm_rank(list.len())).map_or(f64::NEG_INFINITY, |x| x.1);
    }
    for (t, club) in clubs.iter_mut().enumerate() {
        let leaving: Vec<PlayerId> = club.iter().copied().filter(|id| people[id].player.age(next) >= cfg.retire_age && people[id].value(model) < farm_level[people[id].player.role.index()]).collect();
        for id in leaving {
            club.retain(|x| *x != id);
            people.remove(&id);
            rep.retired_old.push((t as TeamId, id));
        }
    }

    // O4: the draft. The class is made for the season about to be played.
    let mut names: NameSet = people.values().map(|p| (p.player.given, p.player.family)).collect();
    let mut class: BTreeMap<PlayerId, Person> = BTreeMap::new();
    for _ in 0..cfg.class_per_club * teams as u32 {
        let g = generate(seeds.stream(), *next_player_id, next, generator, &mut names);
        *next_player_id += 1;
        let attrs = scheduled(g.player.role, &g.blueprint, g.player.draft_age as i32);
        class.insert(g.player.id, Person { player: g.player, blueprint: g.blueprint, attrs });
    }
    let w = |p: &Person| worth(p, next, cfg, generator, model);
    // A role's level in the class: the worth of the last player of that role who would be
    // taken if the picks followed the club shape.
    let quota = role_quota(cfg.draft_rounds * teams as u32);
    let mut class_level = [0.0; ROLE_COUNT];
    for r in 0..ROLE_COUNT {
        let mut v: Vec<f64> = class.values().filter(|p| p.player.role.index() == r).map(&w).collect();
        v.sort_by(|a, b| b.total_cmp(a));
        class_level[r] = v.get((quota[r] as usize).saturating_sub(1)).or(v.last()).copied().unwrap_or(0.0);
    }
    let mut board: Vec<(PlayerId, f64)> = class.values().map(|p| (p.player.id, w(p) - class_level[p.player.role.index()])).collect();
    board.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    let mut board = board.into_iter();
    'draft: for _ in 0..cfg.draft_rounds {
        for t in draft_order {
            let Some((id, _)) = board.next() else { break 'draft };
            people.insert(id, class.remove(&id).expect("on the board"));
            clubs[*t as usize].push(id);
            rep.drafted.push((*t, id));
        }
    }
    rep.discarded = class.len() as u32;

    // O6: the cut-down, then the short clubs sign from the players cut.
    let mut by_role: Vec<Vec<f64>> = vec![Vec::new(); ROLE_COUNT];
    for id in clubs.iter().flatten() {
        by_role[people[id].player.role.index()].push(w(&people[id]));
    }
    let mut repl = [0.0; ROLE_COUNT];
    for (r, v) in by_role.iter_mut().enumerate() {
        v.sort_by(|a, b| b.total_cmp(a));
        repl[r] = v.get((CLUB_SHAPE[r] as usize * teams).saturating_sub(1)).or(v.last()).copied().unwrap_or(0.0);
    }
    let score: BTreeMap<PlayerId, f64> = people.values().map(|p| (p.player.id, w(p) - repl[p.player.role.index()])).collect();
    // §3.1 item 2: at least `min_kind` pitchers and `min_kind` hitters among the club's players.
    let (size, min_kind) = (cfg.club_size, cfg.min_kind.min(cfg.club_size / 2));
    let max_kind = size - min_kind;
    let pitchers_of = |club: &[PlayerId], people: &BTreeMap<PlayerId, Person>| club.iter().filter(|id| people[*id].player.role.is_pitcher()).count();
    let mut pool: Vec<PlayerId> = Vec::new();
    for (t, club) in clubs.iter_mut().enumerate() {
        loop {
            let pitchers = pitchers_of(club, people);
            let hitters = club.len() - pitchers;
            // A kind over its most goes first; then the lowest player of a kind above its least.
            let kind = if pitchers > max_kind {
                Some(true)
            } else if hitters > max_kind {
                Some(false)
            } else if club.len() > size {
                None
            } else {
                break;
            };
            let count = |role: Role| club.iter().filter(|id| people[*id].player.role == role).count();
            let lowest = |kind: Option<bool>, guard: bool| {
                club.iter()
                    .copied()
                    .filter(|id| {
                        let pitcher = people[id].player.role.is_pitcher();
                        kind.map_or(if pitcher { pitchers > min_kind } else { hitters > min_kind }, |k| pitcher == k)
                    })
                    .filter(|id| !guard || count(people[id].player.role) > min_of(people[id].player.role))
                    .min_by(|a, b| score[a].total_cmp(&score[b]).then(b.cmp(a)))
            };
            let id = lowest(kind, true).or_else(|| lowest(kind, false)).expect("a club over its size has players");
            club.retain(|x| *x != id);
            pool.push(id);
            rep.cut.push((t as TeamId, id));
        }
    }
    pool.sort_by(|a, b| score[b].total_cmp(&score[a]).then(a.cmp(b)));
    loop {
        let mut any = false;
        for t in draft_order {
            let club = &mut clubs[*t as usize];
            if club.len() >= size || pool.is_empty() {
                continue;
            }
            let pitchers = pitchers_of(club, people);
            let hitters = club.len() - pitchers;
            let free = size - club.len();
            // The best player cut, of a kind the club can still take; a kind it must fill first.
            let must = if min_kind.saturating_sub(pitchers) >= free {
                Some(true)
            } else if min_kind.saturating_sub(hitters) >= free {
                Some(false)
            } else {
                None
            };
            let fits = |id: &PlayerId| {
                let pitcher = people[id].player.role.is_pitcher();
                must.map_or(if pitcher { pitchers < max_kind } else { hitters < max_kind }, |k| pitcher == k)
            };
            let at = pool.iter().position(fits).unwrap_or(0);
            let id = pool.remove(at);
            club.push(id);
            rep.signed.push((*t, id));
            any = true;
        }
        if !any {
            break;
        }
    }
    *free_agents = pool;
    rep
}

impl League {
    /// The season and the playoffs are over.
    pub fn season_over(&self) -> bool {
        self.playoffs.as_ref().is_some_and(|p| p.champion.is_some())
    }

    /// Each player's playing-time share of the season played so far (§5.2 item 2): the two
    /// levels added, each against that level's club games. A hitter's plate appearances over 2
    /// a club game, a starter's starts over one in 7 club games, a reliever's appearances over
    /// one in 4; at most 1, and never below the interim floor of his kind.
    pub fn shares(&self, cfg: &OffConfig) -> BTreeMap<PlayerId, f64> {
        let mut out = BTreeMap::new();
        for (t, club) in self.clubs.iter().enumerate() {
            let games = |r: &ClubRecord| (r.w + r.l) as f64;
            let levels = [(&self.stats, games(&self.records[t])), (&self.farm.stats, games(&self.farm.records[t]))];
            for id in club {
                let role = self.people[id].player.role;
                let real: f64 = levels
                    .iter()
                    .filter(|(_, g)| *g > 0.0)
                    .map(|(stats, g)| match role {
                        Role::SP => stats.pit.get(id).map_or(0.0, |p| p.g as f64) / (g / 7.0),
                        Role::RP => stats.pit.get(id).map_or(0.0, |p| p.g as f64) / (g / 4.0),
                        _ => stats.bat.get(id).map_or(0.0, |b| b.pa as f64) / (2.0 * g),
                    })
                    .sum();
                out.insert(*id, real.clamp(0.0, 1.0).max(if role.is_pitcher() { cfg.pitcher_floor } else { cfg.hitter_floor }));
            }
        }
        for id in &self.free_agents {
            out.insert(*id, 0.0);
        }
        out
    }

    /// The draft order (§5.1 item 2): the clubs that missed the playoffs, worst record first;
    /// then the losers of each playoff round, first round first; the champion last.
    pub fn draft_order(&self) -> Vec<TeamId> {
        let all: Vec<TeamId> = self.teams.iter().map(|t| t.id).collect();
        let mut order: Vec<TeamId> = Vec::new();
        let playoff: Vec<TeamId> = self.playoffs.as_ref().map(|p| p.field.iter().flatten().copied().collect()).unwrap_or_default();
        let mut out: Vec<TeamId> = self.standing_order(&all.iter().copied().filter(|c| !playoff.contains(c)).collect::<Vec<_>>());
        out.reverse();
        order.extend(out);
        if let Some(p) = &self.playoffs {
            // Series are stored round by round; the losers of a round go worst record first.
            let mut by_round: BTreeMap<u8, Vec<TeamId>> = BTreeMap::new();
            for s in &p.series {
                if let Some(w) = s.winner() {
                    by_round.entry(s.best_of + if s.name == "Championship" { 100 } else { 0 }).or_default().push(if w == s.high { s.low } else { s.high });
                }
            }
            for losers in by_round.values() {
                let mut l = self.standing_order(losers);
                l.reverse();
                order.extend(l);
            }
            // A playoff club that lost no series is the champion (or all of them, if the
            // playoffs were not played out).
            let mut rest: Vec<TeamId> = self.standing_order(&playoff.iter().copied().filter(|c| !order.contains(c)).collect::<Vec<_>>());
            rest.reverse();
            order.extend(rest);
        }
        order
    }

    /// The summary of the season as it stands.
    pub fn summary(&self) -> SeasonSummary {
        let games: u32 = self.records.iter().map(|r| r.w + r.l).sum::<u32>() / 2;
        let (pa, k, bb, hr, runs) = self.stats.bat.values().fold((0u32, 0u32, 0u32, 0u32, 0u32), |x, b| (x.0 + b.pa, x.1 + b.k, x.2 + b.bb, x.3 + b.hr, x.4 + b.runs));
        let per = |x: u32, n: u32| if n == 0 { 0.0 } else { x as f64 / n as f64 };
        SeasonSummary {
            season: self.season,
            champion: self.playoffs.as_ref().and_then(|p| p.champion),
            records: self.records.clone(),
            games,
            runs_per_team_game: per(runs, 2 * games),
            k_pct: 100.0 * per(k, pa),
            bb_pct: 100.0 * per(bb, pa),
            hr_per_team_game: per(hr, 2 * games),
            level: level(&self.people, &self.clubs, self.season, &ValueModel::first()),
        }
    }

    /// Run the offseason and set up the next season: its schedule, each club's lineup and
    /// active roster, clean books. The finished season goes to `history`.
    pub fn offseason(&mut self, cfg: &OffConfig) -> Result<OffseasonReport, ScheduleError> {
        assert!(self.season_over(), "the season is not over");
        let model = ValueModel::first();
        let summary = self.summary();
        let shares = self.shares(cfg);
        let order = self.draft_order();
        let rep = turn_over(&mut self.people, &mut self.clubs, &mut self.free_agents, &mut self.next_player_id, &self.seeds, self.season, &|id| shares.get(&id).copied().unwrap_or(0.0), &order, cfg, &GenConfig::default(), &DevConfig::default(), &model);
        self.history.push(summary);
        self.season += 1;
        let n = self.teams.len() as u16;
        self.schedule = if n == 30 && self.games_each == 162 { full_season(&self.teams, &self.seeds, self.season)? } else { small_season(n, self.games_each, &self.seeds, self.season)? };
        self.lineups = self.clubs.iter().map(|c| auto_lineup_of(&self.people, c, &model).expect("a club after the cut-down has a lineup")).collect();
        self.active = self.clubs.iter().zip(&self.lineups).map(|(c, l)| auto_active(&self.people, c, l, &model, self.season)).collect();
        self.farm = Farm::new(&self.seeds, self.season, self.schedule.days, &self.people, &self.clubs, &self.active, &model)?;
        self.return_day.clear();
        let teams = self.teams.len();
        self.turn = vec![0; teams];
        self.day = 0;
        self.games.clear();
        self.records = vec![ClubRecord::default(); teams];
        self.wins = vec![vec![0; teams]; teams];
        self.stats = Stats::default();
        self.post = Stats::default();
        self.playoffs = None;
        self.day_logs.clear();
        Ok(rep)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bootstrap::{BootConfig, startup};

    /// League-spec §5.5 and the B3 test, on the players alone: 50 offseasons of a full-size
    /// league with no games (the draft in a fixed order). Playing time is what the lineups
    /// give: a hitter in his club's lineup or its farm club's lineup has a share of 1,
    /// another hitter 0, a pitcher the interim 1. The league stays level: about 150 players leave and enter each year,
    /// every club stays whole, and the mean fastball, bat speed, sprint speed and age do not
    /// drift.
    #[test]
    fn fifty_offseasons_keep_the_league_level() {
        let teams = 30u16;
        let seeds = Seeds::new(12);
        let (model, generator, dev, cfg) = (ValueModel::first(), GenConfig::default(), DevConfig::default(), OffConfig::default());
        let s = startup(&seeds, teams, 1, &BootConfig::for_teams(teams), &generator, &dev, &model);
        let mut people = s.people;
        let mut clubs: Vec<Vec<PlayerId>> = s.clubs.iter().map(|c| c.iter().map(|p| p.player).collect()).collect();
        let mut free_agents = s.free_agents;
        let mut next_id = s.next_player_id;
        let order: Vec<TeamId> = (0..teams).collect();
        let start = level(&people, &clubs, 1, &model);
        let mut levels = vec![start];
        let mut flows = Vec::new();
        for season in 1..=50 {
            let lineups: Vec<_> = clubs.iter().map(|c| auto_lineup_of(&people, c, &model).unwrap()).collect();
            let active: Vec<Vec<PlayerId>> = clubs.iter().zip(&lineups).map(|(c, l)| auto_active(&people, c, l, &model, season)).collect();
            let farm = crate::farm::farm_lineups(&people, &clubs, &active, &model);
            let regulars: std::collections::BTreeSet<PlayerId> = lineups.iter().chain(&farm).flat_map(|l| l.order).collect();
            let pitchers: std::collections::BTreeSet<PlayerId> = people.values().filter(|p| p.player.role.is_pitcher()).map(|p| p.player.id).collect();
            for (f, a) in farm.iter().zip(&active) {
                assert_eq!(a.len(), crate::lineup::ACTIVE);
                assert!(f.order.iter().chain(&f.rotation).all(|id| !a.contains(id)), "a farm player is on the active roster");
            }
            let share = |id: PlayerId| if pitchers.contains(&id) || regulars.contains(&id) { 1.0 } else { 0.0 };
            let rep = turn_over(&mut people, &mut clubs, &mut free_agents, &mut next_id, &seeds, season, &share, &order, &cfg, &generator, &dev, &model);
            assert_eq!(rep.drafted.len(), 150);
            assert_eq!(rep.discarded, 120);
            for (t, club) in clubs.iter().enumerate() {
                assert_eq!(club.len(), 46, "season {season}, club {t}");
                let pitchers = club.iter().filter(|id| people[*id].player.role.is_pitcher()).count();
                assert!((21..=25).contains(&pitchers), "season {season}, club {t}: {pitchers} pitchers");
                assert!(auto_lineup_of(&people, club, &model).is_some());
            }
            // Everyone alive is on a club or in the pool, once.
            let mut seen: Vec<PlayerId> = clubs.iter().flatten().chain(&free_agents).copied().collect();
            seen.sort_unstable();
            assert_eq!(seen, people.keys().copied().collect::<Vec<_>>());
            flows.push(rep.retired_unsigned.len() + rep.retired_old.len());
            levels.push(level(&people, &clubs, season + 1, &model));
        }
        let late: f64 = flows[10..].iter().sum::<usize>() as f64 / 40.0;
        assert!((140.0..=160.0).contains(&late), "{late} leave a year, 150 enter");
        for (y, l) in levels.iter().enumerate().step_by(5) {
            println!("year {y:2}: age {:.2}  fastball {:.2}  bat {:.2}  sprint {:.3}  hitter value {:+.2}  pitcher value {:+.2}  left {}", l.mean_age, l.fastball_mps, l.bat_speed_mps, l.sprint_mps, l.hitter_value, l.pitcher_value, if y == 0 { 0 } else { flows[y - 1] });
        }
        // No drift after the first years (the startup's selection is by league rank, the
        // clubs' is by worth, so the first years settle to the clubs' level): the mean of
        // years 10 to 30 is the mean of years 31 to 50, and no year is far from the mean.
        // The year-to-year movement is the classes' (270 players a year).
        let mean = |range: std::ops::RangeInclusive<usize>, f: &dyn Fn(&Level) -> f64| levels[range.clone()].iter().map(f).sum::<f64>() / range.count() as f64;
        let checks: [(&str, &dyn Fn(&Level) -> f64, f64, f64, f64); 4] = [
            ("fastball", &|l| l.fastball_mps, 0.06, 0.20, 0.25),
            ("bat speed", &|l| l.bat_speed_mps, 0.10, 0.20, 0.25),
            ("sprint", &|l| l.sprint_mps, 0.02, 0.05, 0.06),
            ("age", &|l| l.mean_age, 0.3, 0.6, 1.5),
        ];
        for (name, f, trend, band, from_start) in checks {
            let (early, late, all) = (mean(10..=30, f), mean(31..=50, f), mean(10..=50, f));
            assert!((early - late).abs() < trend, "{name}: years 10-30 {early}, years 31-50 {late}");
            for (y, l) in levels.iter().enumerate().skip(10) {
                assert!((f(l) - all).abs() < band, "{name}: year {y} {} against {all}", f(l));
            }
            // And the settled level is near the startup's.
            assert!((all - f(&start)).abs() < from_start, "{name}: {all} from {}", f(&start));
        }
    }

    /// Two seasons of a small league with real games: the offseason hands a whole league to
    /// the next season, and the next season plays to a champion.
    #[test]
    fn a_second_season_follows_the_first() {
        let mut l = League::new(21, 4, 6).unwrap();
        l.play_out(4);
        assert!(l.season_over());
        let (first_digest, first_schedule) = (l.digest(), l.schedule.digest());
        // The farm league played its season: 2 series a club, and its own books.
        assert_eq!(l.farm.games.len(), 12);
        assert!(l.farm.records.iter().all(|r| r.w + r.l == 6));
        assert!(l.farm.games.iter().all(|g| crate::farm::is_farm(g.game_id)));
        assert!(l.farm.stats.bat.keys().all(|id| !l.stats.bat.contains_key(id)), "a player batted at both levels with no move");
        // Playing time: a regular at either level has a full share, a hitter who sat has
        // none, a pitcher has the interim floor.
        let shares = l.shares(&OffConfig::default());
        for (c, club) in l.clubs.iter().enumerate() {
            for id in l.lineups[c].order.iter().chain(&l.farm.lineups[c].order).filter(|id| !l.people[*id].player.role.is_pitcher()) {
                assert!(shares[id] > 0.9, "regular {id}: {}", shares[id]);
            }
            let sat: Vec<&PlayerId> = club.iter().filter(|id| !l.people[*id].player.role.is_pitcher() && !l.lineups[c].order.contains(id) && !l.farm.lineups[c].order.contains(id)).collect();
            assert!(!sat.is_empty() && sat.iter().all(|id| shares[*id] == 0.0));
            assert!(club.iter().filter(|id| l.people[*id].player.role.is_pitcher()).all(|id| shares[id] == 1.0));
        }
        let champion = l.playoffs.as_ref().unwrap().champion.unwrap();
        let order = l.draft_order();
        // Every club once; the champion picks last.
        let mut sorted = order.clone();
        sorted.sort_unstable();
        assert_eq!(sorted, vec![0, 1, 2, 3]);
        assert_eq!(*order.last().unwrap(), champion);
        let before = l.next_player_id;
        let rep = l.offseason(&OffConfig::default()).unwrap();
        assert_eq!((l.season, l.day, l.games.len(), l.history.len()), (2, 0, 0, 1));
        assert_eq!(l.history[0].champion, Some(champion));
        assert_eq!(l.history[0].games, 12);
        assert_eq!(rep.drafted.len(), 20);
        assert_eq!(l.next_player_id, before + 36);
        assert_eq!(rep.drafted[0].0, order[0]);
        assert_ne!(l.schedule.digest(), first_schedule);
        // Each club is whole, and its lineup and active 26 are its own living players.
        for (c, club) in l.clubs.iter().enumerate() {
            assert_eq!(club.len(), 46);
            let line = &l.lineups[c];
            assert!(line.order.iter().chain(&line.rotation).all(|id| club.contains(id) && l.people.contains_key(id)));
            assert_eq!(l.active[c].len(), crate::lineup::ACTIVE);
            assert!(l.active[c].iter().all(|id| club.contains(id)));
        }
        l.play_out(4);
        assert!(l.season_over());
        assert_ne!(l.digest(), first_digest);
        assert!(l.records.iter().all(|r| r.w + r.l == 6));
    }

    /// The same inputs give the same turn-over, and a young player is worth more than his
    /// Value now.
    #[test]
    fn the_turn_over_repeats_and_worth_sees_the_future() {
        let teams = 6u16;
        let seeds = Seeds::new(5);
        let (model, generator, dev, cfg) = (ValueModel::first(), GenConfig::default(), DevConfig::default(), OffConfig::default());
        let run = || {
            let s = startup(&seeds, teams, 1, &BootConfig::for_teams(teams), &generator, &dev, &model);
            let mut people = s.people;
            let mut clubs: Vec<Vec<PlayerId>> = s.clubs.iter().map(|c| c.iter().map(|p| p.player).collect()).collect();
            let (mut fa, mut next) = (s.free_agents, s.next_player_id);
            let order: Vec<TeamId> = (0..teams).rev().collect();
            let rep = turn_over(&mut people, &mut clubs, &mut fa, &mut next, &seeds, 1, &|_| 1.0, &order, &cfg, &generator, &dev, &model);
            (people, clubs, fa, next, rep)
        };
        let (a, b) = (run(), run());
        assert_eq!(a.0, b.0);
        assert_eq!((&a.1, &a.2, a.3, &a.4), (&b.1, &b.2, b.3, &b.4));
        // The first pick went to the first club of the order.
        assert_eq!(a.4.drafted[0].0, teams - 1);
        let young = a.0.values().find(|p| p.player.age(2) <= 20).unwrap();
        assert!(worth(young, 2, &cfg, &generator, &model) > young.value(&model));
        let old = a.0.values().find(|p| p.player.age(2) >= 33).unwrap();
        assert!(worth(old, 2, &cfg, &generator, &model) <= old.value(&model));
    }
}
