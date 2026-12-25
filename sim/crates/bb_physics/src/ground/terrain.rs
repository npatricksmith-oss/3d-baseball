//! OBR Appendix 3, in metres. Keep in step with threejs/mound.js.
use super::*;

pub fn height(x: f64, y: f64) -> f64 {
    let dy = y - MOUND_CENTER_M;
    if x.abs() >= MOUND_R_M || dy.abs() >= MOUND_R_M {
        return 0.0;
    }
    let radius = m::hypot(x, dy);
    if radius >= MOUND_R_M {
        return 0.0;
    }
    let front = 60.0 * FT;
    let rise = (10.0 * FT / 12.0).min((y - front + 10.0 * FT) / 12.0);
    let table = dy.clamp(-5.0 * FT, (1.0 + 34.0 / 12.0) * FT);
    let edge = m::hypot(2.5 * FT, table);
    rise.max(0.0) * ((MOUND_R_M - radius) / (MOUND_R_M - edge)).min(1.0)
}

pub(crate) fn slope(p: Vec3) -> Vec3 {
    if p.x.abs() > MOUND_R_M || (p.y - MOUND_CENTER_M).abs() > MOUND_R_M {
        return Vec3::ZERO;
    }
    // Smooth the crease over a contact patch.
    let d = 0.005;
    Vec3::new(
        height(p.x + d, p.y) - height(p.x - d, p.y),
        height(p.x, p.y + d) - height(p.x, p.y - d),
        0.0,
    ) / (2.0 * d)
}

/// The slope a landing ball meets. At the foot of the mound the smoothed slope can lie between
/// the two it joins, so that a ball coming down on the ground ahead seems to be leaving it. The
/// ground just ahead is then the one it hits.
pub(super) fn grade_met(s: BallState) -> Vec3 {
    let here = slope(s.r);
    if s.v.z < here.dot(s.v) {
        return here;
    }
    let ahead = Vec3::new(s.v.x, s.v.y, 0.0).normalized() * 0.01;
    slope(s.r + ahead)
}

pub(super) fn rolling(mut p: Vec3, mut v: Vec3, raised: bool) -> (Vec3, Vec3) {
    if raised {
        p.z += height(p.x, p.y);
        v.z = slope(p).dot(v);
    }
    (p, v)
}

impl Field {
    // The painted track is a 9 m stroke centred on the fence with round
    // caps at the poles. Refine the closest point on either quadratic wing.
    pub(super) fn warning_track(&self, x: f64, y: f64) -> bool {
        let near = self.fence_lf.min(self.fence_cf).min(self.fence_rf) - 4.5;
        if y < 0.0 || x * x + y * y < near * near {
            return false;
        }
        let limit = core::f64::consts::FRAC_PI_4;
        let mut angle = m::atan2(x, y).clamp(-limit, limit);
        for _ in 0..3 {
            let r = self.fence_at(angle);
            let side = if angle < 0.0 {
                self.fence_lf
            } else {
                self.fence_rf
            };
            let dr = 2.0 * (side - self.fence_cf) * angle / (limit * limit);
            let (s, c) = (m::sin(angle), m::cos(angle));
            let tangent = (x * c - y * s) * r + (x * s + y * c - r) * dr;
            angle = (angle + tangent / (r * r + dr * dr)).clamp(-limit, limit);
        }
        let r = self.fence_at(angle);
        m::hypot(x - r * m::sin(angle), y - r * m::cos(angle)) <= 4.5
    }

    pub fn turf(&self, radius: f64) -> Crossing {
        if self.legacy_hops {
            Crossing::LegacyTurf(radius)
        } else {
            Crossing::Terrain(radius)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mound_profile_and_surface_transitions() {
        let f = Field::default();
        for i in 0..=6 {
            let z = height(0.0, (60.0 - f64::from(i)) * FT);
            assert!((z - f64::from(10 - i) * FT / 12.0).abs() < 1e-9);
        }
        for side in [-1.0, 1.0] {
            let d = FT / core::f64::consts::SQRT_2;
            assert!(f.dirt_at(side * 112.0 * d, 108.0 * d));
            assert!(!f.dirt_at(side * 114.0 * d, 106.0 * d));
        }
        assert!(f.dirt_at(0.0, f.fence_cf - 4.4));
        assert!(!f.dirt_at(0.0, f.fence_cf - 4.6));
        let old = Field {
            legacy_hops: true,
            ..f
        };
        assert!(!old.dirt_at(0.0, old.fence_cf - 4.4));
    }

    /// Balls that come down close to the foot of the mound, all the way round it and at many
    /// speeds, hop on or roll. None goes into the ground (until 2026-12-25 one that hopped down
    /// the last of the back slope fell through the field, about once in 600 games).
    #[test]
    fn no_ball_goes_through_the_ground_at_the_foot_of_the_mound() {
        let env = FlightEnv::default_env();
        let field = Field::default();
        let r = env.ball.radius;
        for turn in 0..24 {
            let a = f64::from(turn) * core::f64::consts::TAU / 24.0;
            for i in 0..12 {
                // From 6 cm inside the edge to 5 cm outside it.
                let from = MOUND_R_M - 0.06 + 0.01 * f64::from(i) + 0.0003;
                let (x, y) = (from * m::sin(a), MOUND_CENTER_M + from * m::cos(a));
                for (heading, vy, vz) in [
                    (0.0, 21.5, -4.8),
                    (0.0, 26.0, -1.2),
                    (0.3, 35.0, -3.0),
                    (-0.3, 12.0, -6.0),
                    (2.8, 15.0, -2.0),
                ] {
                    let v = Vec3::new(vy * m::sin(heading), vy * m::cos(heading), vz);
                    let s = BallState {
                        r: Vec3::new(x, y, r + height(x, y) + 1e-6),
                        v,
                        w: Vec3::ZERO,
                    };
                    let path = batted_path(&env, &field, s, 0.0, |_, _| (0.0, 0.0));
                    assert!(
                        path.t_end() > 0.5,
                        "the path stops short at {x:.3}, {y:.3}, {v:?}"
                    );
                    for k in 0..200 {
                        let (p, _) = path.at(f64::from(k) * 0.01);
                        assert!(
                            p.z > r + height(p.x, p.y) - 2e-3,
                            "{:.3} m under at ({:.2}, {:.2}), from {x:.3}, {y:.3}, {v:?}",
                            r + height(p.x, p.y) - p.z,
                            p.x,
                            p.y
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn comebacker_contacts_slope_and_roll_follows_it() {
        let env = FlightEnv::default_env();
        let field = Field::default();
        let r = env.ball.radius;
        let start = Vec3::new(0.0, 51.0 * FT, r);
        let v = Vec3::new(0.0, 12.0, 0.0);
        let s = BallState {
            r: start + Vec3::Z * 0.12,
            v,
            w: Vec3::ZERO,
        };
        let path = batted_path(&env, &field, s, 0.0, |_, _| (0.0, 0.0));
        let (time, x, y) = path.first_bounce().unwrap();
        assert!(height(x, y) > 0.0);
        assert!((path.at(time).0.z - r - height(x, y)).abs() < 1e-6);
        let roll = roll_path(&env, &field, start, v, 0.0, 0.0, DT_BATTED);
        let mut high = 0.0_f64;
        for i in 0..70 {
            let (p, _) = roll.at(f64::from(i) / 100.0);
            assert!((p.z - height(p.x, p.y) - r).abs() < 1e-8);
            high = high.max(p.z - r);
        }
        assert!((high - 0.254).abs() < 1e-6);
    }
}
