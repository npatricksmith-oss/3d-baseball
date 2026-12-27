//! Baseball properties (physics-spec §2) and aerodynamic coefficients (§4.2, §4.4).

use bb_math::units::INCH;

/// Physical properties of the ball.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BallParams {
    /// Mass, kg [S] 5.125 oz.
    pub mass: f64,
    /// Radius, m [D] from the 9.125 in circumference.
    pub radius: f64,
    /// Moment-of-inertia factor α in I = α m R² [E] (R5).
    pub inertia_factor: f64,
}

impl Default for BallParams {
    fn default() -> Self {
        Self {
            mass: 0.14529,
            radius: 9.125 * INCH / (2.0 * core::f64::consts::PI),
            inertia_factor: 0.4,
        }
    }
}

/// Relative humidity of the room where clubs keep their baseballs, % [S]: 57 at 70 °F, by MLB's
/// standard (San Francisco Chronicle, 2022-05-15). The default ball and bat-ball values are for it.
pub const STORED_RH_PCT: f64 = 57.0;

/// Ball COR after storage at `rh_pct`, as a share of its value at [`STORED_RH_PCT`] [S]:
/// 0.574 − 0.122 RH, measured at 60 mph against a cylinder (Nathan, Smith, Faber & Russell 2011,
/// Am. J. Phys. 79, 575, Fig. 4). They assume the same share at the speed of a hit; so do we.
pub fn stored_cor_share(rh_pct: f64) -> f64 {
    (0.574 - 0.001_22 * rh_pct) / (0.574 - 0.001_22 * STORED_RH_PCT)
}

impl BallParams {
    /// The same ball after storage at `rh_pct`: its weight rises by 3.8% from 33% to 97%
    /// humidity [S] (Nathan et al. 2011, Fig. 3).
    pub fn stored_at(self, rh_pct: f64) -> Self {
        Self {
            mass: self.mass * (1.0 + 0.038 * (rh_pct - STORED_RH_PCT) / 64.0),
            ..self
        }
    }
    pub fn area(&self) -> f64 {
        core::f64::consts::PI * self.radius * self.radius
    }
    pub fn inertia(&self) -> f64 {
        self.inertia_factor * self.mass * self.radius * self.radius
    }
}

/// Drag, lift, and spin-decay parameters. Defaults are the Trajectory Calculator values via
/// the `pybbda` port [S, verify: R1].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AeroParams {
    pub cd0: f64,
    /// Drag increase per 1000 rpm of **total** spin (physics-spec §4.2 note).
    pub cdspin: f64,
    pub cl0: f64,
    pub cl1: f64,
    pub cl2: f64,
    /// 1/e spin-decay time at 100 mph, s. `None` disables decay (golden tests).
    pub tau100: Option<f64>,
    /// When false, Magnus force is zeroed (the "no-Magnus twin" used for movement, §12).
    pub magnus: bool,
}

impl Default for AeroParams {
    fn default() -> Self {
        Self { cd0: 0.3008, cdspin: 0.0292, cl0: 0.583, cl1: 2.333, cl2: 1.120, tau100: Some(22.0), magnus: true }
    }
}

impl AeroParams {
    /// Calculator-default aero with no spin decay, as used by the golden tests.
    pub fn calculator() -> Self {
        Self { tau100: None, ..Self::default() }
    }
    pub fn no_magnus(self) -> Self {
        Self { magnus: false, ..self }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_damp_ball_is_heavier_and_bounces_less() {
        // Nathan et al. 2011: 4.5% less COR from 30% to 50%, 3.8% more weight from 33% to 97%.
        assert!((1.0 - stored_cor_share(50.0) / stored_cor_share(30.0) - 0.045).abs() < 0.001);
        let mass = |rh| BallParams::default().stored_at(rh).mass;
        assert!((mass(97.0) / mass(33.0) - 1.038).abs() < 0.001);
        assert_eq!(
            BallParams::default().stored_at(STORED_RH_PCT),
            BallParams::default()
        );
        assert_eq!(stored_cor_share(STORED_RH_PCT), 1.0);
    }
}
