//! Diagnosis: first-base holders within 2 m of the bag who throw to base 1 (the pitcher covering)
//! instead of carrying. `-- <first_seed> <n_seeds>`
use bb_game::live::choice_trace::capture;
fn main() {
    let a: Vec<u64> = std::env::args().skip(1).map(|s| s.parse().unwrap()).collect();
    for seed in a[0]..a[0] + a[1] {
        let mut g = bb_game::game::Game::new(seed, true);
        loop {
            let (step, ch) = capture(|| g.step_pitch());
            let Some(step) = step else { break };
            for c in ch {
                // 1B bag is at (19.4, 19.4)-ish: use the chosen option's own table instead.
                let d = ((c.from.x - 19.4).powi(2) + (c.from.y - 19.4).powi(2)).sqrt();
                if (c.holder & 0x7f) == 3 && c.action == "throw" && c.base == 1 && d < 2.0 {
                    println!("seed {seed} play {} t {:.3} from ({:.1},{:.1}) d {:.2} action {} base {} sel {:?}", step.play, c.t, c.from.x, c.from.y, d, c.action, c.base, c.selected_option);
                    for o in &c.options { println!("   {} base {} {} p {:?} value {:?} margin {:.3} receiver {:?}", o.runner, o.base, o.kind, o.p_out, o.value, o.runner_at - o.ball_at, o.receiver); }
                }
            }
        }
    }
}
