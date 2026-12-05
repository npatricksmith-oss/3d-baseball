//! Is the batter's belief about the pitch type honest by his own evidence? (Review 2026-12-04
//! honest-discipline P2-1; plate-discipline note §38.) Uses his weight on every type at commit
//! (`PitchRecord::type_post`, unmerged), not the merged `read_weight`.
//!
//! A. Every (pitch, type) weight, binned: the share of them that are the true type should equal
//!    the bin's mean weight. Split by the type's group (fastball FF/SI/FC, breaking, off-speed).
//! B. His weight on "some fastball" against the share that are fastballs.
//! C. His top type: weight against exactly right / right group / wrong group, by read group.
//! D. The old probe's table (merged `read_weight`), split by whether a twin was merged in.
//! E. True type against top read, with the true type's mean weight.
//!
//! Usage: `type_read_probe [games] [seed0]`. `BB_TWO_STRIKES=1`: two-strike pitches only.
//! Diagnostic only.
use bb_game::game::Game;
use bb_observe::PitchType;

fn group(t: PitchType) -> usize {
    match t {
        PitchType::FourSeam | PitchType::Sinker | PitchType::Cutter => 0,
        PitchType::Changeup | PitchType::Splitter => 2,
        _ => 1,
    }
}

const GN: [&str; 3] = ["fastball", "breaking", "off-speed"];

#[derive(Clone, Copy, Default)]
struct Cell {
    n: f64,
    w: f64,
    hit: f64,
    hit2: f64,
}

impl Cell {
    fn add(&mut self, w: f64, hit: bool, hit2: bool) {
        self.n += 1.0;
        self.w += w;
        self.hit += hit as u32 as f64;
        self.hit2 += hit2 as u32 as f64;
    }
}

fn bin(w: f64) -> usize {
    ((w * 10.0) as usize).min(9)
}

fn main() {
    let games: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(60);
    let seed0: u64 = std::env::args().nth(2).and_then(|s| s.parse().ok()).unwrap_or(0);
    let two = std::env::var("BB_TWO_STRIKES").is_ok();
    let mut a = [[Cell::default(); 10]; 4]; // [type group or 3 = all][bin]
    let mut b = [Cell::default(); 10];
    let mut c = [[Cell::default(); 10]; 3]; // [read group][bin]
    let mut d = [[[Cell::default(); 10]; 2]; 2]; // [merged][read group fastball / other][bin]
    let mut e = [[Cell::default(); 10]; 10]; // [true type][top read]
    let mut etw = [0.0f64; 10];
    let mut brier = [[0.0f64; 2]; 3]; // [true group][n, sum (1 - w_true)^2]
    let mut n_pitch = 0.0;
    // F: [evidence: prior, prior+spin, prior+path, all][type group][bin]
    let mut f = [[[Cell::default(); 10]; 3]; 4];
    // G: [true FF / true CH][n, prior, path, spin, t FF hyp, t CH hyp, t true]
    let mut gq = [[0.0f64; 7]; 2];
    // H: [previous pitch: none, fastball, other][type group][bin]
    let mut hh = [[[Cell::default(); 10]; 3]; 3];
    let mut prev: Option<PitchType> = None;
    // K: his weight on a type by where he believes the pitch will cross:
    // [believed height: low, middle, high third of the zone or beyond][type group][bin]
    let mut kk = [[[Cell::default(); 10]; 3]; 3];
    // True plate height relative to the zone's middle by true group: [n, sum, sum²], and across.
    let mut loc = [[[0.0f64; 3]; 2]; 3];
    // J: his error over his own doubt at commit, for his top type when it is the true type:
    // [x, height, time][n, sum z, sum z²]
    let mut zj = [[0.0f64; 3]; 3];
    // I: true flight time minus what he expected for the true type before the pitch, s:
    // [true group][first pitch / later][n, sum, sum of squares]
    let mut ti = [[[0.0f64; 3]; 2]; 3];
    // Pitch-to-pitch spread of the true flight time within one game, side and type:
    // key (seed, top or bottom by batter parity is not known here, so by pitcher's release side and type).
    let mut within: std::collections::BTreeMap<(u64, bool, u8), [f64; 3]> = std::collections::BTreeMap::new();
    for seed in seed0..seed0 + games {
        let mut g = Game::with_population(seed, true, &bb_game::population::Population::default());
        while let Some(st) = g.step_pitch() {
            let r = &st.record;
            if r.type_post.is_empty() || (two && r.count.strikes < 2) {
                continue;
            }
            n_pitch += 1.0;
            let tg = group(r.ty);
            let mut pf = 0.0;
            let mut top = (r.type_post[0].ty, r.type_post[0].w);
            let mut wt = 0.0;
            for tb in &r.type_post {
                let (ty, w) = (tb.ty, tb.w);
                let hit = ty == r.ty;
                a[group(ty)][bin(w)].add(w, hit, hit);
                a[3][bin(w)].add(w, hit, hit);
                if group(ty) == 0 {
                    pf += w;
                }
                if w > top.1 {
                    top = (ty, w);
                }
                if hit {
                    wt = w;
                }
            }
            b[bin(pf)].add(pf, tg == 0, tg == 0);
            c[group(top.0)][bin(top.1)].add(top.1, top.0 == r.ty, group(top.0) == tg);
            let merged = (r.read_weight > top.1 + 1e-9) as usize;
            let rg = (group(r.read) != 0) as usize;
            d[merged][rg][bin(r.read_weight)].add(r.read_weight, r.read == r.ty, group(r.read) == tg);
            e[r.ty as usize - 1][top.0 as usize - 1].add(wt, true, true);
            etw[r.ty as usize - 1] += wt;
            brier[tg][0] += 1.0;
            brier[tg][1] += (1.0 - wt) * (1.0 - wt);
            // F: the weights each part of his evidence would give alone.
            for (k, parts) in [[true, false, false], [true, false, true], [true, true, false], [true, true, true]].iter().enumerate() {
                let lw: Vec<f64> = r.type_post.iter().map(|t| t.log_prior * parts[0] as u32 as f64 + t.log_path * parts[1] as u32 as f64 + t.log_spin * parts[2] as u32 as f64).collect();
                let mx = lw.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
                let tot: f64 = lw.iter().map(|l| (l - mx).exp()).sum();
                for (t, l) in r.type_post.iter().zip(&lw) {
                    let w = (l - mx).exp() / tot;
                    f[k][group(t.ty)][bin(w)].add(w, t.ty == r.ty, false);
                }
            }
            let ff = r.type_post.iter().find(|t| t.ty == PitchType::FourSeam);
            let ch = r.type_post.iter().find(|t| t.ty == PitchType::Changeup);
            if let (Some(ff), Some(ch), Some(tp)) = (ff, ch, r.t_plate) {
                let row = match r.ty {
                    PitchType::FourSeam => Some(0),
                    PitchType::Changeup => Some(1),
                    _ => None,
                };
                if let Some(row) = row {
                    for (q, v) in gq[row].iter_mut().zip([1.0, ff.log_prior - ch.log_prior, ff.log_path - ch.log_path, ff.log_spin - ch.log_spin, ff.t_plate, ch.t_plate, tp]) {
                        *q += v;
                    }
                }
            }
            if let (Some(tb), Some(tp)) = (r.type_post.iter().find(|t| t.ty == r.ty), r.t_plate) {
                let k = (r.count.balls == 0 && r.count.strikes == 0) as usize;
                let dt = tp - tb.t_plate_prior;
                let q = &mut ti[tg][1 - k];
                q[0] += 1.0;
                q[1] += dt;
                q[2] += dt * dt;
                let w = within.entry((seed, st.batter >> 8 == 0, r.ty as u8)).or_insert([0.0; 3]);
                w[0] += 1.0;
                w[1] += tp;
                w[2] += tp * tp;
            }
            if let (Some(d), Some(p), Some(tp)) = (&r.decision, r.plate, r.t_plate) {
                if d.aim.ty == r.ty {
                    let c = &d.aim;
                    for (i, e) in [p.x - c.mean.x, p.z - c.mean.y, tp - c.mean.z].into_iter().enumerate() {
                        let z = e / c.cov.r[i][i].max(1e-12).sqrt();
                        zj[i][0] += 1.0;
                        zj[i][1] += z;
                        zj[i][2] += z * z;
                    }
                }
            }
            if let Some(d) = &r.decision {
                let (mid, hh) = (0.5 * (r.zone.bottom + r.zone.top), 0.5 * (r.zone.top - r.zone.bottom));
                let u = (d.aim.mean.y - mid) / hh;
                let band = if u < -1.0 / 3.0 { 0 } else if u < 1.0 / 3.0 { 1 } else { 2 };
                for tb in &r.type_post {
                    kk[band][group(tb.ty)][bin(tb.w)].add(tb.w, tb.ty == r.ty, false);
                }
                if let Some(p) = r.plate {
                    for (i, v) in [p.z - mid, p.x].into_iter().enumerate() {
                        loc[tg][i][0] += 1.0;
                        loc[tg][i][1] += v;
                        loc[tg][i][2] += v * v;
                    }
                }
            }
            let first = r.count.balls == 0 && r.count.strikes == 0;
            let pk = match (first, prev) {
                (true, _) | (_, None) => 0,
                (_, Some(p)) if group(p) == 0 => 1,
                _ => 2,
            };
            for tb in &r.type_post {
                hh[pk][group(tb.ty)][bin(tb.w)].add(tb.w, tb.ty == r.ty, false);
            }
            prev = Some(r.ty);
        }
    }
    let lab = |i: usize| format!("{:.1}-{:.1}", i as f64 / 10.0, (i + 1) as f64 / 10.0);
    println!("{games} games from seed {seed0}{}: {n_pitch:.0} pitches", if two { ", two strikes only" } else { "" });
    println!("\nA. his weight on a type against the share that are that type   [n  mean weight  share true]");
    println!("   bin      all                    fastball types         breaking types         off-speed types");
    for i in 0..10 {
        let mut s = format!("   {}", lab(i));
        for g in [3, 0, 1, 2] {
            let x = a[g][i];
            s += &format!("  {:7.0} {:.3} {:.3}", x.n, x.w / x.n.max(1.0), x.hit / x.n.max(1.0));
        }
        println!("{s}");
    }
    for (g, name) in [(3, "all"), (0, GN[0]), (1, GN[1]), (2, GN[2])] {
        // Expected calibration error: the mean |weight − share true| over bins, by count.
        let n: f64 = a[g].iter().map(|x| x.n).sum();
        let ece: f64 = a[g].iter().map(|x| (x.w - x.hit).abs()).sum::<f64>() / n.max(1.0);
        println!("   {name}: mean |weight − share true| over bins {:.4}", ece);
    }
    println!("\nB. his weight on 'some fastball' against the share that are fastballs   [n  mean weight  share fastball]");
    for i in 0..10 {
        let x = b[i];
        if x.n > 0.0 {
            println!("   {}  {:7.0} {:.3} {:.3}", lab(i), x.n, x.w / x.n, x.hit / x.n);
        }
    }
    println!("\nC. his top type (unmerged)   [n  mean weight  exactly right  right group]");
    println!("   bin      reads a fastball               reads a breaking ball          reads off-speed");
    for i in 0..10 {
        if c.iter().all(|x| x[i].n == 0.0) {
            continue;
        }
        let mut s = format!("   {}", lab(i));
        for g in 0..3 {
            let x = c[g][i];
            s += &format!("  {:7.0} {:.3} {:.3} {:.3}", x.n, x.w / x.n.max(1.0), x.hit / x.n.max(1.0), x.hit2 / x.n.max(1.0));
        }
        println!("{s}");
    }
    for g in 0..3 {
        let (n, w, h, h2) = c[g].iter().fold((0.0, 0.0, 0.0, 0.0), |s, x| (s.0 + x.n, s.1 + x.w, s.2 + x.hit, s.3 + x.hit2));
        println!("   reads {}: n {:.0}, mean weight {:.3}, exactly right {:.3}, right group {:.3}", GN[g], n, w / n.max(1.0), h / n.max(1.0), h2 / n.max(1.0));
    }
    println!("\nD. the merged read weight (old probe)   [n  mean weight  exactly right  right group]");
    println!("   bin      fastball, no twin              fastball, twin merged          other, no twin                 other, twin merged");
    for i in 0..10 {
        if d.iter().all(|m| m.iter().all(|x| x[i].n == 0.0)) {
            continue;
        }
        let mut s = format!("   {}", lab(i));
        for rg in 0..2 {
            for mg in 0..2 {
                let x = d[mg][rg][i];
                s += &format!("  {:7.0} {:.3} {:.3} {:.3}", x.n, x.w / x.n.max(1.0), x.hit / x.n.max(1.0), x.hit2 / x.n.max(1.0));
            }
        }
        println!("{s}");
    }
    println!("\nE. true type (rows) against his top read (columns), share of the row; last column his mean weight on the true type");
    let names = ["FF", "SI", "FC", "SL", "ST", "SV", "CU", "KC", "CH", "FS"];
    println!("          n {}", names.iter().map(|n| format!("{n:>6}")).collect::<String>());
    for t in 0..10 {
        let n: f64 = e[t].iter().map(|x| x.n).sum();
        if n == 0.0 {
            continue;
        }
        let row: String = e[t].iter().map(|x| format!("{:6.3}", x.n / n)).collect();
        println!("   {} {:6.0} {row}  {:.3}", names[t], n, etw[t] / n);
    }
    println!("\nF. the weight each part of his evidence would give alone   [n  mean weight  share true]");
    for (g, name) in [(0, "fastball types"), (2, "off-speed types"), (1, "breaking types")] {
        println!("   {name}: bin   expectation only        + spin                  + path and timing       all");
        for i in 0..10 {
            let mut s = format!("   {}", lab(i));
            for k in 0..4 {
                let x = f[k][g][i];
                s += &format!("  {:7.0} {:.3} {:.3}", x.n, x.w / x.n.max(1.0), x.hit / x.n.max(1.0));
            }
            println!("{s}");
        }
    }
    println!("\nG. four-seam hypothesis minus changeup hypothesis, mean log weight by part; believed and true flight time, ms");
    for (row, name) in ["true four-seam", "true changeup"].iter().enumerate() {
        let q = gq[row];
        let n = q[0].max(1.0);
        println!("   {name}: n {:.0}  expectation {:+.2}  path and timing {:+.2}  spin {:+.2}   flight time: as a four-seam {:.1}, as a changeup {:.1}, true {:.1}",
            q[0], q[1] / n, q[2] / n, q[3] / n, 1e3 * q[4] / n, 1e3 * q[5] / n, 1e3 * q[6] / n);
    }
    println!("\nH. by the pitch before in the plate appearance   [n  mean weight  share true]");
    for (g, name) in [(0, "fastball types"), (2, "off-speed types")] {
        println!("   {name}: bin   first pitch             after a fastball        after another pitch");
        for i in 0..10 {
            let mut s = format!("   {}", lab(i));
            for k in 0..3 {
                let x = hh[k][g][i];
                s += &format!("  {:7.0} {:.3} {:.3}", x.n, x.w / x.n.max(1.0), x.hit / x.n.max(1.0));
            }
            println!("{s}");
        }
    }
    println!("\nI. true flight time minus what he expected for the true type before the pitch, ms   [n  mean  SD]   (his prior SD is {:.2} m/s of release speed)", bb_agents::batter::PRIOR_SPEED_SIGMA);
    for g in 0..3 {
        let mut s = format!("   true {:9}", GN[g]);
        for k in 0..2 {
            let q = ti[g][k];
            let n = q[0].max(1.0);
            let mean = q[1] / n;
            s += &format!("  {}: {:6.0} {:+6.1} {:5.1}", ["first pitch", "later pitches"][k], q[0], 1e3 * mean, 1e3 * (q[2] / n - mean * mean).max(0.0).sqrt());
        }
        println!("{s}");
    }
    let (mut wn, mut wss) = ([0.0f64; 3], [0.0f64; 3]);
    for ((_, _, ty), q) in &within {
        if q[0] < 5.0 {
            continue;
        }
        let g = group(PitchType::ALL[*ty as usize - 1]);
        wn[g] += q[0] - 1.0;
        wss[g] += q[2] - q[1] * q[1] / q[0];
    }
    for g in 0..3 {
        println!("   true {}: pitch-to-pitch SD of the true flight time for one pitcher in one game {:.1} ms", GN[g], 1e3 * (wss[g] / wn[g].max(1.0)).sqrt());
    }
    println!("\nJ. when his top type is right: his plate error divided by his own doubt at commit (honest: mean 0, SD 1)");
    for (i, name) in ["across", "height", "arrival time"].iter().enumerate() {
        let q = zj[i];
        let n = q[0].max(1.0);
        println!("   {name:12}: n {:.0}  mean {:+.2}  RMS {:.2}", q[0], q[1] / n, (q[2] / n).sqrt());
    }
    println!("\nK. his weight on a type by the height he believes the pitch will cross at   [n  mean weight  share true]");
    for (g, name) in [(0, "fastball types"), (2, "off-speed types"), (1, "breaking types")] {
        println!("   {name}: bin   low third or below      middle third            high third or above");
        for i in 0..10 {
            let mut s = format!("   {}", lab(i));
            for k in 0..3 {
                let x = kk[k][g][i];
                s += &format!("  {:7.0} {:.3} {:.3}", x.n, x.w / x.n.max(1.0), x.hit / x.n.max(1.0));
            }
            println!("{s}");
        }
    }
    println!("   where pitches really cross, cm   [height above the zone's middle: mean, SD;  across: mean, SD]");
    for g in 0..3 {
        let q = loc[g];
        let st = |q: [f64; 3]| { let n = q[0].max(1.0); let m = q[1] / n; (100.0 * m, 100.0 * (q[2] / n - m * m).max(0.0).sqrt()) };
        let (a, b) = (st(q[0]), st(q[1]));
        println!("   true {:9}: height {:+6.1} {:5.1}   across {:+6.1} {:5.1}", GN[g], a.0, a.1, b.0, b.1);
    }
    println!("\nBrier-style score, mean (1 − his weight on the true type)²:");
    for g in 0..3 {
        println!("   true {}: n {:.0}, {:.4}", GN[g], brier[g][0], brier[g][1] / brier[g][0].max(1.0));
    }
}
