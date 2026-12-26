//! Outfield flies with a runner on third and one out: who stands in the throw home, whether he
//! is at his spot, how long the ball takes, and what becomes of the runner, by how deep the fly
//! is caught (#153, docs/calibration/2026-12-26-relay-man-by-arm.md).
//!   cargo run --release -p bb_game --example relay_probe -- [flies] [first play] [arm change, mph]
//! Every fielder is average; the arm change is added to all three outfielders. Runners' top
//! speeds are spread as MLB's are. `LIST=1` prints every throw home.
use bb_game::live::cut_trace::Throw;

#[path = "../tests/support/tag_fly.rs"]
mod tag_fly;

/// Depths of the catch, ft, and MLB's share of runners sent and safe when sent there
/// (docs/calibration/2026-11-14-tag-ups.md §2; 225-275 ft is one figure).
const DEPTHS: [(f64, &str); 7] = [
    (0.0, "held"),
    (225.0, "sent 41%, safe 90%"),
    (250.0, "sent about half, safe 83%+"),
    (275.0, "sent about 90%, safe 95%"),
    (300.0, ""),
    (325.0, ""),
    (350.0, "all score"),
];

fn main() {
    let a: Vec<f64> = std::env::args()
        .skip(1)
        .filter_map(|s| s.parse().ok())
        .collect();
    let arg = |i: usize, d: f64| a.get(i).copied().unwrap_or(d);
    let (n, first, extra) = (arg(0, 4000.0) as u32, arg(1, 0.0) as u32, arg(2, 0.0));
    let rows = tag_fly::play_all(first..first + n, extra);
    if std::env::var("LIST").is_ok() {
        for (t, ball) in rows.iter().filter_map(|r| r.home.as_ref()) {
            println!(
                "play {} t {:.2} by {} at ({:.1}, {:.1}) {:.1} m deep {} to the man {} man {:?} ball {ball:?}",
                t.play,
                t.t,
                t.by,
                t.from.x,
                t.from.y,
                t.from.x.hypot(t.from.y),
                t.deep,
                t.relay,
                t.man
            );
        }
    }
    let mean = |x: &[f64]| x.iter().sum::<f64>() / x.len().max(1) as f64;
    println!(
        "{} flies caught in the outfield, arms {extra:+} mph",
        rows.len()
    );
    println!(
        " depth ft |    n  sent%  safe%  out | thrown home  to the man  deep | man from his spot m, over 5 m | ball home s (n) | MLB"
    );
    for (i, &(from, mlb)) in DEPTHS.iter().enumerate() {
        let to = DEPTHS.get(i + 1).map_or(f64::INFINITY, |d| d.0);
        let v: Vec<&tag_fly::Fly> = rows
            .iter()
            .filter(|r| (from..to).contains(&r.depth_ft))
            .collect();
        let (scored, out) = (
            v.iter().filter(|r| r.scored).count(),
            v.iter().filter(|r| r.out).count(),
        );
        let home: Vec<&(Throw, Option<f64>)> = v.iter().filter_map(|r| r.home.as_ref()).collect();
        let off: Vec<f64> = home
            .iter()
            .filter_map(|h| h.0.man.filter(|m| m.1 == 4).map(|m| m.2))
            .collect();
        let ball: Vec<f64> = home.iter().filter_map(|h| h.1).collect();
        println!(
            " {from:>4}+    | {:>4}  {:>4.0}  {:>5.1}  {:>3} | {:>4}  {:>4}  {:>4} | {:>5.1}  {:>4} | {:.2} ({}) | {mlb}",
            v.len(),
            100.0 * (scored + out) as f64 / v.len().max(1) as f64,
            100.0 * scored as f64 / (scored + out).max(1) as f64,
            out,
            home.len(),
            home.iter().filter(|h| h.0.relay).count(),
            home.iter().filter(|h| h.0.deep).count(),
            mean(&off),
            off.iter().filter(|&&x| x > 5.0).count(),
            mean(&ball),
            ball.len(),
        );
    }
}
