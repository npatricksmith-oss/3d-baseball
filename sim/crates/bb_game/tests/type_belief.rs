//! The batter's belief about the pitch type is honest by his own evidence (agent-models §3.3;
//! plate-discipline note §38). Before the pitch he expects each type where and when this
//! pitcher really throws it, and at commit his weight on a type is as often right as he
//! believes. Checked against the world's own pitches, on the first pitch of a plate appearance
//! (no sequence expectation, which is a bias he is meant to have) and with a pitch before it
//! (the speed anchoring is meant to move his clock, not his read of the type).
use bb_game::pa::{Knobs, Matchup, PitchRecord, choose_pitch, scouting_for_pa, simulate_pitch_ctx, target_boxes};
use bb_observe::{Count, PitchType};

fn matchup() -> Matchup {
    let mut mu = Matchup::average();
    mu.knobs = Knobs::calibrated_m3();
    mu
}

/// First pitches of `n` plate appearances, each against an unfamiliar pitcher.
fn first_pitches(mu: &Matchup, n: u64) -> Vec<PitchRecord> {
    let bs = vec![mu.perception.break_sigma; mu.arsenal.len()];
    (0..n)
        .map(|seed| {
            let sc = scouting_for_pa(mu, 5000 + seed, 0);
            simulate_pitch_ctx(mu, &sc, Count::default(), 5000 + seed, 0, &bs, None, None)
        })
        .collect()
}

/// The target map the batter's scouting reads (`target_boxes`) is the one the pitcher draws his
/// targets from (`choose_pitch`): same mean and spread for every type, in four counts.
#[test]
fn the_scouted_target_map_is_the_one_the_pitcher_draws_from() {
    let mu = matchup();
    for (balls, strikes) in [(0u8, 0u8), (2, 0), (0, 2), (3, 2)] {
        let count = Count { balls, strikes };
        for a in &mu.arsenal {
            let ty = a.def.ty;
            // Moments of the boxes.
            let (mut bm, mut bq) = ([0.0; 2], [0.0; 2]);
            for (w, x0, x1, z0, z1) in target_boxes(&mu.zone, ty, count) {
                for (i, (lo, hi)) in [(x0, x1), (z0, z1)].into_iter().enumerate() {
                    let c = 0.5 * (lo + hi);
                    bm[i] += w * c;
                    bq[i] += w * (c * c + (hi - lo) * (hi - lo) / 12.0);
                }
            }
            // Moments of the pitcher's own draws.
            let (mut n, mut sm, mut sq) = (0.0, [0.0; 2], [0.0; 2]);
            for play in 0..20_000u32 {
                let it = choose_pitch(&mu, count, 31 + balls as u64 * 7 + strikes as u64, play);
                if it.ty != ty {
                    continue;
                }
                n += 1.0;
                for (i, v) in [it.target_x, it.target_z].into_iter().enumerate() {
                    sm[i] += v;
                    sq[i] += v * v;
                }
            }
            assert!(n > 1500.0, "{ty:?} at {balls}-{strikes}: only {n} draws");
            for i in 0..2 {
                let (mean, sd) = (sm[i] / n, (sq[i] / n - (sm[i] / n) * (sm[i] / n)).sqrt());
                let (bmean, bsd) = (bm[i], (bq[i] - bm[i] * bm[i]).sqrt());
                assert!((mean - bmean).abs() < 0.012, "{ty:?} at {balls}-{strikes} axis {i}: drawn mean {mean:.3}, boxes {bmean:.3}");
                assert!((sd - bsd).abs() < 0.012, "{ty:?} at {balls}-{strikes} axis {i}: drawn SD {sd:.3}, boxes {bsd:.3}");
            }
        }
    }
}

/// Before the pitch he expects each type where and when it really comes: the world's plate
/// crossings and flight times, measured from the mean and in units of the spread his filter
/// starts from, have mean about 0 and spread about 1. (With the old flat 20 ms arrival spread
/// the time figure was 0.37; with every type expected at the middle of the zone ± 30 cm the
/// changeup's height mean was −0.8 and its spread 0.7.)
#[test]
fn he_expects_each_pitch_type_where_and_when_it_really_comes() {
    let mu = matchup();
    // [type index][across, height, time][n, sum z, sum z²]
    let mut acc = vec![[[0.0f64; 3]; 3]; mu.arsenal.len()];
    for r in first_pitches(&mu, 6000) {
        let k = mu.arsenal.iter().position(|a| a.def.ty == r.ty).unwrap();
        let (Some(p), Some(tp)) = (r.plate, r.t_plate) else { continue };
        let tb = r.type_post.iter().find(|t| t.ty == r.ty).expect("the true type is considered");
        let zs = [(p.x - tb.prior[0].0) / tb.prior[0].1, (p.z - tb.prior[1].0) / tb.prior[1].1, (tp - tb.prior[2].0) / tb.prior[2].1];
        for (a, z) in acc[k].iter_mut().zip(zs) {
            a[0] += 1.0;
            a[1] += z;
            a[2] += z * z;
        }
    }
    for (k, a) in mu.arsenal.iter().enumerate() {
        for (i, name) in ["across", "height", "arrival time"].iter().enumerate() {
            let q = acc[k][i];
            assert!(q[0] > 400.0, "{:?}: only {} pitches", a.def.ty, q[0]);
            let mean = q[1] / q[0];
            let sd = (q[2] / q[0] - mean * mean).sqrt();
            eprintln!("{:?} {name}: n {} mean {mean:+.2} spread {sd:.2} (in his prior SDs)", a.def.ty, q[0]);
            assert!(mean.abs() < 0.2, "{:?} {name}: mean {mean:+.2} of his prior SD", a.def.ty);
            assert!((0.8..=1.25).contains(&sd), "{:?} {name}: spread {sd:.2} of his prior SD", a.def.ty);
        }
    }
}

/// At commit, when he is unsure of a type (weight 0.3 to 0.7), the pitch is that type about as
/// often as his weight says. Before 2026-12-05 a weight of 0.5 on the four-seam was right 0.3
/// of the time on first pitches (he took changeups and low breaking balls for fastballs), and
/// a weight of 0.5 on the changeup was right 0.6 of the time.
#[test]
fn his_weight_on_a_pitch_type_is_as_often_right_as_he_believes() {
    let mu = matchup();
    // [four-seam, changeup, slider, curveball][n, sum of weights, times it was the type]
    let types = [PitchType::FourSeam, PitchType::Changeup, PitchType::Slider, PitchType::Curveball];
    let mut acc = [[0.0f64; 3]; 4];
    for r in first_pitches(&mu, 9000) {
        for tb in &r.type_post {
            if !(0.3..0.7).contains(&tb.w) {
                continue;
            }
            if let Some(k) = types.iter().position(|&t| t == tb.ty) {
                acc[k][0] += 1.0;
                acc[k][1] += tb.w;
                acc[k][2] += (tb.ty == r.ty) as u32 as f64;
            }
        }
    }
    for (ty, a) in types.iter().zip(acc) {
        assert!(a[0] > 150.0, "{ty:?}: only {} unsure reads", a[0]);
        let (w, right) = (a[1] / a[0], a[2] / a[0]);
        eprintln!("{ty:?}: n {} mean weight {w:.3} share right {right:.3}", a[0]);
        assert!((right - w).abs() < 0.10, "{ty:?}: weight {w:.3}, right {right:.3} of the time (n {})", a[0]);
    }
}

/// The same with a pitch before it, whatever its speed: the speed anchoring (agent-models §3.1)
/// pulls his clock toward the last pitch and leaves his read of the type alone. When the
/// anchoring moved each type's expected speed instead, the types' expected arrival times came
/// together: after a fastball a weight of 0.5 on the four-seam was right 0.8 of the time (he
/// took fastballs for changeups), and after a slow pitch 0.2 to 0.3 (review 2026-12-05
/// type-read P2-1). No sequence expectation here (`prev_read` None): that one is a meant bias.
#[test]
fn the_pitch_before_does_not_bend_his_read_of_the_type() {
    let mu = matchup();
    let bs = vec![mu.perception.break_sigma; mu.arsenal.len()];
    let types = [PitchType::FourSeam, PitchType::Changeup, PitchType::Slider, PitchType::Curveball];
    for before in [PitchType::FourSeam, PitchType::Curveball] {
        let v_last = mu.scouting.types.iter().find(|t| t.ty == before).unwrap().speed;
        // [type][n, sum of weights, times it was the type]
        let mut acc = [[0.0f64; 3]; 4];
        for seed in 0..9000u64 {
            let sc = scouting_for_pa(&mu, 15000 + seed, 0);
            let r = simulate_pitch_ctx(&mu, &sc, Count::default(), 15000 + seed, 1, &bs, None, Some(v_last));
            for tb in &r.type_post {
                if !(0.3..0.7).contains(&tb.w) {
                    continue;
                }
                if let Some(k) = types.iter().position(|&t| t == tb.ty) {
                    acc[k][0] += 1.0;
                    acc[k][1] += tb.w;
                    acc[k][2] += (tb.ty == r.ty) as u32 as f64;
                }
            }
        }
        for (ty, a) in types.iter().zip(acc) {
            assert!(a[0] > 150.0, "after a {before:?}, {ty:?}: only {} unsure reads", a[0]);
            let (w, right) = (a[1] / a[0], a[2] / a[0]);
            eprintln!("after a {before:?}, {ty:?}: n {} mean weight {w:.3} share right {right:.3}", a[0]);
            assert!((right - w).abs() < 0.10, "after a {before:?}, {ty:?}: weight {w:.3}, right {right:.3} of the time (n {})", a[0]);
        }
    }
}
