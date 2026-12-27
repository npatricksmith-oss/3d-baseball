//! How a hitter changes his swing for the runners and the outs (agent-models §3.6, *The swing
//! for the runners*).
//!
//! With a runner on second and nobody out, a right-handed hitter tries to hit the ball to the
//! right side, so that the runner can go to third. With a runner on third and fewer than two
//! outs, he wants a ball in play that brings the runner home. In both he swings easier and
//! flatter, lets the ball come deeper and sends the bat toward right field.
//!
//! The sizes are Statcast differences from the same hitter's swings with the bases empty, at the
//! same kind of pitch in the same place and kind of count (2025, 43 days;
//! analysis/statcast/situation_swing.py, note
//! docs/calibration/2026-12-26-hitting-for-the-runners.md). Left-handed hitters, who pull the
//! ball to that side anyway, and hitters with two outs change much less in MLB, and here not at
//! all.

use crate::swing::{BatterAttrs, SwingTemplate};
use bb_math::units::{DEG, INCH, MPH};
use bb_observe::Hand;

/// The runners and the outs as the hitter sees them before the pitch.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Situation {
    /// Runners on first, second and third.
    pub on: [bool; 3],
    pub outs: u8,
}

/// What the situation adds to the hitter's swing for the count.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RunnersSwing {
    /// Sweet-spot speed at contact, m/s.
    pub speed: f64,
    /// How much farther out in front he plans to meet the ball, m.
    pub out_front: f64,
    /// Attack angle, rad.
    pub attack: f64,
    /// Attack direction toward the opposite field, rad.
    pub to_oppo: f64,
}

/// A row of the Statcast table: mph, inches, degrees, degrees.
const fn measured(mph: f64, inches: f64, attack: f64, to_oppo: f64) -> RunnersSwing {
    RunnersSwing {
        speed: mph * MPH,
        out_front: inches * INCH,
        attack: attack * DEG,
        to_oppo: to_oppo * DEG,
    }
}

/// A runner on second only, nobody out [S].
pub const MOVE_HIM_TO_THIRD: RunnersSwing = measured(-1.09, -1.31, -1.67, 2.62);
/// A runner on second only, one out [S].
pub const SECOND_ONE_OUT: RunnersSwing = measured(-0.36, -0.96, -1.06, 1.34);
/// A runner on third, fewer than two outs [S].
pub const BRING_HIM_HOME: RunnersSwing = measured(-0.64, -1.75, -1.76, 2.85);
/// A runner on first only, nobody out [S].
pub const BEHIND_THE_RUNNER: RunnersSwing = measured(-0.35, -0.76, -0.79, 1.52);

impl RunnersSwing {
    pub fn at(bats: Hand, now: Situation) -> Self {
        if bats == Hand::Left {
            return Self::default();
        }
        match (now.on, now.outs) {
            ([_, _, true], 0 | 1) => BRING_HIM_HOME,
            ([false, true, false], 0) => MOVE_HIM_TO_THIRD,
            ([false, true, false], 1) => SECOND_ONE_OUT,
            ([true, false, false], 0) => BEHIND_THE_RUNNER,
            _ => Self::default(),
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
                direction: template.direction - self.to_oppo,
                ..*template
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::count_swing::CountSwing;
    use crate::swing::plan_swing;
    use bb_math::{Vec3, m};
    use bb_observe::Count;
    use bb_physics::bat::BatProfile;
    use bb_physics::contact::BatPose;

    const TIP_TO_SWEET_SPOT: f64 = 0.15;
    const T_CONTACT: f64 = 0.42;

    fn situations() -> impl Iterator<Item = Situation> {
        (0..8u8).flat_map(|k| {
            (0..3).map(move |outs| Situation {
                on: [k & 1 != 0, k & 2 != 0, k & 4 != 0],
                outs,
            })
        })
    }

    /// Speed, depth, attack angle and direction toward right field of the sweet spot when the bat
    /// meets a ball `x` toward first base and `z` up.
    fn at_contact(b: &BatterAttrs, tpl: &SwingTemplate, x: f64, z: f64) -> [f64; 4] {
        let bat = BatProfile::default_34in();
        let mass = bat.mass_props();
        let aim = Vec3::new(x, tpl.contact_y(b, x), z);
        let attack = tpl.attack_angle_at(b, aim);
        let tip = TIP_TO_SWEET_SPOT;
        let plan = plan_swing(b, tpl, &bat, &mass, tip, aim, T_CONTACT, attack);
        let pose = plan.swing.at(T_CONTACT);
        let spot = pose.point(bat.length() - tip);
        let v = pose.point_velocity(spot, mass.u_cm);
        [
            v.norm(),
            spot.y,
            m::atan2(v.z, m::hypot(v.x, v.y)),
            m::atan2(v.x, v.y),
        ]
    }

    #[test]
    fn a_right_handed_hitters_bat_changes_as_measured_in_each_situation() {
        let rows = [
            ([false, true, false], 0, [-1.09, -1.31, -1.67, 2.62]),
            ([false, true, false], 1, [-0.36, -0.96, -1.06, 1.34]),
            ([false, false, true], 0, [-0.64, -1.75, -1.76, 2.85]),
            ([true, true, true], 1, [-0.64, -1.75, -1.76, 2.85]),
            ([true, false, false], 0, [-0.35, -0.76, -0.79, 1.52]),
        ];
        for height in [1.68, 1.85, 2.01] {
            for bat_speed in [28.0, 32.0, 36.0] {
                for strikes in 0..3 {
                    let b = BatterAttrs {
                        height,
                        bat_speed,
                        ..BatterAttrs::average_rhb()
                    };
                    let count = CountSwing::at(Count { balls: 1, strikes });
                    let (b, tpl) = count.apply(&b, &SwingTemplate::default());
                    for (x, z) in [
                        (0.0, 0.75),
                        (-0.2, 0.6),
                        (0.2, 0.6),
                        (-0.2, 0.9),
                        (0.2, 0.9),
                    ] {
                        let plain = at_contact(&b, &tpl, x, z);
                        for (on, outs, want) in rows {
                            let kind = RunnersSwing::at(Hand::Right, Situation { on, outs });
                            let (b2, tpl2) = kind.apply(&b, &tpl);
                            let got = at_contact(&b2, &tpl2, x, z);
                            for (i, unit) in [MPH, INCH, DEG, DEG].into_iter().enumerate() {
                                let d = (got[i] - plain[i]) / unit;
                                assert!(
                                    (d - want[i]).abs() < [0.1, 0.25, 0.1, 0.1][i],
                                    "{on:?}, {outs} out, ball at {x}, {z}: number {i} is {d}"
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn nobody_changes_his_swing_with_two_outs_or_the_bases_empty_and_no_left_handed_hitter_does() {
        let none = RunnersSwing::default();
        for now in situations() {
            assert_eq!(RunnersSwing::at(Hand::Left, now), none, "{now:?}");
            if now.outs == 2 || now.on == [false; 3] {
                assert_eq!(RunnersSwing::at(Hand::Right, now), none, "{now:?}");
            }
        }
        let (b, tpl) = (BatterAttrs::average_rhb(), SwingTemplate::default());
        assert_eq!(none.apply(&b, &tpl), (b, tpl));
    }
}
