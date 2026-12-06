//! Throwaway: run game `seed` with average fielders (as `sim-cli games`), stop after play `play`.
fn main() {
    let a: Vec<u64> = std::env::args().skip(1).map(|s| s.parse().unwrap()).collect();
    let fattrs: [bb_game::play::FielderAttrs; 9] = core::array::from_fn(bb_game::play::FielderAttrs::average);
    let mut g = bb_game::game::Game::new(a[0], false).with_fielders(fattrs);
    while let Some(step) = g.step_pitch() {
        if step.play == a[1] as u32 {
            for f in &step.facts { if !matches!(f, bb_rules::Input::PlayEndCheck { .. }) { println!("  {f:?}"); } }
            break;
        }
    }
}
