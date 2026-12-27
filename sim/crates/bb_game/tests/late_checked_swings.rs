//! Checked swings as MLB hitters make them (agent-models §3.6, #824): some a game, some held
//! early, some with the barrel out near the plate, and some that go too far.
use bb_game::pa::{Knobs, Matchup, PA_PLAY_STRIDE, simulate_pa};
use bb_observe::Hand;
use bb_physics::contact::BatPose;

#[test]
fn some_swings_stop_early_some_late_and_some_too_late() {
    let (mut pitches, mut held, mut late, mut ruled, mut met) = (0, 0, 0, 0, 0);
    for (throws, bats) in [(Hand::Right, Hand::Right), (Hand::Right, Hand::Left)] {
        let mut mu = Matchup::for_hands(throws, bats);
        mu.knobs = Knobs::calibrated_m3();
        for i in 0..2000 {
            for r in simulate_pa(&mu, 11, i * PA_PLAY_STRIDE).pitches {
                pitches += 1;
                let Some(sw) = r.swing else { continue };
                let Some(tb) = sw.t_brake else { continue };
                assert!(r.check_swing, "a slowed bat is a checked swing");
                assert!(tb < sw.t_c, "he slows a bat that is already at the ball");
                let rest = sw.at(tb + sw.brake_s + 1e-6);
                assert!(rest.omega.norm() == 0.0, "the bat does not come to rest");
                if r.contact {
                    met += 1;
                } else if r.swung {
                    ruled += 1;
                } else {
                    held += 1;
                    late += (sw.max_angle().to_degrees() > -90.0) as u32;
                }
            }
        }
    }
    println!(
        "{pitches} pitches: held {held} ({late} late), ruled a swing {ruled}, met the ball {met}"
    );
    // Inside Edge 2012: a checked swing on 1.6% of pitches.
    let share = (held + ruled + met) as f64 / pitches as f64;
    assert!(
        (0.008..0.028).contains(&share),
        "a checked swing on {:.1}% of pitches",
        100.0 * share
    );
    assert!(
        late * 4 > held,
        "{late} of {held} held swings get out near the plate"
    );
    assert!(
        ruled * 5 > held && ruled < 2 * held,
        "{ruled} ruled a swing, {held} held"
    );
    assert!(met > 0, "no slowed bat meets the ball");
}
