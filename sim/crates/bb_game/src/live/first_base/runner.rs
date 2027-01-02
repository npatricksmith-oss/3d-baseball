//! A runner approaching on the foul side and stepping through first.
//! The gait is in body::running. This module owns the line to the bag
//! and the response to the first collision.
use super::impact::{ACROSS, ALONG, Hit};
use super::{BAG_TOP, Pose, Skeleton, Trial, bag_gap, ease};
use bb_math::Vec3;
use bb_observe::Hand;

const BRACE: f64 = 0.145;

#[derive(Clone, Copy)]
pub(super) struct Approach {
    pub body: Skeleton,
    pub speed: f64,
    pub scheduled: f64,
    pub strike: Option<Hit>,
    lane: f64,
    carry: f64,
}

impl Approach {
    pub(super) fn new(trial: &Trial) -> Option<Self> {
        let body = Skeleton::new(trial.runner_height, 1., Hand::Right)?;
        let speed = trial.runner_speed;
        let scheduled = trial.runner_distance / speed;
        Some(Self {
            body,
            speed,
            scheduled,
            strike: None,
            lane: trial.runner_lane,
            carry: 0.,
        })
    }

    pub fn touch(&self) -> f64 {
        self.strike
            .map_or(self.scheduled, |s| s.runner.time(self.scheduled))
    }

    pub fn recovery(&self) -> Option<f64> {
        self.strike.map(|s| s.runner.recovered())
    }

    pub fn lean(&self, t: f64) -> Vec3 {
        self.strike.map_or(Vec3::ZERO, |s| s.runner.lean(t))
    }

    pub fn react(&mut self, mut h: Hit, motion: &super::Motion) {
        // Allow time to brace, then read the lane at 100 Hz and begin
        // lifting again once the fielder has withdrawn to the infield.
        let mut resume = h.at + 0.19 + (h.impulse * 0.001).min(0.12);
        while resume < motion.end() {
            let [a, b] = motion.soles(resume);
            if a.dot(ACROSS).max(b.dot(ACROSS)) < -0.07 {
                break;
            }
            resume += 0.01;
        }
        h.runner.pause = resume - h.at + BRACE;
        self.strike = Some(h);
        // Keep the pelvis moving under the trunk as far as contact allows.
        // Limit that weight transfer when the legs themselves are blocked.
        // Test the combined motion at 3 ms intervals through the plant
        // and early support. This is independent of the export cadence.
        for carry in [1., 0.66, 0.33] {
            self.carry = carry;
            if (1..=72).all(|i| {
                let t = h.at + f64::from(i) * 0.003;
                super::impact::separation(motion, self, t).is_some_and(|gap| gap >= 0.)
            }) {
                return;
            }
        }
        self.carry = 0.;
    }

    fn free(&self, step: f64) -> [Vec3; 2] {
        let mut soles = self.body.running_soles(step, self.speed);
        for p in &mut soles {
            // Aim the inside foot at the outside half of first. The path
            // depends on the shoe's position, so a planted foot stays put.
            let along = p.dot(ALONG);
            *p += ACROSS * (self.lane * ease(-along / 1.25));
        }
        soles
    }

    pub fn milestones(&self) -> impl Iterator<Item = (f64, &'static str)> {
        self.strike.into_iter().flat_map(|h| {
            [
                (h.at + BRACE, "Runner braces"),
                (h.at + h.runner.pause - BRACE, "Runner pushes off"),
            ]
        })
    }

    pub fn pose(&self, t: f64) -> Option<Pose> {
        let step = self.strike.map_or(t, |s| s.runner.clock(t)) - self.scheduled;
        let mut soles = self.free(step);
        let mut brace = 0.;
        if let Some(h) = self.strike
            && t > h.at
            && t < h.at + h.runner.pause + BRACE
        {
            let start = self.free(h.at - self.scheduled);
            let down = if t >= h.at + BRACE {
                1.
            } else {
                ease((t - h.at) / BRACE)
            };
            let resume = h.at + h.runner.pause;
            brace = down * ease((resume - t) / BRACE);
            // Step short with the airborne foot. Keep the trailing shoe
            // down for the push, then release it into the next swing.
            for (i, p) in soles.iter_mut().enumerate() {
                let q = start[i];
                if q.z > 0. && q.dot(ALONG) < -0.42 {
                    let away = (-ALONG + ACROSS * 0.18) * (0.36 * (q.z / 0.2).min(1.));
                    let lift = if i == 0 { resume - BRACE } else { resume };
                    let weight = down * (1. - ease((t - lift) / BRACE));
                    if weight > 0. {
                        *p = p.lerp(q.reject(Vec3::Z) + away, weight);
                        if h.kind == "Cleats" && h.normal.z > 0. && t < h.at + BRACE {
                            // Clear the other shoe sideways before lowering.
                            let u = (t - h.at) / BRACE;
                            p.z = q.z * (1. - ease((u - 0.5) * 2.)) + 0.10 * u * (1. - u);
                        }
                        if i == 1 && t >= resume {
                            p.z += 0.16 * weight * (1. - weight);
                        }
                    }
                }
            }
        }
        if self.strike.is_some() {
            self.body
                .running_step(step, self.speed, soles, self.lean(t), brace, self.carry)
        } else {
            self.body
                .running_pose(step, self.speed, soles, self.lean(t))
        }
    }

    pub fn planted(&self, p: Vec3) -> bool {
        p.z == 0. || (p.z == BAG_TOP && bag_gap(p, self.body.sole_length(), true) == 0.)
    }

    pub fn phase(&self, t: f64, p: &Pose) -> &'static str {
        if let Some(h) = self
            .strike
            .filter(|h| t >= h.at && t < h.runner.recovered())
        {
            if t < h.at + BRACE {
                "Checked stride"
            } else if t < h.at + h.runner.pause - BRACE {
                "Braced"
            } else {
                "Recovering"
            }
        } else if self.planted(p.receiving.sole) {
            "Left support"
        } else if self.planted(p.throwing.sole) {
            "Right support"
        } else {
            "Airborne"
        }
    }
}

#[cfg(test)]
mod tests;
