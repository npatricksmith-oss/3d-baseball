//! Diagnostic: the release speed of every throw in games of average fielders, one CSV row per
//! throw, for comparison with Statcast's tracked throws (`analysis/statcast/throw_speeds.py`;
//! issues #125, #126). `-- [games] [first seed] [threads]`.
//!
//! Columns: `pos` (1–9) and the next man to have the ball (`to`, 0 nobody), release speed (mph),
//! length to where the ball is next had (m), how hurried (0 set, 1 as early as he could), the
//! launch angle of the batted ball, whether it is the fielder's first throw of the ball he
//! fielded (`first`), the base of the out made as it arrived (0 none) and by how much (s).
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
    println!("seed,play,pos,to,mph,length_m,hurry,la_deg,first,out_base,margin_s,on,result,throws");
    for w in workers {
        for r in w.join().expect("a worker") {
            println!("{r}");
        }
    }
}

fn game(seed: u64, rows: &mut Vec<String>) {
    let mut g = bb_game::game::Game::new(seed, true);
    while let Some(step) = g.step_pitch() {
        let Some((_, la, _)) = step.record.batted else {
            continue;
        };
        let la = la.to_degrees();
        let on: String = step
            .viz
            .delivery
            .runners
            .iter()
            .map(|r| if r.is_some() { '1' } else { '0' })
            .collect();
        let result = step
            .scorer_ruling
            .as_ref()
            .map_or("none".to_string(), |r| format!("{:?}", r.outcome));
        let viz = &step.viz;
        for (k, &(t, id)) in viz.released.iter().enumerate() {
            let next = viz.secured.iter().find(|s| s.0 > t);
            let end = next.map_or(f64::INFINITY, |s| s.0);
            let i = viz.batted.partition_point(|p| p[0] < t - 1e-9);
            let Some(p) = viz.batted.get(i..i + 3).filter(|p| p[2][0] < end) else {
                continue;
            };
            let v = |a: [f64; 4], b: [f64; 4]| {
                ((b[1] - a[1]).powi(2) + (b[2] - a[2]).powi(2) + (b[3] - a[3]).powi(2)).sqrt()
                    / (b[0] - a[0])
            };
            // Each segment's mean speed is its speed halfway along; carried back to the release.
            let (v1, v2) = (v(p[0], p[1]), v(p[1], p[2]));
            let release = v1 + (v1 - v2) * (p[1][0] - p[0][0]) / (p[2][0] - p[0][0]);
            let j = viz
                .batted
                .partition_point(|p| p[0] < end - 1e-9)
                .min(viz.batted.len() - 1);
            let length = (viz.batted[j][1] - p[0][1]).hypot(viz.batted[j][2] - p[0][2]);
            let out = step.calls.iter().find(|c| (c.t_out - end).abs() < 0.3);
            let (base, margin) = out.map_or((0, 0.0), |c| (c.base, c.margin_s));
            rows.push(format!("{seed},{},{},{},{:.2},{length:.1},{:.2},{la:.1},{},{base},{margin:.2},{on},{result},{}", viz.play, id & 0x7F, next.map_or(0, |s| s.1 & 0x7F), mps_to_mph(release), viz.hurry[k].0, (k == 0) as u8, viz.released.len()));
        }
    }
}
