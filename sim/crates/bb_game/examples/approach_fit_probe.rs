//! Refit of `batter::APPROACH_SHARE` (owner Q100/Q110 method; plate-discipline note §37): per count,
//! on heart pitches (band rule of `chase_band_probe`), the weighing decision's swing rate and a
//! sitting batter's (`decision.swing || decision.heart`) over every pitch with a decision, the
//! swing rate as played, and the take or sit share that brings the heart swing rate to MLB's
//! (§19). It fits on the decision at commit, before any check swing (review 2026-12-04 P3-1). Usage: `approach_fit_probe [games] [seed0]`. Diagnostic only.
use bb_game::game::Game;

const MLB: [[f64; 2]; 4] = [[0.495, 0.814], [0.639, 0.842], [0.654, 0.842], [0.188, 0.819]];

fn main() {
    let games: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(100);
    let seed0: u64 = std::env::args().nth(2).and_then(|s| s.parse().ok()).unwrap_or(0);
    let ball_r = 0.0366;
    let mut a = [[[0.0f64; 4]; 3]; 4];
    for seed in seed0..seed0 + games {
        let mut g = Game::with_population(seed, true, &bb_game::population::Population::default());
        while let Some(st) = g.step_pitch() {
            let r = &st.record;
            let (Some(p), false) = (r.plate, r.bounced) else { continue };
            let z = &r.zone;
            let hw = z.half_width + ball_r;
            let (bot, top) = (z.bottom - ball_r, z.top + ball_r);
            let inside = (hw - p.x.abs()).min(p.z - bot).min(top - p.z);
            if inside <= 0.085 { continue; }
            let Some(d) = &r.decision else { continue };
            let c = &mut a[r.count.balls.min(3) as usize][r.count.strikes.min(2) as usize];
            c[0] += 1.0; c[1] += d.swing as u32 as f64; c[2] += (d.swing || d.heart) as u32 as f64;
            c[3] += (r.swung && !r.check_swing) as u32 as f64;
        }
    }
    println!("count  n  weigh%  sit%  played%  MLB%  -> take share / sit share");
    for b in 0..4 { for s in 0..3 {
        let c = a[b][s]; let n = c[0].max(1.0);
        let (w, h, pl) = (c[1] / n, c[2] / n, c[3] / n);
        let fit = if s < 2 { let m = MLB[b][s]; if w >= m { format!("take {:.3}", 1.0 - m / w.max(1e-9)) } else { format!("sit {:.3}", ((m - w) / (h - w).max(1e-9)).min(1.0)) } } else { String::from("-") };
        println!("{b}-{s} {:5.0} {:6.1} {:6.1} {:6.1} {:6} {fit}", c[0], 100.0 * w, 100.0 * h, 100.0 * pl, if s < 2 { format!("{:.1}", 100.0 * MLB[b][s]) } else { "-".into() });
    } }
}
