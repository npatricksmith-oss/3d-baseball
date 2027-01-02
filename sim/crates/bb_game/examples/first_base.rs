//! Run from sim/ with cargo run --locked -p bb_game --example first_base.
//! Use -- --recording for the play inspector, or -- --json for the original array.
#[path = "first_base/trace.rs"]
mod trace;

use bb_game::live::first_base::{Setup, Trial};
use bb_observe::Hand;
use serde_json::{Value, json};

fn trials() -> [(&'static str, Trial); 28] {
    let stretch = Trial {
        runner_distance: 9.4,
        ..Trial::default()
    };
    let step = Trial {
        wide: 2.25,
        speed: 29.0,
        runner_distance: 15.5,
        ..stretch
    };
    let mut quick = step;
    quick.player.a_lat = 9.4;
    let slow = Trial {
        wide: 3.0,
        speed: 20.0,
        runner_distance: 22.0,
        ..stretch
    };
    let mut mirrored = stretch;
    mirrored.player.throws = Hand::Right;
    let routine = Trial {
        wide: 1.4,
        ..mirrored
    };
    // Keep the flight and read fixed while changing only the presentation.
    let glove = Trial {
        read_error: 0.03,
        ..stretch
    };
    // Reproduce the runner overlap that exposed the missing contact in
    // the first drill. The read is half a metre too far to the glove side.
    let mut chase = Trial {
        protect_lane: false,
        arm_scale: 1.10,
        runner_speed: 11.0,
        runner_distance: 12.32,
        setup: Setup::OnBag,
        read_error: -0.50,
        ..mirrored
    };
    chase.player.height = 2.20;
    chase.player.a_lat = 9.4;
    chase.player.reaction = 0.10;
    let mut returning = Trial {
        protect_lane: false,
        speed: 28.0,
        wide: 2.25,
        runner_speed: 4.0,
        runner_distance: 7.98,
        ..mirrored
    };
    returning.player.a_lat = 9.4;
    returning.player.reaction = 0.10;
    [
        ("Stretch · 1.95 m wide", stretch),
        (
            "Same throw · runner 15 cm closer",
            Trial {
                runner_distance: 9.25,
                ..stretch
            },
        ),
        ("Step across · 2.25 m wide", step),
        ("Same throw · quicker feet", quick),
        (
            "Quicker feet · runner farther away",
            Trial {
                runner_distance: 17.5,
                ..quick
            },
        ),
        (
            "Same width · slower throw",
            Trial {
                speed: 25.0,
                ..step
            },
        ),
        ("Slow throw · 3 m wide", slow),
        (
            "Same throw · 5% longer arms",
            Trial {
                arm_scale: 1.05,
                ..slow
            },
        ),
        (
            "Fast throw · 3 m wide",
            Trial {
                wide: 3.0,
                ..stretch
            },
        ),
        (
            "Right-handed · straight throw",
            Trial {
                wide: 0.0,
                ..mirrored
            },
        ),
        ("Right-handed · glove side", mirrored),
        (
            "Mirrored · 9 cm read error",
            Trial {
                read_error: 0.09,
                ..mirrored
            },
        ),
        ("Straddle · 1.4 m wide", routine),
        (
            "Same throw · start on first",
            Trial {
                setup: Setup::OnBag,
                ..routine
            },
        ),
        ("Glove · square to the throw", glove),
        (
            "Same throw · glove turned 60°",
            Trial {
                glove_angle: 60.0_f64.to_radians(),
                ..glove
            },
        ),
        (
            "Same throw · glove turned 70°",
            Trial {
                glove_angle: 70.0_f64.to_radians(),
                ..glove
            },
        ),
        (
            "Runner · accurate read",
            Trial {
                read_error: 0.0,
                ..chase
            },
        ),
        ("Runner · read 50 cm too wide", chase),
        (
            "Same misread · straddle",
            Trial {
                setup: Setup::Straddle,
                ..chase
            },
        ),
        ("Return attempt · ball hits runner", returning),
        (
            "Closer lane · compare play 13",
            Trial {
                runner_lane: 0.25,
                protect_lane: false,
                ..routine
            },
        ),
        (
            "Same lane · heavier runner",
            Trial {
                runner_lane: 0.25,
                runner_mass: 104.,
                protect_lane: false,
                ..routine
            },
        ),
        (
            "Return · closer lane",
            Trial {
                runner_lane: 0.25,
                ..returning
            },
        ),
        (
            "Same arrival · faster runner",
            Trial {
                runner_speed: 6.5,
                runner_distance: 1.995 * 6.5,
                ..returning
            },
        ),
        (
            "Down the line · runner farther back",
            Trial {
                runner_distance: 12.5,
                ..mirrored
            },
        ),
        (
            "Down the line · earlier runner",
            Trial {
                runner_distance: 12.2,
                ..mirrored
            },
        ),
        (
            "Same throw · try to hold first",
            Trial {
                protect_lane: false,
                ..mirrored
            },
        ),
    ]
}

fn main() -> Result<(), String> {
    let recording = std::env::args().any(|arg| arg == "--recording");
    let export = recording || std::env::args().any(|arg| arg == "--json");
    let mut traces = Vec::new();
    if !export {
        println!(
            "Throw                               Old reach   Glove   Offset   Control   Sole gap   With ball   Runner   Call"
        );
        println!(
            "                                                     (cm)      (s)       (cm)     on bag (s)    (s)"
        );
    }
    for (label, trial) in trials() {
        let play = trial
            .run()
            .ok_or_else(|| format!("Invalid throw or stance for {label}"))?;
        if export {
            traces.push(
                trace::trace(label, &trial, &play)
                    .ok_or_else(|| format!("Missing pose for {label}"))?,
            );
        } else {
            let f = play.facts;
            let time = |s: Option<f64>| s.map_or_else(|| "-".to_string(), |v| format!("{v:.3}"));
            let gap = f
                .foot_gap
                .map_or_else(|| "-".to_string(), |v| format!("{:.1}", v * 100.0));
            println!(
                "{label:<36} {:>5}   {:>7}  {:>6.1}   {:>7}    {:>7}    {:>8}   {:>6.3}   {}",
                if f.within_stretch { "in" } else { "out" },
                format!("{:?}", f.contact),
                f.pocket_error * 100.0,
                time(f.control),
                gap,
                time(f.defender_touch),
                f.runner_touch,
                if f.tag.is_some() {
                    "out by tag"
                } else {
                    match (f.out, f.runner_contact.is_some()) {
                        (true, true) => "out on timing",
                        (false, true) => "safe on timing",
                        (true, false) => "out",
                        (false, false) => "safe",
                    }
                }
            );
        }
    }
    if recording {
        println!(
            "{}",
            json!({
                "format":"3d-baseball/play-inspector","version":1,
                "title":"First base · Contact, balance and recovery", "plays":traces,
            })
        );
    } else if export {
        println!("{}", Value::Array(traces));
    }
    Ok(())
}
