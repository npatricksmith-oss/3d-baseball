//! Optional evidence alongside an ordinary replay play. All positions use
//! the field axes relative to first. Keep f64 seconds on the pitch clock.
use bb_game::{
    body::{
        Pose, geometry as g,
        locomotion::{Foot, Stance},
    },
    game::PitchStep,
    live::{
        first_base_contact::{Kind, body_gap, surfaces},
        first_base_motion::{Frame, Profile, Track},
        first_base_touch::intervals,
    },
};
use serde_json::{Value, json};

#[path = "../first_base/geometry.rs"]
mod geometry;

fn player(p: Profile, stance: Stance, pose: Pose) -> Value {
    let length = g::SOLE_MM * p.height / g::STATURE_MM;
    let foot = |f: Foot| {
        json!({"sole":f.sole.to_array(),"forward":f.forward.to_array(),
        "gap":g::bag_gap(f.sole,f.forward,length),"load":f.load,"planted":f.planted})
    };
    // Joint order shared with the drill inspector. The first side is
    // always the player's throwing side, including left-handed runners.
    let (a, b) = (pose.throwing, pose.receiving);
    let joints = [
        a.ankle, a.knee, a.hip, b.ankle, b.knee, b.hip, a.shoulder, a.elbow, a.wrist, b.shoulder,
        b.elbow, b.wrist, pose.neck, pose.head,
    ]
    .map(|v| v.to_array());
    json!({"joints":joints,"left":foot(stance.left),"right":foot(stance.right),
        "com":pose.center_of_mass().to_array()})
}

fn sample(track: &Track, f: Frame, tick: bool) -> Value {
    let measurements = f.receiver_pose.zip(f.glove_normal).map(|(pose, n)| {
        let offset = f.ball - pose.pocket;
        json!({
            "depth":offset.dot(n.normalized()),"offset":offset.norm(),
            "tag":body_gap(&f.runner_pose,f.runner,track.runner.height,pose.pocket,g::RIM),
            "receiver":body_gap(&pose,f.receiver,track.receiver.height,f.ball,track.ball_radius),
            "runner":body_gap(&f.runner_pose,f.runner,track.runner.height,f.ball,track.ball_radius)
        })
    });
    json!({"t":f.t,"tick":tick,"ball":f.ball.to_array(),"held":f.held,"inPocket":f.in_pocket,
        "receiver":f.receiver_pose.map(|p|player(track.receiver,f.receiver,p)),
        "runner":player(track.runner,f.runner,f.runner_pose),
        "pocket":f.receiver_pose.map(|p|p.pocket.to_array()),"normal":f.glove_normal.map(|v|v.to_array()),
        "measure":measurements})
}

// Keep closed intervals even when a whole touch fits between two ticks.
// A span clipped at the end of the recording does not imply a lift.
fn spans(track: &Track, p: Profile, receiver: bool) -> Vec<(f64, f64)> {
    let mut result: Vec<(f64, f64)> = vec![];
    for pair in track.frames.windows(2) {
        for (lo, hi) in intervals(&pair[0], &pair[1], p, receiver) {
            if let Some(last) = result.last_mut()
                && lo <= last.1
            {
                last.1 = hi
            } else {
                result.push((lo, hi))
            }
        }
    }
    result
}

pub fn recording(step: &PitchStep) -> Option<Value> {
    let track = step.first_base_motion.as_deref()?;
    let race = track.race?;
    let &(release, thrower) = step.viz.released.get(race.ordinal - 1)?;
    let last = track.frames.last()?.t;
    let next = step.viz.released.get(race.ordinal).map(|x| x.0);
    let mut events = vec![(release, "Throw released")];
    if let Some(h) = race.hit {
        events.push((
            h.t,
            match h.kind {
                Kind::Pocket => "Pocket entry",
                Kind::Rim => "Rim strike",
                Kind::Receiver => "Ball hits first baseman",
                Kind::Runner => "Ball hits runner",
            },
        ));
    }
    for (t, label) in [
        (race.hop, "Ball bounces"),
        (race.control, "Control"),
        (race.receiver_touch, "Held touch"),
        (race.runner_touch, "Runner touches first"),
        (race.tag, "Held tag"),
        (race.missed, "Throw passes untouched"),
        (race.recovery.map(|r| r.0), "Pickup · approximate transfer"),
        (next, "Next throw · ordinary play"),
    ] {
        if let Some(t) = t {
            events.push((t, label))
        }
    }
    for (p, receiver, down, up) in [
        (track.receiver, true, "1B shoe on", "1B shoe off"),
        (track.runner, false, "Runner shoe on", "Runner shoe off"),
    ] {
        for (lo, hi) in spans(track, p, receiver) {
            events.push((lo, down));
            if hi < last {
                events.push((hi, up))
            }
        }
    }
    events.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut times: Vec<_> = track.frames.iter().map(|f| f.t).collect();
    for (t, _) in &events {
        times.extend([t - 0.001, *t, t + 0.001]);
    }
    times.sort_by(f64::total_cmp);
    times.dedup();
    let frames = times
        .into_iter()
        .filter_map(|t| {
            let f = track.sample(t)?;
            let tick = track.frames.binary_search_by(|a| a.t.total_cmp(&t)).is_ok();
            Some(sample(track, f, tick))
        })
        .collect::<Vec<_>>();
    let flight = track
        .flown()
        .iter()
        .map(|k| {
            (
                k.t,
                (k.s.r - track.origin).to_array(),
                k.s.v.to_array(),
                k.s.w.to_array(),
            )
        })
        .collect::<Vec<_>>();
    let profile = |p: Profile| {
        json!({"id":p.id,"playerId":p.player_id,"height":p.height,"armScale":p.arm_scale,
        "throws":format!("{:?}",p.throws),"mass":p.mass,
        "capsules":surfaces(&track.frames[0].runner_pose,p.height)})
    };
    let hit = race.hit.map(|h| {
        json!({"t":h.t,"kind":format!("{:?}",h.kind),"point":(h.point-track.origin).to_array(),
        "incoming":h.incoming.to_array(),"velocity":h.velocity.to_array(),"spin":h.spin.to_array()})
    });
    // Keep the official result separate. A later out or award cannot
    // settle the initial race retrospectively.
    let out = step.calls.iter().any(|c| {
        c.runner == step.batter
            && c.base == 1
            && [race.receiver_touch, race.tag].contains(&Some(c.t_out))
    });
    let call = if out {
        Some("Out at first")
    } else {
        race.runner_touch.map(|_| "Safe at first")
    };
    Some(
        json!({"version":1,"geometry":geometry::spec(track.ball_radius),"origin":track.origin.to_array(),
        "receiver":profile(track.receiver),"runner":profile(track.runner),"thrower":thrower,"pitch":step.play,
        "release":release,"nextRelease":next,"hit":hit,"hop":race.hop,"control":race.control,
        "receiverTouch":race.receiver_touch,"runnerTouch":race.runner_touch,"tag":race.tag,"missed":race.missed,
        "recovery":race.recovery,"call":call,"flight":flight,"events":events,"frames":frames}),
    )
}

/// When the viewer stops showing a man's measured body, given what was
/// measured for him and when any fielder next had the ball.
///
/// - A catch by his own glove: at control. The viewer's own player has the
///   ball from then.
/// - A ball off his rim or past his glove: 0.75 s on, to show the ball go,
///   but never past the next time a fielder has the ball.
/// - A chase the ordinary model took back, or one that ended with nothing
///   measured: when it was taken back, or at his last tick.
pub fn measured_until(e: &bb_game::live::outfield_fly::Evidence, secured: &[(f64, u16)]) -> f64 {
    let Some((_, last)) = e.engaged else {
        return f64::NEG_INFINITY;
    };
    if let Some(control) = e.control {
        return control;
    }
    let seen = [e.hit.map(|h| h.t), e.missed.map(|x| x.0)]
        .into_iter()
        .flatten()
        .fold(f64::NEG_INFINITY, f64::max);
    if seen.is_finite() {
        let held = secured
            .iter()
            .map(|s| s.0)
            .filter(|&t| t > seen)
            .fold(f64::INFINITY, f64::min);
        return (seen + 0.75).min(held);
    }
    e.handed_back.map_or(last, |(t, _)| t.min(last))
}

/// The outfielders who chased an open fly with their own bodies (#857).
/// Each man's frames cover his own chase, from just before his body took
/// it to [`measured_until`]. Outside that the viewer has only his ordinary
/// path. Every live tick in that span is present: one with no solved pose
/// is marked `missing`, and the viewer draws nothing measured across it.
pub fn outfield(step: &PitchStep) -> Option<Value> {
    use bb_game::live::outfield_fly::{Frame as Tick, ManTrack};
    let track = step.outfield_fly.as_deref()?;
    let man = |m: &ManTrack| -> Option<Value> {
        let e = m.evidence;
        let (from, last) = e.engaged?;
        let until = measured_until(&e, &step.viz.secured);
        let length = g::SOLE_MM * m.height / g::STATURE_MM;
        let foot = |f: Foot| {
            json!({"sole":f.sole.to_array(),"forward":f.forward.to_array(),
            "gap":g::bag_gap(f.sole,f.forward,length),"load":f.load,"planted":f.planted})
        };
        let tick = |f: &Tick| -> Value {
            let Some(pose) = f.pose else {
                return json!({"t":f.t,"missing":true,"ball":f.ball.to_array(),
                    "inPocket":f.in_pocket,"engaged":f.engaged,"sees":f.sees});
            };
            let (a, b) = (pose.throwing, pose.receiving);
            let joints = [
                a.ankle, a.knee, a.hip, b.ankle, b.knee, b.hip, a.shoulder, a.elbow, a.wrist,
                b.shoulder, b.elbow, b.wrist, pose.neck, pose.head,
            ]
            .map(|v| v.to_array());
            // The glove has a measured face only while it goes to the ball.
            let glove = f.glove_normal.map(|n| {
                let offset = f.ball - pose.pocket;
                json!({"pocket":pose.pocket.to_array(),"normal":n.to_array(),
                    "offset":offset.norm(),"depth":offset.dot(n.normalized())})
            });
            json!({"t":f.t,"joints":joints,"left":foot(f.stance.left),"right":foot(f.stance.right),
            "root":f.root.to_array(),"velocity":f.velocity.to_array(),"ball":f.ball.to_array(),
            "inPocket":f.in_pocket,"engaged":f.engaged,"sees":f.sees,"glove":glove})
        };
        // Through the first tick at or after the end, so that the viewer can
        // show the very instant of control between two ticks.
        let mut past = false;
        let kept: Vec<&Tick> = m
            .frames
            .iter()
            .filter(|f| f.t >= from - 0.25)
            .take_while(|f| !std::mem::replace(&mut past, f.t >= until))
            .collect();
        let frames: Vec<Value> = kept.iter().map(|f| tick(f)).collect();
        let first = m.frames.iter().find_map(|f| f.pose)?;
        let mut events = vec![(from, "His body takes the chase".to_string())];
        if let Some((t, way)) = e.bend_seen {
            let way = if way < 0. {
                "in front of him"
            } else {
                "behind him"
            };
            events.push((t, format!("He sees the ball will come down {way}")));
        }
        if let Some(t) = e.reach_from {
            events.push((t, "Glove goes up".into()));
        }
        if let Some(h) = e.hit {
            let label = match h.kind {
                Kind::Pocket => "Pocket entry",
                Kind::Rim => "Rim strike",
                Kind::Receiver | Kind::Runner => "Ball hits him",
            };
            events.push((h.t, label.into()));
        }
        if let Some(t) = e.control {
            events.push((t, "Control".into()));
        }
        if let Some((t, gap)) = e.missed {
            events.push((
                t,
                format!("Ball passes {:.0} cm from the pocket", gap * 100.),
            ));
        }
        if let Some((t, why)) = e.handed_back {
            events.push((t, format!("Ordinary model takes over · {why:?}")));
        }
        // The sun in his eyes, and ticks with no measured pose: each start.
        let mut before: Option<&&Tick> = None;
        for f in &kept {
            if f.engaged && !f.sees && before.is_none_or(|b| b.sees) {
                events.push((f.t, "The sun hides the ball from him".into()));
            }
            if f.engaged && f.sees && before.is_some_and(|b| !b.sees) {
                events.push((f.t, "He sees the ball again".into()));
            }
            if f.pose.is_none() && before.is_none_or(|b| b.pose.is_some()) {
                events.push((f.t, "No measured pose".into()));
            }
            before = Some(f);
        }
        events.sort_by(|a, b| a.0.total_cmp(&b.0));
        let hit = e.hit.map(|h| {
            json!({"t":h.t,"kind":format!("{:?}",h.kind),"point":(h.point-track.origin).to_array(),
            "incoming":h.incoming.to_array(),"velocity":h.velocity.to_array()})
        });
        Some(
            json!({"id":m.id,"height":m.height,"armScale":1.0,"throws":format!("{:?}",m.throws),
            "capsules":surfaces(&first,m.height),"engaged":[from,last],"until":until,"bendSeen":e.bend_seen,
            "reachFrom":e.reach_from,"hit":hit,"control":e.control,"missed":e.missed,
            "handedBack":e.handed_back.map(|(t,why)|(t,format!("{why:?}"))),
            "missingPoses":m.missing_poses,"events":events,"frames":frames}),
        )
    };
    let men: Vec<Value> = track.men.iter().filter_map(man).collect();
    // The live tick: Rust records one frame a tick, so the closest two
    // frames are one tick apart. The viewer joins no frames farther apart.
    let tick_s = track
        .men
        .iter()
        .flat_map(|m| m.frames.windows(2))
        .map(|w| w[1].t - w[0].t)
        .fold(f64::INFINITY, f64::min);
    (!men.is_empty()).then(|| {
        json!({"version":1,"geometry":geometry::spec(track.ball_radius),"tick":tick_s,
            "origin":track.origin.to_array(),"pitch":step.play,"men":men})
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use bb_game::game::Game;

    /// The measured figure of an outfielder is in the recording only while
    /// Rust measured him. It ends at his own glove's control, and it is gone
    /// before the ordinary model gives him the ball in any other way. Every
    /// tick in between is there, a tick with no pose as a marked gap.
    #[test]
    fn a_measured_outfielder_ends_when_the_ordinary_player_has_the_ball() {
        let (mut own, mut ordinary, mut passed) = (0, 0, 0);
        for seed in 0..6 {
            let mut game = Game::new(seed, true).with_physical_outfield();
            game.st.options.innings = 3;
            while let Some(step) = game.step_pitch() {
                let Some(doc) = outfield(&step) else { continue };
                let tick = doc["tick"].as_f64().unwrap();
                let track = step.outfield_fly.as_deref().unwrap();
                for man in doc["men"].as_array().unwrap() {
                    let id = man["id"].as_u64().unwrap() as u16;
                    let e = track.men.iter().find(|m| m.id == id).unwrap().evidence;
                    let frames = man["frames"].as_array().unwrap();
                    let times: Vec<f64> = frames.iter().map(|f| f["t"].as_f64().unwrap()).collect();
                    assert!(!times.is_empty());
                    // One frame a tick, none left out.
                    for pair in times.windows(2) {
                        assert!((pair[1] - pair[0] - tick).abs() < 1e-9);
                    }
                    for frame in frames {
                        let gap = frame.get("missing").is_some();
                        assert_eq!(gap, frame.get("joints").is_none());
                    }
                    let until = man["until"].as_f64().unwrap();
                    let end = *times.last().unwrap();
                    assert!(end < until + tick, "a measured frame a tick past its end");
                    // His own glove's catch: shown to the instant of control.
                    if let Some(control) = e.control {
                        own += 1;
                        assert_eq!(until, control);
                        assert!(end >= control);
                    }
                    // The ball in his hands in any other way is the ordinary
                    // player's to show.
                    for &(t, who) in &step.viz.secured {
                        if who == id && e.control.is_none() && t >= times[0] {
                            ordinary += 1;
                            assert!(end < t + tick, "the figure hides him with the ball");
                        }
                    }
                    if e.control.is_none() && (e.hit.is_some() || e.missed.is_some()) {
                        passed += 1;
                    }
                }
            }
        }
        assert!(
            own > 0 && ordinary > 0 && passed > 0,
            "{own} own catches, {ordinary} ordinary possessions, {passed} balls off or past a glove"
        );
    }
}
