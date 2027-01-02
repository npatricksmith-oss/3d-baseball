//! A swipe counts only while the held mitt touches the approaching runner.
use super::{Approach, Motion, Pose, RIM, Skeleton, ball_body::glove_gap, first_true};
use bb_math::Vec3;

#[derive(Clone)]
pub(super) struct Touch {
    pub at: f64,
    pub point: Vec3,
    runner: Approach,
}

impl Touch {
    pub fn find(m: &Motion, runner: &Approach, control: Option<f64>) -> Option<Self> {
        let mut t = m.swipe?.max(control?);
        let mut prev = t;
        let end = runner.touch();
        let gap = |t| glove_gap(runner, t, m.pose(t)?.pocket);
        loop {
            let (d, _) = gap(t)?;
            if d <= 0. {
                let at = first_true(prev, t, |s| gap(s).is_some_and(|g| g.0 <= 0.));
                if at >= end {
                    return None;
                }
                return Some(Self {
                    at,
                    point: m.pose(at)?.pocket - gap(at)?.1 * RIM,
                    runner: *runner,
                });
            }
            if t >= end {
                return None;
            }
            prev = t;
            t = (t + (d / 60.).clamp(1e-6, 0.01)).min(end);
        }
    }

    /// The hand gives against the passing runner. Resolve the contact
    /// outwards and bend the arm again with the shoulder fixed.
    pub fn follow(&self, body: &Skeleton, t: f64, pose: &mut Pose) -> Option<()> {
        if t > self.at {
            // Draw the mitt back toward the infield after contact rather
            // than driving to full elbow extension through the runner.
            let elapsed = t - self.at;
            let recoil = (elapsed / 0.065).min(1.);
            let settle = 1. - super::ease((elapsed - 0.065) / 0.18);
            let aim = pose.pocket - super::impact::ACROSS * (RIM * recoil * (2. - recoil) * settle);
            body.yield_glove(pose, aim);
            for _ in 0..4 {
                let (gap, normal) = glove_gap(&self.runner, t, pose.pocket)?;
                if gap >= -1e-8 {
                    break;
                }
                body.yield_glove(pose, pose.pocket - normal * gap);
            }
        }
        Some(())
    }
}

#[cfg(test)]
mod tests;
