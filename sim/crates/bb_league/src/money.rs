//! Money and contracts (league-spec §6): the hard cap, the one contract type, rookie deals,
//! cuts with dead money, and asking prices by rank.
//!
//! This module is the rule book only: pure functions and the league's books. Who offers what
//! to whom is the general managers' work ([`crate::gm`]) and the offseason's
//! ([`crate::offseason`]).
//!
//! **Units.** Money is whole units of $10,000 ([`Money`]), so a salary rounded to $0.1M and
//! half of it (a cut) are both exact.
//!
//! **Build rule [C], 2026-12-14.** A player's rank for his ask is his rank by **Value above
//! the replacement level of his role** on the public view, not by plain Value: the first
//! Value weights do not put pitchers and hitters on one scale (the same rule as the startup
//! history, §5.6 item 1). The fitted Value of §7.1 can remove it.

use crate::player::{Enc, PlayerId, TeamId, Traits};
use crate::role::{CLUB_SHAPE, ROLE_COUNT};
use crate::scout::{Lens, PUBLIC};
use crate::stream::{Seeds, index, rng};
use crate::value::ValueModel;
use bb_math::Purpose;
use std::collections::BTreeMap;

/// Whole units of $10,000.
pub type Money = u32;
/// $1M.
pub const MILLION: Money = 100;
/// Asks and salaries are rounded to this ($0.1M).
pub const STEP: Money = 10;

/// `$12.3M`; a sum that is not a whole $0.1M keeps its two decimals (`$0.25M`).
pub fn show(m: Money) -> String {
    if m % STEP == 0 {
        format!("${}.{}M", m / MILLION, (m % MILLION) / STEP)
    } else {
        format!("${}.{:02}M", m / MILLION, m % MILLION)
    }
}

/// One band of the asking-price scale for a 30-club league: ranks `first..=last` ask from
/// `top` down to `bottom`, linearly.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Band {
    pub first: f64,
    pub last: f64,
    pub top: Money,
    pub bottom: Money,
}

/// The money rules [E where the spec says so].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MoneyConfig {
    /// §6.1: the hard cap of each club.
    pub cap: Money,
    /// §6.2: the least and the most a contract pays a season.
    pub min_salary: Money,
    pub max_salary: Money,
    /// §3.1: contracts a club may hold, and during the draft and free agency (§2.3 O6).
    pub contracts: u32,
    pub offseason_contracts: u32,
    /// §6.7 item 2: the scale, version `scale_version`.
    pub scale_version: u32,
    pub bands: [Band; 4],
    /// §6.6 item 6: a trait moves the club's ask by this share.
    pub trait_step: f64,
    /// §6.6 item 3: an unsigned player's ask falls by this share after each round.
    pub round_drop: f64,
    /// §6.6 item 2.
    pub fa_rounds: u32,
    /// §6.3: a rookie deal's clocked years, and the season in the organization (the draft
    /// season is 1) at whose start the clock starts by itself (L22).
    pub rookie_years: u8,
    pub rookie_guard_season: i32,
    /// §6.6 item 6: a club "won" at this share of its games or more, "lost" at `loser_pct`
    /// or less.
    pub winner_pct: f64,
    pub loser_pct: f64,
}

impl Default for MoneyConfig {
    fn default() -> Self {
        let m = |x: f64| (x * MILLION as f64).round() as Money;
        Self {
            cap: m(100.0),
            min_salary: m(0.5),
            max_salary: m(20.0),
            contracts: 46,
            offseason_contracts: 51,
            scale_version: 1,
            bands: [
                Band { first: 1.0, last: 30.0, top: m(15.0), bottom: m(15.0) },
                Band { first: 31.0, last: 150.0, top: m(10.0), bottom: m(5.0) },
                Band { first: 151.0, last: 375.0, top: m(4.0), bottom: m(2.0) },
                Band { first: 376.0, last: 780.0, top: m(1.5), bottom: m(0.5) },
            ],
            trait_step: 0.10,
            round_drop: 0.10,
            fa_rounds: 5,
            rookie_years: 3,
            rookie_guard_season: 4,
            winner_pct: 0.55,
            loser_pct: 0.45,
        }
    }
}

impl MoneyConfig {
    /// The contracts a club may hold from the draft to the last cuts, when it has `picks` picks:
    /// 51, or more when it has more than its own five.
    pub fn draft_places(&self, picks: usize) -> u32 {
        self.offseason_contracts.max(self.contracts + picks as u32)
    }

    /// Round to $0.1M and keep inside the least and the most a contract pays.
    pub fn salary(&self, x: f64) -> Money {
        (((x / STEP as f64).round() as Money) * STEP).clamp(self.min_salary, self.max_salary)
    }

    /// §6.7 item 2: the ask of the player ranked `rank` (1 is the best) in a league of
    /// `teams` clubs. The bands are those of 30 clubs; another size keeps each band's share
    /// of the league.
    pub fn ask_at_rank(&self, rank: usize, teams: u16) -> Money {
        let x = if teams == 30 { rank as f64 } else { rank as f64 * 30.0 / teams as f64 };
        for b in &self.bands {
            if x <= b.last {
                let t = if b.last > b.first { ((x - b.first) / (b.last - b.first)).clamp(0.0, 1.0) } else { 0.0 };
                return self.salary(b.top as f64 + (b.bottom as f64 - b.top as f64) * t);
            }
        }
        self.min_salary
    }

    /// §6.2 item 3: the longest contract a player of this age may sign.
    pub fn max_years(&self, age: i32) -> u8 {
        if age < 30 {
            5
        } else if age <= 32 {
            4
        } else {
            2
        }
    }

    /// §6.6 item 6: what a player with these traits asks of one club, from his market ask.
    /// Each trait that applies moves the ask one step down or up.
    pub fn club_ask(&self, ask: Money, traits: Traits, view: &ClubView) -> Money {
        let mut k = 1.0;
        if traits.has(Traits::WINNER)
            && let Some(pct) = view.win_pct
        {
            if pct >= self.winner_pct {
                k *= 1.0 - self.trait_step;
            } else if pct <= self.loser_pct {
                k *= 1.0 + self.trait_step;
            }
        }
        if traits.has(Traits::LOYAL) && view.own_club {
            k *= 1.0 - self.trait_step;
        }
        if traits.has(Traits::STARTER) {
            k *= if view.better_at_position { 1.0 + self.trait_step } else { 1.0 - self.trait_step };
        }
        self.salary(ask as f64 * k)
    }

    /// §6.6 item 3: the ask after `rounds` rounds without a contract.
    pub fn dropped(&self, ask: Money, rounds: u32) -> Money {
        self.salary(ask as f64 * (1.0 - self.round_drop).powi(rounds as i32))
    }
}

/// What a player's traits look at in a club (§6.6 item 6).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ClubView {
    /// The club's share of games won last season (none: no season was played).
    pub win_pct: Option<f64>,
    /// It is the club he played for last.
    pub own_club: bool,
    /// The club has a player of his role with a higher Value.
    pub better_at_position: bool,
}

/// One contract (§6.2, §6.3): a flat salary for whole seasons, fully guaranteed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Contract {
    pub salary: Money,
    /// The first season it pays.
    pub first: i32,
    /// The seasons it pays, 1 to 5.
    pub years: u8,
    /// A rookie deal (§6.3). Before his debut it is one season long and renews each winter.
    pub rookie: bool,
    /// A rookie deal's clock: the season of his big-league debut (none: not yet).
    pub clock_start: Option<i32>,
}

impl Contract {
    /// A veteran's contract.
    pub fn new(salary: Money, first: i32, years: u8) -> Self {
        Self { salary, first, years, rookie: false, clock_start: None }
    }

    /// A drafted player's deal for `season`, his clock not started (§6.3 items 1 and 3).
    pub fn rookie(season: i32, cfg: &MoneyConfig) -> Self {
        Self { salary: cfg.min_salary, first: season, years: 1, rookie: true, clock_start: None }
    }

    /// The last season it pays.
    pub fn last(&self) -> i32 {
        self.first + self.years as i32 - 1
    }

    pub fn pays(&self, season: i32) -> bool {
        (self.first..=self.last()).contains(&season)
    }

    /// §6.4: what a club that releases him in `season` still pays, over all the seasons owed.
    pub fn dead_money(&self, season: i32) -> Money {
        let owed = self.last() - season.max(self.first) + 1;
        self.salary / 2 * owed.max(0) as Money
    }

    /// His clock has not started.
    pub fn unclocked(&self) -> bool {
        self.rookie && self.clock_start.is_none()
    }

    /// §6.3 item 2: his debut in `season`. That season is year 1 in full.
    pub fn start_clock(&mut self, season: i32, cfg: &MoneyConfig) {
        if self.unclocked() {
            self.clock_start = Some(season);
            self.first = season;
            self.years = cfg.rookie_years;
        }
    }

    /// The winter before `next`: an unclocked rookie deal renews for `next`, and its clock
    /// starts by itself when `next` is his `rookie_guard_season`-th season in the
    /// organization (§6.3 items 3 and 4). `class_season` is his draft season.
    pub fn renew(&mut self, next: i32, class_season: i32, cfg: &MoneyConfig) {
        if self.unclocked() {
            self.first = next;
            self.years = 1;
            if next - class_season + 1 >= cfg.rookie_guard_season {
                self.start_clock(next, cfg);
            }
        }
    }
}

/// Why a club may not add a contract.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoneyError {
    /// The cap would break in this season.
    Cap { season: i32, over: Money },
    /// No contract place is free.
    Slots,
    /// The salary or the length is outside §6.2.
    Terms,
    /// He has a contract already.
    Signed,
    NoContract,
}

/// The league's books: every rostered player's contract, and the dead money of each club by
/// season (§6.4 item 3).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Books {
    pub contracts: BTreeMap<PlayerId, Contract>,
    pub dead: BTreeMap<(TeamId, i32), Money>,
    /// What each free agent in the pool asks now, before his traits (§6.6 item 4: any club
    /// can sign him at his last ask).
    pub asks: BTreeMap<PlayerId, Money>,
}

impl Books {
    /// Canonical bytes, for the league's digest.
    pub fn encode(&self, e: &mut Enc) {
        e.u32(self.contracts.len() as u32);
        for (id, c) in &self.contracts {
            e.u32(*id);
            e.u32(c.salary);
            e.i32(c.first);
            e.u8(c.years);
            e.u8(c.rookie as u8);
            e.i32(c.clock_start.unwrap_or(i32::MIN));
        }
        e.u32(self.dead.len() as u32);
        for ((t, season), m) in &self.dead {
            e.u16(*t);
            e.i32(*season);
            e.u32(*m);
        }
        e.u32(self.asks.len() as u32);
        for (id, m) in &self.asks {
            e.u32(*id);
            e.u32(*m);
        }
    }

    /// What `club`'s contracts and dead money charge its cap in `season` (§6.1 item 1). A
    /// contract year counts in full (item 3).
    pub fn payroll(&self, team: TeamId, club: &[PlayerId], season: i32) -> Money {
        self.live(club, season).1 + self.dead.get(&(team, season)).copied().unwrap_or(0)
    }

    /// The club's contracts that pay in `season`: how many, and their sum. An unclocked
    /// rookie deal counts in every later season too (it renews, §6.3 item 3).
    pub fn live(&self, club: &[PlayerId], season: i32) -> (u32, Money) {
        club.iter().filter_map(|id| self.contracts.get(id)).filter(|c| c.pays(season) || (c.unclocked() && season > c.first)).fold((0, 0), |(n, sum), c| (n + 1, sum + c.salary))
    }

    /// May the club add a contract of `salary` for `years` seasons from `first`? It must
    /// have fewer than `places_now` contracts, and its cap must hold in each of those
    /// seasons **with every free place filled at the least salary**, so a club can always
    /// field a full organization: `reserve_first` places in the first season (46, or 51 when
    /// that season's draft is still to come) and 51 in each later one.
    #[allow(clippy::too_many_arguments)]
    pub fn can_add(&self, team: TeamId, club: &[PlayerId], salary: Money, first: i32, years: u8, places_now: u32, reserve_first: u32, cfg: &MoneyConfig) -> Result<(), MoneyError> {
        if !(cfg.min_salary..=cfg.max_salary).contains(&salary) || !(1..=5).contains(&years) {
            return Err(MoneyError::Terms);
        }
        if club.len() as u32 >= places_now {
            return Err(MoneyError::Slots);
        }
        for season in first..first + years as i32 {
            let (n, _) = self.live(club, season);
            // A draft to come adds five players at the least salary.
            let places = if season == first { reserve_first } else { cfg.offseason_contracts };
            let fill = cfg.min_salary * places.saturating_sub(n + 1);
            let total = self.payroll(team, club, season) + salary + fill;
            if total > cfg.cap {
                return Err(MoneyError::Cap { season, over: total - cfg.cap });
            }
        }
        Ok(())
    }

    /// The most one more contract may pay in each of the five seasons from `first`, by the
    /// rules of [`Books::can_add`]. Every other free place keeps its least salary.
    pub fn room(
        &self,
        team: TeamId,
        club: &[PlayerId],
        first: i32,
        reserve_first: u32,
        cfg: &MoneyConfig,
    ) -> [Money; 5] {
        std::array::from_fn(|k| {
            let season = first + k as i32;
            let (n, _) = self.live(club, season);
            let places = if k == 0 {
                reserve_first
            } else {
                cfg.offseason_contracts
            };
            let fill = cfg.min_salary * places.saturating_sub(n + 1);
            cfg.cap
                .saturating_sub(self.payroll(team, club, season) + fill)
        })
    }

    /// The club is under the cap in each of the five seasons from `first` with every free place
    /// filled at the least salary: `places` in the first season, as in [`Books::can_add`].
    pub fn holds(
        &self,
        team: TeamId,
        club: &[PlayerId],
        first: i32,
        places: u32,
        cfg: &MoneyConfig,
    ) -> bool {
        (first..first + 5).all(|season| {
            let (n, _) = self.live(club, season);
            let places = if season == first {
                places
            } else {
                cfg.offseason_contracts
            };
            let fill = cfg.min_salary * places.saturating_sub(n);
            self.payroll(team, club, season) + fill <= cfg.cap
        })
    }

    /// Sign a player. The caller has checked [`Books::can_add`] and puts him on the club.
    pub fn sign(&mut self, id: PlayerId, c: Contract) -> Result<(), MoneyError> {
        if self.contracts.contains_key(&id) {
            return Err(MoneyError::Signed);
        }
        self.contracts.insert(id, c);
        Ok(())
    }

    /// §6.4: the club cuts him. Half of each contract season from `from` on (the season in
    /// play, or the next one in the winter) stays on its cap. Returns the dead money.
    pub fn cut(&mut self, team: TeamId, id: PlayerId, from: i32) -> Result<Money, MoneyError> {
        let c = self.contracts.remove(&id).ok_or(MoneyError::NoContract)?;
        for season in from.max(c.first)..=c.last() {
            *self.dead.entry((team, season)).or_insert(0) += c.salary / 2;
        }
        Ok(c.dead_money(from))
    }

    /// The winter before `next` (§2.3 O3): contracts that paid their last season end and
    /// are removed; unclocked rookie deals renew. Returns the players whose contracts ended.
    pub fn expire(&mut self, next: i32, class_season: &dyn Fn(PlayerId) -> i32, cfg: &MoneyConfig) -> Vec<PlayerId> {
        let mut ended = Vec::new();
        for (id, c) in self.contracts.iter_mut() {
            if c.unclocked() {
                c.renew(next, class_season(*id), cfg);
            } else if c.last() < next {
                ended.push(*id);
            }
        }
        for id in &ended {
            self.contracts.remove(id);
        }
        // Dead money of seasons that are over is history.
        ended
    }
}

/// The market of one moment (§6.7): every professional ranked by Value above his role's
/// replacement level on the public view, with his ask.
#[derive(Clone, Debug, PartialEq)]
pub struct Market {
    pub teams: u16,
    pub levels: [f64; ROLE_COUNT],
    /// Best first: player, score.
    pub order: Vec<(PlayerId, f64)>,
    pub asks: BTreeMap<PlayerId, Money>,
}

impl Market {
    /// Rank the lens's players (the rostered players and the pool) on the public view
    /// (§6.7 item 1).
    pub fn new(lens: &Lens, teams: u16, model: &ValueModel, cfg: &MoneyConfig) -> Market {
        let values: Vec<(PlayerId, usize, f64)> = lens.players().map(|p| (p.id, p.role.index(), lens.view(PUBLIC, p.id).value(model))).collect();
        // The replacement level of a role: the Value of its last rostered player.
        let levels: [f64; ROLE_COUNT] = core::array::from_fn(|r| {
            let mut v: Vec<f64> = values.iter().filter(|x| x.1 == r).map(|x| x.2).collect();
            v.sort_by(|a, b| b.total_cmp(a));
            v.get((CLUB_SHAPE[r] as usize * teams as usize).saturating_sub(1)).or(v.last()).copied().unwrap_or(0.0)
        });
        let mut order: Vec<(PlayerId, f64)> = values.iter().map(|(id, r, v)| (*id, v - levels[*r])).collect();
        order.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        let asks = order.iter().enumerate().map(|(i, (id, _))| (*id, cfg.ask_at_rank(i + 1, teams))).collect();
        Market { teams, levels, order, asks }
    }

    /// What the market pays for a score (Value above the role's level): the ask of the rank
    /// that score would have. This turns a general manager's own view of a player into
    /// dollars on the same scale as the asks.
    pub fn dollars(&self, score: f64, cfg: &MoneyConfig) -> Money {
        let better = self.order.partition_point(|(_, s)| *s > score);
        cfg.ask_at_rank(better + 1, self.teams)
    }

    pub fn ask(&self, id: PlayerId, cfg: &MoneyConfig) -> Money {
        self.asks.get(&id).copied().unwrap_or(cfg.min_salary)
    }
}

/// The facet of a startup contract's length draw in the `Bootstrap` stream (subject: the
/// player).
const STARTUP_LENGTH_FACET: u16 = 1;
/// Virtual classes that hold rookie deals at startup (§5.6 item 5).
pub const STARTUP_ROOKIE_CLASSES: i32 = 3;

/// §5.6 item 5: the contracts of a new league in `season`. Salary by rank price; length
/// staggered from 1 to the player's maximum; the three youngest classes hold rookie deals,
/// clocked for those on the opening-day active 26.
///
/// **Build rule [C]:** §5.6 item 6 says every club must be cap-legal, and rank prices alone
/// do not make it so (the scale is 90% of the cap total, and clubs differ). A club over the
/// cap has its veterans' salaries scaled down by one common factor (to $0.1M, never under
/// the least salary), then $0.1M at a time off its highest salary until it is legal.
pub fn startup_books(seeds: &Seeds, lens: &Lens, clubs: &[Vec<PlayerId>], active: &[Vec<PlayerId>], season: i32, model: &ValueModel, cfg: &MoneyConfig) -> Books {
    let market = Market::new(lens, clubs.len() as u16, model, cfg);
    let mut books = Books::default();
    for (t, club) in clubs.iter().enumerate() {
        for id in club {
            let p = lens.player(*id);
            let c = if p.class_season > season - STARTUP_ROOKIE_CLASSES {
                let mut c = Contract::rookie(season, cfg);
                if active[t].contains(id) {
                    c.start_clock(season, cfg);
                }
                c
            } else {
                let most = cfg.max_years(p.age(season)) as usize;
                let years = 1 + index(&mut rng(seeds.stream(), Purpose::Bootstrap, *id, STARTUP_LENGTH_FACET, 0), most) as u8;
                Contract::new(market.ask(*id, cfg), season, years)
            };
            books.contracts.insert(*id, c);
        }
        let over = |b: &Books| b.payroll(t as TeamId, club, season).saturating_sub(cfg.cap);
        if over(&books) > 0 {
            let (vets, rest): (Vec<PlayerId>, Vec<PlayerId>) = club.iter().partition(|id| !books.contracts[id].rookie);
            let fixed: Money = rest.iter().map(|id| books.contracts[id].salary).sum();
            let vet_sum: Money = vets.iter().map(|id| books.contracts[id].salary).sum();
            let k = (cfg.cap - fixed) as f64 / vet_sum as f64;
            for id in &vets {
                let c = books.contracts.get_mut(id).expect("signed above");
                c.salary = ((((c.salary as f64 * k) / STEP as f64).floor() as Money) * STEP).max(cfg.min_salary);
            }
            while over(&books) > 0 {
                let top = *vets.iter().max_by_key(|id| (books.contracts[*id].salary, core::cmp::Reverse(**id))).expect("a club over the cap has veterans");
                books.contracts.get_mut(&top).expect("signed above").salary -= STEP;
            }
        }
    }
    books
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_league_has_legal_contracts() {
        use crate::season::League;
        for (clubs, games) in [(30u16, 162u16), (8, 20)] {
            let lg = League::new(11, clubs, games).unwrap();
            let cfg = lg.money;
            let mut pay = Vec::new();
            let (mut rookies, mut clocked, mut lengths) = (0, 0, [0u32; 6]);
            for (t, club) in lg.clubs.iter().enumerate() {
                assert_eq!(club.len(), 46);
                for id in club {
                    let c = lg.books.contracts[id];
                    let p = &lg.people[id].player;
                    assert!(c.pays(1) && (cfg.min_salary..=cfg.max_salary).contains(&c.salary) && c.salary.is_multiple_of(STEP));
                    if c.rookie {
                        // His clock started at the latest in his fourth season, and then the deal
                        // has three years.
                        rookies += 1;
                        let seasons = 1 - p.class_season + 1;
                        let most = cfg.rookie_guard_season - 1 + i32::from(cfg.rookie_years);
                        assert!(seasons <= most && c.salary == cfg.min_salary);
                        clocked += c.clock_start.is_some() as u32;
                    } else {
                        // He signed at this age or younger.
                        assert!(c.years <= cfg.max_years(p.age(c.first)));
                        lengths[c.years as usize] += 1;
                    }
                }
                let total = lg.books.payroll(t as TeamId, club, 1);
                assert!(total <= cfg.cap, "club {t}: {}", show(total));
                pay.push(total);
            }
            // Free agents have no contract.
            assert!(lg.free_agents.iter().all(|id| !lg.books.contracts.contains_key(id)));
            assert_eq!(lg.books.contracts.len(), clubs as usize * 46);
            pay.sort();
            println!("{clubs} clubs: payroll {} to {}, median {}; rookie deals {rookies} ({clocked} clocked); lengths 1-5: {:?}", show(pay[0]), show(*pay.last().unwrap()), show(pay[pay.len() / 2]), &lengths[1..]);
            // Lengths are staggered: every length is in use.
            assert!(lengths[1..].iter().all(|n| *n > 0));
            assert_eq!(lg.books, League::new(11, clubs, games).unwrap().books);
        }
    }

    #[test]
    fn the_scale_sums_to_about_ninety_percent_of_the_cap() {
        // §6.7 item 3: the asks of the 1,380 rostered players against the league's cap total.
        let cfg = MoneyConfig::default();
        let sum: u64 = (1..=1380).map(|r| cfg.ask_at_rank(r, 30) as u64).sum();
        let share = sum as f64 / (30.0 * cfg.cap as f64);
        assert!((0.88..=0.92).contains(&share), "asks are {share:.3} of the cap total");
        // A small league keeps the share.
        let sum8: u64 = (1..=8 * 46).map(|r| cfg.ask_at_rank(r, 8) as u64).sum();
        let share8 = sum8 as f64 / (8.0 * cfg.cap as f64);
        assert!((share8 - share).abs() < 0.02, "{share8:.3} against {share:.3}");
        // The ask never rises with rank, ends at the least salary and is in $0.1M steps.
        let mut last = Money::MAX;
        for r in 1..=1600 {
            let a = cfg.ask_at_rank(r, 30);
            assert!(a <= last && a % STEP == 0 && a >= cfg.min_salary, "rank {r}: {a}");
            last = a;
        }
        assert_eq!(cfg.ask_at_rank(1, 30), 15 * MILLION);
        assert_eq!(cfg.ask_at_rank(31, 30), 10 * MILLION);
        assert_eq!(cfg.ask_at_rank(150, 30), 5 * MILLION);
        assert_eq!(cfg.ask_at_rank(781, 30), cfg.min_salary);
        assert_eq!(show(cfg.ask_at_rank(376, 30)), "$1.5M");
        // Half of a $0.5M contract is dead money of $0.25M, not $0.2M (review finding 12).
        assert_eq!((show(25), show(5), show(125), show(30), show(0)), ("$0.25M".to_string(), "$0.05M".to_string(), "$1.25M".to_string(), "$0.3M".to_string(), "$0.0M".to_string()));
    }

    #[test]
    fn the_length_limit_follows_age_and_traits_move_the_ask() {
        let cfg = MoneyConfig::default();
        assert_eq!((cfg.max_years(29), cfg.max_years(30), cfg.max_years(32), cfg.max_years(33)), (5, 4, 4, 2));
        let ask = 10 * MILLION;
        let none = ClubView::default();
        assert_eq!(cfg.club_ask(ask, Traits(0), &none), ask);
        // Winner: less from a winning club, more from a losing one, nothing between.
        let w = Traits(Traits::WINNER);
        assert_eq!(cfg.club_ask(ask, w, &ClubView { win_pct: Some(0.56), ..none }), 9 * MILLION);
        assert_eq!(cfg.club_ask(ask, w, &ClubView { win_pct: Some(0.44), ..none }), 11 * MILLION);
        assert_eq!(cfg.club_ask(ask, w, &ClubView { win_pct: Some(0.50), ..none }), ask);
        // Loyal: less from his own club only.
        let l = Traits(Traits::LOYAL);
        assert_eq!(cfg.club_ask(ask, l, &ClubView { own_club: true, ..none }), 9 * MILLION);
        assert_eq!(cfg.club_ask(ask, l, &none), ask);
        // Starter: less where he is the best at his position, more where he is not.
        let s = Traits(Traits::STARTER);
        assert_eq!(cfg.club_ask(ask, s, &none), 9 * MILLION);
        assert_eq!(cfg.club_ask(ask, s, &ClubView { better_at_position: true, ..none }), 11 * MILLION);
        // The ask stays inside the contract limits, and falls 10% a round.
        assert_eq!(cfg.club_ask(cfg.min_salary, l, &ClubView { own_club: true, ..none }), cfg.min_salary);
        assert_eq!(cfg.dropped(ask, 1), 9 * MILLION);
        assert_eq!(cfg.dropped(ask, 2), 810);
        assert_eq!(cfg.dropped(cfg.min_salary, 3), cfg.min_salary);
    }

    #[test]
    fn a_rookie_clock_starts_at_the_debut_or_at_the_fourth_season() {
        let cfg = MoneyConfig::default();
        // Drafted for season 5. He debuts in season 6: seasons 6, 7 and 8 are his deal.
        let mut c = Contract::rookie(5, &cfg);
        assert!(c.unclocked() && c.pays(5) && !c.pays(6));
        c.renew(6, 5, &cfg);
        assert!(c.unclocked() && c.pays(6));
        c.start_clock(6, &cfg);
        assert_eq!((c.clock_start, c.first, c.last()), (Some(6), 6, 8));
        // A renewal or a second debut changes nothing now.
        c.renew(7, 5, &cfg);
        c.start_clock(7, &cfg);
        assert_eq!((c.clock_start, c.first, c.last()), (Some(6), 6, 8));
        // He never debuts: the clock starts by itself at his 4th season (season 8).
        let mut c = Contract::rookie(5, &cfg);
        c.renew(6, 5, &cfg);
        c.renew(7, 5, &cfg);
        assert!(c.unclocked());
        c.renew(8, 5, &cfg);
        assert_eq!((c.clock_start, c.first, c.last()), (Some(8), 8, 10));
    }

    #[test]
    fn the_books_hold_the_cap_and_a_cut_leaves_half() {
        let cfg = MoneyConfig::default();
        let mut b = Books::default();
        let club: Vec<PlayerId> = (1..=45).collect();
        for id in &club {
            b.sign(*id, Contract::new(2 * MILLION, 3, 2)).unwrap();
        }
        assert_eq!(b.sign(1, Contract::new(2 * MILLION, 3, 2)), Err(MoneyError::Signed));
        assert_eq!(b.payroll(0, &club, 3), 90 * MILLION);
        assert_eq!(b.payroll(0, &club, 5), 0);
        // One place is free: $10M fits exactly, $10.1M does not.
        assert_eq!(b.can_add(0, &club, 10 * MILLION, 3, 1, 46, 46, &cfg), Ok(()));
        assert_eq!(b.can_add(0, &club, 10 * MILLION + STEP, 3, 1, 46, 46, &cfg), Err(MoneyError::Cap { season: 3, over: STEP }));
        // A full club has no place; bad terms are refused.
        let full: Vec<PlayerId> = (1..=46).collect();
        assert_eq!(b.can_add(0, &full, cfg.min_salary, 3, 1, 46, 46, &cfg), Err(MoneyError::Slots));
        assert_eq!(b.can_add(0, &club, cfg.min_salary - 1, 3, 1, 46, 46, &cfg), Err(MoneyError::Terms));
        assert_eq!(b.can_add(0, &club, cfg.min_salary, 3, 6, 46, 46, &cfg), Err(MoneyError::Terms));
        // A club of 40 must keep room for 5 more at the least salary: $17.5M of its $20M is free,
        // and $15M when the draft is still to come.
        let forty: Vec<PlayerId> = (1..=40).collect();
        assert_eq!(b.payroll(0, &forty, 3), 80 * MILLION);
        assert_eq!(b.can_add(0, &forty, 17 * MILLION + 50, 3, 1, 46, 46, &cfg), Ok(()));
        assert!(matches!(b.can_add(0, &forty, 17 * MILLION + 50 + STEP, 3, 1, 46, 46, &cfg), Err(MoneyError::Cap { season: 3, .. })));
        assert!(matches!(b.can_add(0, &forty, 15 * MILLION + STEP, 3, 1, 46, 51, &cfg), Err(MoneyError::Cap { season: 3, .. })));
        assert_eq!(b.can_add(0, &forty, 15 * MILLION, 3, 1, 46, 51, &cfg), Ok(()));
        // A later season is checked too: 45 contracts of $2M in season 4, a third season free.
        assert!(matches!(b.can_add(0, &club, 10 * MILLION, 3, 2, 46, 46, &cfg), Err(MoneyError::Cap { season: 4, .. })));

        // A cut in season 3 of a contract for seasons 3 and 4: half of each stays.
        let dead = b.cut(0, 1, 3).unwrap();
        assert_eq!(dead, 2 * MILLION);
        assert_eq!((b.dead[&(0, 3)], b.dead[&(0, 4)]), (MILLION, MILLION));
        assert_eq!(b.cut(0, 1, 3), Err(MoneyError::NoContract));
        let rest: Vec<PlayerId> = (2..=45).collect();
        assert_eq!(b.payroll(0, &rest, 3), 89 * MILLION);
        // A cut in the winter before season 4 leaves half of season 4 only.
        assert_eq!(b.cut(0, 2, 4).unwrap(), MILLION);
        assert_eq!((b.dead[&(0, 3)], b.dead[&(0, 4)]), (MILLION, 2 * MILLION));

        // The winter before season 5: every contract here has ended; a rookie deal renews.
        b.sign(100, Contract::rookie(4, &cfg)).unwrap();
        let ended = b.expire(5, &|_| 4, &cfg);
        assert_eq!(ended.len(), 43);
        assert_eq!(b.contracts.len(), 1);
        assert!(b.contracts[&100].pays(5) && b.contracts[&100].unclocked());
        // An unclocked deal counts in later seasons' payroll too.
        assert_eq!(b.live(&[100], 7), (1, cfg.min_salary));
    }
}
