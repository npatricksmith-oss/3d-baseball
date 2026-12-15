//! Pitcher fatigue (agent-models §2.5; league-spec §3.3).
//!
//! **Within a game.** Each pitch costs effort `e = (v_rel / v_max)²` (a full fastball 1, a
//! changeup about 0.8). The pitcher's fatigue is his effort so far over his `Stamina` (an
//! effort budget in pitch-equivalents): `f = Σe / Stamina`. Past `f₀` his release noise grows,
//! his arm speed and his spin fall:
//!
//! ```text
//! F_fatigue = 1 + k_σ · max(0, f − f₀)          (release-angle and speed σ)
//! v_max(f)  = ArmSpeed · (1 − k_v · max(0, f − f₀))
//! spin(f)   = spin     · (1 − k_s · max(0, f − f₀))
//! ```
//!
//! Between innings `f` recovers by `r_inn`. All of these are the spec's [E] values. A search
//! for a sourced velocity-by-pitch-count curve (2026-12-15) found only that velocity loss and
//! the times-through-the-order effect are hard to separate in Statcast data (Baseball
//! Prospectus, 2020–2023 starters); a grade-50 starter here loses about 1 mph by his 100th
//! pitch and 2 mph by his 115th, in the range pitching coaches describe ("hold it as long as
//! they can, then hit a wall").
//!
//! **Across days.** A pitcher's [`ArmLoad`] carries the effort he has not yet recovered. After
//! a game it grows by the game's effort; each night it falls by [`RECOVERY_PER_DAY`] (scaled by
//! his `Recovery`). He starts his next game with that effort already spent: a starter who
//! threw 100 pitches is fresh again after four nights (a five-man rotation, league-spec §3.3),
//! a reliever who threw 20 after one. The record also keeps the pitches of the last five days
//! and the days in a row he pitched, which the manager reads, and a running total of effort
//! for physically grounded injuries later (D18). No dice.

/// Fatigue starts to show past this share of the effort budget [E] (agent-models §2.5).
pub const F0: f64 = 0.75;
/// Release noise growth per unit of fatigue past `F0` [E].
pub const K_SIGMA: f64 = 1.2;
/// Arm speed loss per unit of fatigue past `F0` [E].
pub const K_V: f64 = 0.06;
/// Spin loss per unit of fatigue past `F0` [E].
pub const K_S: f64 = 0.04;
/// Fatigue past `F0` stops making things worse here [E]: at twice his budget a pitcher's
/// release noise is 1.9 times his fresh noise and he has lost 4.5% of his arm speed. Without a
/// limit a pitcher left in with no one to relieve him (a farm bullpen used up in extra innings)
/// would walk every batter and the game would never end.
pub const X_MAX: f64 = 0.75;
/// Fatigue recovered between innings (short rest) [E].
pub const R_INNING: f64 = 0.04;
/// Grade-50 effort budgets, pitch-equivalents (agent-models §10).
pub const STAMINA_STARTER: f64 = 95.0;
pub const STAMINA_RELIEVER: f64 = 30.0;
/// Effort recovered per night at grade-50 `Recovery`, pitch-equivalents [E]: a 100-pitch start
/// (about 88 effort) is recovered in four nights.
pub const RECOVERY_PER_DAY: f64 = 22.0;
/// Days of pitch counts the load record keeps (league-spec §3.3 item 2).
pub const LOAD_DAYS: usize = 5;

/// The effort of one pitch released at `v_rel` by a pitcher whose fresh fastball is `v_max`.
pub fn effort(v_rel: f64, v_max: f64) -> f64 {
    if v_max > 0.0 {
        (v_rel / v_max).powi(2)
    } else {
        1.0
    }
}

/// What fatigue does to a pitcher's next pitch: multipliers on his release noise, his arm
/// speed and his spin capacity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tired {
    pub command: f64,
    pub speed: f64,
    pub spin: f64,
}

impl Tired {
    pub const FRESH: Tired = Tired {
        command: 1.0,
        speed: 1.0,
        spin: 1.0,
    };

    /// At fatigue `f` (effort over stamina).
    pub fn at(f: f64) -> Tired {
        let x = (f - F0).clamp(0.0, X_MAX);
        Tired {
            command: 1.0 + K_SIGMA * x,
            speed: (1.0 - K_V * x).max(0.5),
            spin: (1.0 - K_S * x).max(0.5),
        }
    }

    pub fn is_fresh(&self) -> bool {
        *self == Tired::FRESH
    }
}

/// A pitcher's load carried from day to day (league-spec §3.3). Stored by the league between
/// games; a game takes it in and hands back the effort it added.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ArmLoad {
    /// Effort not yet recovered, pitch-equivalents.
    pub residual: f64,
    /// Pitches on each of the last days, yesterday first.
    pub pitches: [u16; LOAD_DAYS],
    /// Days in a row he has pitched, through yesterday.
    pub days_in_row: u8,
    /// Every pitch's effort over his career (physical load for D18).
    pub total_effort: f64,
    /// Pitches thrown today (games not yet closed by `overnight`).
    pub today: u16,
}

impl ArmLoad {
    /// A game's work: `effort` pitch-equivalents in `pitches` pitches.
    pub fn pitched(&mut self, effort: f64, pitches: u16) {
        self.residual += effort;
        self.total_effort += effort;
        self.today = self.today.saturating_add(pitches);
    }

    /// The night after a day: `recovery` is his per-night recovery (pitch-equivalents).
    pub fn overnight(&mut self, recovery: f64) {
        self.pitches.rotate_right(1);
        self.pitches[0] = self.today;
        self.days_in_row = if self.today > 0 {
            self.days_in_row.saturating_add(1)
        } else {
            0
        };
        self.today = 0;
        self.residual = (self.residual - recovery).max(0.0);
    }

    /// Pitches over the last `days` days (yesterday first).
    pub fn recent(&self, days: usize) -> u32 {
        self.pitches.iter().take(days).map(|&p| p as u32).sum()
    }

    /// Fully rested: nothing carried and no pitch in the last days.
    pub fn rested(&self) -> bool {
        self.residual <= 0.0 && self.days_in_row == 0
    }
}

/// Per-night recovery for a `Recovery` grade (grade 50: [`RECOVERY_PER_DAY`]; ±10% per ten
/// grade points [E]).
pub fn recovery_for_grade(grade: f64) -> f64 {
    RECOVERY_PER_DAY * (1.0 + 0.1 * (grade - 50.0) / 10.0).max(0.3)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fresh_until_three_quarters_of_the_budget_then_worse_with_every_pitch() {
        assert!(Tired::at(0.0).is_fresh());
        assert!(Tired::at(F0).is_fresh());
        let (a, b) = (Tired::at(0.9), Tired::at(1.1));
        assert!(b.command > a.command && a.command > 1.0);
        assert!(b.speed < a.speed && a.speed < 1.0);
        assert!(b.spin < a.spin && a.spin < 1.0);
        // A starter at about 100 pitches (88 effort of 95) loses about 1 mph of 94.
        let t = Tired::at(88.0 / STAMINA_STARTER);
        let mph = 94.0 * (1.0 - t.speed);
        assert!((0.8..1.3).contains(&mph), "{mph}");
    }

    #[test]
    fn a_hundred_pitch_start_is_recovered_in_four_nights_and_a_short_relief_outing_in_one() {
        let mut s = ArmLoad::default();
        s.pitched(88.0, 100);
        for night in 1..=4 {
            s.overnight(RECOVERY_PER_DAY);
            assert_eq!(s.residual <= 0.0, night == 4, "night {night}");
        }
        assert_eq!(s.pitches, [0, 0, 0, 100, 0]);
        let mut r = ArmLoad::default();
        r.pitched(17.0, 20);
        r.overnight(RECOVERY_PER_DAY);
        assert_eq!((r.residual, r.days_in_row, r.recent(1)), (0.0, 1, 20));
        r.pitched(17.0, 20);
        r.overnight(RECOVERY_PER_DAY);
        assert_eq!(r.days_in_row, 2);
        r.overnight(RECOVERY_PER_DAY);
        assert!(r.rested());
        assert_eq!(r.total_effort, 34.0);
    }
}
