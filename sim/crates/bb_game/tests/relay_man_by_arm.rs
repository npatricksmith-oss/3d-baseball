//! Who stands in an outfielder's throw home, and whether he is there in time (#153): by the
//! outfielder's arm, on flies caught with a runner on third.
#[path = "support/tag_fly.rs"]
mod tag_fly;
use tag_fly::Fly;

/// Flies caught 255 to 280 ft out, with `extra_mph` on each outfielder's arm.
fn flies(plays: u32, extra_mph: f64) -> Vec<Fly> {
    let mut v = tag_fly::play_all(0..plays, extra_mph);
    v.retain(|f| (255.0..280.0).contains(&f.depth_ft));
    v
}

#[test]
fn a_weak_arm_uses_the_relay_man_and_a_strong_one_does_not() {
    // How often the infield lines up for a relay, and how often the runner tries to score.
    let shares = |plays: u32, extra: f64| {
        let v = flies(plays, extra);
        let throws: Vec<bool> = v
            .iter()
            .filter_map(|f| f.home.as_ref().map(|h| h.0.deep))
            .collect();
        assert!(
            throws.len() >= 5,
            "{} throws home at {extra:+} mph",
            throws.len()
        );
        let relays = throws.iter().filter(|&&d| d).count() as f64 / throws.len() as f64;
        let sent = v.iter().filter(|f| f.scored || f.out).count() as f64 / v.len() as f64;
        (relays, sent)
    };
    let (weak, strong) = (shares(400, -8.0), shares(1600, 8.0));
    assert!(
        weak.0 > 0.9 && strong.0 < 0.2,
        "relays: weak {:.2}, strong {:.2}",
        weak.0,
        strong.0
    );
    assert!(
        weak.1 > strong.1 + 0.2,
        "runners sent: weak {:.2}, strong {:.2}",
        weak.1,
        strong.1
    );
}

#[test]
fn the_man_in_the_throw_home_is_at_his_spot_when_the_ball_is_thrown() {
    // The quick throws, where he was often late: catches short of 275 ft.
    let v = tag_fly::play_all(0..1200, 0.0);
    let near = v.iter().filter(|f| f.depth_ft < 275.0);
    let from_spot: Vec<f64> = near
        .filter_map(|f| f.home.as_ref()?.0.man.filter(|m| m.1 == 4).map(|m| m.2))
        .collect();
    assert!(
        from_spot.len() >= 50,
        "{} men in the throw",
        from_spot.len()
    );
    let late = from_spot.iter().filter(|&&d| d > 5.0).count();
    assert!(
        late * 10 <= from_spot.len(),
        "{late} of {} more than 5 m away",
        from_spot.len()
    );
}
