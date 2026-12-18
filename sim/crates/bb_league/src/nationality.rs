//! Player nationality (observations "General" A; data-formats §2.4, league-spec L2).
//!
//! A player's name comes from one of the game's four name pools (`NameOrigin`, stored in
//! the event log and in saves, append-only). A **nationality** refines that pool: the English
//! pool serves the United States, Canada and Australia; the Spanish pool the Spanish-speaking
//! countries; the Japanese and Korean pools one country each. Nationality is a pure function
//! of `(stream seed, player id, name pool)`: it draws on its own facet (5) of the
//! `PlayerIdentity` stream, so no existing draw, name, saved league or event log changes, and
//! nothing new is stored. The name is, by construction, one of his nationality's pool: a
//! nationality only ever picks from the pool its name came from.
//!
//! Shares are estimates [E], roughly the foreign-born mix of MLB opening-day rosters
//! (about 72% US-born; no source cited here, tune freely). They sum to each pool's weight in
//! `NAME_POOLS` (0.62 English, 0.28 Spanish, 0.06 Japanese, 0.04 Korean) so the whole
//! mix is: US .58, Canada .02, Australia .02 (English); Dominican Republic .11, Venezuela
//! .07, Cuba .03, Puerto Rico .03, Mexico .02, Panama .01, Colombia .01 (Spanish); Japan .06;
//! South Korea .04. Taiwan, Curacao and other nationalities need new name pools, which need
//! new `NameOrigin` values (an edit of `bb_game::roster`); until then they are not drawn.

use crate::player::PlayerId;
use crate::stream::{rng, weighted};
use bb_game::roster::NameOrigin;
use bb_math::Purpose;

/// Where a player is from. Not stored: derive it with [`nationality`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Nationality {
    UnitedStates,
    Canada,
    Australia,
    DominicanRepublic,
    Venezuela,
    Cuba,
    PuertoRico,
    Mexico,
    Panama,
    Colombia,
    Japan,
    SouthKorea,
}

impl Nationality {
    pub const ALL: [Nationality; 12] = [
        Nationality::UnitedStates,
        Nationality::Canada,
        Nationality::Australia,
        Nationality::DominicanRepublic,
        Nationality::Venezuela,
        Nationality::Cuba,
        Nationality::PuertoRico,
        Nationality::Mexico,
        Nationality::Panama,
        Nationality::Colombia,
        Nationality::Japan,
        Nationality::SouthKorea,
    ];

    /// The name pool his names come from.
    pub fn origin(self) -> NameOrigin {
        use Nationality::*;
        match self {
            UnitedStates | Canada | Australia => NameOrigin::English,
            DominicanRepublic | Venezuela | Cuba | PuertoRico | Mexico | Panama | Colombia => NameOrigin::Spanish,
            Japan => NameOrigin::Japanese,
            SouthKorea => NameOrigin::Korean,
        }
    }

    pub fn name(self) -> &'static str {
        use Nationality::*;
        match self {
            UnitedStates => "United States",
            Canada => "Canada",
            Australia => "Australia",
            DominicanRepublic => "Dominican Republic",
            Venezuela => "Venezuela",
            Cuba => "Cuba",
            PuertoRico => "Puerto Rico",
            Mexico => "Mexico",
            Panama => "Panama",
            Colombia => "Colombia",
            Japan => "Japan",
            SouthKorea => "South Korea",
        }
    }

    /// Share of all players [E]; the shares of one pool's nationalities sum to its weight.
    pub fn share(self) -> f64 {
        use Nationality::*;
        match self {
            UnitedStates => 0.58,
            Canada => 0.02,
            Australia => 0.02,
            DominicanRepublic => 0.11,
            Venezuela => 0.07,
            Cuba => 0.03,
            PuertoRico => 0.03,
            Mexico => 0.02,
            Panama => 0.01,
            Colombia => 0.01,
            Japan => 0.06,
            SouthKorea => 0.04,
        }
    }
}

/// The facet of the `PlayerIdentity` stream that holds the nationality draw (0–4 are taken
/// by the generator).
const FACET_NATIONALITY: u16 = 5;

/// The nationality of player `id` whose name came from `origin`, under the league's stream
/// seed `stream`. Pure: the same inputs always give the same answer.
pub fn nationality(stream: u64, id: PlayerId, origin: NameOrigin) -> Nationality {
    let options: Vec<Nationality> = Nationality::ALL.iter().copied().filter(|n| n.origin() == origin).collect();
    let weights: Vec<f64> = options.iter().map(|n| n.share()).collect();
    let mut r = rng(stream, Purpose::PlayerIdentity, id, FACET_NATIONALITY, 0);
    options[weighted(&mut r, &weights)]
}

/// The origin of a stored name-origin byte (event log, save), or `None` for a value this
/// build does not know (a later build's pool): readers must treat that as "unknown", not panic.
pub fn origin_from_byte(b: u8) -> Option<NameOrigin> {
    Some(match b {
        1 => NameOrigin::English,
        2 => NameOrigin::Spanish,
        3 => NameOrigin::Japanese,
        4 => NameOrigin::Korean,
        _ => return None,
    })
}
