//! First contact between the incoming throw and the moving runner.
use super::impact::{ACROSS, bones};
use super::{Approach, Trajectory, first_true};
use bb_math::Vec3;
use bb_physics::BallParams;

// As in live::pickup, a ball off the body keeps little normal speed [E].
// A glancing blow here leaves tangential velocity alone.
pub(in crate::live) const BODY_E_N: f64 = 0.15;
const VELOCITY_DT: f64 = 1e-5;

#[derive(Clone, Copy, Debug)]
pub(super) struct Block {
    pub at: f64,
    pub part: &'static str,
    pub velocity: Vec3,
}

struct Nearest {
    gap: f64,
    index: usize,
    fraction: f64,
    axis_point: Vec3,
    part: &'static str,
}

fn nearest(runner: &Approach, t: f64, ball: Vec3) -> Option<Nearest> {
    surface(runner, t, ball, BallParams::default().radius)
}

// Closed glove against the same runner shape used for a free ball.
pub(super) fn glove_gap(runner: &Approach, t: f64, pocket: Vec3) -> Option<(f64, Vec3)> {
    let near = surface(runner, t, pocket, super::RIM)?;
    Some((near.gap, (pocket - near.axis_point).normalized()))
}

fn surface(runner: &Approach, t: f64, ball: Vec3, radius: f64) -> Option<Nearest> {
    bones(&runner.pose(t)?, runner.body.height())
        .into_iter()
        .enumerate()
        .map(|(index, bone)| {
            let axis = bone.1 - bone.0;
            let fraction = ((ball - bone.0).dot(axis) / axis.norm_sq()).clamp(0., 1.);
            let axis_point = bone.0.lerp(bone.1, fraction);
            Nearest {
                gap: (ball - axis_point).norm() - (radius + bone.2),
                index,
                fraction,
                axis_point,
                part: bone.3,
            }
        })
        .min_by(|a, b| a.gap.total_cmp(&b.gap))
}

/// The caller sets the last unimpeded instant of flight. Refinement uses
/// the flight interpolant and the runner's actual stride, including a check.
pub(super) fn intersect(runner: &Approach, flight: &Trajectory, until: f64) -> Option<Block> {
    sweep(runner, flight, flight.first().t, until)
}

/// A ball glanced off a shoulder can meet the adjacent chest a few
/// milliseconds later. Continue the sweep for the same close encounter.
/// Bound a series of diminishing rebounds near a seam [E].
pub(super) fn rebound(runner: &Approach, flight: &Trajectory) -> Option<Block> {
    // Leave the previous contact surface before searching again.
    sweep(runner, flight, flight.first().t + 1e-6, flight.last().t)
}

fn sweep(runner: &Approach, flight: &Trajectory, mut t: f64, until: f64) -> Option<Block> {
    let end = until.min(flight.last().t);
    let mut previous = t;
    while t <= end {
        let (p, v) = flight.at(t);
        // Skip the bulk of the throw without solving the skeleton. Even a
        // leaning runner has less than a body's reach from his foot lanes.
        let outside = p.dot(ACROSS).abs() - (1.0 + runner.body.height());
        let gap = if outside > 0.0 {
            outside
        } else {
            nearest(runner, t, p)?.gap
        };
        if gap <= 0.0 {
            let at = first_true(previous, t, |s| {
                nearest(runner, s, flight.at(s).0).is_some_and(|n| n.gap <= 0.)
            });
            let (ball, incoming) = flight.at(at);
            let hit = nearest(runner, at, ball)?;
            let n = (ball - hit.axis_point).normalized();
            // Track the same material point on the limb. Reprojecting the
            // earlier ball could mistake the ball's travel for limb motion.
            let old = bones(&runner.pose(at - VELOCITY_DT)?, runner.body.height())[hit.index];
            let surface = (hit.axis_point - old.0.lerp(old.1, hit.fraction)) / VELOCITY_DT;
            let closing = (surface - incoming).dot(n).max(0.);
            return Some(Block {
                at,
                part: hit.part,
                velocity: incoming + n * ((1. + BODY_E_N) * closing),
            });
        }
        if t == end {
            break;
        }
        previous = t;
        // Allow 60 m/s for moving joints in addition to the throw speed.
        let dt = (gap / (v.norm() + 60.)).clamp(1e-6, 0.05);
        t = (t + dt).min(end);
    }
    None
}

#[cfg(test)]
mod tests;
