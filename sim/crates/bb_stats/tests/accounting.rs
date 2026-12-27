//! Accounting identities over real games (rules-spec §11), computed only from event logs.

use bb_game::game::simulate_game;
use bb_stats::box_score;

#[test]
fn identities_hold_over_many_games() {
    let games: Vec<_> = std::thread::scope(|s| {
        let hs: Vec<_> = (0..8u64).map(|k| s.spawn(move || (0..10u64).map(|i| simulate_game(1000 + k * 10 + i)).collect::<Vec<_>>())).collect();
        hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    for g in &games {
        let b = box_score(&g.log).expect("log verifies");
        // Runs from RunScored events = linescore sums = final score = the sim's own tally.
        let (fa, fh) = b.final_score.expect("game ended");
        assert_eq!((b.teams[0].runs, b.teams[1].runs), (fa, fh));
        assert_eq!(b.linescore[0].iter().sum::<u32>(), fa);
        assert_eq!(b.linescore[1].iter().sum::<u32>(), fh);
        assert_eq!((fa as u16, fh as u16), (g.runs[0], g.runs[1]));
        // Every completed half-inning has exactly three outs; the last may end early
        // (walk-off, or the home team not batting is simply absent).
        let n = b.outs_by_half.len();
        for (i, &o) in b.outs_by_half.iter().enumerate() {
            if i + 1 < n {
                assert_eq!(o, 3, "half-inning {i} had {o} outs");
            } else {
                assert!(o <= 3);
            }
        }
        // The engine's own count in the log agrees with the scorer's, half by half (the scorer
        // recomputes from the events; the field is the engine's claim, rules-spec §4.1).
        for (i, (s, e)) in b.lob_by_half.iter().zip(&b.engine_lob_by_half).enumerate() {
            if let Some(e) = e { assert_eq!(s, e, "half-inning {i}: scorer LOB {s}, engine {e}"); }
        }
        // PA = K + BB + HBP + HR + batted balls; PA matches the sim's own count.
        for (side, t) in b.teams.iter().enumerate() {
            assert_eq!(t.pa, t.k + t.bb + t.hbp + t.hr + t.batted);
            assert_eq!(t.pa, t.ab + t.bb + t.hbp + t.sf + t.sh, "I2 seed side {side}");
            let outs = b.outs_by_half.iter().skip(side).step_by(2).sum::<u32>();
            // I1 in its own words (rules-spec §11): AB + BB + HBP + SH + SF = R + LOB + opposing
            // putouts. (LOB is every runner who reached and neither scored nor was out, wherever he
            // is at the third out, the batter-runner included: OBR 9.02(g).)
            assert_eq!(t.ab + t.bb + t.hbp + t.sh + t.sf, t.runs + t.left_on_base + outs, "I1 seed side {side}, line {t:?}");
            // Review P2-4: facts the scorer's own arithmetic cannot make true by itself.
            assert!(t.rbi <= t.runs, "more RBI than runs, side {side}");
            assert!(t.rbi >= t.hr, "a home run drives in at least the batter, side {side}");
            assert!(t.sf <= t.rbi, "every sacrifice fly is an RBI, side {side}");
            assert!(t.h <= t.ab && t.hr <= t.h && t.doubles + t.triples + t.hr <= t.h);
            assert_eq!(t.h, t.singles + t.doubles + t.triples + t.hr, "I7");
            assert_eq!(t.undetermined, 0, "unresolved rulings, side {side}");
        }
        assert_eq!(b.teams[0].pa + b.teams[1].pa, g.pa);
        // Pitches seen = log records.
        assert_eq!(b.teams[0].pitches_seen + b.teams[1].pitches_seen, g.pitches);
        // No ties, and the winner is consistent with the game-end rules.
        assert_ne!(fa, fh);
        assert!(b.innings >= 9);
    }
}

/// Per-player batting lines (data-formats §2.4): the names come from the log's header, and
/// the lines obey what a batting order forces, whatever happened in the game.
#[test]
fn batting_lines_name_the_roster_and_follow_the_order() {
    let (mut walk_offs, mut extras) = (0, 0);
    // Forty games, and on until both awkward endings have been seen (a walk-off comes in
    // about one game in ten, so forty can miss it; capped at 200).
    for seed in 0..200u64 {
        if seed >= 40 && walk_offs >= 1 && extras >= 1 {
            break;
        }
        let g = simulate_game(seed);
        let b = box_score(&g.log).expect("log verifies");
        walk_offs += g.walk_off as u32;
        extras += (g.innings > 9) as u32;
        let rosters = bb_game::roster::Rosters::generate(seed);
        for side in 0..2 {
            let lines = &b.batting[side];
            let want = rosters.teams[side].batting_order();
            // The nine starters in order, each followed by anyone who batted in his slot
            // after him (pinch hitters, runners, relievers; rules-spec §9).
            assert!(lines.windows(2).all(|w| w[0].batting_order <= w[1].batting_order));
            let starters: Vec<&bb_stats::BatterLine> = (1..=9u8).map(|k| lines.iter().find(|l| l.batting_order == k).expect("every slot")).collect();
            for (slot, (l, p)) in starters.iter().zip(want).enumerate() {
                assert_eq!((l.batting_order as usize, l.name.as_str(), l.family.as_str(), l.number, l.position), (slot + 1, format!("{} {}", p.given, p.family).as_str(), p.family, p.number, p.position));
                assert_eq!(l.position_code(), ["P", "C", "1B", "2B", "3B", "SS", "LF", "CF", "RF"][p.position as usize - 1]);
            }
            for l in lines {
                assert_eq!(l.pa, l.k + l.bb + l.hbp + l.hr + l.batted);
                assert!(!l.name.is_empty() && l.player_id != 0);
            }
            // The order goes round: nobody bats again until the other eight have, so a slot's
            // plate appearances never rise down the order and differ by at most one.
            let slot_pa: Vec<u32> = (1..=9u8).map(|k| lines.iter().filter(|l| l.batting_order == k).map(|l| l.pa).sum()).collect();
            for w in slot_pa.windows(2) {
                assert!(w[0] >= w[1], "seed {seed}: {slot_pa:?}");
            }
            assert!(slot_pa[0] - slot_pa[8] <= 1);
            // Each slot's lines against the sim's own rules events, counted by the id on the
            // event (its high byte is the side, its low byte the batting slot), not by which
            // half-inning the box score thinks it is: a run credited to a teammate, or to the
            // other side across a half-inning change or a walk-off, shows here.
            for k in 1..=9u8 {
                let slot_id = ((side as u16) << 8) | k as u16;
                let of_slot: Vec<&bb_stats::BatterLine> = lines.iter().filter(|l| l.batting_order == k).collect();
                let runs = g.events.iter().filter(|e| matches!(e, bb_rules::Event::RunScored { runner } if *runner == slot_id)).count() as u32;
                let pa = g.events.iter().filter(|e| matches!(e, bb_rules::Event::PlateAppearanceEnded { batter, .. } if *batter == slot_id)).count() as u32;
                let hr = g.events.iter().filter(|e| matches!(e, bb_rules::Event::PlateAppearanceEnded { batter, result: bb_rules::PaResult::HomeRun } if *batter == slot_id)).count() as u32;
                assert!(of_slot.iter().all(|l| l.agent == slot_id));
                assert_eq!((of_slot.iter().map(|l| l.runs).sum::<u32>(), of_slot.iter().map(|l| l.pa).sum::<u32>()), (runs, pa), "seed {seed} slot {k}");
                assert!(of_slot.iter().map(|l| l.hr).sum::<u32>() >= hr, "inside-the-park HR also count");
                for l in &of_slot {
                    assert_eq!(l.pa, l.ab + l.bb + l.hbp + l.sf + l.sh);
                }
            }
            // The players' lines add up to the team's.
            let t = &b.teams[side];
            let sum = |f: fn(&bb_stats::BatterLine) -> u32| lines.iter().map(f).sum::<u32>();
            assert_eq!((sum(|l| l.pa), sum(|l| l.runs), sum(|l| l.k), sum(|l| l.bb), sum(|l| l.hbp), sum(|l| l.hr), sum(|l| l.batted)), (t.pa, t.runs, t.k, t.bb, t.hbp, t.hr, t.batted), "seed {seed} side {side}");
            assert_eq!((sum(|l| l.ab), sum(|l| l.h), sum(|l| l.singles), sum(|l| l.doubles), sum(|l| l.triples), sum(|l| l.rbi), sum(|l| l.sf)), (t.ab, t.h, t.singles, t.doubles, t.triples, t.rbi, t.sf));
        }
    }
    // The games include the awkward endings.
    assert!(walk_offs >= 1 && extras >= 1, "{walk_offs} walk-offs, {extras} extra-inning games");
}

/// Log-only checks for the pitch and pitcher accounting identities. There is one pitcher
/// per team today; the pitcher on the deciding pitch is charged with that PA and its outs.
#[test]
fn pitch_and_pitcher_accounting_over_games() {
    use bb_schema::{ev, log};
    for seed in 0..40 {
        let game = simulate_game(seed);
        let b = box_score(&game.log).unwrap();
        let view = log::read(&game.log).unwrap();
        let mut batting_side = 0usize;
        let mut faced = [0u32; 2];
        let mut pitcher_outs = [0u32; 2];
        let mut pitches = [0u32; 2];
        let mut classified = [0u32; 2];
        for play in &view.plays {
            let events = play.events().unwrap();
            // A throw over can finish an inning. It still counts toward
            // the pitcher's outs, but has no released pitch or pitch call.
            let pitch = events.iter().find_map(|e| e.body_as_pitch_released());
            let arm = match pitch {
                Some(p) => p.pitcher(),
                None => {
                    let t = events.iter().find_map(|e| e.body_as_throw()).expect("pickoff throw");
                    assert_eq!(t.thrower() & 0x7f, 1);
                    assert!(!events.iter().any(|e| e.body_as_pitch_result().is_some()));
                    t.thrower()
                }
            };
            let defense = (arm >> 8) as usize;
            assert!(defense < 2);
            pitches[defense] += u32::from(pitch.is_some());
            for e in events.iter() {
                match e.body_type() {
                    ev::EventBody::HalfInningStarted => batting_side = usize::from(e.body_as_half_inning_started().unwrap().half() == ev::HalfInning::Bottom),
                    ev::EventBody::PitchResult => {
                        let outcome = e.body_as_pitch_result().unwrap().outcome();
                        assert!(matches!(
                            outcome,
                            ev::PitchOutcome::Ball
                                | ev::PitchOutcome::CalledStrike
                                | ev::PitchOutcome::SwingingStrike
                                | ev::PitchOutcome::Foul
                                | ev::PitchOutcome::FoulTip
                                | ev::PitchOutcome::FoulBunt
                                | ev::PitchOutcome::MissedBunt
                                | ev::PitchOutcome::InPlay
                                | ev::PitchOutcome::HitByPitch
                        ));
                        classified[defense] += 1;
                    }
                    ev::EventBody::RunnerOut => { assert_eq!(defense, 1 - batting_side); pitcher_outs[defense] += 1; }
                    ev::EventBody::PlateAppearanceEnded => { assert_eq!(defense, 1 - batting_side); faced[defense] += 1; }
                    _ => {}
                }
            }
        }
        assert_eq!(pitches.iter().sum::<u32>(), game.pitches);
        assert_eq!(view.plays.len(), game.pitches as usize + game.pickoffs.len());
        for defense in 0..2 {
            // I4: IP in outs equals putouts; I5: batters faced equals opponent PAs.
            let expected_outs = b.outs_by_half.iter().skip(1 - defense).step_by(2).sum::<u32>();
            assert_eq!(pitcher_outs[defense], expected_outs, "I4 seed {seed}");
            assert_eq!(faced[defense], b.teams[1 - defense].pa, "I5 seed {seed}");
            // I8: exactly one known outcome for each released pitch (HBP included).
            assert_eq!(pitches[defense], classified[defense], "I8 seed {seed}");
        }
    }
}

/// I10: every runner entering a live ball is accounted for once as retired, scored, or
/// still live at the end of that play; a terminal event may not be duplicated.
#[test]
fn live_ball_runner_terminal_events_are_disjoint() {
    use std::collections::BTreeSet;
    use bb_schema::log;
    for seed in 0..40 {
        let game = simulate_game(seed);
        let view = log::read(&game.log).unwrap();
        for play in &view.plays {
            let events = play.events().unwrap();
            let Some(evidence) = events.iter().find_map(|e| e.body_as_scorer_evidence()) else { continue };
            // A foul ball that continues the PA does not complete a runner accounting cycle.
            if !events.iter().any(|e| e.body_as_plate_appearance_ended().is_some()) { continue; }
            let mut live = BTreeSet::new();
            for runner in evidence.runners().unwrap().iter() {
                assert!(live.insert(runner.agent()), "duplicate initial runner seed {seed}");
            }
            for event in events.iter() {
                let ended = event.body_as_runner_out().map(|o| o.runner()).or_else(|| event.body_as_run_scored().map(|r| r.runner()));
                if let Some(runner) = ended {
                    assert!(live.remove(&runner), "duplicate or unregistered terminal runner {runner}, seed {seed}, play {}", play.play_index());
                }
            }
        }
    }
}

/// Logs written before the LOB change carry the old undercount in `HalfInningEnded`; the scorer
/// recomputes from the events, so they still balance (I1) with the LOB they had at `80b54c1`.
#[test]
fn committed_fixture_logs_balance_with_their_old_lob() {
    // (fixture, per side [away, home]: LOB, from the box scores at 80b54c1)
    let fixtures: [(&[u8], [u32; 2]); 3] = [
        (include_bytes!("fixtures/game_3.bblog"), [0, 3]),
        (include_bytes!("fixtures/game_7.bblog"), [8, 0]),
        (include_bytes!("fixtures/game_1001.bblog"), [7, 7]),
    ];
    for (i, (bytes, lob)) in fixtures.iter().enumerate() {
        let b = box_score(bytes).unwrap();
        for side in 0..2 {
            let t = &b.teams[side];
            let outs = b.outs_by_half.iter().skip(side).step_by(2).sum::<u32>();
            assert_eq!(t.ab + t.bb + t.hbp + t.sh + t.sf, t.runs + t.left_on_base + outs, "I1 fixture {i} side {side}");
            if lob[side] != 0 { assert_eq!(t.left_on_base, lob[side], "LOB fixture {i} side {side}"); }
        }
    }
}
