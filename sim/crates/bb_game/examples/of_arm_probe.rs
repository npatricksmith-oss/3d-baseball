//! Diagnostic: outfielders' throw speeds against Statcast's arm strength (the mean of each
//! outfielder's hardest 10% of throws). `-- [games] [first seed]`. All fielders average, so
//! one position's throws pooled stand for one grade-50 thrower.
use bb_math::units::mps_to_mph;
use bb_math::Vec3;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let games: u64 = a.first().and_then(|s| s.parse().ok()).unwrap_or(100);
    let first: u64 = a.get(1).and_then(|s| s.parse().ok()).unwrap_or(0);
    // [LF, CF, RF]: (release mph, exchange s, throw length m)
    let mut v: [Vec<(f64, f64, f64)>; 3] = Default::default();
    for seed in first..first + games {
        let mut g = bb_game::game::Game::new(seed, true);
        while let Some(step) = g.step_pitch() {
            if step.batted.is_none() {
                continue;
            }
            let viz = &step.viz;
            for &(t, id) in &viz.released {
                let pos = (id & 0x7F) as usize; // 1..9
                if !(7..=9).contains(&pos) {
                    continue;
                }
                let flight_end = viz.secured.iter().find(|s| s.0 > t).map_or(f64::INFINITY, |s| s.0);
                let i = viz.batted.partition_point(|p| p[0] < t - 1e-9);
                let (Some(pa), Some(pb)) = (viz.batted.get(i), viz.batted.get(i + 1)) else { continue };
                if !(pb[0] < flight_end && pb[0] - t <= 0.07) {
                    continue;
                }
                let d = Vec3::new(pb[1] - pa[1], pb[2] - pa[2], pb[3] - pa[3]);
                let mph = mps_to_mph(d.norm() / (pb[0] - pa[0]));
                let got = viz.secured.iter().rev().find(|s| s.0 <= t && s.1 == id).map_or(f64::NAN, |s| t - s.0);
                // Length: from release spot to where the ball is next secured (or last sample).
                let j = viz.batted.partition_point(|p| p[0] < flight_end.min(1e9) - 1e-9).min(viz.batted.len() - 1);
                let pe = viz.batted[j];
                let len = ((pe[1] - pa[1]).powi(2) + (pe[2] - pa[2]).powi(2)).sqrt();
                v[pos - 7].push((mph, got, len));
            }
        }
    }
    println!("{games} games from seed {first}. Statcast arm (top-10% mean): LF 87.4 CF 89.6 RF 90.7");
    for (k, name) in ["LF", "CF", "RF"].iter().enumerate() {
        let mut s: Vec<f64> = v[k].iter().map(|x| x.0).collect();
        s.sort_by(|a, b| b.partial_cmp(a).unwrap());
        let n = s.len();
        let top = (n as f64 * 0.1).ceil() as usize;
        let mean = s.iter().sum::<f64>() / n.max(1) as f64;
        let topm = s[..top.max(1).min(n)].iter().sum::<f64>() / top.max(1) as f64;
        let long: Vec<&(f64, f64, f64)> = v[k].iter().filter(|x| x.2 > 45.0).collect();
        let lm = long.iter().map(|x| x.0).sum::<f64>() / long.len().max(1) as f64;
        let mut ex: Vec<f64> = long.iter().map(|x| x.1).filter(|x| x.is_finite()).collect();
        ex.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let med = ex.get(ex.len() / 2).copied().unwrap_or(f64::NAN);
        let arm = mps_to_mph(bb_game::play::arm_strength_50_mps(6 + k));
        let full: Vec<f64> = s.iter().copied().filter(|&x| x >= 0.95 * arm).collect();
        let fm = full.iter().sum::<f64>() / full.len().max(1) as f64;
        let t40 = (n as f64 * 0.4).ceil() as usize;
        let m40 = s[..t40.max(1).min(n)].iter().sum::<f64>() / t40.max(1) as f64;
        println!("  {name}: grade-50 arm {arm:.1} mph; full effort (>= 0.95 arm) {} of {n}, mean {fm:.1}; top 40% mean {m40:.1}", full.len());
        println!("  {name}: {n} throws, mean {mean:.1} mph, top 10% mean {topm:.1}; throws over 45 m: {} mean {lm:.1} mph, exchange median {med:.2} s", long.len());
    }
}
