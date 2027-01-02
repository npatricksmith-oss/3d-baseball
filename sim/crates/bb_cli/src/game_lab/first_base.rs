//! Write one row per physical attempt. Only the flight before first
//! contact is eligible for classifying the throw. Results are measured
//! separately so a miss, recovery or a late throw stays in the count.
use bb_game::game::Game;
use bb_game::live::first_base_trace::capture;
use bb_game::play::base_pos;
use bb_math::Vec3;
use bb_physics::flight::{Trajectory, hermite};
use std::fmt::Write;

pub(super) const HEADER: &str = "seed,play,pos,kind,z,wide,impact,control,on_at_control,out,impact_s,control_s,runner_s,held_touch_s,tag_s\n";
const FT: f64 = 0.3048;
const NEAR: f64 = 8. * FT;

// The first inward crossing can be followed by an exit in the same
// flight step. On a short throw segment the radial velocity changes
// sign at closest approach. Locate it on the actual Hermite flight,
// clipping the search at impact even if the knot is later.
fn entry(path: &Trajectory, bag: Vec3, end: f64) -> Option<f64> {
    let inside = |p: Vec3| (p - bag).reject(Vec3::Z).norm() <= NEAR + 1e-12;
    if inside(path.first().s.r) {
        return Some(path.first().t);
    }
    for w in path.knots.windows(2) {
        let (a, b) = (&w[0], &w[1]);
        if a.t >= end {
            break;
        }
        let mut hi = b.t.min(end);
        let (p, v) = hermite(a, b, hi);
        if !inside(p) {
            let radial = |p: Vec3, v: Vec3| (p - bag).reject(Vec3::Z).dot(v);
            if radial(a.s.r, a.s.v) >= 0. || radial(p, v) <= 0. {
                continue;
            }
            let mut lo = a.t;
            for _ in 0..32 {
                let mid = (lo + hi) * 0.5;
                let (p, v) = hermite(a, b, mid);
                if radial(p, v) >= 0. {
                    hi = mid;
                } else {
                    lo = mid;
                }
            }
            if !inside(hermite(a, b, hi).0) {
                continue;
            }
        }
        let mut lo = a.t;
        for _ in 0..32 {
            let mid = (lo + hi) * 0.5;
            if inside(hermite(a, b, mid).0) {
                hi = mid;
            } else {
                lo = mid;
            }
        }
        return Some(hi);
    }
    None
}

// Approximate the Baseball Savant zones. For a ball in the dirt before
// the perimeter, use the distance to its first bounce, in metres.
fn zone(path: &Trajectory, bag: Vec3, end: f64) -> (&'static str, f64, f64) {
    let from = path.first().s.r;
    let axis = (bag - from).reject(Vec3::Z);
    let end = end.min(path.last().t);
    let near = entry(path, bag, end);
    let when = near.unwrap_or(end);
    let p = path.at(when).0;
    let delta = p - from;
    let wide = delta.dot(axis.cross(Vec3::Z)) * axis.norm() / delta.dot(axis).max(1e-9);
    let short = near.is_none()
        && when == path.last().t
        && path.stop == Some(0)
        && (bag - p).dot(axis) > 0.
        && wide.abs() <= NEAR;
    let kind = if short {
        if (p - bag).reject(Vec3::Z).norm() > 15. * FT {
            "Bounce"
        } else {
            "Scoop"
        }
    } else if near.is_none() {
        "Beyond"
    } else if p.z > 7. * FT {
        "High"
    } else if p.z < FT {
        "Low"
    } else if wide.abs() > 5. * FT {
        "Wide"
    } else {
        "On Target"
    };
    (kind, p.z, wide)
}

pub(super) fn play(game: &mut Game) -> String {
    let mut rows = String::new();
    loop {
        let (step, throws) = capture(|| game.step_pitch());
        let Some(step) = step else { break };
        let Some(track) = step.first_base_motion.as_ref() else {
            continue;
        };
        let Some(race) = track.race else { continue };
        let a = throws
            .iter()
            .find(|a| a.ordinal == race.ordinal)
            .expect("missing first throw");
        let end = race
            .hit
            .map_or_else(|| race.missed.unwrap_or(a.path.last().t), |h| h.t);
        let (kind, z, wide) = zone(&a.path, base_pos(1), end);
        let out = step
            .calls
            .iter()
            .any(|c| c.base == 1 && c.runner == a.batter && c.t_out >= a.t);
        let impact = race
            .hit
            .map_or_else(|| "Miss".to_owned(), |h| format!("{:?}", h.kind));
        let on = race.control.is_some() && race.receiver_touch == race.control;
        // Preserve the game's pitch clock. An out can end the race
        // before the runner touches first. Leave absent times blank.
        let time = |t: Option<f64>| t.map(|v| v.to_string()).unwrap_or_default();
        writeln!(
            rows,
            "{},{},{},{kind},{z:.4},{wide:.4},{impact},{},{},{},{},{},{},{},{}",
            a.seed,
            a.play,
            a.thrower & 127,
            race.control.is_some() as u8,
            on as u8,
            out as u8,
            time(race.hit.map(|h| h.t)),
            time(race.control),
            time(race.runner_touch),
            time(race.receiver_touch),
            time(race.tag)
        )
        .unwrap();
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use bb_physics::flight::{BallState, Knot};

    #[test]
    fn grazing_throws_use_first_entry_even_between_samples() {
        for bag in [base_pos(1), base_pos(3)] {
            for (offset, kind) in [(2.436, "Wide"), (NEAR, "Wide"), (NEAR + 1e-6, "Beyond")] {
                let knot = |x: f64| Knot {
                    t: (x + 15.) / 30.,
                    s: BallState {
                        r: bag + Vec3::new(x, offset, 1.2),
                        v: Vec3::X * 30.,
                        w: Vec3::ZERO,
                    },
                };
                let mut path = Trajectory::single(0., knot(-15.).s);
                path.knots.extend([knot(-0.15), knot(0.15)]);
                let end = path.last().t;
                assert_eq!(zone(&path, bag, end).0, kind);
                assert_eq!(zone(&path, bag, knot(-0.14).t).0, "Beyond");
                let t = entry(&path, bag, end);
                if offset <= NEAR {
                    let x = -(NEAR * NEAR - offset * offset).sqrt();
                    assert!((t.unwrap() - knot(x).t).abs() < 1e-7);
                } else {
                    assert!(t.is_none());
                }
                path.knots.insert(2, knot(0.));
                assert_eq!(zone(&path, bag, end).0, kind);
            }
        }
    }
}
