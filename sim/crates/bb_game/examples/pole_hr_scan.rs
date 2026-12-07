//! Scan seeds for a home run that leaves over a wall beside a pole, not the fence (the case
//! `home_run_trot.rs` needs one of). `-- [first] [count]`; prints `seed play` for each.
use bb_game::game::Game;
use bb_rules::{Event, PaResult};

fn main() {
    let a: Vec<u64> = std::env::args().skip(1).map(|s| s.parse().unwrap()).collect();
    let (first, n) = (a.first().copied().unwrap_or(536), a.get(1).copied().unwrap_or(400));
    let field = bb_physics::ground::Field::default();
    let next = std::sync::atomic::AtomicU64::new(first);
    std::thread::scope(|sc| {
        for _ in 0..4 {
            sc.spawn(|| loop {
                let seed = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if seed >= first + n { break; }
                let mut g = Game::new(seed, true);
                while let Some(s) = g.step_pitch() {
                    if !s.rules_events.iter().any(|e| matches!(e, Event::PlateAppearanceEnded { result: PaResult::HomeRun, .. })) { continue; }
                    let bytes = bb_game::timeline::encode(&s, &g.st, &g.rosters);
                    let tl = flatbuffers::root::<bb_schema::tl::PlayTimeline>(&bytes).unwrap();
                    let dead = tl.markers().unwrap().iter().find(|m| m.kind() == bb_schema::tl::MarkerKind::BallDead).unwrap();
                    let p = dead.p().unwrap();
                    if field.ball_clearance(p.x() as f64, p.y() as f64, 0.036_888).kind != bb_physics::ground::WallKind::Fence {
                        println!("{seed} {}", s.play);
                    }
                }
            });
        }
    });
}
