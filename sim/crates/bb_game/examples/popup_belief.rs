//! How well the players' own physics places a high pop-up (issue #137, agent-models §5.1): for
//! every ball hit 10° up or more in games, its true position and velocity at moments of its
//! flight, flown to the ground with the spin a player believes it has (`believed_flight`). No
//! read error: what is left is the belief. Two spin axes: across the way the ball travels now
//! (`now`, the belief before #137) and across the way it left the bat (`left the bat`).
//! `-- [games] [first seed]`
use bb_game::live::believed_flight;
use bb_math::Vec3;
use bb_physics::ground::Segment;
use bb_physics::{BallState, FlightEnv};

fn fly(env: &FlightEnv, mut s: BallState) -> Vec3 {
    for _ in 0..20000 {
        let n = env.step(&s, 0.01);
        if n.r.z <= env.ball.radius {
            return s.r + (n.r - s.r) * ((s.r.z - env.ball.radius) / (s.r.z - n.r.z));
        }
        s = n;
    }
    s.r
}

fn q(v: &mut [f64], f: f64) -> f64 {
    if v.is_empty() {
        return f64::NAN;
    }
    v.sort_by(f64::total_cmp);
    v[((v.len() as f64 * f) as usize).min(v.len() - 1)]
}

const WAYS: [&str; 2] = ["now", "left the bat"];
/// One look: which row it belongs to, the miss (m) of each way, and its share along the line
/// the ball left on (+ = believed too far from the plate).
type Look = (usize, [f64; 2], [f64; 2]);
const ROWS: [&str; 7] = [
    "10-35 deg",
    "35-50 deg",
    "50-65 deg",
    "65-75 deg",
    "75 deg and up",
    "50 deg up, to the side or behind",
    "50 deg up, turned across or back",
];

/// Each steep ball's way from the plate (+1 straight to center) and spin, rpm; each look with
/// its moment.
#[derive(Default)]
struct Out {
    spins: Vec<(f64, f64)>,
    looks: Vec<(usize, Look)>,
}

fn game(seed: u64) -> Out {
    let env = FlightEnv::default_env();
    let mut o = Out::default();
    let mut g = bb_game::game::Game::new(seed, false);
    while let Some(st) = g.step_pitch() {
        let (Some((_, la, _)), Some(path)) = (st.record.batted, &st.batted) else {
            continue;
        };
        let la = la.to_degrees();
        if la < 10.0 {
            continue;
        }
        let Some((t_land, _, _)) = path.first_bounce() else {
            continue;
        };
        if path.walls.first().is_some_and(|w| w.0 < t_land) {
            continue;
        }
        let Some(Segment::Flight { tr, .. }) = path.segments.first() else {
            continue;
        };
        let k0 = tr.knots[0];
        let flat = |v: Vec3| Vec3::new(v.x, v.y, 0.0);
        let h = flat(k0.s.v).normalized();
        let back = k0.s.w.dot(Vec3::new(h.y, -h.x, 0.0)) * 30.0 / core::f64::consts::PI;
        if la >= 50.0 {
            o.spins.push((h.y, back));
        }
        for (j, left) in [3.0, 2.0, 1.0, 0.5].into_iter().enumerate() {
            let t = t_land - left;
            if t <= k0.t + 0.3 {
                continue;
            }
            let kn = tr
                .knots
                .iter()
                .min_by(|a, b| (a.t - t).abs().total_cmp(&(b.t - t).abs()))
                .unwrap();
            let s = kn.s;
            let truth = fly(&env, s);
            let out = flat(s.r - k0.s.r);
            let vh = flat(s.v);
            let cos = vh.normalized().dot(out.normalized());
            // Toward the field: within 45 degrees of the line to second base.
            let toward = h.y > core::f64::consts::FRAC_1_SQRT_2;
            let row = if la < 35.0 {
                0
            } else if la < 50.0 {
                1
            } else if !toward {
                5
            } else if cos < 0.5 {
                6
            } else if la < 65.0 {
                2
            } else if la < 75.0 {
                3
            } else {
                4
            };
            let miss: [Vec3; 2] = [vh, k0.s.v].map(|way| {
                let (benv, w) = believed_flight(&env, s.v, Some((kn.t - k0.t, way)));
                fly(&benv, BallState { w, ..s }) - truth
            });
            o.looks.push((
                j,
                (row, miss.map(|m| flat(m).norm()), miss.map(|m| m.dot(h))),
            ));
        }
    }
    o
}

fn main() {
    let mut a = std::env::args()
        .skip(1)
        .map(|x| x.parse::<u64>().expect("a number"));
    let (n, s0) = (a.next().unwrap_or(100), a.next().unwrap_or(0));
    let next = std::sync::atomic::AtomicU64::new(0);
    let all = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|sc| {
        for _ in 0..std::thread::available_parallelism().map_or(1, |x| x.get()) {
            sc.spawn(|| {
                loop {
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if i >= n {
                        break;
                    }
                    let g = game(s0 + i);
                    all.lock().unwrap().push(g);
                }
            });
        }
    });
    let all = all.into_inner().unwrap();
    for (name, back) in [("toward the field", false), ("behind the plate", true)] {
        let mut v: Vec<f64> = all
            .iter()
            .flat_map(|g| &g.spins)
            .filter(|s| (s.0 < 0.0) == back)
            .map(|s| s.1)
            .collect();
        println!(
            "launched {name}, 50 deg up: {} balls, spin about the launch line's cross axis (+ = backspin) 10/50/90%: {:.0} {:.0} {:.0} rpm",
            v.len(),
            q(&mut v, 0.1),
            q(&mut v, 0.5),
            q(&mut v, 0.9)
        );
    }
    for (j, left) in ["3 s", "2 s", "1 s", "0.5 s"].iter().enumerate() {
        println!(
            "{left} before landing: miss median/90th, m, and median along the launch line | {}",
            WAYS.join(" | ")
        );
        for (r, name) in ROWS.iter().enumerate() {
            let v: Vec<&Look> = all
                .iter()
                .flat_map(|g| &g.looks)
                .filter(|l| l.0 == j && l.1.0 == r)
                .map(|l| &l.1)
                .collect();
            print!("  {name:32} n {:5}", v.len());
            for w in 0..WAYS.len() {
                let mut a: Vec<f64> = v.iter().map(|l| l.1[w]).collect();
                let mut b: Vec<f64> = v.iter().map(|l| l.2[w]).collect();
                print!(
                    " | {:5.2}/{:5.2} {:+6.2}",
                    q(&mut a, 0.5),
                    q(&mut a, 0.9),
                    q(&mut b, 0.5)
                );
            }
            println!();
        }
    }
}
