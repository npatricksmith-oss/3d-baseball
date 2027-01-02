//! Compare the first-base drill with real throws, one JSON line per release to
//! first. See docs/first-base.md for scope, timing and inspector instructions.
use bb_game::game::{Game, GameResult};
use bb_game::live::first_base::{Contact, Facts};
use bb_game::live::first_base_trace::{
    Attempt, capture,
    compare::{Dimensions, Evaluation, GameEvidence, reason},
};
use bb_game::play::base_pos;
use bb_game::roster::POSITION_CODE;
use bb_league::attr::Attr;
use bb_league::exhibition::{Exhibition, exhibition};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::error::Error;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::time::{Duration, Instant};

#[path = "first_base/trace.rs"]
mod trace;

struct Options {
    seed: u64,
    games: u64,
    average: bool,
    verify: bool,
    recording: Option<String>,
    limit: usize,
    differences_only: bool,
}

impl Options {
    fn parse() -> Result<Self, Box<dyn Error>> {
        let mut options = Self {
            games: 1,
            seed: 0,
            average: false,
            verify: false,
            recording: None,
            limit: usize::MAX,
            differences_only: false,
        };
        let mut args = std::env::args().skip(1);
        while let Some(flag) = args.next() {
            let mut value = || {
                args.next()
                    .ok_or_else(|| format!("missing value for {flag}"))
            };
            match flag.as_str() {
                "--seed" => options.seed = value()?.parse()?,
                "--games" => options.games = value()?.parse()?,
                "--average-players" => options.average = true,
                "--verify" => options.verify = true,
                "--recording" => options.recording = Some(value()?),
                "--limit" => options.limit = value()?.parse()?,
                "--differences-only" => options.differences_only = true,
                _ => return Err(format!("unknown option {flag}").into()),
            }
        }
        if options.games == 0
            || options.seed.checked_add(options.games - 1).is_none()
            || options.limit == 0
        {
            return Err("expected positive game count and clip limit, with seeds in range".into());
        }
        if options.recording.is_none() && (options.differences_only || options.limit != usize::MAX)
        {
            return Err("--limit and --differences-only filter the --recording file only".into());
        }
        Ok(options)
    }
}

fn dimensions(
    g: &Game,
    clubs: Option<&Exhibition>,
    a: &Attempt,
) -> Result<Dimensions, &'static str> {
    let Some(clubs) = clubs else {
        return Ok(Dimensions::default());
    };
    // Resolve the current batting slot and position after any substitutions
    // before this pitch. Multiple fielders can play first in one game.
    let person = |id| clubs.people.get(&g.rosters.player(id)?.player_id);
    let runner = person(a.batter).ok_or("missing active batter")?;
    let receiver = person(a.receiver).ok_or("missing active receiver")?;
    Ok(Dimensions {
        runner_height: runner.attrs.get(Attr::Height),
        runner_mass: runner.attrs.get(Attr::Mass),
        fielder_mass: receiver.attrs.get(Attr::Mass),
    })
}

fn physical(f: &Facts) -> Value {
    json!({
        "out":f.out, "reason":reason(f), "read":format!("{:?}",f.read),
        "contact":format!("{:?}",f.contact), "crossing":f.crossing,
        "pocketOffsetM":f.pocket_error,"control":f.control,"soleGapM":f.foot_gap,
        "leave":f.leave,"back":f.back,"force":f.defender_touch,"swipe":f.swipe,
        "tag":f.tag,"runner":f.runner_touch,"impact":f.runner_contact,"ballPart":f.ball_part
    })
}

fn exact_result(f: &Facts) -> String {
    let what = match f.contact {
        Contact::Miss if f.ball_part.is_some() => "the throw hits the runner".to_owned(),
        Contact::Miss => format!(
            "the ball passes {:.1} cm from the pocket centre",
            100. * f.pocket_error
        ),
        Contact::Rim => "the ball deflects off the rim".to_owned(),
        Contact::Pocket if f.out => "he makes the out".to_owned(),
        Contact::Pocket => "he catches the ball but the runner beats him".to_owned(),
    };
    format!("With an exact first look, {what}.")
}

fn explanation(f: &Facts) -> String {
    if let Some(part) = f.ball_part {
        return format!("The loose throw struck the runner’s {part}.");
    }
    match f.contact {
        Contact::Miss => format!(
            "The ball passed the pocket with a {:.1} cm offset and no catch.",
            100. * f.pocket_error
        ),
        Contact::Rim => format!(
            "The ball struck the rim {:.1} cm from the pocket centre and deflected.",
            100. * f.pocket_error
        ),
        Contact::Pocket => {
            let gap = f.foot_gap.unwrap_or_default();
            let foot = if gap > 0. {
                format!(
                    "The nearest shoe was {:.1} cm off first at control.",
                    gap * 100.
                )
            } else {
                "A shoe touched first at control.".to_string()
            };
            let defense = f
                .tag
                .into_iter()
                .chain(f.defender_touch)
                .min_by(f64::total_cmp);
            let race = match defense {
                Some(t) => format!(
                    "The {} came {:.1} ms {} the runner’s plant.",
                    if f.tag == Some(t) {
                        "tag"
                    } else {
                        "held touch"
                    },
                    (t - f.runner_touch).abs() * 1000.,
                    if t < f.runner_touch {
                        "before"
                    } else {
                        "at or after"
                    }
                ),
                None => "No return or held tag beat the runner.".to_string(),
            };
            format!("{foot} {race}")
        }
    }
}

struct Report {
    row: Value,
    evaluation: Option<Evaluation>,
    status: &'static str,
    skipped: Option<&'static str>,
}

impl Report {
    fn new(a: &Attempt, dims: Dimensions, game: GameEvidence, average: bool) -> Self {
        let result = a.evaluate(dims);
        let skipped = result.as_ref().err().copied();
        let evaluation = result.ok();
        let status = match (&evaluation, game.out) {
            (None, _) => "unsupported",
            (_, None) => "unresolved",
            (Some(e), Some(out)) if e.play.facts.out == out => "agree",
            (_, Some(true)) => "game_only_out",
            (_, Some(false)) => "model_only_out",
        };
        let runner = a.runner.as_ref().map(|r| {
            json!({
                "position":r.pos.to_array(),"progressM":r.s,"speedMps":r.speed,
                "topSpeedMps":r.vmax,"tauS":r.tau,"laneM":r.lane,"forced":r.forced,
                "heightM":dims.runner_height,"massKg":dims.runner_mass
            })
        });
        let read = a.read.as_ref().map(|r| {
            let (p,v) = a.path.at(r.t);
            json!({
                "time":r.t-a.t,"seenPosition":r.seen.r.to_array(),"seenVelocity":r.seen.v.to_array(),
                "positionErrorM":(r.seen.r-p).norm(), "velocityErrorMps":(r.seen.v-v).norm(),
                "receiverPosition":r.receiver_pos.to_array(),"receiverVelocity":r.receiver_vel.to_array()
            })
        });
        let estimates: Vec<_> = a
            .estimates
            .iter()
            .map(|e| {
                json!({
                    "time": e.t-a.t, "side": e.side.to_array(), "heightM": e.height,
                })
            })
            .collect();
        let mut row = json!({
            "seed":a.seed.to_string(),"play":a.play,"throw":a.ordinal,
            "inning":a.inning,"half":format!("{:?}",a.half),
            "thrower":POSITION_CODE[(a.thrower&127) as usize-1],
            "release":a.t,"averagePlayers":average,"relay":a.relay,"otherRunners":a.other_runners,
            "groundedFair":a.fair_grounder,"batterId":a.batter,"throwerId":a.thrower,
            "receiverId":a.receiver,"setAtRelease":a.set_at_release(),
            "receiver":{"position":a.receiver_pos.to_array(),"velocity":a.receiver_vel.to_array(),
                "distanceM":(a.receiver_pos-base_pos(1)).norm(),"hand":format!("{:?}",a.player.throws),
                "heightM":a.player.height,"massKg":dims.fielder_mass},
            "ball":{"position":a.ball.r.to_array(),"velocity":a.ball.v.to_array(),"spin":a.ball.w.to_array()},
            "runnerStart":runner,"firstLook":read,"status":status,"skipped":skipped,
            "gameEstimates":estimates,"aim":a.aim.to_array(),
            "gameOut":game.out,"gameControl":game.control,"gameForce":game.force,
            "gameTag":game.tag,"gameRunner":game.runner
        });
        if let Some(e) = &evaluation {
            row["physical"] = physical(&e.play.facts);
            row["sprintMps"] = json!(e.trial.runner_speed);
            row["remainingM"] = json!(e.trial.runner_distance);
            row["gloveSideM"] = json!(e.trial.wide);
            row["explanation"] = json!(explanation(&e.play.facts));
            match e.accurate_look {
                Ok(f) => {
                    row["exact"] = physical(&f);
                    row["accurateLook"] = json!(exact_result(&f));
                }
                Err(s) => {
                    row["exactSkipped"] = json!(s);
                    row["accurateLook"] =
                        json!(format!("Exact first look outside the model ({s})."));
                }
            }
        }
        Self {
            row,
            evaluation,
            status,
            skipped,
        }
    }

    fn clip(&self) -> Option<Value> {
        let e = self.evaluation.as_ref()?;
        let r = &self.row;
        let label = format!(
            "Game {} · {} {} · Play {} · {} to first",
            r["seed"].as_str()?,
            r["half"].as_str()?,
            r["inning"],
            r["play"],
            r["thrower"].as_str()?
        );
        let mut clip = trace::trace(&label, &e.trial, &e.play)?;
        clip["comparison"] = self.row.clone();
        Some(clip)
    }
}

fn observe(
    mut g: Game,
    clubs: Option<&Exhibition>,
) -> Result<(GameResult, Vec<Report>, Duration), Box<dyn Error>> {
    let mut reports = Vec::new();
    let mut elapsed = Duration::ZERO;
    loop {
        let (step, attempts) = capture(|| g.step_pitch());
        let Some(step) = step else { break };
        for a in attempts {
            let start = Instant::now();
            let dims = dimensions(&g, clubs, &a)?;
            let evidence = GameEvidence::for_throw(&a, &step).ok_or_else(|| {
                format!(
                    "unmatched release on seed {} play {} throw {}",
                    a.seed, a.play, a.ordinal
                )
            })?;
            reports.push(Report::new(&a, dims, evidence, clubs.is_none()));
            elapsed += start.elapsed();
        }
    }
    Ok((g.finish(), reports, elapsed))
}

fn main() -> Result<(), Box<dyn Error>> {
    let opt = Options::parse()?;
    let mut rows = BufWriter::new(std::io::stdout().lock());
    let mut counts = BTreeMap::new();
    let mut excluded = BTreeMap::new();
    let mut elapsed = Duration::ZERO;
    let mut clips = 0;
    let mut recording = None;
    let mut attempts = 0;
    for offset in 0..opt.games {
        let seed = opt.seed + offset;
        let clubs = if opt.average {
            None
        } else {
            Some(exhibition(seed).map_err(|e| format!("exhibition {seed}: {e:?}"))?)
        };
        let start = |record| match &clubs {
            Some(clubs) => Game::from_spec(seed, record, &clubs.spec)
                .map_err(|e| format!("exhibition {seed}: {e:?}")),
            None => Ok(Game::new(seed, record)),
        };
        let (game, reports, cost) = observe(start(false)?, clubs.as_ref())?;
        elapsed += cost;
        if !game.complete {
            return Err(format!("incomplete game {seed}").into());
        }
        if opt.verify {
            let mut plain = start(false)?;
            while plain.step_pitch().is_some() {}
            let plain = plain.finish();
            let (recorded, other, _) = observe(start(true)?, clubs.as_ref())?;
            for check in [&plain, &recorded] {
                if !check.complete || check.log != game.log || check.digest != game.digest {
                    return Err(
                        format!("game changed with capture or recording on seed {seed}").into(),
                    );
                }
            }
            if !reports
                .iter()
                .map(|r| &r.row)
                .eq(other.iter().map(|r| &r.row))
            {
                return Err(format!("attempts changed with recording on seed {seed}").into());
            }
        }
        for mut result in reports {
            attempts += 1;
            *counts.entry(result.status).or_insert(0) += 1;
            if let Some(why) = result.skipped {
                *excluded.entry(why).or_insert(0) += 1;
            }
            if let Some(path) = &opt.recording
                && result.evaluation.is_some()
                && clips < opt.limit
                && (!opt.differences_only
                    || matches!(result.status, "model_only_out" | "game_only_out"))
            {
                if let Some(clip) = result.clip() {
                    if recording.is_none() {
                        let mut file = BufWriter::new(File::create_new(path)?);
                        file.write_all(r#"{"format":"3d-baseball/play-inspector","version":1,"title":"First base · Game comparisons","plays":["#.as_bytes())?;
                        recording = Some(file);
                    }
                    let file = recording.as_mut().unwrap();
                    if clips > 0 {
                        file.write_all(b",")?;
                    }
                    serde_json::to_writer(file, &clip)?;
                    clips += 1;
                    result.row["inspectorPlay"] = json!(clips);
                } else {
                    result.row["recordingError"] = json!("missing pose");
                    eprintln!("Missing pose in seed {seed} play {}", result.row["play"]);
                }
            }
            serde_json::to_writer(&mut rows, &result.row)?;
            writeln!(rows)?;
        }
    }
    rows.flush()?;
    if let Some(mut file) = recording {
        file.write_all(b"]}")?;
        file.flush()?;
    }
    eprintln!(
        "{} games, {attempts} releases to first, {clips} inspector plays",
        opt.games
    );
    eprintln!("Comparison {counts:?}\nExcluded {excluded:?}");
    eprintln!(
        "Analysis including the exact-look check took {:.1} ms/game (excludes simulation and clip export).",
        elapsed.as_secs_f64() * 1000. / opt.games as f64
    );
    if opt.verify {
        eprintln!("All game logs, digests and recorded/unrecorded comparisons matched.");
    }
    if opt.recording.is_some() && clips == 0 {
        return Err("no matching inspector plays, try more games".into());
    }
    Ok(())
}
