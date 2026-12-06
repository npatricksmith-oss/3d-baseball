//! Where is his strike belief off? (Plate-discipline note §40.) Per axis and per edge, from his
//! dominant mode: his chance that the pitch is inside that pair of edges against how often it
//! is; his mixed belief against the call; and how far the truth is from his belief, signed away
//! from the middle of the zone. Usage: `strike_belief_probe [games]`. Diagnostic only.
use bb_agents::batter::phi;
use bb_game::game::Game;
fn main() {
    let games: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(60);
    let (hw, br) = (0.2159, 0.0369);
    // [group: across-inside, across-outside... see names][bin][n, believed, actual]
    let names = ["across, all", "height, believed low half", "height, believed high half", "height, right read only", "across, right read only", "whole zone (his mixed belief)", "whole zone, 0 strikes", "whole zone, 2 strikes"];
    let mut t = vec![[[0.0f64; 3]; 10]; names.len()];
    let mut bias = [[0.0f64; 3]; 4]; // outward error: [across, low, high, all height][n, sum, sum of believed sd]
    for seed in 0..games {
        let mut g = Game::with_population(seed, true, &bb_game::population::Population::default());
        while let Some(st) = g.step_pitch() {
            let r = &st.record;
            let (Some(d), Some(p)) = (&r.decision, r.plate) else { continue };
            let c = &d.aim;
            let (sx, sz) = (c.cov.r[0][0].max(1e-12).sqrt(), c.cov.r[1][1].max(1e-12).sqrt());
            let (z0, z1) = (r.zone.bottom - br, r.zone.top + br);
            let mid = 0.5 * (z0 + z1);
            let px = phi((hw + br - c.mean.x) / sx) - phi((-hw - br - c.mean.x) / sx);
            let pz = phi((z1 - c.mean.y) / sz) - phi((z0 - c.mean.y) / sz);
            let (ax, az) = ((p.x.abs() <= hw + br) as u32 as f64, (p.z >= z0 && p.z <= z1) as u32 as f64);
            let right = c.ty == r.ty;
            let mut add = |g: usize, pb: f64, a: f64| { let k = ((pb * 10.0) as usize).min(9); t[g][k][0] += 1.0; t[g][k][1] += pb; t[g][k][2] += a; };
            add(0, px, ax);
            add(if c.mean.y < mid { 1 } else { 2 }, pz, az);
            if right { add(3, pz, az); add(4, px, ax); }
            add(5, d.p_strike, r.in_zone as u32 as f64);
            if r.count.strikes == 0 { add(6, d.p_strike, r.in_zone as u32 as f64); }
            if r.count.strikes == 2 { add(7, d.p_strike, r.in_zone as u32 as f64); }
            // Outward error: truth minus belief, signed away from the zone's middle.
            let ox = c.mean.x.signum() * (p.x - c.mean.x);
            let oz = (c.mean.y - mid).signum() * (p.z - c.mean.y);
            for (i, (o, s)) in [(0, (ox, sx)), (if c.mean.y < mid { 1 } else { 2 }, (oz, sz)), (3, (oz, sz))] { bias[i][0] += 1.0; bias[i][1] += o; bias[i][2] += s; }
        }
    }
    for (g, name) in names.iter().enumerate() {
        println!("{name}:   bin  n  believed  actual");
        let (mut n, mut b, mut a) = (0.0, 0.0, 0.0);
        for k in 0..10 { let c = t[g][k]; n += c[0]; b += c[1]; a += c[2]; println!("   {:.1}-{:.1} {:6.0}  {:.3}  {:.3}", k as f64 / 10.0, (k + 1) as f64 / 10.0, c[0], c[1] / c[0].max(1.0), c[2] / c[0].max(1.0)); }
        println!("   all     {:6.0}  {:.3}  {:.3}", n, b / n.max(1.0), a / n.max(1.0));
    }
    for (i, name) in ["across", "height, believed low half", "height, believed high half", "height, all"].iter().enumerate() {
        println!("truth minus belief, away from the zone's middle, {name}: mean {:+.2} cm (his SD {:.1} cm), n {:.0}", 100.0 * bias[i][1] / bias[i][0].max(1.0), 100.0 * bias[i][2] / bias[i][0].max(1.0), bias[i][0]);
    }
}
