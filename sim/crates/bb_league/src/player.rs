//! A league player: who he is, and the career that was fixed when he was made
//! (league-spec §4.1, §4.2, §4.5). His true attributes and his blueprint are separate rows from
//! his identity (§4.5): a scouting view never needs them (§8).

use crate::attr::{ATTR_COUNT, Attrs};
use crate::role::Role;
use bb_agents::swing::StanceStyle;
use bb_game::roster::NameOrigin;
use bb_observe::{Bats, Hand, PitchType};

/// Assigned in creation order, never reused (data-formats §2.1).
pub type PlayerId = u32;
pub type TeamId = u16;

/// The type about half of the players lean to (league-spec §4.1 step 6). **Append-only.**
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum Archetype {
    None = 0,
    Slugger = 1,
    ContactHitter = 2,
    Burner = 3,
    GloveMan = 4,
    PowerArm = 5,
    /// "Command lefty" when he throws left; the same lean for a right-hander.
    CommandArm = 6,
    Sinkerballer = 7,
}

impl Archetype {
    pub fn name(self, throws: Hand) -> &'static str {
        match self {
            Archetype::None => "",
            Archetype::Slugger => "slugger",
            Archetype::ContactHitter => "contact hitter",
            Archetype::Burner => "burner",
            Archetype::GloveMan => "glove man",
            Archetype::PowerArm => "power arm",
            Archetype::CommandArm => {
                if throws == Hand::Left {
                    "command lefty"
                } else {
                    "command righty"
                }
            }
            Archetype::Sinkerballer => "sinkerballer",
        }
    }
}

/// A free agent's personality preferences (league-spec §6.6, L13): a set of up to two. They
/// change prices only, never the physics (D1).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Traits(pub u8);

impl Traits {
    pub const WINNER: u8 = 1;
    pub const LOYAL: u8 = 2;
    pub const STARTER: u8 = 4;

    pub fn has(self, t: u8) -> bool {
        self.0 & t != 0
    }
    pub fn count(self) -> u32 {
        self.0.count_ones()
    }
    pub fn names(self) -> Vec<&'static str> {
        [(Self::WINNER, "Winner"), (Self::LOYAL, "Loyal"), (Self::STARTER, "Starter")].iter().filter(|(b, _)| self.has(*b)).map(|(_, n)| *n).collect()
    }
}

/// One pitch of a pitcher's arsenal: its type (the shape is the type's template,
/// `PitchDef::template`) and how often he throws it by count group (ahead, even, behind, two
/// strikes), as the game takes it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pitch {
    pub ty: PitchType,
    pub usage: [f64; 4],
}

/// Who a player is. Fixed at creation.
#[derive(Clone, Debug, PartialEq)]
pub struct Player {
    pub id: PlayerId,
    pub role: Role,
    /// The first season he could play: the one his draft class was made for.
    pub class_season: i32,
    /// His age in `class_season`, 18–22.
    pub draft_age: u8,
    pub origin: NameOrigin,
    pub given: &'static str,
    pub family: &'static str,
    /// What his uniform number is made from, 1–99 ([`Player::wants_number`]).
    pub number_draw: u8,
    pub throws: Hand,
    pub bats: Bats,
    pub archetype: Archetype,
    pub traits: Traits,
    /// Empty for a hitter (no two-way players, §4.1 step 7).
    pub arsenal: Vec<Pitch>,
    pub stance: StanceStyle,
}

impl Player {
    pub fn full_name(&self) -> String {
        format!("{} {}", self.given, self.family)
    }

    /// His age in `season`.
    pub fn age(&self, season: i32) -> i32 {
        self.draft_age as i32 + (season - self.class_season)
    }
}

/// The career fixed at creation (league-spec §4.2, L9): nothing is rolled after this.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blueprint {
    /// His peak value in each attribute, physical units.
    pub peak: Attrs,
    /// How far below his peak he is at 18, grade points (0: the attribute is not aged).
    pub gap: [f64; ATTR_COUNT],
    /// He peaks this many years late (negative: early), −2 to 2.
    pub bloom: f64,
    /// His decline's speed, 0.7 (slow) to 1.3 (fast).
    pub longevity: f64,
}

/// Canonical bytes for digests and the "same seed, same players, byte for byte" test
/// (league-spec §4.4): fixed field order, little-endian, floats by their bits.
pub struct Enc(pub Vec<u8>);

impl Enc {
    pub fn new() -> Self {
        Enc(Vec::new())
    }
    pub fn u8(&mut self, v: u8) {
        self.0.push(v);
    }
    pub fn u16(&mut self, v: u16) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    pub fn u32(&mut self, v: u32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    pub fn i32(&mut self, v: i32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    pub fn u64(&mut self, v: u64) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    pub fn f64(&mut self, v: f64) {
        self.0.extend_from_slice(&v.to_bits().to_le_bytes());
    }
    pub fn str(&mut self, s: &str) {
        self.u32(s.len() as u32);
        self.0.extend_from_slice(s.as_bytes());
    }
    pub fn bytes(&mut self, b: &[u8]) {
        self.0.extend_from_slice(b);
    }
    /// BLAKE3 of everything written so far.
    pub fn digest(&self) -> blake3::Hash {
        blake3::hash(&self.0)
    }
}

impl Default for Enc {
    fn default() -> Self {
        Self::new()
    }
}

pub fn hand_code(h: Hand) -> u8 {
    match h {
        Hand::Left => 0,
        Hand::Right => 1,
    }
}

pub fn bats_code(b: Bats) -> u8 {
    match b {
        Bats::Left => 0,
        Bats::Right => 1,
        Bats::Switch => 2,
    }
}

impl Player {
    /// The uniform number he asks for, 1–99 (a club gives him the nearest free one).
    pub fn wants_number(&self) -> u8 {
        crate::shirts::wants(self.role, self.number_draw, self.id)
    }

    pub fn encode(&self, e: &mut Enc) {
        e.u32(self.id);
        e.u8(self.role as u8);
        e.i32(self.class_season);
        e.u8(self.draft_age);
        e.u8(self.origin as u8);
        e.str(self.given);
        e.str(self.family);
        e.u8(self.number_draw);
        e.u8(hand_code(self.throws));
        e.u8(bats_code(self.bats));
        e.u8(self.archetype as u8);
        e.u8(self.traits.0);
        e.u8(self.arsenal.len() as u8);
        for p in &self.arsenal {
            e.u8(p.ty as u8);
            p.usage.iter().for_each(|u| e.f64(*u));
        }
        let s = &self.stance;
        for v in [
            s.stance_knob_x,
            s.stance_knob_y,
            s.stance_knob_z_frac,
            s.stance_elev,
            s.stance_azim,
            s.launch_knob_x,
            s.launch_knob_y,
            s.launch_knob_z_frac,
            s.launch_elev,
            s.launch_azim,
            s.finish_knob_x,
            s.finish_knob_y,
            s.finish_knob_z_frac,
            s.finish_elev,
            s.finish_azim,
            s.follow_s,
        ] {
            e.f64(v);
        }
    }
}

impl Attrs {
    pub fn encode(&self, e: &mut Enc) {
        self.0.iter().for_each(|v| e.f64(*v));
    }
}

impl Blueprint {
    pub fn encode(&self, e: &mut Enc) {
        self.peak.encode(e);
        self.gap.iter().for_each(|v| e.f64(*v));
        e.f64(self.bloom);
        e.f64(self.longevity);
    }
}
