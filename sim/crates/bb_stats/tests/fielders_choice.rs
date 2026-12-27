//! End-to-end check of the scorer, box score and game lab, seeds 0 through 299.
//! Run with --nocapture for rates. See docs/stats-engine-spec.md for the MLB sample.
use bb_game::game::Game;
use bb_rules::{Event, OutKind};
use bb_stats::{box_score, scorer::Outcome};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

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
    // About one game in 100 to 200 has this play, so look further when these games have none.
    assert!(
        sum(|c| c.singles_on_tags_at_third) > 0 || single_on_a_tag_at_third(GAMES..1500),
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

/// 9.06(b): even reaching second earns only a single when the runner from first is tagged
/// out at third. Selects by the play, before scoring.
fn tagged_at_third_with_batter_on_second(
    events: &[Event],
    first: Option<u16>,
    batter: u16,
) -> bool {
    events.iter().any(|e| {
        matches!(e,
            Event::RunnerOut { runner, base: 3, kind: OutKind::Tag } if Some(*runner) == first)
    }) && events
        .iter()
        .any(|e| matches!(e, Event::RunnerAdvanced { runner, to: 2, .. } if *runner == batter))
}

/// Plays `seeds` until a game has that play, and checks that it is scored a single.
fn single_on_a_tag_at_third(seeds: std::ops::Range<u64>) -> bool {
    let next = AtomicU64::new(seeds.start);
    let found = AtomicBool::new(false);
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                while !found.load(Relaxed) {
                    let seed = next.fetch_add(1, Relaxed);
                    if seed >= seeds.end {
                        break;
                    }
                    let mut game = Game::new(seed, false);
                    while let Some(step) = game.step_pitch() {
                        let first = step.viz.delivery.runners[0];
                        if !tagged_at_third_with_batter_on_second(
                            &step.rules_events,
                            first,
                            step.batter,
                        ) {
                            continue;
                        }
                        let outcome = step.scorer_ruling.map(|r| r.outcome);
                        // `count_game` checks these against the log.
                        if outcome == Some(Outcome::ReachedOnError) {
                            continue;
                        }
                        assert_eq!(outcome, Some(Outcome::Hit(1)), "seed {seed}");
                        found.store(true, Relaxed);
                    }
                }
            });
        }
    });
    found.load(Relaxed)
}

fn count_game(seed: u64) -> Counts {
    let mut game = Game::new(seed, false);
    let mut c = Counts::default();
    let mut choices = Vec::new();
    let mut reached_on_errors = Vec::new();
    while let Some(step) = game.step_pitch() {
        let first = step.viz.delivery.runners[0];
        let Some(ruling) = step.scorer_ruling else {
            continue;
        };
        c.pa += 1;
        if tagged_at_third_with_batter_on_second(&step.rules_events, first, step.batter) {
            // No hit when a fielder dropped the ball that would have put the batter out.
            if ruling.outcome == Outcome::ReachedOnError {
                reached_on_errors.push((step.log_index, ruling.batter));
            } else {
                assert_eq!(ruling.outcome, Outcome::Hit(1), "{:?}", step.rules_events);
                c.singles_on_tags_at_third += 1;
            }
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
    for (play, batter) in reached_on_errors {
        let errors = bb_stats::errors::fielding_errors(log.plays[play]);
        let kept_from_first = |e: &bb_stats::errors::FieldingError| {
            e.lost_out
                .is_some_and(|(id, base)| id == batter && base <= 1)
        };
        assert!(
            errors.iter().any(kept_from_first),
            "seed {seed}: {errors:?}"
        );
    }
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
