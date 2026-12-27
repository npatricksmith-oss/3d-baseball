//! A fielder's first look at a batted ball (agent-models §5.1, the tracking read; #147): how sure
//! it leaves him of a ball still on its first flight.
use super::*;

/// Low liners and ground balls hit past the infield, each with a spin of its own about the one
/// he expects, by as much as he allows for. A moment after his first looks, and just before the
/// ball comes down, an infielder is as sure of its place and its velocity as he should be: along
/// his level line of sight, across it and up, his error²/σ² is about 1. He sees the velocity
/// itself, so the spin he cannot see leaves no doubt of it (taken as one, his error²/σ² for a
/// short ground ball was under 0.1, and he let his later looks count for too much).
#[test]
fn an_infielder_is_as_sure_of_a_low_ball_in_flight_as_he_should_be() {
    let fx = fixture(&[]);
    // [short ball, longer one][a moment after his first look, just before it comes down]
    // [place, velocity][along, across, up]: Σ error²/σ² and n.
    let mut z = [[[[(0.0f64, 0u32); 3]; 2]; 2]; 2];
    let mut draw = rng(147, 0, 0, Purpose::FielderLook, 0);
    for la in [0.0f64, 2.0, 4.0, 8.0, 12.0, 15.0] {
        for spray in [-24.0f64, -8.0, 8.0, 24.0] {
            for play in 0..24 {
                let (lr, sr) = (la.to_radians(), spray.to_radians());
                let level = Vec3::new(m::sin(sr), m::cos(sr), 0.0);
                let mut inp = hit(
                    &fx,
                    level * (38.0 * m::cos(lr)) + Vec3::new(0.0, 0.0, 38.0 * m::sin(lr)),
                );
                inp.play = play;
                let (_, typical) = believed_flight(inp.env, inp.ball.v, Some((0.0, inp.ball.v)));
                inp.ball.w = typical
                    + Vec3::new(
                        draw.truncated_normal(4.0),
                        draw.truncated_normal(4.0),
                        draw.truncated_normal(4.0),
                    ) * SPIN_PRIOR_RADPS;
                let mut st = fx.st.clone();
                let mut sim = new_sim(&inp, &mut st);
                let Ball::Free { path, .. } = &sim.ball else {
                    unreachable!()
                };
                let path = path.clone();
                let down = path.first_bounce().unwrap().0;
                let short = usize::from(down > inp.t_contact + 1.0);
                sim.t = inp.t_contact;
                let mut early = [false; 9];
                while sim.t < down {
                    sim.take_looks();
                    let last = sim.t + DT >= down;
                    let (b, bv) = path.at(sim.t);
                    for (i, seen) in early.iter_mut().enumerate().take(6).skip(2) {
                        let Some(tr) = sim.track_now(i) else { continue };
                        let first = !*seen && sim.t >= inp.t_contact + sim.f[i].a.reaction + 0.02;
                        *seen |= first;
                        for (when, now) in [(0, first), (1, last)] {
                            if !now {
                                continue;
                            }
                            let to = b - sim.f[i].pos;
                            let l = Vec3::new(to.x, to.y, 0.0).normalized();
                            let axes = [l, Vec3::new(-l.y, l.x, 0.0), Vec3::Z];
                            for (what, e) in [tr.r() - b, tr.v() - bv].into_iter().enumerate() {
                                for (k, a) in axes.into_iter().enumerate() {
                                    let c = &mut z[short][when][what][k];
                                    c.0 += e.dot(a).powi(2) / a.dot(tr.blk(what, what) * a);
                                    c.1 += 1;
                                }
                            }
                        }
                    }
                    sim.t += DT;
                }
            }
        }
    }
    for (ball, by_time) in ["short ball", "longer one"].iter().zip(z) {
        for (when, by_what) in ["after his first look", "as it comes down"]
            .iter()
            .zip(by_time)
        {
            for (what, by_axis) in ["place", "velocity"].iter().zip(by_what) {
                for (axis, (sum, n)) in ["along", "across", "up"].iter().zip(by_axis) {
                    let q = sum / f64::from(n);
                    println!("{ball}, {when}, {what} {axis}: {n} reads, error²/σ² {q:.2}");
                    assert!(n > 200, "{ball}, {when}: only {n} reads");
                    assert!(
                        q > 0.5 && q < 1.6,
                        "{ball}, {when}, {what} {axis}: error²/σ² {q:.2}"
                    );
                }
            }
        }
    }
}
