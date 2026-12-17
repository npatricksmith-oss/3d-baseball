//! Export a short reel from the same BBTL timelines consumed by the native client.
use bb_game::{game::Game, timeline};
use bb_physics::ground::*;
use bb_schema::{Vec3f, tl};
use serde_json::{Value, json};
use std::{error::Error, f64::consts::FRAC_PI_4, fs};

fn xyz(p: &Vec3f) -> [f32; 3] {
    [p.x(), p.y(), p.z()]
}

fn replay(play: tl::PlayTimeline<'_>) -> Value {
    let mut ball = vec![];
    for segment in play.ball().unwrap().segments().unwrap() {
        for k in segment.knots().unwrap() {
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
        actors.push(
            json!({"id": actor.agent(), "fielding": actor.agent() & 128 != 0, "track": track}),
        );
    }
    let mut bat = vec![];
    if let Some(samples) = play.bat().and_then(|b| b.samples()) {
        for s in samples {
            let q = s.rot();
            bat.push((s.t(), xyz(s.knob()), [q.x(), q.y(), q.z(), q.w()]));
        }
    }
    json!({
        "index": play.play_index(), "summary": play.summary(), "duration": play.duration_s(),
        "speed": play.telemetry().unwrap().release_speed_mps(),
        "ball": ball, "actors": actors, "bat": bat, "batter": play.batter()
    })
}

fn main() -> Result<(), Box<dyn Error>> {
    let seed = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "1".into())
        .parse::<u64>()?;
    let mut game = Game::new(seed, true);
    let mut plays = vec![];
    while let Some(step) = game.step_pitch() {
        let bytes = timeline::encode(&step, &game.st, &game.rosters);
        let play = flatbuffers::root::<tl::PlayTimeline>(&bytes)?;
        if play.telemetry().is_some_and(|t| t.pitch_call() == 6) {
            plays.push(replay(play));
            if plays.len() == 6 {
                break;
            }
        }
    }
    if plays.is_empty() {
        return Err("no balls in play".into());
    }
    let field = game.field();
    let fence: Vec<_> = (-48..=48)
        .map(|i| {
            let angle = FRAC_PI_4 * i as f64 / 48.;
            let r = field.fence_at(angle);
            [r * angle.sin(), r * angle.cos()]
        })
        .collect();
    let park = json!({
        "fence": fence, "height": field.tallest_fence(), "dirt": field.dirt_radius,
        "base": BASE_LINE_M, "rubber": PLATE_CENTER_M, "mound": MOUND_CENTER_M,
        "moundRadius": MOUND_R_M, "homeRadius": HOME_CIRCLE_R_M, "cut": BASE_CUT_R_M
    });
    fs::create_dir_all("public")?;
    fs::write(
        "public/replay.json",
        serde_json::to_vec(&json!({"seed": seed.to_string(), "park": park, "plays": plays}))?,
    )?;
    Ok(())
}
