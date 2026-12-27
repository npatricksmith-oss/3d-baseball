//! How a hitter changes his swing with the count (agent-models §3.6, *The swing for the count*).
//!
//! With two strikes he gives up a little bat speed, swings flatter and lets the ball come
//! deeper, so that he can look at it longer. When he is ahead he swings harder and meets the
//! ball farther out in front.
//!
//! The sizes are Statcast differences between swings of the same hitter at the same kind of pitch
//! in the same place (2025, 43 days, 74,440 swings; analysis/statcast/count_swing.py, note
//! docs/calibration/2026-12-26-count-swing.md). They agree with MLB's own two-strike number of
//! 1.6 mph. They are centered on the average swing, so the league's average bat speed, contact
//! depth and attack angle stay where they were.

use crate::swing::{BatterAttrs, SwingTemplate};
use bb_math::units::DEG;
use bb_observe::Count;

/// What one kind of count adds to the hitter's own swing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CountSwing {
    /// Sweet-spot speed at contact, m/s.
    pub speed: f64,
    /// How much farther out in front he plans to meet the ball, m.
    pub out_front: f64,
    /// Attack angle, rad.
    pub attack: f64,
}

/// Two strikes [S].
pub const TWO_STRIKES: CountSwing = CountSwing {
    speed: -0.50,
    out_front: -0.034,
    attack: -1.6 * DEG,
};
/// 2-0, 3-0 and 3-1, when he can wait for his pitch [S].
pub const AHEAD: CountSwing = CountSwing {
    speed: 0.82,
    out_front: 0.076,
    attack: 3.3 * DEG,
};
/// All other counts [S].
pub const EVEN: CountSwing = CountSwing {
    speed: 0.23,
    out_front: 0.012,
    attack: 0.6 * DEG,
};

impl CountSwing {
    pub fn at(count: Count) -> Self {
        match (count.balls, count.strikes) {
            (_, 2..) => TWO_STRIKES,
            (2.., 0) | (3.., 1) => AHEAD,
            _ => EVEN,
        }
    }

    /// The hitter and his swing for this pitch.
    pub fn apply(
        self,
        batter: &BatterAttrs,
        template: &SwingTemplate,
    ) -> (BatterAttrs, SwingTemplate) {
        (
            BatterAttrs {
                bat_speed: batter.bat_speed + self.speed,
                ..batter.clone()
            },
            SwingTemplate {
                contact_y0: template.contact_y0 + self.out_front,
                attack_angle: template.attack_angle + self.attack,
                ..*template
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::swing::plan_swing;
    use bb_math::units::{INCH, MPH};
    use bb_math::{Vec3, m};
    use bb_observe::Hand;
    use bb_physics::bat::BatProfile;
    use bb_physics::contact::BatPose;

    const TIP_TO_SWEET_SPOT: f64 = 0.15;
    const T_CONTACT: f64 = 0.42;

    fn counts() -> impl Iterator<Item = Count> {
        (0..4).flat_map(|balls| (0..3).map(move |strikes| Count { balls, strikes }))
    }

    /// Short and tall, slow and fast, quick and long swings, from both sides.
    fn hitters() -> Vec<BatterAttrs> {
        let mut all = Vec::new();
        for bats in [Hand::Right, Hand::Left] {
            for height in [1.68, 1.85, 2.01] {
                for bat_speed in [28.0, 32.0, 36.0] {
                    for t_swing in [0.130, 0.174] {
                        all.push(BatterAttrs {
                            bats,
                            height,
                            bat_speed,
                            t_swing,
                            ..BatterAttrs::average_rhb()
                        });
                    }
                }
            }
        }
        all
    }

    /// Speed, depth and attack angle of the sweet spot when the bat meets a ball at a place in
    /// the zone (`x` toward first base, `h` from its bottom, 0, to its top, 1).
    fn at_contact(b: &BatterAttrs, tpl: &SwingTemplate, x: f64, h: f64) -> (f64, f64, f64) {
        let bat = BatProfile::default_34in();
        let mass = bat.mass_props();
        let (lo, hi) = (tpl.zone_bottom_frac, tpl.zone_top_frac);
        let z = (lo + h * (hi - lo)) * b.height;
        let aim = Vec3::new(x, tpl.contact_y(b, x), z);
        let attack = tpl.attack_angle_at(b, aim);
        let plan = plan_swing(
            b,
            tpl,
            &bat,
            &mass,
            TIP_TO_SWEET_SPOT,
            aim,
            T_CONTACT,
            attack,
        );
        let pose = plan.swing.at(T_CONTACT);
        let spot = pose.point(bat.length() - TIP_TO_SWEET_SPOT);
        let v = pose.point_velocity(spot, mass.u_cm);
        (v.norm(), spot.y, m::atan2(v.z, m::hypot(v.x, v.y)))
    }

    #[test]
    fn every_count_has_its_kind_of_swing() {
        for c in counts() {
            let want = if c.strikes == 2 {
                TWO_STRIKES
            } else if c.balls >= c.strikes + 2 {
                AHEAD
            } else {
                EVEN
            };
            assert_eq!(CountSwing::at(c), want, "{c:?}");
        }
    }

    #[test]
    fn any_hitter_is_slower_deeper_and_flatter_with_two_strikes_and_the_reverse_when_ahead() {
        let tpl = SwingTemplate::default();
        for b in hitters() {
            for (x, h) in [(0.0, 0.5), (-0.2, 0.2), (0.2, 0.2), (-0.2, 0.8), (0.2, 0.8)] {
                let swing = |kind: CountSwing| {
                    let (b, tpl) = kind.apply(&b, &tpl);
                    at_contact(&b, &tpl, x, h)
                };
                let even = swing(EVEN);
                // Statcast's differences (mph, inches, degrees): two strikes from all other
                // counts, ahead from the counts that are neither.
                for (kind, mph, inches, degrees) in [
                    (TWO_STRIKES, -1.63, -1.81, -2.19),
                    (AHEAD, 1.31, 2.53, 2.70),
                ] {
                    let got = swing(kind);
                    let near = |got: f64, want: f64| (got - want).abs() < 0.1;
                    let d = (
                        (got.0 - even.0) / MPH,
                        (got.1 - even.1) / INCH,
                        (got.2 - even.2) / DEG,
                    );
                    assert!(
                        near(d.0, mph) && near(d.1, inches) && near(d.2, degrees),
                        "{kind:?}, {b:?}, ball at {x}, {h}: {d:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn the_count_changes_only_speed_depth_and_attack_angle() {
        let tpl = SwingTemplate::default();
        for b in hitters() {
            for c in counts() {
                let (b2, tpl2) = CountSwing::at(c).apply(&b, &tpl);
                let back = BatterAttrs {
                    bat_speed: b.bat_speed,
                    ..b2
                };
                assert_eq!(back, b, "{c:?}");
                let back = SwingTemplate {
                    contact_y0: tpl.contact_y0,
                    attack_angle: tpl.attack_angle,
                    ..tpl2
                };
                assert_eq!(back, tpl, "{c:?}");
            }
        }
    }

    /// MLB's swings by kind of count (2025, the note's sample): the changes cancel out.
    #[test]
    fn the_average_swing_stays_where_it_was() {
        let shares = [(TWO_STRIKES, 0.378), (AHEAD, 0.054), (EVEN, 0.568)];
        let mean = |f: fn(CountSwing) -> f64| shares.iter().map(|&(s, w)| w * f(s)).sum::<f64>();
        assert!(mean(|s| s.speed / MPH).abs() < 0.1);
        assert!(mean(|s| s.out_front / INCH).abs() < 0.1);
        assert!(mean(|s| s.attack / DEG).abs() < 0.1);
    }
}
