//! The list of what the clubs do with contracts (league-spec §9.3 item 9): who signed, who was
//! released and what he still costs, who was kept, let go or drafted. Trades and call-ups have
//! lists of their own ([`crate::trade::TradeRecord`], [`crate::moves::Move`]).

use crate::money::{Contract, Money};
use crate::player::{Enc, PlayerId, TeamId};

/// **Append-only** (saved by number).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Kind {
    /// A free agent, or in the winter an undrafted player, joined the club.
    Signed = 0,
    /// The club released him before his contract ended.
    Released = 1,
    /// His contract ended and the club gave him a new one.
    Kept = 2,
    /// His contract ended and the club did not keep him.
    LetGo = 3,
    Drafted = 4,
}

impl Kind {
    pub const ALL: [Kind; 5] = [
        Kind::Signed,
        Kind::Released,
        Kind::Kept,
        Kind::LetGo,
        Kind::Drafted,
    ];

    pub fn name(self) -> &'static str {
        ["signed", "released", "kept", "let go", "drafted"][self as usize]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    /// The first league day that it counts for. 0: the winter before the season.
    pub day: u16,
    pub club: TeamId,
    pub player: PlayerId,
    pub kind: Kind,
    /// His salary for a season under a new contract; for a released player, all that stays on
    /// the club's cap for him.
    pub money: Money,
    /// The seasons of a new contract.
    pub years: u8,
}

impl Entry {
    /// `club` and `player` agree on `contract`.
    pub fn contract(day: u16, club: TeamId, player: PlayerId, kind: Kind, c: &Contract) -> Entry {
        Entry {
            day,
            club,
            player,
            kind,
            money: c.salary,
            years: c.years,
        }
    }

    /// `player` leaves `club`, which still pays `money` for him.
    pub fn leaves(day: u16, club: TeamId, player: PlayerId, kind: Kind, money: Money) -> Entry {
        Entry {
            day,
            club,
            player,
            kind,
            money,
            years: 0,
        }
    }

    pub fn encode(&self, e: &mut Enc) {
        e.u16(self.day);
        e.u16(self.club);
        e.u32(self.player);
        e.u8(self.kind as u8);
        e.u32(self.money);
        e.u8(self.years);
    }
}
