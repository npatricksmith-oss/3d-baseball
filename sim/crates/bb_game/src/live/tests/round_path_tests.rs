//! The path round a base (agent-models §6.2; Nathan, 2026-12-26).
use super::*;

const TAU: f64 = bb_agents::running::LEAGUE_TAU_S;

/// The least and the most a path from `u` m before the bag goes outside the line before the bag
/// and after it, m, checked to be one smooth curve through the bag as long as `run_len` says.
fn widths(p: &RoundPath, u: f64) -> (f64, f64) {
    let bs = p.bag as f64 * BASE_L;
    let (n, end) = (4000, BASE_L - 1e-6);
    let at = |i: usize| u + (end - u) * i as f64 / n as f64;
    let (mut len, mut before, mut after) = (0.0, 0.0f64, 0.0f64);
    let mut last = p.pose(at(0));
    for i in 1..=n {
        let q = p.pose(at(i));
        let step = m::hypot(q.x - last.x, q.y - last.y);
        let turned = (q.heading - last.heading).abs();
        assert!(
            turned <= 1.01 * step / p.radius().min(SWING_RADIUS_M) + 1e-9,
            "a corner at {:.2} m",
            q.u
        );
        let way = m::atan2(q.y - last.y, q.x - last.x);
        assert!(
            (way - 0.5 * (q.heading + last.heading)).abs() < 0.01,
            "heads {:.3}, goes {way:.3}",
            q.heading
        );
        len += step;
        if q.u < 0.0 {
            before = before.max(-q.y)
        } else {
            after = after.max(q.x)
        }
        last = q;
    }
    assert!(
        (len - p.run_len(u, end)).abs() < 0.01,
        "{len:.3} m, charged {:.3}",
        p.run_len(u, end)
    );
    assert!(
        (p.pos(bs) - base_pos(p.bag)).norm() < 1e-9,
        "he misses the bag"
    );
    assert!(
        (p.pos(bs + end) - base_pos(p.bag + 1)).norm() < 1e-4,
        "he misses the next base"
    );
    (before, after)
}

// At full speed the curve goes out so far that he keeps his speed: the faster, the wider, before
// and after the bag, and never wider than the widest of the measured players (3.8 m).
#[test]
fn a_faster_runner_goes_wider_and_keeps_his_speed() {
    let mut last = 0.0;
    for v in [6.5, 7.0, 7.5, 8.2, 8.8, 9.4] {
        let p = RoundPath::from_line(1, -23.0, 0.0, easy_radius(v), v, v).unwrap();
        let (before, after) = widths(&p, -23.0);
        assert!(
            before >= last - 1e-9 && before < 3.85 && (before - after).abs() < 0.05,
            "{v} m/s: {before:.2} m before, {after:.2} m after"
        );
        last = before;
        for i in 0..100 {
            let u = -23.0 + 0.5 * i as f64;
            assert!(p.cap(u) >= v, "{v} m/s: held to {:.2} at {u}", p.cap(u));
        }
    }
    assert!(last > 3.5);
}

// The later he learns that he will go round, the narrower his path and the slower his turn, until
// there is no room for one.
#[test]
fn a_runner_who_learns_late_turns_tighter() {
    let mut last = f64::INFINITY;
    let mut none = 0;
    for i in 0..40 {
        let u = -24.0 + 0.5 * i as f64;
        let Some(p) = RoundPath::from_line(2, u, 0.0, easy_radius(8.2), 7.0, 8.2) else {
            none += 1;
            continue;
        };
        assert_eq!(none, 0, "no path from farther away than {u}");
        widths(&p, u);
        assert!(p.radius() <= last + 1e-9);
        last = p.radius();
    }
    assert!(
        last < 7.0 && none > 0,
        "down to {last:.1} m, {none} without"
    );
}

// Coming off one base he takes the next one's path without a jump or a corner, from wherever he
// learns that he goes on, or keeps the first path while there is none.
#[test]
fn he_goes_from_one_path_to_the_next_smoothly() {
    let p = RoundPath::from_line(1, -23.0, 0.0, easy_radius(8.2), 8.2, 8.2).unwrap();
    let mut taken = 0;
    for i in 0..200 {
        let u = 0.1 * i as f64;
        let Some(q) = p.next(u, easy_radius(8.2), 8.2, 8.2) else {
            assert!(u < 10.0 || u > 14.0, "no path at {u:.1} m");
            continue;
        };
        taken += 1;
        assert!(
            (p.pos(BASE_L + u) - q.pos(BASE_L + u)).norm() < 1e-9,
            "a jump at {u:.1} m"
        );
        widths(&q, u - BASE_L);
        let turn = p.pose(u).heading - core::f64::consts::FRAC_PI_2 - q.pose(u - BASE_L).heading;
        assert!(turn.abs() < 1e-9, "a corner of {turn:.3} at {u:.1} m");
    }
    assert!(taken > 50, "{taken}");
}

// The time planned for a run is the distance at his speed where nothing slows him, and the tight
// turn's where there is no room for a path.
#[test]
fn a_run_past_a_base_is_timed_on_his_path() {
    let end = 2.0 * BASE_L;
    let p = RoundPath::from_line(1, -20.0, 0.0, easy_radius(8.2), 8.2, 8.2).unwrap();
    let t = run_time_rounding(BASE_L - 20.0, end, 8.2, 8.2, TAU, None);
    assert!(
        (t - p.run_len(-20.0, BASE_L) / 8.2).abs() < 1e-3,
        "{t:.3} s"
    );
    let late = run_time_rounding(BASE_L - 4.0, end, 6.0, 8.2, TAU, None);
    let straight = runner_time_from(BASE_L + 4.0, 6.0, 8.2, TAU);
    assert!(late > straight + 0.1, "{late:.3} s against {straight:.3} s");
}

// Coming round narrow only to look, he goes wider from where he is once he may go on, if there is
// room; near the bag he stays on the path he has.
#[test]
fn a_narrow_path_widens_while_there_is_room() {
    let (narrow, want) = (goal_radius(8.2, false), goal_radius(8.2, true));
    let p = RoundPath::from_line(1, -23.0, 0.0, narrow, 7.0, 8.2).unwrap();
    assert!(
        p.wider(-20.0, narrow, 7.0, 8.2).is_none(),
        "as wide as he wants"
    );
    let q = p.wider(-20.0, want, 7.0, 8.2).unwrap();
    assert!(
        (p.pos(BASE_L - 20.0) - q.pos(BASE_L - 20.0)).norm() < 1e-9,
        "a jump"
    );
    assert!(widths(&q, -20.0).0 > widths(&p, -23.0).0 + 0.5);
    assert!(p.wider(-6.0, want, 7.0, 8.2).is_none(), "too late");
}
