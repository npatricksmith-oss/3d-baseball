//! A fielder's estimate of a ball that rolls over an edge of the dirt (agent-models §5.1).
use super::super::*;

/// Where the ball lies against the edge does not change how sure he is of its speed: his
/// doubt a tick later is the same a hair from the edge as a foot from it.
#[test]
fn an_edge_of_the_dirt_does_not_shake_his_estimate() {
    let env = FlightEnv::default_env();
    let field = Field::default();
    // The outer edge of the dirt on a line through short left field.
    let at = |d: f64| Vec3::new(-0.3 * d, d, env.ball.radius);
    let dirt = |d: f64| field.dirt_at(at(d).x, at(d).y);
    let (mut lo, mut hi) = (35.0, 60.0);
    assert!(dirt(lo) && !dirt(hi));
    while hi - lo > 1e-9 {
        let mid = 0.5 * (lo + hi);
        if dirt(mid) { lo = mid } else { hi = mid }
    }
    let doubt = |d: f64| {
        let v = at(1.0) - at(0.0);
        let v = Vec3::new(v.x, v.y, 0.0).normalized() * 12.0;
        let var = |s: f64| Mat3::from_rows([[s, 0.0, 0.0], [0.0, s, 0.0], [0.0, 0.0, 0.0]]);
        let mut p = [[Mat3::ZERO; 3]; 3];
        (p[0][0], p[1][1]) = (var(0.01), var(0.04));
        let mut tr = Track::new(0, 2.0, [at(d), v, Vec3::ZERO], p);
        (tr.phase, tr.roll_field) = (Phase::Roll, Some(field));
        let on = tr.run_to(&env, 2.0 + DT, 0.0);
        m::sqrt(on.p[3][3] + on.p[4][4])
    };
    let far = doubt(lo - 0.3);
    for d in [lo - 5e-5, lo, hi, hi + 5e-5, hi + 0.3] {
        let near = doubt(d);
        assert!(
            (near / far - 1.0).abs() < 0.01,
            "{:+.5} m from the edge: {near:.3} m/s, a foot inside {far:.3} m/s",
            d - lo
        );
    }
}
