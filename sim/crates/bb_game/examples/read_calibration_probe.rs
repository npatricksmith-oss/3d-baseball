//! Plate-discipline note §35: is the batter's read of the pitch type calibrated by his own
//! evidence? Pitches with a decision, binned by his weight on his read at commit (`read_weight`),
//! split by where HE believes the pitch will cross (his aim: in the zone, or off it by more than
//! 8.5 cm) and by true group: share whose read is the true type. A calibrated read gives a share
//! equal to the bin's mean weight. Usage: `read_calibration_probe [games] [seed0]`. Diagnostic only.
use bb_game::game::Game;
use bb_observe::PitchType;

fn main() {
    let games: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(60);
    let seed0: u64 = std::env::args().nth(2).and_then(|s| s.parse().ok()).unwrap_or(0);
    let ball_r = 0.0366;
    // [where he believes: 0 zone, 1 near edge, 2 off][read group 0 fastball 1 other][bin][n, sum w, right]
    let mut a = [[[[0.0f64; 3]; 6]; 2]; 3];
    let mut t = [[[0.0f64; 3]; 6]; 3];
    for seed in seed0..seed0 + games {
        let mut g = Game::with_population(seed, true, &bb_game::population::Population::default());
        while let Some(st) = g.step_pitch() {
            let r = &st.record;
            let Some(d) = &r.decision else { continue };
            let z = &r.zone;
            let (x, h) = (d.aim.mean.x, d.aim.mean.y);
            let hw = z.half_width + ball_r;
            let (bot, top) = (z.bottom - ball_r, z.top + ball_r);
            let out = ((x.abs() - hw).max(0.0)).hypot((h - top).max(bot - h).max(0.0));
            let wb = if out <= 0.0 { 0 } else if out <= 0.085 { 1 } else { 2 };
            let gr = if matches!(r.read, PitchType::FourSeam | PitchType::Sinker | PitchType::Cutter) { 0 } else { 1 };
            let w = if std::env::var("BB_CONTACT_CAL").is_ok() { if !(r.swung && !r.check_swing) { continue; } d.p_contact } else { r.read_weight };
            let bin = if w < 0.5 { 0 } else { (((w - 0.5) / 0.1) as usize + 1).min(5) };
            let right = if std::env::var("BB_CONTACT_CAL").is_ok() { r.contact as u32 as f64 } else { (r.read == r.ty) as u32 as f64 };
            for c in [&mut a[wb][gr][bin], &mut t[wb][bin]] { c[0] += 1.0; c[1] += w; c[2] += right; }
        }
    }
    let bins = ["<0.5", "0.5-0.6", "0.6-0.7", "0.7-0.8", "0.8-0.9", "0.9-1"];
    for (wb, wn) in ["he sees it in the zone", "he sees it near the edge (0-8.5 cm out)", "he sees it off the plate (>8.5 cm)"].iter().enumerate() {
        println!("{wn}: bin  n  mean weight  share right   [read fastball | read other]");
        for b in 0..6 {
            let c = t[wb][b];
            if c[0] < 1.0 { continue; }
            let f = a[wb][0][b]; let o = a[wb][1][b];
            println!("  {:8} {:6.0}  {:.3}  {:.3}   [{:5.0} {:.3}/{:.3} | {:5.0} {:.3}/{:.3}]", bins[b], c[0], c[1] / c[0], c[2] / c[0],
                f[0], f[1] / f[0].max(1.0), f[2] / f[0].max(1.0), o[0], o[1] / o[0].max(1.0), o[2] / o[0].max(1.0));
        }
    }
}
