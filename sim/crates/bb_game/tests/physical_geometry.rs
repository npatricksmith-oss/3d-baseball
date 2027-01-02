//! The Three.js geometry tests measure their meshes against these Rust
//! probes. Refresh with BB_UPDATE_GEOMETRY_FIXTURE=1 cargo test --locked
//! -p bb_game --test physical_geometry after an intentional version change.
#[path = "../examples/first_base/geometry.rs"]
mod geometry;

use bb_game::body::{Skeleton, geometry::*};
use bb_math::Vec3;
use bb_observe::Hand;
use bb_physics::BallParams;
use serde_json::{Value, json};
use std::fs;

#[test]
fn toe_heel_and_side_touch_at_the_edge_and_clear_in_three_dimensions() {
    let length = Skeleton::new(1.89, 1., Hand::Right).unwrap().sole_length();
    let across = Vec3::Z.cross(BAG_AXIS);
    for forward in [BAG_AXIS, -BAG_AXIS, across, -across] {
        for (out, size) in [
            (forward, length),
            (-forward, length),
            (Vec3::Z.cross(forward), SHOE_WIDTH),
        ] {
            let edge = out * (HALF_BAG + size * 0.5) + Vec3::Z * BAG_TOP;
            assert_eq!(support_height(edge, forward, length), BAG_TOP);
            assert_eq!(bag_gap(edge, forward, length), 0.);
            let clear = edge + out * 0.003 + Vec3::Z * 0.004;
            assert_eq!(support_height(clear, forward, length), 0.);
            assert!((bag_gap(clear, forward, length) - 0.005).abs() < 1e-12);
        }
    }
    // At a corner, the rectangular bounding box would touch. The tapered
    // ends of the cleat leave daylight.
    let corner = BAG_AXIS * (HALF_BAG + length * 0.5) + across * (HALF_BAG + SHOE_WIDTH * 0.5);
    for forward in [BAG_AXIS, -BAG_AXIS] {
        assert_eq!(support_height(corner, forward, length), 0.);
        assert!(bag_gap(corner, forward, length) > 0.01);
    }
}

#[test]
fn viewer_fixture_matches_rust() {
    let spec = geometry::spec(BallParams::default().radius);
    let mut probes = vec![];
    for height in [1.63, 2.04] {
        let length = Skeleton::new(height, 1., Hand::Left).unwrap().sole_length();
        let across = Vec3::Z.cross(BAG_AXIS);
        let edge = BAG_AXIS * (HALF_BAG + length * 0.5);
        let corner = edge + across * (HALF_BAG + SHOE_WIDTH * 0.5);
        let top = Vec3::Z * BAG_TOP;
        for (sole, forward) in [
            (edge + top, -BAG_AXIS),
            (edge + top, BAG_AXIS),
            (edge + BAG_AXIS * 0.001, -BAG_AXIS),
            (edge + top + Vec3::Z * 0.002, BAG_AXIS),
            (corner, -BAG_AXIS),
            (corner, BAG_AXIS),
            (across * (HALF_BAG + SHOE_WIDTH * 0.5) + top, BAG_AXIS),
            (Vec3::X * 0.45 + top, -Vec3::X),
            (Vec3::Y * 0.46 + top, Vec3::Y),
        ] {
            probes.push(
                json!({
                    "height": height, "length": length, "sole": sole.to_array(),
                    "forward": forward.to_array(), "gap": bag_gap(sole, forward, length),
                    "support": support_height(sole, forward, length),
                })
                .to_string(),
            );
        }
    }
    let expected = format!(
        "{{\n  \"geometry\": {spec},\n  \"probes\": [\n    {}\n  ]\n}}\n",
        probes.join(",\n    ")
    );
    let file = "tests/fixtures/physical-geometry.json";
    if std::env::var("BB_UPDATE_GEOMETRY_FIXTURE").as_deref() == Ok("1") {
        fs::write(file, &expected).unwrap();
    }
    // Cargo feature unification can change the order of JSON object keys.
    let parse = |s: &str| serde_json::from_str::<Value>(s).unwrap();
    assert_eq!(parse(&fs::read_to_string(file).unwrap()), parse(&expected));
}
