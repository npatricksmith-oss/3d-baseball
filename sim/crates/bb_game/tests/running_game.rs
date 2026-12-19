//! Check the pitches, replay facts and both log readers against the same game.
use bb_game::{
    game::Game,
    running::{Action, WINDUP_S},
};
use bb_rules::Input;

#[test]
fn pitch_diagnostics_follow_the_log_past_a_pickoff() {
    let mut game = Game::new(5, false);
    let mut indices = Vec::new();
    while let Some(step) = game.step_pitch() {
        indices.push((step.play, step.log_index));
    }
    let result = game.finish();
    let log = bb_schema::log::read(&result.log).unwrap();
    assert!(indices.iter().any(|&(pitch, index)| index > pitch as usize));
    for (pitch, index) in indices {
        let events = log.plays[index].events().unwrap();
        let release = events.iter().find_map(|e| e.body_as_pitch_released()).unwrap();
        assert_eq!(release.pitch_number(), pitch);
    }
}

#[test]
fn running_totals_agree_with_both_readers_and_throws_are_not_pitches() {
    let mut game = Game::new(5, true);
    let mut pitches = 0;
    while let Some(action) = game.step_action() {
        let step = match action {
            Action::ThrowOver(pick) => {
                assert_eq!(pick.before_pitch, pitches);
                continue;
            }
            Action::Pitch(step) => step,
        };
        assert_eq!(step.play, pitches);
        pitches += 1;
        let d = step.viz.delivery;
        assert_eq!(d.set.is_none(), d.runners.iter().all(Option::is_none));
        if let Some(set) = d.set {
            assert!(set < d.commit && d.commit < 0.0);
            for fact in &step.facts {
                if let Input::BaseLeft { t, .. } = fact {
                    assert!(*t >= d.commit);
                }
            }
        } else {
            assert_eq!(d.commit, -WINDUP_S);
        }
    }
    let result = game.finish();
    assert!(result.complete && !result.pickoffs.is_empty());
    let score = bb_stats::box_score(&result.log).unwrap();
    let book = bb_stats::game::game_book(&result.log).unwrap();
    assert_eq!(pitches, result.pitches);
    assert_eq!(score.teams.iter().map(|t| t.pitches_seen).sum::<u32>(), pitches);
    assert_eq!(
        score.teams.iter().map(|t| t.pickoffs).sum::<u32>(),
        result.pickoffs.iter().filter(|p| p.out).count() as u32
    );
    for side in 0..2 {
        let team = &score.teams[side];
        let bat = book.sides[side].batting_total();
        let pit = book.sides[1 - side].pitching_total();
        let totals = (team.sb, team.cs, team.pickoffs);
        assert_eq!(totals, (bat.sb, bat.cs, bat.pickoffs));
        assert_eq!(totals, (pit.sb, pit.cs, pit.pickoffs));
        assert_eq!(team.pitches_seen, pit.pitches);
    }
}
