//! Diagnostic (#857): plays where the ball lay long after it came down.
use bb_game::{game::Game, live::outfield_fly::Config};
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let first: u64 = a.first().and_then(|s| s.parse().ok()).unwrap_or(0);
    let games: u64 = a.get(1).and_then(|s| s.parse().ok()).unwrap_or(2);
    let mut shown = 0;
    for seed in first..first + games {
        let mut game = Game::new(seed, true).with_outfield_fly(Config::default());
        while let Some(step) = game.step_pitch() {
            let (Some(track), Some(path)) = (step.outfield_fly.as_deref(), step.batted.as_ref()) else { continue };
            let Some(down) = path.first_bounce() else { continue };
            let got = step.viz.secured.first().copied();
            let late = got.map_or(99.0, |g| g.0 - down.0);
            if late < 4.0 || shown >= 12 { continue }
            shown += 1;
            println!("seed {seed} play {} {:?} down {:.2} secured {:?} rest_at {:.2}", step.play, step.viz.label, down.0, got.map(|g| (g.0, g.1 & 0x7f)), path.t_end());
            for man in &track.men {
                let e = man.evidence;
                let last = man.frames.last();
                println!("   man {} engaged {:?} reach_from {:?} hit {:?} control {:?} frames {} last ball {:?} root {:?} pocket {:?}", man.id & 0x7f, e.engaged, e.reach_from, e.hit.map(|h| (h.t, h.kind, h.point)), e.control, man.frames.len(), last.map(|f| f.ball), last.map(|f| f.root), last.and_then(|f| f.pose.map(|p| p.pocket)));
                // when was his glove nearest the ball after it came down
                let mut best = (f64::INFINITY, 0.0, 0.0);
                for f in &man.frames { if f.t > down.0 { if let Some(p) = f.pose { let d = (p.pocket - f.ball).norm(); if d < best.0 { best = (d, f.t, f.ball.z) } } } }
                println!("      nearest pocket-ball {:.3} m at t {:.2} ball z {:.3}; reaching frames {}", best.0, best.1, best.2, man.frames.iter().filter(|f| f.glove_normal.is_some()).count());
            }
        }
    }
}
