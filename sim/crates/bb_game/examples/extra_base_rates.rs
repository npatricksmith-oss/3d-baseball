//! Diagnostic (from the Codex runner-reads review probe): how often a runner takes the extra base
//! on a hit, by the official scorer's ruling: first to third on a single, second to home on a
//! single, first to home on a double, over games from seed 0, with the tags the lab counts.
//! `-- [games] [first seed]`; the rates count the runner put out on the play too (2026-12-09); also the scorer's hits by bases (single, double, triple, home run).
//! Three more arguments try other cautions: `[first-to-third caution] [general caution]
//! [two-out send home caution]`.
use bb_game::{game::Game, play::FielderAttrs};
use bb_rules::{Event, Input, OutKind};
use bb_stats::scorer::{DEFAULT_CHOICE_MARGIN_S, Outcome, score_play};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let n: u64 = a.get(1).map(|x| x.parse().unwrap()).unwrap_or(100);
    let first: u64 = a.get(2).map(|x| x.parse().unwrap()).unwrap_or(0);
    let mut by_bases = [0usize; 4];
    let mut by_outs = [[[0usize; 3]; 3]; 2];
    let mut runs = 0usize;
    let num = |i: usize, d: f64| a.get(i).and_then(|x| x.parse().ok()).unwrap_or(d);
    let def = bb_agents::running::AdvanceParams::default();
    let adv = bb_agents::running::AdvanceParams {
        first_to_third_z: num(3, def.first_to_third_z),
        caution_z: num(4, def.caution_z),
        send_two_out_z: num(5, def.send_two_out_z),
        ..def
    };
    let mut counts = [[0usize; 3]; 3];
    let mut outs = [0usize; 3];
    let mut hits = 0;
    let mut warnings = 0;
    for seed in first..first + n {
        let mut g = Game::new(seed, false)
            .with_fielders(core::array::from_fn(FielderAttrs::average))
            .with_advance(adv);
        let mut data = Vec::new();
        loop {
            let Some(s) = g.step_pitch() else { break };
            warnings += s
                .rules_events
                .iter()
                .filter(|e| matches!(e, Event::RulesWarning { .. }))
                .count();
            runs += s
                .rules_events
                .iter()
                .filter(|e| matches!(e, Event::RunScored { .. }))
                .count();
            let outcome = s.scorer_ruling.map(|r| r.outcome);
            let hit = matches!(outcome, Some(Outcome::Hit(_)));
            if hit || outcome == Some(Outcome::FieldersChoice) {
                if hit {
                    hits += 1
                }
                for e in &s.rules_events {
                    if let Event::RunnerOut {
                        runner,
                        kind: OutKind::Tag,
                        ..
                    } = e
                    {
                        outs[if hit {
                            if *runner == s.batter { 0 } else { 1 }
                        } else {
                            2
                        }] += 1
                    }
                }
            }
            let outed: Vec<u16> = s
                .rules_events
                .iter()
                .filter_map(|e| {
                    if let Event::RunnerOut { runner, .. } = e {
                        Some(*runner)
                    } else {
                        None
                    }
                })
                .collect();
            data.push((
                s.log_index,
                s.viz.delivery.runners,
                s.outs_before,
                s.facts,
                outed,
            ));
        }
        let res = g.finish();
        let log = bb_schema::log::read(&res.log).unwrap();
        for (ix, bases, ob, facts, outed) in data {
            let Some(sc) = score_play(log.plays[ix], ob as u32, DEFAULT_CHOICE_MARGIN_S) else {
                continue;
            };
            let Outcome::Hit(hb) = sc.outcome else {
                continue;
            };
            if (1..=4).contains(&hb) {
                by_bases[hb as usize - 1] += 1
            }
            for (i, start, end, hitbase) in [(0, 1, 3, 1), (1, 2, 4, 1), (2, 1, 4, 2)] {
                if hb != hitbase {
                    continue;
                }
                if let Some(id) = bases[start - 1] {
                    counts[i][0] += 1;
                    if i < 2 {
                        by_outs[i][ob as usize][0] += 1
                    }
                    if facts.iter().any(|f|matches!(f,Input::BaseTouched{agent,base,holding_ball:false,..} if *agent==id && *base>=end)){counts[i][1]+=1; if i<2 {by_outs[i][ob as usize][1]+=1}}
                    if outed.contains(&id) {
                        counts[i][2] += 1;
                        if i < 2 {
                            by_outs[i][ob as usize][2] += 1
                        }
                    }
                }
            }
        }
    }
    println!(
        "games {n} from {first}, hits 1B/2B/3B/HR {by_bases:?}, rates [opportunities, taken, out] {counts:?}, hit plays {hits}, tags batter/other/FC {outs:?}, warnings {warnings}, first to third, second to home by outs {by_outs:?}, runs a team-game {:.3}",
        runs as f64 / (2 * n) as f64
    );
}
