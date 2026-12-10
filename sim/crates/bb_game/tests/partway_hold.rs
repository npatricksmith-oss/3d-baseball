//! A runner holding partway on a fly stays on his spot while he watches it; he does not run
//! back and forth to each look's noisy hold (Opus partway-run review 2026-12-09 P2-1: the hold
//! moved 1-4 m from look to look by read noise alone and he followed it at up to 2-3 m/s each
//! way; `HOLD_BAND_M` keeps him put unless his spot moves more than a metre).
//!
//! Until the catch-read refit (2026-12-09, docs/calibration/2026-12-09-catch-read-curve.md)
//! this test pinned one play (seed 0 play 69, a 43° fly to deep center): 1.39 m given back with
//! the band, 2.24 m without. With the sharper catch read that play's hold moves once by 1.9 m,
//! a real change of read, while over games the rocking fell. So the test now counts over games.
use bb_game::{game::Game, live::runner_trace, play::FielderAttrs};

/// Ground a held runner may give back toward his base between two moves out before it counts
/// as rocking, m: about one look's hold moved in by more than the band.
const BACK_M: f64 = 1.5;

/// The share of held runners who give back more than `BACK_M`, in 40 games from seed 0 with
/// average fielders, must stay below this: 6.5% with the band and 12.5% without it
/// (`HOLD_BAND_M` = 0; 688 held runners) after the catch-read review fixes [old-versus-new bound].
const ROCKING_SHARE_MAX: f64 = 0.095;

/// A move back toward his base counts when it is longer than this, m: a few strides.
const MOVE_BACK_M: f64 = 0.3;

/// The share of held runners who move back twice or more (review 2026-12-10 P3-2: sharper
/// than the ground given back, which also counts one honest change of read): in 40 games from
/// seed 0, 1.0% with the band and 4.5% without it (688 held runners) [old-versus-new bound].
const TWICE_SHARE_MAX: f64 = 0.025;

#[test]
fn runners_holding_partway_on_flies_do_not_rock() {
    let (mut held_runners, mut rocking, mut twice) = (0usize, 0usize, 0usize);
    for seed in 0..40 {
        let mut g = Game::new(seed, true).with_fielders(core::array::from_fn(FielderAttrs::average));
        loop {
            let (st, ticks) = runner_trace::capture(|| g.step_pitch());
            if st.is_none() {
                break;
            }
            let mut ids: Vec<u16> = ticks.iter().filter(|t| t.cause == runner_trace::Cause::Air).map(|t| t.runner).collect();
            ids.sort_unstable();
            ids.dedup();
            for id in ids {
                let held: Vec<_> = ticks.iter().filter(|t| t.runner == id && t.cause == runner_trace::Cause::Air).collect();
                let (Some(first_out), Some(last_out)) = (held.iter().position(|t| t.signed_mps > 1.0), held.iter().rposition(|t| t.signed_mps > 1.0)) else {
                    continue;
                };
                let back: f64 = held[first_out..=last_out].windows(2).map(|w| (w[0].s - w[1].s).max(0.0)).sum();
                // Moves back: runs of ticks going back toward his base, more than a few strides.
                let (mut moves, mut run) = (0usize, 0.0f64);
                for w in held[first_out..=last_out].windows(2) {
                    let step = w[0].s - w[1].s;
                    if step > 0.0 {
                        run += step;
                    } else {
                        moves += usize::from(run > MOVE_BACK_M);
                        run = 0.0;
                    }
                }
                moves += usize::from(run > MOVE_BACK_M);
                held_runners += 1;
                rocking += usize::from(back > BACK_M);
                twice += usize::from(moves >= 2);
            }
        }
    }
    let share = rocking as f64 / held_runners as f64;
    let twice_share = twice as f64 / held_runners as f64;
    eprintln!("{rocking} of {held_runners} held runners gave back more than {BACK_M} m ({:.1}%); {twice} moved back twice or more ({:.1}%)", 100.0 * share, 100.0 * twice_share);
    assert!(held_runners > 500, "only {held_runners} held runners");
    assert!(twice_share < TWICE_SHARE_MAX, "{twice} of {held_runners} held runners moved back twice or more ({:.1}%)", 100.0 * twice_share);
    assert!(share < ROCKING_SHARE_MAX, "{rocking} of {held_runners} held runners rocked ({:.1}%)", 100.0 * share);
}
