//! Shared fielding, running, and field-position types for the live-ball simulator
//! ([`crate::live`]): fielder attributes, base and fielder positions, run times.

use bb_math::{Vec3, m};
use bb_rules::AgentId;

/// Reference positions for first, second, third, and home, in the sim frame (m).
pub fn base_pos(b: u8) -> Vec3 {
    let d = 27.432 / core::f64::consts::SQRT_2;
    match b {
        1 => Vec3::new(d, d, 0.0),
        2 => Vec3::new(0.0, 2.0 * d, 0.0),
        3 => Vec3::new(-d, d, 0.0),
        _ => Vec3::ZERO,
    }
}

/// The share of a pitcher's throws to a base that slip. He makes few of them, off his follow-through
/// or on the run, and throws worse than the infielders: in MLB in 2023 and 2024 he threw 3.1% of
/// his ground balls away, over half the length of a shortstop's throw (2.2%); the second baseman,
/// at about the same length, 1.1%. On 17,029 throws to first with a runner there, 0.85% cost an
/// error (`analysis/retrosheet/errors_by_kind.py`). Fitted to both.
const PITCHER_SLIP: f64 = 0.07;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FielderAttrs {
    /// Standing height, m: how high he lets a throw go ([`FielderAttrs::release_z`]).
    pub height: f64,
    pub speed: f64,
    pub tau_a: f64,
    /// Lateral acceleration when changing direction, m/s² (`Agility`, agent-models §10).
    pub a_lat: f64,
    pub reaction: f64,
    pub hands: f64,
    pub arm: f64,
    /// Throw direction σ, rad.
    pub arm_sigma: f64,
    /// The share of his throws to a base that slip ([`bb_agents::motor::ThrowNoise::slip`]).
    pub slip: f64,
    /// Catch to release of a throw made with time in hand, before turn and footwork, s
    /// (agent-models §5.5): his ordinary game exchange.
    pub transfer: f64,
    /// His quickest catch to release with his usual footwork, s: what a hurried throw rushes
    /// toward (`throwing::RUSH_MIN_FRAC` of it), and what the pivot, relay, flip and a
    /// receiver's throw scale with.
    pub transfer_quick: f64,
    pub tau_read: f64,
    /// Lateral read error at the start, m; depth error is `DEPTH_STRETCH` times larger.
    pub read_sigma0: f64,
    /// His first read of a batted ball's velocity is off by this fraction of its speed per
    /// axis (agent-models §5.1, §10 `ReadSkill`).
    pub read_vel_frac: f64,
    /// σ of his angle below eye level to a ball on the ground, rad: the range of a ball seen
    /// on the ground (agent-models §5.1, §10 `ReadSkill`).
    pub ground_decl_sigma: f64,
    /// `Anticipation` (agent-models §5.10): σ of his read of where the pitch crosses the
    /// plate (horizontal), m.
    pub antic_sigma: f64,
    /// `Anticipation`: σ of his read of the bat's horizontal angle at the instant of contact,
    /// rad of bat angle: his timing error for the contact instant times how fast the bat is
    /// turning then ([`bat_read_sigma`]).
    pub swing_sigma: f64,
    /// `Anticipation`: σ of his timing of the bat's launch against the ball in flight (the
    /// swing's lead, agent-models §5.10), s.
    pub lead_sigma: f64,
    /// How hard he commits to his read before he has seen the ball off the bat (1: as the
    /// odds justify; 0: he waits, no jump), [E].
    pub jump_gain: f64,
    /// Top speed he loses running straight in, or straight back, under a ball in the air, m/s
    /// (agent-models §5.3, "in line with the ball"). A ball hit to a side shows him where to run.
    /// One hit on his own line shows only whether it will drop in front or go over his head, so
    /// he runs just fast enough to keep it steady in his view, not flat out to a spot he knows
    /// (McLeod & Dienes 1996); going back he also runs with his head turned to the ball.
    /// Outfielders [E, fitted to Statcast 2024 by direction]; infielders 0 [E: not measured].
    pub in_slow: f64,
    pub back_slow: f64,
    /// The hand he throws with; his glove is on the other (not graded).
    pub throws: bb_observe::Hand,
    /// Configurable A4 option/observation thresholds [E] (agent-models §5.5–5.7).
    pub throw_choice: bb_agents::throwing::ChoiceParams,
    /// From securing the ball to the earliest tag he can put on a runner, s [E] (agent-models
    /// §6.4): 0.25 s, the one quoted receive-and-tag time (a catcher, MLB.com via the tag-up
    /// sources note §3; low confidence), for every fielder, the same catch-and-sweep. Before,
    /// a tag landed on the tick the ball was secured.
    pub tag_apply_s: f64,
}

/// What a tag at home adds to the tagger's `tag_apply_s`, s [E, unsourced] (owner Q86,
/// 2026-12-01; docs/calibration/2026-12-01-extra-base-race.md): a play at the plate is the
/// catcher taking a long throw, often off line or on a hop, and sweeping a tag on a sliding
/// runner, not the infielder's quick tag at a bag. With it the tag at home is 0.55 s. *Why:*
/// every measured part of the race home (the throw's flight, its speed, the runner's speed)
/// agrees with its source, yet the ball won it about 0.3 s more often than major-league
/// send and safe rates allow (second to home on a single 52% against 61.7%), while first to
/// third, which has no play at the plate, was right. No published measurement of a
/// catcher's receive-and-tag was found; one replaces this when found.
pub const HOME_TAG_EXTRA_S: f64 = 0.30;

/// What a throw adds on average to the tagger's `tag_apply_s`, s: the glove comes down from
/// where he caught the ball, off to one side, high or on a short hop, not from the spot he
/// wanted it (`live/tag_throw.rs`; docs/calibration/2026-12-26-low-throws-for-tags.md).
/// [`HOME_TAG_EXTRA_S`] has it in it.
pub const THROWN_TAG_EXTRA_S: f64 = 0.12;

/// The extra time a tag on a throw to base `base` (4 = home) takes beyond the tagger's
/// `tag_apply_s`: [`HOME_TAG_EXTRA_S`] at home, [`THROWN_TAG_EXTRA_S`] elsewhere. Runners and
/// fielders know it (league knowledge, like the typical tag).
pub fn tag_extra_at(base: u8) -> f64 {
    if base == 4 { HOME_TAG_EXTRA_S } else { THROWN_TAG_EXTRA_S }
}

/// The same for a man who has the ball already and brings it to the base: only home takes longer.
pub fn held_tag_extra_at(base: u8) -> f64 {
    if base == 4 { HOME_TAG_EXTRA_S } else { 0.0 }
}

/// Statcast's arm strength of an average player at each position, mph [S]: each player's mean
/// over his hardest throws (the top 1% at first base, 5% at the other infield spots, 10% in the
/// outfield), then the mean of the players, weighted by throws, 2023–2026
/// (`analysis/statcast/throw_speeds.py`). Not the "League Average" the leaderboard prints
/// (79.3, 79.1, 84.9, 86.1, 87.4, 89.6, 90.7 here until 2026-12-24): that one is the hardest
/// share of all the league's throws together, most of them by the strongest arms. Indexed P0 C1
/// 1B2 2B3 3B4 SS5 LF6 CF7 RF8. `None`: the leaderboard has no pitcher (he keeps
/// [`ARM_UNSOURCED_MPS`]), and catchers are on a separate one ([`CATCHER_ARM_MPH`]).
pub const ARM_MEAN_MPH: [Option<f64>; 9] = [
    None,
    Some(CATCHER_ARM_MPH),
    Some(75.2),
    Some(78.2),
    Some(83.6),
    Some(84.5),
    Some(86.3),
    Some(88.3),
    Some(89.1),
];
/// The mean of a man's full throws as a share of that figure, his hardest ones only [S]: for
/// 2B, 3B and SS his throws to first from 45 m and more (0.93); for a first baseman, whose
/// figure is his hardest 1%, from his throws to second (1.02); for an outfielder his
/// throws that put a runner out (0.955). docs/calibration/2026-12-24-throw-speeds.md.
pub const FULL_THROW_SHARE: [f64; 9] = [1.0, 1.0, 1.02, 0.93, 0.93, 0.93, 0.955, 0.955, 0.955];
/// A grade-50 catcher's `ArmStrength`, mph [S]: the mean release speed of his throws on
/// stolen-base attempts, Statcast Catcher Throwing leaderboard 2026, 72 catchers weighted by
/// attempts, 79.7 mph (`analysis/statcast/catcher_throwing.py`). A throw on a steal is his
/// full-effort throw, so its mean is his `ArmStrength` itself (the Pop Time leaderboard's
/// "max effort" figure, his hardest throws only, is 82.6 mph for 2024).
pub const CATCHER_ARM_MPH: f64 = 79.7;
/// `ArmStrength` of a pitcher at grade 50 (and of a catcher before [`CATCHER_ARM_MPH`]), m/s [E]: the infield value used before
/// the positional means, with no measured replacement.
pub const ARM_UNSOURCED_MPS: f64 = 36.0;

/// The grade-50 `ArmStrength` of position `pos` (zero-based), m/s: the mean speed of an average
/// player's full throws, [`ARM_MEAN_MPH`] times [`FULL_THROW_SHARE`]. His hardest throws come out
/// of their scatter (`ThrowNoise::FIELDER_PACE_REL`).
pub fn arm_strength_50_mps(pos: usize) -> f64 {
    ARM_MEAN_MPH[pos].map_or(ARM_UNSOURCED_MPS, |mph| {
        bb_math::units::mph_to_mps(mph) * FULL_THROW_SHARE[pos]
    })
}

/// An average outfielder's reaction, s [E, fitted to Statcast's Outfielder Jump split; includes
/// his anticipation from the pitch, the swing and the sound]: see
/// [`FielderAttrs::average`], docs/calibration/2026-12-07-outfield-jump.md and
/// docs/calibration/2026-12-13-outfield-start-refit.md.
pub const OF_REACTION_S: f64 = 0.20;

/// An average infielder's (1B, 2B, 3B, SS) reaction, s [E, sourced]: skilled infielders at
/// shortstop, live batting, started to push on a force plate 0.102-0.169 s after contact (mean
/// 0.140 s, 7 college players; novices 0.259 s), Kasai, Tawa, Eda & Matsunaga 1970, Taiikugaku
/// Kenkyu 14(4). Statcast's published "first step" times on six 2015 infield plays (0.05-0.245
/// s, highlight plays) agree in direction. docs/calibration/2026-12-07-infield-start.md.
pub const IF_REACTION_S: f64 = 0.15;

/// The pitcher's and the catcher's reaction, s [E]: the pitcher is finishing his delivery
/// (catching-arm EMG onset 0.202 s after contact, visible motion about 0.05 s later, Lyu, Smith
/// & Smith 2025); the catcher keeps the same value until a source says otherwise.
pub const BATTERY_REACTION_S: f64 = 0.25;

/// An outfielder's top-speed loss straight in, and straight back, under a ball in the air, m/s
/// ([`FielderAttrs::in_slow`]) [E, fitted: MLB's own balls of 2024 played by the game's
/// outfielders, each with the run MLB's man had to make, then drop as often as they did;
/// docs/calibration/2026-12-25-catch-chance-gate.md].
pub const IN_SLOW_OF_MPS: f64 = 1.1;
pub const BACK_SLOW_OF_MPS: f64 = 2.9;
/// What is left of the loss going back once the ball is down, m/s: his head is still turned
/// (Statcast's one foot per second, Tango, MLB.com 2017).
pub const BACK_SLOW_DOWN_MPS: f64 = 0.3048;

/// An average fielder's acceleration time constant, s [E, sourced]:
/// v = v_max(1 − e^(−t/τ)). Fourteen college baseball fielders starting sideways for a steal at
/// full effort, on force plates (Miyanishi & Endo, ISBS, Table 1): 2.4–2.5 m/s 0.56 s after the
/// signal and 3.4–3.5 m/s 0.80 s after it. Less a 0.2 s reaction, that is τ = 0.94–1.07 s at an
/// infielder's 7.9 m/s. Infielders had 0.7 s, unsourced, until 2026-12-23, and got to hard
/// grounders 2–3 m farther off than Statcast's do.
/// docs/calibration/2026-12-23-ground-ball-hits.md.
pub const FIELDER_TAU_S: f64 = 1.0;
/// An average infielder's (1B, 2B, 3B, SS), s [E, sourced]: he waits for the ball on his toes, in
/// a ready stance, and does not start from a lead. Twenty-two trained athletes who ran sideways
/// from that stance covered 5 m in 1.21 to 1.31 s after their first movement (Vuong, Edel, Voß &
/// Ferrauti 2023, J. Human Kinetics 85, Table 2): τ = 0.70 to 0.87 s at 7.9 m/s, the middle taken.
/// The 2026-12-23 fit to 1.0 s was made with a ground ball that came too slowly.
/// docs/calibration/2026-12-27-quick-ground-ball.md.
pub const INFIELDER_TAU_S: f64 = 0.78;

/// An average player's standing height by position, m (P0 C1 1B2 2B3 3B4 SS5 LF6 CF7 RF8): the
/// means the league makes its players with (`bb_league::generate::GenConfig::height_mean`).
pub const HEIGHT_MEAN_M: [f64; 9] = [1.91, 1.84, 1.91, 1.80, 1.86, 1.84, 1.86, 1.85, 1.88];

impl FielderAttrs {
    /// How high above the ground he lets a throw go from position `pos`, m, after a ground ball
    /// (`grounder`) or a ball taken in the air ([`bb_agents::throwing::release_share`]).
    pub fn release_z(&self, pos: usize, grounder: bool) -> f64 {
        bb_agents::throwing::release_share(pos, grounder) * self.height
    }

    pub fn average(pos: usize) -> Self {
        // `pos` is the zero-based index used everywhere (P0 C1 1B2 2B3 3B4 SS5 LF6 CF7 RF8).
        let outfield = pos >= 6;
        Self {
            height: HEIGHT_MEAN_M[pos],
            // Outfielders chase a fly while tracking it, a little under sprint speed [E].
            speed: if outfield { 8.2 } else { 7.9 },
            tau_a: if (2..=5).contains(&pos) {
                INFIELDER_TAU_S
            } else {
                FIELDER_TAU_S
            },
            a_lat: 7.0,
            // From contact to the start of his push, s [E]. Outfield: fitted to Statcast's
            // Outfielder Jump split (league 2022-2025: 6.5 ft in the first 1.5 s after the
            // pitch's release, 29.6 ft in the next 1.5 s, jump 33.5 ft): with 0.20 the reaction,
            // burst, route, jump and his in-play top speed match when the two windows meet at
            // 1.5 s (6.2 / 29.6 / 2.2 / 33.6 ft, 300 games); read as 0-1.5 s and 1.6-3.0 s, a
            // quicker push is not excluded (Opus review P2-1). A fitted value that carries his
            // anticipation from the pitch, the swing and the sound: at the near end of the one
            // outfielder measurement (first foot movement 313-368 ms off a launcher, Oudejans,
            // Michaels & Bakker 1997, i.e. a push at about 0.20-0.26 s by his speed law). Was
            // 0.35 (interim, 2026-11-11), then 0.15 (2026-12-07, fitted with the old
            // constant-acceleration read); refitted 2026-12-13 because the spin-and-drag tracking
            // read of 2026-12-11 lets him commit sooner (jump 35.6 ft at 0.15).
            // docs/calibration/2026-12-07-outfield-jump.md. Infield: [`IF_REACTION_S`] (Kasai
            // et al. 1970); battery: [`BATTERY_REACTION_S`].
            reaction: match pos {
                0 | 1 => BATTERY_REACTION_S,
                2..=5 => IF_REACTION_S,
                _ => OF_REACTION_S,
            },
            // Glove σ per axis at a ball he has watched all the way, on his feet, m [E,
            // fitted]: outfielders then miss the pocket on 0.2% of flies and liners they reach
            // on their feet, as MLB 2024 outfielders muffed 0.21% of the flies and liners they
            // caught or muffed (67 of 31,580; docs/calibration/2026-12-05-glove-muffs.md).
            hands: 0.0165,
            arm: arm_strength_50_mps(pos),
            arm_sigma: 1.2f64.to_radians(),
            slip: if pos == 0 { PITCHER_SLIP } else { 0.0 },
            transfer: if outfield { 0.85 } else { bb_agents::throwing::INFIELD_SET_TRANSFER_50_S },
            transfer_quick: if outfield { 0.85 } else { bb_agents::throwing::INFIELD_TRANSFER_50_S },
            tau_read: 0.6,
            read_sigma0: if outfield { 3.5 } else { 0.3 },
            read_vel_frac: crate::live::READ_VEL_FRAC,
            ground_decl_sigma: crate::live::GROUND_DECL_SIGMA_RAD,
            antic_sigma: ANTIC_SIGMA_50,
            swing_sigma: bat_read_sigma(BAT_READ_TIME_SIGMA_50_S),
            lead_sigma: LEAD_READ_TIME_SIGMA_50_S,
            jump_gain: 1.0,
            in_slow: if outfield { IN_SLOW_OF_MPS } else { 0.0 },
            back_slow: if outfield { BACK_SLOW_OF_MPS } else { 0.0 },
            throws: bb_observe::Hand::Right,
            throw_choice: bb_agents::throwing::ChoiceParams::default(),
            tag_apply_s: 0.25,
        }
    }

    /// The same fielder once the ball is down: he runs to where he sees it lie or roll.
    pub(crate) fn ball_down(self) -> Self {
        Self {
            in_slow: 0.0,
            back_slow: self.back_slow.min(BACK_SLOW_DOWN_MPS),
            ..self
        }
    }

    /// The same fielder with his throwing ratings at these grades (20–80 scale, agent-models
    /// §10): `ArmStrength` moves his top throw speed about his position's average, `ArmAccuracy`
    /// sets his direction σ, and `Transfer` scales his position's catch-to-release.
    pub fn with_throwing(self, strength: f64, accuracy: f64, transfer: f64) -> Self {
        use bb_agents::throwing::{ARM_STRENGTH_50_MPS, arm_accuracy, arm_strength, transfer_scale};
        Self {
            arm: self.arm + arm_strength(strength) - ARM_STRENGTH_50_MPS,
            arm_sigma: arm_accuracy(accuracy),
            transfer: self.transfer * transfer_scale(transfer),
            transfer_quick: self.transfer_quick * transfer_scale(transfer),
            ..self
        }
    }

    /// The same average fielder with `ReadSkill` at `grade` (20–80 scale, agent-models §10):
    /// his read's position, velocity and ground-declination error σs by [`READ_RHO`] and his τ_read by
    /// [`TAU_READ_RHO`] (all less is better), from his position's grade-50 values.
    pub fn with_read(self, grade: f64) -> Self {
        use bb_agents::attributes::ratio_from_grade;
        Self {
            read_sigma0: ratio_from_grade(grade, self.read_sigma0, READ_RHO),
            read_vel_frac: ratio_from_grade(grade, self.read_vel_frac, READ_RHO),
            ground_decl_sigma: ratio_from_grade(grade, self.ground_decl_sigma, READ_RHO),
            tau_read: ratio_from_grade(grade, self.tau_read, TAU_READ_RHO),
            ..self
        }
    }

    /// The same fielder with `Anticipation` at `grade` (20–80 scale, agent-models §10): all
    /// three read σs by the ρ rule (less is better).
    pub fn with_anticipation(self, grade: f64) -> Self {
        Self {
            antic_sigma: bb_agents::attributes::ratio_from_grade(grade, ANTIC_SIGMA_50, ANTIC_RHO),
            swing_sigma: bat_read_sigma(bb_agents::attributes::ratio_from_grade(grade, BAT_READ_TIME_SIGMA_50_S, ANTIC_RHO)),
            lead_sigma: bb_agents::attributes::ratio_from_grade(grade, LEAD_READ_TIME_SIGMA_50_S, ANTIC_RHO),
            ..self
        }
    }
}

/// `ReadSkill` (agent-models §10): ratio per 10 grades of the read's position and velocity
/// error σs, less is better [E]. Fitted to the owner's 90–99% catch-rate band on routine
/// flies by fielding ability (docs/calibration/2026-11-17-track-bias.md).
pub const READ_RHO: f64 = 1.15;
/// `ReadSkill`: ratio per 10 grades of τ_read, the viewing time over which the read sharpens
/// (agent-models §10) [E].
pub const TAU_READ_RHO: f64 = 1.06;

/// `Anticipation` at grade 50: pitch-location read σ, m [E].
pub const ANTIC_SIGMA_50: f64 = 0.15;
/// `Anticipation` at grade 50: σ of his timing of the contact instant against the bat's sweep,
/// s [E]. Judging where a moving object was at the moment of a cue on its own path (Linares,
/// Holcombe & White 2009, Exp. 8: 40 ms); with [`ANTIC_RHO`] it gives 20.5 ms at grade 80 and
/// 78 ms at grade 20, both published values too (agent-models §5.10, the derivation).
pub const BAT_READ_TIME_SIGMA_50_S: f64 = 0.040;
/// `Anticipation` at grade 50: σ of his timing of the bat's launch against the ball in flight,
/// s [E]. Judging where a moving object (the ball) was at the moment of a cue away from it (the
/// bat starting forward): Linares, Holcombe & White (2009), Exp. 1, 75 ms; with [`ANTIC_RHO`]
/// 38 ms at grade 80 and 146 ms at grade 20 (agent-models §5.10, the swing's lead).
pub const LEAD_READ_TIME_SIGMA_50_S: f64 = 0.075;
/// How fast the bat's horizontal angle turns at contact, deg/s [E]: the mean over fair balls in
/// play (sd 209; `examples/bat_read_geometry.rs`, 48 games). Refit when the swing model changes.
pub const BAT_YAW_RATE_DPS: f64 = 2312.0;
/// Ratio per 10 grades for every Anticipation read σ (less is better), [E].
pub const ANTIC_RHO: f64 = 1.25;

/// The σ of a fielder's read of the bat's angle at contact (rad) from his timing σ for the
/// contact instant (s): the bat turns `BAT_YAW_RATE_DPS` meanwhile (agent-models §5.10). Distance
/// and viewing angle add at most a few percent at the standard positions, and are left out.
pub fn bat_read_sigma(time_sigma_s: f64) -> f64 {
    (BAT_YAW_RATE_DPS * time_sigma_s).to_radians()
}

/// Pre-pitch infield alignment selected from base-out state (agent-models §5.9).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InfieldAlignment {
    /// Standard alignment (no runner on first, or two outs; Savant `firstBase=0`).
    Standard,
    /// Double-play depth with a runner on first and fewer than two out (Savant `firstBase=1`).
    /// First base uses its holding depth whenever first is occupied, even with two out.
    DoublePlay,
}

/// League-average MLB infield starting positions `(depth_ft, angle_deg)` for `(1B, 2B, 3B, SS)`,
/// where `0°` = CF (`+Y`), `-45°` = 3B line, `+45°` = 1B line.
///
/// Source: Baseball Savant Fielder Positioning (`season=2024`, `shift=0` = `Shaded: No` standard
/// non-shifted alignment under the 2023+ two-infielders-per-side rule; PA-weighted means of
/// Savant's full-precision Cartesian `(avg_norm_start_pos_x, avg_norm_start_pos_y)` with
/// `attempts=1`, converted to polar `(hypot, atan2)`),
/// <https://baseballsavant.mlb.com/visuals/fielder-positioning>.
/// - RHB Standard (`batSide=R&firstBase=0&shift=0`, n=53,775)
/// - RHB DP       (`batSide=R&firstBase=1&shift=0`, n=17,792)
/// - LHB Standard (`batSide=L&firstBase=0&shift=0`, n=19,287)
/// - LHB DP       (`batSide=L&firstBase=1&shift=0`, n=6,172)
///
/// `firstBase=1` is `"1B Only"`. With second occupied too (first and second, or loaded) the
/// runner on first has no base to steal, so 1B plays behind him at `Standard` depth while the
/// others keep `DoublePlay`; with second open he releases from the bag to the first-only spot
/// [E], with two out too. Only the other infielders revert to standard with two out.
pub const SAVANT_INFIELD_RHB_STANDARD: [(f64, f64); 4] = [
    (114.1, 29.6),  // 1B
    (152.9, 6.8),   // 2B
    (122.0, -36.4), // 3B
    (148.3, -18.3), // SS
];
pub const SAVANT_INFIELD_RHB_DP: [(f64, f64); 4] = [
    (88.0, 40.5),   // 1B holding runner near 1B bag
    (148.7, 6.7),   // 2B
    (118.8, -36.5), // 3B
    (144.8, -17.3), // SS
];
pub const SAVANT_INFIELD_LHB_STANDARD: [(f64, f64); 4] = [
    (123.9, 37.6),  // 1B
    (148.2, 19.1),  // 2B
    (116.1, -27.1), // 3B
    (152.6, -6.2),  // SS
];
pub const SAVANT_INFIELD_LHB_DP: [(f64, f64); 4] = [
    (88.9, 41.0),   // 1B holding runner near 1B bag
    (143.1, 19.0),  // 2B
    (113.8, -27.2), // 3B
    (148.8, -5.7),  // SS
];

const fn max_savant_depth_m() -> f64 {
    let tables = [SAVANT_INFIELD_RHB_STANDARD, SAVANT_INFIELD_RHB_DP, SAVANT_INFIELD_LHB_STANDARD, SAVANT_INFIELD_LHB_DP];
    let mut max_ft = 0.0;
    let mut t = 0;
    while t < 4 {
        let mut p = 0;
        while p < 4 {
            if tables[t][p].0 > max_ft {
                max_ft = tables[t][p].0;
            }
            p += 1;
        }
        t += 1;
    }
    max_ft * 0.3048
}

/// League-average MLB outfield starting positions `(depth_ft, angle_deg)` for `(LF, CF, RF)`
/// by batter side. Source: Baseball Savant Fielder Positioning, `season=2024`, league query
/// `type=player&firstBase=0&shift=0&attempts=1` (bases empty, not shaded; n 53,775 vs RHB,
/// 19,287 vs LHB), PA-weighted Cartesian means of `avg_norm_start_pos_x/y`; the per-batter
/// data (all base states) gives the same spots within 1.5 ft and 0.4°
/// (docs/calibration/2026-12-07-outfield-positioning.md; data
/// analysis/statcast/data/of_positions_by_batter_2024.json, `league_by_hand_position_data`).
/// With runners in scoring position MLB outfielders stand 2-3 ft shallower. Angles + toward
/// first base.
/// Per-batter shading is small (depth sd 3-5 ft, 1-1.5 deg) and is not modelled
/// (docs/calibration/2026-12-07-short-doubles.md).
pub const SAVANT_OUTFIELD_RHB: [(f64, f64); 3] = [(302.7, -26.2), (322.5, 1.7), (291.2, 28.1)];
/// As [`SAVANT_OUTFIELD_RHB`], for a left-handed batter.
pub const SAVANT_OUTFIELD_LHB: [(f64, f64); 3] = [(290.2, -28.8), (320.9, -2.1), (300.8, 25.8)];

/// Deepest pre-pitch infield position across all Savant 2024 alignments, m (2B vs RHB:
/// 152.9 ft = 46.60 m).
pub const MAX_INFIELD_DEPTH_M: f64 = max_savant_depth_m();

pub(crate) fn polar_m(d_ft: f64, deg: f64) -> Vec3 {
    let d = d_ft * 0.3048;
    let a = deg.to_radians();
    Vec3::new(d * m::sin(a), d * m::cos(a), 0.0)
}

/// Pre-pitch positions indexed by position number − 1 (P, C, 1B, 2B, 3B, SS, LF, CF, RF)
/// for batter plate side `bats` and base-out state `(runner_on_first, runner_on_second, outs)`
/// (agent-models §5.9). `runner_on_first`: one the defense plays for (`Delivery::plays_for_first`).
pub fn home_positions_for(
    bats: bb_observe::Hand,
    runner_on_first: bool,
    runner_on_second: bool,
    outs: u8,
) -> [Vec3; 9] {
    let align = if runner_on_first && outs < 2 {
        InfieldAlignment::DoublePlay
    } else {
        InfieldAlignment::Standard
    };
    let (std, dp) = match bats {
        bb_observe::Hand::Right => (SAVANT_INFIELD_RHB_STANDARD, SAVANT_INFIELD_RHB_DP),
        bb_observe::Hand::Left => (SAVANT_INFIELD_LHB_STANDARD, SAVANT_INFIELD_LHB_DP),
    };
    let mut inf = match align {
        InfieldAlignment::Standard => std,
        InfieldAlignment::DoublePlay => dp,
    };
    inf[0] = if runner_on_first && !runner_on_second {
        dp[0]
    } else {
        std[0]
    };
    let of = match bats {
        bb_observe::Hand::Right => SAVANT_OUTFIELD_RHB,
        bb_observe::Hand::Left => SAVANT_OUTFIELD_LHB,
    };
    [
        polar_m(60.0, 0.0),          // P
        Vec3::new(0.0, -0.9, 0.0),   // C
        polar_m(inf[0].0, inf[0].1), // 1B
        polar_m(inf[1].0, inf[1].1), // 2B
        polar_m(inf[2].0, inf[2].1), // 3B
        polar_m(inf[3].0, inf[3].1), // SS
        polar_m(of[0].0, of[0].1),   // LF
        polar_m(of[1].0, of[1].1),   // CF
        polar_m(of[2].0, of[2].1),   // RF
    ]
}

/// [`home_positions_for`] with the fielders where their manager told them to stand.
pub fn positions_called(
    bats: bb_observe::Hand,
    runner_on_first: bool,
    runner_on_second: bool,
    outs: u8,
    call: crate::tactics::FieldCall,
) -> [Vec3; 9] {
    let mut home = home_positions_for(bats, runner_on_first, runner_on_second, outs);
    call.place(&mut home, bats, runner_on_first && !runner_on_second);
    home
}

/// How far in front of his place on the rubber the pitcher is when his delivery is over, m [E]:
/// his front foot lands 82-85% of his height in front of the rubber (Oi et al. 2019, US
/// professionals; Kageyama et al. 2014, college pitchers), 1.5-1.6 m for a man of 1.88 m, and
/// with his trunk bent forward his hips stay a little behind that foot (agent-models §5.9).
pub const PITCHER_LANDS_M: f64 = 1.25;

/// The fielders once the pitch is on its way: as they stood for it ([`positions_called`]), but
/// the pitcher is where his delivery leaves him, [`PITCHER_LANDS_M`] nearer home. Everything he
/// does on a ball in play or a pitch that gets away starts here, not from the rubber.
pub fn after_the_pitch(mut home: [Vec3; 9]) -> [Vec3; 9] {
    home[0] = home[0] - home[0].normalized() * PITCHER_LANDS_M;
    home
}

/// Standard pre-pitch positions for a neutral right-handed batter with bases empty.
pub fn home_positions() -> [Vec3; 9] {
    home_positions_for(bb_observe::Hand::Right, false, false, 0)
}

/// Distance covered in time `t` from a standing start (the curve [`run_time`] inverts).
pub fn run_dist(t: f64, v_max: f64, tau: f64) -> f64 {
    if t <= 0.0 { 0.0 } else { v_max * (t - tau * (1.0 - m::exp(-t / tau))) }
}

/// Time to cover distance `d` from rest with v(t) = v_max(1 − e^(−t/τ)) (agent-models §5.3).
/// Newton's method on the closed-form distance, from the near and far asymptotes.
pub fn run_time(d: f64, v_max: f64, tau: f64) -> f64 {
    if d <= 0.0 {
        return 0.0;
    }
    let dist = |t: f64| v_max * (t - tau * (1.0 - m::exp(-t / tau)));
    // Early: x ≈ v t²/(2τ); late: x ≈ v (t − τ).
    let mut t = (m::sqrt(2.0 * d * tau / v_max)).max(d / v_max + tau).min(m::sqrt(2.0 * d * tau / v_max).max(d / v_max));
    for _ in 0..8 {
        let f = dist(t) - d;
        let fp = v_max * (1.0 - m::exp(-t / tau));
        if fp <= 1e-12 {
            break;
        }
        let nt = (t - f / fp).max(1e-9);
        if (nt - t).abs() < 1e-9 {
            t = nt;
            break;
        }
        t = nt;
    }
    t
}

#[cfg(test)]
mod run_time_tests {
    use super::*;

    fn bisect(d: f64, v: f64, tau: f64) -> f64 {
        let dist = |t: f64| v * (t - tau * (1.0 - m::exp(-t / tau)));
        let (mut lo, mut hi) = (0.0, d / v + 3.0 * tau);
        for _ in 0..80 {
            let mid = 0.5 * (lo + hi);
            if dist(mid) < d { lo = mid } else { hi = mid }
        }
        hi
    }

    #[test]
    fn newton_matches_bisection() {
        for &d in &[0.01, 0.3, 1.0, 3.0, 10.0, 27.432, 60.0, 120.0] {
            for &(v, tau) in &[(8.2, 1.0), (7.9, 0.7), (8.4, 1.0), (6.0, 1.3)] {
                let (a, b) = (run_time(d, v, tau), bisect(d, v, tau));
                assert!((a - b).abs() < 1e-6, "d {d} v {v} tau {tau}: {a} vs {b}");
            }
        }
        // agent-models §5.3 check: 27.3 m in ~4.3 s at 8.23 m/s, τ 1.0.
        assert!((run_time(27.3, 8.23, 1.0) - 4.3).abs() < 0.05);
    }
}

/// One runner in the play: id, base at the pitch (0 = batter), speed.
#[derive(Clone, Copy, Debug)]
pub struct RunnerIn {
    pub id: AgentId,
    pub base: u8,
    pub speed: f64,
    /// Time constant of his acceleration, s: v = speed·(1 − e^(−t/τ)). His own value;
    /// the league average is `bb_agents::running::LEAGUE_TAU_S`.
    pub tau_s: f64,
}

#[cfg(test)]
mod attr_tests {
    use super::*;

    // Fielding review #1: positions are indexed from zero (P0 … LF6 CF7 RF8); all three
    // outfielders share the outfield values and no infielder has them.
    #[test]
    fn all_three_outfielders_get_outfield_values() {
        // (They differ in arm and height: each position has its own mean.)
        let cf = FielderAttrs::average(7);
        for i in [6, 8] {
            assert_eq!(
                FielderAttrs {
                    arm: cf.arm,
                    height: cf.height,
                    ..FielderAttrs::average(i)
                },
                cf
            );
        }
        for i in 0..6 {
            assert_ne!(FielderAttrs::average(i).read_sigma0, cf.read_sigma0, "position index {i}");
        }
    }

    // agent-models §10 ("Arm strength by position"): an average player's arm strength on
    // Statcast's leaderboard × 0.44704 m/s per mph × the share of it his full throws average, by
    // hand: 1B 75.2 × 0.44704 = 33.617, × 1.02 = 34.290; 2B 78.2 → 34.959, × 0.93 = 32.511;
    // 3B 83.6 → 37.373 → 34.756; SS 84.5 → 37.775 → 35.131; LF 86.3 → 38.580, × 0.955 = 36.843;
    // CF 88.3 → 39.474 → 37.697; RF 89.1 → 39.831 → 38.039. The pitcher keeps 36 m/s. Pitcher
    // is index 0, catcher 1.
    #[test]
    fn arm_strength_follows_the_published_positional_means() {
        // Catcher: Statcast Catcher Throwing, 79.7 mph on steal attempts (`CATCHER_ARM_MPH`).
        let want = [
            36.0, 35.629, 34.290, 32.511, 34.756, 35.131, 36.843, 37.697, 38.039,
        ];
        for (i, w) in want.iter().enumerate() {
            let a = FielderAttrs::average(i).arm;
            assert!((a - w).abs() < 5e-4, "position {i}: {a:.4} m/s, want {w}");
        }
        // The order the leaderboard shows: first and second weakest (a first baseman
        // makes few full throws: his arm is over the second baseman's), then third, short,
        // left, center, right strongest.
        let arm = |i| FielderAttrs::average(i).arm;
        let lb = |i: usize| ARM_MEAN_MPH[i].unwrap();
        assert!(
            lb(2) < lb(3)
                && lb(3) < lb(4)
                && lb(4) < lb(5)
                && lb(5) < lb(6)
                && lb(6) < lb(7)
                && lb(7) < lb(8)
        );
        assert!(
            arm(3) < arm(2)
                && arm(2) < arm(4)
                && arm(4) < arm(5)
                && arm(6) < arm(7)
                && arm(7) < arm(8)
        );
        // Every outfielder out-throws every infielder, as on the leaderboard (issue #125: the
        // left fielder was under the shortstop until both were measured the same way).
        assert!((6..9).all(|o| (2..6).all(|i| arm(o) > arm(i))));
        // A grade-50 `with_throwing` leaves the positional mean alone (grade 50 = 37.0 generic).
        assert!((FielderAttrs::average(8).with_throwing(50.0, 50.0, 50.0).arm - arm(8)).abs() < 1e-12);
    }

    // agent-models §5.10 and §10 (the bat-read derivation, 2026-11-13): the bat-angle read σ is
    // the bat's 2,312°/s at contact times his timing σ for the contact instant, 40 ms
    // at grade 50 and a factor 1.25³ = 1.953125 per 30 grades. By hand: grade 50, 2312 × 0.040 =
    // 92.48°; grade 80, 92.48 / 1.953125 = 47.349760°; grade 20, 92.48 × 1.953125 = 180.625°.
    // The pitch-location read keeps its 0.15 m at grade 50.
    #[test]
    fn bat_read_sigma_follows_the_timing_derivation() {
        let a = FielderAttrs::average(5);
        assert!((a.swing_sigma.to_degrees() - 92.48).abs() < 1e-9, "{}", a.swing_sigma.to_degrees());
        assert!((a.with_anticipation(50.0).swing_sigma.to_degrees() - 92.48).abs() < 1e-9);
        let g80 = a.with_anticipation(80.0).swing_sigma.to_degrees();
        let g20 = a.with_anticipation(20.0).swing_sigma.to_degrees();
        assert!((g80 - 47.34976).abs() < 1e-4, "grade 80: {g80}");
        assert!((g20 - 180.625).abs() < 1e-6, "grade 20: {g20}");
        assert_eq!(a.antic_sigma, 0.15);
        // The swing's lead (2026-11-13): 75 ms at grade 50 (Linares Exp. 1), 75 / 1.953125 =
        // 38.4 ms at grade 80, 75 × 1.953125 = 146.484375 ms at grade 20.
        assert!((a.lead_sigma - 0.075).abs() < 1e-12);
        assert!((a.with_anticipation(80.0).lead_sigma - 0.0384).abs() < 1e-9);
        assert!((a.with_anticipation(20.0).lead_sigma - 0.146484375).abs() < 1e-9);
    }

    // agent-models §5.9: Baseball Savant 2024 league-average infield positions (`shift=0`),
    // converted from (depth ft, angle deg) via d = depth_ft * 0.3048, x = d*sin(a), y = d*cos(a).
    //
    // Worked by hand (RHB Standard, firstBase=0):
    //   1B (114.1 ft, +29.6°): d = 34.7777 m, x = +17.1782 m, y = 30.2390 m (sin +0.493942, cos 0.869495)
    //   2B (152.9 ft,  +6.8°): d = 46.6039 m, x =  +5.5181 m, y = 46.2761 m (sin +0.118404, cos 0.992966)
    //   3B (122.0 ft, -36.4°): d = 37.1856 m, x = -22.0666 m, y = 29.9305 m (sin -0.593419, cos 0.804894)
    //   SS (148.3 ft, -18.3°): d = 45.2018 m, x = -14.1930 m, y = 42.9158 m (sin -0.313992, cos 0.949425)
    //
    // Worked by hand (LHB Standard, firstBase=0):
    //   1B (123.9 ft, +37.6°): d = 37.7647 m, x = +23.0420 m, y = 29.9206 m (sin +0.610145, cos 0.792290)
    //   2B (148.2 ft, +19.1°): d = 45.1714 m, x = +14.7809 m, y = 42.6846 m (sin +0.327218, cos 0.944949)
    //   3B (116.1 ft, -27.1°): d = 35.3873 m, x = -16.1205 m, y = 31.5022 m (sin -0.455545, cos 0.890213)
    //   SS (152.6 ft,  -6.2°): d = 46.5125 m, x =  -5.0233 m, y = 46.2404 m (sin -0.107999, cos 0.994151)
    #[test]
    fn savant_standard_positions_match_hand_conversions() {
        let rhb = home_positions_for(bb_observe::Hand::Right, false, false, 0);
        assert_eq!(rhb, home_positions());
        let want_rhb = [
            (2, 17.1782, 30.2390),
            (3, 5.5181, 46.2761),
            (4, -22.0666, 29.9305),
            (5, -14.1930, 42.9158),
        ];
        for (i, wx, wy) in want_rhb {
            assert!((rhb[i].x - wx).abs() < 1e-3 && (rhb[i].y - wy).abs() < 1e-3 && rhb[i].z == 0.0,
                "RHB pos {i}: ({:.4}, {:.4}), want ({wx:.4}, {wy:.4})", rhb[i].x, rhb[i].y);
        }

        let lhb = home_positions_for(bb_observe::Hand::Left, false, false, 0);
        let want_lhb = [
            (2, 23.0420, 29.9206),
            (3, 14.7809, 42.6846),
            (4, -16.1205, 31.5022),
            (5, -5.0233, 46.2404),
        ];
        for (i, wx, wy) in want_lhb {
            assert!((lhb[i].x - wx).abs() < 1e-3 && (lhb[i].y - wy).abs() < 1e-3 && lhb[i].z == 0.0,
                "LHB pos {i}: ({:.4}, {:.4}), want ({wx:.4}, {wy:.4})", lhb[i].x, lhb[i].y);
        }

        // Every infielder shades further toward LF (-X) vs RHB than vs LHB.
        for i in 2..=5 {
            assert!(rhb[i].x < lhb[i].x, "infielder {i} pull shade: rhb x {} vs lhb x {}", rhb[i].x, lhb[i].x);
        }
        // P and C stay identical across batter side and base state; the outfielders change with
        // the batter's side only. Outfield spots worked by hand from Savant 2024 (ft, deg):
        //   RHB LF (302.7, -26.2) CF (322.5, +1.7) RF (291.2, +28.1)
        //   LHB LF (290.2, -28.8) CF (320.9, -2.1) RF (300.8, +25.8)
        let lhb_dp = home_positions_for(bb_observe::Hand::Left, true, false, 1);
        for i in [0, 1] {
            assert_eq!(rhb[i], lhb[i]);
            assert_eq!(rhb[i], lhb_dp[i]);
        }
        for i in [6, 7, 8] {
            assert_eq!(lhb[i], lhb_dp[i]);
        }
        let want_of = [
            (&rhb, 6, -40.7346, 82.7837), (&rhb, 7, 2.9161, 98.2547), (&rhb, 8, 41.8060, 78.2956),
            (&lhb, 6, -42.6125, 77.5119), (&lhb, 7, -3.5841, 97.7446), (&lhb, 8, 39.9037, 82.5447),
        ];
        for (pos, i, wx, wy) in want_of {
            assert!((pos[i].x - wx).abs() < 1e-3 && (pos[i].y - wy).abs() < 1e-3 && pos[i].z == 0.0,
                "outfield pos {i}: ({:.4}, {:.4}), want ({wx:.4}, {wy:.4})", pos[i].x, pos[i].y);
        }
        // MAX_INFIELD_DEPTH_M matches 2B RHB Standard (152.9 ft = 46.60392 m).
        assert!((MAX_INFIELD_DEPTH_M - 152.9 * 0.3048).abs() < 1e-9);
    }

    // Worked by hand (Double-Play Depth with runner on 1B and < 2 out, Savant firstBase=1):
    //   RHB 1B ( 88.0 ft, +40.5°): d = 26.8224 m, x = +17.4198 m, y = 20.3959 m (2.215 m from 1B bag (19.3974, 19.3974))
    //   RHB 2B (148.7 ft,  +6.7°): d = 45.3238 m, x =  +5.2880 m, y = 45.0142 m
    //   RHB 3B (118.8 ft, -36.5°): d = 36.2102 m, x = -21.5387 m, y = 29.1078 m
    //   RHB SS (144.8 ft, -17.3°): d = 44.1350 m, x = -13.1247 m, y = 42.1384 m
    //   LHB 1B ( 88.9 ft, +41.0°): d = 27.0967 m, x = +17.7770 m, y = 20.4502 m (1.932 m from 1B bag)
    //   LHB 2B (143.1 ft, +19.0°): d = 43.6169 m, x = +14.2003 m, y = 41.2406 m
    //   LHB 3B (113.8 ft, -27.2°): d = 34.6862 m, x = -15.8550 m, y = 30.8505 m
    //   LHB SS (148.8 ft,  -5.7°): d = 45.3542 m, x =  -4.5046 m, y = 45.1300 m
    #[test]
    fn savant_dp_depth_holds_first_and_shortens_middle_only_before_two_outs() {
        let bag1 = base_pos(1);
        for (bats, want, std_want_d) in [
            (
                bb_observe::Hand::Right,
                [(2, 17.4198, 20.3959), (3, 5.2880, 45.0142), (4, -21.5387, 29.1078), (5, -13.1247, 42.1384)],
                SAVANT_INFIELD_RHB_STANDARD,
            ),
            (
                bb_observe::Hand::Left,
                [(2, 17.7770, 20.4502), (3, 14.2003, 41.2406), (4, -15.8550, 30.8505), (5, -4.5046, 45.1300)],
                SAVANT_INFIELD_LHB_STANDARD,
            ),
        ] {
            let std_p = home_positions_for(bats, false, false, 0);
            let dp_0 = home_positions_for(bats, true, false, 0);
            let dp_1 = home_positions_for(bats, true, false, 1);
            let two_out = home_positions_for(bats, true, false, 2);
            let dp_r12 = home_positions_for(bats, true, true, 1);
            let r2_only = home_positions_for(bats, false, true, 1);
            assert_eq!(dp_0, dp_1);
            assert_eq!(&two_out[3..], &std_p[3..]);
            assert_eq!(two_out[2], dp_0[2]);
            assert_eq!(r2_only, std_p, "runner on second alone uses standard depth");
            for (i, wx, wy) in want {
                assert!((dp_0[i].x - wx).abs() < 1e-3 && (dp_0[i].y - wy).abs() < 1e-3,
                    "{bats:?} DP pos {i}: ({:.4}, {:.4}), want ({wx:.4}, {wy:.4})", dp_0[i].x, dp_0[i].y);
                assert!(dp_0[i].norm() < std_want_d[i - 2].0 * 0.3048, "infielder {i} plays shallower at DP depth");
            }
            // With second occupied too, 1B plays behind the runner, with two out as well.
            assert_eq!(dp_r12[2], std_p[2]);
            assert_eq!(home_positions_for(bats, true, true, 2), std_p);
            for i in [3, 4, 5] {
                assert_eq!(dp_r12[i], dp_1[i]);
            }
            // 1B holds near 1B bag (~1.9–2.2 m vs ~11 m standard) only with second open.
            assert!((dp_0[2] - bag1).norm() < 2.3);
            assert!((std_p[2] - bag1).norm() > 10.5);
        }
    }
}
