//! Which perceptual cue fails on the changeup: PA lab (average RHP vs average RHB, calibrated
//! knobs), with one of the batter's perception noises divided by the perception scale (that
//! cue at grade-50 literature strength, the others as calibrated). By pitch type: contact per
//! swing, the type read right at commit, final timing and height error. Diagnostic only.
//! Usage: `changeup_probe [pas] [seed]`.
use bb_game::pa::{Knobs, Matchup, PA_PLAY_STRIDE, simulate_pa};
use bb_observe::PitchType;

fn main() {
    let n: u32 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(3000);
    let seed: u64 = std::env::args().nth(2).and_then(|s| s.parse().ok()).unwrap_or(1);
    let types = [PitchType::FourSeam, PitchType::Slider, PitchType::Changeup, PitchType::Curveball];
    let base = { let mut m = Matchup::average(); m.knobs = Knobs::calibrated_m3(); m };
    let k = base.knobs.perception;
    // Grid mode: `changeup_probe pas seed KP WK` sets the perception knob to KP and the timing
    // (Weber) noise to WK x grade 50, whatever KP is.
    let grid: Option<(f64, f64)> = match (std::env::args().nth(3), std::env::args().nth(4)) {
        (Some(a), Some(b)) => Some((a.parse().unwrap(), b.parse().unwrap())),
        _ => None,
    };
    let mut variants: Vec<(&str, Box<dyn Fn(&mut Matchup)>)> = vec![
        ("calibrated", Box::new(|_m: &mut Matchup| {})),
        ("weber / k", Box::new(move |m: &mut Matchup| m.perception.weber /= k)),
        ("angles / k", Box::new(move |m: &mut Matchup| m.perception.sigma_ang /= k)),
        ("spin / k", Box::new(move |m: &mut Matchup| m.perception.sigma_s0 /= k)),
        ("all / k", Box::new(move |m: &mut Matchup| m.knobs.perception = 1.0)),
    ];
    if let Some((kp, wk)) = grid {
        variants = vec![("grid", Box::new(move |m: &mut Matchup| {
            m.knobs.perception = kp;
            m.perception.weber *= wk / kp;
        }))];
    }
    println!("variant      | type      swings con%  read%  t ms   z cm");
    for (name, f) in &variants {
        let mut mu = base.clone();
        f(&mut mu);
        let mut acc = [[0.0f64; 5]; 4];
        for i in 0..n {
            let pa = simulate_pa(&mu, seed, i * PA_PLAY_STRIDE);
            for r in &pa.pitches {
                let Some(j) = types.iter().position(|t| *t == r.ty) else { continue };
                if !r.swung || r.check_swing { continue }
                let a = &mut acc[j];
                a[0] += 1.0; a[1] += r.contact as u32 as f64; a[2] += (r.read == r.ty) as u32 as f64;
                if let Some(e) = r.aim_error { a[3] += e.z * 1e3; a[4] += e.y * 100.0; }
            }
        }
        for (j, t) in types.iter().enumerate() {
            let a = acc[j]; let s = a[0].max(1.0);
            println!("{name:12} | {:9?} {:6} {:5.1} {:5.1} {:6.1} {:5.1}", t, a[0] as u64, 100.0 * a[1] / s, 100.0 * a[2] / s, a[3] / s, a[4] / s);
        }
    }
}
