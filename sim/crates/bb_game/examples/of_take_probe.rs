//! Diagnostic: how outfielders take balls on the ground and let their throws go, in games of
//! average fielders (issues #140, #156). One CSV row per ball in play an outfielder has first
//! after it came down. `-- [games] [first seed]`; four threads.
//!
//! Columns: `pos` (7–9), `on` (runners on base before the pitch), `take` (s from contact), where
//! he had it (m), his speed then, the ball's level speed just before, how fast his glove came
//! onto the ball along its motion (`closing`, m/s), his motion then along the line to the base he
//! threw to and across it, the base (0 a throw to a man short of any base), the throw's length to where it was next had (m), pickup to
//! release (s) and how hurried it was.
use bb_game::{game::Game, play::FielderAttrs};
use bb_math::Vec3;
use bb_rules::{Input, Touch};

/// A man's place and motion at `t`, from his recorded track.
fn at(track: &[(f64, Vec3)], t: f64) -> Option<(Vec3, Vec3)> {
    let i = track.partition_point(|p| p.0 < t - 1e-9);
    let (b, a) = (track.get(i)?, track.get(i.checked_sub(1)?)?);
    Some((b.1, (b.1 - a.1) * (1.0 / (b.0 - a.0))))
}

fn game(seed: u64, rows: &mut Vec<String>) {
    let mut g = Game::new(seed, true).with_fielders(core::array::from_fn(FielderAttrs::average));
    while let Some(step) = g.step_pitch() {
        if step.record.batted.is_none() {
            continue;
        }
        let f = &step.facts;
        let Some(t_c) = f.iter().find_map(|x| match *x {
            Input::BatContact { t } => Some(t),
            _ => None,
        }) else {
            continue;
        };
        let Some((take, id)) = f.iter().find_map(|x| match *x {
            Input::GloveSecured { t, fielder, .. } => Some((t, fielder)),
            _ => None,
        }) else {
            continue;
        };
        let down = f.iter().any(
            |x| matches!(*x, Input::BallTouched { t, what: Touch::Ground { .. } } if t < take),
        );
        if !down || !(7..=9).contains(&(id & 0x7F)) {
            continue;
        }
        let viz = &step.viz;
        let Some((p, v)) = viz
            .actors
            .iter()
            .find(|a| a.0 == id)
            .and_then(|a| at(&a.1, take))
        else {
            continue;
        };
        let i = viz.batted.partition_point(|b| b[0] < take - 0.03);
        let bv = match viz.batted.get(i.saturating_sub(2)..i) {
            Some([a, b]) if b[0] > a[0] => {
                Vec3::new(b[1] - a[1], b[2] - a[2], 0.0) * (1.0 / (b[0] - a[0]))
            }
            _ => Vec3::ZERO,
        };
        let closing = if bv.norm() > 0.5 {
            (v - bv).dot(bv.normalized())
        } else {
            v.norm()
        };
        let Some((k, &(rel, _))) = viz.released.iter().enumerate().find(|r| r.1.0 > take) else {
            continue;
        };
        let next = viz
            .secured
            .iter()
            .find(|s| s.0 > rel)
            .map_or(rel + 5.0, |s| s.0);
        let j = viz
            .batted
            .partition_point(|b| b[0] < next - 1e-9)
            .min(viz.batted.len() - 1);
        let end = Vec3::new(viz.batted[j][1], viz.batted[j][2], 0.0);
        const L: f64 = 27.432;
        let bag = |b: u8| match b {
            1 => Vec3::new(
                L * core::f64::consts::FRAC_1_SQRT_2,
                L * core::f64::consts::FRAC_1_SQRT_2,
                0.0,
            ),
            2 => Vec3::new(0.0, L * core::f64::consts::SQRT_2, 0.0),
            3 => Vec3::new(
                -L * core::f64::consts::FRAC_1_SQRT_2,
                L * core::f64::consts::FRAC_1_SQRT_2,
                0.0,
            ),
            _ => Vec3::ZERO,
        };
        let base = (1..=4u8)
            .find(|&b| (bag(b) - end).norm() < 4.0)
            .unwrap_or(0);
        let line = Vec3::new(end.x - p.x, end.y - p.y, 0.0);
        let u = if line.norm() > 1e-6 {
            line.normalized()
        } else {
            Vec3::ZERO
        };
        let along = v.dot(u);
        let across = (v - u * along).norm();
        let on: String = viz
            .delivery
            .runners
            .iter()
            .map(|r| if r.is_some() { '1' } else { '0' })
            .collect();
        rows.push(format!(
            "{seed},{},{},{on},{:.2},{:.1},{:.1},{:.2},{:.2},{closing:.2},{along:.2},{across:.2},{base},{:.1},{:.3},{:.2}",
            viz.play, id & 0x7F, take - t_c, p.x, p.y, v.norm(), bv.norm(), line.norm(), rel - take, viz.hurry[k].0
        ));
    }
}

fn main() {
    let a: Vec<u64> = std::env::args()
        .skip(1)
        .filter_map(|s| s.parse().ok())
        .collect();
    let (games, first) = (
        a.first().copied().unwrap_or(100),
        a.get(1).copied().unwrap_or(0),
    );
    let workers: Vec<_> = (0..4)
        .map(|w| {
            std::thread::spawn(move || {
                let mut rows = Vec::new();
                for seed in (first..first + games).filter(|s| s % 4 == w) {
                    game(seed, &mut rows);
                }
                rows
            })
        })
        .collect();
    println!(
        "seed,play,pos,on,take,x,y,speed,ball,closing,along,across,base,length,release_s,hurry"
    );
    for w in workers {
        for r in w.join().expect("a worker") {
            println!("{r}");
        }
    }
}
