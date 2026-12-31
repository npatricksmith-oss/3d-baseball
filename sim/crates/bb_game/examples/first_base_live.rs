//! Inspect current game ticks, without running the separate first-base drill.
//! See docs/first-base.md. Stdout has one row per release to first.
use bb_game::body::{
    Pose, Side,
    geometry::bag_gap,
    locomotion::{Foot, Stance},
};
use bb_game::game::Game;
use bb_game::live::{
    first_base_motion::{Frame, Profile, Track},
    first_base_trace::{Attempt, capture},
};
use bb_league::exhibition::exhibition;
use serde_json::{Value, json};
use std::{
    error::Error,
    fs::File,
    io::{BufWriter, Write},
};

#[path = "first_base/geometry.rs"]
mod geometry;

fn profile(p: Profile) -> Value {
    json!({"id":p.id,"playerId":p.player_id,"throws":format!("{:?}",p.throws),"height":p.height,"mass":p.mass,"armScale":p.arm_scale})
}

fn side(s: Side) -> Value {
    json!({"sole": s.sole.to_array(), "ankle":s.ankle.to_array(),"knee":s.knee.to_array(),
        "hip":s.hip.to_array(),"shoulder":s.shoulder.to_array(),"elbow":s.elbow.to_array(),
        "wrist":s.wrist.to_array()})
}

fn player(profile: Profile, stance: Stance, pose: Option<Pose>) -> Value {
    let length = bb_game::body::Skeleton::new(profile.height, profile.arm_scale, profile.throws)
        .unwrap()
        .sole_length();
    let foot = |f: Foot| {
        json!({"sole":f.sole.to_array(),"forward":f.forward.to_array(),
        "planted":f.planted,"load":f.load,"gap":bag_gap(f.sole,f.forward,length)})
    };
    json!({"left":foot(stance.left),"right":foot(stance.right),"forward":stance.forward.to_array(),
        "pelvis":stance.pelvis.to_array(),"pose":pose.map(|p|json!({"throwing":side(p.throwing),
            "receiving":side(p.receiving),"neck":p.neck.to_array(),"head":p.head.to_array(),
            "pocket":p.pocket.to_array(),"centerOfMass":p.center_of_mass().to_array()}))})
}

fn sample(track: &Track, f: &Frame) -> Value {
    json!({"t":f.t,"ball":f.ball.to_array(),"held":f.held,"receiver":player(track.receiver,f.receiver,f.receiver_pose),
        "runner":player(track.runner,f.runner,Some(f.runner_pose)),"normal":f.glove_normal.map(|n|n.to_array()),
        "airborneThrow":f.airborne_throw,
        "steeringTarget":f.steering.map(|l|l.aim.target.to_array()),
        "receiverVelocity":f.receiver_velocity.to_array(),"runnerVelocity":f.runner_velocity.to_array(),
        "look":f.look.map(|l|json!({"ordinal":l.ordinal,"estimate":l.estimate.to_array(),
            "target":l.aim.target.to_array(),"face":l.aim.face.to_array()}))})
}

fn clip(track: &Track, a: &Attempt) -> Value {
    json!({"seed":a.seed,"play":a.play,"ordinal":a.ordinal,"release":a.t,
        "geometry":geometry::spec(track.ball_radius),"origin":track.origin.to_array(),
        "receiver":profile(track.receiver),"runner":profile(track.runner),
        "frames":track.frames.iter().map(|f|sample(track,f)).collect::<Vec<_>>()})
}

fn report(a: &Attempt, track: Option<&Track>) -> Value {
    let mut row = json!({"seed":a.seed,"play":a.play,"ordinal":a.ordinal,"release":a.t,
        "receiverId":a.receiver,"batterId":a.batter,"initialRace":a.initial_race().is_ok(),
        "setAtRelease":a.set_at_release(),"relay":a.relay,"liveEstimates":a.estimates.len(),
        "firstBasemanReceiving":a.receiver & 0x7f==3});
    let Some(track) = track else {
        row["missingBodies"] = json!(true);
        return row;
    };
    let before = track.frames.partition_point(|f| f.t < a.t);
    let looks: Vec<_> = track
        .frames
        .iter()
        .filter(|f| f.look.is_some_and(|l| l.ordinal == a.ordinal))
        .collect();
    let verified = looks.iter().map(|f| (f.t, f.look.unwrap().estimate)).eq(a
        .estimates
        .iter()
        .map(|e| (e.t, e.side + bb_math::Vec3::Z * e.height)));
    if a.receiver == track.receiver.id {
        assert!(
            verified,
            "mismatched looks on {} / {} / {}",
            a.seed, a.play, a.ordinal
        );
    }
    // A legacy catch can end flight before the ball reaches the glove.
    // This is a distance between sampled centres, never a catch judgement.
    let closest = track
        .frames
        .iter()
        .filter(|f| f.airborne_throw == Some(a.ordinal) && a.receiver == track.receiver.id)
        .filter_map(|f| Some((f.ball - f.receiver_pose?.pocket).norm()))
        .reduce(f64::min);
    row["motion"] = json!({"version":track.geometry_version,"firstBaseman":profile(track.receiver),
        "runner":profile(track.runner),"ticks":track.ticks,"beforeRelease":before,
        "closestSampleM":closest, "missingPoses":track.missing_poses,"reads":looks.len(),
        "firstRead":looks.first().map(|f|f.t-a.t),"lastRead":looks.last().map(|f|f.t-a.t),
        "adjustmentM":looks.first().zip(looks.last()).map(|(first,last)|
            (first.look.unwrap().aim.target-last.look.unwrap().aim.target).norm()),
        "pocketTravelM":looks.windows(2).filter_map(|w|Some((w[1].receiver_pose?.pocket-w[0].receiver_pose?.pocket).norm())).sum::<f64>()
    });
    row
}

fn main() -> Result<(), Box<dyn Error>> {
    let (mut seed, mut games, mut verify, mut limit) = (0_u64, 1_u64, false, 3_usize);
    let mut recording = None;
    let mut args = std::env::args().skip(1);
    while let Some(flag) = args.next() {
        let mut value = || {
            args.next()
                .ok_or_else(|| format!("missing value for {flag}"))
        };
        match flag.as_str() {
            "--seed" => seed = value()?.parse()?,
            "--games" => games = value()?.parse()?,
            "--recording" => recording = Some(value()?),
            "--limit" => limit = value()?.parse()?,
            "--verify" => verify = true,
            _ => return Err(format!("unknown argument {flag}").into()),
        }
    }
    if games == 0 || seed.checked_add(games - 1).is_none() || limit == 0 {
        return Err("expected positive game count and clip limit, with seeds in range".into());
    }
    let mut clips = recording
        .map(File::create_new)
        .transpose()?
        .map(BufWriter::new);
    let mut rows = BufWriter::new(std::io::stdout().lock());
    let (mut plays, mut ticks, mut missing, mut attempts) = (0, 0, 0, 0);
    for offset in 0..games {
        let seed = seed + offset;
        let clubs = exhibition(seed).map_err(|e| format!("exhibition {seed}: {e:?}"))?;
        let start = |record| {
            Game::from_spec(seed, record, &clubs.spec).map_err(|e| format!("game {seed}: {e:?}"))
        };
        let mut g = start(true)?;
        let mut plain = verify.then(|| start(false)).transpose()?;
        loop {
            let (step, throws) = capture(|| g.step_pitch());
            let Some(step) = step else { break };
            let track = step.first_base_motion.as_deref();
            if let Some(t) = track {
                plays += 1;
                ticks += t.ticks;
                missing += t.missing_poses;
                assert_eq!(t.ticks, t.frames.len());
                assert_eq!(t.last.as_ref(), t.frames.last());
            }
            if let Some(unrecorded) = &mut plain {
                let other = unrecorded
                    .step_pitch()
                    .ok_or("short game with recording off")?;
                let summary = |t: &Track| {
                    (
                        t.ticks,
                        t.reads,
                        t.missing_poses,
                        t.last,
                        t.runner,
                        t.receiver,
                    )
                };
                assert_eq!(
                    track.map(summary),
                    other.first_base_motion.as_deref().map(summary),
                    "motion changed on {seed} / {}",
                    step.play
                );
                assert!(other.first_base_motion.is_none_or(|t| t.frames.is_empty()));
            }
            for a in throws {
                attempts += 1;
                writeln!(rows, "{}", report(&a, track))?;
                if let (Some(file), Some(t)) = (&mut clips, track)
                    && limit > 0
                    && a.initial_race().is_ok()
                {
                    writeln!(file, "{}", clip(t, &a))?;
                    limit -= 1;
                }
            }
        }
        let game = g.finish();
        if !game.complete {
            return Err(format!("incomplete game {seed}").into());
        }
        if let Some(mut other) = plain {
            assert!(other.step_pitch().is_none());
            let other = other.finish();
            if !other.complete || game.log != other.log || game.digest != other.digest {
                return Err(format!("recording changed the game on seed {seed}").into());
            }
        }
    }
    rows.flush()?;
    if let Some(mut file) = clips {
        file.flush()?;
    }
    eprintln!(
        "{games} games, {plays} plays with bodies, {ticks} ticks, {missing} missing poses, {attempts} throws to first. Verified recording parity: {verify}"
    );
    Ok(())
}
