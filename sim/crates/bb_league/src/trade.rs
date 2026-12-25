//! Trades (league-spec §7.4, §7.5; build step B6): players only, up to three a side.
//!
//! **What a player is worth in a trade** (§7.1 item 4): the market price of the Value the
//! public aging curve gives him in each season his contract still runs, minus his salary.
//! A bad contract has negative worth. A general manager weighs the present season and the
//! later ones by his mode (§7.3 item 1) and adds his liking (L28).
//!
//! **How a club judges a trade** (§7.5):
//!
//! - *Displacement.* A club's roster is worth the talent in its places. Talent is counted
//!   above the least salary (what any free agent gives a club), and so is a contract's
//!   cost. At each role the places of the club's 26 count in full, the rest of its role
//!   shape counts `depth_weight`, and a player beyond the shape counts nothing. So a player
//!   who comes in is worth what he adds over the player he pushes out, and a player no
//!   better than the backup adds almost nothing. The price scale is steep at the top
//!   (§6.7), so one star is worth more than three good players. Every contract's cost
//!   counts, in a place or not.
//! - *The 10% margin.* A club says yes only when what its roster gets is at least 10% more
//!   than what its roster loses, so a round trip loses. A player who fills a glaring hole
//!   counts 15% more here (§7.5 item 3).
//! - *Never under his own worth.* What the roster gets must also be 10% more than the own
//!   worth of the players it gives (talent less contract, with no roster around them): a
//!   club does not give a surplus player away because he has no place.
//! - *A limit on need and taste.* **Build rule [C].** A club's need, mode and liking are its
//!   own view; they can make it pay more than a player's true worth (every season counted
//!   the same, nobody's liking). The true worth a club gets must be no more than 10% below
//!   the true worth it sends (`plain_floor`). So no trade costs a CPU club more than a
//!   tenth of what it sends, however a trader builds the offer.
//! - *A cut is not a gain.* A club that gets more players than it sends cuts down to 46
//!   (half the contract stays as dead money, §6.4). The cut of a bad contract can help the
//!   club, but it can make that cut with no trade, so the trade gets no credit for it.
//! - *Repeat asks.* The answer is a pure function of the league's state: the same offer on
//!   the same day gets the same answer.
//!
//! **Build rule [C].** The -40% of §7.5 item 3 for a redundant player is not applied on top:
//! displacement already gives a player with no place almost nothing.
//!
//! Fog pricing (§7.5 item 4) comes with the scouting fog (B7); the public view is the truth.

use crate::generate::GenConfig;
use crate::gm::{Gm, GmConfig, score_of};
use crate::money::{Books, Market, MoneyConfig};
use crate::player::{PlayerId, TeamId};
use crate::role::{CLUB_SHAPE, ROLE_COUNT, Role};
use crate::scout::Lens;
use crate::season::League;
use crate::value::ValueModel;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

/// The places of each role that count in full in a club's worth [E]: its 26 (§3.1). A
/// rotation of 5, a bullpen of 8, two catchers, a regular at each other position and a
/// second man at second base, shortstop, center field and right field.
pub const STARTERS: [usize; ROLE_COUNT] = [5, 8, 2, 1, 2, 1, 2, 1, 2, 2];
/// The regulars of each role [E]: a club with fewer players of a regular's price than this
/// has a glaring hole there (§7.5 item 3).
pub const REGULARS: [usize; ROLE_COUNT] = [5, 7, 1, 1, 1, 1, 1, 1, 1, 1];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TradeConfig {
    /// §7.4 item 1.
    pub max_players: usize,
    /// §7.5 item 1.
    pub margin: f64,
    /// §7.4 item 3: "Close" is within this share of acceptable.
    pub close: f64,
    /// What a place beyond a role's starters counts [E].
    pub depth_weight: f64,
    /// §7.4 item 6: ideas a CPU club weighs a week, and the days of a week.
    pub ideas_per_week: usize,
    pub week_days: u16,
    /// §2.3 item 2: the deadline is at this share of the season's league days (day 138 of
    /// about 185).
    pub deadline_share: f64,
    /// Contracts and role shape (§3.1).
    pub contracts: usize,
    pub min_kind: usize,
    /// How much of a general manager's mode weights and liking counts in a trade (1: all of
    /// §7.3; 0: every club prices a player the same). **Build rule [C]: one half.** At full
    /// strength a greedy trader who made one-for-one trades gained about $9M of worth in one
    /// preseason (he sold each club what its mode pays most for); at one half he gained
    /// nothing, and the CPU clubs still made trades that helped both sides. (Measured
    /// before `plain_floor` was added; `measure_trades` is the tool.)
    pub lean: f64,
    /// §7.5 item 3: a player who fills a glaring hole is worth this much more to the club.
    pub hole_bonus: f64,
    /// The most a club's need, mode and liking together may cost it: it says yes only when
    /// the true worth it gets is no more than this share below the true worth it sends.
    /// **Build rule [C].** Without it, a trader in the 12-club test league got a $12.6M
    /// player for $9.3M of worth from a club that likes pitchers and had a hole
    /// (`cpu_clubs_trade_and_a_greedy_trader_gains_little`).
    pub plain_floor: f64,
    /// §7.5 item 4, fog pricing: a club prices a player it does not own this share of the
    /// way from the center of its scouting range down to the low end (1: at the low end, as
    /// the spec says).
    pub buy_low: f64,
    /// The other side of fog pricing. **Build rule [C], not in the spec:** a club prices a
    /// player of its own this share of the way from the center of its range up to the high
    /// end (1: at the high end). The truth is inside every range, so with both at 1 a club
    /// never gets less true worth than its own prices say. With the spec's half alone, a
    /// trader with his own club's scouting gained in all four test leagues ($0.4M to $4.3M
    /// in three weeks): each "yes" tells him where a club reads its own player too low.
    /// With both at 1 between CPU clubs, the CPU clubs make no trade with each other
    /// (`measure_trades`, league-spec §12.1 B7): see `cpu_offer_care`.
    pub sell_high: f64,
    /// Fog pricing between two CPU clubs in their weekly trades (§7.4 item 6), as a share
    /// of `buy_low` and `sell_high`: how careful the club that makes the offer is, and how
    /// careful the club that answers it is (1: as careful as with any offer; 0: the center
    /// of its ranges). **Build rule, not in the spec: 0.05 each** (the owner's choice of
    /// 2026-12-23 after #323 switched the startup draft to scouting views; previously 0.15
    /// from 2026-12-14 and 0.25 in the first build).
    ///
    /// Why: full care on both sides stops every trade between CPU clubs (a club's low end
    /// of a player is far below the other club's high end of him). The care is there to
    /// stop a trader who asks for every trade and takes the "yes" answers that a club's
    /// scouting errors give him. A CPU club does not do that: it weighs three ideas a week.
    /// An offer from outside the weekly job (Nathan's offers, "What would it take?", "Shop
    /// Player") goes to [`Floor::answer`] on the league's floor and is answered with full
    /// care, so the greedy-trader result does not change.
    ///
    /// Measured before opening day in three 30-club leagues before #323 (`measure_trades`):
    /// at 1 no trade; at 1/4, 1 to 8 trades and then none (the fog off gave 3); at 0.15,
    /// 19 to 36; at 0, about 12 a week with no end (clubs trade on their scouting errors).
    /// After #323 across 30-club 162-game seasons (seeds 7 and 8, Seasons 1–2): at 0.15,
    /// 1.8 trades/season; at 0.05, 4.5 trades/season (stops on its own; human greedy trader
    /// still 0 trades and +$0.00M); at 0.00, 33.0 trades/season (churns with -$13.7M worst loss).
    pub cpu_offer_care: f64,
    pub cpu_answer_care: f64,
    /// The same care of a club that makes its weekly offer to Nathan's club.
    pub owner_offer_care: f64,
    /// The least that the player offered to Nathan is worth by his own scouts' reports, in
    /// units of $10,000 [E]. Without it nearly every offer is one spare player for another.
    pub owner_offer_worth: f64,
}

impl Default for TradeConfig {
    fn default() -> Self {
        Self {
            max_players: 3,
            margin: 0.10,
            close: 0.10,
            depth_weight: 0.5,
            ideas_per_week: 3,
            week_days: 7,
            deadline_share: 138.0 / 185.0,
            contracts: 46,
            min_kind: 21,
            lean: 0.5,
            hole_bonus: 0.15,
            plain_floor: 0.10,
            buy_low: 1.0,
            sell_high: 1.0,
            cpu_offer_care: 0.05,
            cpu_answer_care: 0.05,
            owner_offer_care: 0.05,
            owner_offer_worth: crate::money::MILLION as f64,
        }
    }
}

impl TradeConfig {
    /// The last league day a trade may be made in a season of `days` days.
    pub fn deadline(&self, days: u16) -> u16 {
        (days as f64 * self.deadline_share).round() as u16
    }
}

/// §7.4 item 4: why a club says no. **Append-only.**
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Reject {
    NotEnoughValue = 0,
    NoCapRoom = 1,
    NoRosterSpot = 2,
    RoleShape = 3,
    DeepAtPosition = 4,
    BadContract = 5,
    OutsideWindow = 6,
    AlreadyAnswered = 7,
    /// The offer itself is not a trade (too many players, a player not on that club).
    NotATrade = 8,
    /// After the season: a player whose contract is over goes to the market, not to a club.
    ContractOver = 9,
}

impl Reject {
    /// The one sentence the other general manager says.
    pub fn sentence(self) -> &'static str {
        match self {
            Reject::NotEnoughValue => "We would give more than we get.",
            Reject::NoCapRoom => "We do not have the cap room for that.",
            Reject::NoRosterSpot => "We have no roster place for another player.",
            Reject::RoleShape => "That leaves a club with too few pitchers or too few hitters.",
            Reject::DeepAtPosition => "We are already deep at that position.",
            Reject::BadContract => "We will not take on that contract.",
            Reject::OutsideWindow => "The trade window is closed.",
            Reject::AlreadyAnswered => "We answered that offer this week.",
            Reject::NotATrade => "That is not a trade we can make.",
            Reject::ContractOver => "His contract is over. He goes to the market this winter.",
        }
    }
}

/// §7.4 item 3.1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Yes,
    Close(Reject),
    No(Reject),
}

impl Verdict {
    pub fn sentence(self) -> &'static str {
        match self {
            Verdict::Yes => "Yes. We have a deal.",
            Verdict::Close(_) => "Close. Add a little and we have a deal.",
            Verdict::No(r) => r.sentence(),
        }
    }
}

/// A trade between two clubs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offer {
    pub a: TeamId,
    pub b: TeamId,
    /// Club `a`'s players who go to `b`, and `b`'s who go to `a`.
    pub a_gives: Vec<PlayerId>,
    pub b_gives: Vec<PlayerId>,
}

/// One player on the trading floor: what each season his contract still runs is worth on the
/// market's scale (the first is the present season), and his salary.
#[derive(Clone, Debug, PartialEq)]
struct Line {
    yearly: Vec<f64>,
    salary: f64,
}

/// A player as one club prices him on the trading floor.
struct Seen {
    /// None: he has no contract (he is not on a club).
    line: Option<Line>,
    /// Talent and cost to the club's general manager (his mode and his liking count).
    asset: (f64, f64),
    /// The same with every season counted alike and nobody's liking.
    plain: (f64, f64),
}

/// The trading floor of one moment. Each club prices a player from its own scouting report
/// (league-spec §8): the center of its range for a player of its own, and the low end for a
/// player it would get (§7.5 item 4). A price is worked out once and kept.
pub struct Floor<'a> {
    /// The clubs' scouting. General managers get no other look at a player (§7.2).
    pub lens: Lens<'a>,
    pub clubs: &'a [Vec<PlayerId>],
    pub books: &'a Books,
    pub gms: &'a [Gm],
    pub season: i32,
    /// The share of the season that a trade counts from still to play: the present one, or the
    /// next one after the season (`winter`).
    pub left: f64,
    /// The season and its playoffs are over (§7.4 item 2). **Build rule [C]:** a contract
    /// counts from the next season on, and one that is over cannot be traded. Clubs may stand
    /// over or under 46 contracts, because free agency and the last cuts are still to come.
    pub winter: bool,
    pub money: &'a MoneyConfig,
    pub gm_cfg: &'a GmConfig,
    pub cfg: &'a TradeConfig,
    /// The market of this moment (ranks and asks on the public view).
    pub market: Market,
    model: ValueModel,
    generator: GenConfig,
    /// Each rostered player's club.
    home: BTreeMap<PlayerId, TeamId>,
    seen: RefCell<BTreeMap<(TeamId, PlayerId), Rc<Seen>>>,
    /// The present-season price of the last regular of each role in the league (each
    /// priced by his own club): a club with fewer players at that price than regulars has
    /// a glaring hole there.
    starter_level: [f64; ROLE_COUNT],
}

/// One club's roster after a trade: who is on it, and whom it had to cut to stay at 46
/// contracts.
#[derive(Clone, Debug, PartialEq)]
pub struct Settled {
    pub roster: Vec<PlayerId>,
    pub cut: Vec<PlayerId>,
    /// The roster's worth to the club, less the dead money of the cuts.
    pub value: f64,
}

/// What a trade is to one club.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Side {
    /// What its roster loses with the players it gives and gets with the players it takes,
    /// in its own dollars.
    pub give: f64,
    pub get: f64,
    /// The own worth of the players it gives.
    pub own: f64,
    /// What `get` must reach for a yes: 10% over `give` (less the hole bonus), and `own`.
    pub needs: f64,
}

impl<'a> Floor<'a> {
    #[allow(clippy::too_many_arguments)]
    pub fn new(lens: Lens<'a>, clubs: &'a [Vec<PlayerId>], books: &'a Books, gms: &'a [Gm], season: i32, left: f64, model: &ValueModel, generator: &GenConfig, money: &'a MoneyConfig, gm_cfg: &'a GmConfig, cfg: &'a TradeConfig) -> Self {
        let market = Market::new(&lens, clubs.len() as u16, model, money);
        let home = clubs.iter().enumerate().flat_map(|(t, c)| c.iter().map(move |id| (*id, t as TeamId))).collect();
        let f = Floor { lens, clubs, books, gms, season, left, winter: false, money, gm_cfg, cfg, market, model: model.clone(), generator: generator.clone(), home, seen: RefCell::new(BTreeMap::new()), starter_level: [0.0; ROLE_COUNT] };
        f.leveled()
    }

    /// The same floor after the season (`winter`).
    pub fn after_season(mut self) -> Self {
        self.winter = true;
        self.left = 1.0;
        self.seen.get_mut().clear();
        self.leveled()
    }

    fn leveled(mut self) -> Self {
        let mut by_role: [Vec<f64>; ROLE_COUNT] = Default::default();
        for (t, club) in self.clubs.iter().enumerate() {
            for id in club {
                if let Some(line) = &self.seen(t as TeamId, *id).line {
                    by_role[self.role(*id).index()].push(line.yearly[0]);
                }
            }
        }
        for (r, v) in by_role.iter_mut().enumerate() {
            v.sort_by(|a, b| b.total_cmp(a));
            self.starter_level[r] = v
                .get((REGULARS[r] * self.clubs.len()).saturating_sub(1))
                .or(v.last())
                .copied()
                .unwrap_or(0.0);
        }
        self
    }

    /// The first season that counts in a trade.
    fn first_season(&self) -> i32 {
        self.season + i32::from(self.winter)
    }

    /// His contract is over: it pays nothing from the first season that counts.
    fn over(&self, id: PlayerId) -> bool {
        self.books
            .contracts
            .get(&id)
            .is_none_or(|c| !c.unclocked() && c.last() < self.first_season())
    }

    fn role(&self, id: PlayerId) -> Role {
        self.lens.player(id).role
    }

    /// Player `id` as club `t` prices him.
    fn seen(&self, t: TeamId, id: PlayerId) -> Rc<Seen> {
        if let Some(s) = self.seen.borrow().get(&(t, id)) {
            return s.clone();
        }
        let view = self.lens.view(t, id);
        // A player the club would get is priced at the low end of its range (§7.5 item 4).
        let shift = if self.home.get(&id) == Some(&t) { self.cfg.sell_high } else { -self.cfg.buy_low };
        let grades: [f64; crate::attr::ATTR_COUNT] = core::array::from_fn(|i| view.grades[i] + shift * (view.grades[i] - view.low[i]));
        let line = self.books.contracts.get(&id).filter(|_| !self.winter || !self.over(id)).map(|c| {
            // An unclocked rookie is the club's until his clock starts by itself, and three
            // seasons more (§6.3).
            let seasons = if c.unclocked() { (view.player.class_season + self.money.rookie_guard_season - 1 - self.season).max(0) + self.money.rookie_years as i32 } else { c.last() - self.season + 1 };
            let yearly = (i32::from(self.winter)..seasons.max(1 + i32::from(self.winter))).map(|k| self.market.dollars(score_of(view.player, &grades, self.season, k, &self.market, &self.generator, &self.model), self.money) as f64).collect();
            Line { yearly, salary: c.salary as f64 }
        });
        let (asset, plain) = match (&line, self.gms.get(t as usize)) {
            (Some(l), Some(gm)) => {
                let tilt = self.cfg.lean * (2.0 * gm.now_weight(self.gm_cfg) - 1.0);
                let like = 1.0 + self.cfg.lean * (gm.liking(&view, self.season, self.gm_cfg) - 1.0);
                (self.asset_with(tilt, like, l), self.asset_with(0.0, 1.0, l))
            }
            (Some(l), None) => (self.asset_with(0.0, 1.0, l), self.asset_with(0.0, 1.0, l)),
            (None, _) => ((0.0, 0.0), (0.0, 0.0)),
        };
        let s = Rc::new(Seen { line, asset, plain });
        self.seen.borrow_mut().insert((t, id), s.clone());
        s
    }

    /// A player's talent and his contract's cost to club `t`'s general manager, over the
    /// seasons the contract still runs: the present season with his mode's weight on now
    /// (and only the share of it still to play), the later ones with the rest.
    fn asset(&self, t: TeamId, id: PlayerId) -> (f64, f64) {
        self.seen(t, id).asset
    }

    fn asset_with(&self, tilt: f64, like: f64, line: &Line) -> (f64, f64) {
        let (now, later) = ((1.0 + tilt) * self.left, 1.0 - tilt);
        // Above the least salary: what any free agent would give in his place, and cost.
        let least = self.money.min_salary as f64;
        let line = Line { yearly: line.yearly.iter().map(|y| (y - least).max(0.0)).collect(), salary: line.salary - least };
        let talent = now * line.yearly[0] + later * line.yearly[1..].iter().sum::<f64>();
        let cost = (now + later * (line.yearly.len() - 1) as f64) * line.salary;
        // A general manager likes a player's worth more (§7.3 item 4), not his talent before
        // cost: 15% on the talent of a player paid near his worth is far more than 15% of
        // his worth.
        (talent + (like - 1.0) * (talent - cost).max(0.0), cost)
    }

    /// His worth to club `t` with no roster around him: talent less cost.
    pub fn worth(&self, t: TeamId, id: PlayerId) -> f64 {
        let (talent, cost) = self.asset(t, id);
        talent - cost
    }

    /// His worth as club `t` reads him with no general manager's leaning: every season
    /// counts the same and nobody likes him more. With the fog off it is his true worth,
    /// the measure of who won a trade (§7.6 item 2).
    pub fn plain(&self, t: TeamId, id: PlayerId) -> f64 {
        let (talent, cost) = self.seen(t, id).plain;
        talent - cost
    }

    /// What a roster is worth to club `t` (module header).
    pub fn roster(&self, t: TeamId, ids: &[PlayerId]) -> f64 {
        self.roster_by(ids, &|id| self.asset(t, id))
    }

    /// What a roster is worth as club `t` reads it with no leaning (see [`Floor::plain`]).
    pub fn plain_roster(&self, t: TeamId, ids: &[PlayerId]) -> f64 {
        self.roster_by(ids, &|id| self.seen(t, id).plain)
    }

    fn roster_by(&self, ids: &[PlayerId], asset: &dyn Fn(PlayerId) -> (f64, f64)) -> f64 {
        let mut by_role: [Vec<f64>; ROLE_COUNT] = Default::default();
        let mut cost = 0.0;
        for id in ids {
            let (talent, c) = asset(*id);
            by_role[self.role(*id).index()].push(talent);
            cost += c;
        }
        let mut total = -cost;
        for (r, v) in by_role.iter_mut().enumerate() {
            v.sort_by(|a, b| b.total_cmp(a));
            for (i, talent) in v.iter().take(CLUB_SHAPE[r] as usize).enumerate() {
                total += if i < STARTERS[r] { *talent } else { self.cfg.depth_weight * talent };
            }
        }
        total
    }

    fn after(&self, t: TeamId, out: &[PlayerId], inc: &[PlayerId]) -> Vec<PlayerId> {
        self.clubs[t as usize].iter().copied().filter(|id| !out.contains(id)).chain(inc.iter().copied()).collect()
    }

    fn kinds(&self, club: &[PlayerId]) -> (usize, usize) {
        let pitchers = club.iter().filter(|id| self.role(**id).is_pitcher()).count();
        (pitchers, club.len() - pitchers)
    }

    /// Club `t`'s roster after it sends `out` and takes `inc`. A club over 46 contracts
    /// cuts down at once (§7.4 item 1): each time the player whose loss, with half his
    /// contract left as dead money (§6.4), costs it least, and never one of a kind it would
    /// then have too few of. (A club under 46 signs from the pool afterward; the rules keep
    /// the cap room for that.)
    ///
    /// A cut that helps the club is not a gain of the trade. Half of a bad contract goes
    /// away with a cut (§6.4), so a club can gain by the cut of a player it has now; it can
    /// make that cut with no trade. Such a gain is left out of `value`, or a trader could
    /// send two bad contracts for one good player and be paid with the club's own cut.
    pub fn settle(&self, t: TeamId, out: &[PlayerId], inc: &[PlayerId]) -> Settled {
        let mut roster = self.after(t, out, inc);
        let (mut cut, mut dead, mut windfall) = (Vec::new(), 0.0, 0.0);
        while roster.len() > self.cfg.contracts && !self.winter {
            let with = self.roster(t, &roster);
            let (pitchers, hitters) = self.kinds(&roster);
            let mut best: Option<(f64, PlayerId)> = None;
            for id in &roster {
                let pitcher = self.role(*id).is_pitcher();
                if (if pitcher { pitchers } else { hitters }) <= self.cfg.min_kind {
                    continue;
                }
                let rest: Vec<PlayerId> = roster.iter().copied().filter(|x| x != id).collect();
                let value = self.roster(t, &rest) - 0.5 * self.asset(t, *id).1;
                if best.is_none_or(|(b, at)| value > b || (value == b && *id > at)) {
                    best = Some((value, *id));
                }
            }
            let Some((value, id)) = best else { break };
            if !inc.contains(&id) {
                windfall += (value - with).max(0.0);
            }
            dead += 0.5 * self.asset(t, id).1;
            roster.retain(|x| *x != id);
            cut.push(id);
        }
        let value = self.roster(t, &roster) - dead - windfall;
        Settled { roster, cut, value }
    }

    /// What the trade is to club `t`, which sends `out` and takes `inc`.
    pub fn side(&self, t: TeamId, out: &[PlayerId], inc: &[PlayerId]) -> Side {
        let before = self.roster(t, &self.clubs[t as usize]);
        let without = self.roster(t, &self.after(t, out, &[]));
        let after = self.settle(t, out, inc).value;
        let own: f64 = out.iter().map(|id| self.worth(t, *id)).sum();
        let give = before - without;
        // §7.5 item 3: a player who fills a glaring hole is worth more. The club has a hole
        // at a role when, with `out` gone, it has fewer players of a starter's price there
        // than starters; a player of that price fills it.
        let rest = self.after(t, out, &[]);
        let price = |id: &PlayerId| self.seen(t, *id).line.as_ref().map_or(0.0, |l| l.yearly[0]);
        let mut holes: [usize; ROLE_COUNT] = core::array::from_fn(|r| REGULARS[r].saturating_sub(rest.iter().filter(|id| self.role(**id).index() == r && price(id) >= self.starter_level[r]).count()));
        let mut bonus = 0.0;
        for id in inc {
            let r = self.role(*id).index();
            if holes[r] > 0 && price(id) >= self.starter_level[r] {
                holes[r] -= 1;
                bonus += self.cfg.hole_bonus * self.worth(t, *id).max(0.0);
            }
        }
        Side { give, get: after - without + bonus, own, needs: (give + self.cfg.margin * give.abs()).max(own + self.cfg.margin * own.abs()) }
    }

    /// The rules a trade must keep (§7.4 item 1, §3.1): the players are the clubs' own, at
    /// most three a side, and afterward each club has at most 46 contracts, can still reach
    /// the role shape, and is under the cap now and in every later season of the contracts
    /// it takes (with its free places filled at the least salary, as for any signing).
    pub fn legal(&self, o: &Offer) -> Result<(), Reject> {
        let n = self.clubs.len() as TeamId;
        if o.a == o.b || o.a >= n || o.b >= n || o.a_gives.len() > self.cfg.max_players || o.b_gives.len() > self.cfg.max_players || o.a_gives.len() + o.b_gives.len() == 0 {
            return Err(Reject::NotATrade);
        }
        let own = |t: TeamId, ids: &[PlayerId]| ids.iter().enumerate().all(|(i, id)| self.clubs[t as usize].contains(id) && !ids[..i].contains(id));
        if !own(o.a, &o.a_gives) || !own(o.b, &o.b_gives) {
            return Err(Reject::NotATrade);
        }
        if self.winter && o.a_gives.iter().chain(&o.b_gives).any(|id| self.over(*id)) {
            return Err(Reject::ContractOver);
        }
        for (t, out, inc) in [(o.a, &o.a_gives, &o.b_gives), (o.b, &o.b_gives, &o.a_gives)] {
            self.club_ok(t, &self.settle(t, out, inc), inc, self.money)?;
        }
        Ok(())
    }

    /// One club's roster after a trade: places, shape and cap (under `money`'s cap). The
    /// dead money of its cuts counts.
    fn club_ok(&self, t: TeamId, after: &Settled, inc: &[PlayerId], money: &MoneyConfig) -> Result<(), Reject> {
        // After the season, the players who are still the club's next season.
        let next: Vec<PlayerId>;
        let club = if self.winter {
            next = after
                .roster
                .iter()
                .copied()
                .filter(|id| !self.over(*id))
                .collect();
            &next
        } else {
            &after.roster
        };
        if club.len() > self.cfg.contracts {
            return Err(Reject::NoRosterSpot);
        }
        let (pitchers, hitters) = self.kinds(club);
        let free = self.cfg.contracts - club.len();
        let most = self.cfg.contracts - self.cfg.min_kind;
        if pitchers > most || hitters > most || pitchers + free < self.cfg.min_kind || hitters + free < self.cfg.min_kind {
            return Err(Reject::RoleShape);
        }
        let last = inc.iter().chain(&after.cut).filter_map(|id| self.books.contracts.get(id)).map(|c| c.last()).max().unwrap_or(self.season).max(self.season);
        for season in self.first_season()..=last {
            let (held, _) = self.books.live(club, season);
            let places = if season == self.season { self.money.contracts } else { self.money.offseason_contracts };
            let dead: u32 = after.cut.iter().filter_map(|id| self.books.contracts.get(id)).filter(|c| c.pays(season)).map(|c| c.salary / 2).sum();
            if self.books.payroll(t, club, season) + dead + self.money.min_salary * places.saturating_sub(held) > money.cap {
                return Err(Reject::NoCapRoom);
            }
        }
        Ok(())
    }

    /// The answer of club `t`'s general manager to a trade in which he sends `out` and takes
    /// `inc` (§7.4 item 3.1). `o` is the whole offer, for the rules.
    pub fn answer(&self, t: TeamId, o: &Offer) -> Verdict {
        if let Err(r) = self.legal(o) {
            return Verdict::No(r);
        }
        let (out, inc) = if t == o.a { (&o.a_gives, &o.b_gives) } else { (&o.b_gives, &o.a_gives) };
        // His own cap is lower than the league's (his cushion; a Cheapskate's budget).
        let budget = self.gms[t as usize].budget(self.money, self.gm_cfg);
        if let Err(r) = self.club_ok(t, &self.settle(t, out, inc), inc, &budget) {
            return Verdict::No(r);
        }
        let s = self.side(t, out, inc);
        let short = self.plain_short(t, out, inc);
        if s.get >= s.needs && short <= 0.0 {
            return Verdict::Yes;
        }
        // Why not: a contract worth $1M less than nothing to him; a player with no place; or
        // value.
        let reason = if inc.iter().any(|id| self.worth(t, *id) < -(crate::money::MILLION as f64)) {
            Reject::BadContract
        } else if inc.iter().any(|id| self.side(t, out, &[*id]).get <= 0.05 * self.worth(t, *id)) {
            Reject::DeepAtPosition
        } else {
            Reject::NotEnoughValue
        };
        let sent: f64 = out.iter().map(|id| self.plain(t, *id)).sum();
        if s.get >= s.needs - self.cfg.close * s.needs.abs() && short <= self.cfg.close * sent.abs() { Verdict::Close(reason) } else { Verdict::No(reason) }
    }

    /// How far the plain worth club `t` gets is below the least it takes for the plain
    /// worth it sends ([`TradeConfig::plain_floor`]); zero or less: enough. Both are the
    /// club's own readings.
    pub fn plain_short(&self, t: TeamId, out: &[PlayerId], inc: &[PlayerId]) -> f64 {
        let sent: f64 = out.iter().map(|id| self.plain(t, *id)).sum();
        let got: f64 = inc.iter().map(|id| self.plain(t, *id)).sum();
        sent - self.cfg.plain_floor * sent.abs() - got
    }

    /// §7.4 item 3.2, "What would it take?": the proposer `from` asks what he must add to
    /// his offer for the other club to say yes. The answer is the player of his, not in the
    /// offer, who is worth the least to himself among those who make it a yes (none: nothing
    /// he owns would do it, or the offer is full).
    pub fn what_would_it_take(&self, from: TeamId, o: &Offer) -> Option<PlayerId> {
        let other = if from == o.a { o.b } else { o.a };
        let mine = if from == o.a { &o.a_gives } else { &o.b_gives };
        if mine.len() >= self.cfg.max_players {
            return None;
        }
        let mut rest: Vec<PlayerId> = self.clubs[from as usize].iter().copied().filter(|id| !mine.contains(id)).collect();
        rest.sort_by(|a, b| self.worth(from, *a).total_cmp(&self.worth(from, *b)).then(a.cmp(b)));
        rest.into_iter().find(|id| {
            let mut more = o.clone();
            if from == o.a { more.a_gives.push(*id) } else { more.b_gives.push(*id) }
            self.answer(other, &more) == Verdict::Yes
        })
    }

    /// The best one-for-one trade of `player` (club `from`'s) with club `to`: the player of
    /// `to` that `to` would give for him and that is worth the most to `from`. Returns the
    /// offer and what it is to `from`.
    pub fn best_swap(&self, from: TeamId, player: PlayerId, to: TeamId) -> Option<(Offer, Side)> {
        self.best_swap_with(self, from, player, to)
    }

    /// [`Floor::best_swap`] when the club that answers prices on its own floor, `answers`
    /// (the same moment, with its own care in the fog). `self` is the floor of `from`.
    pub fn best_swap_with(&self, answers: &Floor, from: TeamId, player: PlayerId, to: TeamId) -> Option<(Offer, Side)> {
        // `to` gives nobody worth more to it than what it gets: a cheap first cut.
        let ceiling = answers.worth(to, player);
        let mut best: Option<(Offer, Side)> = None;
        for back in &self.clubs[to as usize] {
            if answers.worth(to, *back) * (1.0 + self.cfg.margin) > ceiling {
                continue;
            }
            let o = Offer { a: from, b: to, a_gives: vec![player], b_gives: vec![*back] };
            if answers.answer(to, &o) != Verdict::Yes {
                continue;
            }
            let s = self.side(from, &o.a_gives, &o.b_gives);
            if best.as_ref().is_none_or(|(_, b)| s.get - s.give > b.get - b.give) {
                best = Some((o, s));
            }
        }
        best
    }

    /// §7.4 item 3.3, "Shop Player": up to four real offers for one player from the other
    /// clubs, the best for his club first. Each is an offer its club says yes to.
    pub fn shop(&self, from: TeamId, player: PlayerId) -> Vec<(Offer, Side)> {
        let mut offers: Vec<(Offer, Side)> = (0..self.clubs.len() as TeamId).filter(|t| *t != from).filter_map(|t| self.best_swap(from, player, t)).collect();
        offers.sort_by(|a, b| (b.1.get - b.1.give).total_cmp(&(a.1.get - a.1.give)).then(a.0.b.cmp(&b.0.b)));
        offers.truncate(4);
        offers
    }

    /// The ideas a CPU club weighs in a week (§7.4 item 6): the players it could best do
    /// without, the ones whose own worth is furthest above what the roster loses with them.
    pub fn ideas(&self, t: TeamId) -> Vec<PlayerId> {
        let club = &self.clubs[t as usize];
        let before = self.roster(t, club);
        let mut spare: Vec<(f64, PlayerId)> = club.iter().map(|id| (self.worth(t, *id) - (before - self.roster(t, &self.after(t, &[*id], &[]))), *id)).filter(|(x, _)| *x > 0.0).collect();
        spare.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        spare.into_iter().take(self.cfg.ideas_per_week).map(|x| x.1).collect()
    }

    /// The trade club `t` would make this week, if any: for each idea, the best offer among
    /// the other clubs (`open`: those that have not traded this week) that is a yes for both.
    pub fn cpu_trade(&self, t: TeamId, open: &[bool]) -> Option<Offer> {
        self.cpu_trade_with(self, t, open)
    }

    /// [`Floor::cpu_trade`] when the clubs that answer price on their own floor, `answers`.
    /// `self` is the floor of the club that makes the offer.
    pub fn cpu_trade_with(&self, answers: &Floor, t: TeamId, open: &[bool]) -> Option<Offer> {
        let mut best: Option<(Offer, f64)> = None;
        for player in self.ideas(t) {
            for to in (0..self.clubs.len() as TeamId).filter(|x| *x != t && open[*x as usize]) {
                let Some((o, s)) = self.best_swap_with(answers, t, player, to) else { continue };
                if self.answer(t, &o) == Verdict::Yes && best.as_ref().is_none_or(|(_, b)| s.get - s.give > *b) {
                    best = Some((o, s.get - s.give));
                }
            }
        }
        best.map(|x| x.0)
    }
}

/// Make a trade on the club lists. The caller has checked [`Floor::legal`]. Contracts
/// follow the players (they are kept by player), so a contract season counts in full
/// against the club that holds him (§6.1 item 3) and a rookie's clock travels with him.
pub fn swap(clubs: &mut [Vec<PlayerId>], o: &Offer) {
    clubs[o.a as usize].retain(|id| !o.a_gives.contains(id));
    clubs[o.b as usize].retain(|id| !o.b_gives.contains(id));
    clubs[o.a as usize].extend(&o.b_gives);
    clubs[o.b as usize].extend(&o.a_gives);
}

/// A trade that was made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TradeRecord {
    /// The last league day played before it (0: before opening day).
    pub day: u16,
    pub offer: Offer,
    /// Players a club cut to stay at 46 contracts, and players a club signed from the pool
    /// into a place the trade left free.
    pub cut: Vec<(TeamId, PlayerId)>,
    pub signed: Vec<(TeamId, PlayerId)>,
}

impl TradeRecord {
    pub fn encode(&self, e: &mut crate::player::Enc) {
        e.u16(self.day);
        e.u16(self.offer.a);
        e.u16(self.offer.b);
        for list in [&self.offer.a_gives, &self.offer.b_gives] {
            e.u8(list.len() as u8);
            list.iter().for_each(|id| e.u32(*id));
        }
        for list in [&self.cut, &self.signed] {
            e.u8(list.len() as u8);
            for (t, id) in list {
                e.u16(*t);
                e.u32(*id);
            }
        }
    }
}

/// What the owner of a club did with a trade that another club offered him.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Answer {
    None = 0,
    Yes = 1,
    No = 2,
}

/// A trade that another club offered to the club a person runs (§7.4 item 6). In `offer`, the
/// club that offers is `a`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OfferToMe {
    /// The last league day played before it (0: before opening day).
    pub day: u16,
    pub offer: Offer,
    pub answer: Answer,
}

impl OfferToMe {
    pub fn encode(&self, e: &mut crate::player::Enc) {
        e.u16(self.day);
        e.u16(self.offer.a);
        e.u16(self.offer.b);
        for list in [&self.offer.a_gives, &self.offer.b_gives] {
            e.u8(list.len() as u8);
            list.iter().for_each(|id| e.u32(*id));
        }
        e.u8(self.answer as u8);
    }
}

impl League {
    /// The trading floor of this moment, as the clubs' scouts see the players.
    pub fn floor(&self) -> Floor<'_> {
        self.floor_with(self.lens())
    }

    pub(crate) fn floor_with<'a>(&'a self, lens: Lens<'a>) -> Floor<'a> {
        self.floor_of(lens, &self.trade_cfg)
    }

    /// The trading floor of this moment under the trade numbers `cfg`.
    pub(crate) fn floor_of<'a>(&'a self, lens: Lens<'a>, cfg: &'a TradeConfig) -> Floor<'a> {
        let left = if self.schedule.days == 0 { 1.0 } else { 1.0 - (self.day.min(self.schedule.days) as f64 / self.schedule.days as f64) };
        let floor = Floor::new(lens, &self.clubs, &self.books, &self.gms, self.season, left, &ValueModel::first(), &GenConfig::default(), &self.money, &self.gm_cfg, cfg);
        if self.season_over() { floor.after_season() } else { floor }
    }

    /// §7.4 item 2: trades are open from before opening day to the deadline, and after the
    /// last playoff game. **Build rule [C]:** the window after the playoffs closes when the
    /// winter begins (its first step, the contracts that ended), and trades are open again
    /// before opening day.
    pub fn trade_window_open(&self) -> bool {
        if self.season_over() {
            return self.offices.values().all(|o| o.winter.keep.is_none());
        }
        self.playoffs.is_none() && self.day <= self.trade_cfg.deadline(self.schedule.days)
    }

    /// A trade of this season was made after its last game.
    pub fn made_after_season(&self, t: &TradeRecord) -> bool {
        t.day > self.trade_cfg.deadline(self.schedule.days)
    }

    /// Each club's players as they stood at its last game: the trades since are taken back.
    /// The awards, the playing time and the year's growth belong to the club a player played for.
    pub(crate) fn clubs_in_season(&self) -> Vec<Vec<PlayerId>> {
        let mut clubs = self.clubs.clone();
        for t in self
            .trades
            .iter()
            .rev()
            .filter(|t| self.made_after_season(t))
        {
            let o = &t.offer;
            swap(
                &mut clubs,
                &Offer {
                    a: o.a,
                    b: o.b,
                    a_gives: o.b_gives.clone(),
                    b_gives: o.a_gives.clone(),
                },
            );
        }
        clubs
    }

    /// One club's active 26 and lineups after it loses `gone` and takes `inc`: each player
    /// who comes in takes the level of a player who left, and the lineups are made again.
    /// If that does not give a legal active roster and farm, the whole club is set again
    /// automatically. None: the club cannot field its two sides.
    fn levels_after(&self, c: usize, club: &[PlayerId], gone: &[PlayerId], inc: &[PlayerId]) -> Option<(Vec<PlayerId>, crate::lineup::Lineup, crate::lineup::Lineup)> {
        use crate::farm::{ACTIVE_KIND, FARM_KIND_MIN};
        use crate::lineup::{ACTIVE, auto_active_seen, auto_lineup_seen};
        let model = ValueModel::first();
        let mut exposure = self.exposure.clone();
        for (id, e) in self.played() {
            let x = exposure.entry(id).or_default();
            *x = x.plus(e);
        }
        // Scout against the post-trade organization so incoming players get own-club sharpness.
        let mut post_clubs = self.clubs.clone();
        post_clubs[c] = club.to_vec();
        let lens = Lens::new(
            &self.people,
            &post_clubs,
            exposure,
            self.seeds.stream(),
            self.fog,
            self.season,
        );
        let pitcher = |id: &PlayerId| lens.player(*id).role.is_pitcher();
        let free = self.active[c].iter().filter(|id| gone.contains(id)).count();
        // A player the club cut at once (it was over 46) is not on `club`; a player sent down
        // less than ten league days ago stays on the farm, whichever club he is on now
        // (§3.1 item 3).
        let next_day = self.day + 1;
        let recalled = |id: &PlayerId| self.return_day.get(id).is_none_or(|d| *d <= next_day);
        let mut active: Vec<PlayerId> = self.active[c].iter().copied().filter(|id| !gone.contains(id)).chain(inc.iter().copied().filter(|id| club.contains(id) && recalled(id)).take(free)).collect();
        active.sort_unstable();
        let sides = |active: &[PlayerId]| {
            let farm: Vec<PlayerId> = club.iter().copied().filter(|id| !active.contains(id)).collect();
            let (p, fp) = (active.iter().filter(|id| pitcher(id)).count(), farm.iter().filter(|id| pitcher(id)).count());
            let in_band = |n: usize| (ACTIVE_KIND.0..=ACTIVE_KIND.1).contains(&n);
            if active.len() != ACTIVE || active.iter().any(|id| !club.contains(id)) || !in_band(p) || !in_band(active.len() - p) || fp < FARM_KIND_MIN || farm.len() - fp < FARM_KIND_MIN {
                return None;
            }
            Some((
                auto_lineup_seen(&lens, c as TeamId, active, &model)?,
                auto_lineup_seen(&lens, c as TeamId, &farm, &model)?,
            ))
        };
        if let Some((big, small)) = sides(&active) {
            return Some((active, big, small));
        }
        let ready: Vec<PlayerId> = club.iter().copied().filter(recalled).collect();
        let line = auto_lineup_seen(&lens, c as TeamId, &ready, &model)?;
        let active = auto_active_seen(&lens, c as TeamId, &ready, &line, &model, self.season);
        let (big, small) = sides(&active)?;
        Some((active, big, small))
    }

    /// Make a trade (§7.4): the players and their contracts move, a club over 46 contracts
    /// cuts down (the cut players go to the pool, half their contracts stay as dead money),
    /// a club under 46 signs from the pool at the players' asks, and both clubs' active
    /// rosters and lineups are set again. Nothing changes when it is refused.
    pub fn trade(&mut self, o: &Offer) -> Result<TradeRecord, Reject> {
        if !self.trade_window_open() {
            return Err(Reject::OutsideWindow);
        }
        let (sides, asks) = {
            let f = self.floor();
            f.legal(o)?;
            let sides = [(o.a, &o.a_gives, &o.b_gives), (o.b, &o.b_gives, &o.a_gives)].map(|(t, out, inc)| (t, f.settle(t, out, inc), out.clone(), inc.clone()));
            let asks: Vec<(PlayerId, u32)> = sides.iter().flat_map(|s| s.1.cut.iter()).map(|id| (*id, self.money.dropped(f.market.ask(*id, &self.money), self.money.fa_rounds))).collect();
            (sides, asks)
        };
        // Everything is worked out on copies first: a club that could not field its two
        // sides refuses the trade.
        let mut pool = self.free_agents.clone();
        let mut books = self.books.clone();
        let mut rec = TradeRecord { day: self.day, offer: o.clone(), cut: Vec::new(), signed: Vec::new() };
        let mut new = Vec::new();
        for (t, settled, out, inc) in &sides {
            let c = *t as usize;
            let mut club = settled.roster.clone();
            for id in &settled.cut {
                books.cut(*t, *id, self.season).map_err(|_| Reject::NotATrade)?;
                rec.cut.push((*t, *id));
            }
            // A free place is filled from the pool: the best player of a kind the club can
            // take, at his ask, for this season (§6.6 item 4).
            let most = self.trade_cfg.contracts - self.trade_cfg.min_kind;
            while club.len() < self.trade_cfg.contracts && !self.season_over() {
                let pitchers = club.iter().filter(|id| self.people[*id].player.role.is_pitcher()).count();
                let (hitters, free) = (club.len() - pitchers, self.trade_cfg.contracts - club.len());
                let must = if self.trade_cfg.min_kind.saturating_sub(pitchers) >= free {
                    Some(true)
                } else if self.trade_cfg.min_kind.saturating_sub(hitters) >= free {
                    Some(false)
                } else {
                    None
                };
                let at = pool.iter().position(|id| {
                    let p = self.people[id].player.role.is_pitcher();
                    let ask = books.asks.get(id).copied().unwrap_or(self.money.min_salary);
                    must.map_or(if p { pitchers < most } else { hitters < most }, |k| p == k) && books.can_add(*t, &club, ask, self.season, 1, self.money.contracts, self.money.contracts, &self.money).is_ok()
                });
                let Some(at) = at else { return Err(Reject::NoRosterSpot) };
                let id = pool.remove(at);
                let ask = books.asks.remove(&id).unwrap_or(self.money.min_salary);
                books.sign(id, crate::money::Contract::new(ask, self.season, 1)).map_err(|_| Reject::NotATrade)?;
                club.push(id);
                rec.signed.push((*t, id));
            }
            let gone: Vec<PlayerId> = out.iter().chain(&settled.cut).copied().collect();
            let (active, big, small) = self.levels_after(c, &club, &gone, inc).ok_or(Reject::RoleShape)?;
            new.push((c, club, active, big, small));
        }
        for (id, ask) in asks {
            pool.push(id);
            books.asks.insert(id, ask);
        }
        for (c, club, active, big, small) in new {
            self.clubs[c] = club;
            self.active[c] = active;
            self.lineups[c] = big;
            self.farm.lineups[c] = small;
        }
        self.rank_with_splits([o.a as usize, o.b as usize].into_iter(), &ValueModel::first());
        // A traded player keeps his farm days; a cut player has no club to be held by.
        for id in rec.cut.iter().map(|x| &x.1) {
            self.return_day.remove(id);
            // He is unsigned from today, not for the whole season (§5.4).
            if self.day > 0 {
                self.pool_since.insert(*id, self.day);
            }
        }
        for (_, id) in &rec.signed {
            self.pool_since.remove(id);
        }
        self.free_agents = pool;
        self.books = books;
        self.trades.push(rec.clone());
        self.day_trades.push(rec.clone());
        Ok(rec)
    }

    /// §7.4 item 6: the CPU clubs' trades of one week. Each club weighs its ideas in turn
    /// (the first club moves on by one each week); a club makes at most one trade a week.
    pub fn cpu_trades(&mut self) -> Vec<TradeRecord> {
        let n = self.clubs.len();
        let week = (self.day / self.trade_cfg.week_days.max(1)) as usize;
        let mut open: Vec<bool> = (0..n as TeamId).map(|t| !self.offices.get(&t).is_some_and(|o| o.manual_trades)).collect();
        let mut made = Vec::new();
        let (offers, answers) = self.weekly_cares();
        for k in 0..n {
            let t = ((k + week) % n) as TeamId;
            if !open[t as usize] {
                continue;
            }
            let offer = self.floor_of(self.lens(), &offers).cpu_trade_with(&self.floor_of(self.lens(), &answers), t, &open);
            let Some(o) = offer else { continue };
            if let Ok(rec) = self.trade(&o) {
                open[o.a as usize] = false;
                open[o.b as usize] = false;
                made.push(rec);
            }
        }
        made
    }

    /// The trade numbers of the clubs' weekly job: of the club that offers, and of the one that
    /// answers ([`TradeConfig::cpu_offer_care`]).
    fn weekly_cares(&self) -> (TradeConfig, TradeConfig) {
        let cfg = self.trade_cfg;
        let care = |share: f64| TradeConfig {
            buy_low: cfg.buy_low * share,
            sell_high: cfg.sell_high * share,
            ..cfg
        };
        (care(cfg.cpu_offer_care), care(cfg.cpu_answer_care))
    }

    /// §7.4 item 6: at most one offer a week to the club that a person runs, if he makes his
    /// own trades and wants offers. Each other club weighs one of its players for one of his. **Build rule [C]:** of the trades that a club would make and that his own assistant
    /// finds good or close to good, the one that is best for him by his scouts' reports. The
    /// same offer does not come twice in a season.
    pub(crate) fn week_offer(&mut self) {
        let Some(me) = self.my_club else { return };
        let asked = self
            .offices
            .get(&me)
            .is_some_and(|o| o.manual_trades && !o.no_offers);
        if !asked || me as usize >= self.clubs.len() {
            return;
        }
        let best = {
            let cfg = self.trade_cfg;
            let (_, answers) = self.weekly_cares();
            let care = cfg.owner_offer_care;
            let offers = TradeConfig {
                buy_low: cfg.buy_low * care,
                sell_high: cfg.sell_high * care,
                ..cfg
            };
            let (theirs, mine) = (
                self.floor_of(self.lens(), &offers),
                self.floor_of(self.lens(), &answers),
            );
            let mut best: Option<(f64, Offer)> = None;
            for t in (0..self.clubs.len() as TeamId).filter(|t| *t != me) {
                // A man who is worth his while: no swap of two spare players.
                let good = |id: &&PlayerId| mine.worth(me, **id) >= cfg.owner_offer_worth;
                for gives in self.clubs[t as usize].iter().filter(good) {
                    for wants in &self.clubs[me as usize] {
                        // A cheap look first: neither gives a man worth more to him than he gets.
                        let up = |f: &Floor, t: TeamId, out: PlayerId, inc: PlayerId| {
                            f.worth(t, inc) * (1.0 + cfg.hole_bonus) >= f.worth(t, out)
                        };
                        if !up(&mine, me, *wants, *gives) || !up(&theirs, t, *gives, *wants) {
                            continue;
                        }
                        let o = Offer {
                            a: t,
                            b: me,
                            a_gives: vec![*gives],
                            b_gives: vec![*wants],
                        };
                        if matches!(mine.answer(me, &o), Verdict::No(_)) {
                            continue;
                        }
                        let s = mine.side(me, &o.b_gives, &o.a_gives);
                        let gain = s.get - s.give;
                        if best.as_ref().is_none_or(|b| gain > b.0)
                            && self.offers.iter().all(|x| x.offer != o)
                            && theirs.answer(t, &o) == Verdict::Yes
                        {
                            best = Some((gain, o));
                        }
                    }
                }
            }
            best
        };
        if let Some((_, offer)) = best {
            self.offers.push(OfferToMe {
                day: self.day,
                offer,
                answer: Answer::None,
            });
        }
    }

    /// The offer that the owner of `my_club` can answer now: it stands for a week, while
    /// trades are open and both clubs still have the players.
    pub fn open_offer(&self) -> Option<&OfferToMe> {
        let x = self.offers.last()?;
        let has =
            |t: TeamId, ids: &[PlayerId]| ids.iter().all(|id| self.clubs[t as usize].contains(id));
        let o = &x.offer;
        (x.answer == Answer::None
            && self.trade_window_open()
            && self.my_club == Some(o.b)
            && self.day - x.day <= self.trade_cfg.week_days
            && has(o.a, &o.a_gives)
            && has(o.b, &o.b_gives))
        .then_some(x)
    }

    /// What the assistant of the owner's club says of an offer to it.
    pub fn advice(&self, offer: &Offer) -> Verdict {
        let cfg = self.weekly_cares().1;
        self.floor_of(self.lens(), &cfg).answer(offer.b, offer)
    }

    /// The owner's answer to the open offer. A yes makes the trade: the other club made the
    /// offer, so it is not asked again. None: there is no offer to answer.
    pub fn answer_offer(&mut self, yes: bool) -> Option<Result<(), Reject>> {
        let offer = self.open_offer()?.offer.clone();
        if yes && let Err(reason) = self.trade(&offer) {
            return Some(Err(reason));
        }
        let last = self.offers.last_mut().expect("the open offer");
        last.answer = if yes { Answer::Yes } else { Answer::No };
        Some(Ok(()))
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::bootstrap::Person;
    use crate::bootstrap::{BootConfig, startup};
    use crate::develop::DevConfig;
    use crate::gm::{Mode, Personality, personalities, pick_modes};
    use crate::lineup::{auto_active, auto_lineup_of};
    use crate::money::startup_books;
    use crate::stream::Seeds;

    struct World {
        people: BTreeMap<PlayerId, Person>,
        clubs: Vec<Vec<PlayerId>>,
        books: Books,
        gms: Vec<Gm>,
        model: ValueModel,
        generator: GenConfig,
        money: MoneyConfig,
        gm_cfg: GmConfig,
        cfg: TradeConfig,
    }

    fn world(seed: u64, teams: u16) -> World {
        let seeds = Seeds::new(seed);
        let (model, generator, money, gm_cfg) = (ValueModel::first(), GenConfig::default(), MoneyConfig::default(), GmConfig::default());
        let s = startup(&seeds, teams, 1, &BootConfig::for_teams(teams), &generator, &DevConfig::default(), &model);
        let clubs: Vec<Vec<PlayerId>> = s.clubs.iter().map(|c| c.iter().map(|p| p.player).collect()).collect();
        let lineups: Vec<_> = clubs.iter().map(|c| auto_lineup_of(&s.people, c, &model).unwrap()).collect();
        let active: Vec<Vec<PlayerId>> = clubs.iter().zip(&lineups).map(|(c, l)| auto_active(&s.people, c, l, &model, 1)).collect();
        let lens = Lens::truth(&s.people, 1);
        let books = startup_books(&seeds, &lens, &clubs, &active, 1, &model, &money);
        let market = Market::new(&lens, teams, &model, &money);
        let leagues: Vec<u8> = (0..teams).map(|t| (t * 2 / teams) as u8).collect();
        let modes = pick_modes(&lens, &clubs, &leagues, &market, &model, &gm_cfg);
        let gms = personalities(seeds.stream(), teams).into_iter().zip(modes).map(|(personality, mode)| Gm { personality, mode }).collect();
        World { people: s.people, clubs, books, gms, model, generator, money, gm_cfg, cfg: TradeConfig::default() }
    }

    impl World {
        fn floor(&self) -> Floor<'_> {
            Floor::new(Lens::truth(&self.people, 1), &self.clubs, &self.books, &self.gms, 1, 1.0, &self.model, &self.generator, &self.money, &self.gm_cfg, &self.cfg)
        }
    }

    #[test]
    fn a_trade_keeps_the_rules_and_a_round_trip_loses() {
        let mut w = world(7, 30);
        // Plain general managers, so the two sides see a player the same way.
        w.gms.iter_mut().for_each(|g| *g = Gm { personality: Personality::Balanced, mode: Mode::Balanced });
        let f = w.floor();
        let (a, b) = (0 as TeamId, 1 as TeamId);
        let by_worth = |t: TeamId| {
            let mut v = f.clubs[t as usize].clone();
            v.sort_by(|x, y| f.worth(t, *y).total_cmp(&f.worth(t, *x)).then(x.cmp(y)));
            v
        };
        let (best_a, best_b) = (by_worth(a), by_worth(b));
        // Not trades.
        let o = |a_gives: Vec<PlayerId>, b_gives: Vec<PlayerId>| Offer { a, b, a_gives, b_gives };
        assert_eq!(f.legal(&o(vec![], vec![])), Err(Reject::NotATrade));
        assert_eq!(f.legal(&o(best_a[..4].to_vec(), best_b[..4].to_vec())), Err(Reject::NotATrade));
        assert_eq!(f.legal(&o(vec![best_b[0]], vec![best_a[0]])), Err(Reject::NotATrade));
        assert_eq!(f.legal(&Offer { a, b: a, a_gives: vec![best_a[0]], b_gives: vec![best_a[1]] }), Err(Reject::NotATrade));
        // Two for one: the club that gets two cuts a player to stay at 46, and counts the
        // dead money; the club that gives two has a free place.
        let two = o(vec![best_a[0], best_a[1]], vec![best_b[0]]);
        let sb = f.settle(b, &two.b_gives, &two.a_gives);
        assert_eq!((sb.roster.len(), sb.cut.len()), (46, 1));
        assert!(!two.a_gives.contains(&sb.cut[0]), "club b cut a player it traded for");
        assert_eq!(f.settle(a, &two.a_gives, &two.b_gives).roster.len(), 45);
        // Three hitters for three pitchers breaks the shape of a 23/23 club (26 of a kind).
        let kind = |t: TeamId, pitcher: bool| f.clubs[t as usize].iter().copied().filter(|id| f.lens.player(*id).role.is_pitcher() == pitcher).take(3).collect::<Vec<_>>();
        assert_eq!(f.legal(&o(kind(a, false), kind(b, true))), Err(Reject::RoleShape));

        // The best player of a club for the worst of the other: no. The same player for
        // himself (a round trip) can never be a yes for both: each needs 10% more.
        let worst_a = *best_a.last().unwrap();
        assert!(matches!(f.answer(b, &o(vec![worst_a], vec![best_b[0]])), Verdict::No(_)));
        let mut both = 0;
        for x in &best_a[..12] {
            for y in &best_b[..12] {
                let t = o(vec![*x], vec![*y]);
                if f.legal(&t).is_ok() {
                    let (sa, sb) = (f.side(a, &t.a_gives, &t.b_gives), f.side(b, &t.b_gives, &t.a_gives));
                    // A yes needs at least the own worth of the player given.
                    assert!(sa.needs >= f.worth(a, *x) - 1e-9 && sb.needs >= f.worth(b, *y) - 1e-9);
                    // What a roster gets is never over the incoming player's own worth.
                    assert!(sa.get <= f.worth(a, *y).max(0.0) * (1.0 + f.cfg.hole_bonus) + 1e-9 && sb.get <= f.worth(b, *x).max(0.0) * (1.0 + f.cfg.hole_bonus) + 1e-9);
                    both += (f.answer(a, &t) == Verdict::Yes && f.answer(b, &t) == Verdict::Yes) as u32;
                }
                // The answer repeats.
                assert_eq!(f.answer(b, &t), f.answer(b, &t));
            }
        }
        println!("one-for-one trades among the 12 best of two plain clubs that both say yes to: {both}");

        // "What would it take?": an offer that is short becomes a yes with the player named,
        // and he is the one worth least to the proposer among those that do it.
        let mut named = 0;
        for asked in best_b.iter().take(46) {
            let short = o(vec![best_a[20]], vec![*asked]);
            if f.legal(&short).is_err() || f.answer(b, &short) == Verdict::Yes {
                continue;
            }
            if let Some(add) = f.what_would_it_take(a, &short) {
                let mut more = short.clone();
                more.a_gives.push(add);
                assert_eq!(f.answer(b, &more), Verdict::Yes);
                // Nobody worth less to club a does it.
                let cheaper = f.clubs[a as usize].iter().filter(|id| !more.a_gives.contains(id) && f.worth(a, **id) < f.worth(a, add));
                for id in cheaper {
                    let mut other = short.clone();
                    other.a_gives.push(*id);
                    assert_ne!(f.answer(b, &other), Verdict::Yes);
                }
                named += 1;
            }
        }
        assert!(named > 0, "no short offer could be made a yes");
        // Shop Player: every offer is a yes of its club, best for the seller first, at most four.
        let shopped = f.shop(a, best_a[3]);
        assert!(shopped.len() <= 4);
        for (i, (t, s)) in shopped.iter().enumerate() {
            assert_eq!(f.answer(t.b, t), Verdict::Yes);
            assert!(i == 0 || s.get - s.give <= shopped[i - 1].1.get - shopped[i - 1].1.give);
        }

        // A swap moves the players and their contracts' cap charge.
        let t = o(vec![best_a[5]], vec![best_b[5]]);
        let (pa, pb) = (f.books.payroll(a, &f.clubs[a as usize], 1), f.books.payroll(b, &f.clubs[b as usize], 1));
        let (sa, sb) = (w.books.contracts[&best_a[5]].salary, w.books.contracts[&best_b[5]].salary);
        let mut clubs = w.clubs.clone();
        swap(&mut clubs, &t);
        assert!(clubs[a as usize].contains(&best_b[5]) && clubs[b as usize].contains(&best_a[5]) && clubs[a as usize].len() == 46 && clubs[b as usize].len() == 46);
        assert_eq!(w.books.payroll(a, &clubs[a as usize], 1), pa - sa + sb);
        assert_eq!(w.books.payroll(b, &clubs[b as usize], 1), pb - sb + sa);
    }

    /// The CPU clubs trade with each other, and each trade is good for both by its own
    /// measure; a greedy trader who takes every one-for-one trade a club says yes to gains
    /// no worth (§7.6 item 2, on one preseason with no games).
    #[test]
    fn cpu_clubs_trade_and_a_greedy_trader_gains_little() {
        // Clubs trade seldom, and some small leagues have no trade: look at several.
        let mut made = 0;
        for seed in 7..=12 {
            let mut w = world(seed, 12);
            for _ in 0..3 {
                let mut open = vec![true; 12];
                for t in 0..12u16 {
                    if !open[t as usize] {
                        continue;
                    }
                    let o = w.floor().cpu_trade(t, &open);
                    if let Some(o) = o {
                        {
                            let f = w.floor();
                            assert_eq!((f.answer(o.a, &o), f.answer(o.b, &o)), (Verdict::Yes, Verdict::Yes));
                            for (t, out, inc) in [(o.a, &o.a_gives, &o.b_gives), (o.b, &o.b_gives, &o.a_gives)] {
                                let s = f.side(t, out, inc);
                                assert!(s.get >= s.give + f.cfg.margin * s.give.abs() && s.get >= s.own);
                            }
                        }
                        open[o.a as usize] = false;
                        open[o.b as usize] = false;
                        swap(&mut w.clubs, &o);
                        made += 1;
                    }
                }
            }
            for (t, club) in w.clubs.iter().enumerate() {
                assert_eq!(club.len(), 46);
                assert!(w.books.payroll(t as TeamId, club, 1) <= w.money.cap);
            }
        }
        assert!(made > 0, "the CPU clubs made no trade");
        // The greedy trader is club 0.
        let mut l = League::with_fog(7, 12, 12, crate::scout::FogConfig::off()).unwrap();
        let (trades, surplus, moved) = greedy_weeks(&mut l, 3, true);
        println!("CPU trades {made}; greedy trader: {trades} trades, got {:.2}M of worth, surplus {:.2}M", moved / 100.0, surplus / 100.0);
        // No club lets need and liking cost it more than a tenth of the worth it sends.
        assert!(surplus <= l.trade_cfg.plain_floor * moved + 1e-6);
        // Less than $1.5M of worth in all (a club's cap is $100M).
        assert!(surplus < 1.5 * crate::money::MILLION as f64, "the greedy trader gained {:.2}M in {trades} trades", surplus / 100.0);
    }

    /// §7.4 item 6 with the fog on (build rule [C], `TradeConfig::cpu_offer_care`): with full
    /// care on both sides the CPU clubs of a 30-club league make no trade; with 0.05 of the
    /// care (the owner's choice of 2026-12-23 after the scouted startup draft) they trade,
    /// and the trades stop by themselves (they do not trade back and forth on their scouting
    /// errors). Every club stays whole. An offer from outside the weekly job is still
    /// answered with full care.
    #[test]
    fn with_the_fog_on_cpu_clubs_trade_and_then_stop() {
        let mut careful = League::new(8, 30, 162).unwrap();
        assert!(careful.fog.on);
        careful.trade_cfg.cpu_offer_care = 1.0;
        careful.trade_cfg.cpu_answer_care = 1.0;
        assert!(careful.cpu_trades().is_empty(), "full care on both sides gave a trade");
        let mut l = League::new(8, 30, 162).unwrap();
        assert_eq!((l.trade_cfg.cpu_offer_care, l.trade_cfg.cpu_answer_care, l.trade_cfg.buy_low, l.trade_cfg.sell_high), (0.05, 0.05, 1.0, 1.0));
        let mut per_week = Vec::new();
        for _ in 0..8 {
            let made = l.cpu_trades();
            for r in &made {
                // The same trade back is not a yes for the club that answered: no round trip.
                let back = Offer { a: r.offer.b, b: r.offer.a, a_gives: r.offer.a_gives.clone(), b_gives: r.offer.b_gives.clone() };
                assert_ne!(l.floor().answer(back.b, &back), Verdict::Yes);
            }
            per_week.push(made.len());
        }
        println!(
            "CPU trades a week with the fog on (0.05 care after scouted startup draft): {per_week:?}"
        );
        let total: usize = per_week.iter().sum();
        assert!((1..=60).contains(&total), "{per_week:?}");
        assert_eq!(
            per_week[5..],
            [0, 0, 0],
            "the trades did not stop: {per_week:?}"
        );
        for (t, club) in l.clubs.iter().enumerate() {
            assert_eq!(club.len(), 46);
            assert!(l.books.payroll(t as TeamId, club, 1) <= l.money.cap);
            assert!(l.levels_whole(t as TeamId));
        }
    }

    /// The B7 test "the bot re-passes with fog on" (§7.6 item 2), without games, in four
    /// leagues. The clubs see the players through their scouting. One trader has his own
    /// club's scouting (he takes the center of each range); one knows the truth. Each asks
    /// every club for the trade he believes is best. The surplus is counted on the truth.
    /// Neither gains: a club buys at the low end of its range and sells at the high end,
    /// and the truth is inside the range.
    #[test]
    fn with_the_fog_on_a_greedy_trader_gains_nothing() {
        let mut gains = [0.0, 0.0];
        for seed in 7..=10 {
            for knows_truth in [false, true] {
                let mut l = League::new(seed, 12, 12).unwrap();
                assert!(l.fog.on && l.trade_cfg.buy_low == 1.0 && l.trade_cfg.sell_high == 1.0);
                let (trades, surplus, moved) = greedy_weeks(&mut l, 3, knows_truth);
                println!("fog on, league seed {seed}: greedy trader ({}): {trades} trades, got {:.2}M of worth, surplus {:.2}M", if knows_truth { "knows the truth" } else { "his own scouting" }, moved / 100.0, surplus / 100.0);
                gains[knows_truth as usize] += surplus;
                // (The truth and the public view rank the league a little differently, so
                // a trade can show a small gain on the truth's scale.)
                assert!(surplus < 1.5 * crate::money::MILLION as f64, "the greedy trader gained {:.2}M in {trades} trades", surplus / 100.0);
                for (t, club) in l.clubs.iter().enumerate() {
                    assert_eq!(club.len(), 46);
                    assert!(l.books.payroll(t as TeamId, club, 1) <= l.money.cap);
                }
            }
        }
        // In the four leagues together: the trader with his own scouting does not gain (0 trades
        // and $0.00M with the scouted startup draft), and the one who knows the truth gains less
        // than $2M.
        assert!(
            gains[0] <= 0.0 && gains[1] < 2.0 * crate::money::MILLION as f64,
            "{gains:?}"
        );
    }

    /// A greedy trader as club 0 for `weeks` weeks. Each week he asks each club for the
    /// trade that gains him the most true worth: every one-for-one trade, and every
    /// two-for-one trade for one of that club's ten best players (the "two good players for
    /// a star" trick). Returns his trades, his surplus (true worth got less true worth
    /// sent) and the true worth he got.
    fn greedy_weeks(l: &mut League, weeks: usize, knows_truth: bool) -> (usize, f64, f64) {
        let (mut trades, mut surplus, mut moved) = (0, 0.0, 0.0);
        for _ in 0..weeks {
            for to in 1..l.clubs.len() as TeamId {
                let best = {
                    // The clubs have their scouting reports. The trader knows the truth, or he
                    // has his own club's reports and takes the center of each range.
                    let (f, truth) = (l.floor(), l.true_floor());
                    let center = TradeConfig { buy_low: 0.0, sell_high: 0.0, ..l.trade_cfg };
                    let own = l.floor_of(l.lens(), &center);
                    let true_worth = |id: PlayerId| truth.plain(0, id);
                    let believed = |id: PlayerId| if knows_truth { truth.plain(0, id) } else { own.plain(0, id) };
                    let mine = f.clubs[0].clone();
                    let mut theirs = f.clubs[to as usize].clone();
                    theirs.sort_by(|a, b| believed(*b).total_cmp(&believed(*a)).then(a.cmp(b)));
                    let mut best: Option<(f64, Offer, f64)> = None;
                    let mut ask = |gives: Vec<PlayerId>, y: PlayerId| {
                        let gain = believed(y) - gives.iter().map(|x| believed(*x)).sum::<f64>();
                        // (The last test is the club's own limit, here to save time.)
                        if gain <= 0.0 || best.as_ref().is_some_and(|b| b.0 >= gain) || f.plain_short(to, &[y], &gives) > 0.0 {
                            return;
                        }
                        let real = true_worth(y) - gives.iter().map(|x| true_worth(*x)).sum::<f64>();
                        let o = Offer { a: 0, b: to, a_gives: gives, b_gives: vec![y] };
                        if f.answer(to, &o) == Verdict::Yes {
                            best = Some((gain, o, real));
                        }
                    };
                    for (i, x) in mine.iter().enumerate() {
                        for y in &theirs {
                            ask(vec![*x], *y);
                        }
                        for x2 in &mine[i + 1..] {
                            for y in theirs.iter().take(10) {
                                ask(vec![*x, *x2], *y);
                            }
                        }
                    }
                    best
                };
                if let Some((_, o, real)) = best {
                    let worth = l.true_floor().plain(0, o.b_gives[0]);
                    // The league can still refuse a trade that leaves a club unable to play.
                    if l.trade(&o).is_ok() {
                        moved += worth;
                        trades += 1;
                        surplus += real;
                    }
                }
            }
        }
        (trades, surplus, moved)
    }

    /// A league of 12 clubs, with no fog, whose CPU clubs trade before opening day. Not every
    /// league has such a trade, so this looks for one.
    pub(crate) fn trading_league() -> League {
        (1..=40)
            .map(|seed| {
                League::with_fog(seed, 12, 12, crate::scout::FogConfig::off()).expect("a league")
            })
            .find(|l| !l.clone().cpu_trades().is_empty())
            .expect("a league whose clubs trade before opening day")
    }

    /// Trades in a league: the weekly CPU trades and a two-for-one trade keep every club
    /// whole, legal and able to play.
    #[test]
    fn a_league_stays_whole_through_trades() {
        let mut l = trading_league();
        let before = l.digest();
        assert!(l.trade_window_open());
        let made = l.cpu_trades();
        assert!(!made.is_empty());
        assert_eq!(l.trades, made);
        assert_ne!(l.digest(), before);
        // A club trades at most once a week.
        let mut seen = std::collections::BTreeSet::new();
        for r in &made {
            assert!(seen.insert(r.offer.a) && seen.insert(r.offer.b));
        }
        // Two for one, made by hand: club 0 sends its two cheapest contracts of one kind for
        // club 1's cheapest of that kind. Club 1 cuts a player; club 0 signs one from the pool.
        let cheap = |l: &League, t: usize, n: usize| {
            let mut v: Vec<PlayerId> = l.clubs[t].iter().copied().filter(|id| l.people[id].player.role.is_pitcher()).collect();
            v.sort_by_key(|id| (l.books.contracts[id].salary, *id));
            v.truncate(n);
            v
        };
        let o = Offer { a: 0, b: 1, a_gives: cheap(&l, 0, 2), b_gives: cheap(&l, 1, 1) };
        let (pool, dead) = (l.free_agents.len(), l.books.dead.len());
        let rec = l.trade(&o).expect("a legal trade");
        assert_eq!((rec.cut.len(), rec.signed.len()), (1, 1));
        assert_eq!((rec.cut[0].0, rec.signed[0].0), (1, 0));
        assert_eq!(l.free_agents.len(), pool);
        assert!(l.books.dead.len() > dead && l.books.asks.contains_key(&rec.cut[0].1) && !l.books.contracts.contains_key(&rec.cut[0].1));
        assert!(l.clubs[1].contains(&o.a_gives[0]) && l.clubs[0].contains(&o.b_gives[0]) && l.clubs[0].contains(&rec.signed[0].1));
        // Every club is whole, legal and can play.
        for (c, club) in l.clubs.iter().enumerate() {
            assert_eq!(club.len(), 46);
            assert!(club.iter().all(|id| l.books.contracts.get(id).is_some_and(|k| k.pays(1))));
            assert!(l.books.payroll(c as TeamId, club, 1) <= l.money.cap);
            assert_eq!(l.active[c].len(), crate::lineup::ACTIVE);
            assert!(l.active[c].iter().all(|id| club.contains(id)));
            let (big, small) = (&l.lineups[c], &l.farm.lineups[c]);
            assert!(big.order.iter().chain(&big.rotation).all(|id| l.active[c].contains(id)));
            assert!(small.order.iter().chain(&small.rotation).all(|id| club.contains(id) && !l.active[c].contains(id)));
        }
        let mut all: Vec<PlayerId> = l.clubs.iter().flatten().chain(&l.free_agents).copied().collect();
        all.sort_unstable();
        assert_eq!(all, l.people.keys().copied().collect::<Vec<_>>());
        // A refused trade changes nothing; the window closes after the deadline.
        let d = l.digest();
        assert_eq!(l.trade(&Offer { a: 0, b: 0, a_gives: vec![], b_gives: vec![] }), Err(Reject::NotATrade));
        assert_eq!(l.digest(), d);
        assert_eq!(l.trade_cfg.deadline(185), 138);
        l.day = l.trade_cfg.deadline(l.schedule.days) + 1;
        assert_eq!(l.trade(&o), Err(Reject::OutsideWindow));
    }

    /// A league with made-up results at the end of its season: the champion is known, and
    /// nobody has made a trade since.
    pub(crate) fn finished_league(seed: u64) -> League {
        let mut l = League::with_fog(seed, 8, 14, crate::scout::FogConfig::off()).unwrap();
        let mut rng = crate::stream::rng(seed, bb_math::Purpose::TieBreak, 77, 0, 0);
        while !l.regular_season_over() {
            crate::signing::tests::made_up_day(&mut l, &mut rng);
        }
        assert!(!l.trade_window_open(), "the deadline is past");
        l.playoffs = Some(crate::season::Playoffs::default());
        assert!(!l.trade_window_open(), "the playoffs go on");
        l.playoffs.as_mut().unwrap().champion = l.playoff_field()[0].first().copied();
        l.day += 1;
        l
    }

    /// The first trade between clubs 0 and 1 that `fits` and that the league makes.
    fn made(
        l: &mut League,
        sizes: (usize, usize),
        fits: impl Fn(&League, &Offer) -> bool,
    ) -> Option<TradeRecord> {
        let (mine, theirs) = (l.clubs[0].clone(), l.clubs[1].clone());
        for i in 0..mine.len() + 1 - sizes.0 {
            for k in 0..theirs.len() + 1 - sizes.1 {
                let o = Offer {
                    a: 0,
                    b: 1,
                    a_gives: mine[i..i + sizes.0].to_vec(),
                    b_gives: theirs[k..k + sizes.1].to_vec(),
                };
                if fits(l, &o)
                    && let Ok(rec) = l.trade(&o)
                {
                    return Some(rec);
                }
            }
        }
        None
    }

    /// §7.4 item 2: the window opens again when the champion is known and closes with the
    /// owner's first choice of the winter. A man whose contract is over cannot be traded, no
    /// club cuts or signs a man to make a trade fit, and the year that is over stays with the
    /// club a man played for.
    #[test]
    fn clubs_trade_again_after_the_playoffs() {
        let mut l = finished_league(5);
        assert!(l.trade_window_open());
        let next = l.season + 1;
        let over = |l: &League, id: &PlayerId| {
            let c = &l.books.contracts[id];
            !c.unclocked() && c.last() < next
        };
        let gone = *l.clubs[0]
            .iter()
            .find(|id| over(&l, id))
            .expect("a contract that ends");
        let man = *l.clubs[1].iter().find(|id| !over(&l, id)).unwrap();
        let o = Offer {
            a: 0,
            b: 1,
            a_gives: vec![gone],
            b_gives: vec![man],
        };
        assert_eq!(l.trade(&o), Err(Reject::ContractOver));

        let before = l.clone();
        let rec = made(&mut l, (2, 1), |_, _| true).expect("a two-for-one trade");
        assert!(rec.cut.is_empty() && rec.signed.is_empty());
        assert!(l.made_after_season(&rec));
        assert_eq!((l.clubs[0].len(), l.clubs[1].len()), (45, 47));
        assert_eq!(
            (&l.free_agents, &l.books),
            (&before.free_agents, &before.books)
        );
        for t in 0..2 {
            assert!(l.books.payroll(t as TeamId, &l.clubs[t], next) <= l.money.cap);
            assert_eq!(l.active[t].len(), crate::lineup::ACTIVE);
            assert!(l.active[t].iter().all(|id| l.clubs[t].contains(id)));
        }
        let sorted = |mut c: Vec<PlayerId>| {
            c.sort_unstable();
            c
        };
        for (then, was) in l.clubs_in_season().into_iter().zip(&before.clubs) {
            assert_eq!(sorted(then), sorted(was.clone()));
        }
        assert_eq!(l.shares(), before.shares());

        let mut choosing = l.clone();
        choosing.offices.entry(3).or_default().winter.keep = Some(BTreeMap::new());
        assert!(!choosing.trade_window_open());

        l.offseason(&crate::offseason::OffConfig::default())
            .unwrap();
        assert!(l.trades.is_empty() && l.trade_window_open());
        for (club, ids) in [(0, &rec.offer.a_gives), (1, &rec.offer.b_gives)] {
            for id in ids.iter().filter(|id| l.people.contains_key(id)) {
                assert_eq!(
                    l.development[id].team,
                    Some(club),
                    "he grew at the club he played for"
                );
            }
        }
        let mut other = before;
        other
            .offseason(&crate::offseason::OffConfig::default())
            .unwrap();
        assert_eq!(
            l.awards, other.awards,
            "a trade in the winter moves no award"
        );
        assert!(l.clubs.iter().all(|c| c.len() == l.trade_cfg.contracts));
    }

    /// The computer clubs use the window after the season too, by the same rules.
    #[test]
    fn computer_clubs_trade_after_the_season() {
        let mut trades = 0;
        for seed in 1..=12 {
            let mut l = finished_league(seed);
            for rec in l.cpu_trades() {
                trades += 1;
                let o = &rec.offer;
                assert!(l.made_after_season(&rec) && rec.cut.is_empty() && rec.signed.is_empty());
                assert!(o.a_gives.iter().chain(&o.b_gives).all(|id| {
                    let c = &l.books.contracts[id];
                    c.unclocked() || c.last() > l.season
                }));
            }
            l.offseason(&crate::offseason::OffConfig::default())
                .unwrap();
            assert!(
                l.clubs.iter().all(|c| c.len() == l.trade_cfg.contracts),
                "seed {seed}"
            );
        }
        assert!(trades > 0, "no club traded after any of the seasons");
    }

    /// A league, before its first day, in which another club offers the owner of club 0 a trade.
    pub(crate) fn offered_league() -> League {
        (1..=40)
            .map(|seed| {
                let mut l = League::with_fog(seed, 12, 12, crate::scout::FogConfig::off()).unwrap();
                l.my_club = Some(0);
                l.offices.entry(0).or_default().manual_trades = true;
                l
            })
            .find(|l| {
                let mut l = l.clone();
                l.regular_morning();
                l.open_offer().is_some()
            })
            .expect("a league in which a club offers a trade")
    }

    /// §7.4 item 6: a good offer, at most one a week, only to an owner who makes his own
    /// trades and wants offers. He takes it or refuses it, and the same one does not come back.
    #[test]
    fn other_clubs_offer_the_owner_a_trade() {
        let l = offered_league();
        for change in [
            |l: &mut League| l.my_club = None,
            |l: &mut League| l.offices.get_mut(&0).unwrap().manual_trades = false,
            |l: &mut League| l.offices.get_mut(&0).unwrap().no_offers = true,
        ] {
            let mut quiet = l.clone();
            change(&mut quiet);
            quiet.regular_morning();
            assert!(quiet.offers.is_empty());
        }

        let mut asked = l.clone();
        asked.regular_morning();
        assert_eq!(asked.offers.len(), 1);
        assert_eq!(asked.clubs[0], l.clubs[0], "he decides");
        let mut lost = asked.clone();
        lost.offers.clear();
        assert_ne!(asked.digest(), lost.digest());
        let offer = asked.open_offer().unwrap().offer.clone();
        assert!(offer.b == 0 && offer.a != 0);
        assert!(!matches!(asked.advice(&offer), Verdict::No(_)));

        let mut yes = asked.clone();
        assert_eq!(yes.answer_offer(true), Some(Ok(())));
        assert!(offer.a_gives.iter().all(|id| yes.clubs[0].contains(id)));
        assert_eq!(yes.trades.len(), asked.trades.len() + 1);
        assert_eq!(yes.trades.last().unwrap().offer, offer);
        assert_eq!(yes.offers[0].answer, Answer::Yes);
        assert_eq!(yes.answer_offer(true), None, "it is answered");

        let mut no = asked.clone();
        assert_eq!(no.answer_offer(false), Some(Ok(())));
        assert_eq!((&no.clubs, &no.trades), (&asked.clubs, &asked.trades));
        assert!(no.open_offer().is_none());
        no.week_offer();
        assert!(
            no.offers[1..].iter().all(|x| x.offer != offer),
            "he refused it"
        );

        // It stands for a week, and only while the men are still there.
        let mut late = asked.clone();
        late.day += late.trade_cfg.week_days + 1;
        assert!(late.open_offer().is_none());
        let mut sold = asked;
        sold.clubs[offer.a as usize].retain(|id| !offer.a_gives.contains(id));
        assert!(sold.open_offer().is_none());
    }

    /// The greedy trader's players of the winter (§7.6 item 2): he keeps each man whose contract
    /// is worth its price to him, bids in each round for the best bargains that he can pay for,
    /// and lets his assistant make the last cuts.
    fn greedy_winter(l: &mut League, knows_truth: bool) {
        use crate::gm::Desk;
        use crate::offseason::{OffConfig, WinterStep};
        let cfg = OffConfig::default();
        let gm = Gm {
            personality: Personality::Balanced,
            mode: Mode::Balanced,
        };
        let model = ValueModel::first();
        let generator = GenConfig::default();
        loop {
            let (after, rep) = l.winter(0, &cfg).unwrap();
            let Some(a) = rep.awaiting else { break };
            let next = l.season + 1;
            let lens = Lens::new(
                &after.people,
                &after.clubs,
                after.exposure.clone(),
                after.seeds.stream(),
                after.fog,
                next,
            );
            let truth = Lens::truth(&after.people, next);
            let market = Market::new(&lens, after.clubs.len() as u16, &model, &l.money);
            let desk = Desk {
                market: &market,
                generator: &generator,
                model: &model,
                money: &l.money,
                cfg: &l.gm_cfg,
                season: next,
            };
            // What he gains with each man at his ask, over the best number of seasons.
            let mut bargains: Vec<(f64, PlayerId, u32, u8)> = a
                .asks
                .iter()
                .filter_map(|(id, ask, most)| {
                    let view = if knows_truth {
                        truth.view(0, *id)
                    } else {
                        lens.view(0, *id)
                    };
                    let yearly = gm.yearly(&view, &desk);
                    let gain = |y: u8| {
                        yearly
                            .iter()
                            .take(y as usize)
                            .map(|v| v - f64::from(*ask))
                            .sum::<f64>()
                    };
                    let years = (1..=(*most).min(yearly.len() as u8))
                        .max_by(|x, y| gain(*x).total_cmp(&gain(*y)))?;
                    (gain(years) > 0.0).then_some((gain(years), *id, *ask, years))
                })
                .collect();
            bargains.sort_by(|x, y| y.0.total_cmp(&x.0).then(x.1.cmp(&y.1)));
            bargains.truncate(12);
            // The rules refuse what he cannot pay for: he then asks for one man fewer.
            loop {
                let mut trial = l.clone();
                let plan = &mut trial.offices.entry(0).or_default().winter;
                match a.step {
                    WinterStep::Contracts => {
                        plan.keep = Some(bargains.iter().map(|b| (b.1, b.3)).collect())
                    }
                    WinterStep::FreeAgents(_) => plan
                        .offers
                        .push(bargains.iter().map(|b| (b.1, (b.2, b.3))).collect()),
                    WinterStep::Cuts => plan.cuts = Some(Default::default()),
                }
                let refused = trial.winter(0, &cfg).unwrap().1.refused;
                let Some(bad) = refused.iter().rfind(|(t, _)| *t == 0) else {
                    *l = trial;
                    break;
                };
                bargains.retain(|b| b.1 != bad.1);
            }
        }
        l.offseason(&cfg).unwrap();
    }

    /// One week of the greedy trader on the free-agent market: for each kind of player, the free
    /// agent he believes adds the most at his ask, for the man who is worth the least to him.
    fn greedy_signing(l: &mut League, knows_truth: bool) -> usize {
        let model = ValueModel::first();
        let mut signed = 0;
        for pitcher in [true, false] {
            let pick = {
                let (lens, truth) = (l.lens(), Lens::truth(&l.people, l.season));
                let value = |id: PlayerId| {
                    if knows_truth {
                        truth.view(0, id)
                    } else {
                        lens.view(0, id)
                    }
                    .value(&model)
                };
                let kind = |ids: &[PlayerId]| -> Vec<(f64, PlayerId)> {
                    let mut v: Vec<_> = ids
                        .iter()
                        .filter(|id| l.people[*id].player.role.is_pitcher() == pitcher)
                        .map(|id| (value(*id), *id))
                        .collect();
                    v.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
                    v
                };
                let (free, active) = (kind(&l.free_agents), kind(&l.active[0]));
                let farm: Vec<PlayerId> = l.clubs[0]
                    .iter()
                    .copied()
                    .filter(|id| !l.active[0].contains(id))
                    .collect();
                let cheapest = kind(&farm)
                    .into_iter()
                    .map(|x| x.1)
                    .min_by_key(|id| (l.books.contracts[id].dead_money(l.season), *id));
                free.first()
                    .zip(active.last())
                    .zip(cheapest)
                    .filter(|((f, a), _)| f.0 > a.0 + 0.5)
                    .map(|((f, _), cut)| (f.1, cut))
            };
            if let Some((id, cut)) = pick {
                signed += l.sign_free_agent(0, id, cut).is_ok() as usize;
            }
        }
        signed
    }

    /// The playing time that made-up days leave out, for a season's growth: the games of the big
    /// leagues' pitchers, and a full farm season of each farm club's own lineup and staff.
    fn made_up_work(l: &mut League) {
        for ((id, _), line) in &l.book.now[crate::statbook::Level::Big as usize].pit {
            l.stats.pit.entry(*id).or_default().g += line.g;
        }
        const GAMES: u32 = 60;
        for t in 0..l.clubs.len() {
            l.farm.records[t].w = GAMES;
            let line = l.farm.lineups[t].clone();
            for id in line.order {
                l.farm.stats.bat.entry(id).or_default().pa += 4 * GAMES;
            }
            let farm = l.clubs[t].iter().filter(|id| !l.active[t].contains(id));
            for id in farm.filter(|id| l.people[id].player.role.is_pitcher()) {
                l.farm.stats.pit.entry(*id).or_default().g += GAMES / 5;
            }
        }
    }

    /// The all-CPU league of §7.6 item 1 with made-up results, so that 50 seasons of full length
    /// take minutes: the best win rate of a club over ten seasons, the clubs' payrolls, and the
    /// true talent of the league. Run it on purpose; SEED, SEEDS, CLUBS, GAMES and SEASONS in the
    /// environment change it.
    #[test]
    #[ignore = "a measurement of an hour, not a check"]
    fn all_cpu_seasons() {
        let num = |k: &str, d: u64| {
            std::env::var(k)
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(d)
        };
        let (clubs, games, seasons) = (
            num("CLUBS", 30) as u16,
            num("GAMES", 162) as u16,
            num("SEASONS", 50) as usize,
        );
        let each = |seed: u64| {
            let mut l = League::new(seed, clubs, games).unwrap();
            let mut rng = crate::stream::rng(seed, bb_math::Purpose::TieBreak, 77, 0, 0);
            let model = ValueModel::first();
            let mut rates: Vec<Vec<f64>> = vec![Vec::new(); clubs as usize];
            for _ in 0..seasons {
                while !l.regular_season_over() {
                    l.regular_morning();
                    crate::signing::tests::made_up_day(&mut l, &mut rng);
                }
                let mut pay: Vec<f64> = l
                    .clubs
                    .iter()
                    .enumerate()
                    .map(|(t, c)| {
                        f64::from(l.books.payroll(t as TeamId, c, l.season))
                            / crate::money::MILLION as f64
                    })
                    .collect();
                pay.sort_by(f64::total_cmp);
                let champion = l.playoff_field()[0].first().copied();
                l.playoffs = Some(crate::season::Playoffs {
                    champion,
                    ..Default::default()
                });
                l.day += 1;
                l.cpu_trades();
                for (rate, r) in rates.iter_mut().zip(&l.records) {
                    rate.push(r.pct());
                }
                let n = rates[0].len();
                let over_ten =
                    |r: &Vec<f64>| r[n.saturating_sub(10)..].iter().sum::<f64>() / n.min(10) as f64;
                let best = rates.iter().map(over_ten).fold(0.0, f64::max);
                let legal = l.clubs.iter().enumerate().all(|(t, c)| {
                    c.len() <= l.trade_cfg.contracts + 6
                        && l.books.payroll(t as TeamId, c, l.season + 1) <= l.money.cap
                });
                let talent = |ids: &[PlayerId]| {
                    ids.iter().map(|id| l.people[id].value(&model)).sum::<f64>() / ids.len() as f64
                };
                let strong: Vec<f64> = l.active.iter().map(|a| talent(a)).collect();
                let mean = strong.iter().sum::<f64>() / strong.len() as f64;
                println!(
                    "seed {seed} season {n}: best club over ten seasons {best:.3}, best this season {:.3}, payroll {:.0} to {:.0} (median {:.0}), legal {legal}, talent {mean:.2}, trades {}",
                    rates.iter().map(|r| r[n - 1]).fold(0.0, f64::max),
                    pay[0],
                    pay[pay.len() - 1],
                    pay[pay.len() / 2],
                    l.trades.len()
                );
                made_up_work(&mut l);
                l.offseason(&crate::offseason::OffConfig::default())
                    .unwrap();
            }
        };
        std::thread::scope(|s| {
            for seed in num("SEED", 1)..num("SEED", 1) + num("SEEDS", 2) {
                s.spawn(move || each(seed));
            }
        });
    }

    /// The long greedy-trader test (§7.6 item 2), run by hand: club 0 takes every trade that he
    /// believes gains him worth, every offer, the best free agents and the best bargains of each
    /// winter, for `SEASONS` seasons. It prints each season's trades, their true surplus and his
    /// record. `cargo test --release -p bb_league --lib trade::tests::greedy_seasons -- --ignored
    /// --nocapture`. `SEEDS` leagues of `CLUBS` clubs and `GAMES` games; `REAL=1` plays the games
    /// (else made-up results); `GREEDY=0` lets the computer run club 0, for comparison;
    /// `TRUTH=1`: he knows the true skills; `FOG=0`.
    #[test]
    #[ignore]
    fn greedy_seasons() {
        let num = |k: &str, d: u64| {
            std::env::var(k)
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(d)
        };
        let (first, seeds, clubs, games) = (
            num("SEED", 1),
            num("SEEDS", 4),
            num("CLUBS", 12) as u16,
            num("GAMES", 36) as u16,
        );
        let (seasons, real, greedy, truth, fog) = (
            num("SEASONS", 10),
            num("REAL", 0) > 0,
            num("GREEDY", 1) > 0,
            num("TRUTH", 0) > 0,
            num("FOG", 1) > 0,
        );
        let each = |seed: u64| {
            let fog = if fog {
                crate::scout::FogConfig::default()
            } else {
                crate::scout::FogConfig::off()
            };
            let mut l = League::with_fog(seed, clubs, games, fog).unwrap();
            l.trade_cfg.owner_offer_care = num("CARE", 5) as f64 / 100.0;
            let mut rng = crate::stream::rng(seed, bb_math::Purpose::TieBreak, 77, 0, 0);
            let mil = 1.0 / crate::money::MILLION as f64;
            let (mut plus, mut over, mut won) = (0, 0, 0.0);
            for _ in 0..seasons {
                if greedy {
                    l.my_club = Some(0);
                    l.offices.entry(0).or_default().manual_trades = true;
                    l.offices.entry(0).or_default().auto_moves = true;
                }
                // Trades, true surplus: of the season, of the offers he took, after the season.
                let mut sum = [(0, 0.0); 3];
                let (mut signed, mut offers) = (0, 0);
                let market = |l: &mut League, sum: &mut (usize, f64)| {
                    let (n, surplus, _) = greedy_weeks(l, 1, truth);
                    *sum = (sum.0 + n, sum.1 + surplus);
                };
                let take = |l: &mut League, sum: &mut (usize, f64)| {
                    let Some(o) = l.open_offer().map(|x| x.offer.clone()) else {
                        return;
                    };
                    if num("OFFERS", 0) > 0 {
                        let f = l.true_floor();
                        println!(
                            "    day {}: he gets {:+.1}M for {:+.1}M (true worth)",
                            l.day,
                            f.plain(0, o.a_gives[0]) * mil,
                            f.plain(0, o.b_gives[0]) * mil
                        );
                    }
                    let center = TradeConfig {
                        buy_low: 0.0,
                        sell_high: 0.0,
                        ..l.trade_cfg
                    };
                    let gain = |f: &Floor| f.plain(0, o.a_gives[0]) - f.plain(0, o.b_gives[0]);
                    let real = gain(&l.true_floor());
                    let believed = if truth {
                        real
                    } else {
                        gain(&l.floor_of(l.lens(), &center))
                    };
                    if l.answer_offer(believed > 0.0) == Some(Ok(())) && believed > 0.0 {
                        *sum = (sum.0 + 1, sum.1 + real);
                    }
                };
                while !l.regular_season_over() {
                    if greedy && l.day.is_multiple_of(l.trade_cfg.week_days) {
                        if l.trade_window_open() {
                            market(&mut l, &mut sum[0]);
                        }
                        signed += greedy_signing(&mut l, truth);
                    }
                    if real {
                        l.play_day(4).unwrap();
                    } else {
                        l.regular_morning();
                        crate::signing::tests::made_up_day(&mut l, &mut rng);
                    }
                    if greedy {
                        offers += l.open_offer().is_some_and(|x| x.day + 1 == l.day) as usize;
                        take(&mut l, &mut sum[1]);
                    }
                }
                if real {
                    l.play_playoffs(4).unwrap();
                } else {
                    let champion = l.playoff_field()[0].first().copied();
                    l.playoffs = Some(crate::season::Playoffs {
                        champion,
                        ..Default::default()
                    });
                    l.day += 1;
                    l.cpu_trades();
                    l.week_offer();
                }
                if !real {
                    made_up_work(&mut l);
                }
                let r = l.records[0];
                if greedy {
                    take(&mut l, &mut sum[1]);
                    market(&mut l, &mut sum[2]);
                }
                let after = l.trades.iter().filter(|t| l.made_after_season(t)).count();
                let total: f64 = sum.iter().map(|s| s.1).sum();
                plus += (total > 0.0) as usize;
                over += (r.pct() > 0.540) as usize;
                won += r.pct();
                println!(
                    "seed {seed} season {}: record {:.3}, {} trades {:+.1}M, {offers} offers, {} taken {:+.1}M, {} after the season {:+.1}M, {signed} signings; league {} trades, {after} after the season",
                    l.season,
                    r.pct(),
                    sum[0].0,
                    sum[0].1 * mil,
                    sum[1].0,
                    sum[1].1 * mil,
                    sum[2].0,
                    sum[2].1 * mil,
                    l.trades.len()
                );
                if greedy {
                    greedy_winter(&mut l, truth);
                } else {
                    l.offseason(&crate::offseason::OffConfig::default())
                        .unwrap();
                }
            }
            println!(
                "seed {seed}: surplus over zero in {plus} of {seasons} seasons, over .540 in {over}, mean record {:.3}",
                won / seasons as f64
            );
        };
        std::thread::scope(|s| {
            for seed in first..first + seeds {
                s.spawn(move || each(seed));
            }
        });
    }

    /// Measurement, not a test: CPU trades and the greedy trader in a 30-club league before
    /// opening day, for the trade numbers in LEAN, HOLE and FLOOR (defaults: the config's).
    #[test]
    #[ignore]
    fn measure_trades() {
        let num = |k: &str, d: f64| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
        let d = TradeConfig::default();
        let (lean, hole, floor, weeks) = (num("LEAN", d.lean), num("HOLE", d.hole_bonus), num("FLOOR", d.plain_floor), num("WEEKS", 4.0) as usize);
        let (seed, clubs) = (num("SEED", 7.0) as u64, num("CLUBS", 30.0) as u16);
        let fog = if num("FOG", 1.0) > 0.0 { crate::scout::FogConfig::default() } else { crate::scout::FogConfig::off() };
        let make = || League::with_fog(seed, clubs, if clubs == 30 { 162 } else { 12 }, fog).unwrap();
        let set = |l: &mut League| {
            l.trade_cfg.lean = lean;
            l.trade_cfg.hole_bonus = hole;
            l.trade_cfg.plain_floor = floor;
            l.trade_cfg.buy_low = num("BUYLOW", d.buy_low);
            l.trade_cfg.sell_high = num("SELLHIGH", d.sell_high);
            l.trade_cfg.cpu_offer_care = num("OFFERCARE", d.cpu_offer_care);
            l.trade_cfg.cpu_answer_care = num("ANSWERCARE", d.cpu_answer_care);
            // Modes as the first winter would pick them (a new league starts all Balanced).
            if num("MODES", 1.0) > 0.0 {
                let model = ValueModel::first();
                let leagues: Vec<u8> = (0..clubs).map(|t| (t * 2 / clubs) as u8).collect();
                let modes = {
                    let lens = l.lens();
                    pick_modes(&lens, &l.clubs, &leagues, &Market::new(&lens, clubs, &model, &l.money), &model, &l.gm_cfg)
                };
                l.gms.iter_mut().zip(modes).for_each(|(g, m)| g.mode = m);
            }
        };
        let worths = |l: &League| -> Vec<f64> { let f = l.true_floor(); (0..clubs as usize).map(|t| f.plain_roster(t as TeamId, &f.clubs[t])).collect() };
        // CPU clubs with each other.
        let mut l = make();
        set(&mut l);
        let start = worths(&l);
        let (mut sides, mut last) = (Vec::new(), start.clone());
        let per_week: Vec<usize> = (0..weeks)
            .map(|_| {
                let made = l.cpu_trades();
                // A club makes at most one trade a week: its change this week is the trade's.
                let now = worths(&l);
                for r in &made {
                    for t in [r.offer.a as usize, r.offer.b as usize] {
                        sides.push((now[t] - last[t]) / 100.0);
                    }
                }
                last = now;
                let f = l.true_floor();
                for r in &made {
                    let show = |ids: &[PlayerId]| ids.iter().map(|id| format!("{:?} {} {:.0}", f.lens.player(*id).role, f.lens.player(*id).age(f.season), f.plain(0, *id))).collect::<Vec<_>>().join(", ");
                    println!("  {} gives [{}], {} gives [{}], cut {}, signed {}", r.offer.a, show(&r.offer.a_gives), r.offer.b, show(&r.offer.b_gives), r.cut.len(), r.signed.len());
                }
                made.len()
            })
            .collect();
        let end = worths(&l);
        let gain: f64 = end.iter().zip(&start).map(|(e, s)| e - s).sum::<f64>() / 100.0;
        let losers = end.iter().zip(&start).filter(|(e, s)| e < s).count();
        sides.sort_by(|a, b| a.total_cmp(b));
        if !sides.is_empty() {
            println!("  trade sides (true roster worth, $M): {} gained, {} lost; worst {:+.1}, median {:+.1}, best {:+.1}; lost more than 1M: {}", sides.iter().filter(|x| **x >= 0.0).count(), sides.iter().filter(|x| **x < 0.0).count(), sides[0], sides[sides.len() / 2], sides[sides.len() - 1], sides.iter().filter(|x| **x < -1.0).count());
        }
        println!("seed {seed} clubs {clubs} fog {} buy_low {} sell_high {} lean {lean} hole {hole} floor {floor}, {weeks} weeks: CPU trades a week {per_week:?}, all clubs' true roster worth {gain:+.1}M, {losers} clubs lower", l.fog.on, l.trade_cfg.buy_low, l.trade_cfg.sell_high);
        // The greedy trader: with the truth, and with his own club's scouting.
        for knows_truth in [true, false].into_iter().filter(|_| num("GREEDY", 1.0) > 0.0) {
            let mut l = make();
            set(&mut l);
            let start = worths(&l);
            let (trades, surplus, moved) = greedy_weeks(&mut l, weeks, knows_truth);
            let end = worths(&l);
            let others: f64 = end[1..].iter().zip(&start[1..]).map(|(e, s)| e - s).sum::<f64>() / 100.0;
            let lower = end[1..].iter().zip(&start[1..]).filter(|(e, s)| e < s).count();
            println!("  greedy trader ({}): {trades} trades, got {:.1}M of worth, surplus {:+.2}M, his roster {:+.1}M (from {:.1}M), the other 29 clubs {others:+.1}M, {lower} of them lower", if knows_truth { "knows the truth" } else { "his own scouting" }, moved / 100.0, surplus / 100.0, (end[0] - start[0]) / 100.0, start[0] / 100.0);
        }
    }

    #[test]
    fn a_bad_contract_and_a_player_with_no_place_are_refused_for_their_reasons() {
        let mut w = world(8, 30);
        w.gms.iter_mut().for_each(|g| *g = Gm { personality: Personality::Balanced, mode: Mode::Balanced });
        let (a, b) = (0 as TeamId, 1 as TeamId);
        // Club a's weakest veteran who is paid less than that gets a long contract at $8M.
        let much = 8 * crate::money::MILLION;
        let weak = {
            let f = w.floor();
            let fits = |id: &&PlayerId| {
                let c = &w.books.contracts[*id];
                !c.rookie && c.salary < much && w.people[*id].player.age(1) < 28
            };
            *w.clubs[a as usize]
                .iter()
                .filter(fits)
                .min_by(|x, y| f.worth(a, **x).total_cmp(&f.worth(a, **y)))
                .unwrap()
        };
        let old = w.books.contracts[&weak];
        w.books.contracts.insert(weak, crate::money::Contract::new(much, 1, 4));
        // Keep club a legal: take the raise off its best-paid player.
        let top = *w.clubs[a as usize].iter().max_by_key(|id| w.books.contracts[*id].salary).unwrap();
        w.books.contracts.get_mut(&top).unwrap().salary -= much - old.salary;
        let f = w.floor();
        assert!(f.worth(b, weak) < 0.0 && f.plain(b, weak) < 0.0);
        // Club b will not take him for its cheapest player of his kind.
        let pitcher = w.people[&weak].player.role.is_pitcher();
        let cheap = *w.clubs[b as usize].iter().filter(|id| w.people[*id].player.role.is_pitcher() == pitcher).min_by(|x, y| f.worth(b, **x).total_cmp(&f.worth(b, **y))).unwrap();
        let t = Offer { a, b, a_gives: vec![weak], b_gives: vec![cheap] };
        if f.legal(&t).is_ok() {
            assert_eq!(f.answer(b, &t), Verdict::No(Reject::BadContract));
        }
        // Club a would take a lesser bad contract to be rid of him: the margin on a negative.
        let s = f.side(a, &[weak], &[]);
        assert!(s.give < 0.0 && s.own < 0.0 && s.needs >= s.own && s.needs < 0.0, "{s:?}");
    }

    /// Every club's active 26 and both lineups are made of the club's own players.
    fn assert_levels_whole(l: &League) {
        for (c, club) in l.clubs.iter().enumerate() {
            assert!(l.active[c].iter().all(|id| club.contains(id)), "club {c}: an active player is not on the club");
            for lineup in [&l.lineups[c], &l.farm.lineups[c]] {
                assert!(lineup.order.iter().chain(&lineup.rotation).all(|id| club.contains(id)), "club {c}: a lineup names a player the club does not have");
            }
        }
    }

    /// A player the club must cut to stay at 46 comes in with the trade but never goes to
    /// the active roster or a lineup (review finding 1).
    #[test]
    fn a_player_cut_at_once_is_not_put_in_the_lineup() {
        let mut l = League::new(3, 4, 12).unwrap();
        let cheap_pitchers = |t: usize, n: usize| {
            let mut v: Vec<PlayerId> = l.clubs[t]
                .iter()
                .copied()
                .filter(|id| l.people[id].player.role.is_pitcher())
                .collect();
            v.sort_by_key(|id| (l.books.contracts[id].salary, *id));
            v.truncate(n);
            v
        };
        let o = Offer {
            a: 1,
            b: 0,
            a_gives: cheap_pitchers(1, 2),
            b_gives: cheap_pitchers(0, 1),
        };
        let rec = l.trade(&o).expect("a legal two-for-one trade");
        let cut = rec
            .cut
            .iter()
            .find(|(t, _)| *t == 0)
            .map(|&(_, id)| id)
            .expect("club 0 cuts a player");
        assert!(!l.clubs[0].contains(&cut) && !l.active[0].contains(&cut));
        assert_levels_whole(&l);
    }

    /// A player sent down stays down ten league days, also after a trade rebuilds the club's
    /// active roster (review finding 5).
    #[test]
    fn a_trade_keeps_the_ten_day_recall_rule() {
        let mut l = League::new(3, 4, 12).unwrap();
        let farm_p = l
            .farm_players(0)
            .into_iter()
            .find(|id| l.people[id].player.role.is_pitcher())
            .unwrap();
        let active_p = *l.active[0]
            .iter()
            .find(|id| l.people[id].player.role.is_pitcher())
            .unwrap();
        l.swap_levels(0, farm_p, active_p).unwrap();
        assert_eq!(l.return_day.get(&active_p), Some(&11));
        let other_a = l.clubs[0]
            .iter()
            .copied()
            .filter(|id| l.people[id].player.role.is_pitcher() && *id != active_p && *id != farm_p)
            .min_by_key(|id| (l.books.contracts[id].salary, *id))
            .unwrap();
        let target_b = l.clubs[2]
            .iter()
            .copied()
            .filter(|id| l.people[id].player.role.is_pitcher())
            .min_by_key(|id| (l.books.contracts[id].salary, *id))
            .unwrap();
        let o = Offer {
            a: 0,
            b: 2,
            a_gives: vec![other_a, farm_p],
            b_gives: vec![target_b],
        };
        l.trade(&o).expect("a legal two-for-one trade");
        assert_levels_whole(&l);
        assert!(
            !l.active[0].contains(&active_p),
            "sent-down player was put back on the active roster on day 0"
        );
        assert_eq!(l.return_day.get(&active_p), Some(&11));
        // A traded player keeps his days too.
        let mut l = League::new(3, 4, 12).unwrap();
        let farm_p = l
            .farm_players(0)
            .into_iter()
            .find(|id| l.people[id].player.role.is_pitcher())
            .unwrap();
        let active_p = *l.active[0]
            .iter()
            .find(|id| l.people[id].player.role.is_pitcher())
            .unwrap();
        l.swap_levels(0, farm_p, active_p).unwrap();
        let target_b = l.clubs[2]
            .iter()
            .copied()
            .filter(|id| l.people[id].player.role.is_pitcher())
            .min_by_key(|id| (l.books.contracts[id].salary, *id))
            .unwrap();
        let o = Offer {
            a: 0,
            b: 2,
            a_gives: vec![active_p],
            b_gives: vec![target_b],
        };
        l.trade(&o).expect("a legal one-for-one trade");
        assert!(!l.active[2].contains(&active_p));
        assert_eq!(l.return_day.get(&active_p), Some(&11));
    }
}
