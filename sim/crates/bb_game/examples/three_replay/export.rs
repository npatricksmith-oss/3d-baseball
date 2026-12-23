//! Shared BBTL to Three.js conversion for exhibitions and scheduled league games.
use bb_game::{
    game::{Game, PitchStep},
    roster::Rosters,
    timeline,
};
use bb_physics::ground::*;
use bb_schema::{Vec3f, tl};
use serde_json::{Value, json};
use std::{error::Error, f64::consts::FRAC_PI_4};

#[path = "inning.rs"]
pub mod inning;

fn xyz(p: &Vec3f) -> [f32; 3] {
    [p.x(), p.y(), p.z()]
}

pub fn replay(
    play: tl::PlayTimeline<'_>,
    catches: Vec<Value>,
    rosters: &Rosters,
    slide: Option<bb_game::live::PivotSlide>,
) -> Value {
    let mut ball: Vec<(f32, _, _)> = vec![];
    for segment in play.ball().unwrap().segments().unwrap() {
        let knots = segment.knots().unwrap();
        // A steal takes over at plate crossing, before free flight ends.
        // Keep equal-time incoming and outgoing velocities at bat contact.
        if let Some(first) = knots.iter().next() {
            ball.truncate(ball.partition_point(|k| k.0 <= first.t()));
        }
        for k in knots {
            ball.push((k.t(), xyz(k.r()), xyz(k.v())));
        }
    }
    let mut actors = vec![];
    for actor in play.actors().unwrap() {
        let track: Vec<_> = actor
            .root()
            .unwrap()
            .iter()
            .map(|k| (k.t(), xyz(k.p()), k.yaw()))
            .collect();
        let id = actor.agent();
        let player = rosters.player(id);
        let side = player.map(|p| {
            if p.throws == bb_observe::Hand::Left {
                -1
            } else {
                1
            }
        });
        let mut actor =
            json!({"id": id, "fielding": id & 128 != 0, "track": track, "throwingSide": side});
        // An agent id is a slot. Read its occupant on every action so the
        // same player can bat and field, and a reliever takes over the slot.
        if super::LEAGUE_ROSTERS
            && let Some(p) = player
        {
            actor["playerId"] = json!(p.player_id);
            actor["number"] = json!(p.number);
        }
        actors.push(actor);
    }
    let mut bat = vec![];
    if let Some(samples) = play.bat().and_then(|b| b.samples()) {
        for s in samples {
            let q = s.rot();
            bat.push((s.t(), xyz(s.knob()), [q.x(), q.y(), q.z(), q.w()]));
        }
    }
    let home_decisions: Vec<_> = play
        .beliefs()
        .and_then(|b| b.runners())
        .into_iter()
        .flatten()
        .filter(|r| matches!(r.coach_signal(), 1 | 2) && matches!(r.option(), 1 | 2))
        .map(|r| {
            json!({"at": r.t(), "runner": r.agent(), "go": r.coach_signal() == 2,
                "runnerGo": r.option() == 2})
        })
        .collect();
    let setup = play.markers().and_then(|markers| {
        markers
            .iter()
            .find(|m| m.kind() == tl::MarkerKind::DeliveryStart)
            .map(|m| m.t())
    });
    json!({
        "deliveryStart": setup, "homeDecisions": home_decisions,
        "pivotSlide": slide.map(|s| json!({"at": s.at as f32, "end": s.end as f32,
            "runner": s.runner, "fielder": s.fielder})),
        "index": play.play_index(), "summary": play.summary(), "duration": play.duration_s(),
        "speed": play.telemetry().map(|t| t.release_speed_mps()),
        "catches": catches, "ball": ball, "actors": actors, "bat": bat, "batter": play.batter()
    })
}

/// Runners' slides into second or third on a live play: when each left his feet, touched
/// the bag with his foot, came to a stop and was up again. A slide cut short by an out or
/// the end of the play has no touch.
pub fn slides(step: &PitchStep) -> Value {
    step.viz
        .runner_slides
        .iter()
        .map(|s| {
            json!({"runner": s.agent, "base": s.base, "start": s.t_leave as f32,
                "at": s.t_touch.is_finite().then_some(s.t_touch as f32),
                "end": s.t_end as f32, "up": s.t_up as f32})
        })
        .collect()
}

pub fn pitch_catches(step: &PitchStep) -> Vec<Value> {
    // The timeline's possession markers come from these same lists. Join
    // base touches and tags before rounding the simulation clock to timeline seconds.
    let fly = step.rules_events.iter().any(|e| {
        matches!(
            e,
            bb_rules::Event::RunnerOut {
                kind: bb_rules::OutKind::FlyOut,
                ..
            }
        )
    });
    let mut catches = vec![];
    for (i, &(at, id)) in step.viz.secured.iter().enumerate() {
        let next = step.viz.secured.get(i + 1).map_or(f64::INFINITY, |c| c.0);
        let release = step
            .viz
            .released
            .iter()
            .find(|&&(t, by)| by == id && t >= at && t < next);
        // Keep the original catch-time base for older viewers. A carry can
        // touch a bag later, without another catch or a throw.
        let mut base = None;
        let mut touches = vec![];
        let mut tags = vec![];
        let end = release.map_or(next, |r| r.0);
        // Steal rules stop at the winning touch or tag. Replay the full
        // physical contest, including a glove arriving after the touch.
        let owns = |fielder, t| fielder == id && t >= at && t < next && t <= end;
        for c in &step.viz.contests {
            if c.t_tag.is_finite() && owns(c.cover, c.t_tag) {
                tags.push(json!({"at": c.t_tag as f32, "runner": c.runner}));
            }
        }
        for fact in &step.facts {
            if let bb_rules::Input::TagContact {
                t,
                fielder,
                runner,
                holding_ball: true,
            } = fact
                && step.viz.contests.is_empty()
                && owns(*fielder, *t)
            {
                tags.push(json!({"at": *t as f32, "runner": runner}));
            }
            if let bb_rules::Input::BaseTouched {
                t,
                agent,
                base: bag,
                holding_ball: true,
            } = fact
                && *agent == id
            {
                if *t == at {
                    base = Some(*bag);
                } else if *t > at && *t < end {
                    touches.push(json!({"at": *t as f32, "base": bag}));
                }
            }
        }
        // A last-out dive has no low held-ball segment to identify the slide.
        let diving = step
            .viz
            .dives
            .iter()
            .any(|&(t, by, _, _)| by == id && t <= at && at < t + bb_game::live::DIVE_GETUP_S);
        let pitch = step.record.contact_state.is_none() && !step.record.bounced && id & 127 == 2;
        catches.push(
            json!({"id": id, "at": at as f32, "base": base, "touches": touches, "diving": diving,
            "tags": tags, "caughtInAir": i == 0 && (fly || pitch),
            "throwAt": release.map(|r| r.0 as f32)}),
        );
    }
    catches
}

/// Fielders' dives that did not get the ball: when he left his feet, when he is up again, and
/// where his glove reached. A dive with the ball in his glove before he is up is in the catches.
pub fn missed_dives(step: &PitchStep) -> Vec<Value> {
    use bb_game::live::{DIVE_GETUP_S, REACH_M};
    let v = &step.viz;
    v.dives
        .iter()
        .filter(|&&(t, by, _, _)| {
            !v.secured
                .iter()
                .any(|&(at, id)| id == by && t <= at && at < t + DIVE_GETUP_S)
        })
        .filter_map(|&(t, by, from, land)| {
            let (dx, dy) = (land.x - from.x, land.y - from.y);
            let d = dx.hypot(dy);
            (d > 1e-6).then(|| {
                let glove = [land.x + dx / d * REACH_M, land.y + dy / d * REACH_M];
                json!({"id": by, "at": t as f32, "up": (t + DIVE_GETUP_S) as f32, "glove": glove})
            })
        })
        .collect()
}

// Continue clockwise from the right pole to the left, splitting at every
// height change. Store the endpoints so the viewer needs no field equations.
fn foul_walls(f: &Field) -> Vec<Value> {
    let root = std::f64::consts::SQRT_2;
    let side = |sign: f64| {
        let c = f.foul_clear_m;
        let at = |s: f64| [sign * (s + c) / root, (s - c) / root];
        [
            [sign * (root * c - f.backstop_m), -f.backstop_m],
            at(0.),
            at(f.dugout_from_m),
            at(f.dugout_to_m),
            at(f.foul_taper_m),
        ]
    };
    let points: Vec<_> = [[f.fence_rf / root, f.fence_rf / root]]
        .into_iter()
        .chain(side(1.).into_iter().rev())
        .chain(side(-1.))
        .chain([[-f.fence_lf / root, f.fence_lf / root]])
        .collect();
    points
        .windows(2)
        .map(|pair| {
            let [x, y] = pair[0];
            let [u, v] = pair[1];
            let w = f.ball_clearance((x + u) / 2., (y + v) / 2., 0.);
            let mut panel = json!({"from": pair[0], "to": pair[1], "height": f.wall_top(&w)});
            if f.is_dugout(&w) {
                panel["roof"] = json!(f.dugout_roof_m);
            }
            panel
        })
        .collect()
}

// Sample both curves at the same angles, including centre and the two poles.
// Four subdivisions of each original panel also keep near-pole chords short.
pub fn park(game: &Game) -> Value {
    let site = bb_game::park::get(game.park_index());
    let weather = game.weather();
    let field = game.field();
    const HALF: i32 = 192;
    let (fence, heights): (Vec<_>, Vec<_>) = (-HALF..=HALF)
        .map(|i| {
            let angle = FRAC_PI_4 * f64::from(i) / f64::from(HALF);
            let r = field.fence_at(angle);
            (
                [r * angle.sin(), r * angle.cos()],
                field.fence_height_at(angle),
            )
        })
        .unzip();
    json!({
        "id": site.index, "name": site.name, "wallColor": site.colors[0],
        "foulWalls": foul_walls(field), "elevationFt": weather.elevation_ft,
        "weather": {
            "tempF": weather.temp_f, "rain": weather.rain,
            "windMph": weather.wind_mph, "towardDeg": weather.toward_deg
        },
        "fence": fence, "heights": heights, "height": field.tallest_fence(), "dirt": field.dirt_radius,
        "base": BASE_LINE_M, "rubber": PLATE_CENTER_M, "mound": MOUND_CENTER_M,
        "moundRadius": MOUND_R_M, "homeRadius": HOME_CIRCLE_R_M, "cut": BASE_CUT_R_M
    })
}

pub fn whole_game(game: &mut Game) -> Result<Vec<Value>, Box<dyn Error>> {
    let mut plays = vec![];
    while !game.finished() {
        let n = game.st.inning;
        plays.extend(inning::export(game, n, "both")?);
    }
    if game.st.status == bb_rules::Status::InProgress {
        return Err("game still tied at the simulator limit".into());
    }
    Ok(plays)
}
