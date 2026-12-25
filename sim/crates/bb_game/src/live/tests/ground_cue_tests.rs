//! Where a runner, a coach or a fielder places a ball he sees against the field (agent-models
//! §5.1 "The depth of a ball seen on the ground", §6.3 "The ball on the ground"; #142).
use super::*;

const RUNNER: AgentId = 0x0007;
const CF: usize = 7;

fn free(sim: &mut Sim, r: Vec3, v: Vec3, w: Vec3) {
    let path = batted_path(
        sim.inp.env,
        sim.inp.field,
        BallState { r, v, w },
        sim.t,
        |_, _| (0.0, 0.0),
    );
    sim.ball = Ball::Free {
        path,
        next_touch: 0,
        next_wall: 0,
        settled_sent: false,
    };
    // Down once already, and nobody has a track of it.
    sim.no_catch_at = Some(sim.t - 1.0);
    sim.ball_gen += 1;
}

/// The spread of many looks from `from` at the ball now, along the line of sight and across it, m.
fn spread(sim: &Sim, from: Vec3) -> (f64, f64) {
    let ball = sim.ball_at(sim.t).0;
    let los = Vec3::new(ball.x - from.x, ball.y - from.y, 0.0).normalized();
    let lat = Vec3::new(-los.y, los.x, 0.0);
    let n = 4000;
    let (mut along, mut across) = (0.0, 0.0);
    for k in 0..n {
        let look = sim.ball_look_from(from, sim.runner_ball_errors(0, 2 * k + 1));
        let e = look.motion.0 - ball;
        along += e.dot(los).powi(2);
        across += e.dot(lat).powi(2);
    }
    let n = f64::from(n);
    (m::sqrt(along / n), m::sqrt(across / n))
}

/// A ball rolling away in the outfield with no fielder within 40 m of it, seen from each base
/// (and the coach's box beside third): how far off he places it is what his eye can tell from
/// its angle below him, no better, and he has it in its true direction.
#[test]
fn a_runner_places_a_ball_on_the_grass_as_well_as_his_eyes_can() {
    let fx = fixture(&[(RUNNER, 1)]);
    let inp = hit(&fx, Vec3::new(1.0, 30.0, -4.0));
    let mut st = fx.st.clone();
    let mut sim = new_sim(&inp, &mut st);
    sim.t = inp.t_contact + 3.0;
    let radius = inp.env.ball.radius;
    for f in &mut sim.f {
        (f.pos, f.vel) = (Vec3::new(-5.0, 20.0, 0.0), Vec3::ZERO);
    }
    let h = EYE_H - radius;
    let mut seen = 0;
    for ball in [
        Vec3::new(20.0, 80.0, radius),
        Vec3::new(-30.0, 75.0, radius),
        Vec3::new(40.0, 65.0, radius),
    ] {
        let v = Vec3::new(ball.x, ball.y, 0.0).normalized() * 12.0;
        free(&mut sim, ball, v, Vec3::Z.cross(v) * (1.0 / radius));
        for b in 1..=3 {
            let from = base_pos(b);
            let d = m::hypot(ball.x - from.x, ball.y - from.y);
            let eye = ground_range_sigma(d, h, GROUND_DECL_SIGMA_RAD, 0.0, 0.0);
            let (along, across) = spread(&sim, from);
            assert!(
                along < 1.05 * eye && along > 0.8 * eye,
                "{d:.0} m from base {b}: {along:.2} m along, his eye tells {eye:.2} m"
            );
            assert!(
                across < 1.05 * d * GROUND_DECL_SIGMA_RAD
                    && across > 0.8 * d * GROUND_DECL_SIGMA_RAD,
                "{d:.0} m from base {b}: {across:.3} m across"
            );
            seen += 1;
        }
    }
    assert_eq!(seen, 9);
}

/// On a hop he has seen it on the ground at its last bounce: he knows it less well the longer
/// ago that was, and never worse than his look at a ball in the air.
#[test]
fn a_runner_knows_a_hopping_ball_less_well_the_longer_it_is_up() {
    let fx = fixture(&[(RUNNER, 1)]);
    let inp = hit(&fx, Vec3::new(1.0, 30.0, -4.0));
    let mut st = fx.st.clone();
    let mut sim = new_sim(&inp, &mut st);
    sim.t = inp.t_contact + 2.0;
    let radius = inp.env.ball.radius;
    for f in &mut sim.f {
        (f.pos, f.vel) = (Vec3::new(-5.0, 20.0, 0.0), Vec3::ZERO);
    }
    let t0 = sim.t;
    free(
        &mut sim,
        Vec3::new(20.0, 55.0, radius),
        Vec3::new(5.0, 20.0, 6.0),
        Vec3::ZERO,
    );
    let from = base_pos(2);
    let mut before = 0.0;
    for s in [0.1, 0.4, 0.8] {
        sim.t = t0 + s;
        assert!(sim.ball_at(sim.t).0.z > 0.3, "a ball on a hop");
        let (along, _) = spread(&sim, from);
        let (_, sp, _) = sim
            .ball_look_from(from, [0.0; 4])
            .scales(sim.ball_at(sim.t));
        assert!(
            along > before,
            "{s} s up: {along:.2} m, before {before:.2} m"
        );
        assert!(along < sp * DEPTH_STRETCH, "{s} s up: {along:.2} m");
        before = along;
    }
}

/// A ball in the air off the wall was seen against the wall: runners and outfielders place it
/// by that, though it has not touched the ground.
#[test]
fn a_ball_off_the_wall_is_placed_by_the_wall() {
    let fx = fixture(&[(RUNNER, 1)]);
    let inp = hit(&fx, Vec3::new(1.0, 30.0, -4.0));
    let mut st = fx.st.clone();
    let mut sim = new_sim(&inp, &mut st);
    sim.t = inp.t_contact + 3.0;
    let fence = |x: f64| {
        let mut y = 60.0;
        while inp.field.ball_clearance(x, y, inp.env.ball.radius).dist > 0.5 {
            y += 0.1;
        }
        Vec3::new(x, y, 2.0)
    };
    let mut checked = 0;
    for x in [-40.0, -15.0, 15.0, 40.0] {
        let start = fence(x);
        free(
            &mut sim,
            start,
            Vec3::new(x, start.y, 0.0).normalized() * 25.0,
            Vec3::ZERO,
        );
        let Ball::Free { path, .. } = &sim.ball else {
            unreachable!()
        };
        let (tw, wx, wy) = *path.walls.first().expect("it meets the wall");
        let t0 = sim.t;
        sim.t = t0 + 1e-6;
        assert!(
            sim.field_cue(GROUND_DECL_SIGMA_RAD).is_none(),
            "in the air, before the wall"
        );
        sim.t = tw + 0.1;
        assert!(
            sim.ball_at(sim.t).0.z > 0.5 && sim.ground_seen().is_none(),
            "in the air off it"
        );
        let cue = sim
            .field_cue(GROUND_DECL_SIGMA_RAD)
            .expect("seen against the wall");
        assert!((cue.since - 0.1).abs() < 1e-9 && cue.at.x == wx && cue.at.y == wy);
        let (along, across) = spread(&sim, base_pos(2));
        assert!(
            along < 0.4 && across < 0.2,
            "a runner at second: {along:.2} m along, {across:.2} m across"
        );
        // The center fielder, by the snapshot read (a wall ends every track).
        let from = Vec3::new(0.0, 85.0, 0.0);
        (sim.f[CF].pos, sim.f[CF].track) = (from, None);
        let ball = sim.ball_at(sim.t).0;
        for e in [-2.0, 2.0] {
            sim.f[CF].err = [e, e, 0.0, 0.0];
            let q = sim.predict(CF).at(sim.t).0;
            let off = m::hypot(q.x - ball.x, q.y - ball.y);
            assert!(off < 0.8, "the center fielder, draw {e}: {off:.2} m off");
        }
        sim.t = t0;
        checked += 1;
    }
    assert_eq!(checked, 4);
}

/// An outfielder who first looks after a grounder's bounce has it in its true direction,
/// whatever his errors on the play: a ball on the ground is not metres to the side of where he
/// sees it.
#[test]
fn an_outfielder_sees_a_grounder_in_its_true_direction() {
    let fx = fixture(&[]);
    let mut reads = 0;
    for vx in [-9.0, -2.0, 2.0, 9.0] {
        let inp = hit(&fx, Vec3::new(vx, 30.0, -4.0));
        let mut st = fx.st.clone();
        let mut sim = new_sim(&inp, &mut st);
        let Ball::Free { path, .. } = &sim.ball else {
            unreachable!()
        };
        let (tb, _, _) = path.first_bounce().expect("a grounder bounces");
        for s in [0.05, 0.3, 0.6, 1.0] {
            sim.t = tb + s;
            let ball = sim.ball_at(sim.t).0;
            for i in 6..9 {
                let from = sim.f[i].pos;
                let los = Vec3::new(ball.x - from.x, ball.y - from.y, 0.0);
                if los.norm() < 15.0 {
                    continue;
                }
                for e in [-2.0, 2.0] {
                    sim.f[i].err = [0.0, e, 0.0, 0.0];
                    let q = sim.predict(i).at(sim.t).0;
                    let u = los.normalized();
                    let off = (q - ball).dot(Vec3::new(-u.y, u.x, 0.0)).abs();
                    // Twice his angle's σ, and his velocity read run on since the bounce.
                    assert!(
                        off < 1.0,
                        "fielder {}, {s} s after the bounce, {:.0} m off: {off:.2} m to the side",
                        i + 1,
                        los.norm()
                    );
                    reads += 1;
                }
            }
        }
    }
    assert!(reads >= 60, "{reads} reads");
}
