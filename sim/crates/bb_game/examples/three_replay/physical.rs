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

/// The outfielders who chased an open fly with their own bodies (#857).
/// Each man's frames cover his own chase, from just before his body took
/// it to just after the ball was caught, deflected or down. Outside that
/// the viewer has only his ordinary path.
pub fn outfield(step: &PitchStep) -> Option<Value> {
    use bb_game::live::outfield_fly::{Frame as Tick, ManTrack};
    let track = step.outfield_fly.as_deref()?;
    let man = |m: &ManTrack| -> Option<Value> {
        let e = m.evidence;
        let (from, last) = e.engaged?;
        let end = [e.control, e.hit.map(|h| h.t), e.missed.map(|x| x.0)]
            .into_iter()
            .flatten()
            .fold(last, f64::max);
        // Once he has control the viewer's own player has the ball in his glove.
        // After a miss or a rim strike the measured body stays to show it.
        let tail = if e.control.is_some() { 0.0 } else { 0.75 };
        let length = g::SOLE_MM * m.height / g::STATURE_MM;
        let foot = |f: Foot| {
            json!({"sole":f.sole.to_array(),"forward":f.forward.to_array(),
            "gap":g::bag_gap(f.sole,f.forward,length),"load":f.load,"planted":f.planted})
        };
        let tick = |f: &Tick| -> Option<Value> {
            let pose = f.pose?;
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
            Some(
                json!({"t":f.t,"joints":joints,"left":foot(f.stance.left),"right":foot(f.stance.right),
                "root":f.root.to_array(),"velocity":f.velocity.to_array(),"ball":f.ball.to_array(),
                "inPocket":f.in_pocket,"engaged":f.engaged,"glove":glove}),
            )
        };
        let frames: Vec<Value> = m
            .frames
            .iter()
            .filter(|f| f.t >= from - 0.25 && f.t <= end + tail)
            .filter_map(tick)
            .collect();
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
        events.sort_by(|a, b| a.0.total_cmp(&b.0));
        let hit = e.hit.map(|h| {
            json!({"t":h.t,"kind":format!("{:?}",h.kind),"point":(h.point-track.origin).to_array(),
            "incoming":h.incoming.to_array(),"velocity":h.velocity.to_array()})
        });
        Some(
            json!({"id":m.id,"height":m.height,"armScale":1.0,"throws":format!("{:?}",m.throws),
            "capsules":surfaces(&first,m.height),"engaged":[from,last],"bendSeen":e.bend_seen,
            "reachFrom":e.reach_from,"hit":hit,"control":e.control,"missed":e.missed,
            "handedBack":e.handed_back.map(|(t,why)|(t,format!("{why:?}"))),
            "missingPoses":m.missing_poses,"events":events,"frames":frames}),
        )
    };
    let men: Vec<Value> = track.men.iter().filter_map(man).collect();
    (!men.is_empty()).then(|| {
        json!({"version":1,"geometry":geometry::spec(track.ball_radius),
            "origin":track.origin.to_array(),"pitch":step.play,"men":men})
    })
}
