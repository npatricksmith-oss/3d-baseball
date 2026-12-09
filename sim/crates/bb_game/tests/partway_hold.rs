//! A runner holding partway on a fly stays on his spot while he watches it; he does not run
//! back and forth to each look's noisy hold (Opus partway-run review 2026-12-09 P2-1: seed 0
//! play 69, average fielders, one out, a 43° fly to deep center caught about 6 s after contact;
//! the hold moved 1-4 m from look to look by read noise alone and he followed it at up to
//! 2-3 m/s each way).
use bb_game::{game::Game, live::runner_trace, play::FielderAttrs};

/// Ground he may give back toward his base while holding, between two moves out, m: about one
/// look's hold moved in by more than his look-to-look noise (`HOLD_BAND_M`, 1 m).
const BACK_M: f64 = 1.5;

#[test]
fn a_runner_holding_partway_on_a_deep_fly_does_not_rock() {
    let mut g = Game::new(0, true).with_fielders(core::array::from_fn(FielderAttrs::average));
    loop {
        let (st, ticks) = runner_trace::capture(|| g.step_pitch());
        let st = st.expect("the game reaches play 69");
        if st.play != 69 {
            continue;
        }
        let r1 = ticks.iter().find(|t| t.cause == runner_trace::Cause::Air).expect("a runner holds").runner;
        let held: Vec<_> = ticks.iter().filter(|t| t.runner == r1 && t.cause == runner_trace::Cause::Air).collect();
        assert!(held.len() > 120, "he held for only {} ticks", held.len());
        let first_out = held.iter().position(|t| t.signed_mps > 1.0).expect("he moves out");
        let last_out = held.iter().rposition(|t| t.signed_mps > 1.0).expect("he moves out");
        let back: f64 = held[first_out..=last_out].windows(2).map(|w| (w[0].s - w[1].s).max(0.0)).sum();
        eprintln!("back {back:.2} m");
        assert!(back < BACK_M, "{back:.2} m back toward first between moves out while holding");
        break;
    }
}
