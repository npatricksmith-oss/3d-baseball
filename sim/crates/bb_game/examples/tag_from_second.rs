//! Tag-ups from second: outfield catches (batter flies out to an outfielder) with a runner on
//! second and fewer than two out, by outs: how often he advances to third or scores, is put
//! out, or stays. The figure the 2026-11-19 cut-offs were fitted to (calibration/2026-11-19-fly-read.md
//! §3-§4: MLB 30.2%, 37.3% with none out, 25.9% with one).
//!   cargo run --release -p bb_game --example tag_from_second -- <games> <first seed> [<games> <first seed> ...]
use bb_game::game::Game;
use bb_rules::{Event, Input, OutKind};

fn main() {
    let a: Vec<u64> = std::env::args().skip(1).filter_map(|a| a.parse().ok()).collect();
    let second = bb_game::play::base_pos(2);
    // [outs][advanced, out, stayed]
    let mut c = [[0u32; 3]; 2];
    for pair in a.chunks(2) {
        for seed in pair[1]..pair[1] + pair[0] {
            let mut g = Game::new(seed, true);
            let mut outs = 0u32;
            while let Some(p) = g.step_pitch() {
                let outs_before = outs;
                for e in &p.rules_events {
                    match e {
                        Event::HalfInningStarted { .. } => outs = 0,
                        Event::RunnerOut { .. } => outs += 1,
                        _ => {}
                    }
                }
                let batter_fly = p.rules_events.iter().any(|e| matches!(e, Event::RunnerOut { kind: OutKind::FlyOut, .. }));
                let of_catch = p.facts.iter().any(|f| matches!(*f, Input::GloveSecured { fielder, .. } if (7..=9).contains(&(fielder & 0x7f))));
                if !batter_fly || !of_catch || outs_before >= 2 {
                    continue;
                }
                let Some(id) = p
                    .viz
                    .standing
                    .iter()
                    .filter(|(id, _)| *id != p.batter && (*id & 0x80) == 0)
                    .map(|(id, pos)| (*id, (*pos - second).norm()))
                    .filter(|x| x.1 < 6.0)
                    .min_by(|x, y| x.1.total_cmp(&y.1))
                    .map(|x| x.0)
                else {
                    continue;
                };
                let adv = p.rules_events.iter().any(|e| matches!(e, Event::RunnerAdvanced { runner, to, .. } if *runner == id && *to >= 3)) || p.rules_events.iter().any(|e| matches!(e, Event::RunScored { runner } if *runner == id));
                let out = p.rules_events.iter().any(|e| matches!(e, Event::RunnerOut { runner, .. } if *runner == id));
                c[outs_before as usize][if adv { 0 } else if out { 1 } else { 2 }] += 1;
            }
        }
    }
    for (o, k) in c.iter().enumerate() {
        let n: u32 = k.iter().sum();
        println!("{o} out: {n} catches; advanced {} ({:.1}%), out {}, stayed {}", k[0], 100.0 * k[0] as f64 / n.max(1) as f64, k[1], k[2]);
    }
    let n: u32 = c.iter().flatten().sum();
    let adv = c[0][0] + c[1][0];
    println!("both: {n} catches; advanced {adv} ({:.1}%)", 100.0 * adv as f64 / n.max(1) as f64);
}
