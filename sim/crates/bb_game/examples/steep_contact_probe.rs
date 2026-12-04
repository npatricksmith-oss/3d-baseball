//! Where the sim's steep batted balls (launch below −10°) first meet the ground, and how close
//! they pass the batter's body (the HBP cylinder, extended to the ground). PA lab, average R/R,
//! calibrated knobs. Diagnostic only. Usage: `steep_contact_probe [pas] [seed]`.
use bb_game::pa::{Knobs, Matchup, PA_PLAY_STRIDE, simulate_pa};
use bb_physics::flight::{Crossing, DT_BATTED, fly};

fn q(v: &mut Vec<f64>) -> String {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let p = |f: f64| v[((v.len() - 1) as f64 * f) as usize];
    if v.is_empty() { return "—".into() }
    format!("{:6.2} {:6.2} {:6.2} {:6.2} {:6.2}", p(0.1), p(0.25), p(0.5), p(0.75), p(0.9))
}

fn main() {
    let n: u32 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(3000);
    let seed: u64 = std::env::args().nth(2).and_then(|s| s.parse().ok()).unwrap_or(1);
    let mut mu = Matchup::average();
    mu.knobs = Knobs::calibrated_m3();
    let bands = [(-90.0, -30.0, "< -30"), (-30.0, -10.0, "-30..-10")];
    let mut land: Vec<Vec<f64>> = vec![vec![]; 2];
    let mut ev: Vec<Vec<f64>> = vec![vec![]; 2];
    let mut body: Vec<Vec<f64>> = vec![vec![]; 2];
    let mut cy: Vec<Vec<f64>> = vec![vec![]; 2];
    let mut spr: Vec<Vec<f64>> = vec![vec![]; 2];
    for i in 0..n {
        let pa = simulate_pa(&mu, seed, i * PA_PLAY_STRIDE);
        for r in &pa.pitches {
            let Some((t0, s)) = r.contact_state else { continue };
            let la = s.v.z.atan2(s.v.x.hypot(s.v.y)).to_degrees();
            let Some(j) = bands.iter().position(|b| la >= b.0 && la < b.1) else { continue };
            let tr = fly(&mu.env, s, t0, DT_BATTED, &[Crossing::ZBelow(0.0)], 3.0);
            let e = tr.last().s.r;
            land[j].push(e.x.hypot(e.y));
            spr[j].push((-e.x).atan2(e.y).to_degrees()); // pull-positive for a RHB
            ev[j].push(s.v.norm() / 0.44704);
            cy[j].push(s.r.y);
            // closest approach to the body axis (x = −0.80, y = −0.05 + 0.12), any height ≤ 1 m
            let (bx, by) = (-0.80, 0.07);
            let d = tr.knots.iter().filter(|k| k.s.r.z < 1.0).map(|k| (k.s.r.x - bx).hypot(k.s.r.y - by)).fold(f64::INFINITY, f64::min);
            body[j].push(d);
        }
    }
    println!("p10 p25 p50 p75 p90");
    for (j, b) in bands.iter().enumerate() {
        println!("{:9} n {:5} | first landing from plate apex, m: {}", b.2, land[j].len(), q(&mut land[j].clone()));
        println!("{:9}         | landing direction, ° pull+:    {}", "", q(&mut spr[j].clone()));
        println!("{:9}         | exit speed, mph:                {}", "", q(&mut ev[j].clone()));
        println!("{:9}         | contact y, m:                   {}", "", q(&mut cy[j].clone()));
        println!("{:9}         | closest to body axis, m:        {}", "", q(&mut body[j].clone()));
    }
}
