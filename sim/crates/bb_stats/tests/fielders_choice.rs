//! End-to-end check of the scorer, box score and game lab, seeds 0 through 299.
//! Run with --nocapture for rates. See docs/stats-engine-spec.md for the MLB sample.
use bb_game::game::Game;
use bb_rules::{Event, OutKind};
use bb_stats::{box_score, scorer::Outcome};

#[derive(Default)]
struct Counts {
    pa: u32,
    fc: u32,
    forces: u32,
    ground: u32,
    ground_fc: u32,
    singles_on_tags_at_third: u32,
}

#[test]
fn fielders_choice_rates() {
    const GAMES: u64 = 300;
    let games: Vec<_> = std::thread::scope(|s| {
        let workers: Vec<_> = (0..4)
            .map(|worker| {
                s.spawn(move || {
                    (worker..GAMES)
                        .step_by(4)
                        .map(count_game)
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|w| w.join().unwrap())
            .collect()
    });
    let sum = |f: fn(&Counts) -> u32| games.iter().map(f).sum::<u32>();
    let pa = sum(|c| c.pa);
    let fc = sum(|c| c.fc);
    let forces = sum(|c| c.forces);
    let ground = sum(|c| c.ground);
    let ground_fc = sum(|c| c.ground_fc);
    assert!(
        sum(|c| c.singles_on_tags_at_third) > 0,
        "no runner from first tagged at third with the batter reaching second"
    );
    let per_team = fc as f64 / (2 * GAMES) as f64;
    let per_100 = 100.0 * fc as f64 / pa as f64;
    let ground_pct = 100.0 * ground_fc as f64 / ground as f64;
    println!(
        "{GAMES} games, {fc} FC ({forces} forces), {pa} PA, {ground_fc}/{ground} ground balls"
    );
    println!(
        "{per_team:.3} FC/team-game, {per_100:.3} FC/100 PA, {ground_pct:.2}% of ground balls"
    );
    println!(
        "MLB 2023 (Rocky, including forces with batter safe): about 0.89/team-game, 2.3/100 PA"
    );
    println!(
        "Retrosheet 2023, recorded batter advances on FC or force: 0.88, 2.33, 7.92% of ground balls"
    );
    println!(
        "Excluding errors, sacrifices, multiple outs, batter outs and half-inning finales: 0.53, 1.39, 4.69%"
    );
    // Allow for sampling, scoring conventions and the sim's mix of balls in play.
    assert!((0.4..=1.4).contains(&per_team), "{per_team}");
    assert!((1.0..=3.6).contains(&per_100), "{per_100}");
    assert!((2.0..=12.0).contains(&ground_pct), "{ground_pct}");
}

fn count_game(seed: u64) -> Counts {
    let mut game = Game::new(seed, false);
    let mut c = Counts::default();
    let mut choices = Vec::new();
    while let Some(step) = game.step_pitch() {
        let first = step.viz.delivery.runners[0];
        let Some(ruling) = step.scorer_ruling else {
            continue;
        };
        c.pa += 1;
        // 9.06(b): even reaching second earns only a single when the runner
        // from first is tagged out at third. Select by the play, before scoring.
        if step.rules_events.iter().any(|e| {
            matches!(e,
            Event::RunnerOut { runner, base: 3, kind: OutKind::Tag } if Some(*runner) == first)
        }) && step.rules_events.iter().any(|e| {
            matches!(e,
                Event::RunnerAdvanced { runner, to: 2, .. } if *runner == step.batter)
        }) {
            assert_eq!(ruling.outcome, Outcome::Hit(1), "{:?}", step.rules_events);
            c.singles_on_tags_at_third += 1;
        }
        let force = step.rules_events.iter().any(|e| {
            matches!(e,
            Event::RunnerOut { runner, kind: OutKind::Force, .. } if *runner != ruling.batter)
        });
        let caption = bb_game::describe::describe_scored(
            step.record.call,
            step.record.batted.map(|b| b.1.to_degrees()),
            &step.rules_events,
            &step.facts,
            None,
            Some(ruling),
        );
        let choice = ruling.outcome == Outcome::FieldersChoice;
        assert_eq!(
            caption.contains("fielder's choice"),
            choice && !force,
            "seed {seed} play {}: {caption}",
            step.play
        );
        if choice && force {
            assert!(
                caption.contains("Force out at") && caption.contains("batter safe at first"),
                "{caption}"
            );
        }
        if force {
            assert!(
                !matches!(ruling.outcome, Outcome::Hit(_)),
                "seed {seed} play {}",
                step.play
            );
        }
        if ruling.outcome == Outcome::FieldersChoice {
            assert!(
                !step.rules_events.iter().any(|e| matches!(e,
                Event::RunnerOut { runner, .. } if *runner == ruling.batter)),
                "seed {seed} play {}",
                step.play
            );
            choices.push((step.log_index, ruling.batter));
            c.fc += 1;
            c.forces += u32::from(force);
        }
    }
    let result = game.finish();
    assert!(result.complete);
    assert_eq!(c.pa, result.pa);
    // Check the underlying evidence independently of the scorer's label.
    let log = bb_schema::log::read(&result.log).unwrap();
    for (play, batter) in choices {
        let events = log.plays[play].events().unwrap();
        let evidence = events
            .iter()
            .find_map(|e| e.body_as_scorer_evidence())
            .unwrap();
        let ahead = |id| {
            evidence
                .runners()
                .unwrap()
                .iter()
                .any(|r| r.agent() == id && r.base() > 0)
        };
        let retired = events
            .iter()
            .filter_map(|e| e.body_as_runner_out())
            .any(|o| ahead(o.runner()));
        let threw = evidence
            .throws()
            .unwrap()
            .iter()
            .any(|t| t.attempted_out() && ahead(t.runner()));
        let carried = evidence
            .carries()
            .unwrap()
            .iter()
            .any(|c| ahead(c.runner()));
        assert_eq!(batter, evidence.batter());
        assert!(
            retired || threw || carried,
            "no other target, seed {seed} play {play}"
        );
    }
    let score = box_score(&result.log).unwrap();
    let book = bb_stats::game::game_book(&result.log).unwrap();
    for (side, team) in score.teams.iter().enumerate() {
        assert_eq!(team.fc, book.sides[side].batting_total().fc, "seed {seed}");
    }
    assert_eq!(
        c.fc,
        score.teams.iter().map(|t| t.fc).sum::<u32>(),
        "seed {seed}"
    );
    assert_eq!(
        c.fc,
        score.batting.iter().flatten().map(|b| b.fc).sum::<u32>(),
        "seed {seed}"
    );
    assert_eq!(
        c.fc,
        result
            .bip_detail
            .iter()
            .filter(|b| b.fielders_choice())
            .count() as u32
    );
    for b in result
        .bip_detail
        .iter()
        .filter(|b| b.launch_rad.to_degrees() < 10.0)
    {
        c.ground += 1;
        c.ground_fc += u32::from(b.fielders_choice());
    }
    c
}
