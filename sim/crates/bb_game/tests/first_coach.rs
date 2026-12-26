//! The first-base coach's sign in whole games: in the recording, before the batter reaches the
//! bag, with the batter's own choice beside it, and without a change to the game (#262).
use bb_game::{game::Game, timeline};
use bb_schema::tl;

#[test]
fn first_coach_sign_and_the_batters_choice_are_recorded() {
    let mut signs = [0; 2];
    let mut choices = 0;
    // About seven signs a game, and one or two for second.
    for seed in 0..40 {
        if seed >= 2 && choices > 0 && signs.iter().all(|&n| n > 0) {
            break;
        }
        let mut game = Game::new(seed, true);
        let mut plain = Game::new(seed, false);
        while let Some(step) = game.step_pitch() {
            let other = plain.step_pitch().unwrap();
            assert_eq!(step.facts, other.facts);
            assert!(other.viz.first_sign.is_none(), "only a recording has it");
            let Some(sign) = step.viz.first_sign else {
                continue;
            };
            assert_eq!(sign.runner, step.batter);
            signs[usize::from(sign.go)] += 1;
            let bytes = timeline::encode(&step, &game.st, &game.rosters);
            let tl = flatbuffers::root::<tl::PlayTimeline>(&bytes).unwrap();
            let rows: Vec<_> = tl.beliefs().unwrap().runners().unwrap().iter().collect();
            let at = rows.iter().position(|r| r.coach_signal() > 2).unwrap();
            let row = rows[at];
            assert_eq!(row.coach_signal(), 3 + u8::from(sign.go));
            assert_eq!(
                (row.t(), row.agent(), row.option()),
                (sign.at as f32, sign.runner, 0)
            );
            match sign.choice {
                Some((t, go, margin)) => {
                    choices += 1;
                    assert!(t > sign.at, "the sign comes before the bag");
                    let row = rows[at + 1];
                    assert_eq!((row.coach_signal(), row.option()), (0, 1 + u8::from(go)));
                    assert_eq!((row.t(), row.margin_s()), (t as f32, margin as f32));
                }
                None => assert_eq!(rows.len(), at + 1),
            }
        }
        assert!(plain.step_pitch().is_none());
    }
    assert!(
        signs.iter().all(|&n| n > 0),
        "missing round or go: {signs:?}"
    );
    assert!(choices > 0, "no batter reached first after a sign");
}
