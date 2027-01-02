//! Diagnostic (#857): how long an outfielder takes to have a ball that came
//! down, with the physical outfield and without it.
use bb_game::{game::Game, live::outfield_fly::Config};
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let first: u64 = a.first().and_then(|s| s.parse().ok()).unwrap_or(0);
    let games: u64 = a.get(1).and_then(|s| s.parse().ok()).unwrap_or(10);
    for physical in [false, true] {
        let (mut waits, mut never, mut air, mut slow) = (Vec::new(), 0, 0, Vec::new());
        for seed in first..first + games {
            let mut game = Game::new(seed, true);
            if physical {
                game = game.with_outfield_fly(Config::default());
            }
            while let Some(step) = game.step_pitch() {
                let Some(path) = step.batted.as_ref() else { continue };
                let down = path.first_bounce().map(|d| d.0);
                match (step.viz.secured.first().copied(), down) {
                    (Some((t, id)), Some(d)) if (7..=9).contains(&(id & 0x7f)) && t > d => {
                        // Past the infield: how long after the ball is 40 m out.
                        let start = path.t_start();
                        let mut out = start;
                        while out < t && { let p = path.at(out).0; p.x.hypot(p.y) < 45.0 } { out += 0.05; }
                        waits.push(t - out);
                        if t - out > 6.0 { slow.push((seed, step.play, t - out)); }
                    }
                    (Some((t, id)), d) if (7..=9).contains(&(id & 0x7f)) && d.is_none_or(|d| t <= d) => air += 1,
                    (None, Some(_)) if step.viz.label.contains("PA:") => never += 1,
                    _ => {}
                }
            }
        }
        waits.sort_by(|a, b| a.total_cmp(b));
        let q = |f: f64| waits.get(((waits.len() as f64 - 1.0) * f) as usize).copied().unwrap_or(f64::NAN);
        println!("physical {physical}: caught in air {air}; after landing {} — seconds after the ball is 45 m out: median {:.2}, 75% {:.2}, 90% {:.2}, max {:.2}; never secured {never}", waits.len(), q(0.5), q(0.75), q(0.9), q(1.0));
        println!("   slowest: {:?}", &slow[..slow.len().min(8)]);
    }
}
