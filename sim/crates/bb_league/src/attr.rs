//! The attributes of a league player and their scales (league-spec §4, agent-models §1.2, §10).
//!
//! Truth is stored in the physical units the game code uses (m, s, rad, m/s, kg). A grade
//! (20–80, 10 points = one population step) is a display and the unit the career formula of
//! league-spec §5.2 works in. Grade 50 is fixed to agent-models §10 and is never re-centered
//! (league-spec §4.3), so a 60 means the same value in every season.

use crate::role::Role;
use bb_math::m;

/// One attribute. **Append-only:** the number is a facet of the RNG key (league-spec §4.6) and
/// a column of a save; never renumber or reuse a value.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum Attr {
    // Body step (not graded).
    Height = 0,
    Mass = 1,
    Extension = 2,
    ArmSlot = 3,
    // Power.
    BatSpeed = 4,
    ArmSpeed = 5,
    ArmStrength = 6,
    SpinCapacity = 7,
    // Quickness.
    Speed = 8,
    Acceleration = 9,
    Agility = 10,
    QuickHands = 11,
    // Fine control.
    Command = 12,
    BatControl = 13,
    Timing = 14,
    Adjustability = 15,
    Hands = 16,
    ArmAccuracy = 17,
    Transfer = 18,
    Blocking = 19,
    DeliveryTime = 20,
    // Seeing.
    Vision = 21,
    SpinRecognition = 22,
    Reaction = 23,
    Anticipation = 24,
    // Baseball mind.
    Discipline = 25,
    PitchCraft = 26,
    ReadSkill = 27,
    JumpRead = 28,
    BaserunningIQ = 29,
    FieldingIQ = 30,
    Composure = 31,
    Adaptation = 32,
    // Durability.
    Stamina = 33,
    Recovery = 34,
    TissueTolerance = 35,
}

pub const ATTR_COUNT: usize = 36;

impl Attr {
    pub const ALL: [Attr; ATTR_COUNT] = [
        Attr::Height,
        Attr::Mass,
        Attr::Extension,
        Attr::ArmSlot,
        Attr::BatSpeed,
        Attr::ArmSpeed,
        Attr::ArmStrength,
        Attr::SpinCapacity,
        Attr::Speed,
        Attr::Acceleration,
        Attr::Agility,
        Attr::QuickHands,
        Attr::Command,
        Attr::BatControl,
        Attr::Timing,
        Attr::Adjustability,
        Attr::Hands,
        Attr::ArmAccuracy,
        Attr::Transfer,
        Attr::Blocking,
        Attr::DeliveryTime,
        Attr::Vision,
        Attr::SpinRecognition,
        Attr::Reaction,
        Attr::Anticipation,
        Attr::Discipline,
        Attr::PitchCraft,
        Attr::ReadSkill,
        Attr::JumpRead,
        Attr::BaserunningIQ,
        Attr::FieldingIQ,
        Attr::Composure,
        Attr::Adaptation,
        Attr::Stamina,
        Attr::Recovery,
        Attr::TissueTolerance,
    ];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn name(self) -> &'static str {
        match self {
            Attr::Height => "Height",
            Attr::Mass => "Mass",
            Attr::Extension => "Extension",
            Attr::ArmSlot => "ArmSlot",
            Attr::BatSpeed => "BatSpeed",
            Attr::ArmSpeed => "ArmSpeed",
            Attr::ArmStrength => "ArmStrength",
            Attr::SpinCapacity => "SpinCapacity",
            Attr::Speed => "Speed",
            Attr::Acceleration => "Acceleration",
            Attr::Agility => "Agility",
            Attr::QuickHands => "QuickHands",
            Attr::Command => "Command",
            Attr::BatControl => "BatControl",
            Attr::Timing => "Timing",
            Attr::Adjustability => "Adjustability",
            Attr::Hands => "Hands",
            Attr::ArmAccuracy => "ArmAccuracy",
            Attr::Transfer => "Transfer",
            Attr::Blocking => "Blocking",
            Attr::DeliveryTime => "DeliveryTime",
            Attr::Vision => "Vision",
            Attr::SpinRecognition => "SpinRecognition",
            Attr::Reaction => "Reaction",
            Attr::Anticipation => "Anticipation",
            Attr::Discipline => "Discipline",
            Attr::PitchCraft => "PitchCraft",
            Attr::ReadSkill => "ReadSkill",
            Attr::JumpRead => "JumpRead",
            Attr::BaserunningIQ => "BaserunningIQ",
            Attr::FieldingIQ => "FieldingIQ",
            Attr::Composure => "Composure",
            Attr::Adaptation => "Adaptation",
            Attr::Stamina => "Stamina",
            Attr::Recovery => "Recovery",
            Attr::TissueTolerance => "TissueTolerance",
        }
    }

    /// The linked-draw family of league-spec §4.1 step 5 (`None`: the body step).
    pub fn gen_family(self) -> Option<GenFamily> {
        use Attr::*;
        Some(match self {
            Height | Mass | Extension | ArmSlot => return None,
            BatSpeed | ArmSpeed | ArmStrength | SpinCapacity => GenFamily::Power,
            Speed | Acceleration | Agility | QuickHands => GenFamily::Quickness,
            Command | BatControl | Timing | Adjustability | Hands | ArmAccuracy | Transfer | Blocking | DeliveryTime => GenFamily::FineControl,
            Vision | SpinRecognition | Reaction | Anticipation => GenFamily::Seeing,
            Discipline | PitchCraft | ReadSkill | JumpRead | BaserunningIQ | FieldingIQ | Composure | Adaptation => GenFamily::Mind,
            Stamina | Recovery | TissueTolerance => GenFamily::Durability,
        })
    }

    /// The aging family of league-spec §5.3 (`None`: not aged). These groups are separate from
    /// the generation families.
    pub fn age_family(self) -> Option<AgeFamily> {
        use Attr::*;
        Some(match self {
            Height | Mass | Extension | ArmSlot | TissueTolerance => return None,
            Speed | Acceleration | Agility | ArmSpeed | ArmStrength | SpinCapacity | BatSpeed | QuickHands | Stamina | Recovery => AgeFamily::Body,
            Command | BatControl | Timing | Adjustability | ArmAccuracy | Hands | Transfer | Blocking | DeliveryTime => AgeFamily::Skill,
            Discipline | PitchCraft | ReadSkill | Anticipation | JumpRead | BaserunningIQ | FieldingIQ | Composure | Adaptation => AgeFamily::Mind,
            Vision | SpinRecognition | Reaction => AgeFamily::Seeing,
        })
    }

    /// What a radar gun, a stopwatch or a tape measures (league-spec §8, L10): shown exactly,
    /// for prospects too.
    pub fn measurable(self) -> bool {
        use Attr::*;
        matches!(self, ArmSpeed | SpinCapacity | BatSpeed | Speed | ArmStrength | Extension | Height | Mass)
    }

    /// Worth a line in a report on this role: a pitcher's are the ones he pitches with, and the
    /// others leave those out. Every player has them all.
    pub fn of_note(self, role: Role) -> bool {
        use Attr::*;
        let pitching = matches!(
            self,
            ArmSpeed | SpinCapacity | Command | PitchCraft | DeliveryTime | Stamina | Recovery
        );
        if role.is_pitcher() {
            pitching || self == Composure
        } else {
            !pitching && (self != Blocking || role == Role::C)
        }
    }

    /// False for an attribute this role does not have (`Stamina` is for pitchers only,
    /// league-spec §4.1): it is not drawn, aged or shown.
    pub fn applies(self, role: Role) -> bool {
        self != Attr::Stamina || role.is_pitcher()
    }
}

/// The six talent families of league-spec §4.1.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum GenFamily {
    Power = 0,
    Quickness = 1,
    FineControl = 2,
    Seeing = 3,
    Mind = 4,
    Durability = 5,
}

/// The aging families of league-spec §5.3.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum AgeFamily {
    Body = 0,
    Skill = 1,
    Mind = 2,
    Seeing = 3,
}

/// How a grade maps to the physical value (agent-models §1.2).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Scale {
    /// "More is better": value = μ + σ_pop · (g − 50) / 10.
    Linear { mu: f64, sigma: f64 },
    /// Noise and time, "less is better": value = value_50 · ρ^(−(g − 50) / 10).
    Ratio { v50: f64, rho: f64 },
    /// Not graded (height, mass, arm slot): μ and σ of the population, for the draw only.
    Style { mu: f64, sigma: f64 },
}

/// Placeholder mean and σ of `Recovery` and `TissueTolerance` [E] (league-spec §4.3 item 3):
/// agent-models §10 has no row for them yet. Drawn in grade points; replaced by real anchors
/// when the fatigue model of B1 sets them. `TissueTolerance` is stored and unused (D18).
pub const PLACEHOLDER_MU: f64 = 50.0;
pub const PLACEHOLDER_SIGMA: f64 = 10.0;

/// The scale of `attr` for a player of `role` (agent-models §10). `ArmStrength` here is the
/// generic scale; the mean of a generated player is his position's measured one
/// ([`crate::generate`]). Only `Stamina` depends on the role (starters 95 σ 12, relievers
/// 30 σ 6 pitch-equivalents).
pub fn scale(attr: Attr, role: Role) -> Scale {
    use Attr::*;
    use Scale::*;
    const DEG: f64 = core::f64::consts::PI / 180.0;
    match attr {
        // League-wide body figures (calibration-targets §11.1); the draw uses role means.
        Height => Style { mu: 1.88, sigma: 0.06 },
        Mass => Style { mu: 96.0, sigma: 9.0 },
        Extension => Linear { mu: 1.95, sigma: 0.12 },
        ArmSlot => Style { mu: 45.0 * DEG, sigma: 12.0 * DEG },
        BatSpeed => Linear { mu: bb_agents::attributes::BAT_SPEED_MU_MPS, sigma: bb_agents::attributes::BAT_SPEED_SIGMA_POP_MPS },
        ArmSpeed => Linear { mu: 41.8, sigma: 1.1 },
        ArmStrength => Linear { mu: 37.0, sigma: 2.2 },
        SpinCapacity => Linear { mu: 24.2, sigma: 1.4 },
        Speed => Linear { mu: 8.23, sigma: 0.46 },
        Acceleration => Ratio { v50: 1.00, rho: 1.08 },
        Agility => Linear { mu: 7.0, sigma: 0.8 },
        QuickHands => Ratio { v50: 0.150, rho: 1.05 },
        Command => Ratio { v50: 0.010, rho: 1.2 },
        BatControl => Ratio { v50: 0.012, rho: 1.25 },
        Timing => Ratio { v50: bb_agents::swing::TIMING_SIGMA_50_S, rho: 1.25 },
        Adjustability => Linear { mu: 0.6, sigma: 0.15 },
        Hands => Ratio { v50: 0.018, rho: 1.2 },
        ArmAccuracy => Ratio { v50: 1.2 * DEG, rho: 1.2 },
        Transfer => Ratio { v50: 0.75, rho: 1.08 },
        Blocking => Linear { mu: 3.0, sigma: 0.4 },
        DeliveryTime => Ratio { v50: 0.98, rho: 1.06 },
        Vision => Ratio { v50: 0.001, rho: 1.2 },
        SpinRecognition => Ratio { v50: 1.0, rho: 1.25 },
        Reaction => Ratio { v50: 0.25, rho: 1.12 },
        Anticipation => Ratio { v50: 0.15, rho: 1.25 },
        Discipline => Linear { mu: 1.0, sigma: 0.15 },
        PitchCraft => Linear { mu: 0.5, sigma: 0.15 },
        ReadSkill => Ratio { v50: 3.5, rho: 1.15 },
        JumpRead => Ratio { v50: 0.15, rho: 1.12 },
        BaserunningIQ => Ratio { v50: 0.15, rho: 1.2 },
        FieldingIQ => Ratio { v50: 0.12, rho: 1.2 },
        Composure => Linear { mu: 0.5, sigma: 0.15 },
        Adaptation => Linear { mu: 0.15, sigma: 0.04 },
        Stamina => {
            if role == Role::RP {
                Linear { mu: 30.0, sigma: 6.0 }
            } else {
                Linear { mu: 95.0, sigma: 12.0 }
            }
        }
        Recovery | TissueTolerance => Linear { mu: PLACEHOLDER_MU, sigma: PLACEHOLDER_SIGMA },
    }
}

/// The physical limits of a graded attribute, or `None` for one that has none.
///
/// A "less is better" value (a noise, a time) is a ratio scale: it is above zero at every
/// grade and needs no limit. A "more is better" value is a straight line in the grade and
/// leaves its physical range at a low enough grade (a young player well below a low peak, an
/// old player far into his decline). `PitchCraft` and `Composure` are shares, 0 to 1
/// (agent-models §10: "bounded quantities clamp to [0, 1]"); every other such value is a
/// speed, a length, a count or a rate and is never below zero.
pub fn limits(attr: Attr, role: Role) -> Option<(f64, f64)> {
    match (attr, scale(attr, role)) {
        (Attr::PitchCraft | Attr::Composure, _) => Some((0.0, 1.0)),
        (_, Scale::Linear { .. }) => Some((0.0, f64::INFINITY)),
        _ => None,
    }
}

/// The grades at which `attr` reaches its physical limits: (lowest, highest).
pub fn grade_limits(attr: Attr, role: Role) -> Option<(f64, f64)> {
    let (lo, hi) = limits(attr, role)?;
    let Scale::Linear { mu, sigma } = scale(attr, role) else { return None };
    Some((50.0 + 10.0 * (lo - mu) / sigma, if hi.is_finite() { 50.0 + 10.0 * (hi - mu) / sigma } else { f64::INFINITY }))
}

/// The physical value of a grade, inside the attribute's physical limits ([`limits`]): a
/// grade past a limit gives the limit.
pub fn value_of(attr: Attr, role: Role, grade: f64) -> f64 {
    let v = match scale(attr, role) {
        Scale::Linear { mu, sigma } | Scale::Style { mu, sigma } => mu + sigma * (grade - 50.0) / 10.0,
        Scale::Ratio { v50, rho } => v50 * m::pow(rho, -(grade - 50.0) / 10.0),
    };
    match limits(attr, role) {
        Some((lo, hi)) => v.clamp(lo, hi),
        None => v,
    }
}

/// The grade of a physical value (a display clamps to 20–80). It is the inverse of
/// [`value_of`] between the attribute's limits.
pub fn grade_of(attr: Attr, role: Role, value: f64) -> f64 {
    match scale(attr, role) {
        Scale::Linear { mu, sigma } | Scale::Style { mu, sigma } => 50.0 + 10.0 * (value - mu) / sigma,
        Scale::Ratio { v50, rho } => 50.0 - 10.0 * m::ln(value / v50) / m::ln(rho),
    }
}

/// A player's attributes in physical units, indexed by [`Attr`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Attrs(pub [f64; ATTR_COUNT]);

impl Attrs {
    pub fn get(&self, a: Attr) -> f64 {
        self.0[a.index()]
    }
    pub fn set(&mut self, a: Attr, v: f64) {
        self.0[a.index()] = v;
    }
    /// His grade in `a` on the fixed scale.
    pub fn grade(&self, a: Attr, role: Role) -> f64 {
        grade_of(a, role, self.get(a))
    }
    /// Every attribute as a grade (0 where the attribute does not apply).
    pub fn grades(&self, role: Role) -> [f64; ATTR_COUNT] {
        core::array::from_fn(|i| if Attr::ALL[i].applies(role) { grade_of(Attr::ALL[i], role, self.0[i]) } else { 0.0 })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_numbering_is_the_index() {
        for (i, a) in Attr::ALL.iter().enumerate() {
            assert_eq!(a.index(), i, "{}", a.name());
        }
        // Pinned values: a save column and an RNG facet (league-spec §4.6).
        assert_eq!((Attr::Height as u8, Attr::BatSpeed as u8, Attr::Command as u8, Attr::Vision as u8, Attr::Discipline as u8, Attr::TissueTolerance as u8), (0, 4, 12, 21, 25, 35));
    }

    /// Spot checks against the grade-80 and grade-20 columns of agent-models §10.
    #[test]
    fn the_scales_are_those_of_agent_models_10() {
        let v = |a, g| value_of(a, Role::SP, g);
        assert!((v(Attr::ArmSpeed, 80.0) - 45.1).abs() < 1e-9);
        assert!((v(Attr::BatSpeed, 20.0) - 28.25).abs() < 1e-9);
        assert!((v(Attr::Command, 80.0) - 0.005787).abs() < 1e-6);
        assert!((v(Attr::Speed, 80.0) - 9.61).abs() < 1e-9);
        assert!((v(Attr::Reaction, 20.0) - 0.351).abs() < 1e-3);
        assert!((v(Attr::Timing, 80.0) - 0.00512).abs() < 1e-5);
        assert!((v(Attr::Stamina, 60.0) - 107.0).abs() < 1e-9);
        assert!((value_of(Attr::Stamina, Role::RP, 60.0) - 36.0).abs() < 1e-9);
    }

    #[test]
    fn grade_and_value_are_inverse() {
        for a in Attr::ALL {
            for role in [Role::SP, Role::RP, Role::SS] {
                for g in [20.0, 37.5, 50.0, 64.0, 80.0] {
                    assert!((grade_of(a, role, value_of(a, role, g)) - g).abs() < 1e-9, "{} {g}", a.name());
                }
            }
        }
    }

    /// agent-models §10: a share stays in 0 to 1, and no "more is better" value is below
    /// zero, at any grade. A grade past a limit gives the limit.
    #[test]
    fn a_value_never_leaves_its_physical_limits() {
        for a in Attr::ALL {
            for role in [Role::SP, Role::RP, Role::SS] {
                for g in [-60.0, -10.0, 0.0, 10.0, 16.0, 20.0, 50.0, 80.0, 84.0, 120.0] {
                    let v = value_of(a, role, g);
                    assert!(v.is_finite(), "{} at grade {g}", a.name());
                    if let Some((lo, hi)) = limits(a, role) {
                        assert!((lo..=hi).contains(&v), "{} at grade {g}: {v}", a.name());
                    }
                    if !matches!(scale(a, role), Scale::Style { .. }) {
                        assert!(v >= 0.0, "{} at grade {g}: {v}", a.name());
                    }
                }
            }
        }
        assert_eq!(value_of(Attr::PitchCraft, Role::SP, 0.0), 0.0);
        assert_eq!(value_of(Attr::Composure, Role::SS, 95.0), 1.0);
        assert_eq!(value_of(Attr::Stamina, Role::RP, -5.0), 0.0);
        let (lo, hi) = grade_limits(Attr::PitchCraft, Role::SP).unwrap();
        assert!((lo - 50.0 / 3.0).abs() < 1e-9 && (hi - 250.0 / 3.0).abs() < 1e-9);
        assert_eq!(grade_limits(Attr::Command, Role::SP), None);
    }

    #[test]
    fn every_graded_attribute_has_a_family_of_each_kind_where_the_spec_gives_one() {
        // §4.1: 4 + 4 + 9 + 4 + 8 + 3 attributes in the six families; §5.3: 10, 9, 9 and 3.
        let n = |f: GenFamily| Attr::ALL.iter().filter(|a| a.gen_family() == Some(f)).count();
        assert_eq!([n(GenFamily::Power), n(GenFamily::Quickness), n(GenFamily::FineControl), n(GenFamily::Seeing), n(GenFamily::Mind), n(GenFamily::Durability)], [4, 4, 9, 4, 8, 3]);
        let n = |f: AgeFamily| Attr::ALL.iter().filter(|a| a.age_family() == Some(f)).count();
        assert_eq!([n(AgeFamily::Body), n(AgeFamily::Skill), n(AgeFamily::Mind), n(AgeFamily::Seeing)], [10, 9, 9, 3]);
        assert_eq!(Attr::ALL.iter().filter(|a| a.measurable()).count(), 8);
    }
}
