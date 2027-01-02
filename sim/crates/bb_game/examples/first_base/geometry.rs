//! Snapshot the geometry actually used for this play. Dimensions are metres
//! except for the reference skeleton (mm), height fractions and angles (°).
use bb_game::body::geometry as g;
use serde_json::{Value, json};

// Each glove pattern with its outside dimensions and its leather as
// spheres [toward the ball, toward the thumb, toward the fingertips, radius]
// from the pocket centre.
fn gloves() -> Value {
    g::GloveKind::ALL
        .into_iter()
        .map(|kind| {
            let size = kind.size();
            (
                kind.name().to_string(),
                json!({
                    "patternIn": size.pattern_in, "length": size.length, "width": size.width,
                    "finger": size.finger, "cup": size.cup, "back": size.back,
                    "open": kind.leather(false), "closed": kind.leather(true),
                }),
            )
        })
        .collect::<serde_json::Map<_, _>>()
        .into()
}

pub fn spec(ball_radius_m: f64) -> Value {
    json!({
        "version": g::VERSION,
        "referenceMm": {
            "height": g::STATURE_MM, "upperArm": g::UPPER_ARM_MM, "forearm": g::FOREARM_MM,
            "thigh": g::THIGH_MM, "shin": g::SHIN_MM, "spine": g::SPINE_MM, "sole": g::SOLE_MM,
        },
        "heightFractions": {
            "ankleHeight": g::ANKLE_HEIGHT, "hipHalf": g::HIP_HALF,
            "shoulderHalf": g::SHOULDER_HALF, "shoulderDrop": g::SHOULDER_DROP,
            "headOffset": g::HEAD_OFFSET,
        },
        "limitsDeg": {
            "elbow": g::ELBOW_DEG, "knee": g::KNEE_DEG, "wrist": g::WRIST_DEG,
            "lean": g::LEAN_DEG, "pitch": g::PITCH_DEG,
        },
        "glove": {
            "wristToPocket": g::WRIST_TO_POCKET, "pocketRadius": g::POCKET, "rimRadius": g::RIM,
            "heel": g::GLOVE_HEEL, "kinds": gloves(),
        },
        "cleat": {"width": g::SHOE_WIDTH, "height": g::SHOE_HEIGHT, "outline": g::CLEAT},
        "bag": {"axis": g::BAG_AXIS.to_array(), "side": 2. * g::HALF_BAG, "height": g::BAG_TOP},
        "ballRadius": ball_radius_m,
    })
}
