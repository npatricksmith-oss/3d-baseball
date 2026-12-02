//! Does a low batted ball turn on the ground? For contact launched under 25°, the direction
//! (pull-positive, right-handed batter) at launch, at first landing, and where its ground path
//! crosses 30 m and 40 m from home (about where infielders field it; Statcast's spray for
//! grounders is the fielded spot), with the ball's sidespin at launch. No tilts (no bad hops).
//! `cargo run --release -p bb_game --example grounder_turn_probe -- [PAs]`
use bb_game::pa::{Knobs, Matchup, PA_PLAY_STRIDE, simulate_pa};
use bb_physics::ground::{Field, batted_path};

fn dir(x: f64, y: f64) -> f64 { (-x).atan2(y).to_degrees() }
fn sd(v: &[f64]) -> (f64, f64) {
    let n = v.len().max(1) as f64;
    let m = v.iter().sum::<f64>() / n;
    (m, (v.iter().map(|x| (x - m) * (x - m)).sum::<f64>() / n).sqrt())
}

fn main() {
    let n: u32 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(4000);
    let mut mu = Matchup::average();
    mu.knobs = Knobs::calibrated_m3();
    let field = Field::default();
    let bands = [(-90.0, -10.0), (-10.0, 0.0), (0.0, 10.0), (10.0, 25.0)];
    let mut acc: Vec<Vec<[f64; 6]>> = vec![Vec::new(); bands.len()];
    for i in 0..n {
        let pa = simulate_pa(&mu, 1, i * PA_PLAY_STRIDE);
        for p in &pa.pitches {
            let (Some((_, la, _)), Some((t0, s))) = (p.batted, p.contact_state) else { continue };
            let la = la.to_degrees();
            let Some(b) = bands.iter().position(|(lo, hi)| la >= *lo && la < *hi) else { continue };
            if s.v.y <= 0.0 { continue; }
            let path = batted_path(&mu.env, &field, s, t0, |_, _| (0.0, 0.0));
            let launch = dir(s.v.x, s.v.y);
            let Some(&(_, lx, ly)) = path.bounces.first() else { continue };
            let land = dir(lx, ly);
            let mut at = [f64::NAN; 2];
            let (mut t, t1) = (path.t_start(), path.t_end());
            while t < t1 {
                let (r, _) = path.at(t);
                let d = r.x.hypot(r.y);
                if at[0].is_nan() && d >= 30.0 { at[0] = dir(r.x, r.y); }
                if d >= 40.0 { at[1] = dir(r.x, r.y); break; }
                t += 0.005;
            }
            if at[0].is_nan() || at[1].is_nan() { continue; }
            // Sidespin: spin about the vertical, rpm, signed so + hooks toward the pull side? (report raw ω_z)
            let vh = bb_math::Vec3::new(s.v.x, s.v.y, 0.0) * (1.0 / s.v.x.hypot(s.v.y));
            let side_rpm = s.w.dot(vh) * 60.0 / (2.0 * core::f64::consts::PI); // spin about the horizontal direction of travel (rifle spin): the part a bounce turns sideways
            acc[b].push([launch, land, at[0], at[1], side_rpm, (at[1] - launch)]);
        }
    }
    println!("launch band | n | direction mean ± SD: launch, first landing, at 30 m, at 40 m | turn launch→40 m mean ± SD | rifle spin (about the horizontal direction of travel) rpm mean ± SD");
    for (b, (lo, hi)) in bands.iter().enumerate() {
        let a = &acc[b];
        let col = |k: usize| sd(&a.iter().map(|r| r[k]).collect::<Vec<_>>());
        let f = |(m, s): (f64, f64)| format!("{m:+6.1} ± {s:4.1}");
        println!("{lo:+4}..{hi:+3} | {:5} | {} {} {} {} | {} | {}", a.len(), f(col(0)), f(col(1)), f(col(2)), f(col(3)), f(col(5)), f(col(4)));
    }
}
