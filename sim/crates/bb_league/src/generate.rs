//! The player generator (league-spec §4.1, §4.2; L9, L20). It makes a player's identity, his
//! peak abilities and his career blueprint from keyed draws alone: the same league seed and
//! player id always give the same player, and nothing is rolled after creation.
//!
//! Stream layout (league-spec §4.6; subject = the PlayerId; a stream's draws are taken in
//! the order listed). **Changing it changes every league.**
//!
//! | Purpose | Facet | Draws |
//! | :--- | :--- | :--- |
//! | `PlayerFrame` | 0 | role, age, origin (uniforms) |
//! | `PlayerFrame` | 1 | throwing hand, batting side (uniforms) |
//! | `PlayerFrame` | 2 | height z, build z, arm slot z, then `Extension`'s own z (by rejection) |
//! | `PlayerAbilities` | 0x100 + family | the family's z |
//! | `PlayerAbilities` | 0x200 | archetype: has one, which |
//! | `PlayerAbilities` | attribute | the attribute's own z (by rejection) |
//! | `PlayerBlueprint` | attribute | the gap's scale k (uniform) |
//! | `PlayerBlueprint` | 0x100, 0x101 | Bloom z, Longevity z |
//! | `PlayerIdentity` | 0 | name: given, family; draw number = the attempt (`names`) |
//! | `PlayerIdentity` | 1 | the draw behind his number (`shirts`) |
//! | `PlayerIdentity` | 2 | traits: how many, which |
//! | `PlayerIdentity` | 3 | arsenal: how many pitches, then each pick |
//! | `PlayerIdentity` | 4 | stance (`StanceStyle::sample`) |

use crate::attr::{ATTR_COUNT, AgeFamily, Attr, Attrs, GenFamily, Scale, grade_limits, grade_of, scale, value_of};
use crate::names::{NameSet, draw_name};
use crate::player::{Archetype, Blueprint, Pitch, Player, PlayerId, Traits};
use crate::role::{ROLE_COUNT, Role};
use crate::stream::{index, rng, weighted};
use bb_agents::swing::StanceStyle;
use bb_game::roster::{BATS_GIVEN_THROWS_LEFT, BATS_GIVEN_THROWS_RIGHT, NAME_POOLS, THROWS_LEFT};
use bb_math::{Purpose, m};
use bb_observe::{Bats, Hand, PitchType};

/// Every number of the generator. All are starting values to tune [E] unless noted
/// (league-spec: "every number is a starting value").
#[derive(Clone, Debug, PartialEq)]
pub struct GenConfig {
    /// Share of a class in each role, in [`Role::ALL`] order (§4.1 step 1): pitchers 50%
    /// (30% starters, 20% relievers), catchers 8.5%, SS, 2B, 3B, CF, RF 6.5% each, 1B and LF
    /// 4.5% each.
    pub role_share: [f64; ROLE_COUNT],
    /// Share of a class at each age 18 to 22 (§4.1 step 2): two peaks, school and college.
    pub age_share: [f64; 5],
    /// Mean height by role, m, and its σ. The hitters' mean is 1.85 m, the pitchers' 1.91
    /// (the values the game's zone and release point were built on).
    pub height_mean: [f64; ROLE_COUNT],
    pub height_sigma: f64,
    /// Mean body-mass index by role, kg/m², and its σ; mass = BMI × height².
    pub bmi_mean: [f64; ROLE_COUNT],
    pub bmi_sigma: f64,
    /// Correlation of mass (within his role) with `BatSpeed` and `ArmSpeed` (+) and with
    /// `Speed` and `Agility` (−) (§4.1 step 4).
    pub mass_link: f64,
    /// Correlation of height with `Extension` (§4.1 step 4: "taller: more extension").
    pub height_extension_link: f64,
    /// z = `family_weight` × family draw + `own_weight` × own draw (§4.1 step 5).
    pub family_weight: f64,
    pub own_weight: f64,
    /// Correlation of the Power and Fine control family draws (§4.1 step 5).
    pub power_fine_corr: f64,
    /// Draws are truncated at this many standard steps, by rejection.
    pub z_trunc: f64,
    /// Share of players who lean to a type, and the lean in grade points (§4.1 step 6: "about
    /// half ... by half a grade step").
    pub archetype_share: f64,
    pub archetype_nudge: f64,
    /// Share with 0, 1 and 2 traits (§4.1 step 8).
    pub trait_share: [f64; 3],
    /// Mean gap below peak at 18 by aging family (body, skill, mind, seeing), grade points
    /// (§4.2, §5.3), and the range of the per-attribute scale k.
    pub gap_mean: [f64; 4],
    pub gap_k: (f64, f64),
    /// Bloom: σ and limit, years. Longevity: σ and range.
    pub bloom_sigma: f64,
    pub bloom_max: f64,
    pub longevity_sigma: f64,
    pub longevity_range: (f64, f64),
    /// Share of starters with 3, 4 and 5 pitches, and of relievers with 2 and 3 (§4.1 step 7).
    pub sp_pitches: [f64; 3],
    pub rp_pitches: [f64; 2],
    /// Below this arm slot, deg, a pitcher's fastball is a sinker (§4.1 step 7: "a fastball
    /// suited to his arm slot").
    pub sinker_slot_deg: f64,
}

impl Default for GenConfig {
    fn default() -> Self {
        Self {
            role_share: [0.30, 0.20, 0.085, 0.045, 0.065, 0.065, 0.065, 0.045, 0.065, 0.065],
            age_share: [0.25, 0.10, 0.10, 0.35, 0.20],
            height_mean: [1.91, 1.90, 1.84, 1.91, 1.80, 1.86, 1.84, 1.86, 1.85, 1.88],
            height_sigma: 0.05,
            bmi_mean: [26.5, 27.0, 28.5, 28.5, 26.0, 27.5, 26.0, 27.5, 26.0, 27.5],
            bmi_sigma: 1.6,
            mass_link: 0.4,
            height_extension_link: 0.5,
            family_weight: 0.5,
            own_weight: 0.87,
            power_fine_corr: -0.25,
            z_trunc: 3.0,
            archetype_share: 0.5,
            archetype_nudge: 5.0,
            trait_share: [0.35, 0.45, 0.20],
            gap_mean: [15.0, 20.0, 22.0, 15.0],
            gap_k: (0.6, 1.4),
            bloom_sigma: 1.0,
            bloom_max: 2.0,
            longevity_sigma: 0.12,
            longevity_range: (0.7, 1.3),
            sp_pitches: [0.35, 0.45, 0.20],
            rp_pitches: [0.55, 0.45],
            sinker_slot_deg: 35.0,
        }
    }
}

/// The mean `ArmStrength` the league draws for a role, m/s: its anchor, from the table of the
/// arm-strength leaderboard's "League Average" (2026), an outfielder's over 1.024. The game has
/// measured its own average arms better since (`bb_game::play::arm_strength_50_mps`, issue
/// #125). A player keeps his distance from this anchor and the game's average is the base
/// ([`crate::game_spec::fielder`]), so the arms, the grades and the values of a saved league
/// stay as they are, and old and new players throw on one scale.
pub fn arm_anchor_mps(role: Role) -> f64 {
    let mph = match role {
        Role::SP | Role::RP => return bb_game::play::ARM_UNSOURCED_MPS,
        Role::C => 79.7,
        Role::B1 => 79.3,
        Role::B2 => 79.1,
        Role::B3 => 84.9,
        Role::SS => 86.1,
        Role::LF => 87.4,
        Role::CF => 89.6,
        Role::RF => 90.7,
    };
    let v = bb_math::units::mph_to_mps(mph);
    if role.position() >= 7 {
        v / (1.0 + 0.797_884_560_802_865_4 * 0.03)
    } else {
        v
    }
}

/// Mean shift of a role in an attribute, grade points [E] (calibration-targets §11.2). The
/// `ArmStrength` rows of that table are not used: the generator takes each position's
/// own mean instead ([`arm_anchor_mps`]).
pub fn role_shift(role: Role, attr: Attr) -> f64 {
    use Attr::*;
    match (role, attr) {
        (Role::SP, Command) => 3.0,
        (Role::RP, ArmSpeed) => 4.0,
        (Role::RP, Command) => -3.0,
        (Role::C, Speed) => -10.0,
        (Role::C, Acceleration) => -5.0,
        (Role::C, Transfer) => 10.0,
        (Role::C, Blocking) => 10.0,
        (Role::B1, Speed) => -8.0,
        (Role::B1, Agility) => -5.0,
        (Role::B1, BatSpeed) => 5.0,
        (Role::B2, Agility) => 5.0,
        (Role::B2, Transfer) => 5.0,
        (Role::SS, Agility) => 8.0,
        (Role::SS, Reaction) => 5.0,
        (Role::SS, Hands) => 4.0,
        (Role::SS, BatSpeed) => -3.0,
        (Role::B3, Reaction) => 6.0,
        (Role::CF, Speed) => 8.0,
        (Role::CF, ReadSkill) => 6.0,
        (Role::CF, Reaction) => 4.0,
        (Role::LF | Role::RF, BatSpeed) => 3.0,
        _ => 0.0,
    }
}

/// The attributes an archetype leans in (§4.1 step 6) [E].
pub fn archetype_attrs(a: Archetype) -> &'static [Attr] {
    use Attr::*;
    match a {
        Archetype::None => &[],
        Archetype::Slugger => &[BatSpeed],
        Archetype::ContactHitter => &[BatControl, Timing, Vision],
        Archetype::Burner => &[Speed, Acceleration, JumpRead],
        Archetype::GloveMan => &[Hands, Reaction, ReadSkill, FieldingIQ],
        Archetype::PowerArm => &[ArmSpeed, SpinCapacity],
        Archetype::CommandArm => &[Command, PitchCraft],
        // His lean is his pitch: a sinker (the arsenal step), thrown with command.
        Archetype::Sinkerballer => &[Command],
    }
}

const HITTER_TYPES: [Archetype; 4] = [Archetype::Slugger, Archetype::ContactHitter, Archetype::Burner, Archetype::GloveMan];
const PITCHER_TYPES: [Archetype; 3] = [Archetype::PowerArm, Archetype::CommandArm, Archetype::Sinkerballer];

/// Facets of the generator's streams.
const FACET_FAMILY: u16 = 0x100;
const FACET_ARCHETYPE: u16 = 0x200;

/// A secondary pitch a pitcher can add, its weight in the pick [E], and its group: he has at
/// most one pitch of a group.
const SECONDARY: [(PitchType, f64, u8); 9] = [
    (PitchType::Slider, 22.0, 1),
    (PitchType::Changeup, 20.0, 3),
    (PitchType::Curveball, 16.0, 2),
    (PitchType::Cutter, 10.0, 4),
    (PitchType::Sweeper, 10.0, 1),
    (PitchType::Splitter, 6.0, 3),
    (PitchType::Slurve, 5.0, 2),
    (PitchType::KnuckleCurve, 5.0, 2),
    // His other fastball (a sinker for a four-seam pitcher, a four-seamer for a sinkerballer).
    (PitchType::Sinker, 6.0, 5),
];

/// How often a pitch is thrown by count group (ahead, even, behind, two strikes), before the
/// arsenal is normalized [E]: the game's standard arsenal (`bb_game::pa::standard_arsenal`) is
/// the pattern.
fn raw_usage(ty: PitchType, primary: bool) -> [f64; 4] {
    if primary {
        return [0.48, 0.52, 0.62, 0.40];
    }
    match ty {
        PitchType::Slider | PitchType::Sweeper | PitchType::Slurve | PitchType::Curveball | PitchType::KnuckleCurve => [0.22, 0.19, 0.13, 0.27],
        PitchType::Changeup | PitchType::Splitter => [0.12, 0.13, 0.14, 0.12],
        PitchType::FourSeam | PitchType::Sinker | PitchType::Cutter => [0.12, 0.13, 0.15, 0.10],
    }
}

/// A later secondary is thrown less [E]: the first at full weight, then these.
const ORDER_WEIGHT: [f64; 4] = [1.0, 0.7, 0.55, 0.45];

fn draw_arsenal(stream: u64, id: PlayerId, role: Role, arm_slot: f64, archetype: Archetype, cfg: &GenConfig) -> Vec<Pitch> {
    if !role.is_pitcher() {
        return Vec::new();
    }
    let mut r = rng(stream, Purpose::PlayerIdentity, id, 3, 0);
    let n = if role == Role::SP { 3 + weighted(&mut r, &cfg.sp_pitches) } else { 2 + weighted(&mut r, &cfg.rp_pitches) };
    let sinker = archetype == Archetype::Sinkerballer || arm_slot.to_degrees() < cfg.sinker_slot_deg;
    let primary = if sinker { PitchType::Sinker } else { PitchType::FourSeam };
    let mut types = vec![primary];
    let mut groups: Vec<u8> = Vec::new();
    while types.len() < n {
        let w: Vec<f64> = SECONDARY.iter().map(|(_, w, g)| if groups.contains(g) { 0.0 } else { *w }).collect();
        let k = weighted(&mut r, &w);
        let (ty, _, g) = SECONDARY[k];
        groups.push(g);
        // The "other fastball" entry.
        types.push(if g == 5 && sinker { PitchType::FourSeam } else { ty });
    }
    let raw: Vec<[f64; 4]> = types.iter().enumerate().map(|(i, ty)| {
        let u = raw_usage(*ty, i == 0);
        let w = if i == 0 { 1.0 } else { ORDER_WEIGHT[i - 1] };
        u.map(|x| x * w)
    }).collect();
    let total: [f64; 4] = core::array::from_fn(|g| raw.iter().map(|u| u[g]).sum());
    types.iter().zip(&raw).map(|(ty, u)| Pitch { ty: *ty, usage: core::array::from_fn(|g| u[g] / total[g]) }).collect()
}

/// A generated player: his identity and his career blueprint. His attributes in any season
/// follow from the blueprint and his playing time ([`crate::develop`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Generated {
    pub player: Player,
    pub blueprint: Blueprint,
}

/// The mean and σ of mass within a role, kg (mass = BMI × height², first order).
pub fn mass_stats(role: Role, cfg: &GenConfig) -> (f64, f64) {
    let (h, b) = (cfg.height_mean[role.index()], cfg.bmi_mean[role.index()]);
    (b * h * h, m::hypot(cfg.bmi_sigma * h * h, 2.0 * b * h * cfg.height_sigma))
}

/// Make player `id` of the class of `class_season` (§4.1, §4.2). `taken` is the set of full
/// names in use; his name is added to it.
pub fn generate(stream: u64, id: PlayerId, class_season: i32, cfg: &GenConfig, taken: &mut NameSet) -> Generated {
    // 1–2. Role, age, origin.
    let mut r = rng(stream, Purpose::PlayerFrame, id, 0, 0);
    let role = Role::ALL[weighted(&mut r, &cfg.role_share)];
    let draft_age = 18 + weighted(&mut r, &cfg.age_share) as u8;
    let pool_weights: Vec<f64> = NAME_POOLS.iter().map(|p| p.weight).collect();
    let origin = NAME_POOLS[weighted(&mut r, &pool_weights)].origin;

    // 3. Hands (data-formats §2.4 step 4).
    let mut r = rng(stream, Purpose::PlayerFrame, id, 1, 0);
    let throws = if r.uniform() < THROWS_LEFT[role.position() as usize - 1] { Hand::Left } else { Hand::Right };
    let (left, switch) = if throws == Hand::Left { BATS_GIVEN_THROWS_LEFT } else { BATS_GIVEN_THROWS_RIGHT };
    let u = r.uniform();
    let bats = if u < left {
        Bats::Left
    } else if u < left + switch {
        Bats::Switch
    } else {
        Bats::Right
    };

    // 4. Body: height and mass together around the role's norms.
    let mut r = rng(stream, Purpose::PlayerFrame, id, 2, 0);
    let zh = r.truncated_normal(cfg.z_trunc);
    let zb = r.truncated_normal(cfg.z_trunc);
    let height = cfg.height_mean[role.index()] + cfg.height_sigma * zh;
    let mass = (cfg.bmi_mean[role.index()] + cfg.bmi_sigma * zb) * height * height;
    let (mass_mu, mass_sd) = mass_stats(role, cfg);
    let zm = ((mass - mass_mu) / mass_sd).clamp(-cfg.z_trunc, cfg.z_trunc);
    let Scale::Style { mu: slot_mu, sigma: slot_sd } = scale(Attr::ArmSlot, role) else { unreachable!() };
    let arm_slot = slot_mu + slot_sd * r.truncated_normal(2.5);
    let he = cfg.height_extension_link;
    let z_ext = loop {
        let z = he * zh + m::sqrt(1.0 - he * he) * r.normal();
        if z.abs() <= cfg.z_trunc {
            break z;
        }
    };
    let mut peak = Attrs([0.0; ATTR_COUNT]);
    peak.set(Attr::Height, height);
    peak.set(Attr::Mass, mass);
    peak.set(Attr::ArmSlot, arm_slot);
    peak.set(Attr::Extension, value_of(Attr::Extension, role, 50.0 + 10.0 * z_ext));

    // 5. Six talent families, each a linked normal draw; Power and Fine control oppose.
    let mut fam: [f64; 6] = core::array::from_fn(|f| rng(stream, Purpose::PlayerAbilities, id, FACET_FAMILY + f as u16, 0).truncated_normal(cfg.z_trunc));
    let c = cfg.power_fine_corr;
    fam[GenFamily::FineControl as usize] = c * fam[GenFamily::Power as usize] + m::sqrt(1.0 - c * c) * fam[GenFamily::FineControl as usize];

    // 6. Archetype.
    let mut r = rng(stream, Purpose::PlayerAbilities, id, FACET_ARCHETYPE, 0);
    let archetype = if r.uniform() < cfg.archetype_share {
        if role.is_pitcher() { PITCHER_TYPES[index(&mut r, PITCHER_TYPES.len())] } else { HITTER_TYPES[index(&mut r, HITTER_TYPES.len())] }
    } else {
        Archetype::None
    };
    let leans = archetype_attrs(archetype);

    for attr in Attr::ALL {
        let Some(family) = attr.gen_family() else { continue };
        if !attr.applies(role) {
            continue;
        }
        let link = match attr {
            Attr::BatSpeed | Attr::ArmSpeed => cfg.mass_link,
            Attr::Speed | Attr::Agility => -cfg.mass_link,
            _ => 0.0,
        };
        let mut r = rng(stream, Purpose::PlayerAbilities, id, attr as u16, 0);
        let z = loop {
            let core = cfg.family_weight * fam[family as usize] + cfg.own_weight * r.normal();
            let z = link * zm + m::sqrt(1.0 - link * link) * core;
            if z.abs() <= cfg.z_trunc {
                break z;
            }
        };
        let grade = 50.0 + 10.0 * z + role_shift(role, attr) + if leans.contains(&attr) { cfg.archetype_nudge } else { 0.0 };
        let value = if attr == Attr::ArmStrength {
            // His position's own mean, with the generic spread.
            let Scale::Linear { sigma, .. } = scale(attr, role) else { unreachable!() };
            arm_anchor_mps(role) + sigma * (grade - 50.0) / 10.0
        } else {
            value_of(attr, role, grade)
        };
        peak.set(attr, value);
    }

    // The blueprint: a gap below peak at 18 for every aged attribute, Bloom, Longevity (§4.2).
    let mut gap = [0.0; ATTR_COUNT];
    for attr in Attr::ALL {
        let Some(f) = attr.age_family() else { continue };
        if !attr.applies(role) {
            continue;
        }
        let u = rng(stream, Purpose::PlayerBlueprint, id, attr as u16, 0).uniform();
        let mean = match f {
            AgeFamily::Body => cfg.gap_mean[0],
            AgeFamily::Skill => cfg.gap_mean[1],
            AgeFamily::Mind => cfg.gap_mean[2],
            AgeFamily::Seeing => cfg.gap_mean[3],
        };
        let drawn = mean * (cfg.gap_k.0 + (cfg.gap_k.1 - cfg.gap_k.0) * u);
        // He cannot start below the attribute's physical limit (`attr::limits`): his gap is at
        // most the distance from his peak down to the limit [C]. The career formula then never
        // meets the limit on the way up, so a regular still arrives at his peak exactly.
        let room = grade_limits(attr, role).map_or(f64::INFINITY, |(lowest, _)| (grade_of(attr, role, peak.get(attr)) - lowest).max(0.0));
        gap[attr.index()] = drawn.min(room);
    }
    let bloom = (cfg.bloom_sigma * rng(stream, Purpose::PlayerBlueprint, id, 0x100, 0).truncated_normal(cfg.z_trunc)).clamp(-cfg.bloom_max, cfg.bloom_max);
    let longevity = (1.0 + cfg.longevity_sigma * rng(stream, Purpose::PlayerBlueprint, id, 0x101, 0).truncated_normal(cfg.z_trunc)).clamp(cfg.longevity_range.0, cfg.longevity_range.1);

    // 7–9. Arsenal, stance, traits, name and number.
    let arsenal = draw_arsenal(stream, id, role, arm_slot, archetype, cfg);
    let stance = StanceStyle::sample(&mut rng(stream, Purpose::PlayerIdentity, id, 4, 0));
    let mut r = rng(stream, Purpose::PlayerIdentity, id, 2, 0);
    let traits = match weighted(&mut r, &cfg.trait_share) {
        0 => Traits(0),
        1 => Traits(1 << index(&mut r, 3)),
        // Two of three: every trait but one.
        _ => Traits(0b111 & !(1 << index(&mut r, 3))),
    };
    let (given, family) = draw_name(stream, id, origin, taken);
    let number_draw = 1 + index(&mut rng(stream, Purpose::PlayerIdentity, id, 1, 0), 99) as u8;

    Generated { player: Player { id, role, class_season, draft_age, origin, given, family, number_draw, throws, bats, archetype, traits, arsenal, stance }, blueprint: Blueprint { peak, gap, bloom, longevity } }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::Enc;

    fn class(stream: u64, n: u32) -> Vec<Generated> {
        let cfg = GenConfig::default();
        let mut taken = NameSet::new();
        (1..=n)
            .map(|id| {
                // A league never has more than about 1,800 live names; a test class is larger.
                if taken.len() >= 1_800 {
                    taken.clear();
                }
                generate(stream, id, 1, &cfg, &mut taken)
            })
            .collect()
    }

    fn bytes(v: &[Generated]) -> Vec<u8> {
        let mut e = Enc::new();
        for g in v {
            g.player.encode(&mut e);
            g.blueprint.encode(&mut e);
        }
        e.0
    }

    fn mean_sd(v: &[f64]) -> (f64, f64) {
        let n = v.len() as f64;
        let mean = v.iter().sum::<f64>() / n;
        (mean, (v.iter().map(|x| (x - mean) * (x - mean)).sum::<f64>() / n).sqrt())
    }

    fn corr(a: &[f64], b: &[f64]) -> f64 {
        let ((ma, sa), (mb, sb)) = (mean_sd(a), mean_sd(b));
        a.iter().zip(b).map(|(x, y)| (x - ma) * (y - mb)).sum::<f64>() / (a.len() as f64 * sa * sb)
    }

    /// League-spec §4.4 item 3: the same seed gives the same players byte for byte.
    #[test]
    fn the_same_seed_gives_the_same_players_byte_for_byte() {
        let a = bytes(&class(2026, 600));
        assert_eq!(a, bytes(&class(2026, 600)));
        assert_ne!(a, bytes(&class(2027, 600)));
        // A player does not depend on who was made before him, apart from his name.
        let cfg = GenConfig::default();
        let alone = generate(2026, 300, 1, &cfg, &mut NameSet::new());
        let in_class = &class(2026, 300)[299];
        assert_eq!(alone.blueprint, in_class.blueprint);
        assert_eq!((alone.player.role, alone.player.throws, &alone.player.arsenal), (in_class.player.role, in_class.player.throws, &in_class.player.arsenal));
    }

    /// The pinned digest of one class: any change to a stream, a draw order, a table or a
    /// name list shows here. Update it only with a note of what changed the league.
    #[test]
    fn class_digest_is_pinned() {
        let h = blake3::hash(&bytes(&class(2026, 270)));
        assert_eq!(h.to_hex().as_str(), PINNED_CLASS_DIGEST, "the generator's output changed");
    }
    // 2026-12-14 (GitHub issue 11, item 1): values stay inside their physical limits, and a
    // gap is at most the room above the limit. Was 577645af…5def0.
    const PINNED_CLASS_DIGEST: &str = "850a3cd01659fc9d10aef0d357c2c16c419bea7314e82cdf1f3fe91ba75753b0";

    /// §4.1 steps 1–3, 8: role, age, hand and trait shares.
    #[test]
    fn shares_follow_the_recipe() {
        let cfg = GenConfig::default();
        let v = class(11, 30_000);
        let n = v.len() as f64;
        for role in Role::ALL {
            let got = v.iter().filter(|g| g.player.role == role).count() as f64 / n;
            assert!((got - cfg.role_share[role.index()]).abs() < 0.008, "{}: {got:.3}", role.code());
        }
        assert!(v.iter().all(|g| (18..=22).contains(&g.player.draft_age)));
        let pitchers: Vec<_> = v.iter().filter(|g| g.player.role.is_pitcher()).collect();
        let lhp = pitchers.iter().filter(|g| g.player.throws == Hand::Left).count() as f64 / pitchers.len() as f64;
        assert!((lhp - 0.27).abs() < 0.012, "left-handed pitchers {lhp:.3}");
        assert!(v.iter().filter(|g| matches!(g.player.role, Role::C | Role::B2 | Role::B3 | Role::SS)).all(|g| g.player.throws == Hand::Right));
        for k in 0..3 {
            let got = v.iter().filter(|g| g.player.traits.count() == k).count() as f64 / n;
            assert!((got - cfg.trait_share[k as usize]).abs() < 0.01, "{k} traits: {got:.3}");
        }
        let typed = v.iter().filter(|g| g.player.archetype != Archetype::None).count() as f64 / n;
        assert!((typed - 0.5).abs() < 0.01);
        // A pitcher's type is a pitcher's, a hitter's a hitter's.
        assert!(v.iter().all(|g| g.player.archetype == Archetype::None || PITCHER_TYPES.contains(&g.player.archetype) == g.player.role.is_pitcher()));
        // Names are unique in the class.
        let names: std::collections::BTreeSet<_> = v.iter().take(1800).map(|g| (g.player.given, g.player.family)).collect();
        assert_eq!(names.len(), 1800);
    }

    /// §4.3, §4.4 item 1: peak grades are centered on agent-models §10 (grade 50 plus the
    /// role's shift and the mean lean of the archetypes) with a spread of one step.
    #[test]
    fn peak_distributions_match_the_anchors() {
        let cfg = GenConfig::default();
        let v = class(5, 40_000);
        for role in [Role::SP, Role::RP, Role::C, Role::SS, Role::CF, Role::B1] {
            let of_role: Vec<&Generated> = v.iter().filter(|g| g.player.role == role).collect();
            for attr in Attr::ALL {
                if attr.gen_family().is_none() || !attr.applies(role) || attr == Attr::ArmStrength {
                    continue;
                }
                let g: Vec<f64> = of_role.iter().map(|x| x.blueprint.peak.grade(attr, role)).collect();
                let (mean, sd) = mean_sd(&g);
                // The mean lean: half the players have a type, one of 3 (pitchers) or 4.
                let types: &[Archetype] = if role.is_pitcher() { &PITCHER_TYPES } else { &HITTER_TYPES };
                let lean = cfg.archetype_share * cfg.archetype_nudge * types.iter().filter(|t| archetype_attrs(**t).contains(&attr)).count() as f64 / types.len() as f64;
                let want = 50.0 + role_shift(role, attr) + lean;
                let se = 10.0 / (g.len() as f64).sqrt();
                assert!((mean - want).abs() < 4.5 * se + 0.05, "{} {}: mean {mean:.2}, want {want:.2}", role.code(), attr.name());
                assert!((9.4..10.6).contains(&sd), "{} {}: sd {sd:.2}", role.code(), attr.name());
            }
            // The arm: his position's own mean, generic spread.
            let arm: Vec<f64> = of_role.iter().map(|x| x.blueprint.peak.get(Attr::ArmStrength)).collect();
            let (mean, sd) = mean_sd(&arm);
            assert!(
                (mean - arm_anchor_mps(role)).abs() < 0.15,
                "{} arm {mean:.2}",
                role.code()
            );
            assert!((sd - 2.2).abs() < 0.15);
            // The body.
            let h: Vec<f64> = of_role.iter().map(|x| x.blueprint.peak.get(Attr::Height)).collect();
            let (mean, sd) = mean_sd(&h);
            assert!((mean - cfg.height_mean[role.index()]).abs() < 0.004 && (sd - cfg.height_sigma).abs() < 0.004, "{} height {mean:.3} sd {sd:.3}", role.code());
            let mass: Vec<f64> = of_role.iter().map(|x| x.blueprint.peak.get(Attr::Mass)).collect();
            let (mean, sd) = mean_sd(&mass);
            let (mu, s) = mass_stats(role, &cfg);
            assert!((mean - mu).abs() < 0.6 && (sd - s).abs() < 0.5, "{} mass {mean:.1} sd {sd:.1} (want {mu:.1}, {s:.1})", role.code());
        }
        // Stamina by role (agent-models §10): starters 95 σ 12, relievers 30 σ 6; hitters none.
        let st = |role: Role| mean_sd(&v.iter().filter(|g| g.player.role == role).map(|g| g.blueprint.peak.get(Attr::Stamina)).collect::<Vec<_>>());
        assert!((st(Role::SP).0 - 95.0).abs() < 0.6 && (st(Role::SP).1 - 12.0).abs() < 0.5);
        assert!((st(Role::RP).0 - 30.0).abs() < 0.3 && (st(Role::RP).1 - 6.0).abs() < 0.3);
        assert_eq!(st(Role::SS), (0.0, 0.0));
    }

    /// §4.1 steps 4–5, §4.4 item 1: attributes of one family correlate at about 0.25; Power and
    /// Fine control oppose (about −0.06 between single attributes); mass goes with bat speed
    /// and against foot speed; height goes with extension.
    #[test]
    fn family_and_body_correlations() {
        let v = class(8, 60_000);
        let hitters: Vec<&Generated> = v.iter().filter(|g| g.player.role == Role::SS || g.player.role == Role::RF || g.player.role == Role::C).collect();
        // Within one role, so role shifts add no correlation.
        let ss: Vec<&Generated> = v.iter().filter(|g| g.player.role == Role::SP).collect();
        let col = |set: &[&Generated], a: Attr| set.iter().map(|g| g.blueprint.peak.grade(a, g.player.role)).collect::<Vec<f64>>();
        let pairs_in = [(Attr::Vision, Attr::SpinRecognition), (Attr::Discipline, Attr::Composure), (Attr::Command, Attr::Hands), (Attr::Acceleration, Attr::QuickHands), (Attr::ArmStrength, Attr::SpinCapacity), (Attr::Recovery, Attr::TissueTolerance)];
        for (a, b) in pairs_in {
            let c = corr(&col(&ss, a), &col(&ss, b));
            assert!((c - 0.25).abs() < 0.04, "{}–{}: {c:.3}", a.name(), b.name());
        }
        for (a, b) in [(Attr::ArmStrength, Attr::Command), (Attr::SpinCapacity, Attr::Timing)] {
            let c = corr(&col(&ss, a), &col(&ss, b));
            assert!((c + 0.0625).abs() < 0.03, "{}–{}: {c:.3}", a.name(), b.name());
        }
        // Families that are not linked are independent.
        let c = corr(&col(&ss, Attr::Vision), &col(&ss, Attr::Discipline));
        assert!(c.abs() < 0.03, "Vision–Discipline {c:.3}");
        let rf: Vec<&Generated> = hitters.iter().copied().filter(|g| g.player.role == Role::RF).collect();
        let mass = col(&rf, Attr::Mass);
        assert!((corr(&mass, &col(&rf, Attr::BatSpeed)) - 0.4).abs() < 0.05);
        assert!((corr(&mass, &col(&rf, Attr::Speed)) + 0.4).abs() < 0.05);
        assert!((corr(&mass, &col(&rf, Attr::Agility)) + 0.4).abs() < 0.05);
        assert!((corr(&col(&ss, Attr::Mass), &col(&ss, Attr::ArmSpeed)) - 0.4).abs() < 0.04);
        assert!((corr(&col(&ss, Attr::Height), &col(&ss, Attr::Extension)) - 0.5).abs() < 0.04);
    }

    /// §4.1 step 7: a fastball first, 3 to 5 pitches for a starter and 2 or 3 for a reliever,
    /// no pitch twice, usage that sums to 1 in every count group; hitters have none.
    #[test]
    fn arsenals_are_legal() {
        let v = class(3, 20_000);
        let mut sinker_first = 0;
        for g in &v {
            let a = &g.player.arsenal;
            match g.player.role {
                Role::SP => assert!((3..=5).contains(&a.len())),
                Role::RP => assert!((2..=3).contains(&a.len())),
                _ => {
                    assert!(a.is_empty());
                    continue;
                }
            }
            assert!(matches!(a[0].ty, PitchType::FourSeam | PitchType::Sinker));
            sinker_first += (a[0].ty == PitchType::Sinker) as u32;
            if g.player.archetype == Archetype::Sinkerballer {
                assert_eq!(a[0].ty, PitchType::Sinker);
            }
            let types: std::collections::BTreeSet<u8> = a.iter().map(|p| p.ty as u8).collect();
            assert_eq!(types.len(), a.len(), "a pitch twice: {a:?}");
            for grp in 0..4 {
                assert!((a.iter().map(|p| p.usage[grp]).sum::<f64>() - 1.0).abs() < 1e-12);
                assert!(a.iter().all(|p| p.usage[grp] > 0.0));
                // The fastball is his most-thrown pitch.
                assert!(a.iter().all(|p| p.usage[grp] <= a[0].usage[grp]));
            }
        }
        let pitchers = v.iter().filter(|g| g.player.role.is_pitcher()).count() as f64;
        let share = sinker_first as f64 / pitchers;
        assert!((0.2..0.5).contains(&share), "sinker-first pitchers {share:.2}");
    }

    /// §4.2: a gap for every aged attribute within the k range, Bloom and Longevity in range.
    #[test]
    fn blueprints_are_in_range() {
        let cfg = GenConfig::default();
        let v = class(4, 5_000);
        for g in &v {
            let (role, bp) = (g.player.role, &g.blueprint);
            assert!((-2.0..=2.0).contains(&bp.bloom) && (0.7..=1.3).contains(&bp.longevity));
            for attr in Attr::ALL {
                let gap = bp.gap[attr.index()];
                match attr.age_family() {
                    Some(f) if attr.applies(role) => {
                        // In the k range, or cut to the room above the attribute's physical limit.
                        let mean = cfg.gap_mean[f as usize];
                        let room = grade_limits(attr, role).map_or(f64::INFINITY, |(lowest, _)| grade_of(attr, role, bp.peak.get(attr)) - lowest);
                        assert!(gap <= 1.4 * mean + 1e-9 && (gap >= 0.6 * mean - 1e-9 || (gap - room).abs() < 1e-9), "{} gap {gap}", attr.name());
                    }
                    _ => assert_eq!(gap, 0.0),
                }
            }
        }
        let (m, s) = mean_sd(&v.iter().map(|g| g.blueprint.bloom).collect::<Vec<_>>());
        assert!(m.abs() < 0.06 && (0.8..1.0).contains(&s), "bloom {m:.2} sd {s:.2}");
    }
}
