use bb_game::game::Game;

#[test]
fn thin_air_and_a_short_porch_beat_the_deep_bay_fence() {
    // Use the official box score, like the park_factors report. Split the
    // seeds across workers to keep the regular workspace test affordable.
    let totals = |index| {
        let workers: Vec<_> = (0..8)
            .map(|start| {
                std::thread::spawn(move || {
                    let (mut runs, mut homers) = (0, 0);
                    for seed in (start..32).step_by(8) {
                        let mut game = Game::with_park(
                            seed,
                            false,
                            &Default::default(),
                            Default::default(),
                            index,
                        );
                        while game.step_pitch().is_some() {}
                        let r = game.finish();
                        assert!(r.complete);
                        for side in bb_stats::box_score(&r.log).unwrap().teams {
                            runs += side.runs;
                            homers += side.hr;
                        }
                    }
                    (runs, homers)
                })
            })
            .collect();
        workers
            .into_iter()
            .map(|w| w.join().unwrap())
            .fold((0, 0), |(r, h), (runs, hr)| (r + runs, h + hr))
    };
    let bay = totals(29);
    // Denver's high wall turns many long drives into doubles. The run
    // advantage survives, but the homer advantage belongs to the short porch.
    let denver = totals(27);
    let porch = totals(1);
    assert!(denver.0 > bay.0, "Denver {denver:?}, bay {bay:?}");
    assert!(
        porch.0 > bay.0 && porch.1 > bay.1,
        "short porch {porch:?}, bay {bay:?}"
    );
}
