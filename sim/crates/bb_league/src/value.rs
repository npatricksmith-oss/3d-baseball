//! The one Value number (league-spec §7.1).
//!
//! Value is to be **fitted from the sim's own results**: at offseason step O1 the weights are
//! refit by regressing run value from the season's games on the attributes players had, and
//! stored by season (`value_model`). That fit is build step B5. Until a season has been
//! played there is nothing to fit, so the league starts from the first weights below [E]:
//! a judgment from the sensitivity lab's directions (`sim-cli sensitivity`, PLAN §13.3), in
//! runs a season for a regular per 10 grade points. An attribute the game does not use yet
//! (`Stamina`, `Composure`, ...) has no weight, so a dead attribute earns nothing.
//!
//! Weights are league-wide facts, the same for every club. A general manager applies them
//! only to a scouting view (§7.2, §8); with the fog off, or for the league's own bookkeeping
//! (the startup history), the view is the truth.

use crate::attr::{ATTR_COUNT, Attr};
use crate::role::{ROLE_COUNT, Role};

#[derive(Clone, Debug, PartialEq)]
pub struct ValueModel {
    /// 0 for the first weights; the season of the fit after that.
    pub version: u32,
    /// Runs per 10 grade points, hitters.
    pub hitter: Vec<(Attr, f64)>,
    /// Runs per 10 grade points, a starting pitcher.
    pub pitcher: Vec<(Attr, f64)>,
    /// Runs for each pitch a pitcher has beyond two.
    pub per_pitch: f64,
    /// A reliever's pitching counts this much of a starter's (he pitches fewer innings).
    pub reliever_scale: f64,
    /// The position adjustment, runs (§7.1 item 2: a hitting shortstop beats a hitting first
    /// baseman).
    pub role_adjust: [f64; ROLE_COUNT],
    /// What the statistics say that the grades do not (stats-engine-spec §8.2). `None` (the
    /// first weights; every use inside a season): Value is the grades alone.
    pub evidence: Option<std::sync::Arc<Evidence>>,
}

/// The statistics' part of a Value model.
#[derive(Clone, Debug, PartialEq)]
pub struct Evidence {
    /// For each player with big-league playing time: how his results compared with what his
    /// public grades promise, in Value runs a season, and the variance of that number from
    /// the size of his sample alone.
    pub rows: std::collections::BTreeMap<crate::player::PlayerId, (f64, f64)>,
    /// The variance of what a player's results can truly differ from his grades' promise
    /// when the grades are known exactly [E] (0: the formula is taken as right).
    pub model_var: f64,
    /// At most this much is added to or taken from a Value.
    pub cap: f64,
}

impl ValueModel {
    /// The first weights [E].
    pub fn first() -> Self {
        use Attr::*;
        Self {
            version: 0,
            hitter: vec![
                (BatSpeed, 7.0),
                (Vision, 6.0),
                (Timing, 3.0),
                (Discipline, 3.0),
                (BatControl, 2.0),
                (QuickHands, 1.5),
                (SpinRecognition, 1.0),
                (Adjustability, 1.0),
                (Speed, 2.0),
                (Reaction, 1.0),
                (Hands, 1.0),
                (ReadSkill, 1.0),
                (ArmStrength, 1.0),
                (Agility, 0.5),
                (Acceleration, 0.5),
            ],
            pitcher: vec![(ArmSpeed, 9.0), (Command, 9.0), (SpinCapacity, 2.0), (Extension, 1.5)],
            per_pitch: 1.0,
            reliever_scale: 0.5,
            //            SP   RP    C    1B   2B   3B   SS   LF    CF   RF
            role_adjust: [0.0, -3.0, 6.0, -5.0, 2.0, 2.0, 5.0, -2.0, 3.0, 0.0],
            evidence: None,
        }
    }

    /// The same weights, with the statistics' evidence.
    pub fn with_evidence(mut self, rows: std::collections::BTreeMap<crate::player::PlayerId, (f64, f64)>, model_var: f64, cap: f64) -> Self {
        self.evidence = Some(std::sync::Arc::new(Evidence { rows, model_var, cap }));
        self
    }

    /// The variance of a club's reading of a player's Value that comes from its scouts'
    /// ranges (league-spec §8 item 4: each grade's center is the truth plus an even draw of up
    /// to `u_max` of the half-width, so a grade's variance is `(u_max x half)^2 / 3`).
    pub fn scout_variance(&self, v: &crate::scout::View) -> f64 {
        let role = v.player.role;
        let (weights, scale) = if role.is_pitcher() { (&self.pitcher, if role == Role::RP { self.reliever_scale } else { 1.0 }) } else { (&self.hitter, 1.0) };
        weights.iter().map(|(a, k)| (scale * k / 10.0 * (v.grades[a.index()] - v.low[a.index()]) * v.u_max).powi(2) / 3.0).sum()
    }

    /// How far a club goes by a player's results (0 to 1): what it does not know about him
    /// against that and the noise of his sample. Nothing unknown, no weight on results.
    pub fn stat_weight(&self, v: &crate::scout::View) -> f64 {
        let Some((e, (_, noise))) = self.evidence.as_ref().and_then(|e| Some((e, *e.rows.get(&v.player.id)?))) else { return 0.0 };
        let unknown = self.scout_variance(v) + e.model_var;
        if unknown > 0.0 { unknown / (unknown + noise) } else { 0.0 }
    }

    /// What the statistics add to a player's Value for a club that sees him as `v`
    /// (stats-engine-spec §8.2): its weight on his results times what the results say that
    /// the grades do not, within the cap. A club that knows the truth gets nothing from
    /// results (while `model_var` is 0).
    pub fn stat_adjust(&self, v: &crate::scout::View) -> f64 {
        let Some((e, (residual, _))) = self.evidence.as_ref().and_then(|e| Some((e, *e.rows.get(&v.player.id)?))) else { return 0.0 };
        (self.stat_weight(v) * residual).clamp(-e.cap, e.cap)
    }

    /// The grade that counts: `Discipline` gives nothing above 50 (the cap of
    /// [`crate::game_spec`]: a batter at 50 is already an honest judge of the zone).
    fn counted(a: Attr, grade: f64) -> f64 {
        if a == Attr::Discipline { grade.min(50.0) } else { grade }
    }

    /// What a hitter is worth with the bat alone, runs a season against an average bat: the
    /// hitter weights of the attributes a swing and a take use. The automatic batting order
    /// and the designated hitter use it ([`crate::lineup`]).
    pub fn batting(&self, grades: &[f64; ATTR_COUNT]) -> f64 {
        use Attr::*;
        const BAT: [Attr; 8] = [BatSpeed, Vision, Timing, Discipline, BatControl, QuickHands, SpinRecognition, Adjustability];
        self.hitter.iter().filter(|(a, _)| BAT.contains(a)).map(|(a, k)| k * (Self::counted(*a, grades[a.index()]) - 50.0) / 10.0).sum()
    }

    /// A player's Value from a view of his grades (truth or a scouting view), runs a season
    /// against an average regular.
    pub fn value(&self, role: Role, grades: &[f64; ATTR_COUNT], pitches: usize) -> f64 {
        let sum = |w: &[(Attr, f64)]| w.iter().map(|(a, k)| k * (Self::counted(*a, grades[a.index()]) - 50.0) / 10.0).sum::<f64>();
        if role.is_pitcher() {
            let v = sum(&self.pitcher) + self.per_pitch * (pitches as f64 - 2.0).max(0.0);
            (if role == Role::RP { self.reliever_scale * v } else { v }) + self.role_adjust[role.index()]
        } else {
            sum(&self.hitter) + self.role_adjust[role.index()]
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn more_of_a_weighted_attribute_is_more_value_and_a_dead_one_is_nothing() {
        let m = ValueModel::first();
        let base = [50.0; ATTR_COUNT];
        let with = |a: Attr, g: f64| {
            let mut x = base;
            x[a.index()] = g;
            x
        };
        assert_eq!(m.value(Role::RF, &base, 0), 0.0);
        assert!(m.value(Role::RF, &with(Attr::BatSpeed, 60.0), 0) > 0.0);
        assert_eq!(m.value(Role::RF, &with(Attr::Composure, 80.0), 0), 0.0);
        assert_eq!(m.value(Role::SP, &with(Attr::Stamina, 80.0), 2), 0.0);
        assert!(m.value(Role::SP, &with(Attr::Command, 60.0), 4) > m.value(Role::RP, &with(Attr::Command, 60.0), 4));
        // Position: the same bat is worth more at shortstop than at first base.
        assert!(m.value(Role::SS, &base, 0) > m.value(Role::B1, &base, 0));
    }
}
