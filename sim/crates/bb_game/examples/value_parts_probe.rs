//! Plate-discipline note §36: the parts of the batter's swing-or-take value by count and band,
//! next to the sim's own outcomes, for comparison with MLB's measured values
//! (`analysis/statcast/contact_value_by_count.py`). Weighing pitches only (decision recorded).
//! Per count and band: n, swing % (all approaches), his believed P(strike), believed contact
//! chance, real contact on his full swings, his believed value of contact (implied: whiff +
//! (EV swing − whiff)/contact chance), EV swing, EV take, swing − take; the sim's real foul share
//! of contact. Values are relative to the count, in runs. Usage: `value_parts_probe [games] [seed0]`.
use bb_game::game::Game;

fn v(b: u8, s: u8) -> f64 {
    const V: [[f64; 3]; 4] = [[0.000, -0.040, -0.090], [0.035, -0.010, -0.065], [0.100, 0.050, -0.025], [0.190, 0.150, 0.060]];
    V[b.min(3) as usize][s.min(2) as usize]
}

fn main() {
    let games: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(60);
    let seed0: u64 = std::env::args().nth(2).and_then(|s| s.parse().ok()).unwrap_or(0);
    let ball_r = 0.0366;
    // [balls][strikes][band][stat]
    let mut a = vec![[[[0.0f64; 14]; 5]; 3]; 4];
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
            let (b, s) = (r.count.balls.min(3), r.count.strikes.min(2));
            let c = &mut a[b as usize][s as usize][k];
            let full = r.swung && !r.check_swing;
            c[0] += 1.0; c[1] += full as u32 as f64;
            if full { c[2] += 1.0; c[3] += r.contact as u32 as f64; }
            if r.contact { c[12] += 1.0; c[13] += (r.call == bb_game::pa::Call::Foul) as u32 as f64; }
            if r.approach != bb_agents::batter::Approach::Weigh { continue; }
            let Some(d) = &r.decision else { continue };
            let v0 = v(b, s);
            let whiff = if s >= 2 { -0.27 } else { v(b, s + 1) } - v0;
            c[4] += 1.0; c[5] += d.p_strike; c[6] += d.p_contact;
            c[7] += whiff + (d.ev_swing - whiff) / d.p_contact.max(1e-3);
            c[8] += d.ev_swing; c[9] += d.ev_take; c[10] += d.ev_swing - d.ev_take; c[11] += d.swing as u32 as f64;
        }
    }
    println!("count band       n  swing%  | weighing: n  P(str)  bel.con  real con  val(con)  EVswing  EVtake  sw-take  dec.sw% | real foul/contact");
    for b in 0..4 { for s in 0..3 { for (k, name) in ["heart", "shadow in", "shadow out", "chase", "waste"].iter().enumerate() {
        let c = a[b][s][k]; let w = c[4].max(1.0);
        println!("{b}-{s}  {name:10} {:5.0} {:6.1}  | {:5.0} {:6.3} {:7.2} {:8.2} {:+9.3} {:+8.3} {:+7.3} {:+8.3} {:6.1} | {:.2}", c[0], 100.0 * c[1] / c[0].max(1.0),
            c[4], c[5] / w, c[6] / w, c[3] / c[2].max(1.0), c[7] / w, c[8] / w, c[9] / w, c[10] / w, 100.0 * c[11] / w, c[13] / c[12].max(1.0));
    } } }
}
