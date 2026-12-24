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

/// What one player's results say, in a form every club can hold against its own reading of
/// him (stats-engine-spec §8.2). Nothing here comes from any club's scouts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StatRow {
    /// His results in Value runs a season, against the average of his role.
    pub played: f64,
    /// The average Value of his role (the level `played` is measured from).
    pub level: f64,
    /// How much of a Value run above that level the results are expected to show (1, or
    /// less when the league's own fit of results on Value is weaker than expected).
    pub share: f64,
    /// The variance of `played` from the size of his sample alone.
    pub noise: f64,
}

/// The statistics' part of a Value model.
#[derive(Clone, Debug, PartialEq)]
pub struct Evidence {
    /// For each player with big-league playing time.
    pub rows: std::collections::BTreeMap<crate::player::PlayerId, StatRow>,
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
    pub fn with_evidence(mut self, rows: std::collections::BTreeMap<crate::player::PlayerId, StatRow>, model_var: f64, cap: f64) -> Self {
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

    /// The weight a club puts on a player's results: the best linear blend given what it
    /// does not know (`unknown`), how strongly results track Value (`share`), and his
    /// sample's variance (`noise`). Reduces to `unknown / (unknown + noise)` when `share`
    /// is 1; nothing unknown (or `share` 0), no weight on results.
    pub fn stat_weight(&self, v: &crate::scout::View) -> f64 {
        let Some((e, row)) = self
            .evidence
            .as_ref()
            .and_then(|e| Some((e, *e.rows.get(&v.player.id)?)))
        else {
            return 0.0;
        };
        let unknown = self.scout_variance(v) + e.model_var;
        let denom = row.share * row.share * unknown + row.noise;
        if unknown > 0.0 && denom > 0.0 {
            row.share * unknown / denom
        } else {
            0.0
        }
    }

    /// What a player's results say that **this view's** grades do not, in Value runs a
    /// season: his results against what the club that sees him as `v` expects of him. Each
    /// club measures the results against its own reading, never against another's (the
    /// public view's error is not this club's error, and adding it would make this club's
    /// reading worse). `None`: he has no results.
    pub fn stat_difference(&self, v: &crate::scout::View) -> Option<f64> {
        let row = self.evidence.as_ref()?.rows.get(&v.player.id)?;
        let from_grades = self.value(v.player.role, &v.grades, v.player.arsenal.len());
        Some(row.played - row.share * (from_grades - row.level))
    }

    /// What the statistics add to a player's Value for a club that sees him as `v`
    /// (stats-engine-spec §8.2): its weight on his results times what the results say that
    /// its own reading does not, within the cap. When `share` is 1, the club moves from its
    /// reading toward the results and never past them. A club that knows the truth gets
    /// nothing from results (while `model_var` is 0).
    pub fn stat_adjust(&self, v: &crate::scout::View) -> f64 {
        let (Some(e), Some(difference)) = (self.evidence.as_ref(), self.stat_difference(v)) else { return 0.0 };
        (self.stat_weight(v) * difference).clamp(-e.cap, e.cap)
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

    /// One grade for the whole player, 20 to 80 like the others: the mean of the grades that
    /// Value counts for his role, each with its weight. It rises with every one of them, so
    /// the low and high ends of a club's readings give the ends of its range.
    pub fn overall(&self, role: Role, grades: &[f64; ATTR_COUNT]) -> f64 {
        let weights = if role.is_pitcher() {
            &self.pitcher
        } else {
            &self.hitter
        };
        let total: f64 = weights.iter().map(|(_, k)| k).sum();
        let counted = weights
            .iter()
            .map(|(a, k)| k * Self::counted(*a, grades[a.index()]));
        counted.sum::<f64>() / total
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
        // The one grade for the whole player: average skills are an average player, a skill
        // that Value counts moves it, and it never leaves the grades it comes from.
        for role in [Role::RF, Role::SP] {
            assert!((m.overall(role, &base) - 50.0).abs() < 1e-9);
            assert!((m.overall(role, &[35.0; ATTR_COUNT]) - 35.0).abs() < 1e-9);
        }
        assert!(m.overall(Role::RF, &with(Attr::BatSpeed, 60.0)) > 50.0);
        assert!(m.overall(Role::SP, &with(Attr::Command, 60.0)) > 50.0);
        assert_eq!(m.overall(Role::SP, &with(Attr::BatSpeed, 60.0)), 50.0);
        // Position: the same bat is worth more at shortstop than at first base.
        assert!(m.value(Role::SS, &base, 0) > m.value(Role::B1, &base, 0));
    }

    #[test]
    fn stat_weight_uses_optimal_shrinkage_for_weak_fit() {
        let l = crate::season::League::new(3, 2, 2).unwrap();
        let id = l.lineups[0].order[0];
        let v = l.lens().view(crate::scout::PUBLIC, id);
        let unknown = ValueModel::first().scout_variance(&v);
        assert!(unknown > 0.0);
        let model = |share: f64, noise: f64, model_var: f64| {
            ValueModel::first().with_evidence(
                [(
                    id,
                    StatRow {
                        played: 1.0,
                        level: 0.0,
                        share,
                        noise,
                    },
                )]
                .into(),
                model_var,
                6.0,
            )
        };

        // When share is 1, the weight equals unknown / (unknown + noise).
        let noise = 4.0;
        let full = model(1.0, noise, 0.0);
        assert!((full.stat_weight(&v) - unknown / (unknown + noise)).abs() < 1e-12);

        // When share < 1, the weight is share * unknown / (share^2 * unknown + noise).
        for share in [0.5, 0.75] {
            let m = model(share, noise, 0.0);
            let want = share * unknown / (share * share * unknown + noise);
            assert!((m.stat_weight(&v) - want).abs() < 1e-12, "share {share}");
            // Expected squared error E[(e - w*(share*e + eps))^2] is strictly lower than
            // the unweighted-for-share formula unknown / (unknown + noise).
            let mse = |w: f64| (1.0 - w * share).powi(2) * unknown + w * w * noise;
            let naive = unknown / (unknown + noise);
            assert!(
                mse(want) < mse(naive),
                "share {share}: {} vs {}",
                mse(want),
                mse(naive)
            );
            assert!(mse(want) < mse(want - 0.01) && mse(want) < mse(want + 0.01));
        }

        // High uncertainty with weak fit (share 0.5) can exceed 1.0, approaching 1 / share.
        let big_u = model(0.5, 1.0, 20.0);
        let u_total = unknown + 20.0;
        assert!((big_u.stat_weight(&v) - 0.5 * u_total / (0.25 * u_total + 1.0)).abs() < 1e-12);
        assert!(big_u.stat_weight(&v) > 1.0 && big_u.stat_weight(&v) < 2.0);

        // Degenerate zero share or zero uncertainty with zero noise never yields NaN.
        assert_eq!(model(0.0, 0.0, 0.0).stat_weight(&v), 0.0);
        assert_eq!(model(0.0, noise, 0.0).stat_weight(&v), 0.0);
        let exact_league =
            crate::season::League::with_fog(3, 2, 2, crate::scout::FogConfig::off()).unwrap();
        let exact_v = exact_league.lens().view(crate::scout::PUBLIC, id);
        assert_eq!(model(0.5, noise, 0.0).stat_weight(&exact_v), 0.0);
    }
}
