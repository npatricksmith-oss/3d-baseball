//! Where the pitcher starts to field (agent-models §5.9).
use crate::play::{PITCHER_LANDS_M, home_positions};

/// Before the pitch he is on the rubber; on every ball hit he starts from where his delivery
/// left him, that far nearer home on his line.
#[test]
fn he_fields_from_where_his_delivery_leaves_him() {
    let rubber = home_positions()[0];
    let mut game = crate::game::Game::new(3, true);
    let (mut hit, mut pitches) = (0, 0);
    while let Some(step) = game.step_pitch() {
        let his = |id: u16| id & 0xFF == 0x81;
        if let Some((_, at)) = step.viz.standing.iter().find(|s| his(s.0)) {
            assert_eq!(*at, rubber, "play {}: not on the rubber", step.play);
            pitches += 1;
        }
        if step.record.batted.is_none() {
            continue;
        }
        let Some((_, track)) = step.viz.actors.iter().find(|a| his(a.0)) else {
            continue;
        };
        let at = track[0].1;
        assert!(
            at.x.abs() < 1e-9 && (rubber.y - at.y - PITCHER_LANDS_M).abs() < 1e-9,
            "play {}: he starts at ({:.2}, {:.2})",
            step.play,
            at.x,
            at.y
        );
        hit += 1;
    }
    assert!(
        hit > 30 && pitches > 200,
        "{hit} balls hit, {pitches} pitches"
    );
}

/// Only the pitcher moves between the pitch and the hit.
#[test]
fn the_pitch_moves_nobody_else() {
    let before = home_positions();
    let after = crate::play::after_the_pitch(before);
    assert_eq!(before[1..], after[1..]);
    assert!((before[0] - after[0]).norm() > 1.0 && after[0].y < before[0].y);
}
