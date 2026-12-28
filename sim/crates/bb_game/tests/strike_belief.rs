//! Is the batter's belief about where the pitch will cross honest against what happens?
//! (Plate-discipline note §40.) Checked against the world's own crossings and calls, over
//! whole games.
use bb_game::game::Game;

/// Until 2026-12-06 his picture let "more break than I expected" move where the pitch ends up,
/// when the pitcher lands it on his target whatever the batter believes about its movement.
/// He then saw pitches 2.6 cm further from the middle of the plate than they were, and of the
/// pitches he gave a 30–40% chance of being a strike 43% were. Now: within 6 points in each
/// band of his belief (about 550 pitches a band: three times the sampling error; the old gap
/// was 5 to 8 points in every band, all one way), and within 1.5 cm side to side (old 2.6).
#[test]
fn his_strike_belief_matches_the_calls() {
    // [belief band 0.2–0.4, 0.4–0.6, 0.6–0.8][n, believed, in the zone]
    let mut band = [[0.0f64; 3]; 3];
    // Truth minus belief across the plate, signed away from its middle: [n, sum].
    let mut out = [0.0f64; 2];
    // By true pitch type, read right: [n, sum of (error across)² / his variance across].
    let mut honest = std::collections::BTreeMap::<u8, [f64; 2]>::new();
    for seed in 4000..4016 {
        // His honest estimate: what he leaves out of the curve still to come is the next test.
        let mut g = Game::with_population(seed, true, &bb_game::population::Population::default())
            .map_matchups(|mu| mu.knobs.late_curve = 0.0);
        while let Some(st) = g.step_pitch() {
            let r = &st.record;
            let (Some(d), Some(p)) = (&r.decision, r.plate) else {
                continue;
            };
            if d.aim.ty == r.ty {
                let h = honest.entry(r.ty as u8).or_insert([0.0; 2]);
                let e = p.x - d.aim.mean.x;
                h[0] += 1.0;
                h[1] += e * e / d.aim.cov.r[0][0].max(1e-12);
            }
            out[0] += 1.0;
            out[1] += d.aim.mean.x.signum() * (p.x - d.aim.mean.x);
            if d.p_strike >= 0.2 && d.p_strike < 0.8 {
                let b = &mut band[((d.p_strike - 0.2) / 0.2) as usize];
                b[0] += 1.0;
                b[1] += d.p_strike;
                b[2] += r.in_zone as u32 as f64;
            }
        }
    }
    for (k, b) in band.iter().enumerate() {
        assert!(b[0] > 300.0, "band {k}: {} pitches", b[0]);
        let (believed, real) = (b[1] / b[0], b[2] / b[0]);
        println!("believed {believed:.3}, in the zone {real:.3}, n {}", b[0]);
        assert!(
            (believed - real).abs() < 0.06,
            "band {k}: he believes {believed:.3}, {real:.3} are strikes (n {})",
            b[0]
        );
    }
    // His doubt across the plate, when he has the type right: the squared error over his own
    // variance averages 1 if he is honest. With the flat 6 cm break doubt it was 1.91 on a
    // four-seam and 1.85 on a curveball (60 games).
    for (k, z) in honest.iter() {
        let v = z[1] / z[0].max(1.0);
        println!(
            "type {k}: error over his own doubt, squared, across: {v:.2} (n {})",
            z[0]
        );
        if z[0] > 400.0 {
            assert!(
                v > 0.7 && v < 1.4,
                "type {k}: his error across is {v:.2} of his own doubt, squared (n {})",
                z[0]
            );
        }
    }
    let wide = out[1] / out[0];
    println!(
        "truth minus belief across, away from the middle: {:.2} cm",
        100.0 * wide
    );
    assert!(
        wide.abs() < 0.015,
        "he sees pitches {:.1} cm further from the middle of the plate than they are",
        -100.0 * wide
    );
}

/// He leaves out part of the curve still to come, so he places a pitch that spin holds up lower
/// than it is, a pitch that dives higher, and each pitch too little to the side it runs
/// (docs/calibration/2026-12-27-the-curve-still-to-come.md).
#[test]
fn he_places_a_pitch_too_little_along_its_bend() {
    // [across, height]: sums for the slope of (his place - truth) on the pitch's acceleration.
    let mut sums = [[0.0f64; 5]; 2];
    for seed in 4000..4008 {
        let mut g = Game::with_population(seed, true, &bb_game::population::Population::default());
        while let Some(st) = g.step_pitch() {
            let r = &st.record;
            let (Some(d), Some(p), Some(t)) = (&r.decision, r.plate, r.t_plate) else {
                continue;
            };
            // The steady acceleration that takes the ball from the hand to where it crossed.
            let bend = (p - r.release.r - r.release.v * t) * (2.0 / (t * t));
            for (k, (e, a)) in [(d.aim.mean.x - p.x, bend.x), (d.aim.mean.y - p.z, bend.z)]
                .into_iter()
                .enumerate()
            {
                for (sum, v) in sums[k].iter_mut().zip([1.0, a, e, a * a, a * e]) {
                    *sum += v;
                }
            }
        }
    }
    for (k, [n, a, e, aa, ae]) in sums.into_iter().enumerate() {
        let slope = (n * ae - a * e) / (n * aa - a * a);
        println!(
            "direction {k}: {:.2} cm for each m/s² (n {n})",
            100.0 * slope
        );
        assert!(
            (-0.030..-0.010).contains(&slope),
            "direction {k}: {slope:.4} m for each m/s²"
        );
    }
}

/// Compare the covariance the hitter predicts with actual errors on correctly
/// identified four-seamers. Reflect horizontal errors to the pitcher's arm
/// side and center both axes, since late break also biases the mean (#1025).
#[test]
fn his_errors_across_and_in_height_go_together_as_he_believes() {
    // [n, across², height², across × height, his own three, across, height]
    let mut sum = [0.0f64; 9];
    for seed in 4000..4016 {
        let mut g = Game::with_population(seed, true, &bb_game::population::Population::default());
        while let Some(st) = g.step_pitch() {
            let r = &st.record;
            let (Some(d), Some(p)) = (&r.decision, r.plate) else {
                continue;
            };
            if r.ty != bb_observe::PitchType::FourSeam || d.aim.ty != r.ty {
                continue;
            }
            let arm = r.release.r.x.signum();
            let (ex, ez) = (p.x - d.aim.mean.x, p.z - d.aim.mean.y);
            let c = d.aim.cov.r;
            for (s, v) in sum.iter_mut().zip([
                1.0,
                ex * ex,
                ez * ez,
                arm * ex * ez,
                c[0][0],
                c[1][1],
                arm * c[0][1],
                arm * ex,
                ez,
            ]) {
                *s += v;
            }
        }
    }
    assert!(sum[0] > 1000.0, "{} four-seams", sum[0]);
    let xx = sum[1] - sum[7].powi(2) / sum[0];
    let zz = sum[2] - sum[8].powi(2) / sum[0];
    let xz = sum[3] - sum[7] * sum[8] / sum[0];
    let real = xz / (xx * zz).sqrt();
    let believed = sum[6] / (sum[4] * sum[5]).sqrt();
    println!(
        "four-seams {}: his errors correlate {real:.3}, he believes {believed:.3}; height error over his doubt, squared {:.2}",
        sum[0],
        zz / sum[5]
    );
    // Tilting the spin toward the throwing arm trades lift for sideways
    // movement. Arm-side x is negative in world coordinates for a righty.
    assert!(
        real < -0.1 && believed < -0.1,
        "expected negative arm-side correlation, got {real} and {believed}"
    );
    assert!(
        (real - believed).abs() < 0.15,
        "his errors correlate {real:.3}, he believes {believed:.3}"
    );
}

/// A mirrored fastball reverses the cross term. Uncertainty in the batter's
/// picture must cancel at the plate, where only real pitch variation remains.
#[test]
fn movement_covariance_respects_the_target_and_pitchers_hand() {
    use bb_agents::batter::{Bank, BiasPrior, CURVE_WEBER, eye_point};
    use bb_game::pa::{Matchup, break_doubt};
    use bb_observe::{Hand, PitchType, ReleaseObs};

    let mut signs = Vec::new();
    for throws in [Hand::Left, Hand::Right] {
        let mut mu = Matchup::for_hands(throws, Hand::Right);
        let sc = &mu.scouting;
        let doubts = break_doubt(&mu, sc);
        let fastball = sc
            .types
            .iter()
            .find(|t| t.ty == PitchType::FourSeam)
            .unwrap();
        let bank = Bank::new(
            sc,
            &sc.usage,
            &ReleaseObs {
                t: 0.0,
                r: fastball.release,
                sigma: 0.05,
            },
            eye_point(mu.batter.bats, mu.batter.height),
            &doubts,
            BiasPrior {
                ang: 0.0003,
                tau_rel: 0.03,
                curve: CURVE_WEBER,
            },
        );
        mu.model_error = None;
        let exact = break_doubt(&mu, sc);
        assert_eq!(bank.hyps.len(), doubts.len());
        for ((h, d), e) in bank.hyps.iter().zip(doubts).zip(exact) {
            assert_eq!(e.picture_xz, 0.0);
            assert_eq!(e.pitch_xz, d.pitch_xz);
            assert!(d.picture_xz.abs() <= d.picture[0] * d.picture[1] + 1e-12);
            assert!(d.pitch_xz.abs() <= d.pitch[0] * d.pitch[1] + 1e-12);
            let plate = h.plate_cov().r;
            assert!((plate[0][1] - d.pitch_xz).abs() < 1e-12);
            assert!((plate[1][0] - d.pitch_xz).abs() < 1e-12);
            if h.ty == PitchType::FourSeam {
                assert!(d.picture_xz.abs() > 1e-6 && d.pitch_xz.abs() > 1e-6);
                signs.push((d.picture_xz, d.pitch_xz));
            }
        }
    }
    assert_eq!(signs.len(), 2);
    assert!(signs[0].0 * signs[1].0 < 0.0 && signs[0].1 * signs[1].1 < 0.0);
}
