//! How far a dive gets the glove of a man who may be running (agent-models §5.3;
//! docs/calibration/2026-12-22-dive-on-the-run.md, 2026-12-25-infield-reach.md).
//!
//! From a set stance the push of a dive carries his body `DIVE` in `DIVE_LUNGE_S`, any way he
//! likes. A man running that way already goes faster than the push would send him, so laying out
//! ahead of him adds nothing to his run but his arm: head-first sliders' hands are 0.96 m ahead
//! of their centre of mass, which goes slower than when they run through (7.63 against 8.42 m/s;
//! Ficklin, Dapena & Brunfeldt 2016, J Sport Health Sci 5:361, Table 1). To the side he can
//! still push off.
use super::*;

/// How fast the push of a dive from a stand carries the body, m/s.
const PUSH_MPS: f64 = DIVE / DIVE_LUNGE_S;
/// How fast a running man's push carries him across his run, m/s [E, sourced], at
/// [`SIDE_PUSH_RUN_MPS`]: eight international rugby players side-stepping in reaction to a
/// defender left the ground at 2.13 ± 0.47 m/s sideways, having come in at 5.25 ± 0.52 m/s
/// (Wheeler & Sayers 2010, J Sports Sci Med 9:445, Table 2). A side-step, not a dive.
const SIDE_PUSH_MPS: f64 = 2.13;
const SIDE_PUSH_RUN_MPS: f64 = 5.25;

/// Where a dive begun `lunge_s` ago has his body, against where running on would have it, m on
/// the ground: as near `to` (the ball from his body) as the push allows a man running at `vel`.
fn layout(to: Vec3, vel: Vec3, lunge_s: f64) -> Vec3 {
    let s = lunge_s.clamp(0.0, DIVE_LUNGE_S);
    let to = Vec3::new(to.x, to.y, 0.0);
    let v = m::hypot(vel.x, vel.y);
    let side = PUSH_MPS + (SIDE_PUSH_MPS - PUSH_MPS) * (v / SIDE_PUSH_RUN_MPS).min(1.0);
    let most = side * s;
    let e = to * (most / to.norm().max(1e-9)).min(1.0);
    if v < 1e-6 {
        return e;
    }
    let u = Vec3::new(vel.x / v, vel.y / v, 0.0);
    let ahead = ((PUSH_MPS - v) * s).clamp(0.0, most);
    if e.dot(u) <= ahead {
        return e;
    }
    // As far ahead as the push adds to his run, and the rest of it across.
    let across = to - u * to.dot(u);
    let wide = m::sqrt((most * most - ahead * ahead).max(0.0));
    u * ahead + across * (wide / across.norm().max(1e-9)).min(1.0)
}

/// Whether a dive he has had `lunge_s` for gets his glove to a ball `to` from his body at height
/// `z`. As he goes down his arm's reach along the ground grows from what it is on his feet
/// ([`feet_reach`]) to all of [`REACH`].
pub(super) fn reaches(to: Vec3, z: f64, vel: Vec3, lunge_s: f64) -> bool {
    let left = Vec3::new(to.x, to.y, 0.0) - layout(to, vel, lunge_s);
    let up = feet_reach(z).min(REACH);
    left.norm() <= up + (REACH - up) * (lunge_s / DIVE_LUNGE_S).clamp(0.0, 1.0)
}

/// How far short of a ball at `goal` his glove is, m (≤ 0: he gets there), `t` seconds from now,
/// if he runs at it and takes the last `lunge_s` of that time for a dive or runs all the way,
/// whichever gets him nearer.
pub(super) fn planned_gap(field: &Field, fd: &Fielder, goal: Vec3, t: f64, lunge_s: f64) -> f64 {
    let t = t.max(0.0);
    let s = lunge_s.min(t);
    let running = run_gap(field, fd, goal, t, REACH);
    running.min(run_gap(field, fd, goal, t - s, REACH + PUSH_MPS * s))
}
