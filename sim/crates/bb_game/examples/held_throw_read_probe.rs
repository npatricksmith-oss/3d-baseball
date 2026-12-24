//! Diagnostic (issue #130): what a runner expects of a throw by the outfielder who holds the
//! ball, against the throw. One CSV row for each decision on a base with an outfielder holding
//! the ball, when his next throw goes straight to that base and is caught there.
//! `-- [games] [first seed] [threads]`.
//!
//! Columns: the base, seconds from the look to the release, release and flight as he expected
//! them less the real ones (s), the real flight (s), the length from the ball at his look and at
//! the release to the base (m), how fast the fielder came toward the base over the last 0.2 s
//! before he took the ball (m/s), how hurried the throw was, and whether the runner went.
use bb_game::{game::Game, live::runner_trace, play::base_pos};
use bb_math::units::mps_to_mph;

fn main() {
    let a: Vec<u64> = std::env::args()
        .skip(1)
        .filter_map(|s| s.parse().ok())
        .collect();
    let games = a.first().copied().unwrap_or(100);
    let first = a.get(1).copied().unwrap_or(0);
    let threads = a.get(2).copied().unwrap_or(4).max(1);
    let workers: Vec<_> = (0..threads)
        .map(|w| {
            std::thread::spawn(move || {
                let mut rows = Vec::new();
                for seed in (first..first + games).filter(|s| (s - first) % threads == w) {
                    game(seed, &mut rows);
                }
                rows
            })
        })
        .collect();
    println!(
        "ball,seed,play,runner,base,mph,took,to_release,d_release,d_flight,flight,len_look,len_release,toward_mps,hurry,go,between"
    );
    for w in workers {
        for r in w.join().expect("a worker") {
            println!("{r}");
        }
    }
}

fn game(seed: u64, rows: &mut Vec<String>) {
    let mut g = Game::new(seed, true);
    loop {
        let ((step, decisions), _) =
            runner_trace::capture(|| (g.step_pitch(), runner_trace::take_decisions()));
        let Some(step) = step else { break };
        let viz = &step.viz;
        let ball = |t: f64| {
            let i = viz.batted.partition_point(|p| p[0] < t - 1e-9);
            viz.batted.get(i.min(viz.batted.len().saturating_sub(1)))
        };
        for d in decisions
            .iter()
            .filter(|d| d.ball == 0 || d.ball == 1 && (6..=8).contains(&d.holder))
        {
            let Some(k) = viz.released.iter().position(|r| r.0 >= d.t - 1e-9) else {
                continue;
            };
            let released = viz.released[k].0;
            let Some(&(caught, _)) = viz.secured.iter().find(|s| s.0 > released) else {
                continue;
            };
            // The outfielder who has it, or picks it up next, throws it.
            let mut held = viz.secured.iter().filter(|s| s.0 <= released);
            if held.clone().filter(|s| s.0 > d.t).count() != usize::from(d.ball == 0) {
                continue;
            }
            let Some(&(took, who)) = held.next_back() else {
                continue;
            };
            if !(7..=9).contains(&(who & 0x7F)) {
                continue;
            }
            let to = base_pos(d.next);
            let far = |p: &[f64; 4]| (p[1] - to.x).hypot(p[2] - to.y);
            let (Some(look), Some(rel), Some(end)) =
                (ball(took.max(d.t)), ball(released), ball(caught))
            else {
                continue;
            };
            if far(end) > 4.0 {
                continue;
            }
            let id = viz.released[k].1;
            let track = viz.actors.iter().find(|a| a.0 == id).map(|a| &a.1);
            let toward = track.map_or(f64::NAN, |tr| {
                let at = |t: f64| {
                    let i = tr.partition_point(|p| p.0 < t).clamp(1, tr.len() - 1);
                    let (a, b) = (tr[i - 1], tr[i]);
                    a.1 + (b.1 - a.1) * ((t - a.0) / (b.0 - a.0)).clamp(0.0, 1.0)
                };
                let (a, b) = (at(took - 0.2), at(took));
                ((a.x - to.x).hypot(a.y - to.y) - (b.x - to.x).hypot(b.y - to.y)) / 0.2
            });
            let flight = caught - released;
            let i = viz.batted.partition_point(|p| p[0] < released - 1e-9);
            let Some(p) = viz.batted.get(i..i + 2) else {
                continue;
            };
            let mph = mps_to_mph(
                ((p[1][1] - p[0][1]).powi(2)
                    + (p[1][2] - p[0][2]).powi(2)
                    + (p[1][3] - p[0][3]).powi(2))
                .sqrt()
                    / (p[1][0] - p[0][0]),
            );
            rows.push(format!(
                "{},{seed},{},{},{},{mph:.1},{:.3},{:.3},{:.3},{:.3},{flight:.3},{:.2},{:.2},{toward:.2},{:.2},{},{}",
                d.ball,
                viz.play,
                d.runner & 0x7F,
                d.next,
                took - d.t,
                released - d.t,
                d.read_release - released,
                d.read_flight - flight,
                far(look),
                far(rel),
                viz.hurry[k].0,
                u8::from(d.go),
                u8::from(d.between)
            ));
        }
    }
}
