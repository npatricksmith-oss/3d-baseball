//! A fielder's throw: ratings, set-up time and what hurrying costs (agent-models §5.5, §10).
//!
//! Everything here is what a fielder knows about his own body: how long he needs to get set
//! for a throw to a given target, and how much slower and wilder the ball leaves his hand if
//! he lets go sooner. Decision code may use all of it. The noise itself is drawn in
//! [`crate::motor::execute_throw`].

use bb_math::{Vec3, m};
use bb_observe::Hand;

use crate::attributes::{linear_from_grade, ratio_from_grade};

/// `ArmStrength` (agent-models §10): maximum throw speed at grade 50, m/s, and the
/// population σ [E].
pub const ARM_STRENGTH_50_MPS: f64 = 37.0;
pub const ARM_STRENGTH_SIGMA_MPS: f64 = 2.2;
/// `ArmAccuracy`: throw direction σ at grade 50, degrees (an infielder with time: 1.17–1.20° for
/// 3B and SS, Statcast 2024), and its ratio per 10 grades: MLB infielders differ by 6% from man
/// to man once the luck of a season's throws is taken out (the same throws).
pub const ARM_ACCURACY_50_DEG: f64 = 1.2;
pub const ARM_ACCURACY_RHO: f64 = 1.06;
/// `Hands`: how much a glove's error differs per 10 grades. It makes the fielding errors of men
/// at one position differ by about a quarter, as in MLB (Stats API, 2018–2025).
pub const HANDS_RHO: f64 = 1.06;
/// `Transfer`: catch to release at grade 50, s, and its ratio per 10 grades [E].
pub const TRANSFER_50_S: f64 = 0.75;
pub const TRANSFER_RHO: f64 = 1.08;

/// Maximum throw speed at an `ArmStrength` grade, m/s.
pub fn arm_strength(grade: f64) -> f64 {
    linear_from_grade(grade, ARM_STRENGTH_50_MPS, ARM_STRENGTH_SIGMA_MPS)
}
/// Throw direction σ at an `ArmAccuracy` grade, rad.
pub fn arm_accuracy(grade: f64) -> f64 {
    ratio_from_grade(grade, ARM_ACCURACY_50_DEG, ARM_ACCURACY_RHO).to_radians()
}
/// How a `Hands` grade scales a glove's error (1 at grade 50; less is surer).
pub fn hands_scale(grade: f64) -> f64 {
    ratio_from_grade(grade, 1.0, HANDS_RHO)
}
/// How a `Transfer` grade scales a catch-to-release time (1 at grade 50; less is quicker).
pub fn transfer_scale(grade: f64) -> f64 {
    ratio_from_grade(grade, 1.0, TRANSFER_RHO)
}

/// How high a fielder lets a throw go, as a share of his standing height (agent-models §5.5;
/// docs/calibration/2026-12-26-throw-release-height.md). A pitcher or an infielder after a ground
/// ball [S]: 0.838 ± 0.035, 16 college infielders throwing to first (Miyanishi & Endo 2015).
pub const RELEASE_GROUNDER: f64 = 0.84;
/// A catcher [S]: 0.949 ± 0.049, 13 college catchers (Miyanishi & Endo 2015).
pub const RELEASE_CATCHER: f64 = 0.95;
/// An outfielder [S]: 1.79 ± 0.09 m by 8 college outfielders 1.733 m tall, who fielded a ground
/// ball and threw 60 m home (Umeno et al. 2024).
pub const RELEASE_OUTFIELD: f64 = 1.03;
/// An infielder who took a throw or a ball in the air, so did not bend for it: a relay, a pivot
/// [E, not measured]: 1.80 m for a man of 1.85 m, the height every throw had until 2026-12-26.
pub const RELEASE_UPRIGHT: f64 = 0.973;

/// The release share for the fielder at `pos` (zero-based: P0 C1 1B2 2B3 3B4 SS5 LF6 CF7 RF8),
/// who has fielded a ground ball (`grounder`) or taken the ball in the air.
pub fn release_share(pos: usize, grounder: bool) -> f64 {
    match pos {
        1 => RELEASE_CATCHER,
        6.. => RELEASE_OUTFIELD,
        _ if grounder => RELEASE_GROUNDER,
        _ => RELEASE_UPRIGHT,
    }
}

/// The quickest a throw can be let go, as a fraction of his quickest catch-to-release with his
/// usual footwork for that throw (`transfer_quick` and turn; `SetUp::routine`) [E, inferred]: he skips his hop and keeps his stride (owner,
/// 2026-12-07). Kita, Yamamoto & Maeda 2014 (*Int. J. Sport Health Sci.* 12:17–23, Table 1):
/// 14 infielders' quickest catch-to-release with their usual footwork, 0.640 ± 0.068 s, of
/// which the hop takes 0.075 s and the stride 0.197 s; without the hop, 0.565 s, 0.88 of it
/// (our inference from the phases, not a measured throw). Of the same size as Statcast's
/// quickest single exchanges, 0.57–0.62 s (catchers' steal throws, MLB.com 2016; Báez's
/// backhand 0.60 s, MLB.com 2020). It was 0.6 [E, unsourced] (0.39 s for an average
/// infielder: nearly hop and stride both skipped, by the same phases 0.37 s or more), and a
/// first baseman so threw out at third a runner from second on 15% of hard balls at him (MLB
/// 0.3%); 1 for a few hours on 2026-12-07 (docs/calibration/2026-12-07-hurried-release.md).
pub const RUSH_MIN_FRAC: f64 = 0.88;

/// Speed for accuracy on a set throw (agent-models §5.5): the lowest effort a fielder throws
/// at, as a fraction of his arm. Freeston, Adams and Rooney (2014; docs/calibration/
/// 2026-11-14-sources.md) measured elite young throwers at 80% and 100% of their maximum:
/// 26.4 against 33.0 m/s (0.80), so 0.80 is the measured range's floor.
pub const EFFORT_MIN: f64 = 0.80;
/// Their total target error at that effort against full: 46.9 against 61.1 cm.
pub const EFFORT_MIN_ERROR_RATIO: f64 = 46.9 / 61.1;

/// Direction σ multiplier of a throw at `effort` (fraction of his arm): 1 at full effort,
/// [`EFFORT_MIN_ERROR_RATIO`] at [`EFFORT_MIN`], linear between (the two measured points).
pub fn effort_sigma_mult(effort: f64) -> f64 {
    let e = effort.clamp(EFFORT_MIN, 1.0);
    1.0 - (1.0 - e) / (1.0 - EFFORT_MIN) * (1.0 - EFFORT_MIN_ERROR_RATIO)
}
/// How hard infielders throw, by the length of the throw: (length m, share of his arm). Measured
/// [S]: 5,000 infield throws on 600 games of 2024, each against its thrower's own hardest
/// (Statcast; `analysis/statcast/throw_speeds.py`, docs/calibration/2026-12-24-throw-speeds.md).
/// The second and third basemen and shortstops share one curve. A harder-hit ball (so more time)
/// or an infield hit does not change it: an infielder throws nearly as he always does, and the
/// man at the bag must be able to take a short one. To first, and home (no data of its own).
const INFIELD_TO_FIRST: [(f64, f64); 9] = [
    (5.0, 0.76),
    (10.0, 0.80),
    (14.0, 0.83),
    (18.0, 0.86),
    (22.5, 0.90),
    (27.5, 0.925),
    (32.5, 0.957),
    (37.5, 0.976),
    (50.0, 1.0),
];
/// The same to second (and third): a feed, thrown softer from near the bag. Overhand throws
/// only (45 mph and up); the flips are `flip_feed`'s in the game.
const INFIELD_FEED: [(f64, f64); 7] = [
    (10.0, 0.675),
    (14.0, 0.71),
    (18.0, 0.76),
    (22.5, 0.84),
    (27.5, 0.87),
    (32.5, 0.93),
    (37.5, 0.976),
];

/// The share of his arm an infielder throws at over `length_m` to base `base` (1–4).
pub fn infield_share(length_m: f64, base: u8) -> f64 {
    let curve: &[(f64, f64)] = if (base == 2 || base == 3) && length_m < 37.5 {
        &INFIELD_FEED
    } else {
        &INFIELD_TO_FIRST
    };
    let (first, last) = (curve[0], curve[curve.len() - 1]);
    if length_m <= first.0 {
        return first.1;
    }
    curve
        .windows(2)
        .find(|w| length_m <= w[1].0)
        .map_or(last.1, |w| {
            w[0].1 + (w[1].1 - w[0].1) * (length_m - w[0].0) / (w[1].0 - w[0].0)
        })
}

/// The share of his arm an outfielder lobs the ball in at with nobody to stop [S]: after catches
/// on which no runner moved, 0.655 of his hardest 10%, 0.69 of his arm (Statcast 2024, 2,790
/// throws; the same note).
pub const LOB_EFFORT: f64 = 0.69;

/// The share of his arm a double play's pivot man throws to first at [S]: MLB's throw 0.905 of
/// Statcast's figure at second base (71.1 mph, 362 throws of 2024) and 0.876 at shortstop
/// (74.5 mph, 279), a little harder than a fielded ball's throw of that length
/// (docs/calibration/2026-12-24-throw-speeds.md §3).
pub const PIVOT_SHARE: f64 = 0.96;

/// Direction σ grows by this much at full hurry (k_rush), and by this much more when he was
/// also off balance (k_off): together 1.8 times. In MLB the throws to first of 2B, 3B and SS on
/// close plays (the ball there within 0.15 s of the runner) are spread 1.6 to 1.7 times as wide
/// as those with 0.45 s or more to spare (Statcast 2024, 920 and 14,418 throws); how the two
/// share it is [E].
pub const K_RUSH: f64 = 0.4;
pub const K_OFF: f64 = 0.4;
/// Fraction of his arm's speed lost at full hurry (no stride behind the ball), and lost in
/// addition when off balance [S]: MLB's infielders throw to first at 0.95 to 0.99 of their
/// usual speed when they are late, and at 0.98 or more on close plays (Statcast 2024, 18,500
/// throws, each against its own thrower's middle one; `analysis/statcast/hurried_throw_speed.py`,
/// docs/calibration/2026-12-26-arm-slot.md); how the two share it is [E].
pub const RUSH_SPEED_LOSS: f64 = 0.03;
pub const OFF_SPEED_LOSS: f64 = 0.02;
/// Turning the body to throw: time per 90° of turn beyond (or short of) the turn a throw
/// straight ahead needs, s [E].
pub const TURN_S: f64 = 0.12;
/// A fielder's braking limit, m/s² (agent-models §5.3, `BRAKE`): the mean of measured maximal
/// decelerations of team-sport athletes, 4.2–5.0 m/s² (Harper, Cohen, Carling & Kiely 2020,
/// *Sports* 8(6), 76). The movement law and the plant before a throw share it.
pub const BRAKE_MPS2: f64 = 4.75;
/// The catch sets up the throw (agent-models §5.5, owner's Q32): the part of his catch-to-
/// release during which a fielder can already be braking (the ball going from glove to hand
/// while his feet stop), s [E, unsourced; the plant's calibration knob]. 3.2 m/s ÷
/// `BRAKE_MPS2` = 0.67 s, about an infielder's whole `Transfer` and most of an outfielder's:
/// set 2026-11-20 (approach note §5) so that with the approach and the across term an
/// outfielder's pickup-to-release (1.02 s) comes nearest Tango's empirical ≈0.95 s (1.2 s with
/// the tag) of the values tried (2.0, 2.6, 3.2 m/s); it was 2 m/s (0.42 s), the old flat
/// rule's no-charge point.
pub const PLANT_OVERLAP_S: f64 = 3.2 / BRAKE_MPS2;
/// Throwing across the body (observations "Fielding and throwing" B). Direction σ grows
/// most at 45° toward the glove side, halfway between square and side-on. The peak is
/// 8% [E, unsourced] (1.2° becomes 1.3°), against the 100% that full hurry adds.
pub const ACROSS_SIGMA: f64 = 0.08;
/// Fraction of his arm's speed lost in the same throw [E, unsourced]: 1.5% (0.5 m/s of 37), a
/// little less than a fully off-balance release loses ([`OFF_SPEED_LOSS`]).
pub const ACROSS_SPEED_LOSS: f64 = 0.015;
/// Footwork to get up and balanced after taking the ball on the ground from a dive, s [E].
pub const DIVE_FOOTWORK_S: f64 = 0.3;
/// Momentum toward the target (agent-models §5.5): the speed of a thrower's body toward his
/// target at release in a throw with a run-up (a crow hop), m/s: 3.0 m/s in elite team-handball
/// standing throws with run-up, against 1.5 m/s without (Wagner, Pfusterschmied, von Duvillard
/// & Müller 2011, *J Sports Sci Med* 10, 73, Table 1; read). `ArmStrength` (Statcast's top
/// throws, crow hops) is a throw at this speed; a crow hop from a stand reaches it inside his
/// `Transfer`.
pub const HOP_MPS: f64 = 3.0;
/// Ball speed gained per m/s of body speed toward the target beyond [`HOP_MPS`]: in the same
/// study the run-up's +1.5 m/s of body speed gave +1.6 m/s of ball (22.3 → 23.9 m/s; read).
/// Javelin release speed is likewise the run-up's speed plus the thrower's (Bartlett & Best
/// 1988, cited there).
pub const MOMENTUM_GAIN: f64 = 1.6 / 1.5;
/// The most body speed toward the target a thrower can carry into the block, m/s [E,
/// unsourced]: the gain is then at most 2.1 m/s (4.8 mph), inside the 6.1 mph median spread
/// between an outfielder's hardest throw and his top-10% mean (Savant 2025 arm-strength CSV;
/// docs/calibration/2026-11-19-throw-race.md §4).
pub const HOP_MAX_MPS: f64 = 5.0;

/// A4 decision parameters [E], agent-models §5.5–5.7. These configure beliefs and
/// option admission, never physical outcomes or execution noise.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChoiceParams {
    pub moving_mps: f64,
    pub on_bag_m: f64,
    pub carry_max_m: f64,
    pub tag_reach_m: f64,
    pub continuation_weight: f64,
    /// With two out and both outs sure, the force at second is taken over the batter at first
    /// only when the ball gets there this much sooner, s [E, fitted]: clearly the easier out.
    /// Fitted to whom MLB infielders put out with two out and a runner on first (Statcast 2024,
    /// docs/calibration/2026-12-24-two-out-force.md). The form is the coaching rule: "the
    /// easiest throw", by default first, "a more routine throw" (Gelfius 2012).
    pub two_out_force_sooner_s: f64,
}

impl Default for ChoiceParams {
    fn default() -> Self {
        Self {
            moving_mps: 0.5,
            on_bag_m: 0.05,
            carry_max_m: 8.0,
            tag_reach_m: 1.2,
            continuation_weight: 1.0,
            two_out_force_sooner_s: 0.5,
        }
    }
}

impl ChoiceParams {
    /// Moving destination from a fielder's read of PUBLIC motion only. Arrival
    /// on a bag is not evidence of an advance toward the next one. The caller
    /// may supply noisy estimates; no intention or world object enters here.
    pub fn runner_target(self, path_m: f64, velocity_mps: f64, base_length_m: f64) -> Option<u8> {
        if velocity_mps.abs() < self.moving_mps || (path_m / base_length_m - (path_m / base_length_m).round()).abs() * base_length_m <= self.on_bag_m {
            return None;
        }
        let target = if velocity_mps > 0.0 { (path_m / base_length_m).floor() + 1.0 } else { (path_m / base_length_m).ceil() - 1.0 };
        (target >= 1.0 && target <= 4.0).then_some(target as u8)
    }
}

/// Signed turn adjustment for a throw along `to_target`, having taken the
/// ball facing `facing` (both horizontal; lengths do not matter). A thrower is side-on at
/// release, glove shoulder to the target. Facing the ball he is square, so a target straight
/// ahead takes a quarter turn (the normal case, already in his transfer time); a target off
/// his glove shoulder needs none; one off his throwing shoulder needs a half turn.
/// For targets past the glove shoulder toward his back, continue below -TURN_S to
/// distinguish them from targets in front. Use [`turn_time_s`] for elapsed time adjustments.
pub fn turn_extra_s(facing: Vec3, to_target: Vec3, throws: Hand) -> f64 {
    let (fl, tl) = (m::hypot(facing.x, facing.y), m::hypot(to_target.x, to_target.y));
    if fl < 1e-9 || tl < 1e-9 {
        return 0.0;
    }
    // His left is Z × facing; the glove is on the side opposite the throwing hand.
    let side = if throws == Hand::Right { 1.0 } else { -1.0 };
    let (gx, gy) = (-facing.y / fl * side, facing.x / fl * side);
    let cos = ((gx * to_target.x + gy * to_target.y) / tl).clamp(-1.0, 1.0);
    let quarter = core::f64::consts::FRAC_PI_2;
    let forward = facing.x * to_target.x + facing.y * to_target.y;
    // At the shoulder, rounding in the normalized cosine can put us just inside the quadrant.
    if forward == 0.0 && cos > 0.0 {
        return -TURN_S;
    }
    let angle = m::acos(cos);
    let behind_glove = cos > 0.0 && forward < 0.0;
    let signed = if behind_glove { -angle } else { angle };
    TURN_S * (signed - quarter) / quarter
}

/// Extra time relative to a quarter turn. Equal angles in front of and behind the
/// glove shoulder take the same time, even though only the former crosses the chest.
pub fn turn_time_s(turn_s: f64) -> f64 {
    if turn_s < -TURN_S { -2.0 * TURN_S - turn_s } else { turn_s }
}

/// A throw across the chest lies strictly between straight ahead and the glove
/// shoulder (left for a right-hander, right for a left-hander).
pub fn across_body(facing: Vec3, to_target: Vec3, throws: Hand) -> f64 {
    across_body_from_turn(turn_extra_s(facing, to_target, throws))
}

/// Fraction of the peak penalty from [`turn_extra_s`]. Squaring the parabola
/// gives zero slope at both ends and a peak of one at 45°.
pub fn across_body_from_turn(turn_s: f64) -> f64 {
    let x = (-turn_s / TURN_S).clamp(0.0, 1.0);
    let bump = 4.0 * x * (1.0 - x);
    bump * bump
}

/// The plant owed before a set throw along `to_target` by a fielder who took the ball moving
/// at `catch_vel` (`dove`: he took it on the ground from a dive), s (agent-models §5.5, the
/// catch sets up the throw). His motion off the line to the target (away from it, and across
/// it: [`off_line_mps`]) must be stopped under his braking limit before he can plant his back
/// foot and step to it; the part of that stop inside the glove-to-hand of his transfer
/// ([`PLANT_OVERLAP_S`]) costs nothing. A dive replaces it: he gets up from a standstill. A
/// throw of [`TOSS_MAX_M`] or less (a feed, a flip) counts only motion away, as the pivot's
/// and relay man's exchanges do ([`exchange_footwork_s`]). (Q32 as decided; the owner's Q33 charged only the away part until fielders slowed into the
/// ball as real fielders do, which the approach of agent-models §5.2 now does.)
pub fn footwork_s(catch_vel: Vec3, to_target: Vec3, dove: bool) -> f64 {
    if dove {
        return DIVE_FOOTWORK_S;
    }
    // A toss or a flip is thrown with the arm alone: only motion away from it must be stopped.
    if m::hypot(to_target.x, to_target.y) <= TOSS_MAX_M {
        return exchange_footwork_s(catch_vel, to_target, false);
    }
    (off_line_mps(catch_vel, to_target) / BRAKE_MPS2 - PLANT_OVERLAP_S).max(0.0)
}

/// The longest throw that is a toss or a flip, thrown with the arm alone, m [E, unsourced;
/// coaching has feeds near the bag flipped or tossed underhand on the run]: its plant counts
/// only motion away from it.
pub const TOSS_MAX_M: f64 = 15.0;

/// The plant owed by a double-play pivot man or a relay man before his throw on, s (agent-models
/// §5.5): only his motion away from the target (Q33's rule). Their sourced times
/// ([`PIVOT_S_50`], [`RELAY_S_50`]) are measured whole exchanges, the pivot man's footwork
/// across the bag and the relay man's turn included, so motion across the line is inside them.
pub fn exchange_footwork_s(catch_vel: Vec3, to_target: Vec3, dove: bool) -> f64 {
    if dove {
        return DIVE_FOOTWORK_S;
    }
    (away_mps(catch_vel, to_target) / BRAKE_MPS2 - PLANT_OVERLAP_S).max(0.0)
}

/// The speed a fielder can carry off the line to his target and still owe no plant, m/s
/// (`BRAKE_MPS2` × `PLANT_OVERLAP_S` = 3.2 m/s): what he stops inside his transfer.
pub const PLANT_FREE_MPS: f64 = BRAKE_MPS2 * PLANT_OVERLAP_S;

/// His motion off the line to `to_target` (horizontal): the part away from it and the part
/// across it, |(min(a, 0), across)| with a his speed toward it, m/s (Q32's v_off).
pub fn off_line_mps(vel: Vec3, to_target: Vec3) -> f64 {
    let tl = m::hypot(to_target.x, to_target.y);
    if tl < 1e-9 {
        return 0.0;
    }
    let (ux, uy) = (to_target.x / tl, to_target.y / tl);
    let along = vel.x * ux + vel.y * uy;
    let across = vel.x * uy - vel.y * ux;
    m::hypot(along.min(0.0), across)
}

/// His speed away from his target: the part of `vel` (horizontal) along the line to
/// `to_target` taking him away from it, m/s (0 moving toward it or straight across).
pub fn away_mps(vel: Vec3, to_target: Vec3) -> f64 {
    let tl = m::hypot(to_target.x, to_target.y);
    if tl < 1e-9 {
        return 0.0;
    }
    (-(vel.x * to_target.x + vel.y * to_target.y) / tl).max(0.0)
}

/// Ball speed a thrower adds by coming through the catch toward his target at `vel`, m/s
/// (agent-models §5.5): [`MOMENTUM_GAIN`] per m/s of his speed toward it beyond the crow hop's
/// [`HOP_MPS`], up to [`HOP_MAX_MPS`]. Nothing below that: a set throw from a slower approach
/// (or from a plant) has his crow hop and his `ArmStrength`. No accuracy cost (Wagner et al.
/// 2011: mean radial error 0.30 m with and without the run-up).
pub fn momentum_gain_mps(vel: Vec3, to_target: Vec3) -> f64 {
    let tl = m::hypot(to_target.x, to_target.y);
    if tl < 1e-9 {
        return 0.0;
    }
    let along = (vel.x * to_target.x + vel.y * to_target.y) / tl;
    MOMENTUM_GAIN * (along.min(HOP_MAX_MPS) - HOP_MPS).max(0.0)
}

/// The double-play pivot's catch-to-release at a `Transfer` grade of 50, s (agent-models
/// §5.5) [E, partly sourced]: 13 pivots after an infielder's throw on 2022-2026 MLB video took
/// 0.62 s in the middle, 0.50 to 0.77 s (docs/calibration/2026-12-26-first-base-double-plays.md
/// §2). Clips show mostly plays that worked, so the middle of all pivots is slower; 0.70 s, inside
/// that range, gives each infielder's rate of double plays (MLB 2024;
/// docs/calibration/2026-12-27-quick-ground-ball.md). It was 0.45 s, which passed only while the
/// ground ball, and so the feed, came too late. No split by pivot man is known.
pub const PIVOT_S_50: f64 = 0.70;
/// An infielder's quickest catch-to-release with his usual footwork at grade 50, s
/// (`FielderAttrs::transfer_quick`): the quickest of Kita, Yamamoto & Maeda 2014 (0.640 s). The
/// pivot, relay and flip times scale with his own quick exchange against this.
pub const INFIELD_TRANSFER_50_S: f64 = 0.65;
/// An infielder's catch-to-release on a throw with time in hand at grade 50, before turn and
/// footwork, s (`FielderAttrs::transfer`). Measured: 2024 MLB video, routine throws to first by
/// shortstops and third basemen, catch to release 0.95 s middle (0.57–1.2, n = 5); Statcast
/// 2016, second basemen's exchange on assists 1.2 s average, quickest season 1.02 s
/// (docs/calibration/2026-12-07-runner-race.md §8–9). Set so the game's middle exchange on
/// fielded grounders, turn and footwork included, is about 0.95 s. It was the lab quickest
/// (0.65 s), and infielders threw about 0.25 s sooner than MLB's. [E, partly sourced, likely
/// low]: Statcast's 1.2 s mixes in pivots, which are quicker, so MLB's fielded exchange is above
/// it (Opus measured-exchange review P2-2). Pitchers, catchers and first basemen use it
/// unmeasured.
pub const INFIELD_SET_TRANSFER_50_S: f64 = 0.93;
/// The portion of a clearing step that cannot overlap the turn [E].
/// This applies only after a close force at second, on the throw to first.
/// A generic set pivot (also used for short flips) owes no such step.
pub const PIVOT_SLIDE_DELAY_S: f64 = 0.12;

/// Feet first within the last 0.42 s of a full-speed approach [E].
/// Use visible forward speed and distance, never the runner's private goal.
pub fn sliding_into_second(distance_m: f64, speed_mps: f64) -> bool {
    speed_mps >= 5.0 && distance_m >= 0.04 && distance_m <= speed_mps * 0.42
}

/// How much longer the pivot takes at a `Transfer` grade of 50 when the feed comes up the
/// runner's lane from the first-base side, s (agent-models §5.5): on 2022–2026 MLB video, timed
/// one way, 19 pivots after a first baseman's throw took 0.74 s in the middle and 13 after
/// other infielders' throws 0.62 s (docs/calibration/2026-12-26-first-base-double-plays.md).
/// The pivot man reaches toward first for the ball, with the runner between him and his target,
/// and steps out of the lane before he throws back up it. Only the difference is used, on top of
/// [`PIVOT_S_50`].
pub const LANE_PIVOT_EXTRA_S_50: f64 = 0.12;
/// How far off the line from second to first a feed can come from and still come up the
/// runner's lane, degrees [E]: a first baseman up to about 12 m from his bag; not a second
/// baseman, nor a pitcher or catcher in front of the plate.
pub const LANE_FEED_DEG: f64 = 25.0;

/// Whether a feed from the direction `feed_from` comes up the lane of a runner from first, for a
/// pivot man who throws on along `to_first` (both from second base; lengths do not matter).
pub fn lane_feed(feed_from: Vec3, to_first: Vec3) -> bool {
    let (fl, tl) = (
        m::hypot(feed_from.x, feed_from.y),
        m::hypot(to_first.x, to_first.y),
    );
    if fl < 1e-9 || tl < 1e-9 {
        return false;
    }
    let cos = (feed_from.x * to_first.x + feed_from.y * to_first.y) / (fl * tl);
    cos >= m::cos(LANE_FEED_DEG.to_radians())
}

/// A pivot man's own catch-to-release before turn and footwork, from his `Transfer` (s).
/// `lane`: the feed came up the runner's lane ([`lane_feed`]).
pub fn pivot_s(transfer_s: f64, lane: bool) -> f64 {
    (PIVOT_S_50 + if lane { LANE_PIVOT_EXTRA_S_50 } else { 0.0 }) * transfer_s
        / INFIELD_TRANSFER_50_S
}

/// The relay man's catch-to-release at a `Transfer` grade of 50, s (agent-models §5.5, the
/// relay man's exchange) [E]: an MLB.com analyst's expectation for a big-league shortstop's
/// relay throw home (0.75 s, "Rays' relay even more amazing under dissection"; snippet). Scaled
/// by the `Transfer` grade it is 0.64 s at grade 70, near the one measured elite relay exchange
/// (Tatis Jr., 0.62 s, MLB.com top defensive plays of 2021; snippet). It includes his turn to
/// his next target. No split by relay man or by the base he throws to is known.
pub const RELAY_S_50: f64 = 0.75;

/// A relay man's own catch-to-release, turn included, from his `Transfer` (s).
pub fn relay_s(transfer_s: f64) -> f64 {
    RELAY_S_50 * transfer_s / INFIELD_TRANSFER_50_S
}

/// The catch-to-release of a man who takes a throw at a base and throws on to another one, at a
/// `Transfer` grade of 50, s (agent-models §5.5): the average catcher's exchange on steals,
/// 0.73 s (Statcast 2017, MLB.com; 0.74 s in 2016), the nearest measured catch of a throw and
/// throw to another base. Its elite, 0.64 s, is what [`RUSH_MIN_FRAC`] gives for his quickest.
/// It was 0.7 of his transfer, 0.455 s [E, unsourced]: quicker than any measured catcher
/// (issue #124, #154).
pub const BASE_THROW_S_50: f64 = 0.73;

/// A base receiver's own catch-to-release before turn and footwork, from his `Transfer` (s).
pub fn base_throw_s(transfer_s: f64) -> f64 {
    BASE_THROW_S_50 * transfer_s / INFIELD_TRANSFER_50_S
}

/// The set-up for one throw, in seconds after the fielder has the ball and is on his feet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SetUp {
    /// The soonest he can let it go.
    pub earliest_s: f64,
    /// When he is set: balanced, with his stride behind the throw.
    pub set_s: f64,
    /// He owes footwork to get balanced (moving off the line to his target, or after a dive).
    pub off_balance: bool,
    /// His motion off the line to his target as he took the ball, m/s ([`off_line_mps`]): what
    /// he is still carrying at an early release makes it wilder and slower (the drift term,
    /// [`Self::off_weight`]). Infinite (the default) counts any footwork owed in full, as for a
    /// dive or where the motion is not known.
    pub drift_mps: f64,
    /// How far across his body the throw goes, 0 to 1 ([`across_body`]).
    pub across: f64,
}

impl SetUp {
    /// `base_s`: his catch-to-release for this kind of throw; `turn_s` from
    /// [`turn_extra_s`]; `footwork_s` from [`footwork_s`].
    pub fn new(base_s: f64, turn_s: f64, footwork_s: f64) -> Self {
        Self::routine(base_s, base_s, turn_s, footwork_s)
    }

    /// A throw whose ordinary catch-to-release `base_s` is slower than his quickest with his
    /// usual footwork, `quick_s` (a fielded ball with time in hand): set at `base_s + turn +
    /// footwork`, earliest [`RUSH_MIN_FRAC`] of `quick_s + turn` (he skips his hop).
    pub fn routine(base_s: f64, quick_s: f64, turn_s: f64, footwork_s: f64) -> Self {
        let across = across_body_from_turn(turn_s);
        let turn_s = turn_time_s(turn_s);
        let normal = (base_s + turn_s).max(0.0);
        let quick = (quick_s.min(base_s) + turn_s).max(0.0);
        Self { earliest_s: RUSH_MIN_FRAC * quick, set_s: normal + footwork_s, off_balance: footwork_s > 0.0, drift_mps: f64::INFINITY, across }
    }

    /// The same set-up for a man who took the ball moving `off_line` m/s off the line to his
    /// target ([`off_line_mps`]; not after a dive): the drift term of agent-models §5.5.
    pub fn with_drift(self, off_line: f64) -> Self {
        Self { drift_mps: off_line, ..self }
    }

    /// How off balance a release at `hurry` is, 0 to 1 (agent-models §5.5, Q32's drift term):
    /// the off-line speed he still carries then, having braked at [`BRAKE_MPS2`] since he had
    /// the ball, as a share of [`PLANT_FREE_MPS`] (the drift his transfer absorbs), at most 1.
    /// None if he owes no footwork; set, none (the plant has stopped it).
    pub fn off_weight(&self, hurry: f64) -> f64 {
        if !self.off_balance || hurry <= 0.0 {
            return 0.0;
        }
        let elapsed = self.set_s - hurry * (self.set_s - self.earliest_s);
        ((self.drift_mps - BRAKE_MPS2 * elapsed) / PLANT_FREE_MPS).clamp(0.0, 1.0)
    }

    /// A double-play pivot (agent-models §5.5): the measured pivot times are already the quick
    /// release of a double-play race, so there is no earlier one. Earliest and set are both
    /// `base_s + turn + footwork`, at full arm.
    pub fn pivot(base_s: f64, turn_s: f64, footwork_s: f64) -> Self {
        let t = (base_s + turn_time_s(turn_s)).max(0.0) + footwork_s;
        Self { earliest_s: t, set_s: t, off_balance: footwork_s > 0.0, drift_mps: f64::INFINITY, across: 0.0 }
    }

    /// A relay man's throw on (agent-models §5.5, the relay man's exchange): like the pivot,
    /// the measured relay exchanges are already the quick release of a relay race, so earliest
    /// and set are both `base_s + footwork` (the turn is inside `relay_s`), at full arm.
    pub fn relay(base_s: f64, footwork_s: f64) -> Self {
        let t = base_s.max(0.0) + footwork_s;
        Self { earliest_s: t, set_s: t, off_balance: footwork_s > 0.0, drift_mps: f64::INFINITY, across: 0.0 }
    }

    /// How hurried a release `elapsed_s` into the set-up is: 1 at the earliest, falling
    /// linearly to 0 once he is set.
    pub fn hurry(&self, elapsed_s: f64) -> f64 {
        let span = self.set_s - self.earliest_s;
        if span <= 0.0 { 0.0 } else { ((self.set_s - elapsed_s) / span).clamp(0.0, 1.0) }
    }

    /// Direction σ multiplier of a release at `hurry` (the `F_situation` of agent-models
    /// §1.3 for a throw).
    pub fn sigma_mult(&self, hurry: f64) -> f64 {
        1.0 + hurry * (K_RUSH + K_OFF * self.off_weight(hurry)) + ACROSS_SIGMA * self.across
    }

    /// Fraction of his arm's speed a release at `hurry` leaves with.
    pub fn speed_mult(&self, hurry: f64) -> f64 {
        1.0 - hurry * (RUSH_SPEED_LOSS + OFF_SPEED_LOSS * self.off_weight(hurry)) - ACROSS_SPEED_LOSS * self.across
    }
}

#[cfg(test)]
mod tests {

    /// agent-models §5.5: which feeds come up the lane, and that only they cost the extra time.
    #[test]
    fn a_first_basemans_feed_comes_up_the_runners_lane() {
        let (home, first, second) = (
            Vec3::ZERO,
            Vec3::new(19.4, 19.4, 0.0),
            Vec3::new(0.0, 38.8, 0.0),
        );
        let up_the_lane = |from: Vec3| lane_feed(from - second, first - second);
        // Within a few steps of his bag, in front of it or behind it.
        for (x, y) in [(19.4, 19.4), (16.0, 16.0), (23.0, 24.0), (17.0, 25.0)] {
            assert!(
                up_the_lane(Vec3::new(x, y, 0.0)),
                "first baseman at ({x}, {y})"
            );
        }
        // Second baseman, pitcher, third baseman, shortstop, catcher.
        for (x, y) in [
            (11.0, 42.0),
            (8.0, 36.0),
            (0.0, 17.0),
            (-17.0, 27.0),
            (-10.0, 44.0),
        ] {
            assert!(!up_the_lane(Vec3::new(x, y, 0.0)), "fielder at ({x}, {y})");
        }
        assert!(!up_the_lane(home));
        assert!(!lane_feed(Vec3::ZERO, first - second));
        assert!((pivot_s(0.65, true) - pivot_s(0.65, false) - LANE_PIVOT_EXTRA_S_50).abs() < 1e-12);
    }

    /// agent-models §5.5: the pivot is 0.70 s at a grade-50 `Transfer` (0.65 s), scaled by the
    /// grade. 13 pivots timed on MLB video took 0.50 to 0.77 s, and clips show few slow ones: at
    /// grade 70 he is inside that range, at grade 30 not far out of it.
    #[test]
    fn pivot_time_by_transfer_grade() {
        assert!((pivot_s(0.65, false) - 0.70).abs() < 1e-12);
        let g70 = pivot_s(0.65 * transfer_scale(70.0), false);
        assert!(
            (g70 - 0.70 / (1.08f64 * 1.08)).abs() < 1e-9 && g70 > 0.50,
            "{g70}"
        );
        assert!(pivot_s(0.65 * transfer_scale(30.0), false) < 0.85);
    }

    /// agent-models §5.5, the relay man's exchange: 0.75 s at grade 50 (the analyst's figure for
    /// a big-league shortstop), and at grade 70 within 0.03 s of the one measured elite relay
    /// exchange (Tatis Jr., 0.62 s); no early release.
    #[test]
    fn relay_time_by_transfer_grade() {
        // The value as set (the analyst's 0.75 s at grade 50).
        assert!((relay_s(0.65) - 0.75).abs() < 1e-12);
        // The sourced check: at grade 70 the grade rule lands within 0.03 s of the one measured
        // elite relay exchange (Tatis Jr., 0.62 s).
        let g70 = relay_s(0.65 * transfer_scale(70.0));
        assert!((g70 - 0.62).abs() < 0.03, "sourced check: grade 70 relay {g70:.3} s against the measured elite 0.62 s");
        let su = SetUp::relay(relay_s(0.65), 0.0);
        assert!(su.earliest_s == su.set_s && su.hurry(su.earliest_s) == 0.0 && su.speed_mult(0.0) == 1.0);
    }

    /// agent-models §5.5: a pivot has no earlier release than its set one, and a release then is
    /// at full arm and normal accuracy.
    #[test]
    fn a_pivot_is_released_set() {
        let su = SetUp::pivot(0.80, -0.06, 0.2);
        assert!((su.earliest_s - 0.94).abs() < 1e-12 && su.earliest_s == su.set_s);
        assert_eq!(su.hurry(su.earliest_s), 0.0);
        assert_eq!((su.speed_mult(0.0), su.sigma_mult(0.0)), (1.0, 1.0));
    }
    use super::*;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    // Freeston et al. 2014 (sources note): total target error 46.9 cm at 80% of maximum
    // speed against 61.1 cm at 100%. Halfway, the linear rule gives the mean of the two.
    #[test]
    fn effort_trades_speed_for_accuracy_as_measured() {
        assert!((effort_sigma_mult(1.0) - 1.0).abs() < 1e-12);
        assert!((effort_sigma_mult(0.80) - 46.9 / 61.1).abs() < 1e-12);
        assert!((effort_sigma_mult(0.90) - (46.9 + 61.1) / 2.0 / 61.1).abs() < 1e-12);
        assert!((effort_sigma_mult(0.5) - effort_sigma_mult(0.8)).abs() < 1e-12, "not below the measured range");
    }

    #[test]
    fn observed_runner_motion_admits_only_the_visible_leg() {
        // §5.6 independent geometry: 90-ft bases, third at 82.296 m. A man on
        // third offers no home play, even an arrival-speed read; leaving it does.
        let p = ChoiceParams::default();
        assert_eq!(p.runner_target(82.296, 0.0, 27.432), None);
        assert_eq!(p.runner_target(82.296, 8.0, 27.432), None);
        assert_eq!(p.runner_target(82.40, 8.0, 27.432), Some(4));
        assert_eq!(p.runner_target(70.0, -6.0, 27.432), Some(2));
        assert_eq!(p.runner_target(70.0, 6.0, 27.432), Some(3));
        assert_eq!(p.runner_target(70.0, 0.0, 27.432), None);
    }

    // agent-models §10: the grade table's printed values.
    #[test]
    fn ratings_match_the_grade_table() {
        assert!(close(arm_strength(50.0), 37.0) && close(arm_strength(80.0), 43.6) && close(arm_strength(20.0), 30.4));
        assert!((arm_accuracy(80.0).to_degrees() - 1.01).abs() < 0.005 && (arm_accuracy(20.0).to_degrees() - 1.43).abs() < 0.005);
        assert!((0.75 * transfer_scale(80.0) - 0.60).abs() < 0.005 && (0.75 * transfer_scale(20.0) - 0.94).abs() < 0.005);
    }

    // agent-models §5.5, the turn: facing the plate (−Y), a right-hander's glove shoulder
    // (his left) points to +X. A target there needs no turn (a quarter turn less than
    // straight ahead), one to −X a half turn (a quarter more).
    #[test]
    fn the_turn_favours_the_glove_side() {
        let face = Vec3::new(0.0, -1.0, 0.0);
        let (left, right, ahead, behind) = (Vec3::new(3.0, 0.0, 0.0), Vec3::new(-3.0, 0.0, 0.0), Vec3::new(0.0, -9.0, 0.0), Vec3::new(0.0, 2.0, 0.0));
        assert!(close(turn_extra_s(face, left, Hand::Right), -0.12));
        assert!(close(turn_extra_s(face, right, Hand::Right), 0.12));
        assert!(close(turn_extra_s(face, ahead, Hand::Right), 0.0));
        assert!(close(turn_extra_s(face, behind, Hand::Right), 0.0));
        // A left-hander is the mirror image.
        assert!(close(turn_extra_s(face, left, Hand::Left), 0.12));
        assert!(close(turn_extra_s(face, right, Hand::Left), -0.12));
        // Halfway between ahead and the glove side: 45° less turn, 0.06 s saved.
        assert!(close(turn_extra_s(face, Vec3::new(1.0, -1.0, 0.0), Hand::Right), -0.06));
    }

    #[test]
    fn across_the_body_peaks_halfway_to_the_glove_shoulder() {
        let face = Vec3::new(0.0, -1.0, 0.0);
        let glove = Vec3::new(3.0, 0.0, 0.0);
        for (hand, side) in [(Hand::Right, 1.0), (Hand::Left, -1.0)] {
            let target = |x: f64, y: f64| Vec3::new(side * x, y, 0.0);
            let penalty = |x, y| across_body(face, target(x, y), hand);
            for (x, y) in [(0., -1.), (1., 0.), (1., 1.), (0., 1.), (-1., 1.), (-1., 0.), (-1., -1.)] {
                assert_eq!(penalty(x, y), 0.0);
            }
            assert!(close(penalty(1., -1.), 1.0));
            let a = penalty(1., -3.);
            assert!(0.0 < a && a < 1.0 && close(a, penalty(3., -1.)));
            let turn = |y| turn_extra_s(face, target(1., y), hand);
            let setup = |y| SetUp::routine(0.93, 0.65, turn(y), 0.0);
            let (front, rear) = (setup(-1.), setup(1.));
            assert!(close(front.across, 1.0) && rear.across == 0.0);
            assert!(close(front.set_s, rear.set_s) && close(front.earliest_s, rear.earliest_s));
            assert!(close(SetUp::pivot(0.8, turn(1.), 0.0).set_s, SetUp::pivot(0.8, turn(-1.), 0.0).set_s));
        }
        let diagonal = Vec3::new(1.0, 1.0, 0.0);
        assert_eq!(across_body(diagonal, Vec3::new(-1.0, 1.0, 0.0), Hand::Right), 0.0);
        // No facing known, or no distance: nothing.
        assert_eq!(across_body(Vec3::ZERO, glove, Hand::Right), 0.0);
        assert_eq!(across_body(face, Vec3::ZERO, Hand::Right), 0.0);
    }

    // The penalty on a routine set-up: small and capped, the same by hand mirrored, and
    // present whatever the hurry. A pivot's or relay man's measured exchange has none.
    #[test]
    fn the_across_penalty_is_small_and_capped() {
        let face = Vec3::new(0.0, -1.0, 0.0);
        let to = |x: f64, y: f64| Vec3::new(x, y, 0.0);
        let su = |to_t: Vec3, h: Hand| SetUp::routine(0.93, 0.65, turn_extra_s(face, to_t, h), 0.0);
        let straight = su(to(0.0, -20.0), Hand::Right);
        let arm_side = su(to(-20.0, 0.0), Hand::Right);
        let across = su(to(20.0, -20.0), Hand::Right);
        for h in [0.0, 0.5, 1.0] {
            assert_eq!((straight.sigma_mult(h), straight.speed_mult(h)), (1.0 + h * K_RUSH, 1.0 - h * RUSH_SPEED_LOSS));
            assert_eq!(arm_side.sigma_mult(h), straight.sigma_mult(h));
            assert!(close(across.sigma_mult(h) - straight.sigma_mult(h), ACROSS_SIGMA));
            assert!(close(straight.speed_mult(h) - across.speed_mult(h), ACROSS_SPEED_LOSS));
        }
        // Mirrored.
        let lefty = su(to(-20.0, -20.0), Hand::Left);
        assert_eq!((lefty.sigma_mult(0.3), lefty.speed_mult(0.3)), (across.sigma_mult(0.3), across.speed_mult(0.3)));
        // Keep the estimated caps even at the peak.
        assert!(ACROSS_SIGMA <= 0.08 && ACROSS_SPEED_LOSS <= 0.015);
        assert_eq!(across_body_from_turn(-10.0), 0.0);
        assert_eq!(across_body_from_turn(5.0), 0.0);
        // Pivot, relay: none.
        assert_eq!(SetUp::pivot(0.8, -0.5 * TURN_S, 0.0).across, 0.0);
        assert_eq!(SetUp::relay(0.75, 0.0).across, 0.0);
        assert_eq!(SetUp::pivot(0.8, -0.5 * TURN_S, 0.0).sigma_mult(0.0), 1.0);
    }

    // The first baseman's throw to second, the reason left-handers play first: fielding a
    // grounder at (19, 22) facing the plate, second base (0, 38.8) is off a right-hander's
    // throwing shoulder and off a left-hander's glove shoulder.
    #[test]
    fn a_left_handed_first_baseman_turns_less_to_throw_to_second() {
        let at = Vec3::new(19.0, 22.0, 0.0);
        let face = Vec3::new(-at.x, -at.y, 0.0);
        let to = Vec3::new(0.0 - at.x, 38.8 - at.y, 0.0);
        let [r, l] = [Hand::Right, Hand::Left].map(|hand| turn_time_s(turn_extra_s(face, to, hand)));
        assert!(r > 0.09 && l < -0.09 && close(r, -l), "right {r:.3}, left {l:.3}");
    }

    // agent-models §5.5, the catch sets up the throw: the plant is the stop under the braking
    // limit beyond what he stops inside his transfer (`PLANT_FREE_MPS`). Two independent
    // figures: §5.3's full stop from 7 m/s, 1.47 s, and the free speed v_f. A stop at a constant
    // limit scales with speed, so from 7 m/s he owes 1.47 × (7 − v_f)/7.
    #[test]
    fn the_plant_is_the_stop_under_the_braking_limit() {
        let to = Vec3::new(30.0, 0.0, 0.0);
        let plant_7 = footwork_s(Vec3::new(-7.0, 0.0, 0.0), to, false);
        assert!((plant_7 - 1.47 * (7.0 - PLANT_FREE_MPS) / 7.0).abs() < 0.005, "{plant_7}");
        assert_eq!(footwork_s(Vec3::new(-PLANT_FREE_MPS, 0.0, 0.0), to, false), 0.0);
        assert!(footwork_s(Vec3::new(-PLANT_FREE_MPS - 0.1, 0.0, 0.0), to, false) > 0.0);
        // Toward the target: nothing to stop, at any speed.
        assert_eq!(footwork_s(Vec3::new(7.0, 0.0, 0.0), to, false), 0.0);
        // Straight across the line (Q32, restored with the approach): the same stop as away.
        assert!(close(footwork_s(Vec3::new(0.0, 7.0, 0.0), to, false), plant_7));
        // A diagonal away counts all of its motion off the line: 5 m/s at 53° off straight
        // back is 3 m/s away and 4 m/s across, the plant of 5 m/s straight away. Coming toward
        // the target at 4 m/s with 3 m/s across counts the 3 m/s across only.
        assert!(close(footwork_s(Vec3::new(-3.0, 4.0, 0.0), to, false), footwork_s(Vec3::new(-5.0, 0.0, 0.0), to, false)));
        assert!(close(off_line_mps(Vec3::new(-3.0, 4.0, 0.0), to), 5.0) && close(off_line_mps(Vec3::new(4.0, 3.0, 0.0), to), 3.0));
        assert!(close(away_mps(Vec3::new(-3.0, 4.0, 0.0), to), 3.0) && close(away_mps(Vec3::new(4.0, 3.0, 0.0), to), 0.0));
        // Under the free speed in any direction, nothing.
        assert_eq!(footwork_s(Vec3::new(-1.8, 2.4, 0.0), to, false), 0.0);
        // A toss (a target within 15 m) counts only motion away, like the pivot's exchange.
        let toss = Vec3::new(12.0, 0.0, 0.0);
        assert_eq!(footwork_s(Vec3::new(0.0, 7.0, 0.0), toss, false), 0.0);
        assert!(close(footwork_s(Vec3::new(-7.0, 0.0, 0.0), toss, false), plant_7));
        assert_eq!(exchange_footwork_s(Vec3::new(0.0, 7.0, 0.0), to, false), 0.0);
        // A dive: his get-up from a standstill replaces it.
        assert_eq!(footwork_s(Vec3::ZERO, to, true), 0.3);
        assert_eq!(footwork_s(Vec3::new(-5.0, 0.0, 0.0), to, true), 0.3);
    }

    // Wagner et al. 2011 (Table 1): body speed toward the goal 1.5 → 3.0 m/s with the run-up gave
    // ball speed 22.3 → 23.9 m/s. A throw with the crow hop's 3.0 m/s is `ArmStrength` (gain 0);
    // 1.5 m/s more toward the target gives the study's 1.6 m/s; the gain stops at HOP_MAX_MPS.
    #[test]
    fn coming_through_the_catch_adds_the_measured_run_up_gain() {
        let to = Vec3::new(0.0, -60.0, 0.0);
        assert_eq!(momentum_gain_mps(Vec3::new(0.0, -3.0, 0.0), to), 0.0);
        assert_eq!(momentum_gain_mps(Vec3::ZERO, to), 0.0);
        assert_eq!(momentum_gain_mps(Vec3::new(0.0, 6.0, 0.0), to), 0.0);
        assert!((momentum_gain_mps(Vec3::new(0.0, -4.5, 0.0), to) - (23.9 - 22.3)).abs() < 1e-9);
        let cap = momentum_gain_mps(Vec3::new(0.0, -9.0, 0.0), to);
        assert!(close(cap, momentum_gain_mps(Vec3::new(0.0, -HOP_MAX_MPS, 0.0), to)) && cap * 2.2369 < 6.1, "{cap}");
    }

    // The worked example of agent-models §5.5: an infielder (0.65 s) moving away.
    #[test]
    fn hurry_runs_from_the_earliest_release_to_set() {
        let s = SetUp::new(0.65, 0.0, 0.2);
        assert!(close(s.earliest_s, 0.572) && close(s.set_s, 0.85) && s.off_balance);
        assert!(close(s.hurry(0.572), 1.0) && close(s.hurry(0.85), 0.0) && close(s.hurry(0.711), 0.5));
        assert!(close(s.hurry(0.1), 1.0) && close(s.hurry(2.0), 0.0));
        assert!(
            close(s.sigma_mult(1.0), 1.0 + K_RUSH + K_OFF)
                && close(s.speed_mult(1.0), 1.0 - RUSH_SPEED_LOSS - OFF_SPEED_LOSS)
        );
        assert!(
            close(s.sigma_mult(0.5), 1.0 + 0.5 * (K_RUSH + K_OFF))
                && close(
                    s.speed_mult(0.5),
                    1.0 - 0.5 * (RUSH_SPEED_LOSS + OFF_SPEED_LOSS)
                )
        );
        // On balance: only the rush terms.
        let b = SetUp::new(0.65, 0.0, 0.0);
        assert!(close(b.set_s, 0.65) && !b.off_balance);
        assert!(
            close(b.sigma_mult(1.0), 1.0 + K_RUSH)
                && close(b.speed_mult(1.0), 1.0 - RUSH_SPEED_LOSS)
        );
        assert!(close(b.sigma_mult(0.0), 1.0) && close(b.speed_mult(0.0), 1.0));
    }

    // agent-models §5.5, the drift term (Q32): how off balance a hurried release is follows the
    // off-line speed still unbraked then, at the braking limit since he had the ball, as a
    // share of the free speed his transfer absorbs (`PLANT_FREE_MPS`, 3.2 m/s). Transfer 0.65 s,
    // earliest 0.572 s: from 7 m/s off the line he still carries 7 − 4.75·0.572 = 4.28 m/s at the
    // earliest release (fully off balance, as the old rule had every footwork); from 4.5 m/s,
    // 1.78 m/s (a little over half); set, none. Unknown drift (a dive) counts in full.
    #[test]
    fn the_drift_term_follows_the_unbraked_speed() {
        let to = Vec3::new(30.0, 0.0, 0.0);
        let fast = SetUp::new(0.65, 0.0, footwork_s(Vec3::new(0.0, 7.0, 0.0), to, false)).with_drift(7.0);
        assert!(close(fast.off_weight(1.0), 1.0) && close(fast.sigma_mult(1.0), 1.0 + K_RUSH + K_OFF));
        let slow = SetUp::new(0.65, 0.0, footwork_s(Vec3::new(0.0, 4.5, 0.0), to, false)).with_drift(4.5);
        // 1.78 of the 3.2 m/s his transfer absorbs (worked above).
        let w = slow.off_weight(1.0);
        assert!(slow.off_balance && (w - 0.557).abs() < 0.01, "{w}");
        assert!(
            close(slow.sigma_mult(1.0), 1.0 + K_RUSH + K_OFF * w)
                && close(
                    slow.speed_mult(1.0),
                    1.0 - RUSH_SPEED_LOSS - OFF_SPEED_LOSS * w
                )
        );
        assert_eq!((slow.off_weight(0.0), fast.off_weight(0.0)), (0.0, 0.0));
        let dive = SetUp::new(0.65, 0.0, footwork_s(Vec3::ZERO, to, true));
        assert_eq!(dive.off_weight(1.0), 1.0);
    }

    // A sourced check of the hurry rule with the drift term (approach note §3): Báez's backhand
    // deep in the hole (Statcast, MLB.com 2020, read) was let go 0.60 s after he had it at 81.0
    // mph, against his 88.3 mph max-effort arm (92%). An elite `Transfer` (grade 70: 0.65 s ×
    // 1.08⁻² = 0.557 s), moving away from first at 4–5 m/s, let go at 0.60 s, keeps 95–98% of
    // his arm under the rule. That rule comes from 18,500 throws of 2024 (OFF_SPEED_LOSS); this
    // one play lost more than most, so it is a limit: hurry costs something, and no more than here.
    #[test]
    fn the_hurry_rule_matches_a_measured_backhand_exchange() {
        let to = Vec3::new(30.0, -10.0, 0.0);
        let base = 0.65 * transfer_scale(70.0);
        for away in [4.0, 4.5, 5.0] {
            let vel = to.normalized() * -away;
            let su = SetUp::new(base, 0.0, footwork_s(vel, to, false)).with_drift(off_line_mps(vel, to));
            let kept = su.speed_mult(su.hurry(0.60));
            assert!(
                kept > 81.0 / 88.3 && kept < 1.0,
                "moving away at {away} m/s he keeps {kept:.3} of his arm"
            );
        }
    }

    // agent-models §5.5, all three terms together: set = Transfer + turn + footwork, and he can
    // let go from RUSH_MIN_FRAC (0.88) of Transfer + turn (the footwork is not part of it).
    // Transfer 0.65 s:
    //   off his throwing shoulder (+0.12) and moving away at 5 m/s (plant ≈ 1.47·(5 − v_f)/7 by
    //     §5.3's stop, v_f the free speed): set ≈ 0.65+0.12+plant, earliest = 0.88·0.77 = 0.6776;
    //     at 0.7 s hurry = (set−0.7)/(set−0.6776);
    //   off his glove shoulder (−0.12) after a dive (+0.3): set = 0.65−0.12+0.3 = 0.83,
    //     earliest = 0.88·0.53 = 0.4664; half way hurry 0.5: speed 1−0.5·0.05 = 0.975,
    //     direction σ ×(1+0.5·2) = 2.
    #[test]
    fn set_up_adds_transfer_turn_and_footwork() {
        let to = Vec3::new(30.0, 0.0, 0.0);
        let a = SetUp::new(0.65, 0.12, footwork_s(Vec3::new(-5.0, 0.0, 0.0), to, false));
        // The plant from 5 m/s away, by §5.3's stop (1.47 s from 7 m/s) beyond the free speed.
        let plant = 1.47 * (5.0 - PLANT_FREE_MPS) / 7.0;
        assert!((a.set_s - (0.77 + plant)).abs() < 0.005 && close(a.earliest_s, 0.6776) && a.off_balance);
        assert!((a.hurry(0.7) - (0.07 + plant) / (0.0924 + plant)).abs() < 0.005);
        let b = SetUp::new(0.65, -0.12, footwork_s(Vec3::ZERO, to, true));
        assert!(close(b.set_s, 0.83) && close(b.earliest_s, 0.4664) && b.off_balance);
        let mid = 0.5 * (0.4664 + 0.83);
        assert!(
            close(b.hurry(mid), 0.5)
                && close(
                    b.speed_mult(0.5),
                    1.0 - 0.5 * (RUSH_SPEED_LOSS + OFF_SPEED_LOSS)
                )
                && close(b.sigma_mult(0.5), 1.0 + 0.5 * (K_RUSH + K_OFF))
        );
        assert_eq!(b.across, 0.0);
        // A fielder taking a throw already facing his target needs 0.7 of the transfer and
        // no turn (§5.5): 0.7 · 0.65 = 0.455 s, earliest 0.4004, on balance.
        let c = SetUp::new(0.7 * 0.65, 0.0, 0.0);
        assert!(close(c.set_s, 0.455) && close(c.earliest_s, 0.4004) && !c.off_balance);
    }

    // §5.5, how hard infielders throw: the measured points (by hand: 14 m to first 0.775 of his
    // hardest / 0.93 = 0.83; to second 0.663 / 0.93 = 0.71), halfway between two of them, longer
    // throws never softer, and a feed never harder than a throw to first of the same length.
    #[test]
    fn infielders_throw_by_length_as_measured() {
        let close = |a: f64, b: f64| (a - b).abs() < 1e-12;
        assert!(close(infield_share(14.0, 1), 0.83) && close(infield_share(14.0, 2), 0.71));
        assert!(close(infield_share(16.0, 1), 0.845) && close(infield_share(2.0, 1), 0.76));
        assert!(close(infield_share(60.0, 4), 1.0) && close(infield_share(60.0, 3), 1.0));
        for base in 1..=4 {
            let by_length: Vec<f64> = (0..=120)
                .map(|d| infield_share(0.5 * d as f64, base))
                .collect();
            assert!(by_length.windows(2).all(|w| w[1] >= w[0]), "to base {base}");
            assert!(
                by_length
                    .iter()
                    .enumerate()
                    .all(|(d, s)| *s <= infield_share(0.5 * d as f64, 1))
            );
        }
    }
}
