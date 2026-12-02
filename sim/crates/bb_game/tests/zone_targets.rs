//! Pitchers' zone share against MLB's (agent-models §2.4; plate-discipline note §7): the share
//! of pitches arriving in the zone falls from behind to two strikes (Statcast 2024 sample:
//! behind 56.9%, even 51.7%, ahead 45.5%, 0-2 30.6%, all two-strike counts 42.1%), and
//! off-speed pitches arrive in the zone less often than the four-seam (MLB 2024 starters: four-seam 54.4%, changeup 38.8%). Average matchup, calibrated
//! knobs, arrival at the plate with command noise.
use bb_game::pa::{Knobs, Matchup, simulate_pitch};
use bb_observe::{Count, PitchType};

#[test]
fn zone_share_follows_the_count_and_the_pitch_type() {
    let mut mu = Matchup::average();
    mu.knobs = Knobs::calibrated_m3();
    let counts = [(2u8, 0u8), (1, 1), (0, 1), (0, 2)]; // behind, even, ahead, two strikes
    let mut share = [0.0; 4];
    let (mut ff, mut nff, mut ch, mut nch) = (0.0, 0.0, 0.0, 0.0);
    for (k, &(balls, strikes)) in counts.iter().enumerate() {
        let n = 1500u32;
        let mut z = 0.0;
        for play in 0..n {
            let r = simulate_pitch(&mu, &mu.scouting, Count { balls, strikes }, 4242 + k as u64, play);
            z += r.in_zone as u32 as f64;
            match r.ty {
                PitchType::FourSeam => { nff += 1.0; ff += r.in_zone as u32 as f64 }
                PitchType::Changeup => { nch += 1.0; ch += r.in_zone as u32 as f64 }
                _ => {}
            }
        }
        share[k] = z / n as f64;
    }
    let (ff, ch) = (ff / nff, ch / nch);
    eprintln!("zone share behind/even/ahead/two strikes {share:.3?}; four-seam {ff:.3}, changeup {ch:.3}");
    assert!(share[0] > share[1] && share[1] > share[2] && share[2] > share[3], "{share:?}");
    assert!(share[0] >= 0.55, "behind: {}", share[0]);
    assert!((0.26..=0.36).contains(&share[3]), "0-2: {}", share[3]); // MLB 30.6%
    // The two-strike group as a whole (MLB 2024 sample 42.1%: 0-2 31, 1-2 38, 2-2 47, 3-2 60).
    let mut z2 = 0.0;
    let mut n2 = 0.0;
    for (k, balls) in (0u8..4).enumerate() {
        for play in 0..600u32 {
            let r = simulate_pitch(&mu, &mu.scouting, Count { balls, strikes: 2 }, 9100 + k as u64, play);
            z2 += r.in_zone as u32 as f64;
            n2 += 1.0;
        }
    }
    assert!((0.37..=0.48).contains(&(z2 / n2)), "two-strike counts: {}", z2 / n2);
    assert!(ff - ch >= 0.08, "four-seam {ff} vs changeup {ch}");
}
