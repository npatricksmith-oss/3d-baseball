//! Inspect current game ticks, without running the separate first-base drill.
//! See docs/first-base.md. Stdout has one row per release to first.
use bb_game::body::{
    Pose, Side,
    geometry::bag_gap,
    locomotion::{Foot, Stance},
};
use bb_game::game::{Game, PitchStep};
use bb_game::live::{
    first_base_contact::Kind,
    first_base_motion::{Frame, Profile, Track},
    first_base_race::Evidence,
    first_base_trace::{Attempt, capture, compare::GameEvidence},
};
use bb_league::exhibition::exhibition;
use bb_rules::{AdvanceCause, Event, Input, ReleaseKind, Touch};
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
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
        "airborneThrow":f.airborne_throw, "inPocket":f.in_pocket,
        "steeringTarget":f.steering.map(|l|l.aim.target.to_array()),
        "receiverVelocity":f.receiver_velocity.to_array(),"runnerVelocity":f.runner_velocity.to_array(),
        "look":f.look.map(|l|json!({"ordinal":l.ordinal,"estimate":l.estimate.to_array(),
            "target":l.aim.target.to_array(),"face":l.aim.face.to_array()}))})
}

// Physical observations use the pitch clock, like the motion samples.
// A hit records the ball centre, translated from world coordinates to first.
// Do not round it to a frame or infer possession from a pocket entry.
fn evidence(track: &Track, race: &Evidence) -> Value {
    let hit = race.hit.as_ref().map(|h| {
        json!({
            "t":h.t,"kind":format!("{:?}",h.kind),"point":(h.point-track.origin).to_array(),
            "incoming":h.incoming.to_array(),"velocity":h.velocity.to_array()
        })
    });
    json!({"ordinal":race.ordinal,"hit":hit,"hop":race.hop,"control":race.control,
        "receiverTouch":race.receiver_touch,"runnerTouch":race.runner_touch,
        "tag":race.tag,"missed":race.missed,
        "recovery":race.recovery.map(|(t,id)|json!({"t":t,"fielder":id}))})
}

// --variety is a diagnostic sample only. It must never feed back into
// the game, the initial eligibility test or the complete release report.
fn category(race: &Evidence, game: Option<GameEvidence>) -> (&'static str, bool, Option<bool>) {
    let contact = match race.hit.map(|hit| hit.kind) {
        Some(Kind::Pocket) => match (race.control, race.receiver_touch) {
            (None, _) => "pocket without control",
            (Some(_), None) => "control without a held touch",
            (Some(control), Some(touch)) if touch > control => "touch after control",
            (Some(_), Some(_)) => "control on first",
        },
        Some(Kind::Rim) => "rim deflection",
        Some(Kind::Receiver) => "receiver deflection",
        Some(Kind::Runner) => "runner deflection",
        None if race.missed.is_some() => "miss",
        None => "no contact evidence",
    };
    (contact, race.tag.is_some(), game.and_then(|g| g.out))
}

// An initial race can end with a loose ball and a second play on the
// same runner. Keep all subsequent actions distinct from the first call.
// Read the actual state immediately after this pitch, before stepping again.
fn continuation(a: &Attempt, race: &Evidence, step: &PitchStep, game: &Game) -> Value {
    let mut facts = step.facts.iter();
    let released = facts
        .by_ref()
        .filter(|f| {
            matches!(
                f,
                Input::BallReleasedFromGlove {
                    kind: ReleaseKind::Throw,
                    ..
                }
            )
        })
        .nth(a.ordinal - 1)
        .is_some();
    let actions = released.then(|| {
        facts.filter_map(|f| {
            let action = match *f {
                Input::BallTouched { t, what: Touch::OutOfPlay { .. } } => {
                    json!({"kind":"outOfPlay","t":t})
                }
                Input::GloveSecured { t, fielder, .. } if Some(t) != race.control => {
                    json!({"kind":"pickup","t":t,"fielder":fielder})
                }
                Input::BallReleasedFromGlove { t, fielder, kind, .. } => {
                    json!({"kind":"release","t":t,"fielder":fielder,"releaseKind":format!("{kind:?}")})
                }
                Input::BaseTouched { t, agent, base, holding_ball: true }
                    if Some(t) != race.receiver_touch => {
                    json!({"kind":"heldTouch","t":t,"fielder":agent,"base":base})
                }
                Input::BaseTouched { t, agent, base, holding_ball: false }
                    if agent == a.batter && Some(t) != race.runner_touch => {
                    json!({"kind":"runnerTouch","t":t,"base":base})
                }
                Input::TagContact { t, fielder, runner, holding_ball: true }
                    if runner == a.batter && Some(t) != race.tag => {
                    json!({"kind":"tag","t":t,"fielder":fielder})
                }
                Input::PlayTimeout { t } => json!({"kind":"timeout","t":t}),
                _ => return None,
            };
            Some(action)
        }).collect::<Vec<_>>()
    });
    let out_at = step.rules_events.iter().find_map(|e| match *e {
        Event::RunnerOut { runner, base, .. } if runner == a.batter => Some(base),
        _ => None,
    });
    let scored = step
        .rules_events
        .iter()
        .any(|e| matches!(e, Event::RunScored { runner } if *runner == a.batter));
    let awarded = step
        .rules_events
        .iter()
        .filter_map(|e| match *e {
            Event::RunnerAdvanced {
                runner,
                to,
                cause: AdvanceCause::Award,
                ..
            } if runner == a.batter => Some(to),
            _ => None,
        })
        .max();
    let base = game
        .st
        .bases
        .iter()
        .position(|id| *id == Some(a.batter))
        .map(|i| i + 1);
    json!({"actions":actions,"finalBase":base,"outAt":out_at,"scored":scored,"awardBase":awarded})
}

fn clip(track: &Track, a: &Attempt, row: &Value) -> Value {
    json!({"seed":a.seed,"play":a.play,"ordinal":a.ordinal,"release":a.t,
        "geometry":geometry::spec(track.ball_radius),"origin":track.origin.to_array(),
        "supported":row["supported"],"race":row["race"],"official":row["official"],
        "continuation":row["continuation"],"playWarnings":row["playWarnings"],
        "receiver":profile(track.receiver),"runner":profile(track.runner),
        "frames":track.frames.iter().map(|f|sample(track,f)).collect::<Vec<_>>()})
}

fn report(
    a: &Attempt,
    step: &PitchStep,
    live: &Game,
    race: Option<&Evidence>,
    game: Option<GameEvidence>,
) -> Value {
    let track = step.first_base_motion.as_deref();
    let unsupported = race.is_none().then(|| {
        a.initial_race().err().unwrap_or(if track.is_none() {
            "missing live bodies"
        } else {
            "no physical attempt"
        })
    });
    let warnings: Vec<_> = step
        .rules_events
        .iter()
        .filter_map(|e| match *e {
            Event::RulesWarning { code } => Some(code),
            _ => None,
        })
        .collect();
    let mut row = json!({"seed":a.seed,"play":a.play,"ordinal":a.ordinal,"release":a.t,
        "receiverId":a.receiver,"batterId":a.batter,"initialRace":a.initial_race().is_ok(),
        "setAtRelease":a.set_at_release(),"relay":a.relay,"liveEstimates":a.estimates.len(),
        "firstBasemanReceiving":a.receiver & 0x7f==3,"supported":race.is_some(),
        "unsupportedReason":unsupported,"playWarnings":warnings,
        "race":track.zip(race).map(|(t,r)|evidence(t,r)),
        "continuation":race.map(|r|continuation(a,r,step,live)),
        // GameEvidence is scoped to this release and ends at the next throw.
        "official":game.map(|g|json!({"out":g.out,"control":g.control,"force":g.force,
            "tag":g.tag,"runner":g.runner}))});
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
    // A contact between ticks can put the ball in the pocket before the next sample.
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
    let mut variety = false;
    let mut selected = BTreeSet::new();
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
            "--variety" => variety = true,
            _ => return Err(format!("unknown argument {flag}").into()),
        }
    }
    if games == 0 || seed.checked_add(games - 1).is_none() || limit == 0 {
        return Err("expected positive game count and clip limit, with seeds in range".into());
    }
    if variety && recording.is_none() {
        return Err("--variety requires --recording".into());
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
            Game::from_spec(seed, record, &clubs.spec)
                .map(Game::with_physical_first_base)
                .map_err(|e| format!("game {seed}: {e:?}"))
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
                assert_eq!(
                    track.and_then(|t| t.race.as_ref()),
                    other
                        .first_base_motion
                        .as_deref()
                        .and_then(|t| t.race.as_ref()),
                    "physical evidence changed on {seed} / {}",
                    step.play
                );
                assert!(other.first_base_motion.is_none_or(|t| t.frames.is_empty()));
            }
            for a in throws {
                attempts += 1;
                let race = track
                    .and_then(|t| t.race.as_ref())
                    .filter(|r| r.ordinal == a.ordinal);
                let game = GameEvidence::for_throw(&a, &step);
                let row = report(&a, &step, &g, race, game);
                writeln!(rows, "{row}")?;
                if let (Some(file), Some(t)) = (&mut clips, track)
                    && limit > 0
                    && if variety {
                        race.is_some_and(|r| selected.insert(category(r, game)))
                    } else {
                        a.initial_race().is_ok()
                    }
                {
                    writeln!(file, "{}", clip(t, &a, &row))?;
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
