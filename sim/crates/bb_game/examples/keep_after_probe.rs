//! Diagnostic: infielders and the balls that go by them (issue #158, agent-models §5.3
//! "Keeping after a ball"). For every batted ball that an infielder went for and that came
//! within `NEAR_M` of him in the infield without his glove on it: did he dive, and if not, had
//! he stopped (under half his fastest) while it was still coming?
//! `-- [games] [first seed] [list]`.
use bb_game::live::{job_trace, read_trace};

const NEAR_M: f64 = 6.0;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let games: u64 = a.first().and_then(|s| s.parse().ok()).unwrap_or(50);
    let first: u64 = a.get(1).and_then(|s| s.parse().ok()).unwrap_or(0);
    let list = a.get(2).is_some_and(|s| s == "list");
    job_trace::ON.with(|x| x.set(false));
    read_trace::ON.with(|x| x.set(true));
    // By how near it passed, 1 m bins from 0: (balls, dove, stopped 0.3 s or more before).
    let mut bins = [[0u32; 3]; NEAR_M as usize];
    for seed in first..first + games {
        let mut g = bb_game::game::Game::new(seed, true);
        read_trace::take();
        while let Some(step) = g.step_pitch() {
            let recs = read_trace::take();
            read_trace::take_caps();
            if step.batted.is_none() {
                continue;
            }
            let first_touch = step.viz.secured.first().map_or(f64::INFINITY, |s| s.0);
            for i in 2..=5usize {
                let mine: Vec<_> = recs
                    .iter()
                    .filter(|r| r.i == i && r.t < first_touch)
                    .collect();
                let gap = |r: &read_trace::Rec| (r.ball.x - r.pos.x).hypot(r.ball.y - r.pos.y);
                let Some(k) =
                    (0..mine.len()).min_by(|&a, &b| gap(mine[a]).total_cmp(&gap(mine[b])))
                else {
                    continue;
                };
                let near = mine[k];
                let d = gap(near);
                // It went by him in the infield, low, and he had been going for it.
                if d >= NEAR_M
                    || k + 1 >= mine.len()
                    || near.ball.x.hypot(near.ball.y) > 51.0
                    || near.ball.z > 1.2
                    || !mine[..k].iter().any(|r| r.role == 1)
                {
                    continue;
                }
                let id = 0x180 | (i as u16 + 1);
                let dove = step
                    .viz
                    .dives
                    .iter()
                    .any(|v| v.1 & 0x7F == id & 0x7F && v.0 < near.t + 0.3);
                // The last moment before the pass at which he was going for it.
                let left = mine[..=k]
                    .iter()
                    .rfind(|r| r.role == 1)
                    .map_or(0.0, |r| near.t - r.t);
                let b = &mut bins[d as usize];
                b[0] += 1;
                b[1] += dove as u32;
                b[2] += (!dove && left >= 0.3) as u32;
                if list && !dove && left >= 0.3 {
                    println!(
                        "seed {seed} play {} infielder {} passed {d:.1} m away at {:.2} s; he had stopped {left:.2} s before",
                        step.play,
                        i + 1,
                        near.t
                    );
                }
            }
        }
    }
    println!(
        "{games} games from seed {first}: balls that went by an infielder who had gone for them"
    );
    println!("passed (m)   balls   he dove   he gave up 0.3 s or more before");
    for (k, b) in bins.iter().enumerate() {
        println!("  {k}-{}   {:>8} {:>9} {:>9}", k + 1, b[0], b[1], b[2]);
    }
}
