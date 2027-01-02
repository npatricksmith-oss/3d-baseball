//! First-base motion and exact contact samples for the offline play inspector.
use bb_game::live::first_base::{POCKET_RADIUS, Play, RIM_RADIUS, Trial};
use bb_math::Vec3;
use serde_json::{Value, json};

fn joints(p: bb_game::body::Pose) -> [[f64; 3]; 14] {
    let (a, b) = (p.throwing, p.receiving);
    [
        a.ankle, a.knee, a.hip, b.ankle, b.knee, b.hip, a.shoulder, a.elbow, a.wrist, b.shoulder,
        b.elbow, b.wrist, p.neck, p.head,
    ]
    .map(Vec3::to_array)
}

/// Reject the whole trace if a pose is unavailable. Dropping a sample
/// could hide the instant a cleat lifts or the ball changes direction.
pub fn trace(label: &str, trial: &Trial, play: &Play) -> Option<Value> {
    let f = play.facts;
    let mut times: Vec<_> = (0..)
        .map(|i| f64::from(i) / 120.0)
        .take_while(|&t| t < play.end())
        .collect();
    times.extend([f.crossing, f.runner_touch, play.end()]);
    let mut moments: Vec<_> = play.footwork_events().chain(play.runner_events()).collect();
    moments.push((play.halfway(), "Ball halfway"));
    if let Some(t) = f.break_time {
        moments.push((t, "Break down the line"));
    }
    if let Some(t) = f.swipe {
        moments.push((t, "Swipe starts"));
    }
    if let Some(t) = f.tag {
        moments.push((t, "Glove touches runner"));
    }
    if f.ball_part.is_some() {
        moments.push((f.crossing, "Ball hits runner"));
        moments.extend(play.rebound_times().map(|t| (t, "Ball deflects again")));
    }
    if let Some(at) = f.runner_contact {
        moments.push((at, "Players touch"));
    }
    if let Some(at) = f.runner_recovery {
        moments.push((at, "Runner recovers"));
    }
    if let Some(at) = f.fielder_recovery {
        moments.push((at, "Fielder recovers"));
    }
    moments.sort_by(|a, b| a.0.total_cmp(&b.0));
    let events: Vec<_> = moments
        .into_iter()
        .map(|(t, label)| {
            times.push(t);
            json!({"t":t, "label":label})
        })
        .collect();
    times.extend(
        [f.leave, f.control, f.back, f.defender_touch]
            .into_iter()
            .flatten(),
    );
    times.sort_by(f64::total_cmp);
    times.dedup();
    let frames: Vec<_> = times
        .into_iter()
        .map(|t| {
            let frame = play.frame(t)?;
            let p = frame.pose;
            let (a, b) = (p.throwing, p.receiving);
            Some(json!({
                "t": t, "ball": frame.ball.to_array(), "runner": frame.runner.to_array(),
                "runnerJoints": joints(frame.runner_pose), "runnerOther": frame.runner_pose.throwing.sole.to_array(),
                "runnerCom": frame.runner_pose.center_of_mass().to_array(), "runnerPhase": frame.runner_phase,
                "runnerLeftPlanted": frame.runner_left_planted, "runnerRightPlanted": frame.runner_right_planted,
                "runnerLean": frame.runner_lean.to_degrees(), "fielderLean": frame.fielder_lean.to_degrees(),
                "bagFoot": a.sole.to_array(), "leadFoot": b.sole.to_array(),
                "glove": p.pocket.to_array(), "gloveNormal": frame.glove_normal.to_array(), "joints": joints(p),
                "onBag": frame.on_bag, "held": frame.held,
                "phase": frame.support.phase, "com": p.center_of_mass().to_array(),
                "rearPlanted":frame.support.rear_planted,"leadPlanted":frame.support.lead_planted,
                "leadLoad":frame.support.lead_load,
            }))
        })
        .collect::<Option<_>>()?;
    let mut outcome = json!({
        "kind":"first-base", "aLat":trial.player.a_lat,"events":events,
        "label": label, "height": trial.player.height,
        "hand": format!("{:?}",trial.player.throws), "armScale": trial.arm_scale,
        "gloveAngle":trial.glove_angle.to_degrees(), "wide": trial.wide, "speed": trial.speed, "error": trial.read_error,
        "closest": f.crossing, "catch": f.control, "leave": f.leave, "back": f.back,
        "runnerHeight": trial.runner_height, "runnerMass": trial.runner_mass, "fielderMass": trial.fielder_mass,
        "runnerLane": trial.runner_lane, "runnerSpeed": trial.runner_speed,
        "runnerRecovery": f.runner_recovery, "fielderRecovery": f.fielder_recovery,
        "contactNormal": f.contact_normal.map(|v| v.to_array()),
        "contactKind": f.contact_kind, "impulse": f.impulse,
        "runnerContact": f.runner_contact,
        "ballContact": f.ball_part.map(|_| f.crossing), "ballPart": f.ball_part,
        "runnerContactPoint": f.runner_contact_point.map(|p| p.to_array()),
        "nominalRunner": trial.runner_distance / trial.runner_speed,
        "runner": f.runner_touch, "force": f.defender_touch, "out": f.out,
        "minGap": f.pocket_error, "pocket": POCKET_RADIUS, "rim": RIM_RADIUS,
        "footGap": f.foot_gap, "contact": format!("{:?}",f.contact), "frames": frames,
    });
    outcome["read"] = json!(format!("{:?}", f.read));
    outcome["intercept"] = json!(f.break_time.is_some());
    outcome["breakTime"] = json!(f.break_time);
    outcome["swipe"] = json!(f.swipe);
    outcome["tag"] = json!(f.tag);
    outcome["tagPoint"] = json!(f.tag_point.map(|p| p.to_array()));
    Some(outcome)
}
