//! The one Value number (league-spec §7.1).
//!
//! Value is runs a season for a regular, against an average one at his position. Its weights
//! are **measured from the sim's own games**: `analysis/league/value_weights.py` fits what
//! players did (batting, stolen-base and range runs; a pitcher's runs kept off the board) to
//! the exact grades they had, over seasons played by
//! `examples/results_weight.rs` (docs/calibration/2026-12-25-value-weights.md). Measure them
//! again when a change to the game changes what a skill is worth.
//!
//! A hitter has three parts: his bat, his legs, and his glove **at his position**, because the
//! same skill is worth many runs at shortstop and few at first base. An attribute the game
//! does not use yet (`Composure`, ...) has no weight, so a dead attribute earns nothing.
//!
//! Weights are league-wide facts, the same for every club. A general manager applies them
//! only to a scouting view (§7.2, §8); with the fog off, or for the league's own bookkeeping
//! (the startup history), the view is the truth.

use crate::attr::{ATTR_COUNT, Attr};
use crate::role::{ROLE_COUNT, Role};

#[derive(Clone, Debug, PartialEq)]
pub struct ValueModel {
    /// Which measurement the weights come from (0: the first judgment of 2026-12-14).
    pub version: u32,
    /// A hitter's measured runs count this much in his Value (his bat, legs and glove alike),
    /// so a hitter's Value run is about 3.3 runs on the field [C]. In plain runs our hitters
    /// differ so much more than our pitchers that no pitcher would be among the 375 best paid.
    /// This number keeps the spread of the regulars' Values, and so the pitchers' part of all
    /// pay, as it was with the first weights.
    pub hitter_scale: f64,
    /// Runs per 10 grade points, what a hitter does at the plate.
    pub bat: Vec<(Attr, f64)>,
    /// Runs per 10 grade points for each role: bat, legs and glove together, one entry for
    /// each attribute (empty for a pitcher).
    pub hitter: [Vec<(Attr, f64)>; ROLE_COUNT],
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
    /// The variance of what his results can truly differ from his grades' promise when the
    /// grades are known exactly (0: the formula is taken as right).
    pub model_var: f64,
}

/// The statistics' part of a Value model.
#[derive(Clone, Debug, PartialEq)]
pub struct Evidence {
    /// For each player with big-league playing time.
    pub rows: std::collections::BTreeMap<crate::player::PlayerId, StatRow>,
    /// At most this much is added to or taken from a Value.
    pub cap: f64,
}

impl ValueModel {
    /// The weights every league uses, as measured on 2026-12-26
    /// (docs/calibration/2026-12-25-value-weights.md): runs a season for ten grade points.
    /// Do not judge them by hand; run `analysis/league/value_weights.py`.
    pub fn first() -> Self {
        use Attr::*;
        let bat = vec![
            (BatSpeed, 17.8),
            (Vision, 11.4),
            (Adjustability, 10.0),
            (Timing, 7.0),
            (Speed, 4.0),
            (Discipline, 3.0),
            (QuickHands, 2.9),
            (BatControl, 1.6),
            (Acceleration, 0.9),
            (SpinRecognition, 0.4),
        ];
        let legs = [(Speed, 0.3), (JumpRead, 0.3), (Acceleration, 0.2)];
        // The glove. A catcher's arm is the steals against him.
        let catcher = [
            (ArmStrength, 7.2),
            (Transfer, 4.6),
            (Speed, 1.5),
            (Reaction, 1.4),
            (ArmAccuracy, 1.1),
            (Acceleration, 0.9),
            (Hands, 0.3),
            (Anticipation, 0.3),
        ];
        let first_base = [
            (Speed, 9.7),
            (Acceleration, 6.0),
            (Hands, 5.8),
            (Reaction, 3.5),
            (ArmStrength, 2.7),
            (ReadSkill, 2.3),
            (Transfer, 0.6),
            (ArmAccuracy, 0.1),
        ];
        // Second base, third base and shortstop share one measurement, and so do the three
        // outfielders: apart, they do not predict better.
        let infield = [
            (Speed, 15.1),
            (ArmStrength, 7.6),
            (ArmAccuracy, 7.6),
            (Hands, 5.9),
            (Reaction, 4.7),
            (ReadSkill, 4.5),
            (Acceleration, 2.9),
            (Transfer, 2.4),
            (Anticipation, 0.2),
        ];
        let outfield = [
            (Speed, 14.7),
            (ReadSkill, 4.4),
            (Reaction, 3.5),
            (Hands, 3.4),
            (Acceleration, 2.6),
            (ArmStrength, 1.6),
            (Agility, 0.9),
            (ArmAccuracy, 0.6),
            (Transfer, 0.6),
        ];
        let hitter = Role::ALL.map(|role| {
            let glove: &[(Attr, f64)] = match role {
                Role::SP | Role::RP => return Vec::new(),
                Role::C => &catcher,
                Role::B1 => &first_base,
                Role::B2 | Role::B3 | Role::SS => &infield,
                Role::LF | Role::CF | Role::RF => &outfield,
            };
            let mut whole = bat.clone();
            for &(a, k) in legs.iter().chain(glove) {
                match whole.iter_mut().find(|(b, _)| *b == a) {
                    Some(w) => w.1 += k,
                    None => whole.push((a, k)),
                }
            }
            whole
        });
        Self {
            version: 1,
            hitter_scale: 0.30,
            bat,
            hitter,
            pitcher: vec![
                (ArmSpeed, 9.0),
                (Command, 9.0),
                (SpinCapacity, 2.0),
                (Extension, 1.5),
            ],
            per_pitch: 1.0,
            reliever_scale: 0.5,
            //            SP   RP    C    1B   2B   3B   SS   LF    CF   RF
            role_adjust: [0.0, -3.0, 6.0, -5.0, 2.0, 2.0, 5.0, -2.0, 3.0, 0.0],
            evidence: None,
        }
    }

    /// The first weights [E], a judgment of 2026-12-14. Only a practice game uses them, to
    /// pick its two clubs ([`crate::exhibition`]): a saved play and a play report open their
    /// game again from its seed, so a seed must go on giving the same players.
    pub fn practice() -> Self {
        use Attr::*;
        let bat = vec![
            (BatSpeed, 7.0),
            (Vision, 6.0),
            (Timing, 3.0),
            (Discipline, 3.0),
            (BatControl, 2.0),
            (QuickHands, 1.5),
            (SpinRecognition, 1.0),
            (Adjustability, 1.0),
        ];
        let rest = [
            (Speed, 2.0),
            (Reaction, 1.0),
            (Hands, 1.0),
            (ReadSkill, 1.0),
            (ArmStrength, 1.0),
            (Agility, 0.5),
            (Acceleration, 0.5),
        ];
        let hitter = Role::ALL.map(|role| {
            if role.is_pitcher() {
                Vec::new()
            } else {
                bat.iter().chain(&rest).copied().collect()
            }
        });
        Self {
            version: 0,
            hitter_scale: 1.0,
            bat,
            hitter,
            pitcher: vec![
                (ArmSpeed, 9.0),
                (Command, 9.0),
                (SpinCapacity, 2.0),
                (Extension, 1.5),
            ],
            per_pitch: 1.0,
            reliever_scale: 0.5,
            ..Self::first()
        }
    }

    /// The same weights, with the statistics' evidence.
    pub fn with_evidence(
        mut self,
        rows: std::collections::BTreeMap<crate::player::PlayerId, StatRow>,
        cap: f64,
    ) -> Self {
        self.evidence = Some(std::sync::Arc::new(Evidence { rows, cap }));
        self
    }

    /// The variance of a club's reading of a player's Value that comes from its scouts'
    /// ranges (league-spec §8 item 4: each grade's center is the truth plus an even draw of up
    /// to `u_max` of the half-width, so a grade's variance is `(u_max x half)^2 / 3`).
    pub fn scout_variance(&self, v: &crate::scout::View) -> f64 {
        let role = v.player.role;
        let scale = self.scale(role);
        self.weights(role).iter().map(|(a, k)| (scale * k / 10.0 * (v.grades[a.index()] - v.low[a.index()]) * v.u_max).powi(2) / 3.0).sum()
    }

    /// The weight a club puts on a player's results: the best linear blend given what it
    /// does not know (`unknown`), how strongly results track Value (`share`), and his
    /// sample's variance (`noise`). Reduces to `unknown / (unknown + noise)` when `share`
    /// is 1; nothing unknown (or `share` 0), no weight on results.
    pub fn stat_weight(&self, v: &crate::scout::View) -> f64 {
        let Some(row) = self
            .evidence
            .as_ref()
            .and_then(|e| e.rows.get(&v.player.id))
        else {
            return 0.0;
        };
        let unknown = self.scout_variance(v) + row.model_var;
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
    /// nothing from results only while the row's `model_var` is 0.
    pub fn stat_adjust(&self, v: &crate::scout::View) -> f64 {
        let (Some(e), Some(difference)) = (self.evidence.as_ref(), self.stat_difference(v)) else { return 0.0 };
        (self.stat_weight(v) * difference).clamp(-e.cap, e.cap)
    }

    /// The weights that count for a role, one entry for each attribute.
    pub fn weights(&self, role: Role) -> &[(Attr, f64)] {
        if role.is_pitcher() {
            &self.pitcher
        } else {
            &self.hitter[role.index()]
        }
    }

    /// How much of a role's measured runs its Value counts.
    fn scale(&self, role: Role) -> f64 {
        match role {
            Role::SP => 1.0,
            Role::RP => self.reliever_scale,
            _ => self.hitter_scale,
        }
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
        self.bat
            .iter()
            .map(|(a, k)| k * (Self::counted(*a, grades[a.index()]) - 50.0) / 10.0)
            .sum()
    }

    /// One grade for the whole player, 20 to 80 like the others: the mean of the grades that
    /// Value counts for his role, each with its weight. It rises with every one of them, so
    /// the low and high ends of a club's readings give the ends of its range.
    pub fn overall(&self, role: Role, grades: &[f64; ATTR_COUNT]) -> f64 {
        let weights = self.weights(role);
        let total: f64 = weights.iter().map(|(_, k)| k).sum();
        let counted = weights
            .iter()
            .map(|(a, k)| k * Self::counted(*a, grades[a.index()]));
        counted.sum::<f64>() / total
    }

    /// A player's Value from a view of his grades (truth or a scouting view), runs a season
    /// against an average regular.
    pub fn value(&self, role: Role, grades: &[f64; ATTR_COUNT], pitches: usize) -> f64 {
        let skills: f64 = self
            .weights(role)
            .iter()
            .map(|(a, k)| k * (Self::counted(*a, grades[a.index()]) - 50.0) / 10.0)
            .sum();
        let more_pitches = if role.is_pitcher() {
            self.per_pitch * (pitches as f64 - 2.0).max(0.0)
        } else {
            0.0
        };
        self.scale(role) * (skills + more_pitches) + self.role_adjust[role.index()]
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
        let average = m.value(Role::RF, &base, 0);
        assert_eq!(average, m.role_adjust[Role::RF.index()]);
        assert!(m.value(Role::RF, &with(Attr::BatSpeed, 60.0), 0) > average);
        assert_eq!(m.value(Role::RF, &with(Attr::Composure, 80.0), 0), average);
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

    /// A hitter is his bat, his legs and his glove at his own position (#317).
    #[test]
    fn the_glove_counts_by_position() {
        let m = ValueModel::first();
        let gain = |role: Role, a: Attr| {
            let mut x = [50.0; ATTR_COUNT];
            let before = m.value(role, &x, 0);
            x[a.index()] = 60.0;
            m.value(role, &x, 0) - before
        };
        let hitters = || Role::ALL.into_iter().filter(|r| !r.is_pitcher());
        for role in Role::ALL {
            // Each attribute once, or the doubt of a scouting range would be counted wrong.
            let w = m.weights(role);
            assert!(!w.is_empty() && w.iter().all(|(_, k)| *k > 0.0));
            for (i, (a, _)) in w.iter().enumerate() {
                assert!(w[..i].iter().all(|(b, _)| a != b), "{} twice", a.name());
            }
        }
        for role in hitters() {
            // The same bat is worth the same everywhere, and all of it counts.
            let other = gain(Role::B1, Attr::BatSpeed);
            assert!((gain(role, Attr::BatSpeed) - other).abs() < 1e-9);
            for (a, k) in &m.bat {
                let whole = m.weights(role).iter().find(|(b, _)| a == b).unwrap().1;
                assert!(whole >= *k);
            }
            // Legs count for more than what they give at the plate.
            let bat = m.bat.iter().find(|(a, _)| *a == Attr::Speed).unwrap().1;
            assert!(
                gain(role, Attr::Speed) > m.hitter_scale * bat,
                "{}",
                role.code()
            );
        }
        // Range is worth most between the bases and least behind the plate.
        for role in hitters().filter(|r| *r != Role::C) {
            assert!(gain(Role::SS, Attr::Speed) >= gain(role, Attr::Speed));
            assert!(gain(role, Attr::Speed) > gain(Role::C, Attr::Speed));
        }
        // An arm counts behind the plate and on the left side, not at first or in the outfield.
        for role in [Role::B1, Role::LF, Role::CF, Role::RF] {
            for arm in [Role::C, Role::SS] {
                assert!(gain(arm, Attr::ArmStrength) > gain(role, Attr::ArmStrength));
            }
        }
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
                        model_var,
                    },
                )]
                .into(),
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
