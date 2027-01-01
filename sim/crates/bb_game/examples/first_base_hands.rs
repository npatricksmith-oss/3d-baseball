//! Replay the same pitch with three Hands grades. Only the grade-50 game
//! advances. The other two attempts cannot affect which throw comes next.
use bb_agents::throwing::hands_scale;
use bb_game::{
    game::{Game, PitchStep},
    live::first_base_motion::Track,
    play::FielderAttrs,
};

fn fielders(grade: f64) -> [FielderAttrs; 9] {
    let mut nine = std::array::from_fn(FielderAttrs::average);
    nine[2].hands *= hands_scale(grade);
    nine
}

fn measured(step: &PitchStep) -> Option<&Track> {
    let track = step.first_base_motion.as_deref()?;
    track.race?;
    Some(track)
}

// Compare the flight before the first physical difference, including any
// bounces. Use a common clock time for the two actual pocket positions.
fn report(seed: u64, steps: [&PitchStep; 3]) -> Option<()> {
    let [Some(a), Some(b), Some(c)] = steps.map(measured) else {
        return None;
    };
    let tracks = [a, b, c];
    let end = tracks
        .iter()
        .map(|t| {
            let race = t.race.unwrap();
            race.hit.map(|h| h.t).or(race.missed).unwrap()
        })
        .fold(f64::INFINITY, f64::min);
    let incoming = |t: &Track| {
        t.flown()
            .into_iter()
            .take_while(|k| k.t < end)
            .collect::<Vec<_>>()
    };
    let ball = incoming(b);
    if ball.is_empty()
        || [a, c]
            .iter()
            .any(|t| t.receiver != b.receiver || t.runner != b.runner || incoming(t) != ball)
    {
        return None;
    }
    let pocket = |t: &Track| Some(t.sample(end)?.receiver_pose?.pocket);
    let mm = (pocket(a)? - pocket(c)?).norm() * 1000.;
    print!("{seed},{},{mm:.6}", steps[1].play);
    for (step, track) in steps.into_iter().zip(tracks) {
        let caught = track.race.unwrap().control.is_some();
        let out = step
            .calls
            .iter()
            .any(|call| call.runner == step.batter && call.base == 1 && call.t_out >= ball[0].t);
        print!(",{},{}", u8::from(caught), u8::from(out));
    }
    println!();
    Some(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let games: u64 = std::env::args()
        .nth(1)
        .ok_or("expected game count")?
        .parse()?;
    let mut excluded = 0;
    let mut compared = 0;
    println!("seed,play,pocket_30_70_mm,catch30,out30,catch50,out50,catch70,out70");
    for seed in 0..games {
        let mut game = Game::new(seed, true).with_physical_first_base();
        loop {
            // Give all three trials the same average fielders, including
            // after substitutions. Each player keeps his throwing hand.
            game = game.with_fielders(fielders(50.));
            let before = game.clone();
            let Some(step) = game.step_pitch() else { break };
            if measured(&step).is_none() {
                continue;
            }
            let retry = |grade| {
                before
                    .clone()
                    .with_fielders(fielders(grade))
                    .step_pitch()
                    .unwrap()
            };
            if report(seed, [&retry(30.), &step, &retry(70.)]).is_some() {
                compared += 1;
            } else {
                excluded += 1;
            }
        }
    }
    eprintln!("{compared} matched, {excluded} excluded");
    Ok(())
}
