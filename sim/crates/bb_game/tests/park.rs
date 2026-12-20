use bb_game::{game::Game, park, weather::Conditions};
use bb_math::Vec3;
use bb_physics::{
    BallState,
    ground::{WallContact, WallKind, wall_contact},
};

#[test]
fn a_ball_must_clear_the_local_fence_top() {
    let ball = Conditions::default().flight().ball;
    for index in (0..park::COUNT).chain([park::REFERENCE]) {
        let field = park::get(index).field;
        let [left, center, right] = field.fence_heights;
        for bearing in -44..=44 {
            let a = f64::from(bearing);
            let side = if a < 0.0 { left } else { right };
            let top = center + (side - center) * (a / 45.0).powi(2);
            let (x, y) = a.to_radians().sin_cos();
            let r = field.fence_at(a.to_radians());
            // At the boundary, move the bottom of the ball from 1 mm
            // below the actual rail to 1 mm above it.
            for delta in [-0.001, 0.001] {
                let state = BallState {
                    r: Vec3::new(r * x, r * y, top + ball.radius + delta),
                    v: Vec3::new(25. * x, 25. * y, -3.),
                    w: Vec3::ZERO,
                };
                let (contact, wall) = wall_contact(&field, state, &ball);
                assert_eq!(wall.kind, WallKind::Fence);
                assert!(wall.dist.abs() < 1e-8);
                assert_eq!(
                    matches!(contact, WallContact::Out),
                    delta > 0.,
                    "park {index}, bearing {bearing}, clearance {delta}"
                );
            }
        }
    }
}

#[test]
fn the_game_and_log_agree_on_park_and_elevation() {
    let conditions = Conditions {
        elevation_ft: 1700,
        rain: true,
        ..Default::default()
    };
    for index in (0..park::COUNT).chain([park::REFERENCE]) {
        let game = Game::with_park(1, false, &Default::default(), conditions, index);
        let mut site = park::get(index);
        site.field.wet = true;
        assert_eq!(game.field(), &site.field);
        assert_eq!(game.park_index(), index);
        let named = index != park::REFERENCE;
        let elevation = if named {
            site.elevation_ft
        } else {
            conditions.elevation_ft
        };
        assert_eq!(game.weather().elevation_ft, elevation);
        let log = game.log_through(0);
        let header = bb_schema::log::read(&log).unwrap().header;
        let park = header.config().unwrap().park().unwrap();
        assert_eq!(park.name(), named.then_some(site.name));
        let saved = bb_stats::GameWeather::read(header).unwrap();
        assert_eq!(saved.park_index, named.then_some(index));
        assert_eq!(saved.elevation_ft, elevation);
    }
}

#[test]
fn recorded_first_contacts_match_the_local_outfield_wall() {
    use bb_physics::ground::{Segment, SegmentEnd};
    use bb_rules::{Input, Touch};

    let mut caroms = 0;
    let mut clears = 0;
    for index in [0, 27, 29] {
        for seed in 0..3 {
            let build = |record| {
                Game::with_park(
                    seed,
                    record,
                    &Default::default(),
                    Conditions::default(),
                    index,
                )
            };
            let mut game = build(true);
            let ball = game.weather().flight().ball;
            while let Some(step) = game.step_pitch() {
                // Stop at the first real touch. The projected path can continue
                // through a catch or a deflection and reach a wall much later.
                let first = step
                    .facts
                    .iter()
                    .find(|f| matches!(f, Input::BallTouched { .. } | Input::GloveSecured { .. }));
                let Some(Input::BallTouched { what, .. }) = first else {
                    continue;
                };
                let (x, y, out) = match *what {
                    Touch::Wall { x, y } => (x, y, false),
                    Touch::OutOfPlay { x, y, .. } => (x, y, true),
                    _ => continue,
                };
                let w = game.field().ball_clearance(x, y, ball.radius);
                if w.kind != WallKind::Fence {
                    continue;
                }
                let Some(Segment::Flight { tr, end }) =
                    step.batted.as_ref().and_then(|p| p.segments.first())
                else {
                    panic!("a first touch on the fence needs a flight");
                };
                let hit = tr.last().s.r;
                assert!((hit.x - x).hypot(hit.y - y) < 0.001);
                let angle = x.atan2(y);
                assert!((x.hypot(y) - game.field().fence_at(angle)).abs() < 0.001);
                assert_eq!(
                    out,
                    hit.z >= game.field().fence_height_at(angle) + ball.radius
                );
                if out {
                    assert!(matches!(end, SegmentEnd::OverFence { .. }));
                    clears += 1;
                } else {
                    assert_eq!(*end, SegmentEnd::Wall);
                    caroms += 1;
                }
            }
            let mut plain = build(false);
            while plain.step_pitch().is_some() {}
            let (a, b) = (game.finish(), plain.finish());
            assert!(a.complete && b.complete);
            assert_eq!(a.log, b.log);
        }
    }
    assert!(caroms > 0 && clears > 0);
}
