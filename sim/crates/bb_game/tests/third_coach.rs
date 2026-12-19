//! Exercise the recorded pitch and the headless path without prescribing a result.
use bb_game::{game::Game, live::runner_trace, timeline};
use bb_schema::tl;

#[test]
fn every_third_base_sign_round_trips_without_affecting_play() {
    let mut checked = 0;
    for seed in 0..3 {
        let mut game = Game::new(seed, true);
        let mut plain = Game::new(seed, false);
        while let Some((step, trace)) = runner_trace::capture(|| {
            game.step_pitch()
                .map(|step| (step, runner_trace::take_decisions()))
        })
        .0
        {
            let other = plain.step_pitch().unwrap();
            assert_eq!(step.facts, other.facts);
            let signs: Vec<_> = trace.iter().filter(|d| d.advice.is_some()).collect();
            if signs.is_empty() {
                assert!(step.viz.home_decisions.is_empty());
                continue;
            }
            checked += signs.len();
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
        }
        assert!(plain.step_pitch().is_none());
    }
    assert!(checked > 0, "no third-base coaching decisions");
}
