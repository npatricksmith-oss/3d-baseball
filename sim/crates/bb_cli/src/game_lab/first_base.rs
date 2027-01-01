//! Write one row per physical attempt. Only the flight before first
//! contact is eligible for classifying the throw. Results are measured
//! separately so a miss, recovery or a late throw stays in the count.
use bb_game::game::Game;
use bb_game::live::first_base_trace::{Attempt, capture};
use bb_game::play::base_pos;
use bb_math::Vec3;
use std::fmt::Write;

pub(super) const HEADER: &str = "seed,play,pos,kind,z,wide,impact,control,on_at_control,out,impact_s,control_s,runner_s,held_touch_s,tag_s\n";
const FT: f64 = 0.3048;
const NEAR: f64 = 8. * FT;

// Approximate the Baseball Savant zones. For a ball in the dirt before
// the perimeter, use the distance to its first bounce, in metres.
fn zone(a: &Attempt, end: f64) -> (&'static str, f64, f64) {
    let bag = base_pos(1);
    let from = a.ball.r;
    let axis = (bag - from).reject(Vec3::Z);
    let distance = |t| (a.path.at(t).0 - bag).reject(Vec3::Z).norm();
    let mut when = end.min(a.path.last().t);
    let mut near = false;
    for w in a.path.knots.windows(2) {
        if w[0].t >= when {
            break;
        }
        let mut hi = w[1].t.min(when);
        if distance(hi) <= NEAR {
            let mut lo = w[0].t;
            for _ in 0..24 {
                let mid = (lo + hi) * 0.5;
                if distance(mid) <= NEAR {
                    hi = mid;
                } else {
                    lo = mid;
                }
            }
            when = hi;
            near = true;
            break;
        }
    }
    let p = a.path.at(when).0;
    let delta = p - from;
    let wide = delta.dot(axis.cross(Vec3::Z)) * axis.norm() / delta.dot(axis).max(1e-9);
    let short = !near
        && when == a.path.last().t
        && a.path.stop == Some(0)
        && (bag - p).dot(axis) > 0.
        && wide.abs() <= NEAR;
    let kind = if short {
        if distance(when) > 15. * FT {
            "Bounce"
        } else {
            "Scoop"
        }
    } else if !near {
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
        let (kind, z, wide) = zone(a, end);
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
