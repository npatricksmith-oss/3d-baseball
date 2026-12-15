//! Substitutions, bullpens and fatigue in whole games (PLAN M6; rules-spec §9, §10.6–§10.7;
//! agent-models §2.5).

use bb_game::game::{Game, GameResult, simulate_game};
use bb_rules::Event;

fn play(mut g: Game) -> GameResult {
    while g.step_pitch().is_some() {}
    g.finish()
}

/// Both managers use their bullpens; every batch they make is legal; the box score's pitcher
/// lines add up to the game (rules-spec §11 I4, I5, I6, I12).
#[test]
fn managed_games_use_the_bullpen_and_the_pitcher_lines_add_up() {
    let mut relieved = 0;
    for seed in 0..8u64 {
        let r = simulate_game(seed);
        assert!(r.complete, "seed {seed}");
        assert!(!r.warnings.iter().any(|w| *w == "manager_batch_refused" || *w == "lineup_incomplete"), "seed {seed}: {:?}", r.warnings);
        let b = bb_stats::box_score(&r.log).unwrap();
        let (mut wins, mut losses) = (0, 0);
        for side in 0..2 {
            let lines = &b.pitching[side];
            relieved += lines.len() - 1;
            // The game's own record of who pitched agrees with the log's.
            let ids: Vec<u32> = lines.iter().map(|l| l.player_id).collect();
            let game: Vec<u32> = r.pitchers[side].iter().map(|w| w.player_id).collect();
            assert_eq!(ids, game, "seed {seed} side {side}");
            assert!(lines[0].starter && lines.iter().skip(1).all(|l| !l.starter));
            // I4: outs; I5: batters faced; I6: runs; pitches.
            let outs: u32 = b.outs_by_half.iter().skip(1 - side).step_by(2).sum();
            assert_eq!(lines.iter().map(|l| l.outs).sum::<u32>(), outs, "seed {seed}");
            assert_eq!(lines.iter().map(|l| l.bf).sum::<u32>(), b.teams[1 - side].pa, "seed {seed}");
            assert_eq!(lines.iter().map(|l| l.r).sum::<u32>(), b.teams[1 - side].runs, "seed {seed}");
            assert_eq!(lines.iter().map(|l| l.k).sum::<u32>(), b.teams[1 - side].k);
            assert_eq!(lines.iter().map(|l| l.bb).sum::<u32>(), b.teams[1 - side].bb);
            assert_eq!(lines.iter().map(|l| l.h).sum::<u32>(), b.teams[1 - side].h);
            assert_eq!(lines.iter().map(|l| l.pitches).sum::<u32>(), r.pitchers[side].iter().map(|w| w.pitches).sum::<u32>());
            assert!(lines.iter().all(|l| l.inherited_scored <= l.inherited));
            wins += lines.iter().filter(|l| l.decision == 'W').count();
            losses += lines.iter().filter(|l| l.decision == 'L').count();
            assert!(lines.iter().filter(|l| l.decision == 'S').count() <= 1);
        }
        // I12: one win and one loss a game, on opposite sides.
        assert_eq!((wins, losses), (1, 1), "seed {seed}");
        let winner = usize::from(r.runs[1] > r.runs[0]);
        assert!(b.pitching[winner].iter().any(|l| l.decision == 'W'));
        assert!(b.pitching[1 - winner].iter().any(|l| l.decision == 'L'));
    }
    assert!(relieved >= 8 * 2 * 2, "only {relieved} relievers in 8 games");
}

/// The manager pulls a tiring starter, and a reliever finishes his inning (D17): no reliever
/// leaves the mound before three batters unless the half-inning ended.
#[test]
fn starters_come_out_and_relievers_honor_the_three_batter_minimum() {
    for seed in 10..16u64 {
        let r = simulate_game(seed);
        for side in 0..2 {
            let start = &r.pitchers[side][0];
            assert!(start.pitches <= bb_game::manager::STARTER_PITCHES + 8, "seed {seed}: starter threw {}", start.pitches);
        }
        // From the events: a reliever who is replaced has faced three batters since he came
        // in, or a half-inning has ended since.
        let mut fielding = 1usize;
        let mut faced = [0u32; 2];
        let mut half_done = [false; 2];
        let mut relief = [false; 2];
        for e in &r.events {
            match e {
                Event::HalfInningStarted { half, .. } => fielding = 1 - half.batting(),
                Event::PlateAppearanceEnded { .. } => faced[fielding] += 1,
                Event::HalfInningEnded { .. } => half_done[fielding] = true,
                Event::Substitution { side, pitching_change: true, .. } => {
                    let s = *side as usize;
                    if relief[s] {
                        assert!(faced[s] >= 3 || half_done[s], "seed {seed}: a reliever left after {} batters", faced[s]);
                    }
                    relief[s] = true;
                    faced[s] = 0;
                    half_done[s] = false;
                }
                _ => {}
            }
        }
        // Every pitching change names a player who had not pitched before.
        let mut seen = std::collections::BTreeSet::new();
        for e in &r.events {
            if let Event::Substitution { in_player, pitching_change: true, .. } = e {
                assert!(seen.insert(*in_player), "seed {seed}: {in_player} pitched twice");
            }
        }
    }
}

/// Fatigue (agent-models §2.5): with nobody to relieve him, a starter's fastball is slower
/// late in the game than early.
#[test]
fn a_starter_left_in_slows_down() {
    let (mut early, mut late) = (Vec::new(), Vec::new());
    for seed in 0..4u64 {
        let mut g = Game::new(seed, false).without_manager();
        let mut n = [0u32; 2];
        while let Some(step) = g.step_pitch() {
            let fside = 1 - usize::from(step.batter >> 8 == 1);
            n[fside] += 1;
            if step.record.ty == bb_observe::PitchType::FourSeam {
                let v = step.record.release.v.norm();
                if n[fside] <= 40 {
                    early.push(v);
                } else if n[fside] >= 120 {
                    late.push(v);
                }
            }
        }
        let r = g.finish();
        assert!(r.pitchers.iter().all(|p| p.len() == 1), "no manager, no change");
    }
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len().max(1) as f64;
    assert!(late.len() > 10 && early.len() > 10);
    let drop_mph = (mean(&early) - mean(&late)) / 0.44704;
    assert!(drop_mph > 0.8, "fastball {drop_mph:.2} mph slower late");
}

/// A game without managers changes nobody, and two runs of one seed are one game.
#[test]
fn managed_games_are_deterministic() {
    let a = simulate_game(21);
    let b = simulate_game(21);
    assert_eq!(a.digest, b.digest);
    assert!(a.substitutions > 0);
    let c = play(Game::new(21, false).without_manager());
    assert_eq!(c.substitutions, 0);
}
