//! Snapshot the geometry actually used for this play. Dimensions are metres
//! except for the reference skeleton (mm), height fractions and angles (°).
use bb_game::body::geometry as g;
use serde_json::{Value, json};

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
        },
        "cleat": {"width": g::SHOE_WIDTH, "height": g::SHOE_HEIGHT, "outline": g::CLEAT},
        "bag": {"axis": g::BAG_AXIS.to_array(), "side": 2. * g::HALF_BAG, "height": g::BAG_TOP},
        "ballRadius": ball_radius_m,
    })
}
