//! Check every decision in the sample, including repeat looks at the same runner.
use bb_game::{game::Game, live::runner_trace, timeline};
use bb_schema::tl;

#[test]
fn third_coach_round_trip_and_recording_parity() {
    let mut signs = [0; 2];
    let mut overrides = 0;
    // A runner overrules the coach about once in three or four games. Play three games, and
    // more until one has.
    for seed in 0..60 {
        if seed >= 3 && overrides > 0 && signs.iter().all(|&n| n > 0) {
            break;
        }
        let mut game = Game::new(seed, true);
        let mut plain = Game::new(seed, false);
        loop {
            let ((step, trace), _) =
                runner_trace::capture(|| (game.step_pitch(), runner_trace::take_decisions()));
            let other = plain.step_pitch();
            let Some(step) = step else {
                assert!(other.is_none());
                break;
            };
            let other = other.unwrap();
            assert_eq!(step.facts, other.facts);
            let decisions: Vec<_> = trace.iter().filter(|d| d.advice.is_some()).collect();
            assert_eq!(decisions.len(), step.viz.home_decisions.len());
            if decisions.is_empty() {
                continue;
            }
            let bytes = timeline::encode(&step, &game.st, &game.rosters);
            let tl = flatbuffers::root::<tl::PlayTimeline>(&bytes).unwrap();
            // The first-base coach's sign and its answer follow the third-base coach's rows.
            let rows: Vec<_> = tl
                .beliefs()
                .unwrap()
                .runners()
                .unwrap()
                .iter()
                .filter(|r| matches!(r.coach_signal(), 1 | 2))
                .collect();
            assert_eq!(rows.len(), decisions.len());
            for (row, d) in rows.iter().zip(decisions) {
                let a = d.advice.unwrap();
                signs[usize::from(a.go)] += 1;
                overrides += usize::from(a.go != d.go);
                assert_eq!(d.next, 4);
                assert!(!d.between);
                assert_eq!(a.available_at, d.t);
                assert_eq!(row.t(), d.t as f32);
                assert_eq!(row.agent(), d.runner);
                assert_eq!(row.option(), 1 + u8::from(d.go));
                assert_eq!(row.coach_signal(), 1 + u8::from(a.go));
                assert_eq!(row.margin_s(), (d.t_ball - d.t_self + d.noise) as f32);
            }
        }
    }
    assert!(
        signs.iter().all(|&n| n > 0),
        "missing stop or go: {signs:?}"
    );
    assert!(overrides > 0, "no runner waved off the coach");
}
