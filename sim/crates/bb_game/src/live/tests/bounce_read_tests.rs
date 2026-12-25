//! A fielder's running estimate of the ball across its bounces (agent-models §5.1, across the
//! bounces; #143): the slide of a ball that comes to roll still slipping, and the mound.
use super::*;

fn mean(v: &[f64]) -> f64 {
    v.iter().sum::<f64>() / v.len() as f64
}

/// Hard ground balls slide before they roll. A fielder who watches one knows how fast it goes
/// as well as he thinks he does, while it slides and after: his error²/σ² is about 1.
#[test]
fn a_fielder_is_as_sure_of_a_sliding_ball_as_he_should_be() {
    let fx = fixture(&[]);
    // Error²/σ² of his speed and place along the ball's way, while it slides and later.
    let mut z = [[Vec::new(), Vec::new()], [Vec::new(), Vec::new()]];
    for la in [-12.0f64, -9.0, -6.0, -3.0, 0.0] {
        for spray in [-24.0f64, -8.0, 8.0, 24.0] {
            for play in 0..6 {
                let (lr, sr) = (la.to_radians(), spray.to_radians());
                let level = Vec3::new(m::sin(sr), m::cos(sr), 0.0);
                let mut inp = hit(
                    &fx,
                    level * (44.0 * m::cos(lr)) + Vec3::new(0.0, 0.0, 44.0 * m::sin(lr)),
                );
                inp.play = play;
                // More or less topspin than he expects of it.
                let across = Vec3::new(-level.y, level.x, 0.0);
                let miss = [-1.4, -0.8, -0.2, 0.2, 0.8, 1.4][play as usize];
                inp.ball.w += across * (miss * rpm(SLIDE_SPIN_RPM));
                let mut st = fx.st.clone();
                let mut sim = new_sim(&inp, &mut st);
                let Ball::Free { path, .. } = &sim.ball else {
                    unreachable!()
                };
                let path = path.clone();
                let grip = bb_physics::ground::GRASS
                    .mu
                    .min(bb_physics::ground::DIRT.mu)
                    * bb_math::units::G;
                let Some((t0, t1)) = path.segments.iter().find_map(|s| match s {
                    bb_physics::ground::Segment::Roll {
                        t0, t_stop, decel, ..
                    } if *decel >= 0.99 * grip => Some((*t0, *t_stop)),
                    _ => None,
                }) else {
                    continue;
                };
                let end = path.walls.first().map_or(t1 + 0.8, |w| w.0.min(t1 + 0.8));
                if t1 - t0 < 0.3 {
                    continue;
                }
                sim.t = inp.t_contact;
                while sim.t < end {
                    sim.take_looks();
                    if sim.t > t0 + 0.2 {
                        let (b, v) = path.at(sim.t);
                        let way = Vec3::new(v.x, v.y, 0.0).normalized();
                        let late = usize::from(sim.t > t1);
                        for tr in (0..9).filter_map(|i| sim.track_now(i)) {
                            let var = |k: usize| way.dot(tr.blk(k, k) * way);
                            z[late][0].push((tr.v() - v).dot(way).powi(2) / var(1));
                            z[late][1].push((tr.r() - b).dot(way).powi(2) / var(0));
                        }
                    }
                    sim.t += DT;
                }
            }
        }
    }
    for (when, z) in ["while it slides", "after the slide"].iter().zip(&z) {
        for (what, z) in ["speed", "place"].iter().zip(z) {
            println!("{when}, {what}: {:.2} ({} ticks)", mean(z), z.len());
            assert!(z.len() > 2000, "{} ticks {when}", z.len());
            assert!(
                (0.4..2.0).contains(&mean(z)),
                "{what} {when}: error²/σ² {:.2}",
                mean(z)
            );
        }
    }
}

/// With the ball's own speed and spin, the slide a fielder believes in ends when the ball's
/// does: the air slows a fast one too, and it slides for less time.
#[test]
fn a_believed_slide_ends_when_the_slide_does() {
    let fx = fixture(&[]);
    let inp = hit(&fx, Vec3::new(0.0, 40.0, 0.0));
    let (env, field, surf) = (inp.env, inp.field, bb_physics::ground::GRASS);
    let r = Vec3::new(0.0, 60.0, env.ball.radius);
    for speed in [8.0, 15.0, 22.0, 30.0, 38.0] {
        for topspin in [0.0, 0.3, 0.6, 0.9] {
            let v = Vec3::new(0.0, speed, 0.0);
            let w = Vec3::new(-topspin * speed / env.ball.radius, 0.0, 0.0);
            let Some((.., end)) = bb_physics::ground::skid(field, env, r, v, w, &surf, 1.0) else {
                panic!("{speed} m/s, {topspin}: no slide");
            };
            let believed = Slide::new(env, &surf, v, 0.0, w, 1.0).end;
            assert!(
                (believed - end).abs() < 1e-9,
                "{speed} m/s, {topspin}: {believed:.3} for {end:.3}"
            );
        }
    }
}

/// A ball that bounces on the mound is as high as the mound there, and comes off its slope:
/// a fielder sees that.
#[test]
fn a_bounce_on_the_mound_is_seen_on_the_mound() {
    let fx = fixture(&[]);
    let (mut n, mut up) = (0, Vec::new());
    for step in 0..60 {
        let la = (2.0 - 0.08 * f64::from(step)).to_radians();
        let inp = hit(&fx, Vec3::new(0.3, 40.0 * m::cos(la), 40.0 * m::sin(la)));
        let mut st = fx.st.clone();
        let mut sim = new_sim(&inp, &mut st);
        let Ball::Free { path, .. } = &sim.ball else {
            unreachable!()
        };
        let path = path.clone();
        let Some(&(tb, x, y)) = path
            .bounces
            .iter()
            .find(|b| bb_physics::ground::terrain::height(b.1, b.2) > 0.05)
        else {
            continue;
        };
        sim.t = inp.t_contact;
        while sim.t < tb {
            sim.take_looks();
            sim.t += DT;
        }
        sim.t = tb;
        for i in 0..9 {
            // The track up to the touch, then the bounce as he believes it goes.
            let Some(mut tr) = sim.f[i]
                .track
                .filter(|tr| tr.phase == Phase::First && tr.looks > 1)
            else {
                continue;
            };
            tr = tr.run_to(sim.inp.env, tb, inp.t_contact);
            tr.bounce(
                sim.inp.env,
                sim.inp.field,
                inp.t_contact,
                true,
                sim.rolling_after(tb),
            );
            let ground = bb_physics::ground::terrain::height(tr.r().x, tr.r().y);
            assert!((tr.r().z - ground - sim.inp.env.ball.radius).abs() < 1e-9);
            // Where on the slope it bounced he does not know exactly, so neither how high.
            let slope = bb_physics::ground::terrain::height(tr.r().x, tr.r().y + 0.01) - ground;
            if slope.abs() > 1e-4 && !sim.rolling_after(tb) {
                assert!(tr.blk(0, 0).r[2][2] > 0.0, "sure of the height on a slope");
            }
            let true_v = path.at(tb + 1e-6).1;
            // Where the ground is flat under one and slopes under the other (the edge of the
            // mound or of its top), the two come off it differently.
            let grade = |x, y| {
                let at = BallState {
                    r: Vec3::new(x, y, 0.0),
                    v: tr.v(),
                    w: Vec3::ZERO,
                };
                bb_physics::ground::grade_at(sim.inp.field, at)
            };
            if (grade(tr.r().x, tr.r().y) - grade(x, y)).norm() < 0.02 {
                up.push((tr.v().z - true_v.z).powi(2) / tr.blk(1, 1).r[2][2]);
            }
            n += 1;
        }
    }
    let (ok, z) = (up.len() > 50, mean(&up));
    println!(
        "{n} bounces on the mound, {} on one slope: up, error²/σ² {z:.2}",
        up.len()
    );
    // All these balls have one spin, so his miss of it is one draw, not many: 1 is not to be
    // expected. A bounce taken on level ground gives more than 4.
    assert!(ok && z < 3.0, "{} bounces, error²/σ² {z:.2}", up.len());
}
