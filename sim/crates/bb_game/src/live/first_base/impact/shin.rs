use super::*;

/// A knee-to-ankle capsule against the opposing shoe, including the toe
/// and edges above the sole. Both argument orders report fielder to runner.
pub(super) fn nearest_shin(
    shin: Bone,
    shoe: Vec3,
    extents: [f64; 2],
    runner_shoe: bool,
) -> Surface {
    let along = 0.5 * extents[0];
    let across = 0.5 * extents[1];
    let leg = shin.1 - shin.0;
    let offset = |u: f64| {
        let r = shin.0 - shoe + leg * u;
        let x = r.dot(ALONG);
        let y = r.dot(ACROSS);
        ALONG * (x.clamp(-along, along) - x)
            + ACROSS * (y.clamp(-across, across) - y)
            + Vec3::Z * (r.z.clamp(0., HEIGHT) - r.z)
    };
    // Squared distance to a box is convex along a segment. Its derivative
    // is -2 * offset.dot(leg), even when the closest face changes.
    let past_minimum = |u| offset(u).dot(leg) <= 0.;
    let u = if past_minimum(0.) {
        0.
    } else if !past_minimum(1.) {
        1.
    } else {
        first_true(0., 1., past_minimum)
    };
    let to_box = offset(u);
    let axis = shin.0 + leg * u;
    let distance = to_box.norm();
    // An already embedded centreline is past first contact. Use the
    // nearest face to keep a finite direction for that search sample.
    let (point, toward_shoe) = if distance > 1e-10 {
        (axis + to_box, to_box / distance)
    } else {
        let r = axis - (shoe + Vec3::Z * (HEIGHT * 0.5));
        let (normal, depth) = [(ALONG, along), (ACROSS, across), (Vec3::Z, HEIGHT * 0.5)]
            .map(|(dir, half)| {
                let d = r.dot(dir);
                (dir * d.signum(), half - d.abs())
            })
            .into_iter()
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap();
        (axis + normal * depth, -normal)
    };
    Surface {
        gap: distance - shin.2,
        point,
        normal: if runner_shoe {
            toward_shoe
        } else {
            -toward_shoe
        },
        kind: "Lower leg",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_raised_toe_can_hit_the_middle_of_a_shin_in_either_role() {
        let shoe = Vec3::new(0.7, -0.4, 0.3);
        let edge = shoe + ALONG * 0.14 - ACROSS * 0.05;
        let away = ALONG * 0.8 - ACROSS * 0.6;
        let foot = edge + away * 0.06 - Vec3::Z * 0.2;
        let shin = Bone(foot + Vec3::Z * 0.5, foot, 0.06, "Lower leg");
        for runner_shoe in [true, false] {
            let hit = nearest_shin(shin, shoe, [0.28, 0.10], runner_shoe);
            assert!(hit.gap.abs() < EPS);
            assert!((hit.normal - if runner_shoe { -away } else { away }).norm() < EPS);
            assert!((hit.point - edge).reject(Vec3::Z).norm() < EPS);
            assert!((0.0..=HEIGHT + EPS).contains(&(hit.point.z - shoe.z)));
        }
    }

    #[test]
    fn the_ankle_can_clear_or_clip_the_top_of_a_cleat() {
        for gap in [-0.01, 0.01] {
            let ankle = Vec3::Z * (HEIGHT + 0.06 + gap);
            let shin = Bone(ankle + Vec3::Z * 0.5, ankle, 0.06, "Lower leg");
            let hit = nearest_shin(shin, Vec3::ZERO, [0.10, 0.28], false);
            assert!((hit.gap - gap).abs() < EPS);
            assert!((hit.normal - Vec3::Z).norm() < EPS);
            assert!((hit.point.z - HEIGHT).abs() < EPS);
        }
    }
}
