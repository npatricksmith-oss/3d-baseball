//! The clubs' general managers (league-spec §7.2, §7.3; L28): one shared logic, a mode a club
//! picks from where it stands, and a personality fixed at league creation.
//!
//! A general manager turns a player into dollars on the market's own scale
//! ([`Market::dollars`]): part his Value now, part the Value the public aging curve gives
//! him later, above his role's level. His mode sets the two parts (§7.3 item 1). His
//! personality is a small set of fixed multipliers [E] on that one logic (§7.3 item 4): it
//! changes what he likes and how he spends, never the rules, the cap or what he can see.
//!
//! **Fair play (§7.2).** A general manager is to read scouting views only. The fog is build
//! step B7; until then the public view is the truth, as in the startup history.

use crate::attr::{ATTR_COUNT, Attr};
use crate::develop::public_projection;
use crate::generate::GenConfig;
use crate::money::{Market, Money, MoneyConfig};
use crate::player::{Player, PlayerId, TeamId};
use crate::scout::{Lens, PUBLIC, View};
use crate::role::{CLUB_SHAPE, Role};
use crate::stream::{index, rng};
use crate::value::ValueModel;
use bb_game::style::Style;
use bb_math::Purpose;

/// §7.3 item 1. **Append-only** (saved by number).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum Mode {
    Contender = 0,
    Balanced = 1,
    Rebuilder = 2,
}

impl Mode {
    pub const ALL: [Mode; 3] = [Mode::Contender, Mode::Balanced, Mode::Rebuilder];
    pub fn name(self) -> &'static str {
        ["Contender", "Balanced", "Rebuilder"][self as usize]
    }
}

/// §7.3 item 4 (L28). **Append-only** (saved by number).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum Personality {
    Balanced = 0,
    BigSpender = 1,
    Cheapskate = 2,
    YouthBuilder = 3,
    VeteranBuilder = 4,
    PitchingFirst = 5,
    SpeedFirst = 6,
    PowerFirst = 7,
}

impl Personality {
    pub const ALL: [Personality; 8] =
        [Personality::Balanced, Personality::BigSpender, Personality::Cheapskate, Personality::YouthBuilder, Personality::VeteranBuilder, Personality::PitchingFirst, Personality::SpeedFirst, Personality::PowerFirst];
    pub fn name(self) -> &'static str {
        ["Balanced", "Big spender", "Cheapskate", "Youth builder", "Veteran builder", "Pitching first", "Speed first", "Power first"][self as usize]
    }
}

/// One club's general manager.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gm {
    pub personality: Personality,
    pub mode: Mode,
}

/// The general managers' numbers [E].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GmConfig {
    /// §7.3 item 1: how much of a player's worth is his Value now, by mode (Contender,
    /// Balanced, Rebuilder).
    pub now_weight: [f64; 3],
    /// The age his future Value is taken at (two years on if he is older).
    pub project_to_age: i32,
    /// The clubs of a league that are Contenders (the best by roster Value) and Rebuilders
    /// (the worst): this share each.
    pub mode_share: f64,
    /// Youth builder: this much less weight on now. Veteran builder: this much more, and
    /// this discount on players under `young_age`.
    pub age_shift: f64,
    pub young_discount: f64,
    pub young_age: i32,
    /// Pitching, speed and power first: this much more for the players they like; "top"
    /// sprint speed and bat speed start at this grade.
    pub lean: f64,
    pub top_grade: f64,
    /// Big spender: offers this much above the ask. Cheapskate: keeps his payroll under this
    /// share of the cap.
    pub overpay: f64,
    pub cheap_cap: f64,
    /// A player who would be the club's best at his role is worth this much more; one who
    /// would not make its places at his role, this much less (§7.5 item 3).
    pub hole_bonus: f64,
    pub redundant_cut: f64,
    /// A contract runs on while his projected dollars stay at or above this share of his ask.
    pub years_floor: f64,
    /// Every general manager keeps this much of the cap free [C]: the cut-down can force a
    /// club to cut drafted players of a role it has too many of and to sign others in their
    /// place, and that must never break the cap.
    pub cushion: Money,
    /// The daily call-ups (§7.3 item 2, [`crate::moves`]): a farm player comes up when the
    /// club gains this many Value runs a season.
    pub call_up_gain: f64,
    /// A prospect must bring this many times as much: a player under `prospect_age`, and one
    /// who still grows by playing and would not be a regular. A Youth builder does not wait.
    pub prospect_gain: f64,
    pub prospect_age: i32,
    /// How much of a bench player's Value counts there.
    pub bench_share: f64,
    /// Free agents in the season ([`crate::signing`]): the club must gain this many Value runs
    /// in what is left of the season.
    pub sign_gain: f64,
    /// He looks at this many free agents of each role, the best ones for him.
    pub sign_look: usize,
    /// The most that may stay on the cap for the player he releases.
    pub sign_dead: Money,
    /// He picks his mode again at the first week's end after this share of the season (§7.3
    /// item 1), so that a month of trades is left before the deadline.
    pub plan_share: f64,
}

impl Default for GmConfig {
    fn default() -> Self {
        Self {
            now_weight: [0.70, 0.50, 0.25],
            project_to_age: 27,
            mode_share: 1.0 / 3.0,
            age_shift: 0.15,
            young_discount: 0.15,
            young_age: 25,
            lean: 0.15,
            top_grade: 60.0,
            overpay: 0.10,
            cheap_cap: 0.80,
            hole_bonus: 0.15,
            redundant_cut: 0.40,
            years_floor: 0.8,
            cushion: 150,
            call_up_gain: 4.0,
            prospect_gain: 2.0,
            prospect_age: 22,
            bench_share: 0.5,
            sign_gain: 2.0,
            sign_look: 3,
            sign_dead: 100,
            plan_share: 0.6,
        }
    }
}

/// Each club's field manager, drawn once at league creation (stream `ManagerStyle`, subject: the
/// club), each style with the same chance.
pub fn managers(stream_seed: u64, teams: u16) -> Vec<Style> {
    let draw = |t| rng(stream_seed, Purpose::ManagerStyle, t, 0, 0);
    (0..u32::from(teams))
        .map(|t| Style::ALL[index(&mut draw(t), Style::ALL.len())])
        .collect()
}

/// Each club's personality, drawn once at league creation (stream `GmPersonality`, subject:
/// the club).
pub fn personalities(stream_seed: u64, teams: u16) -> Vec<Personality> {
    (0..teams).map(|t| Personality::ALL[index(&mut rng(stream_seed, Purpose::GmPersonality, t as u32, 0, 0), Personality::ALL.len())]).collect()
}

/// A view of a player's grades `years` seasons on, by the public aging curve.
fn projected(player: &Player, now: &[f64; ATTR_COUNT], season: i32, years: i32, generator: &GenConfig) -> [f64; ATTR_COUNT] {
    let role = player.role;
    let age = player.age(season);
    core::array::from_fn(|i| if Attr::ALL[i].applies(role) { public_projection(Attr::ALL[i], now[i], age, age + years, &generator.gap_mean) } else { 0.0 })
}

/// A player's Value above his role's level in `season + years`, on the public aging curve.
pub fn score_in(v: &View, season: i32, years: i32, market: &Market, generator: &GenConfig, model: &ValueModel) -> f64 {
    // The statistics' evidence is about the player he is now; it stays with him in the
    // seasons ahead (stats-engine-spec §8.2).
    score_of(v.player, &v.grades, season, years, market, generator, model) + model.stat_adjust(v)
}

/// The same for given grades of his (a club's reading of him, or the low end of it).
pub fn score_of(player: &Player, grades: &[f64; ATTR_COUNT], season: i32, years: i32, market: &Market, generator: &GenConfig, model: &ValueModel) -> f64 {
    let role = player.role;
    let grades = if years == 0 { *grades } else { projected(player, grades, season, years, generator) };
    model.value(role, &grades, player.arsenal.len()) - market.levels[role.index()]
}

/// What the offseason's general managers work with.
pub struct Desk<'a> {
    pub market: &'a Market,
    pub generator: &'a GenConfig,
    pub model: &'a ValueModel,
    pub money: &'a MoneyConfig,
    pub cfg: &'a GmConfig,
    /// The season the contracts are for.
    pub season: i32,
}

impl Gm {
    /// How much of a player's worth is his Value now.
    pub fn now_weight(&self, cfg: &GmConfig) -> f64 {
        let w = cfg.now_weight[self.mode as usize];
        match self.personality {
            Personality::YouthBuilder => (w - cfg.age_shift).max(0.0),
            Personality::VeteranBuilder => (w + cfg.age_shift).min(1.0),
            _ => w,
        }
    }

    /// The money rules as this general manager uses them: his own cap is the league's less
    /// the cushion, and a Cheapskate's is lower still.
    pub fn budget(&self, money: &MoneyConfig, cfg: &GmConfig) -> MoneyConfig {
        let mut m = *money;
        if self.personality == Personality::Cheapskate {
            m.cap = (money.cap as f64 * cfg.cheap_cap).round() as Money;
        }
        m.cap -= cfg.cushion.min(m.cap);
        m
    }

    /// His multiplier for a player he likes or does not.
    pub fn liking(&self, p: &View, season: i32, cfg: &GmConfig) -> f64 {
        let role = p.player.role;
        let top = |a: Attr| p.grades[a.index()] >= cfg.top_grade;
        match self.personality {
            Personality::PitchingFirst if role.is_pitcher() => 1.0 + cfg.lean,
            Personality::SpeedFirst if !role.is_pitcher() && top(Attr::Speed) => 1.0 + cfg.lean,
            Personality::PowerFirst if !role.is_pitcher() && top(Attr::BatSpeed) => 1.0 + cfg.lean,
            Personality::VeteranBuilder if p.player.age(season) < cfg.young_age => 1.0 - cfg.young_discount,
            _ => 1.0,
        }
    }

    /// A player's worth to him as a member of his club, above the role's level: part his
    /// Value now and part his Value later on the public aging curve (§7.3 item 1). It ranks
    /// the players of a club: who makes its places, and who is cut.
    pub fn worth(&self, p: &View, d: &Desk) -> f64 {
        let age = p.player.age(d.season);
        let ahead = (d.cfg.project_to_age - age).max(2);
        let w = self.now_weight(d.cfg);
        w * score_in(p, d.season, 0, d.market, d.generator, d.model) + (1.0 - w) * score_in(p, d.season, ahead, d.market, d.generator, d.model)
    }

    /// What each season of a contract from `d.season` is worth to him in dollars on the
    /// market's scale, for as many seasons as the player's age allows: the market's price
    /// of the Value the public aging curve gives him that season, times his liking.
    pub fn yearly(&self, p: &View, d: &Desk) -> Vec<f64> {
        let like = self.liking(p, d.season, d.cfg);
        (0..d.money.max_years(p.player.age(d.season)) as i32).map(|k| d.market.dollars(score_in(p, d.season, k, d.market, d.generator, d.model), d.money) as f64 * like).collect()
    }

    /// What a season of a contract of `years` seasons is worth to him: the first season
    /// counts with his mode's weight on now, the later seasons share the rest. A one-season
    /// contract is worth its season.
    pub fn per_season(&self, yearly: &[f64], years: u8, cfg: &GmConfig) -> f64 {
        let n = (years as usize).clamp(1, yearly.len());
        if n == 1 {
            return yearly[0];
        }
        let w = self.now_weight(cfg);
        w * yearly[0] + (1.0 - w) * yearly[1..n].iter().sum::<f64>() / (n - 1) as f64
    }

    /// Would he give this player `salary` for `years` seasons? The contract's worth a season,
    /// with the club's need for him, must cover the salary; and a contract runs on only while
    /// the player's last season is still worth `years_floor` of it.
    pub fn accepts(&self, yearly: &[f64], years: u8, salary: Money, need: f64, cfg: &GmConfig) -> bool {
        let n = years as usize;
        n >= 1 && n <= yearly.len() && (n == 1 || yearly[n - 1] >= cfg.years_floor * salary as f64) && self.per_season(yearly, years, cfg) * need >= salary as f64
    }

    /// The salary he offers a free agent who asks `ask` of his club.
    pub fn offer(&self, ask: Money, d: &Desk) -> Money {
        if self.personality == Personality::BigSpender { d.money.salary(ask as f64 * (1.0 + d.cfg.overpay)) } else { ask }
    }
}

/// How a club's need changes a player's worth to it (§7.5 item 3): more when he would be its
/// best at his role, less when he would not make its places at that role. `value` is his
/// worth to the general manager and `at_role` the worth of the club's players of his role,
/// best first.
pub fn need(value: f64, role: Role, at_role: &[f64], cfg: &GmConfig) -> f64 {
    let places = CLUB_SHAPE[role.index()] as usize;
    if at_role.first().is_none_or(|best| value > *best) {
        1.0 + cfg.hole_bonus
    } else if at_role.len() >= places && value <= at_role[places - 1] {
        1.0 - cfg.redundant_cut
    } else {
        1.0
    }
}

/// §7.3 item 1: each club's mode from its roster's Value against its league.
pub fn pick_modes(lens: &Lens, clubs: &[Vec<PlayerId>], leagues: &[u8], market: &Market, model: &ValueModel, cfg: &GmConfig) -> Vec<Mode> {
    modes_by(&strengths(lens, clubs, market, model), leagues, cfg)
}

/// A club's strength: the sum of its 26 best scores (Value above the role's level).
pub fn strengths(
    lens: &Lens,
    clubs: &[Vec<PlayerId>],
    market: &Market,
    model: &ValueModel,
) -> Vec<f64> {
    let score = |id: &PlayerId| {
        lens.view(PUBLIC, *id).value(model) - market.levels[lens.player(*id).role.index()]
    };
    let strength = |club: &Vec<PlayerId>| {
        let mut s: Vec<f64> = club.iter().map(score).collect();
        s.sort_by(|a, b| b.total_cmp(a));
        s.iter().take(26).sum()
    };
    clubs.iter().map(strength).collect()
}

/// How far each club is from the middle of its league, in standard deviations of the league's
/// clubs: 0 for all of them when they are equal.
fn against_league(x: &[f64], leagues: &[u8]) -> Vec<f64> {
    let off = |t: usize| {
        let mates = || (0..x.len()).filter(|u| leagues[*u] == leagues[t]);
        let n = mates().count() as f64;
        let mean = mates().map(|u| x[u]).sum::<f64>() / n;
        let sd = (mates().map(|u| (x[u] - mean).powi(2)).sum::<f64>() / n).sqrt();
        if sd > 0.0 { (x[t] - mean) / sd } else { 0.0 }
    };
    (0..x.len()).map(off).collect()
}

/// Each club's mode during a season of which `share` has been played: its record (`win_pct`)
/// counts for that share, and its roster's strength for the rest.
pub fn modes_in_season(
    strength: &[f64],
    win_pct: &[f64],
    share: f64,
    leagues: &[u8],
    cfg: &GmConfig,
) -> Vec<Mode> {
    let (roster, record) = (
        against_league(strength, leagues),
        against_league(win_pct, leagues),
    );
    let both = roster.iter().zip(&record);
    let stands: Vec<f64> = both.map(|(r, w)| share * w + (1.0 - share) * r).collect();
    modes_by(&stands, leagues, cfg)
}

/// Each club's place in the next draft's order that is to be expected, from 0 (it picks first): the
/// weakest club picks first. The record counts for the `share` of the season that has been
/// played, and the roster's strength for the rest.
pub fn places(strength: &[f64], win_pct: &[f64], share: f64) -> Vec<f64> {
    let one = vec![0; strength.len()];
    let (roster, record) = (
        against_league(strength, &one),
        against_league(win_pct, &one),
    );
    let both = roster.iter().zip(&record);
    let stands: Vec<f64> = both.map(|(r, w)| share * w + (1.0 - share) * r).collect();
    let better = |a: f64| stands.iter().filter(|b| **b < a).count() as f64;
    let same = |a: f64| stands.iter().filter(|b| **b == a).count() as f64;
    // Clubs that stand the same share the mean of their places.
    stands
        .iter()
        .map(|a| better(*a) + (same(*a) - 1.0) / 2.0)
        .collect()
}

/// Final orders of the draft that can still come, when each club can move `reach` places each way
/// from the place to be expected ([`places`]): a fixed number of made-up ones. With no reach, the
/// one order that is known.
pub fn final_orders(places: &[f64], reach: f64) -> Vec<Vec<TeamId>> {
    let n = places.len() as u64;
    let orders = 0..if reach > 0.0 { 64 } else { 1 };
    let order = |k: u64| {
        // A fixed scatter from -1 to 1 for each order and club (splitmix64's last steps).
        let scatter = |t: u64| {
            let mut z = (k * n + t + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            2.0 * ((z ^ (z >> 31)) as f64 / u64::MAX as f64) - 1.0
        };
        let end: Vec<f64> = (0..n)
            .map(|t| places[t as usize] + reach * scatter(t))
            .collect();
        let mut order: Vec<TeamId> = (0..n as TeamId).collect();
        order.sort_by(|a, b| end[*a as usize].total_cmp(&end[*b as usize]).then(a.cmp(b)));
        order
    };
    orders.map(order).collect()
}

/// How likely each club is to get each turn of a round: its share of those `orders`. One club
/// holds each turn in every order, so the clubs together expect the first pick once, and not
/// each of the weak ones for itself.
pub fn place_odds(orders: &[Vec<TeamId>]) -> Vec<Vec<f64>> {
    let clubs = orders.first().map_or(0, Vec::len);
    let mut odds = vec![vec![0.0; clubs]; clubs];
    for order in orders {
        for (place, t) in order.iter().enumerate() {
            odds[*t as usize][place] += 1.0 / orders.len() as f64;
        }
    }
    odds
}

/// The best `mode_share` of each league are Contenders and the worst are Rebuilders.
fn modes_by(strength: &[f64], leagues: &[u8], cfg: &GmConfig) -> Vec<Mode> {
    let mut modes = vec![Mode::Balanced; strength.len()];
    let mut ids: Vec<u8> = leagues.to_vec();
    ids.sort_unstable();
    ids.dedup();
    for lg in ids {
        let mut members: Vec<TeamId> = (0..strength.len() as TeamId).filter(|t| leagues[*t as usize] == lg).collect();
        members.sort_by(|a, b| strength[*b as usize].total_cmp(&strength[*a as usize]).then(a.cmp(b)));
        let k = (members.len() as f64 * cfg.mode_share).floor() as usize;
        for t in members.iter().take(k) {
            modes[*t as usize] = Mode::Contender;
        }
        for t in members.iter().rev().take(k) {
            modes[*t as usize] = Mode::Rebuilder;
        }
    }
    modes
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bootstrap::Person;
    use crate::bootstrap::{BootConfig, startup};
    use crate::develop::DevConfig;
    use crate::stream::Seeds;

    /// Every order that can still come has each club once, so the odds of a club and of a turn
    /// both add up to one. A weak club picks early more often, and a known order is certain.
    #[test]
    fn one_club_gets_each_turn_of_the_draft() {
        let places: Vec<f64> = (0..12).map(f64::from).collect();
        let odds = place_odds(&final_orders(&places, 4.2));
        for k in 0..12 {
            let club: f64 = odds[k].iter().sum();
            let turn: f64 = odds.iter().map(|o| o[k]).sum();
            assert!((club - 1.0).abs() < 1e-9 && (turn - 1.0).abs() < 1e-9);
        }
        let mean = |o: &Vec<f64>| -> f64 { o.iter().enumerate().map(|(k, x)| k as f64 * x).sum() };
        assert!(mean(&odds[0]) < mean(&odds[5]) && mean(&odds[5]) < mean(&odds[11]));
        assert!(odds[0][0] < 1.0 && odds[0][1] > 0.0);
        let known = place_odds(&final_orders(&[2.0, 0.0, 1.0], 0.0));
        assert_eq!(known, [[0.0, 0.0, 1.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]);
    }

    #[test]
    fn personalities_repeat_and_differ() {
        let a = personalities(Seeds::new(5).stream(), 30);
        assert_eq!(a, personalities(Seeds::new(5).stream(), 30));
        assert_ne!(a, personalities(Seeds::new(6).stream(), 30));
        let kinds: std::collections::BTreeSet<_> = a.iter().collect();
        assert!(kinds.len() >= 6, "{kinds:?}");
    }

    #[test]
    fn mode_and_personality_change_what_a_player_is_worth() {
        let seeds = Seeds::new(21);
        let (model, generator, money, cfg) = (ValueModel::first(), GenConfig::default(), MoneyConfig::default(), GmConfig::default());
        let s = startup(&seeds, 30, 1, &BootConfig::for_teams(30), &generator, &DevConfig::default(), &model);
        let clubs: Vec<Vec<PlayerId>> = s.clubs.iter().map(|c| c.iter().map(|p| p.player).collect()).collect();
        let lens = Lens::truth(&s.people, 1);
        let see = |p: &Person| lens.view(0, p.player.id);
        let market = Market::new(&lens, 30, &model, &money);
        let d = Desk { market: &market, generator: &generator, model: &model, money: &money, cfg: &cfg, season: 1 };
        let gm = |personality, mode| Gm { personality, mode };
        let rostered: Vec<&Person> = clubs.iter().flatten().map(|id| &s.people[id]).collect();
        // A young player with a rising curve and an old one, both with real asks.
        // (Asks in the middle of the scale: the top band is flat.)
        let mid = |p: &&&Person| (2 * crate::money::MILLION..=8 * crate::money::MILLION).contains(&market.ask(p.player.id, &money));
        let young = rostered.iter().filter(|p| p.player.age(1) <= 22).filter(mid).max_by(|a, b| a.value(&model).total_cmp(&b.value(&model))).expect("a young regular");
        let old = rostered.iter().filter(|p| p.player.age(1) >= 33).filter(mid).max_by(|a, b| a.value(&model).total_cmp(&b.value(&model))).expect("an old regular");
        let (c, b, r) = (gm(Personality::Balanced, Mode::Contender), gm(Personality::Balanced, Mode::Balanced), gm(Personality::Balanced, Mode::Rebuilder));
        // As a member of the club, the young player is worth more to the rebuilder and the
        // old one to the contender.
        assert!(r.worth(&see(young), &d) > b.worth(&see(young), &d) && b.worth(&see(young), &d) > c.worth(&see(young), &d), "young");
        assert!(c.worth(&see(old), &d) > b.worth(&see(old), &d) && b.worth(&see(old), &d) > r.worth(&see(old), &d), "old");
        // A one-season contract is worth the player's ask to every mode.
        let (ya, oa) = (market.ask(young.player.id, &money), market.ask(old.player.id, &money));
        let (yy, oy) = (b.yearly(&see(young), &d), b.yearly(&see(old), &d));
        assert_eq!((yy.len(), oy.len()), (5, 2));
        for g in [c, b, r] {
            assert_eq!(g.per_season(&oy, 1, &cfg), oa as f64);
            assert!(g.accepts(&oy, 1, oa, 1.0, &cfg) && !g.accepts(&oy, 1, oa + crate::money::STEP, 1.0, &cfg));
        }
        // The young player's later seasons are worth more than his ask, the old one's less:
        // the young one gets the long contract, and the rebuilder pays the most for it.
        assert!(yy[4] > ya as f64 && oy[1] < oa as f64, "{yy:?} {oy:?}");
        assert!(b.accepts(&yy, 5, ya, 1.0, &cfg) && !b.accepts(&oy, 2, oa, 1.0, &cfg));
        assert!(r.per_season(&yy, 5, &cfg) > c.per_season(&yy, 5, &cfg));
        // Need: a redundant player is not worth his ask; a hole pays above it.
        assert!(!b.accepts(&oy, 1, oa, 1.0 - cfg.redundant_cut, &cfg) && b.accepts(&oy, 1, money.salary(oa as f64 * 1.1), 1.0 + cfg.hole_bonus, &cfg));
        // Personalities.
        let pitcher = rostered.iter().find(|p| p.player.role == Role::SP && market.ask(p.player.id, &money) >= 3 * crate::money::MILLION).unwrap();
        let first = |g: Gm, p: &Person| g.yearly(&see(p), &d)[0];
        assert!((first(gm(Personality::PitchingFirst, Mode::Balanced), pitcher) / first(b, pitcher) - 1.15).abs() < 1e-9);
        assert_eq!(first(gm(Personality::PitchingFirst, Mode::Balanced), young) == first(b, young), !young.player.role.is_pitcher());
        assert!(first(gm(Personality::VeteranBuilder, Mode::Balanced), young) < first(b, young));
        assert!(gm(Personality::YouthBuilder, Mode::Balanced).worth(&see(young), &d) > b.worth(&see(young), &d));
        assert!(gm(Personality::VeteranBuilder, Mode::Balanced).worth(&see(old), &d) > b.worth(&see(old), &d));
        assert_eq!(gm(Personality::BigSpender, Mode::Balanced).offer(ya, &d), money.salary(ya as f64 * 1.1));
        assert_eq!(gm(Personality::Cheapskate, Mode::Balanced).offer(ya, &d), ya);
        assert_eq!(gm(Personality::Cheapskate, Mode::Balanced).budget(&money, &cfg).cap, 80 * crate::money::MILLION - cfg.cushion);
        assert_eq!(b.budget(&money, &cfg).cap, money.cap - cfg.cushion);

        // Need: the best at a role is worth more, a player below the club's places is worth less.
        assert_eq!(need(5.0, Role::C, &[4.0, 3.0, 2.0, 1.0], &cfg), 1.15);
        assert_eq!(need(2.5, Role::C, &[4.0, 3.0, 2.0, 1.0], &cfg), 1.0);
        assert_eq!(need(0.5, Role::C, &[4.0, 3.0, 2.0, 1.0], &cfg), 0.6);
        assert_eq!(need(0.5, Role::C, &[4.0, 3.0], &cfg), 1.0);
        assert_eq!(need(0.5, Role::C, &[], &cfg), 1.15);

        // During a season the record counts for the share that has been played.
        let (strength, pct) = ([3.0, 2.0, 1.0, 9.0, 8.0, 7.0], [0.4, 0.5, 0.6, 0.6, 0.5, 0.4]);
        let at = |share| modes_in_season(&strength, &pct, share, &[0, 0, 0, 1, 1, 1], &cfg);
        let (c, b, r) = (Mode::Contender, Mode::Balanced, Mode::Rebuilder);
        assert_eq!(at(0.1), [c, b, r, c, b, r]);
        assert_eq!(at(0.9), [r, b, c, c, b, r]);

        // Modes: a third of each league are contenders and a third rebuilders.
        let leagues: Vec<u8> = (0..30).map(|t| (t / 15) as u8).collect();
        let modes = pick_modes(&Lens::truth(&s.people, 1), &clubs, &leagues, &market, &model, &cfg);
        for lg in 0..2u8 {
            let of = |m: Mode| (0..30).filter(|t| leagues[*t] == lg && modes[*t] == m).count();
            assert_eq!((of(Mode::Contender), of(Mode::Balanced), of(Mode::Rebuilder)), (5, 5, 5));
        }
    }
}
