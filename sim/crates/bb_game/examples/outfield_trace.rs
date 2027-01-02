//! Diagnostic (#857): one play of the physical outfield, step by step.
use bb_game::{game::Game, live::outfield_fly::Config};
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let seed: u64 = a.first().and_then(|s| s.parse().ok()).unwrap_or(0);
    let play: u32 = a.get(1).and_then(|s| s.parse().ok()).unwrap_or(9);
    let every: usize = a.get(2).and_then(|s| s.parse().ok()).unwrap_or(15);
    let mut game = Game::new(seed, true).with_outfield_fly(Config::default());
    while let Some(step) = game.step_pitch() {
        if step.play as u32 != play { continue }
        let Some(track) = step.outfield_fly.as_deref() else { continue };
        println!("{} secured {:?}", step.viz.label, step.viz.secured.first());
        for man in &track.men {
            if man.evidence.engaged.is_none() { continue }
            println!("man {} evidence {:?}", man.id & 0x7f, (man.evidence.engaged, man.evidence.reach_from, man.evidence.hit.map(|h| (h.t, h.kind)), man.evidence.control));
            let mut prev: Option<(f64, bb_math::Vec3, bb_math::Vec3)> = None;
            for (n, f) in man.frames.iter().enumerate() {
                if n % every == 0 {
                    let (ms, bs) = prev.map_or((0.0, 0.0), |(t, r, b)| ((f.root - r).norm() / (f.t - t), (f.ball - b).norm() / (f.t - t)));
                    let d = f.ball - f.root;
                    println!("  t {:6.2} ball z {:5.2} speed {:5.1} | man speed {:4.1} dist {:6.2} | pocket {}", f.t, f.ball.z, bs, ms, d.x.hypot(d.y), f.pose.map_or("-".into(), |p| format!("z {:.2} off ball {:.2} reach {}", p.pocket.z, (p.pocket - f.ball).norm(), f.glove_normal.is_some())));
                    prev = Some((f.t, f.root, f.ball));
                }
            }
        }
        return;
    }
}
