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
    // The hand's hold on the glove, with every part of its leather.
    let glove = f
        .receiver_pose
        .zip(f.glove_normal)
        .zip(f.glove_fingers)
        .zip(track.receiver.glove)
        .and_then(|(((pose, n), u), kind)| {
            let side = track.receiver.throws.arm_side();
            Some((g::GloveFrame::new(pose.pocket, n, u, side)?, kind))
        });
    let measurements = f.receiver_pose.zip(f.glove_normal).map(|(pose, n)| {
        let offset = f.ball - pose.pocket;
        // Gap from the closed leather to the runner, and from the
        // leather as it is now to the dirt. Zero on contact.
        let tag = glove.map(|(frame, kind)| {
            frame
                .leather(kind, true)
                .into_iter()
                .map(|(p, r)| body_gap(&f.runner_pose, f.runner, track.runner.height, p, r))
                .fold(f64::INFINITY, f64::min)
        });
        let dirt = glove.map(|(frame, kind)| frame.clearance(kind, f.in_pocket));
        json!({
            "depth":offset.dot(n.normalized()),"offset":offset.norm(),
            "tag":tag,"dirt":dirt,
            "receiver":body_gap(&pose,f.receiver,track.receiver.height,f.ball,track.ball_radius),
            "runner":body_gap(&f.runner_pose,f.runner,track.runner.height,f.ball,track.ball_radius)
        })
    });
    json!({"t":f.t,"tick":tick,"ball":f.ball.to_array(),"held":f.held,"inPocket":f.in_pocket,
        "receiver":f.receiver_pose.map(|p|player(track.receiver,f.receiver,p)),
        "runner":player(track.runner,f.runner,f.runner_pose),
        "pocket":f.receiver_pose.map(|p|p.pocket.to_array()),"normal":f.glove_normal.map(|v|v.to_array()),
        "fingers":glove.map(|(frame,_)|frame.fingers.to_array()),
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
        "throws":format!("{:?}",p.throws),"mass":p.mass,"glove":p.glove.map(|k|k.name()),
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
