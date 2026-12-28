//! Pitch-by-pitch plate appearances and lab rates (calibration-targets §5 B1).
//!
//! One pitch: the pitcher picks a type and target, releases with execution noise, the world
//! flies the ball, the batter perceives it through noisy observations and decides, the swing
//! is executed with noise, and the world resolves bat against ball. The pitch call comes
//! from geometry only (D1).

use crate::tactics::{PitchCall, Pitching, SwingCall};
use bb_agents::batter::{self, Bank, Decision, Discipline, OwnExecution, Perception, PitcherMemory, Scouting, eye_point, type_model};
use bb_agents::bunt::{self, Bunt};
use bb_agents::count_swing::CountSwing;
use bb_agents::motor::{ReleaseNoise, SwingNoise, execute_bunt, execute_release, execute_swing};
use bb_agents::pitcher::{PitchDef, PitchIntent, PitcherAttrs, plan_release, plan_release_seeded};
use bb_agents::runners_swing::RunnersSwing;
use bb_agents::swing::{
    BatterAttrs, STOP_REACTION_S, SwingTemplate, apply_placement, plan_swing, stop_reaction,
};
use bb_math::{KeyedRng, Purpose, RngKey, Vec3, m};
use bb_observe::{BallObs, Count, PitchType, ReleaseObs, spin_signature};
use bb_physics::flight::{Crossing, DT_PITCH, fly};
use bb_physics::pitch::launch;
use bb_physics::spin::decompose;
use bb_physics::zone::{Y_JUDGE, Zone, ZoneRule};
use bb_physics::{BallState, FlightEnv};
use bb_world::pitch::{BatModel, SwingResult, pitch_flight, resolve_flight};

pub const PITCHER: u16 = 0x0100;
pub const BATTER: u16 = 0x0001;

/// One arsenal entry with usage by count group (ahead, even, behind, two strikes).
#[derive(Clone, Debug)]
pub struct ArsenalPitch {
    pub def: PitchDef,
    pub usage: [f64; 4],
}

pub fn standard_arsenal() -> Vec<ArsenalPitch> {
    let p = |ty, usage| ArsenalPitch { def: PitchDef::template(ty), usage };
    vec![
        p(PitchType::FourSeam, [0.48, 0.52, 0.62, 0.40]),
        p(PitchType::Slider, [0.25, 0.22, 0.16, 0.30]),
        p(PitchType::Changeup, [0.12, 0.13, 0.14, 0.12]),
        p(PitchType::Curveball, [0.15, 0.13, 0.08, 0.18]),
    ]
}

/// Global calibration knobs (PLAN §13.2). Each multiplies one family of noise scales.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Knobs {
    pub perception: f64,
    pub command: f64,
    /// The swing's miss scale (agent-models §3.6 `K_swing`, calibration-targets `K_swingplane`):
    /// σ of vertical offset, plane tilt, reach and timing, in the motor and in the batter's
    /// own-execution model alike.
    pub swing_miss: f64,
    /// The swing's effort scale (agent-models §3.6 `K_effort`): σ of the bat speed about
    /// `BatSpeed` alone. Held at 1 in calibration (the 4.5% is sourced).
    pub swing_effort: f64,
    /// Scale of the curve still to come that he leaves out (`batter::LATE_CURVE_MISSED`). Held at
    /// 1 in games; at 0 what he decides on is his honest estimate (tests, probes).
    pub late_curve: f64,
}

impl Default for Knobs {
    fn default() -> Self {
        Self {
            perception: 1.0,
            command: 1.0,
            swing_miss: 1.0,
            swing_effort: 1.0,
            late_curve: 1.0,
        }
    }
}

impl Knobs {
    /// Calibrated perception, command, and swing-miss scales used by games. Swing effort
    /// uses the sourced σ at scale 1 (docs/calibration/2026-11-14-collision-sloped-barrel.md §9).
    /// Perception is back at 1.0 (owner Q106, 2026-12-03): the 2.9 it had made up for a batter
    /// who decided and corrected his bat on what he saw too late in the pitch; with the sourced
    /// 0.15 s delay (agent-models §3.4) it is not needed (plate-discipline note §29).
    pub fn calibrated_m3() -> Self {
        Self {
            perception: 1.0,
            command: 0.8,
            swing_miss: 1.4,
            swing_effort: 1.0,
            late_curve: 1.0,
        }
    }
}

/// Everything fixed for a batter–pitcher matchup.
#[derive(Clone)]
pub struct Matchup {
    pub env: FlightEnv,
    pub pitcher: PitcherAttrs,
    pub arsenal: Vec<ArsenalPitch>,
    pub batter: BatterAttrs,
    pub perception: Perception,
    pub discipline: Discipline,
    pub template: SwingTemplate,
    pub bat: BatModel,
    pub zone: Zone,
    pub knobs: Knobs,
    /// Scouting with exact shapes (used when `model_error` is None).
    pub scouting: Scouting,
    pub model_error: Option<ModelError>,
    /// The pitcher's cached aim per arsenal pitch: (yaw, elev, target x, target z, distance).
    pub aim_seeds: Vec<(f64, f64, f64, f64, f64)>,
}

/// Body capsule for hit-by-pitch (agent-models §3.7): a vertical
/// capsule on the batter's side of the plate.
const BODY_X: f64 = 0.80;
const BODY_R: f64 = 0.16;
/// Forward offset of the batter's torso capsule center from `SwingTemplate::pivot_y`, m [E]
/// (places the body center at +0.07 m for the default deeper box `pivot_y = -0.05 m`,
/// `docs/calibration/2026-11-29-swing-v3-geometry.md`).
const HBP_BODY_Y_OFFSET_M: f64 = 0.12;

impl Matchup {
    pub fn average() -> Self {
        Self::for_hands(bb_observe::Hand::Right, bb_observe::Hand::Right)
    }

    /// An average pitcher who throws with `throws` against an average batter standing on
    /// the `bats` side. A left-hander is the right-hander's mirror image: his release point
    /// and his pitches' spin are mirrored (agent-models §2.2), and the batter's eyes, swing
    /// and body are on the other side of the plate.
    pub fn for_hands(throws: bb_observe::Hand, bats: bb_observe::Hand) -> Self {
        let env = FlightEnv::default_env();
        let pitcher = PitcherAttrs { throws, ..PitcherAttrs::average_rhp() };
        let batter = BatterAttrs { bats, ..BatterAttrs::average_rhb() };
        let arsenal = standard_arsenal();
        let zone = Zone::for_batter(batter.height, &ZoneRule::default());
        let scouting = build_scouting(&env, &pitcher, &arsenal, &zone);
        Matchup {
            env,
            pitcher,
            arsenal,
            batter,
            perception: Perception::default(),
            discipline: Discipline::default(),
            template: SwingTemplate::default(),
            bat: BatModel::default_34in(),
            zone,
            knobs: Knobs::default(),
            aim_seeds: Vec::new(),
            scouting,
            model_error: Some(ModelError::default()),
        }
        .seeded()
    }

    /// The matchup of these two players (league-spec §10.2 item 1): this pitcher with his
    /// arsenal against this batter with his own eyes and judgment. `batter.bats` is the side
    /// he stands on against this pitcher. Template, bat, air and model error are the league's.
    pub fn of(pitcher: PitcherAttrs, arsenal: Vec<ArsenalPitch>, batter: BatterAttrs, perception: Perception, discipline: Discipline, knobs: Knobs) -> Self {
        let env = FlightEnv::default_env();
        let zone = Zone::for_batter(batter.height, &ZoneRule::default());
        let scouting = build_scouting(&env, &pitcher, &arsenal, &zone);
        Matchup { env, pitcher, arsenal, batter, perception, discipline, template: SwingTemplate::default(), bat: BatModel::default_34in(), zone, knobs, aim_seeds: Vec::new(), scouting, model_error: Some(ModelError::default()) }.seeded()
    }

    /// Recompute what depends on the attributes (call after changing them).
    pub fn refresh(&mut self) {
        self.zone = Zone::for_batter(self.batter.height, &ZoneRule::default());
        self.scouting = build_scouting(&self.env, &self.pitcher, &self.arsenal, &self.zone);
        self.aim_seeds = aim_seeds(&self.env, &self.pitcher, &self.arsenal, &self.zone);
    }

    /// [`Matchup::refresh`] for a game, where the batter's scouting is drawn with its model
    /// error (`scouting_for_pa`): the exact scouting is rebuilt only when it is the one used.
    pub fn refresh_for_game(&mut self) {
        if self.model_error.is_none() {
            return self.refresh();
        }
        self.zone = Zone::for_batter(self.batter.height, &ZoneRule::default());
        self.aim_seeds = aim_seeds(&self.env, &self.pitcher, &self.arsenal, &self.zone);
    }

    fn seeded(mut self) -> Self {
        self.aim_seeds = aim_seeds(&self.env, &self.pitcher, &self.arsenal, &self.zone);
        self
    }

    /// Initial guess for aiming `intent`, from the cached solve for its type.
    pub fn aim_guess(&self, intent: &PitchIntent) -> Option<(f64, f64)> {
        let k = self.arsenal.iter().position(|a| a.def.ty == intent.ty)?;
        let &(yaw, elev, x, z, d) = self.aim_seeds.get(k)?;
        Some((yaw + (intent.target_x - x) / d, elev + (intent.target_z - z) / d))
    }
}

/// The pitcher's game-start aim solves to the middle of the zone, one per arsenal pitch.
pub fn aim_seeds(env: &FlightEnv, p: &PitcherAttrs, arsenal: &[ArsenalPitch], zone: &Zone) -> Vec<(f64, f64, f64, f64, f64)> {
    let mid = 0.5 * (zone.bottom + zone.top);
    arsenal
        .iter()
        .map(|a| {
            let plan = plan_release(env, p, &a.def, &PitchIntent { ty: a.def.ty, target_x: 0.0, target_z: mid }).expect("zone center reachable");
            let d = (Vec3::new(0.0, Y_JUDGE, mid) - plan.r).norm();
            (plan.yaw, plan.elev, 0.0, mid, d)
        })
        .collect()
}

/// How wrong a batter's model of an unfamiliar pitcher's pitch shapes starts (agent-models
/// §3.8 σ_0) [E]. Adaptation (§3.8) shrinks it with exposure.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ModelError {
    pub spin_axis_deg: f64,
    pub spin_rate_rel: f64,
    pub efficiency: f64,
    pub speed: f64,
}

impl Default for ModelError {
    fn default() -> Self {
        Self { spin_axis_deg: 15.0, spin_rate_rel: 0.08, efficiency: 0.08, speed: 0.6 }
    }
}

/// The batter's scouting models: each type's nominal path to the middle of the zone, built
/// from the batter's *believed* shape of each pitch (true shape plus model error).
pub fn build_scouting(env: &FlightEnv, p: &PitcherAttrs, arsenal: &[ArsenalPitch], zone: &Zone) -> Scouting {
    build_scouting_with(env, p, arsenal, zone, None)
}

/// Weight of this pitcher's own shapes in a batter's first-look expectation; the rest is
/// the league-typical shape for the pitch type [E]. Real hitters expect typical movement,
/// which is why unusual spin plays up until they adapt (agent-models §3.8).
pub const OWN_SHAPE_WEIGHT: f64 = 0.6;

/// Draw a batter's initial model error for each arsenal pitch (σ_0 of agent-models §3.8),
/// including the pull toward the league-typical shape. Units: axis °, rate fraction,
/// efficiency, speed m/s, all relative to the pitcher's true shape.
pub fn draw_offsets(p: &PitcherAttrs, arsenal: &[ArsenalPitch], e: &ModelError, r: &mut KeyedRng) -> Vec<[f64; 4]> {
    let league = PitcherAttrs { throws: p.throws, height: p.height, extension: p.extension, arm_slot: p.arm_slot, ..PitcherAttrs::average_rhp() };
    let w = 1.0 - OWN_SHAPE_WEIGHT;
    arsenal
        .iter()
        .map(|a| {
            let (mine, typ) = (a.def.shape(p), a.def.shape(&league));
            [
                w * (typ.spin_axis_deg - mine.spin_axis_deg) + e.spin_axis_deg * r.truncated_normal(4.0),
                w * (typ.spin_rate / mine.spin_rate - 1.0) + e.spin_rate_rel * r.truncated_normal(4.0),
                w * (typ.efficiency - mine.efficiency) + e.efficiency * r.truncated_normal(4.0),
                w * (typ.speed - mine.speed) + e.speed * r.truncated_normal(4.0),
            ]
        })
        .collect()
}

/// How far a pitch's movement at the plate may be from the batter's picture of its type: SD
/// across and in height, m, for each arsenal pitch (agent-models §3.3, the prior of the break
/// deviation). Not a parameter: it is what the errors his picture starts with (`ModelError`,
/// when the matchup has one) and the pitcher's own pitch-to-pitch spin and speed
/// (`motor::ReleaseNoise`) do to the flight of the type as he pictures it (`sc`, never the
/// pitcher's true shape: review 2026-12-06 crossing-belief P2-2), each moved by one SD to
/// either side from the same release and added in quadrature, at the plane the zone is
/// judged at. A four-seam's 15° of axis doubt is 11 cm across (its lift turned
/// sideways); a changeup's is 11 cm in height. It was a flat 6 cm for every type and both
/// directions [E] until 2026-12-06, which left him a quarter too sure of where a pitch would
/// cross side to side (plate-discipline note §40).
pub fn break_doubt(mu: &Matchup, sc: &Scouting) -> Vec<batter::BreakDoubt> {
    let own = ReleaseNoise::new(0.0, 1.0, 1.0);
    let e = mu.model_error.unwrap_or(ModelError { spin_axis_deg: 0.0, spin_rate_rel: 0.0, efficiency: 0.0, speed: 0.0 });
    sc.types
        .iter()
        .map(|tm| {
            let b = tm.believed;
            let (r, shape, yaw, elev) = (tm.release, b.shape, b.yaw, b.elev);
            let at = |sh: &bb_physics::pitch::PitchShape| {
                let tr = fly(&mu.env, launch(r, sh, yaw, elev), 0.0, DT_PITCH, &[Crossing::YBelow(Y_JUDGE)], 2.0);
                let l = tr.last().s.r;
                (l.x, l.z)
            };
            let base = at(&shape);
            let mut var = [[0.0f64; 2]; 2];
            let mut cov = [0.0f64; 2];
            // Each error is taken one SD to both sides and the two squared shifts averaged: a
            // large turn of the axis moves the ball further one way than the other, and a
            // left-hander's pitch is the mirror of a right-hander's.
            for part in 0..7 {
                for sign in [1.0, -1.0] {
                    let mut sh = shape;
                    match part {
                        0 => sh.spin_axis_deg += sign * e.spin_axis_deg,
                        1 => sh.spin_rate *= 1.0 + sign * e.spin_rate_rel,
                        2 => sh.efficiency = (sh.efficiency + sign * e.efficiency).clamp(0.05, 1.0),
                        3 => sh.speed += sign * e.speed,
                        4 => sh.spin_axis_deg += sign * own.spin_axis_deg,
                        5 => sh.spin_rate *= 1.0 + sign * own.spin_rate_rel,
                        _ => sh.speed += sign * own.speed,
                    }
                    let q = at(&sh);
                    let who = (part >= 4) as usize;
                    var[who][0] += 0.5 * (q.0 - base.0) * (q.0 - base.0);
                    var[who][1] += 0.5 * (q.1 - base.1) * (q.1 - base.1);
                    cov[who] += 0.5 * (q.0 - base.0) * (q.1 - base.1);
                }
            }
            batter::BreakDoubt {
                picture: var[0].map(m::sqrt),
                picture_xz: cov[0],
                pitch: var[1].map(m::sqrt),
                pitch_xz: cov[1],
            }
        })
        .collect()
}

/// Scouting models built from believed shapes = true shape + per-type offsets.
pub fn build_scouting_offsets(env: &FlightEnv, p: &PitcherAttrs, arsenal: &[ArsenalPitch], zone: &Zone, offsets: &[[f64; 4]]) -> Scouting {
    build_scouting_seeded(env, p, arsenal, zone, offsets, None)
}

/// [`build_scouting_offsets`] seeded with the true pitches' solves to the middle of the zone
/// ([`aim_seeds`] for the same zone), which skips re-solving the true pitch.
pub fn build_scouting_seeded(
    env: &FlightEnv,
    p: &PitcherAttrs,
    arsenal: &[ArsenalPitch],
    zone: &Zone,
    offsets: &[[f64; 4]],
    seeds: Option<&[(f64, f64, f64, f64, f64)]>,
) -> Scouting {
    let mid = 0.5 * (zone.bottom + zone.top);
    let mut types = Vec::new();
    let mut usage = Vec::new();
    for (k, (a, o)) in arsenal.iter().zip(offsets).enumerate() {
        let (r, mut shape, guess) = match seeds.and_then(|sd| sd.get(k)) {
            Some(&(yaw, elev, ..)) => (a.def.release_point(p), a.def.shape(p), (yaw, elev)),
            None => {
                let plan = plan_release(env, p, &a.def, &PitchIntent { ty: a.def.ty, target_x: 0.0, target_z: mid }).expect("zone center reachable");
                (plan.r, plan.shape, (plan.yaw, plan.elev))
            }
        };
        shape.spin_axis_deg += o[0];
        shape.spin_rate *= 1.0 + o[1];
        shape.efficiency = (shape.efficiency + o[2]).clamp(0.05, 1.0);
        shape.speed += o[3];
        let a2 = bb_physics::pitch::aim(env, r, &shape, 0.0, mid, Some(guess));
        let s = launch(r, &shape, a2.yaw, a2.elev);
        let tr = fly(env, s, 0.0, DT_PITCH, &[Crossing::YBelow(-0.5)], 2.0);
        let d = decompose(s.w, s.v);
        let md = d.magnus_dir;
        let sig = spin_signature(md.x, md.z, d.efficiency, bb_math::units::radps_to_rpm(s.w.norm()));
        types.push(type_model(a.def.ty, tr, sig, batter::BelievedPitch { shape, yaw: a2.yaw, elev: a2.elev }));
        usage.push(a.usage.iter().sum::<f64>() / 4.0);
    }
    Scouting { types, usage }
}

/// Scouting with model error drawn from `r` (see [`draw_offsets`]).
pub fn build_scouting_with(env: &FlightEnv, p: &PitcherAttrs, arsenal: &[ArsenalPitch], zone: &Zone, err: Option<(ModelError, &mut KeyedRng)>) -> Scouting {
    match err {
        Some((e, r)) => build_scouting_offsets(env, p, arsenal, zone, &draw_offsets(p, arsenal, &e, r)),
        None => build_scouting_offsets(env, p, arsenal, zone, &vec![[0.0; 4]; arsenal.len()]),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Call {
    Ball,
    CalledStrike,
    SwingingStrike,
    Foul,
    FoulTip,
    InPlay,
    HitByPitch,
}

/// The batter's belief in one pitch type at commit: his weight on it and the three parts of
/// that weight's logarithm (before normalizing): what he expected before the pitch, how well the
/// ball's path and timing fit the type, and how well the spin he saw fits it. Diagnostics only.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TypeBelief {
    pub ty: PitchType,
    pub w: f64,
    pub log_prior: f64,
    pub log_path: f64,
    pub log_spin: f64,
    /// His believed flight time to the plate under this type, s.
    pub t_plate: f64,
    /// What he expected of this type before the pitch: the plate crossing (across, height, m)
    /// and the flight time (s), each as (mean, SD).
    pub prior: [(f64, f64); 3],
}

#[derive(Clone, Debug)]
pub struct PitchRecord {
    pub ty: PitchType,
    pub count: Count,
    pub target: (f64, f64),
    pub plate: Option<Vec3>,
    pub in_zone: bool,
    pub swung: bool,
    pub check_swing: bool,
    /// The batter's pre-pitch approach (agent-models §3.5); `decision.swing` is what weighing
    /// alone would do, so a taken pitch can show `decision.swing` true (review 2026-12-04 P3-4).
    pub approach: batter::Approach,
    pub contact: bool,
    pub call: Call,
    /// The type he reads (his dominant hypothesis) and its weight. When the runner-up is a
    /// close twin (`Bank::dominant` merges it), the weight is the two together, so it is not
    /// his belief in `read` alone: use `type_post` for that.
    pub read: PitchType,
    pub read_weight: f64,
    /// His belief in each pitch type he considered, at commit (unmerged). Diagnostics only.
    pub type_post: Vec<TypeBelief>,
    pub decision: Option<Decision>,
    /// Batted-ball facts on contact: exit speed m/s, launch angle rad, spray rad.
    pub batted: Option<(f64, f64, f64)>,
    /// On contact, the projected distance (physics-spec §12): horizontal distance from home
    /// to where the batted ball would come down to field level with nothing in its way, m
    /// (the world's own unobstructed flight, `bb_world::pitch::BattedBall`).
    pub projected_distance_m: Option<f64>,
    /// Final (adjusted) aim error at the swing's contact depth: (x, z) in m and timing in s
    /// (positive = aim later than the ball). Diagnostics only.
    pub aim_error: Option<Vec3>,
    /// Same, at commit (before adjustment).
    pub commit_error: Option<Vec3>,
    /// At the last adjustment tick, how far the batter's latest estimate still was from where
    /// he had moved his aim: (x, z) m and timing s, estimate minus aim. What the correction's
    /// limits left uncorrected of what he knew; None if no adjustment tick ran. Diagnostics only.
    pub known_gap: Option<Vec3>,
    /// At the same tick, the batter's latest estimate against the truth at the estimate's own
    /// depth: (x, z) m and timing s, as `aim_error`. Diagnostics only.
    pub est_error: Option<Vec3>,
    /// Contact time and the ball's state just after contact (for the live-ball play).
    pub contact_state: Option<(f64, BallState)>,
    /// The pitch hit the batter's body (before any contact).
    pub hit_batter: bool,
    /// The pitch reached the ground before the plate plane.
    pub bounced: bool,
    /// The executed release state (world truth, for the event log).
    pub release: BallState,
    /// The release speed the batter perceived (for anchoring the next pitch), m/s.
    pub perceived_speed: f64,
    /// Time the pitch crossed the judgment plane, if it did (s after release).
    pub t_plate: Option<f64>,
    /// The swing as executed, if the batter started one (for the timeline's bat track).
    pub swing: Option<bb_agents::swing::Swing>,
    /// The bunt he showed, also one he pulled back. `swung` tells whether he offered at the
    /// pitch.
    pub bunt: Option<Bunt>,
    /// When the batter made his swing-or-take decision (his commit tick), s after release.
    /// Presentation keeps his stance unchanged until then.
    pub t_decide: f64,
    /// The batter's strike zone the pitch was judged against (for display: hud.md step 3).
    pub zone: Zone,
}

fn rng(seed: u64, play: u32, agent: u16, purpose: Purpose, sub: u32) -> KeyedRng {
    KeyedRng::new(RngKey { game_seed: seed, play_index: play, agent_id: agent, purpose, sub_index: sub })
}

/// Share of pitches that arrive in the zone, by count group (pitcher ahead, even, behind) and,
/// with two strikes, by count (0-2, 1-2, 2-2, 3-2) [S]. Statcast 2024, five full days, 21,346
/// pitches, zone 1–9 (independent review 2026-12-02, P1-1): ahead (0-1) 45.5%, even 51.7%,
/// behind 56.9%, 0-2 30.6%, 1-2 37.7%, 2-2 46.6%, 3-2 59.6% (two-strike group 42.1%). Agrees
/// with Pebble Hunting (Miller 2026: 0-0 55–58%, 0-2 33–36%) and FanGraphs (Ciardiello 2021:
/// 0-2 36%, 2019–20). League mean about 49%.
pub const ZONE_TARGET_BY_GROUP: [f64; 3] = [0.455, 0.517, 0.569];
pub const ZONE_TARGET_TWO_STRIKES: [f64; 4] = [0.306, 0.377, 0.466, 0.596];

/// The arrival share a pitcher aims for in this count.
pub fn zone_target(count: Count) -> f64 {
    if count.strikes >= 2 {
        ZONE_TARGET_TWO_STRIKES[count.balls.min(3) as usize]
    } else {
        ZONE_TARGET_BY_GROUP[batter::count_group(count)]
    }
}

/// Offset of a pitch type's zone share from the league's [S]: MLB 2024 starters' Zone% by type
/// (FanGraphs "Know Your Averages 2024", Chamberlain's Statcast leaderboard) minus about 48.5%:
/// four-seam 54.4, slider 45.7, curveball 43.9, changeup 38.8. Sinker as four-seam, cutter
/// between, sweeper and slurve as slider, splitter and knuckle-curve with their nearest kin.
pub fn zone_offset(ty: PitchType) -> f64 {
    match ty {
        PitchType::FourSeam | PitchType::Sinker => 0.06,
        PitchType::Cutter => 0.02,
        PitchType::Slider | PitchType::Sweeper | PitchType::Slurve => -0.03,
        PitchType::Curveball | PitchType::KnuckleCurve => -0.045,
        PitchType::Changeup | PitchType::Splitter => -0.10,
    }
}

/// The pitcher's belief of how often an aim lands in the zone [E]: for an aim inside it, by
/// pitch class (the wider a pitch's spread, the more of its edge aims miss) and by where in the
/// zone he aims (toward the edges, or toward the middle when behind: about 0.08 more arrive),
/// and for a chase aim. The average pitcher's arrival shares in games (`zone_target_probe`,
/// 100 games); the same belief for every pitcher, so one with poor command walks more.
pub fn zone_arrive_if_in(ty: PitchType, central: bool) -> f64 {
    let edge = match ty {
        PitchType::FourSeam | PitchType::Sinker | PitchType::Cutter => 0.77,
        PitchType::Changeup | PitchType::Splitter => 0.74,
        PitchType::Slider | PitchType::Sweeper | PitchType::Slurve => 0.69,
        PitchType::Curveball | PitchType::KnuckleCurve => 0.64,
    };
    if central { edge + ZONE_ARRIVE_CENTRAL_GAIN } else { edge }
}
pub const ZONE_ARRIVE_CENTRAL_GAIN: f64 = 0.08;
pub const ZONE_ARRIVE_IF_OUT: f64 = 0.25;
/// Chase aims: nearest distance outside the zone's edge, and the depth of the band beyond it, m [E].
pub const CHASE_NEAR_M: f64 = 0.05;
pub const CHASE_DEPTH_M: f64 = 0.12;

/// Share of pitches aimed inside the zone so that, by the pitcher's belief of his own spread,
/// the expected arrival share is the count's target plus the type's offset.
pub fn aim_in_zone_share(ty: PitchType, count: Count) -> f64 {
    aim_in_zone_share_told(ty, count, Pitching::Normal)
}

/// [`aim_in_zone_share`] for a pitcher told how to pitch.
fn aim_in_zone_share_told(ty: PitchType, count: Count, told: Pitching) -> f64 {
    let want = zone_target(told.strikes_as_at(count)) + zone_offset(ty);
    let central = told.aims_central(count);
    ((want - ZONE_ARRIVE_IF_OUT) / (zone_arrive_if_in(ty, central) - ZONE_ARRIVE_IF_OUT)).clamp(0.02, 0.98)
}

/// The pitcher's target map for one pitch type in one count, as weighted boxes: (share, x low,
/// x high, z low, z high), m. It is the map [`choose_pitch`] draws from, written out so the
/// batter's scouting can know it; a test holds the two together.
pub fn target_boxes(zone: &Zone, ty: PitchType, count: Count) -> [(f64, f64, f64, f64, f64); 4] {
    let (hw, mid, hh) = (zone.half_width, 0.5 * (zone.bottom + zone.top), 0.5 * (zone.top - zone.bottom));
    let p = aim_in_zone_share(ty, count);
    let spread = if batter::count_group(count) == 2 { 0.5 } else { 0.85 };
    if is_breaking_aim(ty) {
        [
            (p, -spread * hw, spread * hw, mid - 0.05 - spread * hh, mid - 0.05 + spread * hh),
            (1.0 - p, -1.2 * hw, 1.2 * hw, zone.bottom - CHASE_NEAR_M - CHASE_DEPTH_M, zone.bottom - CHASE_NEAR_M),
            (0.0, 0.0, 0.0, 0.0, 0.0),
            (0.0, 0.0, 0.0, 0.0, 0.0),
        ]
    } else {
        let q = 1.0 - p;
        let (near, far) = (hw + CHASE_NEAR_M, hw + CHASE_NEAR_M + CHASE_DEPTH_M);
        [
            (p, -spread * hw, spread * hw, mid - spread * hh, mid + spread * hh),
            (0.5 * q, -hw, hw, zone.top + CHASE_NEAR_M, zone.top + CHASE_NEAR_M + CHASE_DEPTH_M),
            (0.25 * q, -far, -near, mid - hh, mid + hh),
            (0.25 * q, near, far, mid - hh, mid + hh),
        ]
    }
}

/// The types aimed like a breaking ball: low in the zone and, for a chase, below it.
fn is_breaking_aim(ty: PitchType) -> bool {
    matches!(ty, PitchType::Slider | PitchType::Curveball | PitchType::Sweeper | PitchType::Slurve | PitchType::KnuckleCurve | PitchType::Splitter | PitchType::Changeup)
}

/// Where the batter expects each arsenal pitch to cross the plate in this count (agent-models
/// §3.3): the mean and spread of the pitcher's target map for the type, with the scatter of
/// his command about a target (his release-angle SD times the distance to the plate).
pub fn location_beliefs(mu: &Matchup, count: Count) -> Vec<batter::LocPrior> {
    let mid = 0.5 * (mu.zone.bottom + mu.zone.top);
    mu.arsenal
        .iter()
        .map(|a| {
            let (mut mx, mut mz, mut qx, mut qz) = (0.0, 0.0, 0.0, 0.0);
            for (w, x0, x1, z0, z1) in target_boxes(&mu.zone, a.def.ty, count) {
                let (cx, cz) = (0.5 * (x0 + x1), 0.5 * (z0 + z1));
                mx += w * cx;
                mz += w * cz;
                qx += w * (cx * cx + (x1 - x0) * (x1 - x0) / 12.0);
                qz += w * (cz * cz + (z1 - z0) * (z1 - z0) / 12.0);
            }
            let d = (Vec3::new(0.0, Y_JUDGE, mid) - a.def.release_point(&mu.pitcher)).norm();
            let cmd = ReleaseNoise::new(mu.pitcher.command, a.def.command_mult, mu.knobs.command).angle * d;
            batter::LocPrior { x: mx, z: mz, sx: m::sqrt((qx - mx * mx).max(0.0) + cmd * cmd), sz: m::sqrt((qz - mz * mz).max(0.0) + cmd * cmd) }
        })
        .collect()
}

/// Bootstrap pitch selection (agent-models §2.4): usage by count group, then a target from
/// a count-based zone map. Sampling is a decision, not an outcome (D1).
pub fn choose_pitch(mu: &Matchup, count: Count, seed: u64, play: u32) -> PitchIntent {
    choose_pitch_told(mu, count, seed, play, Pitching::Normal)
}

/// [`choose_pitch`] by a pitcher told how to pitch (`crate::tactics`).
fn choose_pitch_told(
    mu: &Matchup,
    count: Count,
    seed: u64,
    play: u32,
    told: Pitching,
) -> PitchIntent {
    let mut r = rng(seed, play, PITCHER, Purpose::PitchSelection, 0);
    let g = batter::count_group(count);
    let tot: f64 = mu.arsenal.iter().map(|a| a.usage[g]).sum();
    let mut u = r.uniform() * tot;
    let mut ty = mu.arsenal[0].def.ty;
    for a in &mu.arsenal {
        if u < a.usage[g] {
            ty = a.def.ty;
            break;
        }
        u -= a.usage[g];
    }
    let z = &mu.zone;
    let mid = 0.5 * (z.bottom + z.top);
    let hh = 0.5 * (z.top - z.bottom);
    let breaking = matches!(ty, PitchType::Slider | PitchType::Curveball | PitchType::Sweeper | PitchType::Slurve | PitchType::KnuckleCurve | PitchType::Splitter | PitchType::Changeup);
    let p_zone = aim_in_zone_share_told(ty, count, told);
    let (x, zt) = if r.uniform() < p_zone {
        // In the zone, toward the edges unless behind in the count.
        let spread = if told.aims_central(count) { 0.5 } else { 0.85 };
        let x = (2.0 * r.uniform() - 1.0) * spread * z.half_width;
        let zz = mid + (2.0 * r.uniform() - 1.0) * spread * hh - if breaking { 0.05 } else { 0.0 };
        (x, zz)
    } else if breaking {
        // Chase: below the zone and/or off the glove-side corner (the shadow and chase zones).
        let x = (2.0 * r.uniform() - 1.0) * z.half_width * 1.2;
        (x, z.bottom - CHASE_NEAR_M - CHASE_DEPTH_M * r.uniform())
    } else {
        // Fastball chase: above, or off either edge.
        if r.uniform() < 0.5 {
            ((2.0 * r.uniform() - 1.0) * z.half_width, z.top + CHASE_NEAR_M + CHASE_DEPTH_M * r.uniform())
        } else {
            let side = if r.uniform() < 0.5 { -1.0 } else { 1.0 };
            (side * (z.half_width + CHASE_NEAR_M + CHASE_DEPTH_M * r.uniform()), mid + (2.0 * r.uniform() - 1.0) * hh)
        }
    };
    PitchIntent { ty, target_x: x, target_z: zt }
}

fn body_hit(mu: &Matchup, tr: &bb_physics::flight::Trajectory) -> bool {
    let side = match mu.batter.bats {
        bb_observe::Hand::Right => -1.0,
        bb_observe::Hand::Left => 1.0,
    };
    let bx = side * BODY_X;
    let by = mu.template.pivot_y + HBP_BODY_Y_OFFSET_M;
    let (z0, z1) = (0.25, 0.80 * mu.batter.height);
    let reach = BODY_R + mu.env.ball.radius;
    tr.knots.iter().any(|k| {
        let r = k.s.r;
        if r.y < by - 0.35 || r.y > by + 0.45 {
            return false;
        }
        let dz = if r.z < z0 { z0 - r.z } else if r.z > z1 { r.z - z1 } else { 0.0 };
        let dx = r.x - bx;
        let dy = r.y - by;
        dx * dx + dy * dy + dz * dz <= reach * reach
    })
}

/// Simulate one pitch at `count`, with the batter's scouting models `sc`.
pub fn simulate_pitch(mu: &Matchup, sc: &Scouting, count: Count, seed: u64, play: u32) -> PitchRecord {
    let bs = break_doubt(mu, sc);
    simulate_pitch_ctx(mu, sc, count, seed, play, &bs, None, None)
}

/// [`simulate_pitch`] with per-type break-spread beliefs (from in-game adaptation) and the
/// previous pitch type seen in this plate appearance (sequence prior, agent-models §3.1).
#[allow(clippy::too_many_arguments)]
pub fn simulate_pitch_ctx(mu: &Matchup, sc: &Scouting, count: Count, seed: u64, play: u32, break_sigma: &[batter::BreakDoubt], prev_read: Option<PitchType>, last_speed: Option<f64>) -> PitchRecord {
    simulate_pitch_tired(mu, sc, count, seed, play, break_sigma, prev_read, last_speed, bb_agents::fatigue::Tired::FRESH)
}

/// [`simulate_pitch_ctx`] thrown by a pitcher `tired` by his work so far (agent-models §2.5):
/// his arm speed and spin capacity fall and his release noise (angle and speed) grows. He
/// chooses and aims the pitch as he always does; the batter's model of him is unchanged.
#[allow(clippy::too_many_arguments)]
pub fn simulate_pitch_tired(
    mu: &Matchup,
    sc: &Scouting,
    count: Count,
    seed: u64,
    play: u32,
    break_sigma: &[batter::BreakDoubt],
    prev_read: Option<PitchType>,
    last_speed: Option<f64>,
    tired: bb_agents::fatigue::Tired,
) -> PitchRecord {
    simulate_pitch_called(
        mu,
        sc,
        count,
        seed,
        play,
        break_sigma,
        prev_read,
        last_speed,
        tired,
        PitchCall::default(),
    )
}

/// [`simulate_pitch_tired`] with what each manager told his man to do. The batter's picture of
/// the pitcher does not change: he is not told how he is pitched to.
#[allow(clippy::too_many_arguments)]
pub fn simulate_pitch_called(
    mu: &Matchup,
    sc: &Scouting,
    count: Count,
    seed: u64,
    play: u32,
    break_sigma: &[batter::BreakDoubt],
    prev_read: Option<PitchType>,
    last_speed: Option<f64>,
    tired: bb_agents::fatigue::Tired,
    call: PitchCall,
) -> PitchRecord {
    // His swing for this count, the runners and the outs (agent-models §3.6).
    let (hitter, template) = CountSwing::at(count).apply(&mu.batter, &mu.template);
    let (hitter, template) =
        RunnersSwing::at(hitter.bats, call.situation).apply(&hitter, &template);
    let intent = choose_pitch_told(mu, count, seed, play, call.pitching);
    let def = &mu.arsenal.iter().find(|a| a.def.ty == intent.ty).unwrap().def;
    let worn;
    let arm = if tired.is_fresh() {
        &mu.pitcher
    } else {
        worn = PitcherAttrs { arm_speed: mu.pitcher.arm_speed * tired.speed, spin_capacity: mu.pitcher.spin_capacity * tired.spin, ..mu.pitcher.clone() };
        &worn
    };
    let plan = plan_release_seeded(&mu.env, arm, def, &intent, mu.aim_guess(&intent)).expect("reachable target");
    let mut noise = ReleaseNoise::new(mu.pitcher.command, def.command_mult, mu.knobs.command * tired.command);
    noise.speed *= tired.command;
    let release: BallState = execute_release(&plan, &noise, &mut rng(seed, play, PITCHER, Purpose::PitchRelease, 0)).state;

    // World: the pitch's own flight (independent of the swing until contact).
    let free = pitch_flight(&mu.env, release);
    let t_plate = free.find(Crossing::YBelow(Y_JUDGE));

    // ---- Perception (agent-models §3.2–§3.3). Observations are built here from the true
    // flight plus noise; the batter only ever receives the noisy values.
    let pc = &mu.perception;
    // The perception scale multiplies the angle, spin and release noises, not the time-to-arrival
    // Weber fraction: that one stays at its sourced size (trained observers 0.05–0.13, Landwehr et
    // al. 2013 Table 1; owner Q95, plate-discipline note §9).
    let kp = mu.knobs.perception;
    let eye = match call.swing {
        SwingCall::Bunt(_) => bunt::eye_point(mu.batter.bats, mu.batter.height),
        _ => eye_point(mu.batter.bats, mu.batter.height),
    };
    let mut pr = rng(seed, play, BATTER, Purpose::BatterPerception, 0);
    let rel_sigma = batter::RELEASE_SIGMA * kp;
    let rel_obs = ReleaseObs {
        t: 0.0,
        r: release.r + Vec3::new(rel_sigma * pr.truncated_normal(4.0), 0.0, rel_sigma * pr.truncated_normal(4.0)),
        sigma: rel_sigma,
    };
    // Prior over types: usage by count, then the sequence factor (repeats slightly less
    // expected, agent-models §3.1).
    let g = batter::count_group(count);
    let mut prior: Vec<f64> = mu
        .arsenal
        .iter()
        .map(|a| a.usage[g] * if Some(a.def.ty) == prev_read { SEQ_REPEAT } else { 1.0 })
        .collect();
    let ps: f64 = prior.iter().sum();
    prior.iter_mut().for_each(|p| *p /= ps);
    let (wp, wi) = (m::sqrt(pc.persistent_share), m::sqrt(1.0 - pc.persistent_share));
    let bias = batter::BiasPrior { ang: pc.sigma_ang * kp * wp, tau_rel: pc.weber * wp, curve: batter::CURVE_WEBER };
    let mut bank = Bank::new_anchored(sc, &prior, &rel_obs, eye, break_sigma, bias, last_speed, &location_beliefs(mu, count));
    let prior0: Vec<[(f64, f64); 3]> = bank.hyps.iter().map(|h| { let (at, cov) = (h.plate().to_array(), h.plate_cov()); [0, 1, 2].map(|i| (at[i], m::sqrt(cov.r[i][i]))) }).collect();
    let d = decompose(release.w, release.v);
    let true_sig = spin_signature(d.magnus_dir.x, d.magnus_dir.z, d.efficiency, bb_math::units::radps_to_rpm(release.w.norm()));
    let spin_z = [pr.truncated_normal(4.0), pr.truncated_normal(4.0), pr.truncated_normal(4.0)];
    // This pitch's persistent misjudgments (the bias states' true values).
    let pers = [bias.ang * pr.truncated_normal(4.0), bias.ang * pr.truncated_normal(4.0), bias.tau_rel * pr.truncated_normal(4.0)];
    let t_cross_true = t_plate.unwrap_or(free.last().t);
    // The fractions by which he misjudges the path's bow away from its release→plate chord,
    // across and in height (agent-models §3.3, *Misjudged curve*; owner Q103). Appended draws.
    let curve_err = [bias.curve * pr.truncated_normal(4.0), bias.curve * pr.truncated_normal(4.0)];
    let p_cross = free.at(t_cross_true).0;

    let observe = |bank: &mut Bank, i: u32| -> Option<f64> {
        let t = 0.010 * (i + 1) as f64;
        let (p, v) = free.at(t);
        if p.y - eye.y < pc.blank_dist || t >= free.last().t {
            return None;
        }
        let mut r = rng(seed, play, BATTER, Purpose::BatterPerception, i + 1);
        // Where he sees it: the chord at this flight progress plus (1 + ε) times the true bow.
        let f = t / t_cross_true;
        let chord = release.r * (1.0 - f) + p_cross * f;
        let seen = Vec3::new(chord.x + (1.0 + curve_err[0]) * (p.x - chord.x), p.y, chord.z + (1.0 + curve_err[1]) * (p.z - chord.z));
        let (az, el) = batter::angles(eye, seen);
        let dv = p - eye;
        let omega = dv.cross(v).norm() / dv.norm_sq();
        let sa = pc.angular_sigma(omega) * kp * wi;
        let tau = (t_cross_true - t).max(0.0);
        let tau_obs = (tau * (1.0 + pers[2] + pc.weber * wi * r.truncated_normal(4.0))).max(0.0);
        let ss = pc.sigma_s0 * kp / m::sqrt(1.0 + t / pc.tau_s);
        let obs = BallObs {
            t,
            az: az + pers[0] + sa * r.truncated_normal(4.0),
            el: el + pers[1] + sa * r.truncated_normal(4.0),
            sigma_ang: sa,
            tau: tau_obs,
            // From the perceived τ only (Codex M3 review #2).
            sigma_tau: pc.weber * wi * tau_obs.max(0.02),
            spin_cue: [true_sig[0] + ss * spin_z[0], true_sig[1] + ss * spin_z[1], true_sig[2] + ss * spin_z[2]],
            sigma_spin: ss,
        };
        bank.observe(sc, &obs);
        Some(t)
    };

    let bunts = match call.swing {
        SwingCall::Bunt(kind) => Some(kind),
        _ => None,
    };
    // ---- Observe until commit: the start of a swing, or for a bunt the last moment at which he
    // can still pull the bat back.
    let before_arrival = if bunts.is_some() {
        STOP_REACTION_S
    } else {
        mu.batter.t_swing + pc.latency
    };
    let mut i = 0u32;
    let mut t_now = 0.0;
    loop {
        let t_commit = bank.arrival() - before_arrival;
        if t_now >= t_commit {
            break;
        }
        match observe(&mut bank, i) {
            Some(t) => t_now = t,
            None => break,
        }
        i += 1;
    }
    let t_decide = t_now;
    let zone = (mu.zone.bottom, mu.zone.top);
    let post = bank.posterior();
    let type_post: Vec<TypeBelief> = post
        .iter()
        .zip(&bank.hyps)
        .zip(&prior0)
        .map(|((c, h), &prior)| TypeBelief { ty: c.ty, w: c.w, log_prior: h.log_prior, log_path: h.log_lik, log_spin: h.log_spin, t_plate: h.believed()[2], prior })
        .collect();
    let aim = bank.dominant();
    let own = OwnExecution { vertical: mu.batter.bat_control * mu.knobs.swing_miss, timing: mu.batter.timing * mu.knobs.swing_miss };
    let depth = |x: f64| match bunts {
        Some(_) => bunt::CONTACT_Y_M,
        None => template.contact_y(&hitter, x),
    };
    // Where to aim: the dominant hypothesis' path at contact depth; if that prediction is
    // unavailable, its plate-plane mean (Codex M3 review #8).
    let aim_of = |bank: &Bank, c: &batter::Component| -> (Vec3, f64) {
        bank.point_at_depth(sc, c.ty, depth(c.mean.x))
            .unwrap_or((Vec3::new(c.mean.x, Y_JUDGE, c.mean.y), bank.t_release + c.mean.z))
    };
    // The doubt he will have when his bat stops adjusting (agent-models §3.5; owner Q105): his
    // looks until the cut-off before his planned contact, then what the bat cannot follow from
    // his plan at commit (`t_commit`, `t_aim0`; review 2026-12-04 P3-1, P2-2).
    let v_adj = mu.batter.adjustability;
    let doubt_at = |bank: &Bank, t_now: f64, t_aim: f64, t_commit: f64, t_aim0: f64| {
        let post = bank.posterior();
        let mut d = bank.expected_doubt(sc, pc, kp * wi, pc.weber * wi, t_now, t_aim - mu.template.adj_cutoff_s);
        let lim_xz = v_adj * (t_aim - mu.template.adj_cutoff_s - t_commit).max(0.0);
        let lim_t = mu.template.adj_phase_frac * (t_aim0 - (t_commit + pc.latency)).max(0.0);
        batter::with_bat_limit(&post, &mut d, [lim_xz, lim_xz, lim_t]);
        d
    };
    // Whether to swing he judges with the curve still to come partly left out (agent-models §3.3,
    // *The curve still to come*). His bat goes to where his later looks put the ball.
    let accel = {
        let dv = free.at(t_cross_true).1 - release.v;
        (dv.x / t_cross_true, dv.z / t_cross_true)
    };
    let judged = |of: &[batter::Component], t: f64| -> Vec<batter::Component> {
        let miss =
            batter::late_curve_miss(accel, t_cross_true - t).map(|m| m * mu.knobs.late_curve);
        of.iter().map(|c| c.moved(miss)).collect()
    };
    let edge = call.swing.threshold();
    let t_aim_plan = aim_of(&bank, &aim).1;
    let doubt = doubt_at(&bank, t_now, t_aim_plan, t_now, t_aim_plan);
    let dec = batter::decide(
        &judged(&post, t_now),
        &judged(&doubt, t_now),
        judged(&[aim], t_now)[0],
        count,
        zone,
        &mu.discipline,
        own,
        edge - batter::STOP_OPTION_RUNS,
        mu.env.ball.radius,
    );

    // ---- Swing: planned and executed at commit, then adjusted causally (agent-models §3.6).
    let mut swing_res = SwingResult::NoSwing;
    let mut swing_done = None;
    let mut resolved_pitch = free.clone();
    let (mut aim_error, mut commit_error, mut known_gap, mut est_error) = (None, None, None, None);
    let truth_err = |p: Vec3, t: f64| -> Option<Vec3> {
        let tt = free.find(Crossing::YBelow(p.y))?;
        let q = free.at(tt).0;
        Some(Vec3::new(p.x - q.x, p.z - q.z, t - tt))
    };
    // The pre-pitch approach (agent-models §3.5): on a share of pitches set by the count the
    // batter has decided before the pitch to take it, whatever he then sees (owner Q100), or to
    // swing at any pitch he believes is down the middle (owner Q110).
    let approach = batter::approach(count, rng(seed, play, BATTER, Purpose::AgentPolicy, 0).uniform());
    let mut swung = match approach {
        batter::Approach::Take => false,
        batter::Approach::Weigh => dec.swing,
        batter::Approach::Sit => dec.swing || dec.heart,
    };
    match call.swing {
        SwingCall::Never => swung = false,
        SwingCall::Always => swung = true,
        SwingCall::Bunt(_) => swung = false,
        _ => {}
    }
    let mut bunt_done = None;
    if let Some(kind) = bunts {
        let offers = dec.p_strike >= bunt::OFFERS_AT;
        let spray = bunt::wanted_spray(
            kind,
            hitter.bats,
            call.situation.on,
            rng(seed, play, BATTER, Purpose::AgentPolicy, 1).uniform(),
        );
        let off = execute_bunt(
            &hitter,
            mu.knobs.swing_miss,
            &mut rng(seed, play, BATTER, Purpose::SwingExecution, 0),
        );
        let reach = bunt::Reach {
            barrel: mu.bat.profile.length() - mu.bat.contact.ss_from_tip,
            cm: mu.bat.mass.u_cm,
        };
        let hold =
            |at: Vec3, t: f64| Bunt::plan(&hitter, &template, kind, reach, at, t, spray).held(off);
        let (mut at, mut t_at) = aim_of(&bank, &aim);
        commit_error = truth_err(at, t_at);
        // He follows the ball with the barrel for as long as his hands can answer his eyes.
        while offers && t_now + 0.010 <= t_at - bunt::FOLLOWS_UNTIL_S {
            match observe(&mut bank, i) {
                Some(t) => t_now = t,
                None => break,
            }
            i += 1;
            (at, t_at) = aim_of(&bank, &bank.dominant());
        }
        let mut b = hold(at, t_at);
        if offers {
            aim_error = truth_err(at, t_at);
            let res = resolve_flight(&mu.env, free.clone(), Some(&b), &mu.bat);
            swing_res = res.swing;
            swung = true;
        } else {
            b.t_back = Some(t_decide + STOP_REACTION_S - bunt::PULL_BACK_S);
        }
        bunt_done = Some(b);
    }
    let mut check = false;
    if swung && bunts.is_none() {
        let (mut cur, mut t_aim) = aim_of(&bank, &aim);
        commit_error = truth_err(cur, t_aim);
        let off = Vec3::new(0.0, 0.0, mu.template.aim_offset_z);
        let planner = |p: Vec3, t: f64| {
            let a = p + off;
            plan_swing(&hitter, &template, &mu.bat.profile, &mu.bat.mass, mu.bat.contact.ss_from_tip, a, t, template.attack_angle_at(&hitter, a))
        };
        let sn = SwingNoise::new(&mu.batter, mu.knobs.swing_miss, mu.knobs.swing_effort);
        let ex = execute_swing(&planner(cur, t_aim), &sn, &mut rng(seed, play, BATTER, Purpose::SwingExecution, 0), &mut rng(seed, play, BATTER, Purpose::SwingEffort, 0));
        let t_commit = t_now;
        let mut swing = ex.swing;
        swing.start_no_earlier_than(t_commit);
        // Phase rate may change ±10% over the swing still to come after motor latency.
        let dt_lim = mu.template.adj_phase_frac * (t_aim - (t_commit + pc.latency)).max(0.0);
        let t_aim0 = t_aim;
        let stop_s = stop_reaction(&mut rng(seed, play, BATTER, Purpose::SwingStop, 0));
        let v_adj = mu.batter.adjustability;
        let mut t_last = t_commit;
        loop {
            let t_cut = t_aim - mu.template.adj_cutoff_s;
            if t_now + 0.010 > t_cut {
                break;
            }
            match observe(&mut bank, i) {
                Some(t) => t_now = t,
                None => break,
            }
            i += 1;
            let post2 = bank.posterior();
            let dom = bank.dominant();
            // He can stop the swing only until his commit point (agent-models §3.6; owner Q107).
            if t_now + stop_s < swing.t_c {
                // His bat has already moved toward his new estimate, so the limit counts from
                // where it is now (approximately: the remaining budget from his commit plan).
                let doubt2 = doubt_at(&bank, t_now, t_aim, t_commit, t_aim0);
                let d2 = batter::decide(
                    &judged(&post2, t_now),
                    &judged(&doubt2, t_now),
                    judged(&[dom], t_now)[0],
                    count,
                    zone,
                    &mu.discipline,
                    own,
                    edge,
                    mu.env.ball.radius,
                );
                let sitting_on_it = approach == batter::Approach::Sit && d2.heart;
                if d2.ev_swing - d2.ev_take < edge - batter::CHECK_THETA_RUNS
                    && !sitting_on_it
                    && call.swing != SwingCall::Always
                {
                    // Brake after motor latency; the rules judge the result (rules-spec §4.5).
                    swing.brake(t_now + stop_s);
                    check = true;
                    break;
                }
            }
            // Bounded move of the aim toward the new estimate since the last tick.
            let (want, t_want) = aim_of(&bank, &dom);
            let lim = v_adj * (t_now - t_last);
            t_last = t_now;
            let dx = (want.x - cur.x).clamp(-lim, lim);
            let dz = (want.z - cur.z).clamp(-lim, lim);
            let nx = cur.x + dx;
            cur = Vec3::new(nx, depth(nx), cur.z + dz);
            t_aim = t_aim0 + (t_want - t_aim0).clamp(-dt_lim, dt_lim);
            known_gap = Some(Vec3::new(want.x - cur.x, want.z - cur.z, t_want - t_aim));
            est_error = truth_err(want, t_want);
            // The same executed placement deviation rides on the adjusted plan.
            let mut s2 = apply_placement(&planner(cur, t_aim), &ex.placement);
            s2.start_no_earlier_than(t_commit);
            s2.t_brake = swing.t_brake;
            s2.brake_s = swing.brake_s;
            swing = s2;
        }
        aim_error = truth_err(cur, t_aim);
        let res = resolve_flight(&mu.env, free.clone(), Some(&swing), &mu.bat);
        resolved_pitch = res.pitch;
        swing_res = res.swing;
        swing_done = Some(swing);
        // Any contact is a swing; otherwise a braked swing is judged by its yaw.
        let contact = matches!(swing_res, SwingResult::Contact(_));
        swung = contact || swing.judged_swing();
    }

    let plate = t_plate.map(|t| free.at(t).0);
    let bounced = t_plate.is_none() || free.stop == Some(1) && free.last().t < t_plate.unwrap_or(f64::INFINITY);
    let in_zone = match plate {
        Some(p) if !bounced => mu.zone.is_strike(p.x, p.z, mu.env.ball.radius),
        _ => false,
    };
    let contact_state = match &swing_res {
        SwingResult::Contact(b) => Some((b.contact.point.t, b.contact.ball_after)),
        _ => None,
    };
    let hit_batter = !matches!(swing_res, SwingResult::Contact(_)) && body_hit(mu, &free);
    let projected_distance_m = match &swing_res {
        SwingResult::Contact(b) => Some(b.projected_distance),
        _ => None,
    };
    let (call, batted, contact) = match &swing_res {
        SwingResult::Contact(b) => {
            let land = b.flight.last().s.r;
            let fair = land.y > 0.0 && land.x.abs() <= land.y;
            // No catcher exists yet, so no contact can be a caught foul tip (rules-spec §4.4):
            // backward contact is a foul.
            let call = if fair { Call::InPlay } else { Call::Foul };
            (call, Some((b.exit_speed, b.launch_angle, b.spray_angle)), true)
        }
        _ if swung => (Call::SwingingStrike, None, false),
        _ => {
            if body_hit(mu, &free) {
                (Call::HitByPitch, None, false)
            } else if in_zone {
                (Call::CalledStrike, None, false)
            } else {
                (Call::Ball, None, false)
            }
        }
    };
    let _ = &resolved_pitch;
    PitchRecord {
        ty: intent.ty,
        count,
        target: (intent.target_x, intent.target_z),
        plate,
        in_zone,
        swung,
        check_swing: check,
        approach,
        contact,
        call,
        read: aim.ty,
        read_weight: aim.w,
        type_post,
        decision: Some(dec),
        batted,
        projected_distance_m,
        aim_error,
        commit_error,
        known_gap,
        est_error,
        contact_state,
        hit_batter,
        bounced,
        release,
        perceived_speed: bank.perceived_speed(sc),
        t_plate,
        swing: swing_done,
        bunt: bunt_done,
        t_decide,
        zone: mu.zone,
    }
}

/// Factor on the prior of the type just seen in this PA (agent-models §3.1) [E].
pub const SEQ_REPEAT: f64 = 0.85;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaResult {
    Strikeout,
    Walk,
    HitByPitch,
    InPlay,
    /// The liveness guard stopped an endless plate appearance: a model bug, not a result.
    Unresolved,
}

/// Liveness guard for one plate appearance; play-index spacing between PAs must exceed it.
pub const MAX_PA_PITCHES: usize = 200;
/// Play-index stride between plate appearances in batch runs.
pub const PA_PLAY_STRIDE: u32 = 1000;

#[derive(Clone, Debug)]
pub struct PaRecord {
    pub pitches: Vec<PitchRecord>,
    pub result: PaResult,
    pub called_third: bool,
}

/// The batter's scouting for one plate appearance: exact, or with fresh model error drawn
/// from the keyed RNG (the cage treats each PA as facing an unfamiliar pitcher).
pub fn scouting_for_pa(mu: &Matchup, seed: u64, first_play: u32) -> std::borrow::Cow<'_, Scouting> {
    match mu.model_error {
        None => std::borrow::Cow::Borrowed(&mu.scouting),
        Some(e) => {
            let mut r = rng(seed, first_play, BATTER, Purpose::BatterPerception, 1_000_000);
            let offsets = draw_offsets(&mu.pitcher, &mu.arsenal, &e, &mut r);
            let seeds = (mu.aim_seeds.len() == mu.arsenal.len()).then_some(mu.aim_seeds.as_slice());
            std::borrow::Cow::Owned(build_scouting_seeded(&mu.env, &mu.pitcher, &mu.arsenal, &mu.zone, &offsets, seeds))
        }
    }
}

/// Simulate a plate appearance. Play indices `first_play..` are used for the pitches.
pub fn simulate_pa(mu: &Matchup, seed: u64, first_play: u32) -> PaRecord {
    let sc = scouting_for_pa(mu, seed, first_play);
    let sc: &Scouting = &sc;
    let mut count = Count::default();
    let mut pitches = Vec::new();
    let mut play = first_play;
    let bs = break_doubt(mu, sc);
    loop {
        let prev = pitches.last().map(|p: &PitchRecord| p.read);
        let last_v = pitches.last().map(|p: &PitchRecord| p.perceived_speed);
        let rec = simulate_pitch_ctx(mu, sc, count, seed, play, &bs, prev, last_v);
        play += 1;
        let call = rec.call;
        pitches.push(rec);
        match call {
            Call::Ball => {
                count.balls += 1;
                if count.balls == 4 {
                    return PaRecord { pitches, result: PaResult::Walk, called_third: false };
                }
            }
            Call::CalledStrike | Call::SwingingStrike | Call::FoulTip => {
                count.strikes += 1;
                if count.strikes == 3 {
                    return PaRecord { pitches, result: PaResult::Strikeout, called_third: call == Call::CalledStrike };
                }
            }
            Call::Foul => {
                if count.strikes < 2 {
                    count.strikes += 1;
                }
            }
            Call::HitByPitch => return PaRecord { pitches, result: PaResult::HitByPitch, called_third: false },
            Call::InPlay => return PaRecord { pitches, result: PaResult::InPlay, called_third: false },
        }
        if pitches.len() >= MAX_PA_PITCHES {
            // Liveness guard: report it, never substitute a baseball result (D1).
            return PaRecord { pitches, result: PaResult::Unresolved, called_third: false };
        }
    }
}

/// Plate-discipline and batted-ball rates (calibration-targets §4.4, §5).
#[derive(Clone, Debug, Default)]
pub struct B1Report {
    pub pa: u32,
    pub unresolved: u32,
    pub k: u32,
    pub bb: u32,
    pub hbp: u32,
    pub bip: u32,
    pub pitches: u32,
    pub zone: u32,
    pub first_pitch_strikes: u32,
    pub swings: u32,
    pub z_swings: u32,
    pub o_swings: u32,
    pub contacts: u32,
    pub z_contacts: u32,
    pub o_contacts: u32,
    pub whiffs: u32,
    pub fouls: u32,
    pub called_k: u32,
    pub checks: u32,
    pub bbe_ev: Vec<f64>,
    pub bbe_la: Vec<f64>,
}

impl B1Report {
    pub fn add(&mut self, pa: &PaRecord) {
        self.pa += 1;
        match pa.result {
            PaResult::Strikeout => {
                self.k += 1;
                self.called_k += pa.called_third as u32;
            }
            PaResult::Walk => self.bb += 1,
            PaResult::HitByPitch => self.hbp += 1,
            PaResult::InPlay => self.bip += 1,
            PaResult::Unresolved => self.unresolved += 1,
        }
        if let Some(f) = pa.pitches.first() {
            self.first_pitch_strikes += matches!(f.call, Call::CalledStrike | Call::SwingingStrike | Call::Foul | Call::FoulTip | Call::InPlay) as u32;
        }
        for p in &pa.pitches {
            self.pitches += 1;
            self.zone += p.in_zone as u32;
            self.checks += p.check_swing as u32;
            if p.swung {
                self.swings += 1;
                if p.in_zone { self.z_swings += 1 } else { self.o_swings += 1 }
                if p.contact {
                    self.contacts += 1;
                    if p.in_zone { self.z_contacts += 1 } else { self.o_contacts += 1 }
                } else {
                    self.whiffs += 1;
                }
            }
            if matches!(p.call, Call::Foul | Call::FoulTip) {
                self.fouls += 1;
            }
            if let Some((ev, la, _)) = p.batted {
                self.bbe_ev.push(bb_math::units::mps_to_mph(ev));
                self.bbe_la.push(la.to_degrees());
            }
        }
    }

    fn pct(a: u32, b: u32) -> f64 {
        100.0 * a as f64 / b.max(1) as f64
    }

    /// (id, metric, value, target, envelope low, envelope high)
    pub fn rows(&self) -> Vec<(&'static str, &'static str, f64, f64, f64, f64)> {
        let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len().max(1) as f64;
        let sd = |v: &[f64]| {
            let mu = mean(v);
            (v.iter().map(|x| (x - mu) * (x - mu)).sum::<f64>() / v.len().max(1) as f64).sqrt()
        };
        let hard = self.bbe_ev.iter().filter(|&&e| e >= 95.0).count() as u32;
        let n = self.bbe_ev.len() as u32;
        vec![
            ("B1.1", "K%", Self::pct(self.k, self.pa), 22.5, 15.0, 28.0),
            ("B1.2", "BB%", Self::pct(self.bb, self.pa), 8.3, 5.0, 12.0),
            ("B1.3", "HBP%", Self::pct(self.hbp, self.pa), 1.1, 0.4, 2.0),
            ("B1.4", "BIP%", Self::pct(self.bip, self.pa), 68.0, 60.0, 100.0),
            ("B1.5", "Pitches/PA", self.pitches as f64 / self.pa.max(1) as f64, 3.9, 3.5, 4.3),
            ("B1.6", "Zone%", Self::pct(self.zone, self.pitches), 48.0, 40.0, 55.0),
            ("B1.7", "F-Strike%", Self::pct(self.first_pitch_strikes, self.pa), 61.0, 54.0, 68.0),
            ("B1.8", "Swing%", Self::pct(self.swings, self.pitches), 47.0, 40.0, 54.0),
            ("B1.9", "Z-Swing%", Self::pct(self.z_swings, self.zone), 67.0, 58.0, 76.0),
            ("B1.10", "O-Swing%", Self::pct(self.o_swings, self.pitches - self.zone), 29.0, 20.0, 36.0),
            ("B1.11", "Contact%", Self::pct(self.contacts, self.swings), 76.0, 70.0, 83.0),
            ("B1.12", "Z-Contact%", Self::pct(self.z_contacts, self.z_swings), 85.0, 79.0, 91.0),
            ("B1.13", "O-Contact%", Self::pct(self.o_contacts, self.o_swings), 57.0, 45.0, 68.0),
            ("B1.14", "SwStr%", Self::pct(self.whiffs, self.pitches), 11.0, 8.0, 15.0),
            ("B1.15", "Foul/contact%", Self::pct(self.fouls, self.contacts), 50.0, 40.0, 60.0),
            ("B1.16", "Called-K share%", Self::pct(self.called_k, self.k), 25.0, 12.0, 38.0),
            ("4.4", "Mean EV (mph)", mean(&self.bbe_ev), 88.5, 85.0, 92.0),
            ("4.4", "Mean LA (deg)", mean(&self.bbe_la), 12.0, 6.0, 18.0),
            ("4.4", "LA SD (deg)", sd(&self.bbe_la), 27.0, 20.0, 35.0),
            ("4.4", "Hard-hit%", Self::pct(hard, n), 38.0, 30.0, 47.0),
        ]
    }

    pub fn print(&self) {
        println!("{:6} {:16} {:>8} {:>8}  {:>13}", "id", "metric", "sim", "target", "envelope");
        for (id, name, v, t, lo, hi) in self.rows() {
            let flag = if v < lo || v > hi { "  <-- OUT" } else { "" };
            println!("{id:6} {name:16} {v:8.1} {t:8.1}  {lo:6.1}–{hi:<6.1}{flag}");
        }
        println!("check swings: {}; unresolved PAs (liveness): {}", self.checks, self.unresolved);
    }
}

/// Run `n` plate appearances and collect the B1 report.
pub fn run_pas(mu: &Matchup, n: u32, seed: u64) -> B1Report {
    let mut rep = B1Report::default();
    for i in 0..n {
        rep.add(&simulate_pa(mu, seed, i * PA_PLAY_STRIDE));
    }
    rep
}

impl Matchup {
    /// Average matchup with calibrated knobs and the given grades applied.
    pub fn with_grades(b: &bb_agents::attributes::BatterGrades, p: &bb_agents::attributes::PitcherGrades) -> Matchup {
        let mut mu = Matchup::average();
        mu.knobs = Knobs::calibrated_m3();
        b.apply(&mut mu.batter, &mut mu.perception, &mut mu.discipline);
        p.apply(&mut mu.pitcher);
        mu.refresh();
        mu
    }
}

/// Adaptation rate η from `Adaptation` (agent-models §10, grade 50).
pub const ETA: f64 = 0.15;
/// On-deck viewing weight (agent-models §3.8).
pub const ON_DECK_WEIGHT: f64 = 0.3;
/// Perceptual noise of one sighting when learning shapes (same units as the offsets) [E].
const CUE_NOISE: [f64; 4] = [6.0, 0.05, 0.05, 0.4];

/// One batter's sequence of plate appearances against the same pitcher in one game, with
/// in-game adaptation (agent-models §3.8). Between PAs the batter watches `on_deck_pitches`
/// pitches to other hitters at reduced weight. Returns the PA records in order.
pub fn simulate_times_through(mu: &Matchup, seed: u64, game: u32, times: u32, on_deck_pitches: u32, adapt: bool) -> Vec<PaRecord> {
    let mut r = rng(seed, game, BATTER, Purpose::BatterPerception, 2_000_000);
    let e = mu.model_error.unwrap_or(ModelError { spin_axis_deg: 0.0, spin_rate_rel: 0.0, efficiency: 0.0, speed: 0.0 });
    let mut mem = PitcherMemory::new(draw_offsets(&mu.pitcher, &mu.arsenal, &e, &mut r));
    let mut out = Vec::new();
    let learn = |mem: &mut PitcherMemory, ty: PitchType, w: f64, r: &mut KeyedRng| {
        if !adapt {
            return;
        }
        let k = mu.arsenal.iter().position(|a| a.def.ty == ty).unwrap();
        let noise = CUE_NOISE.map(|s| s * r.truncated_normal(4.0));
        mem.learn(k, w, ETA, noise);
    };
    for t in 0..times {
        let seeds = (mu.aim_seeds.len() == mu.arsenal.len()).then_some(mu.aim_seeds.as_slice());
        let sc = build_scouting_seeded(&mu.env, &mu.pitcher, &mu.arsenal, &mu.zone, &mem.offsets, seeds);
        let doubt0 = break_doubt(mu, &sc);
        let first_play = game * 100_000 + t * PA_PLAY_STRIDE;
        let mut count = Count::default();
        let mut pitches = Vec::new();
        let mut play = first_play;
        let result = loop {
            // (Exposure narrows his doubt by the memory's own law, as a share of where it starts.)
            let bs: Vec<batter::BreakDoubt> = doubt0
                .iter()
                .enumerate()
                .map(|(k, d)| {
                    if !adapt {
                        return *d;
                    }
                    let share = mem.break_sigma(k, 1.0, ETA);
                    batter::BreakDoubt {
                        picture: d.picture.map(|s| mem.break_sigma(k, s, ETA)),
                        picture_xz: d.picture_xz * share * share,
                        ..*d
                    }
                })
                .collect();
            let prev = pitches.last().map(|p: &PitchRecord| p.read);
            let last_v = pitches.last().map(|p: &PitchRecord| p.perceived_speed);
            let rec = simulate_pitch_ctx(mu, &sc, count, seed, play, &bs, prev, last_v);
            play += 1;
            // Learning uses the pitch type shown on the scoreboard after the pitch, a public
            // channel (agent-models §3.8 [C]), with the batter's own sighting noise.
            learn(&mut mem, rec.ty, 1.0, &mut r);
            let call = rec.call;
            pitches.push(rec);
            match call {
                Call::Ball => {
                    count.balls += 1;
                    if count.balls == 4 { break PaResult::Walk; }
                }
                Call::CalledStrike | Call::SwingingStrike | Call::FoulTip => {
                    count.strikes += 1;
                    if count.strikes == 3 { break PaResult::Strikeout; }
                }
                Call::Foul => if count.strikes < 2 { count.strikes += 1 },
                Call::HitByPitch => break PaResult::HitByPitch,
                Call::InPlay => break PaResult::InPlay,
            }
            if pitches.len() >= MAX_PA_PITCHES { break PaResult::Unresolved; }
        };
        let called_third = result == PaResult::Strikeout && pitches.last().map(|p| p.call == Call::CalledStrike).unwrap_or(false);
        out.push(PaRecord { pitches, result, called_third });
        // Watch the rest of the lineup: sample the pitcher's usage (even-count mix).
        for j in 0..on_deck_pitches {
            let mut rr = rng(seed, first_play + 500 + j, PITCHER, Purpose::PitchSelection, 0);
            let tot: f64 = mu.arsenal.iter().map(|a| a.usage[1]).sum();
            let mut u = rr.uniform() * tot;
            let mut ty = mu.arsenal[0].def.ty;
            for a in &mu.arsenal {
                if u < a.usage[1] { ty = a.def.ty; break; }
                u -= a.usage[1];
            }
            learn(&mut mem, ty, ON_DECK_WEIGHT, &mut r);
        }
    }
    out
}
