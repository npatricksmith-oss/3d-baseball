use bb_game::game::Game;

#[test]
fn thin_air_and_a_short_porch_beat_the_deep_bay_fence() {
    let totals = |index| {
        let mut runs = 0;
        let mut homers = 0;
        for seed in 0..32 {
            let mut game = Game::with_park(seed, false, &Default::default(), Default::default(), index);
            while game.step_pitch().is_some() {}
            let r = game.finish();
            runs += r.runs.iter().sum::<u16>();
            homers += r.hr;
        }
        (runs, homers)
    };
    let bay = totals(29);
    for index in [27, 1] {
        let park = totals(index);
        assert!(park.0 > bay.0 && park.1 > bay.1, "park {index} {park:?}, bay {bay:?}");
    }
}
