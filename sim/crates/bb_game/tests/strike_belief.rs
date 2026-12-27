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
