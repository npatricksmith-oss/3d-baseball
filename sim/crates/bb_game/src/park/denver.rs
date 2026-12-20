//! Long, test-only park experiment. Neither the altered fields nor their logs
//! leave this module. Run with --ignored --nocapture and filter for JSON lines.
use super::*;
use crate::game::{Game, PitchStep};
use crate::weather::Conditions;
use bb_math::units::MPH;
use bb_physics::flight::{Crossing, DT_BATTED, fly};
use bb_physics::ground::{Segment, SegmentEnd, WallContact, WallKind, wall_contact};
use bb_rules::{Input, Touch};
use bb_stats::scorer::Outcome;
use serde_json::json;

// Hold the actual contact (including spin) fixed. Stop before any bounce or
// defense. A clear flight need not be a home run if a fielder can get to it.
fn clear(step: &PitchStep, field: Field, elevation_ft: i16) -> bool {
    let env = Conditions {
        elevation_ft,
        ..Default::default()
    }
    .flight();
    let (t, ball) = step.record.contact_state.unwrap();
    let r = env.ball.radius;
    let tr = fly(
        &env,
        ball,
        t,
        DT_BATTED,
        &[Crossing::ZBelow(r), Crossing::Boundary { field, r }],
        15.,
    );
    let s = tr.last().s;
    tr.stop == Some(1)
        && Field::fair_in_air(s.r.x, s.r.y, r)
        && matches!(wall_contact(&field, s, &env.ball), (WallContact::Out, w) if w.kind == WallKind::Fence)
}

fn trace(label: &str, seed: u64, step: &PitchStep, field: &Field, feet: i16) -> bool {
    let Some(path) = &step.batted else {
        return false;
    };
    let double = step
        .scorer_ruling
        .is_some_and(|p| p.outcome == Outcome::Hit(2));
    let potential = matches!(path.segments.first(), Some(Segment::Flight { end: SegmentEnd::Wall, tr })
        if Field::fair(tr.last().s.r.x, tr.last().s.r.y));
    if !double && !potential {
        return false;
    }
    let (tc, _) = step.record.contact_state.unwrap();
    let (speed, launch, spray) = step.record.batted.unwrap();
    let mut ground = None;
    let mut wall = None;
    let mut glove = None;
    let mut second = None;
    let mut deflection = false;
    for fact in &step.facts {
        match *fact {
            Input::BallTouched { t, what } if glove.is_none() => match what {
                Touch::Ground { .. } if ground.is_none() => ground = Some(t - tc),
                Touch::Fielder { .. } => deflection = true,
                Touch::Wall { x, y } if wall.is_none() => {
                    let w = field.ball_clearance(x, y, 0.);
                    if w.kind == WallKind::Fence && Field::fair(x, y) {
                        wall = Some(t - tc);
                    }
                }
                _ => {}
            },
            Input::GloveSecured { t, fielder, x, y } if glove.is_none() => {
                glove = Some((t - tc, fielder & 127, x.hypot(y) / FT));
            }
            Input::BaseTouched {
                t,
                agent,
                base: 2,
                holding_ball: false,
            } if agent == step.batter => {
                second = Some(t - tc);
            }
            _ => {}
        }
    }
    // Re-fly with the shorter fence first, then change depth alone, then
    // height. Separately lower the altitude for each of the two real shapes.
    let cedar = get(REFERENCE);
    let den = get(27);
    let short = Field {
        fence_heights: cedar.field.fence_heights,
        ..den.field
    };
    let clears = double.then(|| {
        [
            clear(step, cedar.field, cedar.elevation_ft),
            clear(step, cedar.field, den.elevation_ft),
            clear(step, short, den.elevation_ft),
            clear(step, den.field, den.elevation_ft),
            clear(step, den.field, cedar.elevation_ft),
        ]
    });
    println!(
        "{}",
        json!({
            "case":label, "seed":seed, "play":step.play, "feet":feet,
            "mph":speed / MPH, "launch":launch.to_degrees(), "spray":spray.to_degrees(),
            "potential":potential, "double":double, "wall":wall, "ground":ground,
            "glove":glove, "release":step.viz.released.first().map(|r| r.0 - tc),
            "second":second, "deflection":deflection, "clears":clears,
            "caught":step.rules_events.iter().any(|e| matches!(e, bb_rules::Event::Catch { .. })),
        })
    );
    double
}

#[test]
#[ignore = "matched Denver controls and actual play traces"]
fn denver_doubles() {
    let cedar = get(REFERENCE);
    let den = get(27);
    let deep = Field {
        fence_lf: den.field.fence_lf,
        fence_cf: den.field.fence_cf,
        fence_rf: den.field.fence_rf,
        ..cedar.field
    };
    let tall = Field {
        fence_heights: den.field.fence_heights,
        ..deep
    };
    let cases = [
        ("cedar", cedar.field, cedar.elevation_ft),
        ("high", cedar.field, den.elevation_ft),
        ("deep", deep, den.elevation_ft),
        ("tall", tall, den.elevation_ft),
        ("denver", den.field, den.elevation_ft),
        ("low", den.field, cedar.elevation_ft),
    ];
    let n: u64 = std::env::var("PARK_GAMES").map_or(200, |s| s.parse().unwrap());
    let mut counts = [0; 6];
    for seed in 0..n {
        for (i, (label, field, feet)) in cases.into_iter().enumerate() {
            let weather = Conditions {
                elevation_ft: feet,
                ..Default::default()
            };
            let id = if label == "denver" {
                den.index
            } else {
                REFERENCE
            };
            let mut g = Game::with_park(seed, true, &Default::default(), weather, id);
            // The synthetic combinations exist only in the measurement.
            g.field = field;
            assert_eq!(g.weather(), weather);
            let mut doubles = 0;
            while let Some(step) = g.step_pitch() {
                doubles += u32::from(trace(label, seed, &step, &field, feet));
            }
            let result = g.finish();
            assert!(result.complete);
            let teams = bb_stats::box_score(&result.log).unwrap().teams;
            assert_eq!(doubles, teams.iter().map(|t| t.doubles).sum::<u32>());
            counts[i] += doubles;
            let digest: String = result.digest.iter().map(|b| format!("{b:02x}")).collect();
            println!(
                "{}",
                json!({
                    "case":label, "seed":seed, "doubles":doubles, "runs":result.runs.iter().sum::<u16>(),
                    "hr":teams.iter().map(|t| t.hr).sum::<u32>(), "foul_outs":result.foul_outs,
                    "warnings":result.warnings, "digest":digest
                })
            );
        }
    }
    assert!(counts.into_iter().all(|count| count > 0));
}
