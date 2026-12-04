//! Swing % against the signed distance of the plate crossing from the zone edge (the zone
//! widened by the ball's radius; negative = inside), 2 cm bins, in games: all pitches, by
//! strikes, by pitch type, and (outside only) by the side it misses (below, above, beside).
//! For comparison with MLB (plate-discipline note §23). Usage: `swing_curve_probe [games] [seed0]`.
use bb_game::game::Game;
use bb_observe::PitchType;

const NB: usize = 30; // −20..+40 cm

fn main() {
    let games: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(100);
    let seed0: u64 = std::env::args().nth(2).and_then(|s| s.parse().ok()).unwrap_or(0);
    let ball_r = 0.0366;
    let cols = ["all", "0 str", "1 str", "2 str", "FF", "SL", "CU", "CH", "below", "above", "beside"];
    let mut n = vec![[0.0f64; NB]; cols.len()];
    let mut s = vec![[0.0f64; NB]; cols.len()];
    // believed σx, σz of the dominant mode at commit, and the actual error of its mean, by type
    let mut sig = [[0.0f64; 6]; 4];
    // the same split by whether the dominant mode is the true type: [correct, misread] × type
    let mut sig2 = [[[0.0f64; 7]; 4]; 2];
    // calibration of the believed P(strike): 10 bins, [n, sum p, in-zone count]
    let mut cal = [[0.0f64; 3]; 10];
    // regression of the believed crossing height on the true one (Gray 2002 compares swing
    // height with pitch height): sums n, x, y, xx, xy over pitches he decided on
    let mut reg = [0.0f64; 5];
    // RMS height error of his aim at commit and of his estimate when the bat stops adjusting (swings)
    let mut late = [0.0f64; 3];
    // believed contact chance against real contact, swings by band: [n, Σ believed, contacts]
    let mut pcb = [[0.0f64; 3]; 5];
    // BB_CSV=<path>: one row per pitch (batter, balls, strikes, distance cm, swing, type) for the
    // same within-batter fit as analysis/statcast/swing_curve_within_batter.py.
    let mut csv = std::env::var("BB_CSV").ok().map(|p| std::io::BufWriter::new(std::fs::File::create(p).unwrap()));
    if let Some(w) = csv.as_mut() { use std::io::Write; writeln!(w, "batter,balls,strikes,dist_cm,swing,ptype,decide,heart,approach").unwrap(); }
    // BB_SWING_CSV=<path>: one row per full swing with its final aim error (the plan, before
    // execution noise) and whether the bat met the ball, to fit his own contact model.
    let mut scsv = std::env::var("BB_SWING_CSV").ok().map(|p| std::io::BufWriter::new(std::fs::File::create(p).unwrap()));
    if let Some(w) = scsv.as_mut() { use std::io::Write; writeln!(w, "dist_cm,px,pz,zmid,ex,ez,et,contact,fair,p_contact").unwrap(); }
    for seed in seed0..seed0 + games {
        let mut g = Game::with_population(seed, true, &bb_game::population::Population::default());
        let var = |k: &str| std::env::var(k).ok().and_then(|v| v.parse::<f64>().ok());
        // Counterfactuals: BB_K_PERCEPTION (angle, spin, release noise scale), BB_BREAK_SIGMA_X
        // (multiplies the within-type break spread belief), BB_DISC_B (Discipline b).
        if let Some(k) = var("BB_K_PERCEPTION") { g = g.map_matchups(|mu| mu.knobs.perception = k); }
        if let Some(k) = var("BB_BREAK_SIGMA_X") { g = g.map_matchups(|mu| mu.perception.break_sigma *= k); }
        if let Some(b) = var("BB_DISC_B") { g = g.map_matchups(|mu| mu.discipline.b = b); }
        if let Some(l) = var("BB_LATENCY") { g = g.map_matchups(|mu| mu.perception.latency = l); }
        while let Some(st) = g.step_pitch() {
            let r = &st.record;
            let (Some(p), false) = (r.plate, r.bounced) else { continue };
            let z = &r.zone;
            let hw = z.half_width + ball_r;
            let (bot, top) = (z.bottom - ball_r, z.top + ball_r);
            let (ox, ozb, ozt) = ((p.x.abs() - hw).max(0.0), (bot - p.z).max(0.0), (p.z - top).max(0.0));
            let out = ox.hypot(ozb.max(ozt));
            let inside = (hw - p.x.abs()).min(p.z - bot).min(top - p.z);
            let d = if out > 0.0 { out } else { -inside };
            if let Some(w) = csv.as_mut() {
                use std::io::Write;
                writeln!(w, "{},{},{},{:.2},{},{:?},{},{},{}", seed * 100 + st.batter as u64, r.count.balls, r.count.strikes, 100.0 * d, (r.swung && !r.check_swing) as u8, r.ty, r.decision.map_or(0, |dd| dd.swing as u8), r.decision.map_or(0, |dd| dd.heart as u8), r.approach as u8).unwrap();
            }
            let b = ((d + 0.20) / 0.02).floor();
            if b < 0.0 || b >= NB as f64 { continue }
            let b = b as usize;
            let sw = (r.swung && !r.check_swing) as u32 as f64;
            if let (Some(dd), Some(ti)) = (&r.decision, [PitchType::FourSeam, PitchType::Slider, PitchType::Curveball, PitchType::Changeup].iter().position(|t| *t == r.ty)) {
                let a = &mut sig[ti];
                a[0] += 1.0; a[1] += dd.aim.cov.r[0][0].sqrt(); a[2] += dd.aim.cov.r[1][1].sqrt();
                a[3] += (dd.aim.mean.x - p.x).powi(2); a[4] += (dd.aim.mean.y - p.z).powi(2); a[5] += dd.aim.w;
                let a = &mut sig2[(dd.aim.ty != r.ty) as usize][ti];
                a[0] += 1.0; a[1] += dd.aim.cov.r[0][0]; a[2] += dd.aim.cov.r[1][1];
                a[3] += (dd.aim.mean.x - p.x).powi(2); a[4] += (dd.aim.mean.y - p.z).powi(2);
                a[5] += (dd.aim.mean.x - p.x).powi(2) / dd.aim.cov.r[0][0]; a[6] += (dd.aim.mean.y - p.z).powi(2) / dd.aim.cov.r[1][1];
            }
            if let (Some(dd), true, false) = (&r.decision, r.swung, r.check_swing) {
                let k = if d < -0.085 { 0 } else if d < 0.0 { 1 } else if d < 0.085 { 2 } else if d < 0.255 { 3 } else { 4 };
                pcb[k][0] += 1.0; pcb[k][1] += dd.p_contact; pcb[k][2] += r.contact as u32 as f64;
                if let (Some(w), Some(e)) = (scsv.as_mut(), r.aim_error) {
                    use std::io::Write;
                    writeln!(w, "{:.2},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{},{},{:.3}", 100.0 * d, p.x, p.z, 0.5 * (z.bottom + z.top), e.x, e.y, e.z, r.contact as u8, r.batted.is_some() as u8, dd.p_contact).unwrap();
                }
            }
            if let (Some(c), Some(e)) = (r.commit_error, r.est_error) {
                late[0] += 1.0; late[1] += c.y * c.y; late[2] += e.y * e.y;
            }
            if let Some(dd) = &r.decision {
                let (x, y) = (p.z, dd.aim.mean.y);
                reg[0] += 1.0; reg[1] += x; reg[2] += y; reg[3] += x * x; reg[4] += x * y;
                let k = ((dd.p_strike * 10.0).floor() as usize).min(9);
                cal[k][0] += 1.0; cal[k][1] += dd.p_strike; cal[k][2] += r.in_zone as u32 as f64;
            }
            let mut add = |c: usize| { n[c][b] += 1.0; s[c][b] += sw; };
            add(0);
            add(1 + r.count.strikes.min(2) as usize);
            match r.ty { PitchType::FourSeam => add(4), PitchType::Slider => add(5), PitchType::Curveball => add(6), PitchType::Changeup => add(7), _ => {} }
            if out > 0.0 { if ox > ozb.max(ozt) { add(10) } else if ozb > 0.0 { add(8) } else { add(9) } }
        }
    }
    for (t, a) in ["FF", "SL", "CU", "CH"].iter().zip(sig) {
        let k = a[0].max(1.0);
        println!("{t}: believed σx {:.1} σz {:.1} cm; actual RMS error x {:.1} z {:.1} cm; weight of dominant mode {:.2}", 100.0 * a[1] / k, 100.0 * a[2] / k, 100.0 * (a[3] / k).sqrt(), 100.0 * (a[4] / k).sqrt(), a[5] / k);
    }
    for (w, name) in ["correct read", "misread"].iter().enumerate() {
        for (t, a) in ["FF", "SL", "CU", "CH"].iter().zip(sig2[w]) {
            let k = a[0].max(1.0);
            println!("{name} {t} n {:.0}: believed σx {:.1} σz {:.1} cm; RMS error x {:.1} z {:.1} cm; mean z² x {:.2} z {:.2}", a[0], 100.0 * (a[1] / k).sqrt(), 100.0 * (a[2] / k).sqrt(), 100.0 * (a[3] / k).sqrt(), 100.0 * (a[4] / k).sqrt(), a[5] / k, a[6] / k);
        }
    }
    {
        let [n, sx, sy, sxx, sxy] = reg;
        for (k, b) in ["heart", "edge in", "edge out", "chase", "waste"].iter().enumerate() {
            println!("{b:>8}: swings {:.0}, believed contact {:.3}, real contact {:.3}", pcb[k][0], pcb[k][1] / pcb[k][0].max(1.0), pcb[k][2] / pcb[k][0].max(1.0));
        }
        println!("swings n {:.0}: RMS height error at commit {:.1} cm, at end of adjustment {:.1} cm", late[0], 100.0 * (late[1] / late[0].max(1.0)).sqrt(), 100.0 * (late[2] / late[0].max(1.0)).sqrt());
        println!("believed height on true height: slope {:.3} (n {n:.0})", (sxy - sx * sy / n) / (sxx - sx * sx / n));
    }
    for (k, c) in cal.iter().enumerate() {
        println!("P(strike) {:.1}-{:.1}: n {:6.0} believed {:.3} actual {:.3}", k as f64 / 10.0, (k + 1) as f64 / 10.0, c[0], c[1] / c[0].max(1.0), c[2] / c[0].max(1.0));
    }
    // Summary per column: plateau (mean of −20..−10), floor (mean of +26..+40), the distance where
    // the curve crosses halfway, and the 75%→25% width (linear interpolation).
    for (c, name) in cols.iter().enumerate() {
        let rate = |lo: usize, hi: usize| { let (a, b) = (lo..hi).fold((0.0, 0.0), |(a, b), k| (a + s[c][k], b + n[c][k])); a / b.max(1.0) };
        let (pl, fl) = (rate(0, 5), rate(23, 30));
        let cross = |f: f64| { let t = fl + f * (pl - fl); (0..NB - 1).find_map(|k| { let (a, b) = (s[c][k] / n[c][k].max(1.0), s[c][k + 1] / n[c][k + 1].max(1.0)); if a >= t && b < t { Some(-19.0 + 2.0 * k as f64 + 2.0 * (a - t) / (a - b)) } else { None } }) };
        let (h, q3, q1) = (cross(0.5), cross(0.75), cross(0.25));
        println!("{name:>7}: plateau {:5.1}  floor {:4.1}  halfway {:+5.1} cm  width {:5.1} cm", 100.0 * pl, 100.0 * fl, h.unwrap_or(f64::NAN), q1.zip(q3).map_or(f64::NAN, |(a, b)| a - b));
    }
    print!("  d cm  ");
    for c in cols { print!("| {c:>12} "); }
    println!();
    for b in 0..NB {
        print!("{:+4}..{:+3}", -20 + 2 * b as i32, -18 + 2 * b as i32);
        for c in 0..cols.len() {
            if n[c][b] < 20.0 { print!("| {:>12} ", "—") } else { print!("| {:5.1} ({:5}) ", 100.0 * s[c][b] / n[c][b], n[c][b] as u64) }
        }
        println!();
    }
}
