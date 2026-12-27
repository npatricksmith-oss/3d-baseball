//! The runners and the outs reach the hitter's swing (agent-models §3.6, *The swing for the
//! runners*): the same pitch, thrown with the bases empty and with a runner on second.
use bb_agents::fatigue::Tired;
use bb_agents::runners_swing::Situation;
use bb_game::pa::{Matchup, PitchRecord, break_doubt, scouting_for_pa, simulate_pitch_called};
use bb_game::tactics::PitchCall;
use bb_observe::{Count, Hand};
use bb_physics::bat::sweet_spot;
use bb_physics::contact::BatPose;

type Contact = (f64, f64);

/// The bat's direction toward right field and its speed at each contact, for the same pitches.
fn contacts(bats: Hand, situation: Situation) -> Vec<Option<Contact>> {
    let mu = Matchup::for_hands(Hand::Right, bats);
    let (spot, mass) = (sweet_spot(mu.bat.profile.length()), mu.bat.mass);
    let count = Count {
        balls: 1,
        strikes: 1,
    };
    let bat = |r: PitchRecord| {
        let (t, _) = r.contact_state?;
        let pose = BatPose::at(&r.swing?, t);
        let v = pose.point_velocity(pose.point(spot), mass.u_cm);
        Some((v.x.atan2(v.y).to_degrees(), v.norm()))
    };
    (0..400)
        .map(|k| {
            let (seed, play) = (7, 16 * k);
            let sc = scouting_for_pa(&mu, seed, play);
            let doubt = break_doubt(&mu, &sc);
            let call = PitchCall {
                situation,
                ..Default::default()
            };
            let fresh = Tired::FRESH;
            bat(simulate_pitch_called(
                &mu, &sc, count, seed, play, &doubt, None, None, fresh, call,
            ))
        })
        .collect()
}

#[test]
fn with_a_runner_on_second_and_nobody_out_only_the_right_handed_hitter_goes_the_other_way() {
    let empty = Situation::default();
    let second = Situation {
        on: [false, true, false],
        outs: 0,
    };
    assert_eq!(
        contacts(Hand::Left, empty),
        contacts(Hand::Left, second),
        "a left-handed hitter keeps his swing"
    );
    let (plain, moved) = (contacts(Hand::Right, empty), contacts(Hand::Right, second));
    let both: Vec<_> = plain
        .into_iter()
        .zip(moved)
        .filter_map(|(a, b)| a.zip(b))
        .collect();
    assert!(both.len() > 50, "{} pitches hit in both cases", both.len());
    let mean = |f: fn(&(Contact, Contact)) -> f64| {
        both.iter().map(f).sum::<f64>() / both.len() as f64
    };
    let (turn, speed) = (mean(|(a, b)| b.0 - a.0), mean(|(a, b)| b.1 - a.1));
    // MLB: 2.6 degrees and 1.1 mph (0.49 m/s) slower.
    assert!((1.5..3.5).contains(&turn), "{turn} degrees toward right");
    assert!((-0.7..-0.3).contains(&speed), "{speed} m/s");
}
