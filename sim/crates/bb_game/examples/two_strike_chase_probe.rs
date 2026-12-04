//! Two-strike swings by attack band, split by the batter's read of the pitch type (plate-discipline
//! note §35). Per band at two strikes: swing %, believed and distorted P(strike), believed contact
//! chance against real contact on full swings, share of pitches misread (his dominant type at
//! commit is not the true type) and his weight on his read, and what the commit decision would be
//! with no Discipline lean (EV(take) from the undistorted P(strike); EV(swing) is unchanged).
//! Usage: `two_strike_chase_probe [games] [seed0]`. Diagnostic only.
use bb_game::game::Game;
use bb_observe::PitchType;

#[derive(Default, Clone, Copy)]
struct A { n: f64, sw: f64, wn: f64, dsw: f64, ps: f64, pt: f64, pc: f64, full: f64, con: f64, mis: f64, rw: f64, nolean: f64, swmis: f64, nmis: f64, chk: f64 }

fn v(b: u8, s: u8) -> f64 {
    const V: [[f64; 3]; 4] = [[0.000, -0.040, -0.090], [0.035, -0.010, -0.065], [0.100, 0.050, -0.025], [0.190, 0.150, 0.060]];
    V[b.min(3) as usize][s.min(2) as usize]
}

fn main() {
    let games: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(60);
    let seed0: u64 = std::env::args().nth(2).and_then(|s| s.parse().ok()).unwrap_or(0);
    let ball_r = 0.0366;
    // [band][group]: group 0 all, 1 fastballs (FF/SI/FC), 2 others
    let mut acc = [[A::default(); 3]; 5];
    let mut bys = [[[0.0f64; 2]; 5]; 3];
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
            let sw0 = (r.swung && !r.check_swing) as u32 as f64;
            bys[r.count.strikes.min(2) as usize][k][0] += 1.0; bys[r.count.strikes.min(2) as usize][k][1] += sw0;
            if r.count.strikes != 2 { continue; }
            let fb = matches!(r.ty, PitchType::FourSeam | PitchType::Sinker | PitchType::Cutter);
            let sw = (r.swung && !r.check_swing) as u32 as f64;
            let mis = (r.read != r.ty) as u32 as f64;
            for gi in [0usize, if fb { 1 } else { 2 }] {
                let a = &mut acc[k][gi];
                a.n += 1.0; a.sw += sw; a.mis += mis; a.rw += r.read_weight;
                a.chk += r.check_swing as u32 as f64;
                if mis > 0.0 { a.nmis += 1.0; a.swmis += sw; }
                if r.swung && !r.check_swing { a.full += 1.0; a.con += r.contact as u32 as f64; }
                if let Some(d) = &r.decision {
                    if r.approach == bb_agents::batter::Approach::Weigh {
                        a.wn += 1.0; a.dsw += d.swing as u32 as f64;
                        a.ps += d.p_strike; a.pt += d.p_strike_perceived; a.pc += d.p_contact;
                        let (b, s) = (r.count.balls, r.count.strikes);
                        let v0 = v(b, s);
                        let k_rel = -0.27 - v0;
                        let ball_rel = if b >= 3 { 0.32 } else { v(b + 1, s) } - v0;
                        let take0 = d.p_strike * k_rel + (1.0 - d.p_strike) * ball_rel;
                        a.nolean += (d.ev_swing - take0 > 0.0) as u32 as f64;
                    }
                }
            }
        }
    }
    println!("swing % by strikes: heart, shadow in, shadow out, chase, waste (MLB 0: 53.5 .. ; 2: 93.2 / 83 / 66 / 38.5 / 8.0)");
    for s in 0..3 { print!("{s} strikes:"); for k in 0..5 { print!(" {:5.1}", 100.0 * bys[s][k][1] / bys[s][k][0].max(1.0)); } println!(); }
    println!("TWO STRIKES. band / group: n, swing%, [weighing: decide-swing%, P(strike) believed/distorted, believed contact, swing% with no lean], real contact on full swings, misread%, swing% when misread, read weight, checks");
    for (k, name) in ["heart", "shadow in", "shadow out", "chase", "waste"].iter().enumerate() {
        for (gi, gn) in ["all", "fastball", "other"].iter().enumerate() {
            let a = acc[k][gi]; let w = a.wn.max(1.0);
            println!("{name:10} {gn:8} n {:5.0} swing {:5.1}  [dec {:5.1} ps {:.3}/{:.3} pc {:.2} nolean {:5.1}]  real con {:.2}  mis {:4.1}% sw|mis {:5.1}  rw {:.2} chk {:3.0}",
                a.n, 100.0 * a.sw / a.n.max(1.0), 100.0 * a.dsw / w, a.ps / w, a.pt / w, a.pc / w, 100.0 * a.nolean / w,
                a.con / a.full.max(1.0), 100.0 * a.mis / a.n.max(1.0), 100.0 * a.swmis / a.nmis.max(1.0), a.rw / a.n.max(1.0), a.chk);
        }
    }
}
