//! A player's generated role (league-spec §4.1 step 1). The role is a label and a set of
//! means; it is not a rule on the field (§3.1: anyone plays anywhere).

/// **Append-only:** stored in saves.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum Role {
    SP = 0,
    RP = 1,
    C = 2,
    B1 = 3,
    B2 = 4,
    B3 = 5,
    SS = 6,
    LF = 7,
    CF = 8,
    RF = 9,
}

pub const ROLE_COUNT: usize = 10;

impl Role {
    pub const ALL: [Role; ROLE_COUNT] = [Role::SP, Role::RP, Role::C, Role::B1, Role::B2, Role::B3, Role::SS, Role::LF, Role::CF, Role::RF];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn is_pitcher(self) -> bool {
        matches!(self, Role::SP | Role::RP)
    }

    /// His fielding position in the scorer's numbering, 1–9 (data-formats §2.1).
    pub fn position(self) -> u8 {
        match self {
            Role::SP | Role::RP => 1,
            Role::C => 2,
            Role::B1 => 3,
            Role::B2 => 4,
            Role::B3 => 5,
            Role::SS => 6,
            Role::LF => 7,
            Role::CF => 8,
            Role::RF => 9,
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Role::SP => "SP",
            Role::RP => "RP",
            Role::C => "C",
            Role::B1 => "1B",
            Role::B2 => "2B",
            Role::B3 => "3B",
            Role::SS => "SS",
            Role::LF => "LF",
            Role::CF => "CF",
            Role::RF => "RF",
        }
    }
}

/// How many of each role a full club of 46 holds (league-spec §5.6 item 4): 23 pitchers and
/// 23 hitters. The split of the 23 pitchers into 14 starters and 9 relievers [E] follows the
/// role shares of §4.1 (30% and 20% of a class).
pub const CLUB_SHAPE: [u8; ROLE_COUNT] = [14, 9, 4, 2, 3, 3, 3, 2, 3, 3];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_club_is_23_pitchers_and_23_hitters() {
        let p: u32 = Role::ALL.iter().filter(|r| r.is_pitcher()).map(|r| CLUB_SHAPE[r.index()] as u32).sum();
        let h: u32 = Role::ALL.iter().filter(|r| !r.is_pitcher()).map(|r| CLUB_SHAPE[r.index()] as u32).sum();
        assert_eq!((p, h), (23, 23));
        for (i, r) in Role::ALL.iter().enumerate() {
            assert_eq!(r.index(), i);
        }
    }
}
