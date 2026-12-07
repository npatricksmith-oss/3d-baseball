//! Diagnostic: with two out and a forced runner from first, an infielder's first throw/carry
//! choice: his believed margins for the force at second and for the batter at first, and
//! which he took. `-- [games] [set]`. Margins are the holder's own (runner_at − ball_at).
use bb_game::live::choice_trace::capture;
use std::collections::BTreeMap;
fn main() {
    let a: Vec<u64> = std::env::args().skip(1).map(|s| s.parse().unwrap()).collect();
    let games = a.first().copied().unwrap_or(200);
    let set = a.get(1).copied().unwrap_or(0);
    // (pos, class) -> count
    let mut t: BTreeMap<(u16, &str, u8), u64> = BTreeMap::new();
    for i in 0..games {
        let seed = set * 1_000_003 + i;
        let mut g = bb_game::game::Game::new(seed, false);
        loop {
            let (outs, r1) = (g.st.outs, g.st.bases[0].is_some());
            let (step, choices) = capture(|| g.step_pitch());
            let Some(step) = step else { break };
            if outs != 2 || !r1 || step.batted.is_none() {
                continue;
            }
            let Some(c) = choices.iter().find(|c| c.action == "throw" || c.action.contains("carry")) else { continue };
            let pos = c.holder & 0x7f;
            if !(1..=6).contains(&pos) {
                continue;
            }
            let m = |b: u8| c.options.iter().filter(|o| o.base == b).map(|o| o.runner_at - o.ball_at).fold(f64::NEG_INFINITY, f64::max);
            let (m1, m2) = (m(1), m(2));
            let at = |b: u8| c.options.iter().filter(|o| o.base == b).map(|o| o.ball_at).fold(f64::INFINITY, f64::min);
            let sooner = if at(2) < at(1) { "2nd_sooner" } else { "1st_sooner" };
            let class = if m2 > 0.25 && m1 > 0.25 { "both_sure" } else if m2 > 0.25 { "only_2nd_sure" } else if m1 > 0.25 { "only_1st_sure" } else { "neither" };
            *t.entry((pos, if class == "both_sure" { if sooner == "2nd_sooner" { "both_sure_2nd_sooner" } else { "both_sure_1st_sooner" } } else { class }, c.base)).or_default() += 1;
            if class == "both_sure" && pos == 6 {
                eprintln!("seed {seed} play {} pos {pos} m1 {m1:.2} m2 {m2:.2} took {} action {} from ({:.1},{:.1})", step.play, c.base, c.action, c.from.x, c.from.y);
            }
        }
    }
    for ((pos, class, base), n) in t {
        println!("pos {pos} {class:14} took base {base}: {n}");
    }
}
