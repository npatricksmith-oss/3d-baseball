//! Trades (league-spec §7.4, §7.5; build step B6): players and picks of the next draft
//! ([`crate::picks`]), up to three a side.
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
use crate::picks::{DraftSheet, MOST_PICKS, Pick, Worth};
use crate::player::{PlayerId, TeamId};
use crate::role::{CLUB_SHAPE, ROLE_COUNT, Role};
use crate::scout::Lens;
use crate::season::League;
use crate::value::ValueModel;
use std::cell::{OnceCell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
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
    pub max_items: usize,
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
    /// How far a club can end from the place in the draft order that is to be expected of it
    /// before the season, as a share of the clubs, each way [E].
    pub pick_reach: f64,
    /// The least `buy_low` of a club that pays with a pick. **Build rule [C].** The man that a
    /// club wants for a pick is the one, of all the men of the other clubs, whom its scouts
    /// overrate the most. In a trade of two men each side makes that mistake, and it evens out.
    pub pick_care: f64,
    /// A club that gives a pick counts it as the best prospect who can still be left at that turn
    /// ([`crate::picks`]). **Build rule [C]:** two CPU clubs do not, because neither looks for
    /// cheap picks. Every trade with a person's club does.
    pub pick_ask: bool,
    /// The least that the player offered to Nathan is worth by his own scouts' reports, in
    /// units of $10,000 [E]. Without it nearly every offer is one spare player for another.
    pub owner_offer_worth: f64,
}

impl Default for TradeConfig {
    fn default() -> Self {
        Self {
            max_items: 3,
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
            pick_reach: 0.35,
            pick_care: 0.15,
            pick_ask: true,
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
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Offer {
    pub a: TeamId,
    pub b: TeamId,
    /// Club `a`'s players who go to `b`, and `b`'s who go to `a`.
    pub a_gives: Vec<PlayerId>,
    pub b_gives: Vec<PlayerId>,
    /// The picks of the next draft that go with them.
    pub a_picks: Vec<Pick>,
    pub b_picks: Vec<Pick>,
}

/// One thing that a club can trade.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    Player(PlayerId),
    Pick(Pick),
}

/// One side of an offer as club `t` sees it: what it sends and what it gets.
struct Terms<'o> {
    out: &'o [PlayerId],
    inc: &'o [PlayerId],
    out_picks: &'o [Pick],
    inc_picks: &'o [Pick],
}

impl Offer {
    /// The offer with one more thing from club `from`.
    pub fn with(&self, from: TeamId, item: Item) -> Offer {
        let mut o = self.clone();
        match (item, from == o.a) {
            (Item::Player(id), true) => o.a_gives.push(id),
            (Item::Player(id), false) => o.b_gives.push(id),
            (Item::Pick(p), true) => o.a_picks.push(p),
            (Item::Pick(p), false) => o.b_picks.push(p),
        }
        o
    }

    fn terms(&self, t: TeamId) -> Terms<'_> {
        let (a, b) = (
            (&self.a_gives[..], &self.a_picks[..]),
            (&self.b_gives[..], &self.b_picks[..]),
        );
        let (mine, theirs) = if t == self.a { (a, b) } else { (b, a) };
        Terms {
            out: mine.0,
            inc: theirs.0,
            out_picks: mine.1,
            inc_picks: theirs.1,
        }
    }

    fn encode(&self, e: &mut crate::player::Enc) {
        e.u16(self.a);
        e.u16(self.b);
        for list in [&self.a_gives, &self.b_gives] {
            e.u8(list.len() as u8);
            list.iter().for_each(|id| e.u32(*id));
        }
        // A trade of players only has the digest it had before clubs could trade picks.
        if !self.a_picks.is_empty() || !self.b_picks.is_empty() {
            e.str("picks");
            for list in [&self.a_picks, &self.b_picks] {
                e.u8(list.len() as u8);
                list.iter().for_each(|p| {
                    e.u8(p.round);
                    e.u16(p.club);
                });
            }
        }
    }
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

/// Each club's roster as it is, and without one of its players.
type Rests = BTreeMap<(TeamId, Option<PlayerId>), Rc<Rest>>;

/// Each player as each club prices him.
type Prices = BTreeMap<(TeamId, PlayerId), Rc<Seen>>;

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
    pub cfg: TradeConfig,
    /// The market of this moment (ranks and asks on the public view).
    pub market: Market,
    model: ValueModel,
    generator: GenConfig,
    /// Each rostered player's club.
    home: BTreeMap<PlayerId, TeamId>,
    seen: RefCell<Prices>,
    /// The prices that [`Floor::careful`] starts with.
    paid: RefCell<Prices>,
    /// Each club's roster as it is, and without one of its players ([`Floor::rest`]).
    rests: RefCell<Rests>,
    /// The present-season price of the last regular of each role in the league (each
    /// priced by his own club): a club with fewer players at that price than regulars has
    /// a glaring hole there.
    starter_level: [f64; ROLE_COUNT],
    /// The next draft. None: no picks are traded on this floor.
    draft: Option<DraftSheet>,
    /// Each club's place in the draft order that is to be expected, from 0 ([`Floor::places`]).
    places: OnceCell<Vec<f64>>,
    /// How likely each club is to get each turn of a round.
    place_odds: OnceCell<Vec<Vec<f64>>>,
    /// The same floor for a club that pays with a pick ([`TradeConfig::pick_care`]).
    paying: OnceCell<Box<Floor<'a>>>,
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

/// One club's roster without the players it gives, ready to take others ([`Floor::rest`]).
struct Rest {
    /// The players left.
    count: usize,
    /// What the roster is worth to the club ([`Floor::roster`]).
    value: f64,
    cost: f64,
    /// Each player's role and talent: role by role, the best first.
    talents: Vec<(usize, f64)>,
    /// The regulars it lacks at each role (§7.5 item 3).
    holes: [usize; ROLE_COUNT],
}

/// The prices of a floor that stay right after a trade: the public market, and what each club
/// pays for each player ([`Floor::keep`]).
struct Kept {
    market: Market,
    seen: Prices,
    /// The prices of a club that pays with a pick.
    paying: Prices,
}

impl Kept {
    /// Forget the players that a trade moved, cut or signed. No other price changes with it: a
    /// price comes from the club's scouting of him, his own club, his contract and the public
    /// market, which does not know who plays where.
    fn forget(&mut self, rec: &TradeRecord) {
        let o = &rec.offer;
        let own = rec.cut.iter().chain(&rec.signed).map(|x| x.1);
        let moved: BTreeSet<PlayerId> = o
            .a_gives
            .iter()
            .chain(&o.b_gives)
            .copied()
            .chain(own)
            .collect();
        self.seen.retain(|(_, id), _| !moved.contains(id));
        self.paying.retain(|(_, id), _| !moved.contains(id));
    }
}

impl<'a> Floor<'a> {
    #[allow(clippy::too_many_arguments)]
    pub fn new(lens: Lens<'a>, clubs: &'a [Vec<PlayerId>], books: &'a Books, gms: &'a [Gm], season: i32, left: f64, model: &ValueModel, generator: &GenConfig, money: &'a MoneyConfig, gm_cfg: &'a GmConfig, cfg: &'a TradeConfig) -> Self {
        let market = Market::new(&lens, clubs.len() as u16, model, money);
        let kept = Kept {
            market,
            seen: BTreeMap::new(),
            paying: BTreeMap::new(),
        };
        Self::with_prices(
            lens, clubs, books, gms, season, left, model, generator, money, gm_cfg, cfg, false,
            kept,
        )
    }

    /// [`Floor::new`] with the prices of a floor of the same moment, or of the moment before a
    /// trade ([`Kept::forget`]).
    #[allow(clippy::too_many_arguments)]
    fn with_prices(
        lens: Lens<'a>,
        clubs: &'a [Vec<PlayerId>],
        books: &'a Books,
        gms: &'a [Gm],
        season: i32,
        left: f64,
        model: &ValueModel,
        generator: &GenConfig,
        money: &'a MoneyConfig,
        gm_cfg: &'a GmConfig,
        cfg: &'a TradeConfig,
        winter: bool,
        kept: Kept,
    ) -> Self {
        let home = clubs
            .iter()
            .enumerate()
            .flat_map(|(t, c)| c.iter().map(move |id| (*id, t as TeamId)))
            .collect();
        let f = Floor {
            lens,
            clubs,
            books,
            gms,
            season,
            left,
            winter,
            money,
            gm_cfg,
            cfg: *cfg,
            market: kept.market,
            model: model.clone(),
            generator: generator.clone(),
            home,
            seen: RefCell::new(kept.seen),
            paid: RefCell::new(kept.paying),
            rests: RefCell::default(),
            starter_level: [0.0; ROLE_COUNT],
            draft: None,
            places: OnceCell::new(),
            place_odds: OnceCell::new(),
            paying: OnceCell::new(),
        };
        f.leveled()
    }

    /// The floor's prices, for the floor after a trade.
    fn keep(self) -> Kept {
        let paying = self.paying.into_inner();
        Kept {
            market: self.market,
            seen: self.seen.into_inner(),
            paying: paying.map_or_else(|| self.paid.into_inner(), |f| f.seen.into_inner()),
        }
    }

    /// The same floor with the picks of the next draft on it.
    pub fn with_draft(mut self, draft: DraftSheet) -> Self {
        self.draft = Some(draft);
        self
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

    /// The floor on which club `t` looks at an offer, when that is not this one: a club that pays
    /// with a pick is more careful about the men it gets.
    fn careful(&self, t: TeamId, o: &Offer) -> Option<&Floor<'a>> {
        let care = self.cfg.pick_care;
        if o.terms(t).out_picks.is_empty() || self.cfg.buy_low >= care {
            return None;
        }
        Some(self.paying.get_or_init(|| {
            Box::new(Floor {
                lens: self.lens.clone(),
                cfg: TradeConfig {
                    buy_low: care,
                    ..self.cfg
                },
                market: self.market.clone(),
                model: self.model.clone(),
                generator: self.generator.clone(),
                home: self.home.clone(),
                seen: RefCell::new(self.paid.take()),
                paid: RefCell::default(),
                rests: RefCell::default(),
                draft: self.draft.clone(),
                places: self.places.clone(),
                place_odds: self.place_odds.clone(),
                paying: OnceCell::new(),
                ..*self
            })
        }))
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

    /// Each club's place in the draft order. During the season it comes from its roster's
    /// strength and its record, as its plan does ([`crate::gm::places`]).
    fn places(&self, draft: &DraftSheet) -> &Vec<f64> {
        self.places.get_or_init(|| match &draft.order {
            Some(order) => (0..self.clubs.len() as TeamId)
                .map(|t| order.iter().position(|x| *x == t).unwrap_or(0) as f64)
                .collect(),
            None => {
                let strength =
                    crate::gm::strengths(&self.lens, self.clubs, &self.market, &self.model);
                crate::gm::places(&strength, &draft.pct, 1.0 - self.left)
            }
        })
    }

    /// How likely each club is to get each turn of a round ([`crate::gm::place_odds`]). When
    /// the season is over, the order is known.
    fn place_odds(&self, draft: &DraftSheet) -> &Vec<Vec<f64>> {
        self.place_odds.get_or_init(|| {
            let reach = if draft.order.is_some() {
                0.0
            } else {
                self.cfg.pick_reach * self.clubs.len() as f64 * self.left
            };
            crate::gm::place_odds(&crate::gm::final_orders(self.places(draft), reach))
        })
    }

    /// What a prospect with these grades is worth over his rookie deal.
    fn prospect(
        &self,
        p: &crate::player::Player,
        grades: &[f64; crate::attr::ATTR_COUNT],
    ) -> Worth {
        let (market, generator) = (&self.market, &self.generator);
        let (first, rest, _) =
            crate::offseason::prospect_worth(p, grades, market, self.money, generator, &self.model);
        (first, rest)
    }

    /// A pick as club `t` prices it: its talent on the scale of [`Floor::asset`]. A drafted
    /// player costs the least salary, so it has no cost. The club reads the prospects with its
    /// care for players (§7.5 item 4).
    fn pick_talent(&self, t: TeamId, pick: Pick, tilt: f64) -> f64 {
        let Some(draft) = &self.draft else { return 0.0 };
        let gives = draft.holder(pick) == t;
        let shift = if gives {
            self.cfg.sell_high
        } else {
            -self.cfg.buy_low
        };
        let turns = draft.turns(t, shift, gives && self.cfg.pick_ask, |p, grades| {
            self.prospect(p, grades)
        });
        let start = pick.round as usize * self.clubs.len();
        let odds = &self.place_odds(draft)[pick.club as usize];
        let (mut first, mut rest) = (0.0, 0.0);
        for (place, odds) in odds.iter().enumerate().filter(|x| *x.1 > 0.0) {
            // (A class that is too small has nobody left for the last turns.)
            let turn = turns.get(start + place).copied().unwrap_or_default();
            first += odds * turn.0;
            rest += odds * turn.1;
        }
        // After the season his first season is the one that a club that wants to win now looks at.
        let now = if self.winter { 1.0 + tilt } else { 1.0 - tilt };
        now * first + (1.0 - tilt) * rest
    }

    /// What a pick is worth to club `t`, with its plan for now or for later.
    pub fn pick_worth(&self, t: TeamId, pick: Pick) -> f64 {
        let gm = self.gms.get(t as usize);
        let tilt = gm.map_or(0.0, |gm| {
            self.cfg.lean * (2.0 * gm.now_weight(self.gm_cfg) - 1.0)
        });
        self.pick_talent(t, pick, tilt)
    }

    /// The same with every season counted alike (see [`Floor::plain`]).
    pub fn plain_pick(&self, t: TeamId, pick: Pick) -> f64 {
        self.pick_talent(t, pick, 0.0)
    }

    /// What an item is worth to club `t` with no roster around it.
    pub fn item_worth(&self, t: TeamId, item: Item) -> f64 {
        match item {
            Item::Player(id) => self.worth(t, id),
            Item::Pick(p) => self.pick_worth(t, p),
        }
    }

    /// The turn in its round, from 1, that a pick is to be expected at. After the season it is
    /// the turn it has.
    pub fn turn(&self, pick: Pick) -> Option<usize> {
        let places = self.places(self.draft.as_ref()?);
        Some(places.get(pick.club as usize)?.round() as usize + 1)
    }

    /// The picks that club `t` holds.
    pub fn picks(&self, t: TeamId) -> Vec<Pick> {
        self.draft
            .as_ref()
            .map_or(Vec::new(), |d| d.held(t, self.clubs.len()))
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
        let (cost, talents) = self.talents(ids, asset);
        self.talents_worth(cost, talents)
    }

    /// The cost of a roster, and its talent role by role, the best first.
    fn talents(
        &self,
        ids: &[PlayerId],
        asset: &dyn Fn(PlayerId) -> (f64, f64),
    ) -> (f64, Vec<(usize, f64)>) {
        let mut cost = 0.0;
        let mut talents: Vec<(usize, f64)> = ids
            .iter()
            .map(|id| {
                let (talent, c) = asset(*id);
                cost += c;
                (self.role(*id).index(), talent)
            })
            .collect();
        talents.sort_by(by_role);
        (cost, talents)
    }

    fn talents_worth(&self, cost: f64, talents: impl IntoIterator<Item = (usize, f64)>) -> f64 {
        let mut total = -cost;
        let (mut role, mut i) = (ROLE_COUNT, 0);
        for (r, talent) in talents {
            i = if r == role { i + 1 } else { 0 };
            role = r;
            if i < STARTERS[role] {
                total += talent;
            } else if i < CLUB_SHAPE[role] as usize {
                total += self.cfg.depth_weight * talent;
            }
        }
        total
    }

    /// Club `t`'s roster without `out`. A club weighs the same player against many others, so
    /// the roster without him is worked out once and kept.
    fn rest(&self, t: TeamId, out: &[PlayerId]) -> Rc<Rest> {
        let key = match out {
            [] => Some((t, None)),
            [id] => Some((t, Some(*id))),
            _ => None,
        };
        if let Some(rest) = key.and_then(|k| self.rests.borrow().get(&k).cloned()) {
            return rest;
        }
        let ids = self.after(t, out, &[]);
        let (cost, talents) = self.talents(&ids, &|id| self.asset(t, id));
        let mut holes = REGULARS;
        for id in &ids {
            let r = self.role(*id).index();
            if self.price(t, *id) >= self.starter_level[r] {
                holes[r] = holes[r].saturating_sub(1);
            }
        }
        let rest = Rc::new(Rest {
            count: ids.len(),
            value: self.talents_worth(cost, talents.iter().copied()),
            cost,
            talents,
            holes,
        });
        if let Some(k) = key {
            self.rests.borrow_mut().insert(k, rest.clone());
        }
        rest
    }

    /// The present-season price of a player to club `t`.
    fn price(&self, t: TeamId, id: PlayerId) -> f64 {
        self.seen(t, id).line.as_ref().map_or(0.0, |l| l.yearly[0])
    }

    /// [`Settled::value`] of club `t` when it takes `inc` on what it has left.
    fn value_with(&self, t: TeamId, rest: &Rest, out: &[PlayerId], inc: &[PlayerId]) -> f64 {
        if rest.count + inc.len() > self.cfg.contracts && !self.winter {
            return self.settle(t, out, inc).value;
        }
        let (mut cost, mut talents) = (rest.cost, rest.talents.clone());
        for id in inc {
            let (talent, c) = self.asset(t, *id);
            cost += c;
            let x = (self.role(*id).index(), talent);
            let at = talents.partition_point(|y| by_role(y, &x).is_lt());
            talents.insert(at, x);
        }
        self.talents_worth(cost, talents)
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
        // Each man's price is read once: a club weighs the cut of every man it has.
        let mut costs: Vec<f64> = roster.iter().map(|id| self.asset(t, *id).1).collect();
        let (_, mut talents) = self.talents(&roster, &|id| self.asset(t, id));
        let worth = |costs: &[f64], talents: &[(usize, f64)], less: Option<(usize, usize)>| {
            let (man, talent) = less.unzip();
            let kept = |n: usize, gone: Option<usize>| (0..n).filter(move |k| Some(*k) != gone);
            let cost = kept(costs.len(), man).fold(0.0, |sum, k| sum + costs[k]);
            self.talents_worth(cost, kept(talents.len(), talent).map(|k| talents[k]))
        };
        while roster.len() > self.cfg.contracts && !self.winter {
            let with = worth(&costs, &talents, None);
            let (pitchers, hitters) = self.kinds(&roster);
            // The best cut: the club's worth after it, the man, his places in the two lists.
            let mut best: Option<(f64, PlayerId, (usize, usize))> = None;
            for (k, id) in roster.iter().enumerate() {
                let role = self.role(*id);
                if (if role.is_pitcher() { pitchers } else { hitters }) <= self.cfg.min_kind {
                    continue;
                }
                let x = (role.index(), self.asset(t, *id).0);
                let less = (k, talents.partition_point(|y| by_role(y, &x).is_lt()));
                let value = worth(&costs, &talents, Some(less)) - 0.5 * costs[k];
                if best.is_none_or(|(b, at, _)| value > b || (value == b && *id > at)) {
                    best = Some((value, *id, less));
                }
            }
            let Some((value, id, (man, talent))) = best else {
                break;
            };
            if !inc.contains(&id) {
                windfall += (value - with).max(0.0);
            }
            dead += 0.5 * costs[man];
            roster.remove(man);
            costs.remove(man);
            talents.remove(talent);
            cut.push(id);
        }
        let value = worth(&costs, &talents, None) - dead - windfall;
        Settled { roster, cut, value }
    }

    /// What the trade is to club `t`, which sends `out` and takes `inc`.
    pub fn side(&self, t: TeamId, out: &[PlayerId], inc: &[PlayerId]) -> Side {
        let rest = self.rest(t, out);
        let after = self.value_with(t, &rest, out, inc);
        let own: f64 = out.iter().map(|id| self.worth(t, *id)).sum();
        let give = self.rest(t, &[]).value - rest.value;
        // §7.5 item 3: a player who fills a glaring hole is worth more. The club has a hole
        // at a role when, with `out` gone, it has fewer players of a starter's price there
        // than starters; a player of that price fills it.
        let mut holes = rest.holes;
        let mut bonus = 0.0;
        for id in inc {
            let r = self.role(*id).index();
            if holes[r] > 0 && self.price(t, *id) >= self.starter_level[r] {
                holes[r] -= 1;
                bonus += self.cfg.hole_bonus * self.worth(t, *id).max(0.0);
            }
        }
        self.sum(give, after - rest.value + bonus, own)
    }

    fn sum(&self, give: f64, get: f64, own: f64) -> Side {
        let more = |x: f64| x + self.cfg.margin * x.abs();
        Side {
            give,
            get,
            own,
            needs: more(give).max(more(own)),
        }
    }

    /// What a whole offer, with its picks, is to club `t`. A pick takes no place on the roster
    /// before the draft, so it counts at its own worth.
    pub fn deal(&self, t: TeamId, o: &Offer) -> Side {
        if let Some(careful) = self.careful(t, o) {
            return careful.deal(t, o);
        }
        let x = o.terms(t);
        let s = self.side(t, x.out, x.inc);
        let picks = |list: &[Pick]| list.iter().map(|p| self.pick_worth(t, *p)).sum::<f64>();
        let (out, inc) = (picks(x.out_picks), picks(x.inc_picks));
        self.sum(s.give + out, s.get + inc, s.own + out)
    }

    /// The rules a trade must keep (§7.4 item 1, §3.1): the players are the clubs' own, at
    /// most three a side, and afterward each club has at most 46 contracts, can still reach
    /// the role shape, and is under the cap now and in every later season of the contracts
    /// it takes (with its free places filled at the least salary, as for any signing).
    pub fn legal(&self, o: &Offer) -> Result<(), Reject> {
        let n = self.clubs.len() as TeamId;
        let sizes = [
            o.a_gives.len() + o.a_picks.len(),
            o.b_gives.len() + o.b_picks.len(),
        ];
        if o.a == o.b
            || o.a >= n
            || o.b >= n
            || sizes.iter().any(|k| *k > self.cfg.max_items)
            || sizes == [0, 0]
        {
            return Err(Reject::NotATrade);
        }
        let own = |t: TeamId, ids: &[PlayerId]| ids.iter().enumerate().all(|(i, id)| self.clubs[t as usize].contains(id) && !ids[..i].contains(id));
        if !own(o.a, &o.a_gives) || !own(o.b, &o.b_gives) {
            return Err(Reject::NotATrade);
        }
        let held = |t: TeamId, picks: &[Pick]| {
            picks.iter().enumerate().all(|(i, p)| {
                !picks[..i].contains(p)
                    && self
                        .draft
                        .as_ref()
                        .is_some_and(|d| p.club < n && p.round < d.rounds && d.holder(*p) == t)
            })
        };
        if !held(o.a, &o.a_picks) || !held(o.b, &o.b_picks) {
            return Err(Reject::NotATrade);
        }
        if self.winter && o.a_gives.iter().chain(&o.b_gives).any(|id| self.over(*id)) {
            return Err(Reject::ContractOver);
        }
        for t in [o.a, o.b] {
            let x = o.terms(t);
            self.club_ok(t, &self.settle(t, x.out, x.inc), &x, self.money)?;
        }
        Ok(())
    }

    /// One club's roster after a trade: places, shape and cap (under `money`'s cap). The
    /// dead money of its cuts counts.
    fn club_ok(
        &self,
        t: TeamId,
        after: &Settled,
        x: &Terms,
        money: &MoneyConfig,
    ) -> Result<(), Reject> {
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
        let mut last = x
            .inc
            .iter()
            .chain(&after.cut)
            .filter_map(|id| self.books.contracts.get(id))
            .map(|c| c.last())
            .max()
            .unwrap_or(self.season)
            .max(self.season);
        // Each drafted player needs a place and the least salary in the next season.
        let picks = self.picks(t).len() + x.inc_picks.len() - x.out_picks.len();
        if !x.inc_picks.is_empty() {
            if picks > MOST_PICKS {
                return Err(Reject::NoRosterSpot);
            }
            last = last.max(self.season + 1);
        }
        let draft_places = self.money.draft_places(picks);
        for season in self.first_season()..=last {
            let (held, _) = self.books.live(club, season);
            let places = if season == self.season {
                self.money.contracts
            } else if season == self.season + 1 {
                draft_places
            } else {
                self.money.offseason_contracts
            };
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
        if let Some(careful) = self.careful(t, o) {
            return careful.answer(t, o);
        }
        if let Err(r) = self.allowed(t, o) {
            return Verdict::No(r);
        }
        let x = o.terms(t);
        let (out, inc) = (x.out, x.inc);
        let s = self.deal(t, o);
        let short = self.offer_short(t, o);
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
        let sent = self.plain_sum(t, out, x.out_picks);
        if s.get >= s.needs - self.cfg.close * s.needs.abs() && short <= self.cfg.close * sent.abs() { Verdict::Close(reason) } else { Verdict::No(reason) }
    }

    /// The league's rules allow the offer, and so does club `t`'s own budget.
    fn allowed(&self, t: TeamId, o: &Offer) -> Result<(), Reject> {
        self.legal(o)?;
        let x = o.terms(t);
        // His own cap is lower than the league's (his cushion; a Cheapskate's budget).
        let budget = self.gms[t as usize].budget(self.money, self.gm_cfg);
        self.club_ok(t, &self.settle(t, x.out, x.inc), &x, &budget)
    }

    /// Whether [`Floor::answer`] is a yes. It asks for the worth first, because nearly every
    /// offer fails there and the rules take much longer to check.
    fn says_yes(&self, t: TeamId, o: &Offer) -> bool {
        if let Some(careful) = self.careful(t, o) {
            return careful.says_yes(t, o);
        }
        if self.offer_short(t, o) > 0.0 {
            return false;
        }
        let s = self.deal(t, o);
        s.get >= s.needs && self.allowed(t, o).is_ok()
    }

    /// How far the plain worth club `t` gets is below the least it takes for the plain
    /// worth it sends ([`TradeConfig::plain_floor`]); zero or less: enough. Both are the
    /// club's own readings.
    pub fn plain_short(&self, t: TeamId, out: &[PlayerId], inc: &[PlayerId]) -> f64 {
        let (sent, got) = (self.plain_sum(t, out, &[]), self.plain_sum(t, inc, &[]));
        sent - self.cfg.plain_floor * sent.abs() - got
    }

    /// [`Floor::plain_short`] of a whole offer, with its picks.
    pub fn offer_short(&self, t: TeamId, o: &Offer) -> f64 {
        if let Some(careful) = self.careful(t, o) {
            return careful.offer_short(t, o);
        }
        let x = o.terms(t);
        let sent = self.plain_sum(t, x.out, x.out_picks);
        sent - self.cfg.plain_floor * sent.abs() - self.plain_sum(t, x.inc, x.inc_picks)
    }

    fn plain_sum(&self, t: TeamId, players: &[PlayerId], picks: &[Pick]) -> f64 {
        let picks = picks.iter().map(|p| self.plain_pick(t, *p));
        players
            .iter()
            .map(|id| self.plain(t, *id))
            .chain(picks)
            .sum()
    }

    /// §7.4 item 3.2, "What would it take?": the proposer `from` asks what he must add to
    /// his offer for the other club to say yes. The answer is the player or pick of his, not in
    /// the offer, that is worth the least to himself among those that make it a yes (none:
    /// nothing he owns would do it, or the offer is full).
    pub fn what_would_it_take(&self, from: TeamId, o: &Offer) -> Option<Item> {
        let other = if from == o.a { o.b } else { o.a };
        let mine = o.terms(from);
        if mine.out.len() + mine.out_picks.len() >= self.cfg.max_items {
            return None;
        }
        let players = self.clubs[from as usize]
            .iter()
            .filter(|id| !mine.out.contains(id));
        let players = players.map(|id| Item::Player(*id));
        let picks = self
            .picks(from)
            .into_iter()
            .filter(|p| !mine.out_picks.contains(p));
        let mut rest: Vec<(f64, Item)> = players
            .chain(picks.map(Item::Pick))
            .map(|x| (self.item_worth(from, x), x))
            .collect();
        let id = |x: &Item| match x {
            Item::Player(id) => (0, *id),
            Item::Pick(p) => (1 + p.round, u32::from(p.club)),
        };
        rest.sort_by(|a, b| a.0.total_cmp(&b.0).then(id(&a.1).cmp(&id(&b.1))));
        let yes = |x: &Item| self.says_yes(other, &o.with(from, *x));
        rest.into_iter().map(|x| x.1).find(yes)
    }

    /// The best one-for-one trade of `player` (club `from`'s) with club `to`: the player or pick
    /// of `to` that `to` would give for him and that is worth the most to `from`. Returns the
    /// offer and what it is to `from`.
    pub fn best_swap(&self, from: TeamId, player: PlayerId, to: TeamId) -> Option<(Offer, Side)> {
        self.best_swap_with(self, from, Item::Player(player), to, |_| true)
    }

    /// [`Floor::best_swap`] of a player or a pick, when the club that answers prices on its own
    /// floor, `answers` (the same moment, with its own care in the fog). `self` is the floor of
    /// `from`. Clubs do not swap a pick for a pick. `gain` says whether what `from` gains by a swap
    /// is enough to look at it.
    pub fn best_swap_with(
        &self,
        answers: &Floor,
        from: TeamId,
        gives: Item,
        to: TeamId,
        gain: impl Fn(f64) -> bool,
    ) -> Option<(Offer, Side)> {
        // `to` gives nothing worth more to it than what it gets: a cheap first cut.
        let ceiling = answers.item_worth(to, gives);
        let picks = if matches!(gives, Item::Player(_)) {
            answers.picks(to)
        } else {
            Vec::new()
        };
        let players = self.clubs[to as usize].iter().map(|id| Item::Player(*id));
        let base = Offer {
            a: from,
            b: to,
            ..Offer::default()
        }
        .with(from, gives);
        let mut best: Option<(Offer, Side)> = None;
        for back in players.chain(picks.into_iter().map(Item::Pick)) {
            let worth = answers.item_worth(to, back);
            // A pick that is worth nothing is no offer.
            if worth * (1.0 + self.cfg.margin) > ceiling
                || (worth <= 0.0 && matches!(back, Item::Pick(_)))
            {
                continue;
            }
            let o = base.with(to, back);
            // The club's limit on plain worth is quick to see, and a yes needs it too.
            if answers.offer_short(to, &o) > 0.0 {
                continue;
            }
            let s = self.deal(from, &o);
            let more = |(_, b): &(Offer, Side)| s.get - s.give > b.get - b.give;
            if gain(s.get - s.give) && best.as_ref().is_none_or(more) && answers.says_yes(to, &o) {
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
    /// A club that wants to win now also weighs its best pick.
    pub fn ideas(&self, t: TeamId) -> Vec<Item> {
        let club = &self.clubs[t as usize];
        let before = self.rest(t, &[]).value;
        let mut spare: Vec<(f64, PlayerId)> = club
            .iter()
            .map(|id| {
                (
                    self.worth(t, *id) - (before - self.rest(t, &[*id]).value),
                    *id,
                )
            })
            .filter(|(x, _)| *x > 0.0)
            .collect();
        spare.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        let players = spare
            .into_iter()
            .take(self.cfg.ideas_per_week)
            .map(|x| Item::Player(x.1));
        let now = self.gms[t as usize].mode == crate::gm::Mode::Contender;
        let pick = self
            .picks(t)
            .into_iter()
            .filter(|_| now)
            .map(|p| (self.pick_worth(t, p), p));
        let pick = pick.max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1)));
        players
            .chain(pick.filter(|x| x.0 > 0.0).map(|x| Item::Pick(x.1)))
            .collect()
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
        for idea in self.ideas(t) {
            for to in (0..self.clubs.len() as TeamId).filter(|x| *x != t && open[*x as usize]) {
                // Club `t` says yes to no swap that loses, and wants a better one than it has.
                let gain = |x: f64| x >= 0.0 && best.as_ref().is_none_or(|(_, b)| x > *b);
                let Some((o, s)) = self.best_swap_with(answers, t, idea, to, gain) else {
                    continue;
                };
                if self.says_yes(t, &o) {
                    best = Some((o, s.get - s.give));
                }
            }
        }
        best.map(|x| x.0)
    }
}

/// The order of [`Rest::talents`].
fn by_role(a: &(usize, f64), b: &(usize, f64)) -> std::cmp::Ordering {
    a.0.cmp(&b.0).then(b.1.total_cmp(&a.1))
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
        self.offer.encode(e);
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
        self.offer.encode(e);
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
        let market = self.market(&lens);
        self.floor_on(lens, cfg, self.draft_sheet(), market)
    }

    /// The prices of a new floor: the public market of this moment, and no player's yet.
    fn market(&self, lens: &Lens) -> Kept {
        let clubs = self.clubs.len() as u16;
        Kept {
            market: Market::new(lens, clubs, &ValueModel::first(), &self.money),
            seen: BTreeMap::new(),
            paying: BTreeMap::new(),
        }
    }

    /// The same with a draft sheet and prices that were made before.
    fn floor_on<'a>(
        &'a self,
        lens: Lens<'a>,
        cfg: &'a TradeConfig,
        draft: DraftSheet,
        kept: Kept,
    ) -> Floor<'a> {
        let winter = self.season_over();
        let left = if winter || self.schedule.days == 0 {
            1.0
        } else {
            1.0 - (self.day.min(self.schedule.days) as f64 / self.schedule.days as f64)
        };
        Floor::with_prices(
            lens,
            &self.clubs,
            &self.books,
            &self.gms,
            self.season,
            left,
            &ValueModel::first(),
            &GenConfig::default(),
            &self.money,
            &self.gm_cfg,
            cfg,
            winter,
            kept,
        )
        .with_draft(draft)
    }

    /// §7.4 item 2: trades are open from before opening day to the deadline, and after the
    /// last playoff game. **Build rule [C]:** the window after the playoffs closes when the
    /// winter begins (its first step, the contracts that ended), and trades are open again
    /// before opening day.
    pub fn trade_window_open(&self) -> bool {
        if self.season_over() {
            return self.offices.values().all(|o| !o.winter.begun());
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
                    ..Offer::default()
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
        let mut draft = self.draft_sheet();
        // Clubs that offer and answer with the same care read the same prices, on one floor.
        let mut cares = vec![&offers, &answers];
        cares.dedup();
        let mut kept: Vec<Kept> = cares.iter().map(|_| self.market(&self.lens())).collect();
        let mut k = 0;
        while k < n {
            // The floors serve every club up to the next trade.
            let floors: Vec<Floor> = cares
                .iter()
                .zip(kept)
                .map(|(cfg, prices)| self.floor_on(self.lens(), cfg, draft.clone(), prices))
                .collect();
            let (mine, theirs) = (&floors[0], &floors[floors.len() - 1]);
            let mut offer = None;
            while offer.is_none() && k < n {
                let t = ((k + week) % n) as TeamId;
                k += 1;
                if open[t as usize] {
                    offer = mine.cpu_trade_with(theirs, t, &open);
                }
            }
            kept = floors.into_iter().map(Floor::keep).collect();
            let Some(o) = offer else { break };
            if let Ok(rec) = self.trade(&o) {
                open[o.a as usize] = false;
                open[o.b as usize] = false;
                kept.iter_mut().for_each(|x| x.forget(&rec));
                made.push(rec);
                draft = self.draft_sheet_after(&draft);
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
            pick_ask: false,
            ..cfg
        };
        (care(cfg.cpu_offer_care), care(cfg.cpu_answer_care))
    }

    /// §7.4 item 6: at most one offer a week to the club that a person runs, if he makes his
    /// own trades and wants offers. Each other club weighs one of its players or
    /// picks for one of his. **Build rule [C]:** of the trades that a club would make and that his
    /// own assistant finds good or close to good, the one that is best for him by his scouts'
    /// reports. The same offer does not come twice in a season.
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
            let answers = TradeConfig {
                pick_ask: cfg.pick_ask,
                ..self.weekly_cares().1
            };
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
            // Everything a club can offer.
            let all = |f: &Floor, t: TeamId| -> Vec<Item> {
                let players = self.clubs[t as usize].iter().map(|id| Item::Player(*id));
                players
                    .chain(f.picks(t).into_iter().map(Item::Pick))
                    .collect()
            };
            let mut best: Option<(f64, Offer)> = None;
            for t in (0..self.clubs.len() as TeamId).filter(|t| *t != me) {
                // Something that is worth his while: no swap of two spare players.
                let good = |x: &Item| mine.item_worth(me, *x) >= cfg.owner_offer_worth;
                for gives in all(&theirs, t).into_iter().filter(good) {
                    for wants in all(&mine, me) {
                        if matches!((gives, wants), (Item::Pick(_), Item::Pick(_))) {
                            continue;
                        }
                        // A cheap look first: neither gives what is worth more to him than what he gets.
                        let up = |f: &Floor, t: TeamId, out: Item, inc: Item| {
                            f.item_worth(t, inc) * (1.0 + cfg.hole_bonus) >= f.item_worth(t, out)
                        };
                        if !up(&mine, me, wants, gives) || !up(&theirs, t, gives, wants) {
                            continue;
                        }
                        let o = Offer {
                            a: t,
                            b: me,
                            ..Offer::default()
                        };
                        let o = o.with(t, gives).with(me, wants);
                        // `theirs` must say yes, and this part of it is quick to see.
                        if theirs.offer_short(t, &o) > 0.0
                            || matches!(mine.answer(me, &o), Verdict::No(_))
                        {
                            continue;
                        }
                        let s = mine.deal(me, &o);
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
        let held = self.moved_picks();
        let holds =
            |t: TeamId, picks: &[Pick]| picks.iter().all(|p| *held.get(p).unwrap_or(&p.club) == t);
        (x.answer == Answer::None
            && self.trade_window_open()
            && self.my_club == Some(o.b)
            && self.day - x.day <= self.trade_cfg.week_days
            && has(o.a, &o.a_gives)
            && has(o.b, &o.b_gives)
            && holds(o.a, &o.a_picks)
            && holds(o.b, &o.b_picks))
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
    use std::collections::BTreeSet;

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
        // Two clubs with as many pitchers as hitters.
        let mut even = (0..30 as TeamId).filter(|t| {
            let club = f.clubs[usize::from(*t)].iter();
            club.filter(|id| f.lens.player(**id).role.is_pitcher())
                .count()
                == 23
        });
        let (a, b) = (even.next().unwrap(), even.next().unwrap());
        let by_worth = |t: TeamId| {
            let mut v = f.clubs[t as usize].clone();
            v.sort_by(|x, y| f.worth(t, *y).total_cmp(&f.worth(t, *x)).then(x.cmp(y)));
            v
        };
        let (best_a, best_b) = (by_worth(a), by_worth(b));
        // Not trades.
        let o = |a_gives: Vec<PlayerId>, b_gives: Vec<PlayerId>| Offer {
            a,
            b,
            a_gives,
            b_gives,
            ..Offer::default()
        };
        assert_eq!(f.legal(&o(vec![], vec![])), Err(Reject::NotATrade));
        assert_eq!(
            f.legal(&o(best_a[..4].to_vec(), best_b[..4].to_vec())),
            Err(Reject::NotATrade)
        );
        assert_eq!(
            f.legal(&o(vec![best_b[0]], vec![best_a[0]])),
            Err(Reject::NotATrade)
        );
        assert_eq!(
            f.legal(&Offer {
                a,
                b: a,
                a_gives: vec![best_a[0]],
                b_gives: vec![best_a[1]],
                ..Offer::default()
            }),
            Err(Reject::NotATrade)
        );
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
                let Item::Player(add) = add else {
                    panic!("this floor has no picks")
                };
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
        // The greedy trader is club 0: with players alone, and with draft picks too.
        let (mut gained, leagues) = (0.0, 7..=10);
        for (seed, picks) in leagues.clone().flat_map(|s| [(s, false), (s, true)]) {
            let fog = crate::scout::FogConfig::off();
            let mut l = League::with_fog(seed, 12, 12, fog).unwrap();
            let (trades, surplus, moved) = greedy_trades(&mut l, 3, true, picks);
            println!(
                "league seed {seed}, picks {picks}: greedy trader: {trades} trades, got {:.2}M of worth, surplus {:.2}M",
                moved / 100.0,
                surplus / 100.0
            );
            // No club lets need and liking cost it more than a tenth of the worth it sends.
            assert!(surplus <= l.trade_cfg.plain_floor * moved + 1e-6);
            if !picks {
                gained += surplus / leagues.clone().count() as f64;
            }
        }
        // Less than $5M of worth in all for a league (a club's cap is $100M). Straight from a
        // draft it was $0.6M. After the winters the clubs need different things (#966), and it is
        // $3.7M. Only a trader who sees every true skill, in a league with no scouting mistakes,
        // gets this, and the Hub has no such league: the next test has the real one.
        assert!(
            gained < 5.0 * crate::money::MILLION as f64,
            "the greedy trader gained {:.2}M a league",
            gained / 100.0
        );
    }

    /// §7.4 item 6 with the fog on (build rule [C], `TradeConfig::cpu_offer_care`): with full
    /// care on both sides the CPU clubs of a 30-club league trade nobody of worth; with 0.05 of the
    /// care (the owner's choice of 2026-12-23 after the scouted startup draft) they trade,
    /// and the trades stop by themselves (they do not trade back and forth on their scouting
    /// errors). Every club stays whole. An offer from outside the weekly job is still
    /// answered with full care.
    #[test]
    fn with_the_fog_on_cpu_clubs_trade_and_then_stop() {
        // Some leagues have no trade before the season: look until one has.
        let traded = (8..=15).any(|seed| {
            let mut careful = League::new(seed, 30, 162).unwrap();
            assert!(careful.fog.on);
            careful.trade_cfg.cpu_offer_care = 1.0;
            careful.trade_cfg.cpu_answer_care = 1.0;
            // Two clubs can still swap spare men whom they need more than the other does.
            for r in careful.cpu_trades() {
                let lens = Lens::truth(&careful.people, careful.season);
                let truth = careful.floor_of(lens, &careful.trade_cfg);
                let o = &r.offer;
                for (club, men) in [(o.b, &o.a_gives), (o.a, &o.b_gives)] {
                    let worth = truth.plain_sum(club, men, &[]);
                    assert!(
                        worth < crate::money::MILLION as f64,
                        "full care on both sides moved {worth} of worth"
                    );
                }
            }
            let mut l = League::new(seed, 30, 162).unwrap();
            assert_eq!((l.trade_cfg.cpu_offer_care, l.trade_cfg.cpu_answer_care, l.trade_cfg.buy_low, l.trade_cfg.sell_high), (0.05, 0.05, 1.0, 1.0));
            let mut per_week = Vec::new();
            for _ in 0..8 {
                let made = l.cpu_trades();
                for r in &made {
                    // The same trade back is not a yes for the club that answered: no round trip.
                    let back = Offer {
                        a: r.offer.b,
                        b: r.offer.a,
                        ..r.offer.clone()
                    };
                    assert_ne!(l.floor().answer(back.b, &back), Verdict::Yes);
                }
                per_week.push(made.len());
            }
            println!(
                "CPU trades a week with the fog on (0.05 care after scouted startup draft): {per_week:?}"
            );
            let total: usize = per_week.iter().sum();
            assert!(total <= 60, "{per_week:?}");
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
            total > 0
        });
        assert!(traded, "no CPU club made a trade");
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

    /// The clubs' trade numbers for a trader who takes the center of each range.
    fn centered(l: &League) -> TradeConfig {
        TradeConfig {
            buy_low: 0.0,
            sell_high: 0.0,
            pick_care: 0.0,
            ..l.trade_cfg
        }
    }

    /// How the trader of club 0 values a trade: as he believes, and as it truly is for him.
    struct Eyes<'a> {
        /// The trading floor by his reports, and the true one. Both take the center of a range.
        floors: [Floor<'a>; 2],
        /// The next draft: orders that the clubs can still pick in, the prospects as each club
        /// ranks them, and by his reports, with their worth on both floors.
        orders: Vec<Vec<TeamId>>,
        boards: Vec<Vec<PlayerId>>,
        mine: Vec<(PlayerId, [f64; 2])>,
        held: BTreeSet<Pick>,
        /// The worth of his draft for each set of picks that he asked about.
        drafts: RefCell<BTreeMap<BTreeSet<Pick>, [f64; 2]>>,
    }

    impl<'a> Eyes<'a> {
        fn new(l: &'a League, center: &'a TradeConfig, knows_truth: bool) -> Self {
            let truth = || Lens::truth(&l.people, l.season);
            let lens = if knows_truth { truth() } else { l.lens() };
            let floors = [l.floor_of(lens, center), l.floor_of(truth(), center)];
            let class = l.prospects();
            let (scouts, true_class) = (l.class_lens(&class), Lens::truth(&class, l.season + 1));
            let reports = if knows_truth { &true_class } else { &scouts };
            let worth = |id: PlayerId| {
                [(&floors[0], reports), (&floors[1], &true_class)].map(|(f, lens)| {
                    let view = lens.view(0, id);
                    let (first, rest) = f.prospect(view.player, &view.grades);
                    first + rest
                })
            };
            let mut mine: Vec<_> = class.keys().map(|id| (*id, worth(*id))).collect();
            mine.sort_by(|a, b| b.1[0].total_cmp(&a.1[0]).then(a.0.cmp(&b.0)));
            let places = floors[0].places(floors[0].draft.as_ref().unwrap());
            let reach = if l.season_over() {
                0.0
            } else {
                center.pick_reach * l.clubs.len() as f64 * floors[0].left
            };
            // During the season nobody knows the order, so his draft is a mean of many: the ones
            // that the clubs count with.
            let orders = crate::gm::final_orders(places, reach);
            Eyes {
                orders,
                boards: (0..l.clubs.len() as TeamId)
                    .map(|t| l.draft_board(&scouts, t))
                    .collect(),
                mine,
                held: l.picks_of(0).into_iter().collect(),
                drafts: RefCell::default(),
                floors,
            }
        }

        /// What he gets in the draft with these picks: at each of his turns the best man by his
        /// reports who is left, and the other clubs take the best on their own boards. So a man
        /// whom only he likes counts once, however many picks he holds.
        fn draft(&self, held: &BTreeSet<Pick>) -> [f64; 2] {
            if let Some(worth) = self.drafts.borrow().get(held) {
                return *worth;
            }
            let mut worth = [0.0; 2];
            for order in &self.orders {
                let mut taken = BTreeSet::new();
                let rounds = 0..crate::offseason::OffConfig::default().draft_rounds as u8;
                for (round, club) in rounds.flat_map(|r| order.iter().map(move |club| (r, club))) {
                    if held.contains(&Pick { round, club: *club }) {
                        let man = self.mine.iter().find(|m| !taken.contains(&m.0));
                        let (id, x) = man.expect("a prospect who is left");
                        taken.insert(*id);
                        worth = [worth[0] + x[0], worth[1] + x[1]];
                    } else {
                        let pick = Pick { round, club: *club };
                        // (A pick of his that he gives away now: some other club has it.)
                        let by = self.floors[0].draft.as_ref().unwrap().holder(pick).max(1);
                        let id = self.boards[by as usize]
                            .iter()
                            .find(|id| !taken.contains(*id));
                        taken.insert(*id.expect("a prospect who is left"));
                    }
                }
            }
            let worth = worth.map(|x| x / self.orders.len() as f64);
            self.drafts.borrow_mut().insert(held.clone(), worth);
            worth
        }

        /// What an offer gains him, and the worth of what he gets.
        fn gain(&self, o: &Offer) -> [(f64, f64); 2] {
            let x = o.terms(0);
            let (now, mut held) = (self.draft(&self.held), self.held.clone());
            held.retain(|p| !x.out_picks.contains(p));
            held.extend(x.inc_picks);
            let then = self.draft(&held);
            [0, 1].map(|i| {
                let men = |ids| self.floors[i].plain_sum(0, ids, &[]);
                let (got, picks) = (men(x.inc), then[i] - now[i]);
                (got - men(x.out) + picks, got + picks.max(0.0))
            })
        }
    }

    /// The trades of the season so far that moved a pick.
    fn with_picks(l: &League) -> usize {
        let picks = |t: &&TradeRecord| !t.offer.a_picks.is_empty() || !t.offer.b_picks.is_empty();
        l.trades.iter().filter(picks).count()
    }

    /// A greedy trader as club 0 for `weeks` weeks. Each week he asks each club for the
    /// trade that gains him the most true worth: every one-for-one trade of players or picks
    /// (never a pick for a pick), and for one of that club's ten best players, two players or a
    /// player and a pick (the "two good players for a star" trick), or one of his players for
    /// one of them and a pick. Returns his trades, his surplus (true worth got less true worth
    /// sent) and how much true worth he got. (A player with a bad contract is worth less than
    /// nothing. He counts here with the size of it.)
    fn greedy_weeks(l: &mut League, weeks: usize, knows_truth: bool) -> (usize, f64, f64) {
        greedy_trades(l, weeks, knows_truth, true)
    }

    /// [`greedy_weeks`], with draft picks or with players alone.
    fn greedy_trades(
        l: &mut League,
        weeks: usize,
        knows_truth: bool,
        picks: bool,
    ) -> (usize, f64, f64) {
        let (mut trades, mut surplus, mut moved) = (0, 0.0, 0.0);
        for _ in 0..weeks {
            for to in 1..l.clubs.len() as TeamId {
                let best = {
                    // The clubs have their scouting reports. The trader knows the truth, or he
                    // has his own club's reports and takes the center of each range.
                    let f = l.floor();
                    let center = centered(l);
                    let eyes = Eyes::new(l, &center, knows_truth);
                    let mine: Vec<Item> = f.clubs[0].iter().map(|id| Item::Player(*id)).collect();
                    let picks_of = |t: TeamId| -> Vec<Item> {
                        let held = if picks { f.picks(t) } else { Vec::new() };
                        held.into_iter().map(Item::Pick).collect()
                    };
                    let (my_picks, their_picks) = (picks_of(0), picks_of(to));
                    let mut theirs: Vec<(f64, PlayerId)> = f.clubs[to as usize]
                        .iter()
                        .map(|id| (eyes.floors[0].plain(0, *id), *id))
                        .collect();
                    theirs.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
                    let theirs: Vec<Item> = theirs.into_iter().map(|x| Item::Player(x.1)).collect();
                    let mut best: Option<(f64, Offer, f64, f64)> = None;
                    let mut ask = |gives: &[Item], gets: &[Item]| {
                        let o = Offer {
                            a: 0,
                            b: to,
                            ..Offer::default()
                        };
                        let o = gives.iter().fold(o, |o, x| o.with(0, *x));
                        let o = gets.iter().fold(o, |o, x| o.with(to, *x));
                        let [(gain, _), (real, got)] = eyes.gain(&o);
                        if gain <= 0.0 || best.as_ref().is_some_and(|b| b.0 >= gain) {
                            return;
                        }
                        // (The club's own limit comes first, to save time.)
                        if f.offer_short(to, &o) <= 0.0 && f.answer(to, &o) == Verdict::Yes {
                            best = Some((gain, o, real, got));
                        }
                    };
                    for (i, x) in mine.iter().enumerate() {
                        theirs
                            .iter()
                            .chain(&their_picks)
                            .for_each(|y| ask(&[*x], &[*y]));
                        for y in theirs.iter().take(10) {
                            mine[i + 1..]
                                .iter()
                                .chain(&my_picks)
                                .for_each(|x2| ask(&[*x, *x2], &[*y]));
                            their_picks.iter().for_each(|y2| ask(&[*x], &[*y, *y2]));
                        }
                    }
                    for x in &my_picks {
                        theirs.iter().for_each(|y| ask(&[*x], &[*y]));
                    }
                    best
                };
                // The league can still refuse a trade that leaves a club unable to play.
                if let Some((_, o, real, got)) = best
                    && l.trade(&o).is_ok()
                {
                    moved += got.abs();
                    trades += 1;
                    surplus += real;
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
        let mut seen = BTreeSet::new();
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
        let o = Offer {
            a: 0,
            b: 1,
            a_gives: cheap(&l, 0, 2),
            b_gives: cheap(&l, 1, 1),
            ..Offer::default()
        };
        // (The money club 1 still owes to men it let go: a man let go before counts too.)
        let owed = |l: &League| -> crate::money::Money {
            let of_club = l.books.dead.iter().filter(|(at, _)| at.0 == 1);
            of_club.map(|(_, money)| money).sum()
        };
        let (pool, dead) = (l.free_agents.len(), owed(&l));
        let rec = l.trade(&o).expect("a legal trade");
        assert_eq!((rec.cut.len(), rec.signed.len()), (1, 1));
        assert_eq!((rec.cut[0].0, rec.signed[0].0), (1, 0));
        assert_eq!(l.free_agents.len(), pool);
        let cut = rec.cut[0].1;
        assert!(owed(&l) > dead && l.books.asks.contains_key(&cut));
        assert!(!l.books.contracts.contains_key(&cut));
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
        assert_eq!(
            l.trade(&Offer {
                a: 0,
                b: 0,
                a_gives: vec![],
                b_gives: vec![],
                ..Offer::default()
            }),
            Err(Reject::NotATrade)
        );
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
                    ..Offer::default()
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
            ..Offer::default()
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
        let levels = l.teaching();
        assert_ne!(
            levels[0], levels[1],
            "two clubs that teach alike show nothing"
        );
        for id in rec.offer.a_gives.iter().chain(&rec.offer.b_gives) {
            assert_eq!(
                l.development.get(id),
                other.development.get(id),
                "a trade in the winter changes no man's year"
            );
        }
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

    /// What the prospects of a class are worth at each turn (millions of dollars): as the public
    /// view grades them, and in truth. Run it on purpose, for the numbers of a pick's worth.
    #[test]
    #[ignore = "a measurement, not a check"]
    fn measure_picks() {
        const TURNS: usize = 150;
        let (mut public, mut truth) = ([0.0; TURNS], [0.0; TURNS]);
        const LEAGUES: u64 = 12;
        for seed in 1..=LEAGUES {
            let l = League::new(seed, 30, 162).unwrap();
            let class = l.prospects();
            let true_lens = Lens::truth(&class, l.season + 1);
            let board = l.draft_board(&l.class_lens(&class), crate::scout::PUBLIC);
            let scouts = l.class_lens(&class);
            let cfg = centered(&l);
            let floor = l.floor_of(l.lens(), &cfg);
            for (i, id) in board.iter().enumerate().take(TURNS) {
                let view = scouts.view(crate::scout::PUBLIC, *id);
                let worth = |g: &[f64; crate::attr::ATTR_COUNT]| {
                    let (first, rest) = floor.prospect(view.player, g);
                    (first + rest) / crate::money::MILLION as f64 / LEAGUES as f64
                };
                public[i] += worth(&view.grades);
                truth[i] += worth(&true_lens.view(0, *id).grades);
            }
        }
        for from in (0..TURNS).step_by(10) {
            let mean = |x: &[f64]| x[from..from + 10].iter().sum::<f64>() / 10.0;
            println!(
                "turns {} to {}: public view {:.1}, truth {:.1}",
                from + 1,
                from + 10,
                mean(&public),
                mean(&truth)
            );
        }
    }

    /// For [`all_cpu_seasons`] with `PEOPLE=<folder>`: one row for each player of a club at the end
    /// of a season, with his true Value and his playing time in the big leagues.
    /// `analysis/league/hall_of_fame.py` makes careers of them.
    fn write_people(file: &mut std::fs::File, l: &League) {
        use std::io::Write;
        let model = ValueModel::first();
        let book = &l.book.now[crate::statbook::Level::Big as usize];
        let mut rows = String::new();
        if l.season == 1 {
            rows += "season,player,role,age,value,pa,outs\n";
        }
        for id in l.clubs.iter().flatten() {
            let p = &l.people[id];
            rows += &format!(
                "{},{id},{},{},{:.2},{},{}\n",
                l.season,
                p.player.role.code(),
                p.player.age(l.season),
                p.value(&model),
                book.player_bat(*id).pa,
                book.player_pit(*id).outs
            );
        }
        file.write_all(rows.as_bytes()).unwrap();
    }

    /// For [`all_cpu_seasons`] with `SHOW=1`: the trades after the first `made`, on the day they were
    /// made, with what each thing in them is worth (millions of dollars of true worth, a pick as the
    /// public sees the class).
    ///
    /// Returns the worth of what clubs gave for men in trades with a pick, and of those men.
    fn show_trades(l: &League, made: usize) -> [f64; 2] {
        let mut total = [0.0; 2];
        let center = centered(l);
        let f = l.floor_of(Lens::truth(&l.people, l.season), &center);
        let mil = crate::money::MILLION as f64;
        for t in &l.trades[made..] {
            let side = |from: TeamId, ids: &[PlayerId], picks: &[Pick]| -> String {
                let men = ids.iter().map(|id| {
                    let p = f.lens.player(*id);
                    format!(
                        "{} aged {} worth {:.1}",
                        p.role.code(),
                        p.age(l.season),
                        f.plain(from, *id) / mil
                    )
                });
                let picks = picks.iter().map(|p| {
                    format!(
                        "round {} turn {:?} worth {:.1}",
                        p.round + 1,
                        f.turn(*p).unwrap(),
                        f.plain_pick(crate::scout::PUBLIC, *p) / mil
                    )
                });
                format!(
                    "{:?} gives {}",
                    l.gms[from as usize].mode,
                    men.chain(picks).collect::<Vec<_>>().join(" + ")
                )
            };
            let o = &t.offer;
            println!(
                "  day {}: {}; {}",
                t.day,
                side(o.a, &o.a_gives, &o.a_picks),
                side(o.b, &o.b_gives, &o.b_picks)
            );
            let sum = |from: TeamId, ids: &[PlayerId], picks: &[Pick]| {
                let picks = picks.iter().map(|p| f.plain_pick(crate::scout::PUBLIC, *p));
                (f.plain_sum(from, ids, &[]) + picks.sum::<f64>()) / mil
            };
            let (a, b) = (
                sum(o.a, &o.a_gives, &o.a_picks),
                sum(o.b, &o.b_gives, &o.b_picks),
            );
            if o.a_picks.len() + o.b_picks.len() > 0 {
                let [pick, men] = if o.a_picks.is_empty() { [b, a] } else { [a, b] };
                total = [total[0] + pick, total[1] + men];
            }
        }
        total
    }

    /// The all-CPU league of §7.6 item 1 with made-up results, so that 50 seasons of full length
    /// take minutes: the best win rate of a club over ten seasons, the clubs' payrolls, and the
    /// true talent of the league. Run it on purpose; SEED, SEEDS, CLUBS, GAMES and SEASONS in the
    /// environment change it, and PEOPLE names a folder for the players' rows ([`write_people`]).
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
            l.trade_cfg.pick_care =
                num("PICK_CARE", (100.0 * l.trade_cfg.pick_care) as u64) as f64 / 100.0;
            let mut shown = [0.0; 2];
            let mut people = std::env::var("PEOPLE").ok().map(|folder| {
                std::fs::File::create(format!("{folder}/people-{seed}.csv")).unwrap()
            });
            for _ in 0..seasons {
                while !l.regular_season_over() {
                    let made = l.trades.len();
                    l.regular_morning();
                    if num("SHOW", 0) > 0 {
                        let new = show_trades(&l, made);
                        shown = [shown[0] + new[0], shown[1] + new[1]];
                    }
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
                    "seed {seed} season {n}: best club over ten seasons {best:.3}, best this season {:.3}, payroll {:.0} to {:.0} (median {:.0}), legal {legal}, talent {mean:.2}, trades {} ({} with a pick)",
                    rates.iter().map(|r| r[n - 1]).fold(0.0, f64::max),
                    pay[0],
                    pay[pay.len() - 1],
                    pay[pay.len() / 2],
                    l.trades.len(),
                    with_picks(&l)
                );
                if let Some(file) = &mut people {
                    write_people(file, &l);
                }
                made_up_work(&mut l);
                l.offseason(&crate::offseason::OffConfig::default())
                    .unwrap();
            }
            println!(
                "seed {seed}: in trades with a pick, {:.1}M of picks went for men worth {:.1}M",
                shown[0], shown[1]
            );
        };
        std::thread::scope(|s| {
            for seed in num("SEED", 1)..num("SEED", 1) + num("SEEDS", 2) {
                s.spawn(move || each(seed));
            }
        });
    }

    /// The weekly trades take short ways (#648). Each gives what the long way gives: a yes with
    /// the worth looked at first, and a roster worked out from the one that a club has left.
    #[test]
    fn the_short_ways_of_a_trading_week_change_no_answer() {
        let l = League::new(1, 4, 12).unwrap();
        // The center of every range, so that clubs find trades that they both like.
        let cfg = centered(&l);
        let f = l.floor_of(l.lens(), &cfg);
        let (mut yes, mut no, mut cuts) = (0, 0, 0);
        for (a, b) in [(0, 1), (2, 3), (3, 0)] {
            let (mine, theirs) = (&l.clubs[a as usize], &l.clubs[b as usize]);
            let pick = f.picks(a)[0];
            for (k, x) in mine.iter().enumerate() {
                for y in theirs {
                    let one = Offer {
                        a,
                        b,
                        a_gives: vec![*x],
                        b_gives: vec![*y],
                        ..Offer::default()
                    };
                    let two = one.with(a, Item::Player(mine[(k + 1) % mine.len()]));
                    let with_pick = one.with(a, Item::Pick(pick));
                    let for_pick = Offer {
                        a_gives: Vec::new(),
                        ..with_pick.clone()
                    };
                    for o in [one, two, with_pick, for_pick] {
                        for t in [a, b] {
                            let is_yes = f.answer(t, &o) == Verdict::Yes;
                            assert_eq!(f.says_yes(t, &o), is_yes, "{o:?}");
                            if is_yes {
                                yes += 1;
                            } else {
                                no += 1;
                            }
                            let terms = o.terms(t);
                            let (out, inc) = (terms.out, terms.inc);
                            let rest = f.rest(t, out);
                            let left = f.after(t, out, &[]);
                            assert_eq!((rest.count, rest.value), (left.len(), f.roster(t, &left)));
                            let long = f.settle(t, out, inc);
                            assert_eq!(f.value_with(t, &rest, out, inc), long.value);
                            if long.cut.is_empty() {
                                assert_eq!(long.value, f.roster(t, &f.after(t, out, inc)));
                            } else {
                                cuts += 1;
                            }
                        }
                    }
                }
            }
        }
        assert!(
            yes > 0 && no > 0 && cuts > 0,
            "{yes} yes, {no} no, {cuts} cuts"
        );
    }

    /// The prices that the clubs keep after a trade are the ones that they would work out anew
    /// (#648), also when a club cuts a man and the other signs one.
    #[test]
    fn prices_kept_after_a_trade_are_right() {
        let mut l = League::new(1, 6, 12).unwrap();
        let cfg = l.weekly_cares().0;
        let prices = |l: &League, f: &Floor| -> Vec<(f64, f64)> {
            let all = |t: TeamId| {
                let players = l.clubs.iter().flatten().map(|id| Item::Player(*id));
                let picks = (0..6).flat_map(|c| f.picks(c)).map(Item::Pick);
                players
                    .chain(picks)
                    .map(move |x| (t, x))
                    .collect::<Vec<_>>()
            };
            (0..6)
                .flat_map(all)
                .map(|(t, x)| match x {
                    Item::Player(id) => (f.worth(t, id), f.plain(t, id)),
                    Item::Pick(p) => (f.pick_worth(t, p), f.plain_pick(t, p)),
                })
                .collect()
        };
        // The floor of a club that pays with a pick keeps its own prices.
        let pays = |f: &Floor| Offer {
            a: 0,
            b: 1,
            a_picks: vec![f.picks(0)[0]],
            ..Offer::default()
        };
        let mut kept = {
            let f = l.floor_of(l.lens(), &cfg);
            prices(&l, &f);
            prices(&l, f.careful(0, &pays(&f)).expect("a careful club"));
            f.keep()
        };
        let trade = made(&mut l, (2, 1), |_, _| true).expect("a two-for-one trade");
        assert!(!trade.cut.is_empty() && !trade.signed.is_empty());
        kept.forget(&trade);
        let old = kept.seen.len();
        assert!(old > 0 && !kept.paying.is_empty());
        let f = l.floor_on(l.lens(), &cfg, l.draft_sheet(), kept);
        let new = l.floor_of(l.lens(), &cfg);
        assert_eq!(f.market, new.market);
        assert_eq!(f.starter_level, new.starter_level);
        assert_eq!(prices(&l, &f), prices(&l, &new));
        let (f, new) = (
            f.careful(0, &pays(&f)).unwrap(),
            new.careful(0, &pays(&new)).unwrap(),
        );
        assert_eq!(prices(&l, f), prices(&l, new));
    }

    /// How long the weekly trades take (#648), with made-up results: for each week of `SEASONS`
    /// seasons with `CLUBS` clubs, the time of the clubs' trades with each other and of their
    /// offer to an owner, and at the end a digest of everything, to compare two versions of the
    /// code. OFFER_CARE (in hundredths) sets another care for the clubs that offer. `cargo test --release -p bb_league --lib trade::tests::trade_week_times -- --ignored
    /// --nocapture`.
    #[test]
    #[ignore = "a measurement, not a check"]
    fn trade_week_times() {
        let num = |k: &str, d: u64| {
            std::env::var(k)
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(d)
        };
        let (seed, clubs, games) = (num("SEED", 1), num("CLUBS", 30), num("GAMES", 162));
        let mut l = League::new(seed, clubs as u16, games as u16).unwrap();
        // The second half of the clubs' weekly work is an offer to a person's club.
        l.my_club = Some(0);
        l.offices.entry(0).or_default().manual_trades = true;
        l.trade_cfg.cpu_offer_care = num(
            "OFFER_CARE",
            (100.0 * l.trade_cfg.cpu_offer_care).round() as u64,
        ) as f64
            / 100.0;
        let mut rng = crate::stream::rng(seed, bb_math::Purpose::TieBreak, 77, 0, 0);
        let mut digest = crate::player::Enc::new();
        for season in 1..=num("SEASONS", 1) {
            let (mut weeks, mut trades, mut offers) = (0, 0.0, 0.0);
            while !l.regular_season_over() {
                if l.day.is_multiple_of(l.trade_cfg.week_days) && l.trade_window_open() {
                    let mut copy = l.clone();
                    let start = std::time::Instant::now();
                    copy.cpu_trades();
                    trades += start.elapsed().as_secs_f64();
                    let start = std::time::Instant::now();
                    copy.week_offer();
                    offers += start.elapsed().as_secs_f64();
                    weeks += 1;
                }
                l.regular_morning();
                crate::signing::tests::made_up_day(&mut l, &mut rng);
            }
            l.playoffs = Some(crate::season::Playoffs {
                champion: l.playoff_field()[0].first().copied(),
                ..Default::default()
            });
            l.day += 1;
            let start = std::time::Instant::now();
            l.cpu_trades();
            let winter = start.elapsed().as_secs_f64();
            digest.bytes(l.digest().as_bytes());
            for o in &l.offers {
                digest.str(&format!("{o:?}"));
            }
            println!(
                "seed {seed} season {season}: {weeks} weeks, trades {trades:.2} s ({:.3} a week), the owner's offer {offers:.2} s ({:.3} a week), after the season {winter:.2} s; {} trades, {} offers, digest {}",
                trades / weeks as f64,
                offers / weeks as f64,
                l.trades.len(),
                l.offers.len(),
                digest.digest().to_hex()
            );
            made_up_work(&mut l);
            l.offseason(&crate::offseason::OffConfig::default())
                .unwrap();
        }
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
                    let center = centered(l);
                    let [(believed, _), (real, _)] = Eyes::new(l, &center, truth).gain(&o);
                    if num("OFFERS", 0) > 0 {
                        println!(
                            "    day {}: he gains {:+.1}M of true worth",
                            l.day,
                            real * mil
                        );
                    }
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
                    "seed {seed} season {}: record {:.3}, {} trades {:+.1}M, {offers} offers, {} taken {:+.1}M, {} after the season {:+.1}M, {signed} signings; league {} trades ({} with a pick), {after} after the season",
                    l.season,
                    r.pct(),
                    sum[0].0,
                    sum[0].1 * mil,
                    sum[1].0,
                    sum[1].1 * mil,
                    sum[2].0,
                    sum[2].1 * mil,
                    l.trades.len(),
                    with_picks(&l)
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
        let cheap = *w.clubs[b as usize]
            .iter()
            .filter(|id| w.people[*id].player.role.is_pitcher() == pitcher)
            .min_by(|x, y| f.worth(b, **x).total_cmp(&f.worth(b, **y)))
            .unwrap();
        let t = Offer {
            a,
            b,
            a_gives: vec![weak],
            b_gives: vec![cheap],
            ..Offer::default()
        };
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
            ..Offer::default()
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
            ..Offer::default()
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
            ..Offer::default()
        };
        l.trade(&o).expect("a legal one-for-one trade");
        assert!(!l.active[2].contains(&active_p));
        assert_eq!(l.return_day.get(&active_p), Some(&11));
    }
}
