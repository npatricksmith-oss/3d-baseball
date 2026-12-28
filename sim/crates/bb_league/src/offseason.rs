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
//! - **O3 re-sign** (§6.5). Contracts that paid their last season end. Each club says yes or
//!   no to each of its own players, at his ask of his own club; a "no" sends him to the market.
//! - **O4 draft** (§5.1). A class of nine players a club is made; five rounds, the same order
//!   every round, worst record first and the champion last. A club takes the player who is
//!   worth the most over his rookie deal, at the prices of the season's end
//!   ([`prospect_worth`]). A drafted player signs a rookie deal (§6.3). Undrafted players are discarded.
//! - **O5 free agency** (§6.6). Five rounds of offers; players are resolved in order of
//!   public Value rank and take the most total money. An unsigned player's ask falls 10%.
//! - **O6 cut-down.** Every club cuts its lowest players (by its general manager's worth) to
//!   46, and keeps at least 21 pitchers and 21 hitters (§3.1 item 2); a cut leaves dead money
//!   (§6.4). Then the clubs fill their places from the pool, at the player's last ask: first
//!   every club that is short of pitchers or of hitters takes that kind, one player a turn,
//!   before any club takes a player it does not need; then the free places. A place the pool
//!   cannot fill (nobody of the kind, or nobody the club can pay) goes to the best undrafted
//!   player of the new class on a rookie deal [C]. The players nobody signs are next season's
//!   free agents. A league that still has a club that is not whole is refused
//!   ([`OffError::Roster`]) and stays as it was.
//!
//! The cap holds at every step: a contract is added only through [`Books::can_add`], which
//! keeps room for every free place at the least salary.
//!
//! **Interim rules, until the steps that replace them are built.**
//!
//! - *The general managers decide*: their modes and personalities ([`crate::gm`]) decide
//!   contracts and cuts. A club's owner can make its choices in O3, O5 and O6 himself
//!   ([`WinterPlan`]). The places that are free after the cuts are always filled for him.
//! - *First Value weights*: the O1 refit (§7.1) and the scouting fog (B7) are not built; the
//!   public view is the truth.

use crate::attr::ATTR_COUNT;
use crate::bootstrap::{Person, typical_farm_rank};
use crate::codec::{Dec, DecodeError};
use crate::develop::{DevConfig, Growth, develop, public_projection, scheduled};
use crate::farm::{Farm, farm_lineups_seen};
use crate::generate::{GenConfig, generate};
use crate::gm::{Desk, Gm, GmConfig, need, pick_modes, score_of};
use crate::ledger::{Entry, Kind};
use crate::scout::{Exposure, FogConfig, Lens, PUBLIC, View};
use crate::lineup::{auto_active_seen, auto_lineup_seen};
use crate::money::{Books, ClubView, Contract, Market, Money, MoneyConfig};
use crate::names::NameSet;
use crate::picks::Pick;
use crate::player::{Enc, PlayerId, TeamId};
use crate::role::{CLUB_SHAPE, ROLE_COUNT, Role};
use crate::schedule::{ScheduleError, full_season, small_season};
use crate::season::{ClubRecord, GameRecord, League, Stats};
use crate::stream::{Seeds, rng};
use crate::value::ValueModel;
use bb_math::Purpose;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OffConfig {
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
        Self {
            retire_age: 35,
            draft_rounds: 5,
            class_per_club: 9,
            club_size: 46,
            min_kind: 21,
            now_weight: 0.5,
            project_to_age: 27,
        }
    }
}

impl OffConfig {
    /// The most pitchers, and the most hitters, a club holds (§3.1 item 2).
    pub fn max_kind(&self) -> usize {
        self.club_size - self.min_kind.min(self.club_size / 2)
    }
}

/// Why an offseason was refused. The league is as it was before.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OffError {
    /// The season and the playoffs are not over.
    SeasonNotOver,
    /// The next season has no schedule.
    Schedule(ScheduleError),
    /// After the turn-over this club is not whole: it must hold `club_size` players, and at
    /// least `min_kind` pitchers and `min_kind` hitters (league-spec §3.1 item 2).
    Roster { club: TeamId, players: usize, pitchers: usize },
    /// This club (or its farm club) cannot field a side and a rotation.
    NoLineup { club: TeamId, farm: bool },
    /// This club's active roster or farm club does not have its shape (§3.1 item 2).
    Levels { club: TeamId },
}

impl From<ScheduleError> for OffError {
    fn from(e: ScheduleError) -> Self {
        OffError::Schedule(e)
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
    /// Signed from the pool into a free place after the cut-down, at his last ask.
    pub signed: Vec<(TeamId, PlayerId)>,
    /// An undrafted player of the new class, signed on a rookie deal into a place the pool
    /// could not fill.
    pub undrafted: Vec<(TeamId, PlayerId)>,
    /// O3: a club kept a player whose contract ended.
    pub resigned: Vec<(TeamId, PlayerId)>,
    /// O3: a club let a player whose contract ended go to the market.
    pub released: Vec<(TeamId, PlayerId)>,
    /// O5: club, player and the round (from 0) he signed in.
    pub fa_signed: Vec<(TeamId, PlayerId, u8)>,
    /// All of these moves with their terms, in order, on day 0 of the season to come.
    pub ledger: Vec<Entry>,
    /// The dead money the cut-down made.
    pub dead_money: Money,
    /// O1: how each player who is still in the league changed.
    pub development: BTreeMap<PlayerId, Growth>,
    /// Choices of a [`WinterPlan`] that the rules do not allow. They were left out.
    pub refused: Vec<(TeamId, PlayerId)>,
    /// The winter stopped here for a club's own choice ([`League::winter`]).
    pub awaiting: Option<Awaiting>,
}

/// A club's own choices in one winter (league-spec §3.4 jobs 3 and 5), made one step at a time.
/// Its general manager makes the ones that are missing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WinterPlan {
    /// O3: the players it keeps, each at his ask, and for how many seasons. The others whose
    /// contracts ended go to the market. None: not chosen yet, or left to his assistant.
    pub keep: Option<BTreeMap<PlayerId, u8>>,
    /// O3 is over, and his assistant chose who stays ([`Office::auto_contracts`]).
    pub assistant_kept: bool,
    /// O5: its offers in each round so far, a salary and a number of seasons.
    pub offers: Vec<BTreeMap<PlayerId, (Money, u8)>>,
    /// O6: the players he cuts, to 46 or fewer. If they are too few, his general manager cuts
    /// the rest. None: not chosen yet.
    pub cuts: Option<BTreeSet<PlayerId>>,
}

impl WinterPlan {
    /// The first step (O3) is over, and with it the trades and the orders for this winter.
    pub fn begun(&self) -> bool {
        self.keep.is_some() || self.assistant_kept
    }

    /// The players the owner got himself. The cut-down spares them while it can.
    fn wants(&self, id: PlayerId) -> bool {
        self.keep.as_ref().is_some_and(|k| k.contains_key(&id))
            || self.offers.iter().any(|round| round.contains_key(&id))
    }
}

/// A step of the winter with a choice for a club's owner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WinterStep {
    /// O3: the players whose contracts ended.
    Contracts,
    /// O5: a round of free agency, from 0.
    FreeAgents(u32),
    /// O6: the last cuts.
    Cuts,
}

/// What a club may choose from where the winter stopped.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Awaiting {
    pub step: WinterStep,
    /// Each player, the salary he asks of this club, and the longest contract he may sign.
    /// Best first on the public view. Empty at the last cuts.
    pub asks: Vec<(PlayerId, Money, u8)>,
    /// The most one more contract may pay in each of the next five seasons ([`Books::room`]).
    pub room: [Money; 5],
}

/// The clubs' front offices in an offseason: the books, each club's general manager and
/// what the season just played showed.
pub struct Front<'a> {
    pub offices: &'a BTreeMap<TeamId, Office>,
    /// The picks of this draft that a trade moved, and who makes them.
    pub picks: &'a BTreeMap<Pick, TeamId>,
    /// The prices of the season's end, by which the clubs rank the prospects.
    pub draft_market: &'a Market,
    pub books: &'a mut Books,
    pub gms: &'a mut [Gm],
    /// Each club's share of games won in the season just played (none: no games).
    pub win_pct: &'a [Option<f64>],
    /// Each club's league.
    pub leagues: &'a [u8],
    pub money: &'a MoneyConfig,
    pub gm_cfg: &'a GmConfig,
    /// The scouting fog (league-spec §8) and each player's playing time to this winter.
    pub fog: FogConfig,
    pub exposure: &'a BTreeMap<PlayerId, Exposure>,
    /// Stop when this club has a choice to make that its [`WinterPlan`] does not hold.
    pub pause: Option<TeamId>,
    /// The clubs as they were at the season's last game: the year's growth belongs to them.
    /// None: no player moved since.
    pub played_for: Option<&'a [Vec<PlayerId>]>,
}

/// The money rules for an owner's own signings: like every general manager he keeps the
/// cushion free, so the cut-down can always fill his club.
pub fn own_budget(money: &MoneyConfig, cfg: &GmConfig) -> MoneyConfig {
    MoneyConfig {
        cap: money.cap - cfg.cushion.min(money.cap),
        ..*money
    }
}

/// A club may hold one more player of this kind (pitcher or hitter): it stays at or under
/// the most the role shape allows (§3.1 item 2), so the cut-down never has to cut him.
fn kind_fits(
    people: &BTreeMap<PlayerId, Person>,
    club: &[PlayerId],
    pitcher: bool,
    cfg: &OffConfig,
) -> bool {
    club.iter()
        .filter(|id| people[*id].player.role.is_pitcher() == pitcher)
        .count()
        < cfg.max_kind()
}

/// The worth to their general manager of a club's players of one role, best first.
fn at_role(lens: &Lens, t: TeamId, club: &[PlayerId], role: Role, gm: &Gm, desk: &Desk) -> Vec<f64> {
    let mut v: Vec<f64> = club.iter().filter(|id| lens.player(**id).role == role).map(|id| gm.worth(&lens.view(t, *id), desk)).collect();
    v.sort_by(|a, b| b.total_cmp(a));
    v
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
    worth_at(&p.player, &p.attrs.grades(p.player.role), season, cfg, generator, model)
}

/// The same as a club's scouts read him.
pub fn worth_of(v: &View, season: i32, cfg: &OffConfig, generator: &GenConfig, model: &ValueModel) -> f64 {
    worth_at(v.player, &v.grades, season, cfg, generator, model)
}

fn worth_at(player: &crate::player::Player, now: &[f64; ATTR_COUNT], season: i32, cfg: &OffConfig, generator: &GenConfig, model: &ValueModel) -> f64 {
    let role = player.role;
    let age = player.age(season);
    let at = cfg.project_to_age.max(age + 2);
    let later: [f64; ATTR_COUNT] = core::array::from_fn(|i| if crate::attr::Attr::ALL[i].applies(role) { public_projection(crate::attr::Attr::ALL[i], now[i], age, at, &generator.gap_mean) } else { 0.0 });
    let pitches = player.arsenal.len();
    cfg.now_weight * model.value(role, now, pitches) + (1.0 - cfg.now_weight) * model.value(role, &later, pitches)
}

/// The fewest players of a role a club keeps through the cut-down, so it can field a side
/// and a rotation [C].
pub(crate) fn min_of(role: Role) -> usize {
    match role {
        Role::SP => 6,
        Role::RP => 4,
        Role::C => 2,
        _ => 1,
    }
}

fn draft_class(people: &BTreeMap<PlayerId, Person>, next_player_id: &mut PlayerId, seeds: &Seeds, next: i32, generator: &GenConfig, count: u32) -> BTreeMap<PlayerId, Person> {
    let mut names: NameSet = people.values().map(|p| (p.player.given, p.player.family)).collect();
    let mut class: BTreeMap<PlayerId, Person> = BTreeMap::new();
    for _ in 0..count {
        let g = generate(seeds.stream(), *next_player_id, next, generator, &mut names);
        *next_player_id += 1;
        let attrs = scheduled(g.player.role, &g.blueprint, g.player.draft_age as i32);
        class.insert(g.player.id, Person { player: g.player, blueprint: g.blueprint, attrs });
    }
    class
}

/// What a prospect with these grades is worth above the least salary over his rookie deal, in
/// `market`: in his first season, and in the later ones together. The third number is his
/// Value above his role's level in all those seasons together, which also ranks the men who are
/// worth no more than the least salary. A trade prices a pick by this worth, and the draft
/// boards follow it.
pub(crate) fn prospect_worth(
    player: &crate::player::Player,
    grades: &[f64; ATTR_COUNT],
    market: &Market,
    money: &MoneyConfig,
    generator: &GenConfig,
    model: &ValueModel,
) -> (f64, f64, f64) {
    let seasons = money.rookie_guard_season - 1 + i32::from(money.rookie_years);
    let mut worth = (0.0, 0.0, 0.0);
    for k in 0..seasons {
        let score = score_of(
            player,
            grades,
            player.class_season,
            k,
            market,
            generator,
            model,
        );
        let above = (market.dollars(score, money) as f64 - money.min_salary as f64).max(0.0);
        if k == 0 {
            worth.0 = above;
        } else {
            worth.1 += above;
        }
        worth.2 += score;
    }
    worth
}

/// Each club's own draft board, best first: its scouts' reading of each prospect in `lens`
/// (§7.3 item 3, §8), at what he is worth in `market` over his rookie deal
/// ([`prospect_worth`]). So a club drafts the men whom it would pay the most for in a trade.
fn draft_boards(
    lens: &Lens,
    clubs: &[TeamId],
    market: &Market,
    money: &MoneyConfig,
    generator: &GenConfig,
    model: &ValueModel,
) -> Vec<Vec<PlayerId>> {
    let board = |t: &TeamId| {
        let mut board: Vec<(PlayerId, f64, f64)> = lens
            .players()
            .map(|p| {
                let grades = lens.view(*t, p.id).grades;
                let (first, rest, score) =
                    prospect_worth(p, &grades, market, money, generator, model);
                (p.id, first + rest, score)
            })
            .collect();
        board.sort_by(|a, b| {
            let worth = b.1.total_cmp(&a.1).then(b.2.total_cmp(&a.2));
            worth.then(a.0.cmp(&b.0))
        });
        board.into_iter().map(|x| x.0).collect()
    };
    clubs.iter().map(board).collect()
}

/// The league's players move from `season` (just played) to the next: O1, O2, O4 and O6
/// (module header). `share` is each player's playing-time share of `season`; `draft_order`
/// is the order of every draft round. The same inputs give the same league.
#[allow(clippy::too_many_arguments)]
pub fn turn_over(
    people: &mut BTreeMap<PlayerId, Person>,
    clubs: &mut [Vec<PlayerId>],
    free_agents: &mut Vec<PlayerId>,
    part_season: &dyn Fn(PlayerId) -> bool,
    next_player_id: &mut PlayerId,
    seeds: &Seeds,
    season: i32,
    share: &dyn Fn(PlayerId) -> f64,
    draft_order: &[TeamId],
    cfg: &OffConfig,
    generator: &GenConfig,
    dev: &DevConfig,
    model: &ValueModel,
    front: &mut Front,
) -> Result<OffseasonReport, OffError> {
    let mut rep = OffseasonReport::default();
    let next = season + 1;
    let teams = clubs.len();
    let front_picks = front.picks;

    // O1: development. Ages go up.
    let club_of: BTreeMap<PlayerId, TeamId> = front
        .played_for
        .unwrap_or(clubs)
        .iter()
        .enumerate()
        .flat_map(|(t, club)| club.iter().map(move |id| (*id, t as TeamId)))
        .collect();
    let teaching = crate::develop::teaching(seeds.stream(), teams as u16);
    for p in people.values_mut() {
        let (id, age) = (p.player.id, p.player.age(season));
        let played = share(id);
        let dev = dev.at(&teaching, club_of.get(&id).copied());
        let changes = develop(p.player.role, &p.blueprint, &mut p.attrs, age, played, &dev);
        let growth = Growth::new(club_of.get(&id).copied(), played, &changes);
        rep.development.insert(id, growth);
    }

    // O2: retirement.
    // Only a player unsigned for the whole season retires (§5.4): one a trade cut during
    // the season stays in the pool and takes part in free agency.
    let mut still_unsigned: Vec<PlayerId> = Vec::new();
    for id in free_agents.drain(..) {
        if part_season(id) {
            still_unsigned.push(id);
            continue;
        }
        people.remove(&id);
        front.books.asks.remove(&id);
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
            front.books.contracts.remove(&id);
            rep.retired_old.push((t as TeamId, id));
        }
    }

    // O3: contracts that paid their last season end; each club says yes or no to its own
    // players, one turn each, at the player's ask of his own club (§6.5).
    let money = front.money;
    let ended: BTreeSet<PlayerId> = front.books.expire(next, &|id| people[&id].player.class_season, money).into_iter().collect();
    // From here the general managers judge players through their clubs' scouting (§7.2).
    let lens = Lens::new(people, clubs, front.exposure.clone(), seeds.stream(), front.fog, next);
    let market = Market::new(&lens, teams as u16, model, money);
    let rank: BTreeMap<PlayerId, usize> = market.order.iter().enumerate().map(|(i, (id, _))| (*id, i)).collect();
    for (g, m) in front.gms.iter_mut().zip(pick_modes(&lens, clubs, front.leagues, &market, model, front.gm_cfg)) {
        g.mode = m;
    }
    let desk = Desk { market: &market, generator, model, money, cfg: front.gm_cfg, season: next };
    let places = cfg.club_size as u32;
    // Who makes each pick, and the contracts a club may hold from the draft to the last cuts.
    let holder = |round: u8, club: TeamId| {
        front_picks
            .get(&Pick { round, club })
            .copied()
            .unwrap_or(club)
    };
    let mut picks_held = vec![0; teams];
    for round in 0..cfg.draft_rounds as u8 {
        for club in 0..teams as TeamId {
            picks_held[holder(round, club) as usize] += 1;
        }
    }
    let draft_places: Vec<u32> = picks_held
        .iter()
        .map(|n| places + cfg.draft_rounds.max(*n))
        .collect();
    let view = |people: &BTreeMap<PlayerId, Person>, club: &[PlayerId], t: usize, id: PlayerId, last_club: &BTreeMap<PlayerId, TeamId>| {
        let p = &people[&id];
        let mine = p.value(model);
        ClubView {
            win_pct: front.win_pct[t],
            own_club: last_club.get(&id) == Some(&(t as TeamId)),
            better_at_position: club.iter().any(|x| *x != id && people[x].player.role == p.player.role && people[x].value(model) > mine),
        }
    };
    let mut pool: Vec<PlayerId> = still_unsigned;
    let mut last_club: BTreeMap<PlayerId, TeamId> = BTreeMap::new();
    let offices = front.offices;
    let plan = |t: usize| offices.get(&(t as TeamId)).map(|o| &o.winter);
    // Does the owner leave this job to his assistant?
    let leaves = |t: TeamId, job: fn(&Office) -> bool| offices.get(&t).is_some_and(job);
    let own = own_budget(money, front.gm_cfg);
    if let Some(t) = front
        .pause
        .filter(|t| plan(*t as usize).is_none_or(|p| !p.begun()))
    {
        let c = t as usize;
        let (mut leaving, staying): (Vec<PlayerId>, Vec<PlayerId>) =
            clubs[c].iter().partition(|id| ended.contains(id));
        leaving.sort_by_key(|id| rank[id]);
        last_club.extend(leaving.iter().map(|id| (*id, t)));
        let asks = leaving
            .iter()
            .map(|id| {
                let p = &people[id].player;
                let sees = view(people, &staying, c, *id, &last_club);
                let ask = money.club_ask(market.ask(*id, money), p.traits, &sees);
                (*id, ask, money.max_years(p.age(next)))
            })
            .collect();
        let room = front.books.room(t, &staying, next, draft_places[c], &own);
        clubs[c] = staying;
        rep.awaiting = Some(Awaiting {
            step: WinterStep::Contracts,
            asks,
            room,
        });
        return Ok(rep);
    }
    // `t` is the club's id in every call below, not only an index.
    #[allow(clippy::needless_range_loop)]
    for t in 0..teams {
        let mut expiring: Vec<PlayerId> = clubs[t].iter().copied().filter(|id| ended.contains(id)).collect();
        expiring.sort_by_key(|id| rank[id]);
        clubs[t].retain(|id| !ended.contains(id));
        for id in &expiring {
            last_club.insert(*id, t as TeamId);
        }
        let gm = front.gms[t];
        let budget = gm.budget(money, front.gm_cfg);
        let keep = plan(t).and_then(|p| p.keep.as_ref());
        for id in keep.into_iter().flat_map(|k| k.keys()) {
            if !expiring.contains(id) {
                rep.refused.push((t as TeamId, *id));
            }
        }
        // The owner's players sign for what they asked when he chose, whoever else he keeps.
        let quoted = keep.map(|_| clubs[t].clone());
        for id in expiring {
            let p = &people[&id];
            let mates = quoted.as_ref().unwrap_or(&clubs[t]);
            let sees = view(people, mates, t, id, &last_club);
            let ask = money.club_ask(market.ask(id, money), p.player.traits, &sees);
            let years = if let Some(keep) = keep {
                // The owner's own choice.
                let allowed = |y: &u8| {
                    (1..=money.max_years(p.player.age(next))).contains(y)
                        && kind_fits(people, &clubs[t], p.player.role.is_pitcher(), cfg)
                        && front
                            .books
                            .can_add(
                                t as TeamId,
                                &clubs[t],
                                ask,
                                next,
                                *y,
                                places,
                                draft_places[t],
                                &own,
                            )
                            .is_ok()
                };
                let years = keep.get(&id).copied();
                if years.is_some_and(|y| !allowed(&y)) {
                    rep.refused.push((t as TeamId, id));
                }
                years.filter(allowed)
            } else {
                let seen = lens.view(t as TeamId, id);
                let want = need(
                    gm.worth(&seen, &desk),
                    p.player.role,
                    &at_role(&lens, t as TeamId, &clubs[t], p.player.role, &gm, &desk),
                    front.gm_cfg,
                );
                let yearly = gm.yearly(&seen, &desk);
                // The longest contract he would give and can pay for. The draft is still to come:
                // room for 51 at the least salary.
                (1..=yearly.len() as u8).rev().find(|y| {
                    gm.accepts(&yearly, *y, ask, want, front.gm_cfg)
                        && front
                            .books
                            .can_add(
                                t as TeamId,
                                &clubs[t],
                                ask,
                                next,
                                *y,
                                places,
                                draft_places[t],
                                &budget,
                            )
                            .is_ok()
                })
            };
            match years {
                Some(years) if kind_fits(people, &clubs[t], p.player.role.is_pitcher(), cfg) => {
                    let contract = Contract::new(ask, next, years);
                    front.books.sign(id, contract).expect("his contract ended");
                    rep.ledger
                        .push(Entry::contract(0, t as TeamId, id, Kind::Kept, &contract));
                    clubs[t].push(id);
                    rep.resigned.push((t as TeamId, id));
                }
                _ => {
                    pool.push(id);
                    rep.released.push((t as TeamId, id));
                    rep.ledger
                        .push(Entry::leaves(0, t as TeamId, id, Kind::LetGo, 0));
                }
            }
        }
    }

    // O4: the draft. The class is made for the season about to be played.
    let mut class = draft_class(people, next_player_id, seeds, next, generator, cfg.class_per_club * teams as u32);
    let picks: Vec<(TeamId, PlayerId)> = {
        let class_lens = Lens::new(&class, &[], BTreeMap::new(), seeds.stream(), front.fog, next);
        let everyone: Vec<TeamId> = (0..teams as TeamId).collect();
        let mut boards = draft_boards(
            &class_lens,
            &everyone,
            front.draft_market,
            money,
            generator,
            model,
        );
        for (t, board) in boards.iter_mut().enumerate() {
            // Stable sort keeps the scout order for every unranked prospect.
            let office = front.offices.get(&(t as TeamId));
            if let Some(office) = office.filter(|o| !o.auto_draft) {
                board.sort_by_key(|id| {
                    let place = office.priority.iter().position(|x| x == id);
                    place.unwrap_or(usize::MAX)
                });
            }
        }
        let mut taken: BTreeSet<PlayerId> = BTreeSet::new();
        let mut picks = Vec::new();
        'draft: for round in 0..cfg.draft_rounds as u8 {
            for turn in draft_order {
                let t = holder(round, *turn);
                let Some(id) = boards[t as usize]
                    .iter()
                    .copied()
                    .find(|id| !taken.contains(id))
                else {
                    break 'draft;
                };
                taken.insert(id);
                picks.push((t, id));
            }
        }
        picks
    };
    for (t, id) in picks {
        people.insert(id, class.remove(&id).expect("on the board"));
        clubs[t as usize].push(id);
        let contract = Contract::rookie(next, money);
        front.books.sign(id, contract).expect("a new player");
        rep.drafted.push((t, id));
        rep.ledger
            .push(Entry::contract(0, t, id, Kind::Drafted, &contract));
    }

    // O5: free agency (§6.6). Each round every club may offer; then the players are resolved
    // in order of public Value rank. A club offers to the players worth their ask to it, the
    // most surplus first, at most one of a role a round, and only what it can pay for if all
    // say yes.
    pool.sort_by_key(|id| rank[id]);
    let lens = Lens::new(people, clubs, front.exposure.clone(), seeds.stream(), front.fog, next);
    for round in 0..money.fa_rounds {
        let planned = |t: usize| plan(t).and_then(|p| p.offers.get(round as usize));
        let ask_of = |clubs: &[Vec<PlayerId>], t: usize, id: PlayerId| {
            let sees = view(people, &clubs[t], t, id, &last_club);
            let ask = money.dropped(market.ask(id, money), round);
            money.club_ask(ask, people[&id].player.traits, &sees)
        };
        let unchosen =
            |t: &TeamId| planned(*t as usize).is_none() && !leaves(*t, |o| o.auto_signings);
        if let Some(t) = front.pause.filter(unchosen) {
            let c = t as usize;
            let terms = |id: &PlayerId| {
                let most = money.max_years(people[id].player.age(next));
                (*id, ask_of(clubs, c, *id), most)
            };
            rep.awaiting = Some(Awaiting {
                step: WinterStep::FreeAgents(round),
                asks: pool.iter().map(terms).collect(),
                room: front.books.room(t, &clubs[c], next, places, &own),
            });
            return Ok(rep);
        }
        let mut offers: BTreeMap<PlayerId, Vec<(TeamId, Money, u8, Money)>> = BTreeMap::new();
        for t in draft_order {
            let t = *t as usize;
            if let Some(planned) = planned(t) {
                // The owner's own offers. He must be able to pay for all of them.
                let mut trial = front.books.clone();
                let mut held = clubs[t].clone();
                for (id, (salary, years)) in planned {
                    let free = pool.contains(id);
                    let ask = if free { ask_of(clubs, t, *id) } else { 0 };
                    if !free
                        || *salary < ask
                        || *salary % crate::money::STEP != 0
                        || *years > money.max_years(people[id].player.age(next))
                        || !kind_fits(people, &held, people[id].player.role.is_pitcher(), cfg)
                        || trial
                            .can_add(
                                t as TeamId,
                                &held,
                                *salary,
                                next,
                                *years,
                                draft_places[t],
                                places,
                                &own,
                            )
                            .is_err()
                    {
                        rep.refused.push((t as TeamId, *id));
                        continue;
                    }
                    let contract = Contract::new(*salary, next, *years);
                    trial.sign(*id, contract).expect("a free agent");
                    held.push(*id);
                    let offer = (t as TeamId, *salary, *years, ask);
                    offers.entry(*id).or_default().push(offer);
                }
                continue;
            }
            let gm = front.gms[t];
            let budget = gm.budget(money, front.gm_cfg);
            let by_role: Vec<Vec<f64>> = Role::ALL.iter().map(|r| at_role(&lens, t as TeamId, &clubs[t], *r, &gm, &desk)).collect();
            let mut wanted: Vec<(f64, PlayerId, Money, Money, Vec<f64>, f64)> = Vec::new();
            for id in &pool {
                let p = &people[id];
                let ask = ask_of(clubs, t, *id);
                let salary = gm.offer(ask, &desk);
                let seen = lens.view(t as TeamId, *id);
                let want = need(gm.worth(&seen, &desk), p.player.role, &by_role[p.player.role.index()], front.gm_cfg);
                let yearly = gm.yearly(&seen, &desk);
                // His best contract's surplus orders the club's offers.
                let surplus = (1..=yearly.len() as u8).filter(|y| gm.accepts(&yearly, *y, salary, want, front.gm_cfg)).map(|y| (gm.per_season(&yearly, y, front.gm_cfg) * want - salary as f64) * y as f64).fold(f64::NEG_INFINITY, f64::max);
                if surplus > f64::NEG_INFINITY {
                    wanted.push((surplus, *id, salary, ask, yearly, want));
                }
            }
            wanted.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
            let mut trial = front.books.clone();
            let mut held = clubs[t].clone();
            let mut roles = [false; ROLE_COUNT];
            for (_, id, salary, ask, yearly, want) in wanted {
                let p = &people[&id];
                if roles[p.player.role.index()] || !kind_fits(people, &held, p.player.role.is_pitcher(), cfg) {
                    continue;
                }
                let years = (1..=yearly.len() as u8).rev().find(|y| {
                    gm.accepts(&yearly, *y, salary, want, front.gm_cfg)
                        && trial
                            .can_add(
                                t as TeamId,
                                &held,
                                salary,
                                next,
                                *y,
                                draft_places[t],
                                places,
                                &budget,
                            )
                            .is_ok()
                });
                if let Some(years) = years {
                    trial.sign(id, Contract::new(salary, next, years)).expect("a free agent");
                    held.push(id);
                    roles[p.player.role.index()] = true;
                    offers.entry(id).or_default().push((t as TeamId, salary, years, ask));
                }
            }
        }
        let mut asked: Vec<PlayerId> = offers.keys().copied().collect();
        asked.sort_by_key(|id| rank[id]);
        for id in asked {
            // The most total money; then the higher salary; then the club his traits like
            // (the lower ask); then the draw (§6.6 item 2). An offer the club can no longer
            // pay for is void.
            let best = offers[&id]
                .iter()
                .filter(|(t, _, _, _)| {
                    kind_fits(
                        people,
                        &clubs[*t as usize],
                        people[&id].player.role.is_pitcher(),
                        cfg,
                    )
                })
                .filter(|(t, salary, years, _)| {
                    front
                        .books
                        .can_add(
                            *t,
                            &clubs[*t as usize],
                            *salary,
                            next,
                            *years,
                            draft_places[*t as usize],
                            places,
                            &if planned(*t as usize).is_some() {
                                own
                            } else {
                                front.gms[*t as usize].budget(money, front.gm_cfg)
                            },
                        )
                        .is_ok()
                })
                .map(|(t, salary, years, ask)| {
                    (
                        (
                            *salary as u64 * *years as u64,
                            *salary,
                            core::cmp::Reverse(*ask),
                        ),
                        rng(
                            seeds.stream(),
                            Purpose::TieBreak,
                            id,
                            *t,
                            (next as u32).wrapping_mul(8).wrapping_add(round),
                        )
                        .uniform(),
                        *t,
                        *salary,
                        *years,
                    )
                })
                .max_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)).then(b.2.cmp(&a.2)));
            if let Some((_, _, t, salary, years)) = best {
                let contract = Contract::new(salary, next, years);
                front.books.sign(id, contract).expect("a free agent");
                rep.ledger
                    .push(Entry::contract(0, t, id, Kind::Signed, &contract));
                clubs[t as usize].push(id);
                pool.retain(|x| *x != id);
                rep.fa_signed.push((t, id, round as u8));
            }
        }
    }

    // O6: the cut-down, then the short clubs sign from the pool (the pool's order is by the
    // public view).
    let unchosen = |t: &TeamId| {
        plan(*t as usize).is_none_or(|p| p.cuts.is_none()) && !leaves(*t, |o| o.auto_cuts)
    };
    if let Some(t) = front.pause.filter(unchosen) {
        rep.awaiting = Some(Awaiting {
            step: WinterStep::Cuts,
            asks: Vec::new(),
            room: front.books.room(t, &clubs[t as usize], next, places, money),
        });
        return Ok(rep);
    }
    let w = |id: PlayerId| worth_of(&lens.view(PUBLIC, id), next, cfg, generator, model);
    let mut by_role: Vec<Vec<f64>> = vec![Vec::new(); ROLE_COUNT];
    for id in clubs.iter().flatten() {
        by_role[people[id].player.role.index()].push(w(*id));
    }
    let mut repl = [0.0; ROLE_COUNT];
    for (r, v) in by_role.iter_mut().enumerate() {
        v.sort_by(|a, b| b.total_cmp(a));
        repl[r] = v.get((CLUB_SHAPE[r] as usize * teams).saturating_sub(1)).or(v.last()).copied().unwrap_or(0.0);
    }
    let score: BTreeMap<PlayerId, f64> = people.values().map(|p| (p.player.id, w(p.player.id) - repl[p.player.role.index()])).collect();
    // §3.1 item 2: at least `min_kind` pitchers and `min_kind` hitters among the club's players.
    let (size, min_kind) = (cfg.club_size, cfg.min_kind.min(cfg.club_size / 2));
    let max_kind = size - min_kind;
    let pitchers_of = |club: &[PlayerId], people: &BTreeMap<PlayerId, Person>| club.iter().filter(|id| people[*id].player.role.is_pitcher()).count();
    for (t, club) in clubs.iter_mut().enumerate() {
        // The owner's own cuts: players of his club, so that enough of each kind stay and the
        // club can still pay the least salary for each free place.
        for &id in plan(t).and_then(|p| p.cuts.as_ref()).into_iter().flatten() {
            let mut after = front.books.clone();
            let stay: Vec<PlayerId> = club.iter().copied().filter(|x| *x != id).collect();
            // Only his own kind must stay whole: the free places can fill the other one.
            let pitcher = people.get(&id).is_some_and(|p| p.player.role.is_pitcher());
            let pitchers = pitchers_of(&stay, people);
            let kind = if pitcher {
                pitchers
            } else {
                stay.len() - pitchers
            };
            let dead = if stay.len() < club.len() {
                after.cut(t as TeamId, id, next).ok()
            } else {
                None
            };
            let Some(dead) = dead.filter(|_| {
                kind >= min_kind && after.holds(t as TeamId, &stay, next, places, money)
            }) else {
                rep.refused.push((t as TeamId, id));
                continue;
            };
            *front.books = after;
            *club = stay;
            pool.push(id);
            last_club.insert(id, t as TeamId);
            rep.dead_money += dead;
            rep.cut.push((t as TeamId, id));
            rep.ledger
                .push(Entry::leaves(0, t as TeamId, id, Kind::Released, dead));
        }
        // Each general manager cuts by his own worth of his players.
        let mine: BTreeMap<PlayerId, f64> = club.iter().map(|id| (*id, front.gms[t].worth(&lens.view(t as TeamId, *id), &desk))).collect();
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
            // The players the owner got himself this winter go last.
            let wanted = |id: &PlayerId| plan(t).is_some_and(|p| p.wants(*id));
            let lowest = |kind: Option<bool>, guard: bool, spare: bool| {
                club.iter()
                    .copied()
                    .filter(|id| !spare || !wanted(id))
                    .filter(|id| {
                        let pitcher = people[id].player.role.is_pitcher();
                        kind.map_or(if pitcher { pitchers > min_kind } else { hitters > min_kind }, |k| pitcher == k)
                    })
                    .filter(|id| !guard || count(people[id].player.role) > min_of(people[id].player.role))
                    .min_by(|a, b| mine[a].total_cmp(&mine[b]).then(b.cmp(a)))
            };
            let id = [(true, true), (false, true), (true, false), (false, false)]
                .into_iter()
                .find_map(|(guard, spare)| lowest(kind, guard, spare))
                .expect("a club over its size has players");
            club.retain(|x| *x != id);
            pool.push(id);
            last_club.insert(id, t as TeamId);
            let dead = front
                .books
                .cut(t as TeamId, id, next)
                .expect("a rostered player has a contract");
            rep.dead_money += dead;
            rep.cut.push((t as TeamId, id));
            rep.ledger
                .push(Entry::leaves(0, t as TeamId, id, Kind::Released, dead));
        }
    }
    pool.sort_by(|a, b| score[b].total_cmp(&score[a]).then(a.cmp(b)));
    // First the needs: every club short of a kind takes that kind, one player a turn, before
    // any club takes a player it does not need (a scarce kind is not used up by a club that
    // has enough of it). Then the free places.
    for needs_only in [true, false] {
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
            let short = (min_kind.saturating_sub(pitchers), min_kind.saturating_sub(hitters));
            // The best player in the pool, of a kind the club can still take; a kind it must
            // fill first.
            let must = if short.0 > 0 && (needs_only || short.0 >= free) {
                Some(true)
            } else if short.1 > 0 && (needs_only || short.1 >= free) {
                Some(false)
            } else {
                None
            };
            if needs_only && must.is_none() {
                continue;
            }
            // He signs for one season at his last ask (§6.6 item 4), if the club can pay it.
            let last_ask = |id: PlayerId| money.club_ask(money.dropped(market.ask(id, money), money.fa_rounds), people[&id].player.traits, &view(people, club, *t as usize, id, &last_club));
            // A club never signs back a player whom its owner cut himself.
            let own_cut = |id: &PlayerId| {
                rep.cut.contains(&(*t, *id))
                    && plan(*t as usize).is_some_and(|p| p.cuts.iter().flatten().any(|x| x == id))
            };
            let fits = |id: &PlayerId| {
                let pitcher = people[id].player.role.is_pitcher();
                !own_cut(id) && must.map_or(if pitcher { pitchers < max_kind } else { hitters < max_kind }, |k| pitcher == k) && front.books.can_add(*t, club, last_ask(*id), next, 1, places, places, money).is_ok()
            };
            let Some(at) = pool.iter().position(fits) else { continue };
            let id = pool[at];
            let salary = last_ask(id);
            pool.remove(at);
            let contract = Contract::new(salary, next, 1);
            front.books.sign(id, contract).expect("a free agent");
            club.push(id);
            rep.signed.push((*t, id));
            rep.ledger
                .push(Entry::contract(0, *t, id, Kind::Signed, &contract));
            any = true;
        }
        if !any {
            break;
        }
      }
    }
    // The players nobody signed ask their last price all season.
    front.books.asks = pool.iter().map(|id| (*id, money.dropped(market.ask(*id, money), money.fa_rounds))).collect();
    *free_agents = pool;

    // A place the pool could not fill goes to the best undrafted player of the class (by the
    // public view), of the kind the club is short of, on a rookie deal: the least salary,
    // which the cap always has room for (`Books::can_add` keeps it for every free place).
    let undrafted: Vec<(PlayerId, bool, f64)> = {
        let class_lens = Lens::new(&class, &[], BTreeMap::new(), seeds.stream(), front.fog, next);
        let mut v: Vec<(PlayerId, bool, f64)> = class.values().map(|p| (p.player.id, p.player.role.is_pitcher(), worth_of(&class_lens.view(PUBLIC, p.player.id), next, cfg, generator, model))).collect();
        v.sort_by(|a, b| b.2.total_cmp(&a.2).then(a.0.cmp(&b.0)));
        v
    };
    let mut left: Vec<(PlayerId, bool)> = undrafted.into_iter().map(|x| (x.0, x.1)).collect();
    loop {
        let mut any = false;
        for t in draft_order {
            let club = &mut clubs[*t as usize];
            if club.len() >= size {
                continue;
            }
            let pitchers = pitchers_of(club, people);
            let hitters = club.len() - pitchers;
            let want = if pitchers < min_kind {
                Some(true)
            } else if hitters < min_kind {
                Some(false)
            } else {
                None
            };
            let Some(at) = left.iter().position(|(_, pitcher)| want.map_or(if *pitcher { pitchers < max_kind } else { hitters < max_kind }, |k| *pitcher == k)) else { continue };
            if front.books.can_add(*t, club, money.min_salary, next, 1, places, places, money).is_err() {
                continue;
            }
            let (id, _) = left.remove(at);
            people.insert(id, class.remove(&id).expect("in the class"));
            let contract = Contract::rookie(next, money);
            front.books.sign(id, contract).expect("a new player");
            club.push(id);
            rep.undrafted.push((*t, id));
            rep.ledger
                .push(Entry::contract(0, *t, id, Kind::Signed, &contract));
            any = true;
        }
        if !any {
            break;
        }
    }
    rep.discarded = class.len() as u32;

    // Every club is whole, or the turn-over is refused.
    for (t, club) in clubs.iter().enumerate() {
        let pitchers = pitchers_of(club, people);
        if club.len() != size || pitchers < min_kind || club.len() - pitchers < min_kind {
            return Err(OffError::Roster { club: t as TeamId, players: club.len(), pitchers });
        }
    }
    Ok(rep)
}

/// Per-club instructions. An empty list lets the scouts make every pick.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Office {
    pub manual_trades: bool,
    pub auto_draft: bool,
    /// The assistant makes the club's call-ups too.
    pub auto_moves: bool,
    /// The other clubs send him no trade offers. (They send none either while his assistant
    /// makes the trades: he answers them himself.)
    pub no_offers: bool,
    /// The assistant makes the owner's choices of the winter too (league-spec §3.4 jobs 3, 5
    /// and 7), when the owner goes through it himself: who stays of the players whose
    /// contracts ended,
    pub auto_contracts: bool,
    /// the offers to free agents,
    pub auto_signings: bool,
    /// and the last cuts.
    pub auto_cuts: bool,
    pub priority: Vec<PlayerId>,
    /// The owner's own choices of the coming winter.
    pub winter: WinterPlan,
}

impl League {
    /// A preview uses the very same class IDs and draws as O4. A name can
    /// change if a namesake retires before the draft. Rankings follow IDs.
    pub fn prospects(&self) -> BTreeMap<PlayerId, Person> {
        let mut first = self.next_player_id;
        draft_class(&self.people, &mut first, &self.seeds, self.season + 1, &GenConfig::default(), OffConfig::default().class_per_club * self.teams.len() as u32)
    }

    /// The next draft class ([`League::prospects`]) as the clubs' scouts see it.
    pub fn class_lens<'a>(&self, class: &'a BTreeMap<PlayerId, Person>) -> Lens<'a> {
        let (seed, next) = (self.seeds.stream(), self.season + 1);
        Lens::new(class, &[], BTreeMap::new(), seed, self.fog, next)
    }

    /// The market that the draft boards read: the league's public prices now. The winter keeps
    /// those of the season's end, so the board that a club was shown is the board it drafts from.
    pub(crate) fn draft_market(&self) -> Market {
        let clubs = self.teams.len() as u16;
        Market::new(&self.lens(), clubs, &ValueModel::first(), &self.money)
    }

    /// The order in which a club's scouts would draft the class, before its own priorities.
    /// It is the order O4 uses: a prospect has no results for the winter's model to read.
    pub fn draft_board(&self, class: &Lens, club: TeamId) -> Vec<PlayerId> {
        let (market, generator) = (self.draft_market(), GenConfig::default());
        let model = ValueModel::first();
        draft_boards(class, &[club], &market, &self.money, &generator, &model).remove(0)
    }

    /// The winter after a finished season, as far as club `club`'s [`WinterPlan`] goes: the
    /// league where it stopped, and what has happened. The winter is run from its start each
    /// time and draws nothing new, so a choice that was made keeps its result. With a whole plan
    /// `awaiting` is none and the league is the next season's.
    pub fn winter(
        &self,
        club: TeamId,
        cfg: &OffConfig,
    ) -> Result<(League, OffseasonReport), OffError> {
        if !self.season_over() {
            return Err(OffError::SeasonNotOver);
        }
        let mut next = self.clone();
        let rep = next.turn(cfg, Some(club))?;
        Ok((next, rep))
    }

    /// The season and the playoffs are over.
    pub fn season_over(&self) -> bool {
        self.playoffs.as_ref().is_some_and(|p| p.champion.is_some())
    }

    /// Each player's playing-time share of the season played so far (§5.2 item 2): the two
    /// levels added, each against that level's club games. A hitter's plate appearances over 2
    /// a club game; a pitcher's starts over one in 7 club games and his relief appearances over
    /// one in 4 (whichever role he was made with: a starter without a place in the rotation
    /// works in relief); at most 1. A free agent did not play: his share is 0.
    pub fn shares(&self) -> BTreeMap<PlayerId, f64> {
        // The regular season's games: `Stats` count no playoff game either.
        let starts = |games: &[GameRecord]| {
            let mut out: BTreeMap<PlayerId, u32> = BTreeMap::new();
            for id in games.iter().filter(|g| !g.playoff).flat_map(|g| g.starters) {
                *out.entry(id).or_default() += 1;
            }
            out
        };
        let (big_starts, farm_starts) = (starts(&self.games), starts(&self.farm.games));
        let mut out = BTreeMap::new();
        for (t, club) in self.clubs_in_season().iter().enumerate() {
            let games = |r: &ClubRecord| (r.w + r.l) as f64;
            let levels = [
                (&self.stats, &big_starts, games(&self.records[t])),
                (&self.farm.stats, &farm_starts, games(&self.farm.records[t])),
            ];
            for id in club {
                let role = self.people[id].player.role;
                let real: f64 = levels
                    .iter()
                    .filter(|(_, _, g)| *g > 0.0)
                    .map(|(stats, starts, g)| {
                        if !role.is_pitcher() {
                            return stats.bat.get(id).map_or(0.0, |b| b.pa as f64) / (2.0 * g);
                        }
                        let started = starts.get(id).copied().unwrap_or(0);
                        let pitched = stats.pit.get(id).map_or(0, |p| p.g);
                        started as f64 / (g / 7.0)
                            + pitched.saturating_sub(started) as f64 / (g / 4.0)
                    })
                    .sum();
                out.insert(*id, real.clamp(0.0, 1.0));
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
    /// active roster, clean books. The finished season goes to `history`. An offseason that
    /// cannot leave every club whole at both levels is refused, and the league stays as it
    /// was.
    pub fn offseason(&mut self, cfg: &OffConfig) -> Result<OffseasonReport, OffError> {
        if !self.season_over() {
            return Err(OffError::SeasonNotOver);
        }
        let mut next = self.clone();
        let rep = next.turn(cfg, None)?;
        *self = next;
        Ok(rep)
    }

    fn turn(
        &mut self,
        cfg: &OffConfig,
        pause: Option<TeamId>,
    ) -> Result<OffseasonReport, OffError> {
        let draft_market = self.draft_market();
        // The winter's Value model reads the season's statistics (stats-engine-spec §8.2).
        let model = self.stat_model();
        let summary = self.summary();
        let shares = self.shares();
        let played_for = self.clubs_in_season();
        let order = self.draft_order();
        let win_pct: Vec<Option<f64>> = self.records.iter().map(|r| (r.w + r.l > 0).then(|| r.pct())).collect();
        let leagues: Vec<u8> = self.teams.iter().map(|t| t.league).collect();
        let money = self.money;
        // O1: the awards of the season, and each player's line on his career (§2.3; before
        // the season's playing time goes on the records: a rookie is judged on the time he
        // had before it).
        self.close_season_honors();
        let before: Vec<(PlayerId, String, crate::role::Role, Option<i32>)> = self
            .people
            .values()
            .map(|p| {
                (
                    p.player.id,
                    p.player.full_name(),
                    p.player.role,
                    Some(p.player.class_season - p.player.draft_age as i32),
                )
            })
            .collect();
        // The season's playing time goes on each player's record before the clubs judge him.
        for (id, e) in self.played() {
            let x = self.exposure.entry(id).or_default();
            *x = x.plus(e);
        }
        let exposure = std::mem::take(&mut self.exposure);
        let moved_picks = self.moved_picks();
        let mut front = Front {
            offices: &self.offices,
            picks: &moved_picks,
            draft_market: &draft_market,
            books: &mut self.books,
            gms: &mut self.gms,
            win_pct: &win_pct,
            leagues: &leagues,
            money: &money,
            gm_cfg: &GmConfig::default(),
            fog: self.fog,
            exposure: &exposure,
            pause,
            played_for: Some(&played_for),
        };
        let mut rep = turn_over(
            &mut self.people,
            &mut self.clubs,
            &mut self.free_agents,
            &|id| self.pool_since.contains_key(&id),
            &mut self.next_player_id,
            &self.seeds,
            self.season,
            &|id| shares.get(&id).copied().unwrap_or(0.0),
            &order,
            cfg,
            &GenConfig::default(),
            &DevConfig {
                my_club: self.my_club,
                ..self.dev
            },
            &model,
            &mut front,
        )?;
        if rep.awaiting.is_some() {
            self.exposure = exposure;
            return Ok(rep);
        }
        rep.development.retain(|id, _| self.people.contains_key(id));
        self.development = rep.development.clone();
        self.exposure = exposure;
        self.exposure.retain(|id, _| self.people.contains_key(id));
        // The players who left: their names stay, and the Hall of Fame takes the best.
        let gone: Vec<_> = before
            .into_iter()
            .filter(|(id, _, _, _)| !self.people.contains_key(id))
            .collect();
        self.retire_honors(&gone, self.season);
        self.history.push(summary);
        for office in self.offices.values_mut() {
            office.priority.clear();
            office.winter = WinterPlan::default();
        }
        self.change_managers();
        self.season += 1;
        let n = self.teams.len() as u16;
        self.schedule = if n == 30 && self.games_each == 162 { full_season(&self.teams, &self.seeds, self.season)? } else { small_season(n, self.games_each, &self.seeds, self.season)? };
        let (lineups, active, farm_sides) = {
            let lens = Lens::new(
                &self.people,
                &self.clubs,
                self.exposure.clone(),
                self.seeds.stream(),
                self.fog,
                self.season,
            );
            let lineups: Vec<_> = self
                .clubs
                .iter()
                .enumerate()
                .map(|(t, c)| {
                    auto_lineup_seen(&lens, t as TeamId, c, &model).ok_or(OffError::NoLineup {
                        club: t as TeamId,
                        farm: false,
                    })
                })
                .collect::<Result<_, _>>()?;
            let active: Vec<Vec<PlayerId>> = self
                .clubs
                .iter()
                .zip(&lineups)
                .enumerate()
                .map(|(t, (c, l))| auto_active_seen(&lens, t as TeamId, c, l, &model, self.season))
                .collect();
            let farm_sides = farm_lineups_seen(&lens, &self.clubs, &active, &model)
                .map_err(|club| OffError::NoLineup { club, farm: true })?;
            (lineups, active, farm_sides)
        };
        self.lineups = lineups;
        self.active = active;
        // Both levels of every club have their shape (§3.1 items 1 and 2).
        if let Some(club) = (0..self.clubs.len()).find(|t| !self.levels_whole(*t as TeamId)) {
            return Err(OffError::Levels { club: club as TeamId });
        }
        self.farm = Farm::new(&self.seeds, self.season, self.schedule.days, farm_sides)?;
        // Read last year's splits before the closed books discard them; `self.exposure` already
        // includes the finished season's playing time.
        self.rank_with_splits_for(0..self.clubs.len(), &model, false);
        self.book.close_season(self.season - 1);
        self.return_day.clear();
        self.pool_since.clear();
        let teams = self.teams.len();
        self.turn = vec![0; teams];
        self.day = 0;
        self.games.clear();
        self.records = vec![ClubRecord::default(); teams];
        self.wins = vec![vec![0; teams]; teams];
        self.stats = Stats::default();
        self.post = Stats::default();
        // Winter rest: every arm starts the season fresh (league-spec §3.3).
        self.arms.clear();
        self.playoffs = None;
        self.day_logs.clear();
        self.trades.clear();
        self.day_trades.clear();
        self.offers.clear();
        self.moves.clear();
        self.ledger = rep.ledger.clone();
        Ok(rep)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bootstrap::{BootConfig, Pick, startup};

    /// A bullpen pitcher's share in the test below: a low bound, less than relievers get in
    /// played seasons (examples/long_test prints theirs), so the league is level with room.
    const BULLPEN_SHARE: f64 = 0.5;

    /// League-spec §5.5 and the B3 test, on the players alone: 50 offseasons of a full-size
    /// league with no games (the draft in a fixed order). Playing time is what the lineups
    /// give: a hitter in his club's lineup or its farm club's lineup has a share of 1,
    /// another hitter 0, a pitcher in a rotation 1 and one in a bullpen [`BULLPEN_SHARE`]. The league stays level: about 150 players leave and enter each year,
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
        // Money: startup contracts, a general manager a club, no games (no winners or losers).
        let (money, gm_cfg) = (MoneyConfig::default(), GmConfig::default());
        let mut gms: Vec<Gm> = crate::gm::personalities(seeds.stream(), teams).into_iter().map(|personality| Gm { personality, mode: crate::gm::Mode::Balanced }).collect();
        let leagues: Vec<u8> = (0..teams).map(|t| (t / 15) as u8).collect();
        let win_pct = vec![None; teams as usize];
        // The scouting fog is on. Playing time: a full big-league season a year on an active
        // roster, a full farm season off it.
        let fog = FogConfig::default();
        let mut exposure: BTreeMap<PlayerId, Exposure> = BTreeMap::new();
        let mut books: Option<Books> = None;
        let mut pay_rows = Vec::new();
        for season in 1..=50 {
            let pre_exposure = if exposure.is_empty() {
                crate::scout::startup_exposure(&people, &[], season)
            } else {
                exposure.clone()
            };
            let (lineups, active, farm) = {
                let lens = Lens::new(&people, &clubs, pre_exposure, seeds.stream(), fog, season);
                let lineups: Vec<_> = clubs
                    .iter()
                    .enumerate()
                    .map(|(t, c)| auto_lineup_seen(&lens, t as TeamId, c, &model).unwrap())
                    .collect();
                let active: Vec<Vec<PlayerId>> = clubs
                    .iter()
                    .zip(&lineups)
                    .enumerate()
                    .map(|(t, (c, l))| auto_active_seen(&lens, t as TeamId, c, l, &model, season))
                    .collect();
                let farm = farm_lineups_seen(&lens, &clubs, &active, &model).unwrap();
                (lineups, active, farm)
            };
            let regulars: std::collections::BTreeSet<PlayerId> = lineups.iter().chain(&farm).flat_map(|l| l.order).collect();
            let rotations: BTreeSet<PlayerId> = lineups.iter().chain(&farm).flat_map(|l| l.rotation.iter().copied()).collect();
            let pitchers: std::collections::BTreeSet<PlayerId> = people.values().filter(|p| p.player.role.is_pitcher()).map(|p| p.player.id).collect();
            for (f, a) in farm.iter().zip(&active) {
                assert_eq!(a.len(), crate::lineup::ACTIVE);
                assert!(f.order.iter().chain(&f.rotation).all(|id| !a.contains(id)), "a farm player is on the active roster");
            }
            let share = |id: PlayerId| {
                if regulars.contains(&id) || rotations.contains(&id) {
                    1.0
                } else if pitchers.contains(&id) {
                    BULLPEN_SHARE
                } else {
                    0.0
                }
            };
            if exposure.is_empty() {
                exposure = crate::scout::startup_exposure(&people, &active, season);
            }
            let books = books.get_or_insert_with(|| crate::money::startup_books(&seeds, &Lens::new(&people, &clubs, exposure.clone(), seeds.stream(), fog, 1), &clubs, &active, 1, &model, &money));
            let on_active: BTreeSet<PlayerId> = active.iter().flatten().copied().collect();
            for id in clubs.iter().flatten() {
                let x = exposure.entry(*id).or_default();
                *x = x.plus(if on_active.contains(id) { Exposure { farm: 0, big: 1000 } } else { Exposure { farm: 1000, big: 0 } });
            }
            // A debut: a rookie on the active 26 starts his clock (§6.3 item 2).
            for id in active.iter().flatten() {
                books.contracts.get_mut(id).expect("a rostered player has a contract").start_clock(season, &money);
            }
            let lens = Lens::new(
                &people,
                &clubs,
                exposure.clone(),
                seeds.stream(),
                fog,
                season,
            );
            let draft_market = Market::new(&lens, teams, &model, &money);
            let mut front = Front {
                offices: &BTreeMap::new(),
                picks: &BTreeMap::new(),
                draft_market: &draft_market,
                books,
                gms: &mut gms,
                win_pct: &win_pct,
                leagues: &leagues,
                money: &money,
                gm_cfg: &gm_cfg,
                fog,
                exposure: &exposure,
                pause: None,
                played_for: None,
            };
            let rep = turn_over(
                &mut people,
                &mut clubs,
                &mut free_agents,
                &|_| false,
                &mut next_id,
                &seeds,
                season,
                &share,
                &order,
                &cfg,
                &generator,
                &dev,
                &model,
                &mut front,
            )
            .unwrap();
            assert_eq!(rep.drafted.len(), 150);
            assert_eq!(rep.discarded as usize + rep.undrafted.len(), 120);
            // Money: every club is legal in the season to come, every rostered player has a
            // contract that pays in it, and no free agent has one.
            let mut pay: Vec<Money> = Vec::new();
            for (t, club) in clubs.iter().enumerate() {
                let total = books.payroll(t as TeamId, club, season + 1);
                assert!(total <= money.cap, "season {season}, club {t}: {}", crate::money::show(total));
                assert!(club.iter().all(|id| books.contracts.get(id).is_some_and(|c| c.pays(season + 1))), "season {season}, club {t}: a player with no contract");
                pay.push(total);
            }
            assert_eq!(books.contracts.len(), 46 * teams as usize);
            assert!(free_agents.iter().all(|id| !books.contracts.contains_key(id) && books.asks.contains_key(id)));
            pay.sort_unstable();
            let dead: Money = (0..teams).map(|t| books.dead.get(&(t, season + 1)).copied().unwrap_or(0)).sum();
            pay_rows.push((season + 1, pay[0], pay[15], pay[29], dead, rep.resigned.len(), rep.released.len(), rep.fa_signed.len(), rep.signed.len(), rep.cut.len(), free_agents.len()));
            for (t, club) in clubs.iter().enumerate() {
                assert_eq!(club.len(), 46, "season {season}, club {t}");
                let pitchers = club
                    .iter()
                    .filter(|id| people[*id].player.role.is_pitcher())
                    .count();
                assert!(
                    (21..=25).contains(&pitchers),
                    "season {season}, club {t}: {pitchers} pitchers"
                );
                let lens = Lens::new(
                    &people,
                    &clubs,
                    exposure.clone(),
                    seeds.stream(),
                    fog,
                    season + 1,
                );
                assert!(auto_lineup_seen(&lens, t as TeamId, club, &model).is_some());
            }
            // Everyone alive is on a club or in the pool, once.
            let mut seen: Vec<PlayerId> = clubs.iter().flatten().chain(&free_agents).copied().collect();
            seen.sort_unstable();
            assert_eq!(seen, people.keys().copied().collect::<Vec<_>>());
            flows.push(rep.retired_unsigned.len() + rep.retired_old.len());
            levels.push(level(&people, &clubs, season + 1, &model));
        }
        for (y, lo, mid, hi, dead, re, out, fa, pool, cut, left) in pay_rows.iter().step_by(5).chain(pay_rows.last()) {
            println!("season {y:2}: payroll {} / {} / {}  dead {}  re-signed {re} to market {out} signed in rounds {fa} from the pool {pool} cut {cut} unsigned {left}", crate::money::show(*lo), crate::money::show(*mid), crate::money::show(*hi), crate::money::show(*dead));
        }
        // Payroll is steady (the B5 test): the median club of the last 20 years is where it
        // was in the 20 years before, and clubs use most of the cap.
        let med = |range: std::ops::Range<usize>| pay_rows[range.clone()].iter().map(|r| r.2 as f64).sum::<f64>() / range.len() as f64;
        let (early, late_pay) = (med(10..30), med(30..50));
        assert!((early - late_pay).abs() < 0.05 * money.cap as f64, "median payroll {early} then {late_pay}");
        assert!(late_pay > 0.6 * money.cap as f64, "median payroll {late_pay}");
        let late: f64 = flows[10..].iter().sum::<usize>() as f64 / 40.0;
        assert!((140.0..=160.0).contains(&late), "{late} leave a year, 150 enter");
        for (y, l) in levels.iter().enumerate().step_by(5) {
            println!("year {y:2}: age {:.2}  fastball {:.2}  bat {:.2}  sprint {:.3}  hitter value {:+.2}  pitcher value {:+.2}  left {}", l.mean_age, l.fastball_mps, l.bat_speed_mps, l.sprint_mps, l.hitter_value, l.pitcher_value, if y == 0 { 0 } else { flows[y - 1] });
        }
        // No drift: the mean of
        // years 10 to 30 is the mean of years 31 to 50, and no year is far from the mean.
        // The year-to-year movement is the classes' (270 players a year).
        let mean = |range: std::ops::RangeInclusive<usize>, f: &dyn Fn(&Level) -> f64| levels[range.clone()].iter().map(f).sum::<f64>() / range.count() as f64;
        type Check<'a> = (&'a str, &'a dyn Fn(&Level) -> f64, f64, f64, f64);
        let checks: [Check; 4] = [
            ("fastball", &|l| l.fastball_mps, 0.06, 0.20, 0.25),
            ("bat speed", &|l| l.bat_speed_mps, 0.10, 0.20, 0.25),
            // One year of 41 comes 0.027 to 0.055 m/s from the mean, by the league's seed (six
            // seeds, with and without clubs that teach better than others).
            ("sprint", &|l| l.sprint_mps, 0.02, 0.06, 0.06),
            // The startup's last years are offseasons of the same clubs (GitHub issues #315
            // and #319), so the ages start where they stay.
            ("age", &|l| l.mean_age, 0.3, 0.6, 0.5),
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
        // The hitters and pitchers start as good as they stay, in runs a season. One league's
        // start is up to about a run from the next one's, so this takes the mean of several.
        let starts: Vec<Level> = (12..18)
            .map(|seed| {
                let seeds = Seeds::new(seed);
                let boot = BootConfig::for_teams(teams);
                let s = startup(&seeds, teams, 1, &boot, &generator, &dev, &model);
                let club = |c: &Vec<Pick>| c.iter().map(|p| p.player).collect();
                let clubs: Vec<Vec<PlayerId>> = s.clubs.iter().map(club).collect();
                level(&s.people, &clubs, 1, &model)
            })
            .collect();
        for (name, f) in [
            ("hitters", (|l| l.hitter_value) as fn(&Level) -> f64),
            ("pitchers", |l| l.pitcher_value),
        ] {
            let all = mean(10..=50, &f);
            let first = starts.iter().map(f).sum::<f64>() / starts.len() as f64;
            println!("{name}: start {first:+.2}, later {all:+.2}");
            assert!((all - first).abs() < 2.0, "{name}: {all} from {first}");
        }
    }

    /// Two seasons of a small league with real games: the offseason hands a whole league to
    /// the next season, and the next season plays to a champion.
    #[test]
    fn a_second_season_follows_the_first() {
        let mut l = League::new(21, 4, 6).unwrap();
        // The winters before the first season started these clocks: at a debut, or by themselves
        // in a man's fourth year (§6.3 item 4).
        let at_first = l.books.contracts.iter();
        let ran: BTreeSet<PlayerId> = at_first
            .filter(|(_, k)| k.clock_start.is_some())
            .map(|(id, _)| *id)
            .collect();
        assert_eq!(l.offseason(&OffConfig::default()), Err(OffError::SeasonNotOver));
        // After one game day most pitchers did not work yet, and they have no share. (By the
        // end of so short a season each of them can have pitched.)
        assert!(l.advance_day(4).unwrap());
        let shares = l.shares();
        for club in &l.clubs {
            let idle: Vec<&PlayerId> = club
                .iter()
                .filter(|id| l.people[*id].player.role.is_pitcher())
                .filter(|id| !l.stats.pit.contains_key(*id))
                .filter(|id| !l.farm.stats.pit.contains_key(*id))
                .collect();
            assert!(!idle.is_empty(), "every pitcher worked on the first day");
            assert!(idle.iter().all(|id| shares[*id] == 0.0));
        }
        // (A call-up later can give a man of the bench a place in the order.)
        let orders = l.lineups.iter().chain(&l.farm.lineups).map(|x| x.order);
        let first_regulars: BTreeSet<PlayerId> = orders.flatten().collect();
        l.play_out(4).unwrap();
        assert!(l.season_over());
        // An offseason that cannot leave whole clubs is refused, and the league is as it was
        // (GitHub issues #8 item 1 and #11 item 4: no change before the whole step is good).
        let was = (l.season, l.people.clone(), l.clubs.clone(), l.free_agents.clone(), l.books.clone(), l.next_player_id, l.digest(), l.history.len());
        // (A club of 60 cannot be: the money rules allow 46 contracts.)
        let impossible = OffConfig { club_size: 60, ..OffConfig::default() };
        let refused = l.offseason(&impossible);
        assert!(matches!(refused, Err(OffError::Roster { .. })), "{:?}", refused.map(|_| ()));
        assert!(was == (l.season, l.people.clone(), l.clubs.clone(), l.free_agents.clone(), l.books.clone(), l.next_player_id, l.digest(), l.history.len()), "a refused offseason changed the league");
        let (first_digest, first_schedule) = (l.digest(), l.schedule.digest());
        // The farm league played its season: 2 series a club, and its own books.
        assert_eq!(l.farm.games.len(), 12);
        assert!(l.farm.records.iter().all(|r| r.w + r.l == 6));
        assert!(l.farm.games.iter().all(|g| crate::farm::is_farm(g.game_id)));
        // The players whom their clubs moved after the season's first game day.
        let moved: BTreeSet<PlayerId> = l
            .moves
            .iter()
            .filter(|m| m.day > 1)
            .flat_map(|m| [m.up, m.down])
            .collect();
        let both = |id: &&PlayerId| l.stats.bat.contains_key(*id);
        assert!(
            l.farm
                .stats
                .bat
                .keys()
                .filter(both)
                .all(|id| moved.contains(id)),
            "a player batted at both levels with no move"
        );
        // Playing time: regulars get a full share, and a pitcher the share of his own work. In so
        // short a season one day off costs a regular a part of his share.
        let days_off: BTreeSet<PlayerId> = (1..=l.schedule.days)
            .flat_map(|day| l.schedule.games_on(day))
            .flat_map(|g| [(g.home, g.day), (g.away, g.day)])
            .flat_map(|(t, day)| {
                let nine = l.orders_today(t, day).order;
                let regulars = l.lineups[t as usize].order.into_iter();
                regulars.filter(move |id| !nine.contains(id))
            })
            .collect();
        // A substitute can get nearly full playing time (11 PA in this six-game
        // season). Check the credit for his actual appearances at either level.
        let shares = l.shares();
        let mut partly = 0;
        for (c, club) in l.clubs.iter().enumerate() {
            for id in l.lineups[c]
                .order
                .iter()
                .chain(&l.farm.lineups[c].order)
                .filter(|id| !l.people[*id].player.role.is_pitcher())
                .filter(|id| first_regulars.contains(id))
            {
                assert!(
                    shares[id] > 0.9 || moved.contains(id) || days_off.contains(id),
                    "regular {id}: {}",
                    shares[id]
                );
            }
            let bench: Vec<&PlayerId> = club.iter().filter(|id| !l.people[*id].player.role.is_pitcher() && !l.lineups[c].order.contains(id) && !l.farm.lineups[c].order.contains(id)).collect();
            assert!(!bench.is_empty());
            let mut partial = false;
            for id in bench {
                let pa = [&l.stats, &l.farm.stats].iter().filter_map(|stats| stats.bat.get(id)).map(|line| line.pa as f64).sum::<f64>();
                let want = (pa / 12.0).min(1.0);
                assert!((shares[id] - want).abs() < 1e-9, "bench hitter {id} with {pa} PA: {} vs {want}", shares[id]);
                partial |= shares[id] < 0.9;
            }
            assert!(partial, "expected a bench hitter with limited playing time on club {c}");
            // In six games one start is a full share, one relief appearance two thirds of one.
            let mut full = 0;
            for id in club
                .iter()
                .filter(|id| l.people[*id].player.role.is_pitcher())
            {
                let started = l
                    .games
                    .iter()
                    .chain(&l.farm.games)
                    .filter(|g| !g.playoff && g.starters.contains(id))
                    .count();
                let pitched = [&l.stats, &l.farm.stats]
                    .iter()
                    .filter_map(|s| s.pit.get(id))
                    .map(|p| p.g as usize)
                    .sum::<usize>();
                let want =
                    (started as f64 / (6.0 / 7.0) + (pitched - started) as f64 / 1.5).min(1.0);
                assert!(
                    (shares[id] - want).abs() < 1e-9,
                    "pitcher {id}, {started} starts in {pitched} games: {} vs {want}",
                    shares[id]
                );
                full += (want == 1.0) as u32;
                partly += (want > 0.0 && want < 1.0) as u32;
            }
            assert!(full >= 10, "club {c}: {full} pitchers with full work");
        }
        assert!(partly > 0, "no pitcher with part of a share");
        // Money: a rookie who was on an active 26 on a game day has a running clock, and so has
        // one who was on it when the league began; one who stayed on the farm has not.
        let sent_down: BTreeSet<PlayerId> = l.moves.iter().map(|m| m.down).collect();
        for (c, club) in l.clubs.iter().enumerate() {
            for id in club {
                let k = l.books.contracts[id];
                assert!(
                    !k.rookie
                        || sent_down.contains(id)
                        || ran.contains(id)
                        || k.clock_start.is_some() == l.active[c].contains(id),
                    "rookie {id}: {k:?}"
                );
            }
            assert!(l.books.payroll(c as TeamId, club, 1) <= l.money.cap);
        }
        let champion = l.playoffs.as_ref().unwrap().champion.unwrap();
        let order = l.draft_order();
        // Every club once; the champion picks last.
        let mut sorted = order.clone();
        sorted.sort_unstable();
        assert_eq!(sorted, vec![0, 1, 2, 3]);
        assert_eq!(*order.last().unwrap(), champion);
        let before = l.next_player_id;
        // The board a club is shown is the one its scouts draft from.
        let class = l.prospects();
        let boards = [0, 1, 2, 3].map(|t| l.draft_board(&l.class_lens(&class), t));
        let moved = l.moved_picks();
        let mut gone = BTreeSet::new();
        let expected: Vec<_> = (0..OffConfig::default().draft_rounds)
            .flat_map(|round| order.iter().map(move |club| (round as u8, *club)))
            .map(|(round, club)| {
                // (A trade can have moved the pick.)
                let t = *moved.get(&crate::picks::Pick { round, club }).unwrap_or(&club);
                let mut board = boards[t as usize].iter();
                (t, *board.find(|id| gone.insert(**id)).unwrap())
            })
            .collect();
        let rep = l.offseason(&OffConfig::default()).unwrap();
        assert_eq!(rep.drafted, expected);
        assert_eq!((l.season, l.day, l.games.len(), l.history.len()), (2, 0, 0, 1));
        // The winter's report: every player who stayed, with the work it counted.
        let drafted: BTreeSet<PlayerId> = rep
            .drafted
            .iter()
            .chain(&rep.undrafted)
            .map(|x| x.1)
            .collect();
        assert_eq!(l.development, rep.development);
        assert!(
            l.people
                .keys()
                .all(|id| l.development.contains_key(id) != drafted.contains(id))
        );
        for (id, g) in &l.development {
            assert_eq!(g.share, (shares[id] * 1000.0).round() as u16);
        }
        // B8: the awards of season 1 in each league, and a career line for each player who
        // played. A Gold Glove winner was a regular at his position.
        use crate::honors::AwardKind;
        let leagues: BTreeSet<u8> = l.teams.iter().map(|t| t.league).collect();
        for league in leagues {
            let of = |kind: AwardKind| l.awards.iter().filter(|a| a.season == 1 && a.league == league && a.kind == kind).collect::<Vec<_>>();
            assert_eq!((of(AwardKind::Mvp).len(), of(AwardKind::Pitcher).len(), of(AwardKind::Rookie).len()), (1, 1, 1));
            let (mvp, pitcher) = (of(AwardKind::Mvp)[0], of(AwardKind::Pitcher)[0]);
            assert!(mvp.score >= pitcher.score && pitcher.role.is_pitcher());
            let gloves = of(AwardKind::GoldGlove);
            assert_eq!(gloves.len(), 9, "league {league}");
            for g in gloves {
                assert_eq!(l.teams[g.team as usize].league, league);
                let line = l.career[&g.player].iter().find(|x| x.season == 1).unwrap();
                assert!(line.field.g >= if g.role.is_pitcher() { 1 } else { 3 }, "{g:?} {line:?}");
            }
        }
        assert!(l.career.values().all(|lines| lines.len() == 1 && lines[0].season == 1));
        assert!(l.career.len() >= 4 * 10);
        assert_eq!(l.alumni.len(), rep.retired_unsigned.len() + rep.retired_old.len());
        let news = l.news(None);
        assert!(news[0].contains("are the champions") && news.iter().any(|n| n.contains("Most Valuable Player")), "{news:?}");
        assert!(l.news(Some(champion)).len() < news.len());
        assert!(l.records().len() >= 10);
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
            // Every player has a contract for season 2 and the club is under the cap.
            assert!(club.iter().all(|id| l.books.contracts[id].pays(2)));
            assert!(l.books.payroll(c as TeamId, club, 2) <= l.money.cap);
        }
        assert_eq!(l.books.contracts.len(), 4 * 46);
        // A drafted player is on his rookie deal. His club may cut him the same winter: then the
        // only way back onto a club is a free agent's contract, signed from the pool at his
        // last ask.
        for (_, id) in &rep.drafted {
            if !l.clubs.iter().flatten().any(|x| x == id) {
                continue;
            }
            let cut = rep.cut.iter().any(|(_, x)| x == id);
            let pooled = rep.signed.iter().any(|(_, x)| x == id);
            assert!(
                !cut || pooled,
                "drafted {id} was cut and is back without signing"
            );
            assert_eq!(
                l.books.contracts[id].rookie, !cut,
                "drafted {id}, cut: {cut}"
            );
        }
        assert!(!rep.resigned.is_empty() && l.free_agents.iter().all(|id| l.books.asks.contains_key(id)));
        l.play_out(4).unwrap();
        assert!(l.season_over());
        assert_ne!(l.digest(), first_digest);
        assert!(l.records.iter().all(|r| r.w + r.l == 6));
    }

    /// Offseasons of a league with no games, full playing time for everyone and the fog off.
    /// After each one every club must be whole at both levels (league-spec §3.1 item 2): 46
    /// players, at least `min_kind` pitchers and hitters, a lineup, an active 26 with 13
    /// pitchers, and a farm club that can field a side. Returns the undrafted players signed,
    /// or the season that was refused and why.
    fn many_offseasons(seed: u64, teams: u16, order: &[TeamId], cfg: &OffConfig, seasons: i32) -> Result<usize, (i32, OffError)> {
        let seeds = Seeds::new(seed);
        let (model, generator, dev) = (ValueModel::first(), GenConfig::default(), DevConfig::default());
        let s = startup(&seeds, teams, 1, &BootConfig::for_teams(teams), &generator, &dev, &model);
        let mut people = s.people;
        let mut clubs: Vec<Vec<PlayerId>> = s.clubs.iter().map(|c| c.iter().map(|p| p.player).collect()).collect();
        let (mut fa, mut next) = (s.free_agents, s.next_player_id);
        let (money, gm_cfg) = (MoneyConfig::default(), GmConfig::default());
        let whole = |people: &BTreeMap<PlayerId, Person>, clubs: &[Vec<PlayerId>], season: i32| {
            let lineups: Vec<_> = clubs
                .iter()
                .map(|c| {
                    crate::lineup::auto_lineup_of(people, c, &model)
                        .expect("a whole club has a lineup")
                })
                .collect();
            let active: Vec<Vec<PlayerId>> = clubs
                .iter()
                .zip(&lineups)
                .map(|(c, l)| crate::lineup::auto_active(people, c, l, &model, season))
                .collect();
            for (t, (club, a)) in clubs.iter().zip(&active).enumerate() {
                let pitchers = |ids: &[PlayerId]| ids.iter().filter(|id| people[*id].player.role.is_pitcher()).count();
                assert_eq!(club.len(), cfg.club_size, "season {season}, club {t}");
                let (p, on) = (pitchers(club), pitchers(a));
                assert!(p >= cfg.min_kind && club.len() - p >= cfg.min_kind, "season {season}, club {t}: {p} pitchers of {}", club.len());
                assert_eq!((a.len(), on), (crate::lineup::ACTIVE, 13), "season {season}, club {t}");
                assert!(p - on >= 8 && (club.len() - p) - (a.len() - on) >= 8, "season {season}, club {t}: the farm club is short");
            }
            assert!(crate::farm::farm_lineups(people, clubs, &active, &model).is_ok(), "season {season}: a farm club has no side");
            active
        };
        let active = whole(&people, &clubs, 1);
        let mut books = crate::money::startup_books(&seeds, &Lens::truth(&people, 1), &clubs, &active, 1, &model, &money);
        let mut gms: Vec<Gm> = crate::gm::personalities(seeds.stream(), teams).into_iter().map(|personality| Gm { personality, mode: crate::gm::Mode::Balanced }).collect();
        let leagues: Vec<u8> = (0..teams).map(|t| (t % 2) as u8).collect();
        let win_pct = vec![None; teams as usize];
        let mut undrafted = 0;
        for season in 1..=seasons {
            let lens = Lens::truth(&people, season);
            let draft_market = Market::new(&lens, teams, &model, &money);
            let mut front = Front {
                offices: &BTreeMap::new(),
                picks: &BTreeMap::new(),
                draft_market: &draft_market,
                books: &mut books,
                gms: &mut gms,
                win_pct: &win_pct,
                leagues: &leagues,
                money: &money,
                gm_cfg: &gm_cfg,
                fog: FogConfig::off(),
                exposure: &BTreeMap::new(),
                pause: None,
                played_for: None,
            };
            // `turn_over` works in place; `League::offseason` runs it on a copy of the league.
            let rep = turn_over(&mut people, &mut clubs, &mut fa, &|_| false, &mut next, &seeds, season, &|_| 1.0, order, cfg, &generator, &dev, &model, &mut front).map_err(|e| (season, e))?;
            undrafted += rep.undrafted.len();
            whole(&people, &clubs, season + 1);
        }
        Ok(undrafted)
    }

    /// GitHub issue #8 item 5 (the reviewer's case): seed 6, two clubs, the draft order
    /// [0, 1], full playing time. Offseason 42 left club 1 with 20 pitchers and a farm club
    /// with seven. Every club is now whole after each of 45 offseasons.
    #[test]
    fn two_clubs_keep_their_pitching_staffs_for_45_offseasons() {
        many_offseasons(6, 2, &[0, 1], &OffConfig::default(), 45).unwrap();
    }

    /// GitHub issue #11 item 2: a retirement spike empties the pool of free agents. The clubs
    /// fill their places with undrafted players of the class and stay whole; when the class
    /// is too small as well, the offseason is refused and nothing panics.
    #[test]
    fn a_retirement_spike_is_filled_from_the_class_or_refused() {
        let spike = OffConfig {
            retire_age: 21,
            ..OffConfig::default()
        };
        let signed = many_offseasons(9, 4, &[0, 1, 2, 3], &spike, 6).unwrap();
        assert!(
            signed > 0,
            "the spike did not empty the pool: the test does not test the emergency signing"
        );
        let starved = OffConfig {
            retire_age: 21,
            class_per_club: 5,
            ..OffConfig::default()
        };
        let refused = many_offseasons(9, 4, &[0, 1, 2, 3], &starved, 12);
        assert!(matches!(refused, Err((_, OffError::Roster { .. }))), "{refused:?}");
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
            let (money, gm_cfg) = (MoneyConfig::default(), GmConfig::default());
            let lineups: Vec<_> = clubs
                .iter()
                .map(|c| crate::lineup::auto_lineup_of(&people, c, &model).unwrap())
                .collect();
            let active: Vec<Vec<PlayerId>> = clubs
                .iter()
                .zip(&lineups)
                .map(|(c, l)| crate::lineup::auto_active(&people, c, l, &model, 1))
                .collect();
            let mut books = crate::money::startup_books(
                &seeds,
                &Lens::truth(&people, 1),
                &clubs,
                &active,
                1,
                &model,
                &money,
            );
            let mut gms: Vec<Gm> = crate::gm::personalities(seeds.stream(), teams)
                .into_iter()
                .map(|personality| Gm {
                    personality,
                    mode: crate::gm::Mode::Balanced,
                })
                .collect();
            let leagues: Vec<u8> = (0..teams).map(|t| (t % 2) as u8).collect();
            let win_pct: Vec<Option<f64>> =
                (0..teams).map(|t| Some(0.35 + 0.06 * t as f64)).collect();
            let lens = Lens::truth(&people, 1);
            let draft_market = Market::new(&lens, teams, &model, &money);
            let mut front = Front {
                offices: &BTreeMap::new(),
                picks: &BTreeMap::new(),
                draft_market: &draft_market,
                books: &mut books,
                gms: &mut gms,
                win_pct: &win_pct,
                leagues: &leagues,
                money: &money,
                gm_cfg: &gm_cfg,
                fog: FogConfig::off(),
                exposure: &BTreeMap::new(),
                pause: None,
                played_for: None,
            };
            let rep = turn_over(
                &mut people,
                &mut clubs,
                &mut fa,
                &|_| false,
                &mut next,
                &seeds,
                1,
                &|_| 1.0,
                &order,
                &cfg,
                &generator,
                &dev,
                &model,
                &mut front,
            )
            .unwrap();
            (people, clubs, fa, next, rep, books, gms)
        };
        let (a, b) = (run(), run());
        assert_eq!(a.0, b.0);
        assert_eq!((&a.1, &a.2, a.3, &a.4), (&b.1, &b.2, b.3, &b.4));
        assert_eq!((&a.5, &a.6), (&b.5, &b.6));
        // The market worked: contracts ended, some players were kept, some changed clubs.
        let rep = &a.4;
        assert!(!rep.resigned.is_empty() && !rep.released.is_empty() && !rep.fa_signed.is_empty(), "{} {} {}", rep.resigned.len(), rep.released.len(), rep.fa_signed.len());
        for (t, club) in a.1.iter().enumerate() {
            assert_eq!(club.len(), 46);
            assert!(a.5.payroll(t as TeamId, club, 2) <= MoneyConfig::default().cap);
        }
        assert!(a.6.iter().any(|g| g.mode != crate::gm::Mode::Balanced));
        // The first pick went to the first club of the order.
        assert_eq!(a.4.drafted[0].0, teams - 1);
        let young = a.0.values().find(|p| p.player.age(2) <= 20).unwrap();
        assert!(worth(young, 2, &cfg, &generator, &model) > young.value(&model));
        let old = a.0.values().find(|p| p.player.age(2) >= 33).unwrap();
        assert!(worth(old, 2, &cfg, &generator, &model) <= old.value(&model));
    }

    /// A player a trade cuts in midseason is not unsigned for a full season, so he does not
    /// retire at the next winter (league-spec §5.4; review finding 4).
    #[test]
    fn a_midseason_cut_does_not_retire_that_winter() {
        let mut l = League::new(3, 2, 3).unwrap();
        assert!(l.play_day(1).unwrap());
        let cheapest_hitters = |club: usize, n: usize| {
            let mut v: Vec<PlayerId> = l.clubs[club]
                .iter()
                .copied()
                .filter(|id| !l.people[id].player.role.is_pitcher())
                .collect();
            v.sort_by_key(|id| (l.books.contracts[id].salary, *id));
            v.truncate(n);
            v
        };
        let o = crate::trade::Offer {
            a: 1,
            b: 0,
            a_gives: cheapest_hitters(1, 2),
            b_gives: cheapest_hitters(0, 1),
            ..crate::trade::Offer::default()
        };
        let rec = l.trade(&o).expect("a legal two-for-one trade");
        let cut = rec
            .cut
            .iter()
            .find(|(t, _)| *t == 0)
            .map(|&(_, id)| id)
            .expect("receiving club cuts a player");
        assert!(l.free_agents.contains(&cut) && l.pool_since.contains_key(&cut));
        l.play_out(1).unwrap();
        let rep = l.offseason(&OffConfig::default()).unwrap();
        assert!(
            !rep.retired_unsigned.contains(&cut),
            "player {cut} retired after a midseason cut"
        );
        assert!(l.people.contains_key(&cut));
        assert!(l.pool_since.is_empty());
        // Those who stay unsigned through the next whole season do retire, and nobody else. (The
        // player above can be one of them, or a club signs him during that season.)
        l.play_out(1).unwrap();
        let mut whole = l.free_agents.clone();
        whole.retain(|id| !l.pool_since.contains_key(id));
        assert!(!whole.is_empty(), "somebody is unsigned all season");
        let rep = l.offseason(&OffConfig::default()).unwrap();
        assert_eq!(rep.retired_unsigned, whole);
    }

    /// A winter after a short season, for the tests of a [`WinterPlan`] of club 0.
    fn finished() -> League {
        let mut l = League::new(23, 2, 1).unwrap();
        assert!(l.winter(0, &OffConfig::default()).is_err());
        l.play_out(4).unwrap();
        l
    }

    /// The three jobs of the winter are separate switches: the winter stops only at the choices
    /// that the owner kept, and with all three at his assistant's he gets the club of the plain
    /// offseason.
    #[test]
    fn the_assistant_takes_each_job_of_the_winter() {
        let cfg = OffConfig::default();
        let start = finished();
        let mut plain = start.clone();
        plain.offseason(&cfg).unwrap();
        let rounds = start.money.fa_rounds;
        for jobs in 0..8 {
            let [contracts, signings, cuts] = [1, 2, 4].map(|job| jobs & job != 0);
            let mut l = start.clone();
            *l.offices.entry(0).or_default() = Office {
                auto_contracts: contracts,
                auto_signings: signings,
                auto_cuts: cuts,
                ..Office::default()
            };
            let mut steps = Vec::new();
            let after = loop {
                let (after, rep) = l.winter(0, &cfg).unwrap();
                let Some(now) = rep.awaiting else {
                    assert!(rep.refused.is_empty());
                    break after;
                };
                steps.push(now.step);
                assert!(steps.len() < 10, "{jobs}: the winter stands still");
                let plan = &mut l.offices.get_mut(&0).unwrap().winter;
                match now.step {
                    WinterStep::Contracts if contracts => plan.assistant_kept = true,
                    WinterStep::Contracts => plan.keep = Some(BTreeMap::new()),
                    WinterStep::FreeAgents(_) => plan.offers.push(BTreeMap::new()),
                    WinterStep::Cuts => plan.cuts = Some(BTreeSet::new()),
                }
            };
            // The first step stays, also when it is the assistant's: it closes the trades.
            let mut expected = vec![WinterStep::Contracts];
            if !signings {
                expected.extend((0..rounds).map(WinterStep::FreeAgents));
            }
            expected.extend((!cuts).then_some(WinterStep::Cuts));
            assert_eq!(steps, expected);
            if contracts && signings {
                // An empty choice of cuts leaves them all to the front office too.
                assert_eq!((&after.clubs, &after.books), (&plain.clubs, &plain.books));
            }
        }
    }

    /// League-spec §3.4 jobs 3 and 5: the winter stops at each choice of the owner, an earlier
    /// choice keeps its result, and the whole plan gives the same league as the offseason.
    #[test]
    fn the_owner_makes_his_own_winter() {
        let cfg = OffConfig::default();
        let mut l = finished();
        let plan = |l: &mut League, plan: WinterPlan| {
            l.offices.entry(0).or_default().winter = plan;
        };
        let (first, rep) = l.winter(0, &cfg).unwrap();
        let ended = rep.awaiting.unwrap();
        assert_eq!((ended.step, rep.drafted.len()), (WinterStep::Contracts, 0));
        let ask = |a: &Awaiting, id: PlayerId| a.asks.iter().find(|x| x.0 == id).copied();
        for (id, _, years) in &ended.asks {
            assert!(l.clubs[0].contains(id) && !first.clubs[0].contains(id));
            assert!(l.books.contracts[id].last() == l.season && *years >= 1);
        }
        // Keep the cheapest one for the longest time that he may sign.
        let &(kept, salary, years) = ended.asks.iter().min_by_key(|a| (a.1, a.0)).unwrap();
        assert!(ended.room[..years as usize].iter().all(|r| *r >= salary));
        let keep = Some(BTreeMap::from([(kept, years)]));
        let mut mine = WinterPlan {
            keep,
            ..WinterPlan::default()
        };
        plan(&mut l, mine.clone());
        let (market, rep) = l.winter(0, &cfg).unwrap();
        assert_eq!(rep.refused, []);
        let resigned: Vec<_> = rep.resigned.iter().filter(|r| r.0 == 0).collect();
        assert_eq!(resigned, [&(0, kept)]);
        let contract = &market.books.contracts[&kept];
        assert_eq!((contract.salary, contract.years), (salary, years));
        let pool = rep.awaiting.unwrap();
        assert_eq!(pool.step, WinterStep::FreeAgents(0));
        assert!(!rep.drafted.is_empty() && ask(&pool, kept).is_none());
        assert!(
            ended
                .asks
                .iter()
                .all(|a| a.0 == kept || ask(&pool, a.0).is_some())
        );

        // The cheapest free agents of one kind, and which kind the club has more of.
        let cheapest = |l: &League, asks: &[(PlayerId, Money, u8)], pitcher: bool| {
            let kind = |id: &PlayerId| l.people[id].player.role.is_pitcher() == pitcher;
            let mut v: Vec<_> = asks.iter().filter(|a| kind(&a.0)).copied().collect();
            v.sort_by_key(|a| (a.1, a.0));
            v
        };
        let pitchers = |l: &League| {
            let club = l.clubs[0].iter();
            club.filter(|id| l.people[*id].player.role.is_pitcher())
                .count()
        };
        let more_pitchers = |l: &League| 2 * pitchers(l) > l.clubs[0].len();

        // A fair offer: he signs with this club, or for at least as much with another.
        let (wanted, salary, _) = cheapest(&market, &pool.asks, !more_pitchers(&market))[0];
        assert!(pool.room[0] >= salary);
        mine.offers.push(BTreeMap::from([(wanted, (salary, 1))]));
        plan(&mut l, mine.clone());
        let (after, one) = l.winter(0, &cfg).unwrap();
        assert_eq!(one.refused, []);
        assert_eq!(
            one.awaiting.as_ref().unwrap().step,
            WinterStep::FreeAgents(1)
        );
        assert!(one.fa_signed.iter().any(|s| (s.1, s.2) == (wanted, 0)));
        let got = &after.books.contracts[&wanted];
        assert!(got.salary * u32::from(got.years) >= salary);
        for (t, id, _) in &one.fa_signed {
            assert!(after.clubs[*t as usize].contains(id));
            assert!(
                *t != 0 || *id == wanted,
                "a signing the owner did not ask for"
            );
        }

        // Then enough of the kind he has more of that he can release one later. After them no
        // more offers. The rounds before stay as they were.
        let many = more_pitchers(&after);
        let has = if many {
            pitchers(&after)
        } else {
            after.clubs[0].len() - pitchers(&after)
        };
        let second = cheapest(&after, &one.awaiting.unwrap().asks, many);
        let offers = second.iter().take((cfg.max_kind() - 1).saturating_sub(has));
        mine.offers.push(offers.map(|a| (a.0, (a.1, 1))).collect());
        mine.offers
            .resize(l.money.fa_rounds as usize, BTreeMap::new());
        plan(&mut l, mine.clone());
        let (before, rep) = l.winter(0, &cfg).unwrap();
        assert_eq!(rep.awaiting.unwrap().step, WinterStep::Cuts);
        assert_eq!((&rep.cut[..], &rep.signed[..]), (&[][..], &[][..]));
        // His general manager would cut the rest when he chooses too few.
        mine.cuts = Some(BTreeSet::new());
        plan(&mut l, mine.clone());
        let theirs = l.winter(0, &cfg).unwrap().1;
        assert!(theirs.awaiting.is_none() && theirs.refused.is_empty());
        let of = |moves: &[(TeamId, PlayerId)]| -> BTreeSet<PlayerId> {
            moves.iter().filter(|m| m.0 == 0).map(|m| m.1).collect()
        };
        let advice = of(&theirs.cut);
        assert_eq!(
            advice.len(),
            before.clubs[0].len().saturating_sub(cfg.club_size)
        );
        // His own cuts: as many of each kind, and one more of the kind with more to spare, but
        // other players. The dearest go first, so the cap has room for the open place.
        let pitcher = |id: &PlayerId| before.people[id].player.role.is_pitcher();
        let salary = |id: &PlayerId| before.books.contracts[id].salary;
        let count = |ids: &mut dyn Iterator<Item = &PlayerId>, kind: bool| {
            ids.filter(|id| pitcher(id) == kind).count()
        };
        let cut_by_kind = |kind| count(&mut advice.iter(), kind);
        let stay = |kind| count(&mut before.clubs[0].iter(), kind) - cut_by_kind(kind);
        let spare = stay(true) > stay(false);
        assert!(stay(spare) > cfg.min_kind, "no player to release");
        let mut cuts = BTreeSet::new();
        for kind in [true, false] {
            let club = before.clubs[0].iter().copied();
            let mut free: Vec<PlayerId> = club
                .filter(|id| pitcher(id) == kind && !advice.contains(id) && *id != kept)
                .collect();
            free.sort_by_key(|id| (std::cmp::Reverse(salary(id)), *id));
            cuts.extend(
                free.into_iter()
                    .take(cut_by_kind(kind) + usize::from(kind == spare)),
            );
        }
        mine.cuts = Some(cuts.clone());
        plan(&mut l, mine);
        let (next, all) = l.winter(0, &cfg).unwrap();
        assert!(all.awaiting.is_none());
        assert_eq!(all.refused, []);
        assert_eq!(of(&all.cut), cuts);
        // The open place is filled, and not with one of them.
        assert!(!of(&all.signed).is_empty() || !of(&all.undrafted).is_empty());
        assert!(cuts.iter().all(|id| !next.clubs[0].contains(id)));
        assert!(all.dead_money > 0);
        assert_eq!(all.fa_signed[..one.fa_signed.len()], one.fa_signed[..]);
        assert!(next.clubs[0].contains(&kept) && next.clubs[0].len() == 46);
        assert_eq!(l.offseason(&cfg).unwrap(), all);
        assert_eq!(
            (&l.clubs, &l.books, l.digest()),
            (&next.clubs, &next.books, next.digest())
        );
        assert_eq!(l.offices[&0].winter, WinterPlan::default());
    }

    /// Two players of one position who want to start: the weaker one signs for the ask that the
    /// owner saw, also when the better one stays.
    #[test]
    fn each_player_signs_for_the_ask_that_was_shown() {
        let cfg = OffConfig::default();
        let mut l = finished();
        let mates = |l: &League, role: Role| {
            let club = l.clubs[0].iter().copied();
            club.filter(|id| l.people[id].player.role == role).collect::<Vec<_>>()
        };
        let role = Role::ALL.into_iter().max_by_key(|r| mates(&l, *r).len()).unwrap();
        for id in mates(&l, role) {
            let person = l.people.get_mut(&id).unwrap();
            person.player.traits = crate::player::Traits(crate::player::Traits::STARTER);
            l.books.contracts.insert(id, Contract::new(l.money.min_salary, l.season, 1));
        }
        let mut asks = l.winter(0, &cfg).unwrap().1.awaiting.unwrap().asks;
        asks.retain(|a| l.people[&a.0].player.role == role);
        asks.sort_by_key(|a| (a.1, a.0));
        asks.truncate(2);
        assert_eq!(asks.len(), 2);
        l.offices.entry(0).or_default().winter = WinterPlan {
            keep: Some(asks.iter().map(|a| (a.0, 1)).collect()),
            ..WinterPlan::default()
        };
        let (after, rep) = l.winter(0, &cfg).unwrap();
        assert_eq!(rep.refused, []);
        for (id, ask, _) in asks {
            assert_eq!(after.books.contracts[&id].salary, ask);
        }
    }

    /// Terms that the rules do not allow are left out and named, and touch nothing else.
    #[test]
    fn a_choice_against_the_rules_is_refused() {
        let cfg = OffConfig::default();
        let mut l = finished();
        let ended = l.winter(0, &cfg).unwrap().1.awaiting.unwrap();
        let (mine, _, years) = ended.asks[0];
        let other = l.clubs[1][0];
        let refused = |l: &mut League, plan: WinterPlan| {
            l.offices.entry(0).or_default().winter = plan;
            let (_, rep) = l.winter(0, &cfg).unwrap();
            assert!(rep.refused.iter().all(|r| r.0 == 0));
            assert!(rep.resigned.iter().chain(&rep.released).any(|r| r.0 != 0));
            rep.refused.into_iter().map(|r| r.1).collect::<Vec<_>>()
        };
        let keep = |id, years| WinterPlan {
            keep: Some(BTreeMap::from([(id, years)])),
            ..WinterPlan::default()
        };
        for (id, years) in [(mine, years + 1), (mine, 0), (other, 1)] {
            assert_eq!(refused(&mut l, keep(id, years)), [id]);
        }
        let none = WinterPlan {
            keep: Some(BTreeMap::new()),
            ..WinterPlan::default()
        };
        assert!(refused(&mut l, none.clone()).is_empty());
        let (then, rep) = l.winter(0, &cfg).unwrap();
        // A man whom the other club has kept.
        let kept = then.clubs[1][0];
        let pool = rep.awaiting.unwrap();
        let &(id, ask, years) = pool.asks.iter().min_by_key(|a| (a.1, a.0)).unwrap();
        let step = crate::money::STEP;
        let offer = |id, salary, years| WinterPlan {
            offers: vec![BTreeMap::from([(id, (salary, years))])],
            ..none.clone()
        };
        for (id, salary, years) in [
            (id, ask - step, 1),
            (id, ask + step / 2, 1),
            (id, ask, years + 1),
            (id, l.money.max_salary + step, 1),
            (kept, l.money.max_salary, 1),
        ] {
            assert_eq!(
                refused(&mut l, offer(id, salary, years)),
                [id],
                "{salary} {years}"
            );
        }
        // Nobody can promise more than he can pay.
        let most = l.money.max_salary;
        assert!(pool.asks.len() as Money * most > l.money.cap);
        let all = pool.asks.iter().map(|a| (a.0, (most, 1))).collect();
        let many = WinterPlan {
            offers: vec![all],
            ..none.clone()
        };
        assert!(!refused(&mut l, many).is_empty());
        // The last cuts: only his own players, and enough of each kind stay.
        let cut = |ids: BTreeSet<PlayerId>| WinterPlan {
            offers: vec![BTreeMap::new(); l.money.fa_rounds as usize],
            cuts: Some(ids),
            ..none.clone()
        };
        let pitchers: BTreeSet<PlayerId> = l.clubs[0]
            .iter()
            .copied()
            .filter(|id| l.people[id].player.role.is_pitcher())
            .collect();
        let (stranger, all) = (cut(BTreeSet::from([other])), cut(pitchers));
        assert_eq!(refused(&mut l, stranger), [other]);
        assert!(!refused(&mut l, all).is_empty());
        assert_eq!(l.winter(0, &cfg).unwrap().0.clubs[0].len(), cfg.club_size);
    }
}
