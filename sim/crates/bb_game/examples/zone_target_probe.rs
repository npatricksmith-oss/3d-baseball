//! Pitchers' zone targets in games: by pitch type and count group (ahead, even, behind, two
//! strikes), the share of pitches thrown, the share aimed in the zone, the share that arrived in
//! the zone, and the arrival in the zone when aimed in and when aimed out. Also the miss
//! (arrival minus target) SD. Usage: `zone_target_probe [games] [seed0]`. Diagnostic only.
use bb_game::game::Game;
use bb_observe::PitchType;

#[derive(Default, Clone, Copy)]
struct A { n: f64, ai: f64, zi: f64, in_in: f64, in_out: f64, mx: [f64; 2], mz: [f64; 2], nm: f64 }

fn main() {
    let games: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(100);
    let seed0: u64 = std::env::args().nth(2).and_then(|s| s.parse().ok()).unwrap_or(0);
    let types = [PitchType::FourSeam, PitchType::Sinker, PitchType::Cutter, PitchType::Slider, PitchType::Sweeper, PitchType::Curveball, PitchType::Changeup, PitchType::Splitter];
    let mut acc = vec![[A::default(); 5]; types.len()];
    for seed in seed0..seed0 + games {
        let mut g = Game::with_population(seed, true, &bb_game::population::Population::default());
        while let Some(st) = g.step_pitch() {
            let r = &st.record;
            let Some(i) = types.iter().position(|t| *t == r.ty) else { continue };
            let grp = bb_agents::batter::count_group(r.count);
            let z = &r.zone;
            let aimed_in = r.target.0.abs() <= z.half_width && r.target.1 >= z.bottom && r.target.1 <= z.top;
            for k in [grp, 4] {
                let a = &mut acc[i][k];
                a.n += 1.0;
                a.ai += aimed_in as u32 as f64;
                a.zi += r.in_zone as u32 as f64;
                if aimed_in { a.in_in += r.in_zone as u32 as f64 } else { a.in_out += r.in_zone as u32 as f64 }
                if let Some(p) = r.plate { let (dx, dz) = (p.x - r.target.0, p.z - r.target.1); a.mx[0] += dx * dx; a.mz[0] += dz * dz; a.nm += 1.0; }
            }
        }
    }
    let tot: f64 = acc.iter().map(|a| a[4].n).sum();
    for (k, name) in ["ahead", "even", "behind", "2 str", "ALL"].iter().enumerate() {
        let n: f64 = acc.iter().map(|a| a[k].n).sum(); let zi: f64 = acc.iter().map(|a| a[k].zi).sum();
        println!("all types {name:6} share {:5.1}%  zone {:5.1}%", 100.0 * n / tot, 100.0 * zi / n.max(1.0));
    }
    println!("type      grp   share%  aimed-in%  zone%  zone|aimed-in  zone|aimed-out  miss rms x,z cm");
    for (i, t) in types.iter().enumerate() {
        if acc[i][4].n == 0.0 { continue }
        for (k, name) in ["ahead", "even", "behind", "2 str", "ALL"].iter().enumerate() {
            let a = acc[i][k];
            if a.n == 0.0 { continue }
            let nin = a.ai.max(1.0); let nout = (a.n - a.ai).max(1.0);
            println!("{:9?} {:6} {:6.1} {:9.1} {:6.1} {:13.1} {:14.1}   {:5.1} {:5.1}", t, name, 100.0 * a.n / tot, 100.0 * a.ai / a.n, 100.0 * a.zi / a.n,
                100.0 * a.in_in / nin, 100.0 * a.in_out / nout, 100.0 * (a.mx[0] / a.nm.max(1.0)).sqrt(), 100.0 * (a.mz[0] / a.nm.max(1.0)).sqrt());
        }
    }
}
