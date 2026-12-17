//! Exercise the recorded pitch and the headless path without prescribing a result.
use bb_game::{game::Game, live::runner_trace, timeline};
use bb_schema::tl;

#[test]
fn third_coach_round_trip_and_recording_parity() {
    let mut game = Game::new(7855, true);
    let mut plain = Game::new(7855, false);
    loop {
        let ((step, trace), _) = runner_trace::capture(|| {
            let step = game.step_pitch().expect("seed 7855 must include advice from third");
            (step, runner_trace::take_decisions())
        });
        let other = plain.step_pitch().unwrap();
        assert_eq!(step.facts, other.facts);
        // Find the first sign in the seeded game. Throws over and changed
        // running times move the play that gives the coach a decision.
        let signs: Vec<_> = trace.iter().filter(|d| d.advice.is_some()).collect();
        if signs.is_empty() {
            continue;
        }
        let bytes = timeline::encode(&step, &game.st, &game.rosters);
        let tl = flatbuffers::root::<tl::PlayTimeline>(&bytes).unwrap();
        let rows = tl.beliefs().unwrap().runners().unwrap();
        assert_eq!(rows.len(), signs.len());
        for (row, d) in rows.iter().zip(signs) {
            let a = d.advice.unwrap();
            assert_eq!(d.next, 4);
            assert!(!d.between);
            assert_eq!(a.available_at, d.t);
            assert_eq!(row.t(), d.t as f32);
            assert_eq!(row.agent(), d.runner);
            assert_eq!(row.option(), 1 + u8::from(d.go));
            assert_eq!(row.coach_signal(), 1 + u8::from(a.go));
            assert_eq!(row.margin_s(), (d.t_ball - d.t_self + d.noise) as f32);
        }
        break;
    }
}
