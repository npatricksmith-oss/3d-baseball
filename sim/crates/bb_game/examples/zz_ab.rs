//! Throwaway: games with and without the rundown chase (BB_NOCHASE), the first play that
//! differs in each game: outs and runs on it.
use bb_rules::Event;
fn plays(seed: u64) -> Vec<(u32, usize, usize, String)> {
    let fattrs: [bb_game::play::FielderAttrs; 9] = core::array::from_fn(bb_game::play::FielderAttrs::average);
    let mut g = bb_game::game::Game::new(seed, false).with_fielders(fattrs);
    let mut v = Vec::new();
    while let Some(step) = g.step_pitch() {
        let outs = step.rules_events.iter().filter(|e| matches!(e, Event::RunnerOut { .. })).count();
        let runs = step.rules_events.iter().filter(|e| matches!(e, Event::RunScored { .. })).count();
        let desc: Vec<String> = step.rules_events.iter().filter_map(|e| match e { Event::RunnerOut { runner, base, kind } => Some(format!("out r{runner} b{base} {kind:?}")), Event::RunnerAdvanced { runner, from, to, .. } => Some(format!("adv r{runner} {from}->{to}")), _ => None }).collect();
        v.push((step.play, outs, runs, desc.join(", ")));
    }
    v
}
fn main() {
    let a: Vec<u64> = std::env::args().skip(1).map(|s| s.parse().unwrap()).collect();
    for seed in a[0]..a[0] + a[1] {
        for (play, outs, runs, d) in plays(seed) {
            println!("{seed}\t{play}\t{outs}\t{runs}\t{d}");
        }
    }
}
