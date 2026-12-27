//! Signing a free agent during the season (league-spec §6.6 item 4): any club can sign one from
//! the pool at his last ask, for the rest of the season, with no bidding. Every club holds 46
//! contracts all season, so the club cuts a player in his place (§6.4): that player goes to the
//! pool and half of his contract stays on the club's cap.
//!
//! **The computer clubs** look at the pool once a week in the regular season, the club with the
//! worst record first. A general manager signs a free agent who fills a hole in his staff, or
//! who makes the club at least [`crate::gm::GmConfig::sign_gain`] Value runs better in what is left of the
//! season. The new man takes an active place. The man in that place goes down to the farm, and
//! the club releases the farm player it can best do without, or it releases the man himself.

use crate::farm::MoveError;
use crate::generate::GenConfig;
use crate::gm::Desk;
use crate::ledger::{Entry, Kind};
use crate::money::{Contract, Market, Money, MoneyError};
use crate::moves::{Man, men, side};
use crate::offseason::min_of;
use crate::player::{PlayerId, TeamId};
use crate::role::Role;
use crate::scout::Lens;
use crate::season::League;
use crate::value::ValueModel;

/// Why a signing is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignError {
    /// The season and the playoffs are over: the winter's free agency has its own rules.
    SeasonOver,
    /// He is not in the pool.
    NotFree,
    /// The player to cut is not on this club.
    NotOnClub,
    /// The cap would break.
    Cap { over: Money },
    /// The club would have too few or too many pitchers or hitters at one of its levels.
    Shape,
}

/// What a signing did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Signing {
    /// What he is paid this season.
    pub salary: Money,
    /// What stays on the club's cap for the player it cut, over all the seasons it owed him.
    pub dead_money: Money,
    /// He takes a place on the active roster (the player who was cut had one).
    pub active: bool,
}

/// A signing that a general manager wants: whom, whom he releases, and who leaves the active
/// roster for the new man.
struct Wanted {
    sign: PlayerId,
    cut: PlayerId,
    down: PlayerId,
}

impl League {
    /// Club `club` signs free agent `id` and cuts `cut`. The new player takes the other's place
    /// on the active roster or on the farm, and the standing orders of the club stay as they are
    /// around him. A refused signing changes nothing.
    pub fn sign_free_agent(
        &mut self,
        club: TeamId,
        id: PlayerId,
        cut: PlayerId,
    ) -> Result<Signing, SignError> {
        let c = club as usize;
        if self.season_over() {
            return Err(SignError::SeasonOver);
        }
        if !self.free_agents.contains(&id) {
            return Err(SignError::NotFree);
        }
        if !self.clubs.get(c).is_some_and(|ids| ids.contains(&cut)) {
            return Err(SignError::NotOnClub);
        }
        let mut next = self.clone();
        let least = self.money.min_salary;
        let salary = self.books.asks.get(&id).copied().unwrap_or(least);
        let active = self.active[c].contains(&cut);

        let books = &mut next.books;
        let dead_money = books
            .cut(club, cut, self.season)
            .map_err(|_| SignError::NotOnClub)?;
        next.clubs[c].retain(|x| *x != cut);
        let places = self.money.contracts;
        books
            .can_add(
                club,
                &next.clubs[c],
                salary,
                self.season,
                1,
                places,
                places,
                &self.money,
            )
            .map_err(|e| match e {
                MoneyError::Cap { over, .. } => SignError::Cap { over },
                _ => SignError::Shape,
            })?;
        let contract = Contract::new(salary, self.season, 1);
        books.sign(id, contract).map_err(|_| SignError::NotFree)?;
        books.asks.remove(&id);
        let teams = self.teams.len() as u16;
        let market = Market::new(&self.lens(), teams, &ValueModel::first(), &self.money);
        let ask = market.ask(cut, &self.money);
        let ask = self.money.dropped(ask, self.money.fa_rounds);
        books.asks.insert(cut, ask);
        next.clubs[c].push(id);
        next.free_agents.retain(|x| *x != id);
        next.free_agents.push(cut);
        next.pool_since.remove(&id);
        next.return_day.remove(&cut);
        if self.day > 0 {
            next.pool_since.insert(cut, self.day);
        }

        let pitchers = next.clubs[c]
            .iter()
            .filter(|x| self.people[*x].player.role.is_pitcher())
            .count();
        let least = self.trade_cfg.min_kind;
        if pitchers < least || next.clubs[c].len() - pitchers < least {
            return Err(SignError::Shape);
        }
        next.replace_player(club, id, cut, active)
            .map_err(|_| SignError::Shape)?;
        let day = self.next_day();
        next.ledger.extend([
            Entry::contract(day, club, id, Kind::Signed, &contract),
            Entry::leaves(day, club, cut, Kind::Released, dead_money),
        ]);
        *self = next;
        Ok(Signing {
            salary,
            dead_money,
            active,
        })
    }

    /// The free agent whom the general manager of `club` wants most this week, but for those he
    /// cannot get (`passed`).
    fn wanted_signing(
        &self,
        club: TeamId,
        passed: &[PlayerId],
        model: &ValueModel,
        lens: &Lens,
        desk: &Desk,
    ) -> Option<Wanted> {
        let (c, cfg) = (club as usize, &self.gm_cfg);
        let (mut active, farm): (Vec<Man>, Vec<Man>) = men(lens, club, &self.clubs[c], model)
            .into_iter()
            .partition(|m| self.active[c].contains(&m.id()));
        let now = side(&active, model, cfg)?;
        let days = f64::from(self.schedule.days.max(1));
        let left = 1.0 - f64::from(self.day) / days;
        let mut pool = men(lens, club, &self.free_agents, model);
        pool.sort_by(|a, b| b.value().total_cmp(&a.value()).then(a.id().cmp(&b.id())));
        let gm = self.gms[c];
        let worth = |id: PlayerId| gm.worth(&lens.view(club, id), desk);
        // The holes that stay, how good the club is then, who signs and who goes down for him.
        let mut best: Option<(usize, f64, Man, Man)> = None;
        for role in Role::ALL {
            let of_role = pool.iter().filter(|m| m.rated.role == role);
            let looked_at = of_role.take(cfg.sign_look);
            for new in looked_at.filter(|m| !passed.contains(&m.id())) {
                for d in 0..active.len() {
                    let down = active[d];
                    if down.pitches() != new.pitches() {
                        continue;
                    }
                    active[d] = *new;
                    let then = side(&active, model, cfg);
                    active[d] = down;
                    let Some(then) = then else { continue };
                    let fills = then.holes < now.holes;
                    let gains =
                        then.holes == now.holes && (then.worth - now.worth) * left >= cfg.sign_gain;
                    if (fills || gains)
                        && best.is_none_or(|b| (then.holes, -then.worth) < (b.0, -b.1))
                    {
                        best = Some((then.holes, then.worth, *new, down));
                    }
                }
            }
        }
        let (holes, _, new, down) = best?;
        // Whom he releases: of the farm and the man who goes down, the one worth the least to
        // him (his mode says how much the years to come count). Each role keeps its least.
        let club_men = || active.iter().chain(&farm);
        let count = |role: Role| club_men().filter(|m| m.rated.role == role).count();
        let spare = |m: &Man| {
            let role = m.rated.role;
            let owed = self.books.contracts.get(&m.id());
            let owed = owed.map_or(0, |k| k.dead_money(self.season));
            m.pitches() == new.pitches()
                && owed <= cfg.sign_dead
                && (role == new.rated.role || count(role) > min_of(role))
        };
        let cut = farm
            .iter()
            .chain([&down])
            .filter(|m| spare(m))
            .map(|m| (worth(m.id()), m.id()))
            .min_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1)))?;
        // He never gives up the better player for the years to come, but to fill a hole.
        (holes < now.holes || worth(new.id()) > cut.0).then_some(Wanted {
            sign: new.id(),
            cut: cut.1,
            down: down.id(),
        })
    }

    /// The week's signings of every club that the computer runs, the club with the worst record
    /// first, at most one each. The owner's own club signs only whom he signs.
    pub(crate) fn cpu_signings(&mut self) {
        let model = self.stat_model();
        let mut clubs: Vec<TeamId> = (0..self.clubs.len() as TeamId)
            .filter(|t| self.my_club != Some(*t))
            .collect();
        let pct = |t: TeamId| self.records[t as usize].pct();
        clubs.sort_by(|a, b| pct(*a).total_cmp(&pct(*b)).then(a.cmp(b)));
        let (gm_cfg, money, generator) = (self.gm_cfg, self.money, GenConfig::default());
        let mut clubs = clubs.into_iter().peekable();
        while clubs.peek().is_some() {
            // One look at the league serves until a club signs a man.
            let next = {
                let lens = self.lens();
                let market = Market::new(&lens, self.teams.len() as u16, &model, &money);
                let desk = Desk {
                    market: &market,
                    generator: &generator,
                    model: &model,
                    money: &money,
                    cfg: &gm_cfg,
                    season: self.season,
                };
                clubs.by_ref().find_map(|club| {
                    // A signing that the club cannot pay for, or that leaves a level without
                    // its shape, is not made: he looks at the next man.
                    let mut passed = Vec::new();
                    loop {
                        let wanted = self.wanted_signing(club, &passed, &model, &lens, &desk)?;
                        let next = self.with_signing(club, &wanted);
                        if next.is_some() {
                            break next;
                        }
                        passed.push(wanted.sign);
                    }
                })
            };
            if let Some(next) = next {
                *self = next;
            }
        }
    }

    /// The league after `club` makes the signing that it wants. None: the rules refuse it.
    fn with_signing(&self, club: TeamId, w: &Wanted) -> Option<League> {
        let mut next = self.clone();
        // His own budget is under the league's cap (§7.3).
        next.money = self.gms[club as usize].budget(&self.money, &self.gm_cfg);
        next.sign_free_agent(club, w.sign, w.cut).ok()?;
        if w.cut != w.down {
            next.swap_levels(club, w.sign, w.down).ok()?;
        }
        next.money = self.money;
        Some(next)
    }

    /// Put `id` in the place that `cut` leaves at his level, and set that level's orders.
    fn replace_player(
        &mut self,
        club: TeamId,
        id: PlayerId,
        cut: PlayerId,
        active: bool,
    ) -> Result<(), MoveError> {
        let c = club as usize;
        if active {
            self.active[c].retain(|x| *x != cut);
            self.active[c].push(id);
            self.active[c].sort_unstable();
        }
        if !self.levels_whole(club) {
            return Err(MoveError::ActiveShape);
        }
        let model = ValueModel::first();
        let before = self.lineups[c].clone();
        let farm = self.farm_players(club);
        let (big, small) = {
            let lens = self.lens();
            let auto = |ids: &[PlayerId]| {
                crate::lineup::auto_lineup_seen(&lens, club, ids, &model)
                    .ok_or(MoveError::ActiveShape)
            };
            (auto(&self.active[c])?, auto(&farm)?)
        };
        let farm_before = std::mem::replace(&mut self.farm.lineups[c], small);
        self.lineups[c] = big;
        self.rank_with_splits(std::iter::once(c), &model);
        if active {
            self.farm.lineups[c] = farm_before;
            let auto = self.lineups[c].clone();
            self.lineups[c] = before.after_call_up(&self.people, id, cut, auto);
        } else {
            self.lineups[c] = before;
        }
        Ok(())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::gm::Mode;
    use crate::statbook::Level;
    use bb_math::KeyedRng;
    use std::collections::BTreeMap;

    /// Made-up results for one day of a league, so that a season takes seconds: each regular
    /// gets the plate appearances or outs of a game, and his results follow his true Value and
    /// luck.
    pub(crate) fn made_up_day(l: &mut League, rng: &mut KeyedRng) {
        let model = ValueModel::first();
        let level: BTreeMap<Role, f64> = Role::ALL
            .iter()
            .map(|role| {
                let all: Vec<f64> = (l.active.iter().flatten())
                    .map(|id| &l.people[id])
                    .filter(|p| p.player.role == *role)
                    .map(|p| p.value(&model))
                    .collect();
                (*role, all.iter().sum::<f64>() / all.len().max(1) as f64)
            })
            .collect();
        let over = |l: &League, id: PlayerId| {
            let p = &l.people[&id];
            p.value(&model) - level[&p.player.role]
        };
        let day = l.day + 1;
        let games: Vec<_> = (l.schedule.games_on(day).iter())
            .map(|g| (g.home, g.away))
            .collect();
        for (home, away) in games {
            let mut runs = [0.0; 2];
            for (side, t) in [home, away].into_iter().enumerate() {
                let line = l.lineups[t as usize].clone();
                let turn = l.records[t as usize];
                let n = (turn.w + turn.l) as usize;
                for (slot, id) in line.order.iter().enumerate() {
                    // The hits of a hitter who is worth `x` runs more in a season of 650.
                    let x = over(l, *id) / model.hitter_scale / 650.0 / 0.74;
                    let b = l.book.now[Level::Big as usize]
                        .bat
                        .entry((*id, t))
                        .or_default();
                    let pa = if slot < 4 { 5 } else { 4 };
                    b.g += 1;
                    b.pa += pa;
                    for _ in 0..pa {
                        let u = rng.uniform();
                        if u < 0.085 {
                            b.bb += 1;
                            continue;
                        }
                        b.ab += 1;
                        if u < 0.305 {
                            b.k += 1;
                        } else if u < 0.335 {
                            b.h += 1;
                            b.hr += 1;
                        } else if u < 0.380 {
                            b.h += 1;
                            b.d2 += 1;
                        } else if u < 0.525 + x {
                            b.h += 1;
                        }
                    }
                    l.stats.bat.entry(*id).or_default().pa += pa;
                    runs[side] += over(l, *id) / model.hitter_scale / 162.0;
                }
                let mut staff = vec![(line.rotation[n % line.rotation.len()], 17, 540.0)];
                let bullpen: Vec<PlayerId> = (l.active[t as usize].iter().copied())
                    .filter(|id| l.people[id].player.role == Role::RP)
                    .collect();
                staff.extend((0..4).filter_map(|k| {
                    let id = bullpen.get((n * 4 + k) % bullpen.len().max(1))?;
                    Some((*id, 3, 190.0))
                }));
                for (id, outs, season) in staff {
                    let x = over(l, id) / season / 0.74 / 1.4;
                    let p = l.book.now[Level::Big as usize]
                        .pit
                        .entry((id, t))
                        .or_default();
                    p.g += 1;
                    p.outs += outs;
                    let (mut got, mut value) = (0, 0.0);
                    while got < outs {
                        p.bf += 1;
                        let u = rng.uniform();
                        if u < 0.085 {
                            p.bb += 1;
                            value += 0.31;
                        } else if u < 0.305 + x / 2.0 {
                            p.k += 1;
                            got += 1;
                            value -= 0.27;
                        } else if u < 0.335 {
                            p.h += 1;
                            p.hr += 1;
                            value += 1.4;
                        } else if u < 0.525 - x / 2.0 {
                            p.h += 1;
                            value += 0.55;
                        } else {
                            got += 1;
                            value -= 0.27;
                        }
                    }
                    let r = (f64::from(outs) * 0.17 + value + rng.uniform()).max(0.0) as u32;
                    p.r += r;
                    p.er += r;
                    l.stats.pit.entry(id).or_default().outs += outs;
                    runs[1 - side] -= over(l, id) / season * f64::from(outs);
                }
            }
            let won = rng.uniform() < 1.0 / (1.0 + (-(runs[0] - runs[1]) / 2.4).exp());
            let (w, lost) = if won { (home, away) } else { (away, home) };
            l.records[w as usize].w += 1;
            l.records[lost as usize].l += 1;
            l.wins[w as usize][lost as usize] += 1;
        }
        l.day = day;
    }

    /// The clubs' first morning in several leagues: each signing makes the club better in the
    /// eyes of its general manager, keeps every rule, and is on the list with its terms.
    #[test]
    fn the_computer_clubs_sign_better_men_and_keep_the_rules() {
        let mut made = 0;
        for seed in 1..=6 {
            let mut l = League::new(seed, 12, 12).unwrap();
            l.my_club = Some(3);
            let before = l.clone();
            l.cpu_signings();
            made += l.ledger.len() / 2;
            assert_eq!(l.clubs[3], before.clubs[3], "seed {seed}");
            let model = l.stat_model();
            let (mut signed_by, mut let_go) = (Vec::new(), Vec::new());
            for two in l.ledger.chunks(2) {
                let (new, cut) = (two[0], two[1]);
                let t = new.club;
                let c = t as usize;
                assert_eq!((new.kind, cut.kind), (Kind::Signed, Kind::Released));
                assert_eq!((new.day, cut.day, cut.club), (1, 1, t));
                assert!(!signed_by.contains(&t), "two men in a week");
                signed_by.push(t);
                // A man whom another club released this morning is free too.
                assert!(before.free_agents.contains(&new.player) || let_go.contains(&new.player));
                let_go.push(cut.player);
                assert!(l.active[c].contains(&new.player));
                assert_eq!(l.books.contracts[&new.player].salary, new.money);
                assert!(
                    l.free_agents.contains(&cut.player) || {
                        // Another club can have signed him since.
                        l.clubs.iter().flatten().any(|id| *id == cut.player)
                    }
                );
                assert_eq!(l.clubs[c].len(), 46);
                assert!(l.levels_whole(t));
                assert!(l.books.holds(t, &l.clubs[c], 1, 46, &l.money));
                assert!(cut.money <= l.gm_cfg.sign_dead);
                // As the club read them all that morning: it reads a man a little sharper, for
                // better or worse, once he is its own.
                let of = |x: &League| {
                    let men = men(&before.lens(), t, &x.active[c], &model);
                    side(&men, &model, &l.gm_cfg).unwrap()
                };
                let (was, is) = (of(&before), of(&l));
                assert!(is.holes <= was.holes);
                assert!(is.holes < was.holes || is.worth > was.worth, "seed {seed}");
            }
            // He who waits a week has not changed his mind.
            let mut again = l.clone();
            again.gm_cfg.sign_gain = f64::INFINITY;
            again.cpu_signings();
            assert_eq!(again.ledger.len(), l.ledger.len(), "a hole is left");
        }
        assert!(made > 0);
    }

    /// A club with one catcher in the whole organization signs one, whatever he is worth.
    #[test]
    fn a_club_without_a_second_catcher_signs_one() {
        let mut found = 0;
        for seed in 1..=60 {
            if found == 3 {
                break;
            }
            let mut l = League::new(seed, 4, 12).unwrap();
            // Only a hole can make a signing.
            l.gm_cfg.sign_gain = f64::INFINITY;
            let catcher = |l: &League, id: &PlayerId| l.people[id].player.role == Role::C;
            if !l.free_agents.iter().any(|id| catcher(&l, id)) {
                continue;
            }
            found += 1;
            let others: Vec<PlayerId> = (l.clubs[0].iter().copied())
                .filter(|id| catcher(&l, id))
                .skip(1)
                .collect();
            for id in others {
                l.people.get_mut(&id).unwrap().player.role = Role::LF;
            }
            let count = |l: &League| l.active[0].iter().filter(|id| catcher(l, id)).count();
            assert!(count(&l) < 2);
            l.cpu_signings();
            let signed = |x: &&Entry| x.club == 0 && x.kind == Kind::Signed;
            let new = l.ledger.iter().find(signed).expect("nobody signed").player;
            assert!(catcher(&l, &new) && l.active[0].contains(&new));
            assert!(l.levels_whole(0));
        }
        assert!(found > 0, "no pool had a catcher");
    }

    /// Each club looks at where it stands once, some weeks before the last day for trades. A
    /// season too short for that has no such day.
    #[test]
    fn the_general_managers_pick_their_plans_again_before_the_deadline() {
        let mut l = League::new(3, 30, 162).unwrap();
        let day = l.plan_day().unwrap();
        let deadline = l.trade_cfg.deadline(l.schedule.days);
        assert_eq!(day % l.trade_cfg.week_days, 0);
        assert!((14..=35).contains(&(deadline - day)), "{day} of {deadline}");
        assert_eq!(League::new(3, 2, 3).unwrap().plan_day(), None);

        // The clubs with the best records of each league go for it now, the worst ones build,
        // unless their rosters say something else.
        l.day = day;
        for (t, r) in l.records.iter_mut().enumerate() {
            (r.w, r.l) = (40 + t as u32 % 15 * 2, 70 - t as u32 % 15 * 2);
        }
        l.pick_plans();
        for league in 0..2 {
            let of = |m: Mode| {
                let clubs = l.teams.iter().filter(|t| t.league == league);
                let pct: Vec<f64> = clubs
                    .map(|t| t.id as usize)
                    .filter(|t| l.gms[*t].mode == m)
                    .map(|t| l.records[t].pct())
                    .collect();
                assert_eq!(pct.len(), 5);
                pct.iter().sum::<f64>() / 5.0
            };
            assert!(of(Mode::Contender) > of(Mode::Balanced));
            assert!(of(Mode::Balanced) > of(Mode::Rebuilder));
        }
    }

    /// A season with made-up results: how often the computer clubs trade, sign and change their
    /// plans, and who truly gains. `cargo test -p bb_league --lib signing::tests::measure --
    /// --ignored --nocapture`; `SEEDS`, `GAIN` and `PLAN` change the
    /// numbers, and `TRADES=0` leaves out the trades, which take most of the time.
    #[test]
    #[ignore]
    fn measure() {
        let env = |k: &str| std::env::var(k).ok().and_then(|v| v.parse::<f64>().ok());
        let seeds = env("SEEDS").unwrap_or(4.0) as u64;
        let each = |seed: u64| {
            let mut l = League::new(seed, 30, 162).unwrap();
            l.gm_cfg.sign_gain = env("GAIN").unwrap_or(l.gm_cfg.sign_gain);
            l.gm_cfg.plan_share = env("PLAN").unwrap_or(l.gm_cfg.plan_share);
            let mut rng = crate::stream::rng(seed, bb_math::Purpose::TieBreak, 77, 0, 0);
            let model = ValueModel::first();
            let truth = |l: &League, t: TeamId| {
                let lens = Lens::truth(&l.people, l.season);
                let men = men(&lens, t, &l.active[t as usize], &model);
                side(&men, &model, &l.gm_cfg).unwrap().worth
            };
            let (mut gains, mut days, mut changed) = (Vec::new(), Vec::new(), 0);
            let mut trades = (0, 0);
            while l.day < l.schedule.days {
                if l.day.is_multiple_of(l.trade_cfg.week_days) {
                    if l.plan_day() == Some(l.day) {
                        let was: Vec<Mode> = l.gms.iter().map(|g| g.mode).collect();
                        l.pick_plans();
                        changed = was
                            .iter()
                            .zip(&l.gms)
                            .filter(|(a, g)| **a != g.mode)
                            .count();
                        trades.0 = l.trades.len();
                    }
                    if env("TRADES") != Some(0.0) && l.trade_window_open() {
                        l.cpu_trades();
                    }
                    let (before, n) = (l.clone(), l.ledger.len());
                    l.cpu_signings();
                    for x in l.ledger[n..].iter().filter(|x| x.kind == Kind::Signed) {
                        gains.push(truth(&l, x.club) - truth(&before, x.club));
                        days.push(l.day);
                    }
                }
                l.cpu_moves();
                made_up_day(&mut l, &mut rng);
            }
            trades.1 = l.trades.len() - trades.0;
            let up = gains.iter().filter(|g| **g > 0.0).count();
            println!(
                "seed {seed}: {} trades before the plans and {} after, {changed} clubs changed their plan; {} call-ups; {} signings on days {days:?}, {up} truly better, {:+.1} Value runs a season each",
                trades.0,
                trades.1,
                l.moves.len(),
                gains.len(),
                gains.iter().sum::<f64>() / gains.len().max(1) as f64
            );
            let pct: Vec<f64> = l.records.iter().map(|r| r.pct()).collect();
            let of = |m: Mode| {
                let v: Vec<f64> = (l.gms.iter().zip(&pct))
                    .filter(|x| x.0.mode == m)
                    .map(|x| *x.1)
                    .collect();
                v.iter().sum::<f64>() / v.len().max(1) as f64
            };
            println!(
                "  final records: contenders {:.3}, balanced {:.3}, rebuilders {:.3}",
                of(Mode::Contender),
                of(Mode::Balanced),
                of(Mode::Rebuilder)
            );
        };
        std::thread::scope(|s| {
            for seed in 1..=seeds {
                s.spawn(move || each(seed));
            }
        });
    }
}
