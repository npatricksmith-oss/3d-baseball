//! Read-only queries for recorded races. Match the live sweep, including
//! the shortest turn of each cleat, without solving a second pose.
use super::{Frame, Track};
use crate::body::{
    Pose, Side,
    locomotion::{Foot, Stance},
};
use crate::live::first_base_contact::{self as contact, Kind};
use bb_math::{Vec3, m};
use bb_physics::{
    BallState, Knot,
    flight::hermite,
    ground::{BallPath, Segment},
};

impl Track {
    // Cut the incoming trajectory at contact. Preserve both velocities at
    // an impulse, including the ground and wall contacts after a miss.
    pub(in crate::live) fn record_impact(&mut self, h: contact::Hit) {
        self.flight
            .truncate(self.flight.partition_point(|k| k.t < h.t));
        self.flight.push(Knot {
            t: h.t,
            s: BallState {
                r: h.point,
                v: h.incoming,
                w: h.spin,
            },
        });
    }

    // An unsuccessful pickup or a second deflection can replace an
    // already loose path. Discard the unused prediction at that instant.
    pub(in crate::live) fn record_loose(&mut self, path: &BallPath) {
        if self.flight.last().is_some_and(|k| k.t > path.t_start()) {
            self.flight = self.through(path.t_start());
        }
        for segment in &path.segments {
            match segment {
                Segment::Flight { tr, .. } => self.flight.extend_from_slice(&tr.knots),
                // Rolls have no flight knots. Preserve the start and
                // end of each roll and sample the drag curve at 60 Hz.
                Segment::Roll {
                    t0, t_stop, r0, v0, ..
                } => {
                    let mut t = *t0;
                    loop {
                        let (r, v) = if t == *t0 { (*r0, *v0) } else { path.at(t) };
                        self.flight.push(Knot {
                            t,
                            s: BallState {
                                r,
                                v,
                                w: Vec3::ZERO,
                            },
                        });
                        if t >= *t_stop {
                            break;
                        }
                        t = (t + 1. / 60.).min(*t_stop);
                    }
                }
            }
        }
    }

    /// Only expose the portion actually flown. At a pickup the contact
    /// point and the next in-pocket tick are distinct observations.
    pub fn flown(&self) -> Vec<Knot> {
        let Some(last) = self.last else { return vec![] };
        let end = self
            .race
            .and_then(|r| r.recovery)
            .map_or(last.t, |(t, _)| t.min(last.t));
        self.through(end)
    }

    fn through(&self, end: f64) -> Vec<Knot> {
        let count = self.flight.partition_point(|k| k.t <= end);
        let mut knots = self.flight[..count].to_vec();
        if let Some(a) = knots.last()
            && a.t < end
            && let Some(b) = self.flight.get(count)
        {
            let (r, v) = hermite(a, b, end);
            knots.push(Knot {
                t: end,
                s: BallState {
                    r,
                    v,
                    w: a.s.w.lerp(b.s.w, (end - a.t) / (b.t - a.t)),
                },
            });
        }
        knots
    }

    /// Sample the collision surfaces on the pitch clock. No rounding of
    /// the event to a tick. A missing pose stays missing.
    pub fn sample(&self, t: f64) -> Option<Frame> {
        let i = self.frames.partition_point(|f| f.t <= t);
        let a = *self.frames.get(i.checked_sub(1)?)?;
        if a.t == t {
            return Some(a);
        }
        let b = *self.frames.get(i)?;
        let u = (t - a.t) / (b.t - a.t);
        let mix = |x: Vec3, y| x.lerp(y, u);
        let foot = |x: Foot, y: Foot| {
            let angle = m::atan2(x.forward.cross(y.forward).z, x.forward.dot(y.forward));
            Foot {
                sole: mix(x.sole, y.sole),
                forward: x.forward.rotate(Vec3::Z, angle * u),
                load: x.load + (y.load - x.load) * u,
                planted: x.planted && y.planted,
            }
        };
        let stance = |x: Stance, y: Stance| Stance {
            left: foot(x.left, y.left),
            right: foot(x.right, y.right),
            pelvis: mix(x.pelvis, y.pelvis),
            forward: mix(x.forward, y.forward).normalized(),
        };
        let side = |x: Side, y: Side| Side {
            sole: mix(x.sole, y.sole),
            ankle: mix(x.ankle, y.ankle),
            knee: mix(x.knee, y.knee),
            hip: mix(x.hip, y.hip),
            shoulder: mix(x.shoulder, y.shoulder),
            elbow: mix(x.elbow, y.elbow),
            wrist: mix(x.wrist, y.wrist),
        };
        let pose = |x: Pose, y: Pose| Pose {
            throwing: side(x.throwing, y.throwing),
            receiving: side(x.receiving, y.receiving),
            neck: mix(x.neck, y.neck),
            head: mix(x.head, y.head),
            pocket: mix(x.pocket, y.pocket),
        };
        let mut f = Frame {
            t,
            receiver: stance(a.receiver, b.receiver),
            runner: stance(a.runner, b.runner),
            receiver_pose: a
                .receiver_pose
                .zip(b.receiver_pose)
                .map(|(x, y)| pose(x, y)),
            runner_pose: pose(a.runner_pose, b.runner_pose),
            // Leave the interpolant unnormalized until display. Splitting
            // the chord at an event must not change its rotation.
            glove_normal: a.glove_normal.zip(b.glove_normal).map(|(x, y)| mix(x, y)),
            glove_fingers: a
                .glove_fingers
                .zip(b.glove_fingers)
                .map(|(x, y)| mix(x, y)),
            receiver_root: mix(a.receiver_root, b.receiver_root),
            runner_root: mix(a.runner_root, b.runner_root),
            receiver_velocity: mix(a.receiver_velocity, b.receiver_velocity),
            runner_velocity: mix(a.runner_velocity, b.runner_velocity),
            look: None,
            steering: b.steering,
            ball: mix(a.ball, b.ball),
            ..a
        };
        let race = self.race?;
        if let Some(hit) = race.hit
            && hit.kind == Kind::Pocket
            && hit.t <= t
            && (a.in_pocket || hit.t >= a.t)
            && !a.held
        {
            f.in_pocket = true;
            f.airborne_throw = None;
            f.held = race.control.is_some_and(|at| at <= t);
        }
        if f.in_pocket
            && let Some(p) = f.receiver_pose
        {
            // When the pocket is closing, the offset from the moving
            // centre decays linearly from the actual point of entry.
            let offset = if let Some(h) = race.hit
                && h.kind == Kind::Pocket
                && !f.held
            {
                let entry = self.frames.partition_point(|v| v.t < h.t);
                let at = contact::glove_at(
                    self.frames.get(entry.saturating_sub(1))?,
                    self.frames.get(entry)?,
                    h.t,
                );
                (h.point - self.origin - at) * (1. - (t - h.t) / contact::CLOSE_S).max(0.)
            } else {
                Vec3::ZERO
            };
            f.ball = p.pocket + offset;
        } else if race.recovery.is_none_or(|(at, _)| t <= at) {
            let j = self.flight.partition_point(|k| k.t <= t);
            if j > 0
                && let Some(k) = self.flight.get(j)
            {
                f.ball = hermite(&self.flight[j - 1], k, t).0 - self.origin;
            }
        }
        if let Some(h) = race.hit
            && h.t == t
        {
            f.ball = h.point - self.origin;
        }
        Some(f)
    }
}
