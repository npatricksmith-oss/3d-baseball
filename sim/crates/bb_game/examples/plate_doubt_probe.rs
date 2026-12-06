//! Is the batter honest about where the pitch will cross? (Plate-discipline note §40.) By
//! pitch type, strikes and his own doubt: his plate error across over his own SD (honest: RMS
//! 1), the same in height, and the same for his prior. Usage: `plate_doubt_probe [games] [seed0]`.
//! Diagnostic only.
use bb_game::game::Game;
use bb_observe::PitchType;
#[derive(Default, Clone, Copy)]
struct Acc { n: f64, e: f64, e2: f64, s: f64, z2: f64, pz: f64, pz2: f64, hz2: f64, hpz2: f64, ed: f64, d2: f64 }
fn main() {
    let games: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(60);
    let seed0: u64 = std::env::args().nth(2).and_then(|s| s.parse().ok()).unwrap_or(0);
    let mut by: std::collections::BTreeMap<(u8, u8), Acc> = Default::default();
    for seed in seed0..seed0 + games {
        let mut g = Game::with_population(seed, true, &bb_game::population::Population::default());
        while let Some(st) = g.step_pitch() {
            let r = &st.record;
            let (Some(d), Some(p), Some(_)) = (&r.decision, r.plate, r.t_plate) else { continue };
            if d.aim.ty != r.ty { continue }
            let Some(tb) = r.type_post.iter().find(|t| t.ty == r.ty) else { continue };
            let c = &d.aim;
            let (ex, sx) = (p.x - c.mean.x, c.cov.r[0][0].max(1e-12).sqrt());
            let (ez, sz) = (p.z - c.mean.y, c.cov.r[1][1].max(1e-12).sqrt());
            let (dx, psx) = (p.x - tb.prior[0].0, tb.prior[0].1.max(1e-6));
            let (dz, psz) = (p.z - tb.prior[1].0, tb.prior[1].1.max(1e-6));
            for key in [(r.ty as u8, 0u8), (0, 0), (0, 1 + r.count.strikes.min(2) as u8), (100 + ((sx * 100.0) as u8).min(9), 0)] {
                let a = by.entry(key).or_default();
                a.n += 1.0; a.e += ex; a.e2 += ex * ex; a.s += sx; a.z2 += (ex / sx).powi(2);
                a.pz += dx / psx; a.pz2 += (dx / psx).powi(2);
                a.hz2 += (ez / sz).powi(2); a.hpz2 += (dz / psz).powi(2);
                a.ed += ex * dx; a.d2 += dx * dx;
            }
        }
    }
    println!("key            n   mean e cm  SD e cm  believed SD cm  RMS z across  prior z mean  prior z RMS across  RMS z height  prior z RMS height  slope e on (true - prior mean)");
    for ((k, sub), a) in &by {
        let n = a.n.max(1.0);
        let name = if *k >= 100 { format!("believed SD {}-{} cm", k - 100, k - 99) } else if *k == 0 { if *sub == 0 { "all".into() } else { format!("{} strikes", sub - 1) } } else { format!("{:?}", PitchType::ALL[*k as usize - 1]) };
        let m = a.e / n;
        println!("{name:22} {:6.0}  {:+6.2}  {:6.2}  {:6.2}  {:5.2}  {:+5.2}  {:5.2}  {:5.2}  {:5.2}  {:+5.2}", a.n, 100.0 * m, 100.0 * (a.e2 / n - m * m).max(0.0).sqrt(), 100.0 * a.s / n, (a.z2 / n).sqrt(), a.pz / n, (a.pz2 / n).sqrt(), (a.hz2 / n).sqrt(), (a.hpz2 / n).sqrt(), a.ed / a.d2.max(1e-12));
    }
}
