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
    /// What the statistics say that the grades do not (stats-engine-spec §8.2): for each
    /// player with big-league playing time, how his results compared with what his public
    /// grades promise, in Value runs a season. `None` (the first weights; every use inside a
    /// season): Value is the grades alone.
    pub evidence: Option<std::sync::Arc<Evidence>>,
}

/// The statistics' part of a Value model.
#[derive(Clone, Debug, PartialEq)]
pub struct Evidence {
    pub runs: std::collections::BTreeMap<crate::player::PlayerId, f64>,
    /// How far a reader moves toward the evidence when his scouts are as unsure as the
    /// public view.
    pub weight: f64,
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
    pub fn with_evidence(mut self, runs: std::collections::BTreeMap<crate::player::PlayerId, f64>, weight: f64) -> Self {
        self.evidence = Some(std::sync::Arc::new(Evidence { runs, weight }));
        self
    }

    /// What the statistics add to a player's Value for a reader whose scouts are this unsure
    /// of him (`trust`: 0 when he knows the truth, 1 at the public view's ranges;
    /// [`crate::scout::View::trust`]). A reader who knows the truth gets nothing from results.
    pub fn stat_adjust(&self, id: crate::player::PlayerId, trust: f64) -> f64 {
        self.evidence.as_ref().map_or(0.0, |e| e.weight * trust * e.runs.get(&id).copied().unwrap_or(0.0))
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
