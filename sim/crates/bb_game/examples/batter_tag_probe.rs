//! Temporary: where batter-runners are tagged out. `-- games first`
use bb_rules::{Event, Input};
fn main() {
    let a: Vec<u64> = std::env::args().skip(1).map(|s| s.parse().unwrap()).collect();
    for seed in a[1]..a[1] + a[0] {
        let mut g = bb_game::game::Game::new(seed, false);
        while let Some(s) = g.step_pitch() {
            for e in &s.rules_events {
                if let Event::RunnerOut { runner, base, kind } = e {
                    if *runner == s.batter && matches!(kind, bb_rules::OutKind::Tag) {
                        let tc = s.facts.iter().find_map(|f| match f { Input::BatContact { t } => Some(*t), _ => None }).unwrap_or(0.0);
                        let tag = s.facts.iter().rev().find_map(|f| match f { Input::TagContact { t, runner: r, .. } if r == runner => Some(*t), _ => None }).unwrap_or(0.0);
                        let sec = s.facts.iter().find_map(|f| match f { Input::GloveSecured { x, y, .. } => Some((x * x + y * y).sqrt()), _ => None }).unwrap_or(0.0);
                        println!("TAG {seed} {} base {:?} t_tag {:.2} first_secure_dist {:.0}", s.play, base, tag - tc, sec);
                    }
                }
            }
        }
    }
}
