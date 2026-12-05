//! Plate-discipline note §35: on full swings at pitches off the plate, is the missing contact from
//! the batter's aim error (he misjudged where the ball would be) or from the bat (his aim was
//! good and the bat still missed: reach)? By band and pitch group, all counts: swings, real
//! contact, believed contact at commit, RMS final aim error (height, time), and contact among
//! swings whose final aim error is inside his own contact windows (10 cm height, 34 ms).
//! Usage: `far_contact_probe [games] [seed0]`. Diagnostic only.
use bb_game::game::Game;
use bb_observe::PitchType;

fn main() {
    let games: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(60);
    let seed0: u64 = std::env::args().nth(2).and_then(|s| s.parse().ok()).unwrap_or(0);
    let ball_r = 0.0366;
    // [band][group][dir]: dir 0 misread type, 1 read right
    let mut a = [[[[0.0f64; 8]; 2]; 2]; 5];
    for seed in seed0..seed0 + games {
        let mut g = Game::with_population(seed, true, &bb_game::population::Population::default());
        while let Some(st) = g.step_pitch() {
            let r = &st.record;
            let (Some(p), false) = (r.plate, r.bounced) else { continue };
            if !(r.swung && !r.check_swing) { continue; }
            let z = &r.zone;
            let hw = z.half_width + ball_r;
            let (bot, top) = (z.bottom - ball_r, z.top + ball_r);
            let ox = (p.x.abs() - hw).max(0.0);
            let oz = (p.z - top).max(bot - p.z).max(0.0);
            let out = ox.hypot(oz);
            let inside = (hw - p.x.abs()).min(p.z - bot).min(top - p.z);
            let k = if out > 0.0 { if out <= 0.085 { 2 } else if out <= 0.255 { 3 } else { 4 } } else if inside > 0.085 { 0 } else { 1 };
            let g = if matches!(r.ty, PitchType::FourSeam | PitchType::Sinker | PitchType::Cutter) { 0 } else { 1 };
            let dir = if r.read != r.ty { 0 } else { 1 };
            let c = r.contact as u32 as f64;
            let s = &mut a[k][g][dir];
            s[0] += 1.0; s[1] += c;
            if let Some(d) = &r.decision { s[2] += d.p_contact; }
            if let Some(e) = r.aim_error {
                s[3] += e.y * e.y; s[4] += e.z * e.z; s[7] += e.x * e.x;
                if e.y.abs() < 0.10 && e.z.abs() < 0.034 { s[5] += 1.0; s[6] += c; }
            }
        }
    }
    println!("band       group  dir     swings  contact  believed  RMS aim err x/z cm, t ms   good-aim share, contact when aim good");
    for (k, name) in ["heart", "shadow in", "shadow out", "chase", "waste"].iter().enumerate() {
        for (g, gn) in ["fastball", "other"].iter().enumerate() {
            for (dir, dn) in ["misread", "read ok"].iter().enumerate() {
                let s = a[k][g][dir]; let n = s[0].max(1.0);
                if s[0] < 5.0 { continue; }
                println!("{name:10} {gn:8} {dn:6} {:6.0}  {:6.2}  {:7.2}   {:5.1} {:5.1} {:5.1}   {:5.2}  {:5.2}", s[0], s[1] / n, s[2] / n,
                    100.0 * (s[7] / n).sqrt(), 100.0 * (s[3] / n).sqrt(), 1000.0 * (s[4] / n).sqrt(), s[5] / n, s[6] / s[5].max(1.0));
            }
        }
    }
}
