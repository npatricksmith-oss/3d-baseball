//! Diagnostic: the seed and play of every rules warning in the standard run's games
//! (`sim-cli games --seed S` plays seeds S·1,000,003 + i). `-- <n> <S>`; four threads.
use bb_game::{game::Game, play::FielderAttrs};
use bb_rules::Event;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let n: u64 = a.get(1).map_or(300, |x| x.parse().unwrap());
    let s: u64 = a.get(2).map_or(1000, |x| x.parse().unwrap());
    std::thread::scope(|sc| {
        for k in 0..4u64 {
            sc.spawn(move || {
                for i in (0..n).filter(|i| i % 4 == k) {
                    let seed = s * 1_000_003 + i;
                    let mut g = Game::new(seed, false).with_fielders(core::array::from_fn(FielderAttrs::average));
                    while let Some(st) = g.step_pitch() {
                        for e in &st.rules_events {
                            if let Event::RulesWarning { code } = e {
                                println!("seed {seed} play {} {code}", st.play);
                            }
                        }
                    }
                }
            });
        }
    });
}
