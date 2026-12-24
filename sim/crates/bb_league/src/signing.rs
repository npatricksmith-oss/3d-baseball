//! Signing a free agent during the season (league-spec §6.6 item 4): any club can sign one from
//! the pool at his last ask, for the rest of the season, with no bidding. Every club holds 46
//! contracts all season, so the club cuts a player in his place (§6.4): that player goes to the
//! pool and half of his contract stays on the club's cap.

use crate::farm::MoveError;
use crate::money::{Contract, Market, Money, MoneyError};
use crate::player::{PlayerId, TeamId};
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
        *self = next;
        Ok(Signing {
            salary,
            dead_money,
            active,
        })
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
