//! Diagnostic (dirt pace, 2026-12-07): every ground touch of a fair ball hit below 10°,
//! by surface, incoming speed and incoming angle below the horizontal, and the distance from
//! home. One line a bounce: `B surf k v_in angle_deg dist_m`. `-- [games]`.
use bb_game::game::Game;
use bb_physics::ground::{Field, Segment, SegmentEnd};
use bb_rules::Event;

fn main() {
    let games: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(100);
    let field = Field::default();
    for seed in 0..games {
        let mut g = Game::new(seed, true);
        while let Some(st) = g.step_pitch() {
            let Some((ev, la, _)) = st.record.batted else { continue };
            if la.to_degrees() >= 10.0 || !st.rules_events.iter().any(|e| matches!(e, Event::FairFoulDecided { fair: true })) {
                continue;
            }
            let Some(p) = st.batted.as_ref() else { continue };
            let mut k = 0;
            for seg in &p.segments {
                if let Segment::Flight { tr, end: SegmentEnd::Ground } = seg {
                    let s = tr.last().s;
                    let vh = (s.v.x * s.v.x + s.v.y * s.v.y).sqrt();
                    let a = (-s.v.z).atan2(vh).to_degrees();
                    let dirt = field.dirt_at(s.r.x, s.r.y) as u8;
                    let d = (s.r.x * s.r.x + s.r.y * s.r.y).sqrt();
                    println!("B {dirt} {k} {:.2} {a:.1} {d:.1} {:.1}", s.v.norm(), ev);
                    k += 1;
                }
            }
        }
    }
}
