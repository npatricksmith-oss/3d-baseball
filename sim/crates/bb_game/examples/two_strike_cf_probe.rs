//! Counterfactual for plate-discipline note §35: how much of the two-strike chase comes from the
//! batter's believed contact chance off the plate? For weighing pitches, his commit decision is
//! recomputed with his believed contact chance replaced by the sim's real contact rate on full
//! swings in the same band and pitch group (fastball / other), keeping his value of contact.
//! Prints the weighing decision's swing % by strikes and band: as is, with real contact, with
//! no lean, with both. Usage: `two_strike_cf_probe [games] [seed0]`. Diagnostic only.
use bb_game::game::Game;
use bb_observe::PitchType;

fn v(b: u8, s: u8) -> f64 {
    const V: [[f64; 3]; 4] = [[0.000, -0.040, -0.090], [0.035, -0.010, -0.065], [0.100, 0.050, -0.025], [0.190, 0.150, 0.060]];
    V[b.min(3) as usize][s.min(2) as usize]
}

struct P { s: usize, k: usize, g: usize, ps: f64, pt: f64, pc: f64, evs: f64, kr: f64, br: f64, whiff: f64 }

fn main() {
    let games: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(60);
    let seed0: u64 = std::env::args().nth(2).and_then(|s| s.parse().ok()).unwrap_or(0);
    let ball_r = 0.0366;
    let mut con = [[[0.0f64; 2]; 2]; 5];
    let mut ps_ = Vec::new();
    for seed in seed0..seed0 + games {
        let mut g = Game::with_population(seed, true, &bb_game::population::Population::default());
        while let Some(st) = g.step_pitch() {
            let r = &st.record;
            let (Some(p), false) = (r.plate, r.bounced) else { continue };
            let z = &r.zone;
            let hw = z.half_width + ball_r;
            let (bot, top) = (z.bottom - ball_r, z.top + ball_r);
            let out = ((p.x.abs() - hw).max(0.0)).hypot((p.z - top).max(bot - p.z).max(0.0));
            let inside = (hw - p.x.abs()).min(p.z - bot).min(top - p.z);
            let k = if out > 0.0 { if out <= 0.085 { 2 } else if out <= 0.255 { 3 } else { 4 } } else if inside > 0.085 { 0 } else { 1 };
            let g = if matches!(r.ty, PitchType::FourSeam | PitchType::Sinker | PitchType::Cutter) { 0 } else { 1 };
            if r.swung && !r.check_swing { con[k][g][0] += 1.0; con[k][g][1] += r.contact as u32 as f64; }
            if r.approach != bb_agents::batter::Approach::Weigh { continue; }
            let Some(d) = &r.decision else { continue };
            let (b, s) = (r.count.balls, r.count.strikes);
            let v0 = v(b, s);
            let kr = if s >= 2 { -0.27 } else { v(b, s + 1) } - v0;
            let br = if b >= 3 { 0.32 } else { v(b + 1, s) } - v0;
            ps_.push(P { s: s.min(2) as usize, k, g, ps: d.p_strike, pt: d.p_strike_perceived, pc: d.p_contact, evs: d.ev_swing, kr, br, whiff: kr });
        }
    }
    let mut out = [[[[0.0f64; 5]; 5]; 3]; 1];
    for p in &ps_ {
        let real = con[p.k][p.g][1] / con[p.k][p.g][0].max(1.0);
        let cval = p.whiff + (p.evs - p.whiff) / p.pc.max(1e-3);
        let evs_r = p.whiff + real * (cval - p.whiff);
        let take = |q: f64| q * p.kr + (1.0 - q) * p.br;
        let o = &mut out[0][p.s][p.k];
        o[0] += 1.0;
        o[1] += (p.evs > take(p.pt)) as u32 as f64;
        o[2] += (evs_r > take(p.pt)) as u32 as f64;
        o[3] += (p.evs > take(p.ps)) as u32 as f64;
        o[4] += (evs_r > take(p.ps)) as u32 as f64;
    }
    println!("real contact on full swings, fastball/other: {}", (0..5).map(|k| format!("{:.2}/{:.2}", con[k][0][1] / con[k][0][0].max(1.0), con[k][1][1] / con[k][1][0].max(1.0))).collect::<Vec<_>>().join("  "));
    for (j, name) in ["as is", "real contact", "no lean", "both"].iter().enumerate() {
        println!("{name}:");
        for s in 0..3 { print!("  {s} strikes:"); for k in 0..5 { let o = out[0][s][k]; print!(" {:5.1}", 100.0 * o[j + 1] / o[0].max(1.0)); } println!(); }
    }
}
