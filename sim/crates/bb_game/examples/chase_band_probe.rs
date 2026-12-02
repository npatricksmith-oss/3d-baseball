//! Swing decisions by where the pitch crossed, in games (Statcast-like attack bands; distances
//! from the edge of the zone widened by the ball's radius, as `run_env_diag`): heart (more than
//! 8.5 cm inside), shadow in (0–8.5 cm inside), shadow out (0–8.5 cm out), chase (8.5–25.5 cm),
//! waste. MLB swing rates (Savant swing/take, 2024, via FanGraphs): heart 73, shadow 52 (in the
//! zone 59.9, just off it 43.6), chase 23, waste 5. Per band: swing %, the batter's believed
//! P(strike) and his distorted one at commit, mean EV(swing) − EV(take), and the share of each
//! band by count (two strikes). Usage: `chase_band_probe [games] [seed0]`. Diagnostic only.
use bb_game::game::Game;

#[derive(Default, Clone, Copy)]
struct A { n: f64, sw: f64, ps: f64, pt: f64, dev: f64, nd: f64, n2: f64, sw2: f64, evs: f64, evt: f64 }

fn main() {
    let games: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(100);
    let seed0: u64 = std::env::args().nth(2).and_then(|s| s.parse().ok()).unwrap_or(0);
    let ball_r = 0.0366;
    let mut acc = [A::default(); 5];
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
            let a = &mut acc[k];
            let sw = (r.swung && !r.check_swing) as u32 as f64;
            a.n += 1.0; a.sw += sw;
            if r.count.strikes == 2 { a.n2 += 1.0; a.sw2 += sw; }
            if let Some(d) = &r.decision { a.nd += 1.0; a.ps += d.p_strike; a.pt += d.p_strike_perceived; a.dev += d.ev_swing - d.ev_take; a.evs += d.ev_swing; a.evt += d.ev_take; }
        }
    }
    let tot: f64 = acc.iter().map(|a| a.n).sum();
    println!("band        share%  swing%  (2 str: share of band, swing%)  P(strike) believed / distorted  EV swing, take, diff");
    for (k, name) in ["heart", "shadow in", "shadow out", "chase", "waste"].iter().enumerate() {
        let a = acc[k]; let nd = a.nd.max(1.0);
        println!("{name:11} {:6.1} {:7.1}   ({:4.1}%, {:5.1}%)   {:.3} / {:.3}   {:+.3} {:+.3} {:+.3}", 100.0 * a.n / tot, 100.0 * a.sw / a.n,
            100.0 * a.n2 / a.n, 100.0 * a.sw2 / a.n2.max(1.0), a.ps / nd, a.pt / nd, a.evs / nd, a.evt / nd, a.dev / nd);
    }
}
