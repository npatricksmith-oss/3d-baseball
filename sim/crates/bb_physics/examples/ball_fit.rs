//! Ground balls timed on MLB video beside the ground law (docs/calibration/2026-12-27-quick-ground-ball.md).
//! `-- <clips.csv> <rpm>`, one line a clip: id, exit speed (mph), launch (deg), depth (ft), time to it (s). Prints how
//! much earlier than on video the ball gets there. rpm -1: the topspin our bat gives at that launch, 1250 - 118 a degree.
use bb_math::units::{DEG, FT, MPH, RPM};
use bb_math::{Vec3, m};
use bb_physics::ground::{Field, batted_path};
use bb_physics::{BallState, FlightEnv};
type Clip = (String, f64, f64, f64, f64);
fn read(p: &str) -> Vec<Clip> {
    std::fs::read_to_string(p)
        .unwrap()
        .lines()
        .filter(|l| !l.is_empty())
        .map(|l| {
            let f: Vec<&str> = l.split(',').collect();
            let n = |i: usize| f[i].parse::<f64>().unwrap();
            (f[0].to_string(), n(1), n(2), n(3), n(4))
        })
        .collect()
}
fn gap(env: &FlightEnv, field: &Field, c: &Clip, rpm: f64) -> f64 {
    let rpm = if rpm < 0.0 {
        (1250.0 - 118.0 * c.2).max(0.0)
    } else {
        rpm
    };
    let a = c.2 * DEG;
    let v = Vec3::new(0.0, m::cos(a), m::sin(a)) * (c.1 * MPH);
    let s0 = BallState {
        r: Vec3::new(0.0, 0.5, 0.8),
        v,
        w: Vec3::new(-1.0, 0.0, 0.0) * (rpm * RPM),
    };
    let path = batted_path(env, field, s0, 0.0, |_, _| (0.0, 0.0));
    let mut t = 0.0;
    while t < path.t_end() && path.at(t).0.y < c.3 * FT {
        t += 0.002;
    }
    if path.at(t).0.y < c.3 * FT - 0.02 {
        return -3.0;
    }
    c.4 - t
}
fn stat(mut g: Vec<f64>) -> (f64, f64, f64) {
    g.sort_by(f64::total_cmp);
    let n = g.len();
    let med = (g[(n - 1) / 2] + g[n / 2]) / 2.0;
    let mean = g.iter().sum::<f64>() / n as f64;
    let mut d: Vec<f64> = g.iter().map(|x| (x - med).abs()).collect();
    d.sort_by(f64::total_cmp);
    (med, mean, d[n / 2] * 1.48)
}
fn main() {
    let (env, field) = (FlightEnv::default_env(), Field::default());
    let a: Vec<String> = std::env::args().collect();
    let (clips, rpm) = (read(&a[1]), a[2].parse().unwrap());
    let gaps: Vec<f64> = clips.iter().map(|c| gap(&env, &field, c, rpm)).collect();
    for (c, g) in clips.iter().zip(&gaps) {
        println!(
            "{} {:.1} mph {:.0} deg {:.0} ft {:.2} s: {g:+.2}",
            c.0, c.1, c.2, c.3, c.4
        );
    }
    let (med, mean, mad) = stat(gaps);
    println!(
        "{} clips: median {med:+.2} s, mean {mean:+.2}, spread {mad:.2}",
        clips.len()
    );
}
