//! Diagnostic (#142): how far off, along his level line of sight, each fielder's idea of where a
//! batted ball is now is, once it has been down: with a track (hop, roll) and without. While he
//! chases it. `-- <first seed> <games>`.
use bb_game::live::read_trace;
use bb_math::Vec3;
use std::collections::BTreeMap;

fn game(seed: u64) -> Vec<(String, f64, f64)> {
    read_trace::ON.with(|x| x.set(true));
    let mut g = bb_game::game::Game::new(seed, false);
    let mut out = Vec::new();
    loop {
        read_trace::take();
        let Some(step) = g.step_pitch() else { break };
        let Some(path) = step.batted.as_ref() else {
            continue;
        };
        let Some((tb, _, _)) = path.first_bounce() else {
            continue;
        };
        let wall = path.walls.first().map_or(f64::INFINITY, |w| w.0);
        for r in read_trace::take() {
            if r.role != 1 || r.t < tb || !((r.t * 60.0).round() as u64).is_multiple_of(6) {
                continue;
            }
            let Some(est) = r.est else { continue };
            let to = Vec3::new(r.ball.x - r.pos.x, r.ball.y - r.pos.y, 0.0);
            let d = to.norm();
            if d < 5.0 {
                continue;
            }
            let u = to * (1.0 / d);
            let e = Vec3::new(est.x - r.ball.x, est.y - r.ball.y, 0.0);
            let who = if r.i >= 6 { "OF" } else { "IF" };
            let read = match r.phase {
                0 => "no track",
                1 => "first",
                2 => "track hop",
                _ => "track roll",
            };
            let far = if d < 15.0 {
                "05-15"
            } else if d < 30.0 {
                "15-30"
            } else {
                "30+"
            };
            let w = if r.t > wall { "wall" } else { "" };
            out.push((
                format!("{who} {read:10} {far} {w}"),
                e.dot(u),
                e.dot(Vec3::new(-u.y, u.x, 0.0)),
            ));
        }
    }
    out
}

fn main() {
    let a: Vec<u64> = std::env::args()
        .skip(1)
        .map(|x| x.parse().unwrap())
        .collect();
    let mut by: BTreeMap<String, (Vec<f64>, Vec<f64>)> = BTreeMap::new();
    for s in a[0]..a[0] + a[1] {
        for (k, d, l) in game(s) {
            let e = by.entry(k).or_default();
            e.0.push(d.abs());
            e.1.push(l.abs());
        }
    }
    for (k, (mut d, mut l)) in by {
        d.sort_by(f64::total_cmp);
        l.sort_by(f64::total_cmp);
        let q = |v: &[f64], p: f64| v[((v.len() - 1) as f64 * p) as usize];
        println!(
            "{k:32} n {:6}  depth med {:5.2} p90 {:5.2}   across med {:5.2} p90 {:5.2}",
            d.len(),
            q(&d, 0.5),
            q(&d, 0.9),
            q(&l, 0.5),
            q(&l, 0.9)
        );
    }
}
