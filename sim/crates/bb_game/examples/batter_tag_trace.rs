//! Temporary: one play's batter track and facts. `-- seed play`
use bb_rules::Input;
fn main() {
    let a: Vec<u64> = std::env::args().skip(1).map(|s| s.parse().unwrap()).collect();
    let mut g = bb_game::game::Game::new(a[0], false);
    while let Some(s) = g.step_pitch() {
        if s.play as u64 != a[1] { continue; }
        for f in &s.facts {
            match f {
                Input::GloveSecured { .. } | Input::BallReleasedFromGlove { .. } | Input::TagContact { .. } | Input::BaseTouched { .. } | Input::BaseLeft { .. } | Input::BallTouched { .. } | Input::GloveSecured { .. } => println!("{f:?}"),
                _ => {}
            }
        }
        for (id, tr) in &s.viz.actors {
            if *id == s.batter {
                let v: Vec<String> = tr.iter().step_by(10).map(|(t, p)| format!("{t:.2}:({:.1},{:.1})", p.x, p.y)).collect();
                println!("batter {}", v.join(" "));
            }
        }
        println!("ids: batter {}", s.batter);
        for e in &s.rules_events { println!("EV {e:?}"); }
    }
}
