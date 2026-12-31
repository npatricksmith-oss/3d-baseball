//! The runner's last stride. A moving cleat can interrupt it before the
//! outside plant. The receiver's motion is treated as a moving obstacle.
use super::{BAG_TOP, Motion, RUNNER_SHOE, SHOE_WIDTH, ease, footwork::SHOE_SPEED};
use bb_math::Vec3;
use std::f64::consts::FRAC_1_SQRT_2 as K;

const ALONG: Vec3 = Vec3::new(K, K, 0.);
const ACROSS: Vec3 = Vec3::new(K, -K, 0.);
const HEIGHT: f64 = 0.094; // Upper at the heel, uniform for this first proxy [E].
const PLANT: f64 = 0.085;
const OUTSIDE: f64 = 0.13;
const CLEAR: f64 = BAG_TOP + 0.10 + HEIGHT; // Highest swing above the raised bag.
const LIFT_SPEED: f64 = 3.5; // m/s, estimate for lifting out of a checked stride.
// A cubic descent over the height of the obstacle peaks at LIFT_SPEED.
const DESCENT: f64 = 1.5 * (CLEAR - BAG_TOP) / LIFT_SPEED;
const EPS: f64 = 1e-8;

fn free(dt: f64, speed: f64) -> Vec3 {
    let moving = if dt < 0.0 { dt } else { (dt - PLANT).max(0.0) };
    let along = speed * moving * ease(moving.abs() / 0.09);
    let lift = 0.14 * ease(moving.abs() / PLANT);
    // Keep the original last-stride arithmetic for every unobstructed run.
    let axis = (Vec3::X + Vec3::Y).normalized();
    let across = (Vec3::X - Vec3::Y).normalized();
    axis * along + across * OUTSIDE + Vec3::Z * (BAG_TOP + lift)
}

struct Strike {
    at: f64,
    point: Vec3,
    foot: usize,
    normal: Vec3,
    sole: Vec3,
    runner: Vec3,
}

impl Strike {
    // Check forward progress and let the moving face carry the struck
    // shoe only while pushing into it. Lift until above both shoe tops.
    fn lift(&self, t: f64, motion: &Motion) -> Vec3 {
        let push = (motion.soles(t)[self.foot] - self.sole).dot(self.normal);
        let mut p = self.runner + self.normal * push.max(0.);
        p.z = p.z.max(self.runner.z + (t - self.at) * LIFT_SPEED);
        p
    }

    fn clears(&self) -> f64 {
        self.at + (CLEAR - self.runner.z) / LIFT_SPEED
    }
}

pub(super) struct Approach {
    speed: f64,
    scheduled: f64,
    strike: Option<Strike>,
    touch: f64,
}

impl Approach {
    pub(super) fn new(distance: f64, speed: f64, motion: &Motion) -> Option<Self> {
        let scheduled = distance / speed;
        let strike = sweep(scheduled, speed, motion);
        let touch = match &strike {
            None => scheduled,
            Some(s) => {
                let clear = s.clears();
                let start = s.lift(clear, motion);
                let travel = (free(0., speed) - start).reject(Vec3::Z).norm();
                // A smooth transfer has peak speed 1.5 d/T. Recover over
                // the open outside half, then lower the shoe onto first.
                clear + 1.5 * travel / speed + DESCENT
            }
        };
        (touch.is_finite() && touch >= scheduled).then_some(Self {
            speed,
            scheduled,
            strike,
            touch,
        })
    }

    pub(super) fn contact(&self) -> Option<f64> {
        self.strike.as_ref().map(|s| s.at)
    }

    pub(super) fn contact_point(&self) -> Option<Vec3> {
        self.strike.as_ref().map(|s| s.point)
    }

    // Keep this corner of the stride in the recording. An interpolated
    // frame spanning lift and transfer can cut through the shoe's edge.
    pub(super) fn clearance(&self) -> Option<f64> {
        self.strike.as_ref().map(Strike::clears)
    }

    pub(super) fn touch(&self) -> f64 {
        self.touch
    }

    pub(super) fn shoe(&self, t: f64, motion: &Motion) -> Vec3 {
        if t >= self.touch {
            return free(t - self.touch, self.speed);
        }
        let Some(hit) = self.strike.as_ref().filter(|s| t >= s.at) else {
            return free(t - self.scheduled, self.speed);
        };
        let clear = hit.clears();
        if t <= clear {
            return hit.lift(t, motion);
        }
        let plant = free(0., self.speed);
        let down = self.touch - DESCENT;
        if t >= down {
            // The nominal outside lane is clear at and beyond the plant.
            return plant + Vec3::Z * ((CLEAR - BAG_TOP) * ease((self.touch - t) / DESCENT));
        }
        let u = (t - clear) / (down - clear);
        let mut p = hit.lift(clear, motion).lerp(plant, ease(u));
        // Round off the lift above the obstacle, slackening to zero
        // vertical speed over the target. Cap the extra arc at 5 cm [E].
        let arc = ((down - clear) * LIFT_SPEED).min(0.05 * 27. / 4.);
        p.z = CLEAR + arc * u * (1. - u) * (1. - u);
        p
    }
}

// Both prisms align to the diamond. Advance by the earliest possible
// closing time of all separating axes. This is independent of recording
// rate, and cannot skip through a shoe between samples.
fn sweep(arrival: f64, speed: f64, motion: &Motion) -> Option<Strike> {
    let length = motion.body.sole_length();
    let (a, b) = if motion.body.lateral().y < 0. {
        (length, SHOE_WIDTH)
    } else {
        (SHOE_WIDTH, length)
    };
    let runner = [RUNNER_SHOE * 0.5, SHOE_WIDTH * 0.5, HEIGHT * 0.5];
    let fielder = [a * 0.5, b * 0.5, HEIGHT * 0.5];
    // Peak derivative of u*ease(u) is 27/16. The runner's vertical
    // speed is at most 2.48 m/s. Even the shortest tap gives over
    // 32 ms of swing, so an eased 17.62 cm rise peaks below 16.6 m/s.
    let bounds = [SHOE_SPEED + speed * 27.0 / 16.0, SHOE_SPEED, 20.0];
    let mut t = 0.;
    while t < arrival {
        let p = free(t - arrival, speed);
        let mut advance = f64::INFINITY;
        for (foot, sole) in motion.soles(t).into_iter().enumerate() {
            let mut wait: f64 = 0.;
            let mut gap = f64::NEG_INFINITY;
            let mut normal = Vec3::ZERO;
            let mut point = p + Vec3::Z * (HEIGHT * 0.5);
            for (i, axis) in [ALONG, ACROSS, Vec3::Z].into_iter().enumerate() {
                let d = (p - sole).dot(axis);
                let sep = d.abs() - (runner[i] + fielder[i]);
                wait = wait.max(sep / bounds[i]);
                if sep > gap {
                    gap = sep;
                    normal = axis * d.signum();
                }
                // Midpoint of the overlap on each axis, including the
                // coincident faces on the closing axis.
                let lo = (-runner[i]).max(-d - fielder[i]);
                let hi = runner[i].min(-d + fielder[i]);
                point += axis * (0.5 * (lo + hi));
            }
            if gap <= EPS {
                return Some(Strike {
                    at: t,
                    point,
                    foot,
                    normal,
                    sole,
                    runner: p,
                });
            }
            advance = advance.min(wait);
        }
        t += advance;
    }
    None
}

#[cfg(test)]
mod tests;
