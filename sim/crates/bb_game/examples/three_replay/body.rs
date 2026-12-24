//! A player's body as the viewer draws it, from his height and weight. Exhibitions and league
//! games share this, so a man of one size looks the same in both.
use bb_league::{attr::Attr, bootstrap::Person, nationality::Nationality};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// How strong and how quick he looks, from -1 to 1 around the usual man of his role.
#[derive(Clone, Copy, Default)]
pub struct Athlete {
    pub strong: f64,
    pub quick: f64,
}

/// The viewer's base model stands this tall from the ground to the top of his head, m.
const MODEL_HEIGHT_M: f64 = 1.81;
/// He grows by this much for each 1.0 of `stature`, m. A tall man's head is hardly bigger than a
/// short man's, so the viewer keeps it one size and lengthens the legs, trunk and arms.
const MODEL_GROWTH_M: f64 = 1.43;
/// The drawn range, 1.67 m to 2.05 m. Nearly every player made is inside it.
const STATURE: (f64, f64) = (0.90, 1.17);
const BUILD: (f64, f64) = (0.92, 1.13);

/// His body as ratios to the viewer's base model (threejs/PLAYER-STUDY.md, "Player builds").
/// Height is drawn to scale. Width follows his weight for each metre of height. How much the
/// rest changes the drawing is art direction, inside the range the motion is checked for.
pub fn physique(person: &Person, Athlete { strong, quick }: Athlete) -> Value {
    let height = person.attrs.get(Attr::Height);
    let mass = person.attrs.get(Attr::Mass);
    // A body's cross-section is about its weight over its height, so its width goes as the
    // square root. The usual man here is 1.87 m and has a body-mass index of 27.
    let girth = (mass / height / (27.0 * 1.87)).sqrt();
    let broad = ((girth - 1.0) / 0.08).clamp(-1.0, 1.0);
    // One spread of the index among ballplayers is about 1.9. A man two spreads out is as slim
    // or as thick as anyone is drawn.
    let heavy = ((mass / (height * height) - 27.0) / 3.5).clamp(-1.0, 1.0);
    let ratio =
        |x: f64, (low, high): (f64, f64)| json!((x.clamp(low, high) * 1000.0).round() / 1000.0);
    // A belly and thick legs show far more on a big man than narrow ones do on a slim man.
    let soft = |up: f64, down: f64| {
        if heavy > 0.0 {
            up * heavy
        } else {
            down * heavy
        }
    };
    let (firm, full) = ((0.88, 1.14), (0.86, 1.24));
    json!({
        "stature": ratio(1.0 + (height - MODEL_HEIGHT_M) / MODEL_GROWTH_M, STATURE),
        "build": ratio(1.02 + 0.10 * broad, BUILD),
        "neck": ratio(1.0 + 0.08 * heavy + 0.05 * strong, firm),
        "chest": ratio(1.0 + 0.08 * heavy + 0.06 * strong, firm),
        "depth": ratio(1.0 + soft(0.24, 0.12) + 0.03 * strong, full),
        "waist": ratio(1.0 + soft(0.26, 0.14) - 0.03 * quick, full),
        "hips": ratio(1.0 + soft(0.18, 0.12), full),
        "arm": ratio(1.0 + 0.08 * heavy + 0.08 * strong, firm),
        "thigh": ratio(1.0 + soft(0.18, 0.12) + 0.04 * strong, full),
        "calf": ratio(1.0 + 0.10 * heavy + 0.04 * quick, firm),
    })
}

/// What the viewer needs to draw one man: his body, and the code of the country he is from,
/// which his face, hair and skin are drawn from (threejs/looks.js).
pub struct Figure {
    pub physique: Value,
    pub country: &'static str,
}

/// Everyone's figure, by player id.
pub fn figures(
    people: &BTreeMap<u32, Person>,
    body: fn(&Person) -> Value,
    country: impl Fn(&Person) -> Nationality,
) -> BTreeMap<u32, Figure> {
    let figure = |p| Figure {
        physique: body(p),
        country: country(p).code(),
    };
    people.iter().map(|(id, p)| (*id, figure(p))).collect()
}

/// Give every appearance of a player his own figure.
pub fn dress(plays: &mut [Value], figures: &BTreeMap<u32, Figure>) {
    for play in plays {
        for actor in play["actors"].as_array_mut().into_iter().flatten() {
            let id = actor["playerId"].as_u64().and_then(|id| id.try_into().ok());
            if let Some(figure) = id.and_then(|id: u32| figures.get(&id)) {
                actor["physique"] = figure.physique.clone();
                actor["country"] = json!(figure.country);
            }
        }
    }
}

/// Taller is drawn taller, heavier for his height is drawn wider, for any two men, and a
/// difference in height is drawn at its real size.
#[cfg(test)]
pub fn check<'a>(people: impl Iterator<Item = &'a Person>, body: fn(&Person) -> Value) {
    let men: Vec<_> = people
        .map(|p| {
            let (h, m) = (p.attrs.get(Attr::Height), p.attrs.get(Attr::Mass));
            let body = body(p);
            let of = |key: &str| body[key].as_f64().unwrap();
            assert!((STATURE.0..=STATURE.1).contains(&of("stature")));
            assert!((BUILD.0..=BUILD.1).contains(&of("build")));
            assert!((0.86..=1.24).contains(&of("waist")));
            (h, m / h, of("stature"), of("build"))
        })
        .collect();
    let drawn = |stature: f64| MODEL_HEIGHT_M + MODEL_GROWTH_M * (stature - 1.0);
    let mut to_scale = 0;
    for a in &men {
        assert!(a.2 == STATURE.0 || a.2 == STATURE.1 || (drawn(a.2) - a.0).abs() < 0.001);
        to_scale += usize::from((drawn(a.2) - a.0).abs() < 0.001);
        for b in &men {
            assert!(a.0 < b.0 || a.2 >= b.2);
            assert!(a.1 < b.1 || a.3 >= b.3);
        }
    }
    assert!(to_scale * 100 >= men.len() * 97);
    let spread = |f: fn(&(f64, f64, f64, f64)) -> f64| {
        let all: std::collections::BTreeSet<_> =
            men.iter().map(|m| (f(m) * 100.0).round() as i32).collect();
        all.len()
    };
    assert!(spread(|m| m.2) >= 8 && spread(|m| m.3) >= 10);
}
