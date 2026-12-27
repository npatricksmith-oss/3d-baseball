//! Diagnostic: how the batter-runner comes to first, and how wide the runners go round the bases
//! (agent-models §6.2, "Rounding a base"), from their drawn tracks. By the ball he put in play:
//! how often he swings out more than 0.3 m into foul ground, where he leaves the line, how wide he
//! goes before and after first, his speed there and his time from contact. Then how wide runners go
//! before and after second and third when they go on. `-- [games] [first seed]`.
use bb_game::{
    game::Game,
    play::{FielderAttrs, base_pos},
};
use bb_math::Vec3;
use bb_rules::Input;
use bb_stats::scorer::{DEFAULT_CHOICE_MARGIN_S, Outcome, score_play};

/// How far along the line from base `b - 1` to `b` a man is, and how far outside it, m.
fn on_leg(p: Vec3, b: u8) -> (f64, f64) {
    let (a, c) = (base_pos(b - 1), base_pos(b));
    let along = (c - a).normalized();
    let q = p - a;
    (q.x * along.x + q.y * along.y, q.x * along.y - q.y * along.x)
}

fn mean(v: &[f64]) -> f64 {
    v.iter().sum::<f64>() / v.len().max(1) as f64
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let num = |i: usize, d: u64| a.get(i).map_or(d, |x| x.parse().unwrap());
    let (n, first) = (num(1, 100), num(2, 0));
    let names = [
        "out, error or choice",
        "single",
        "double",
        "triple or homer",
    ];
    // [swung out, leaves at, width before, width after, speed at first, time to first]
    let mut rows: [Vec<[f64; 6]>; 4] = Default::default();
    let mut legs: [Vec<(f64, f64)>; 2] = Default::default();
    for seed in first..first + n {
        let mut g =
            Game::new(seed, true).with_fielders(core::array::from_fn(FielderAttrs::average));
        let mut plays = Vec::new();
        while let Some(s) = g.step_pitch() {
            plays.push((s.log_index, s.outs_before, s.batter, s.facts, s.viz.actors));
        }
        let done = g.finish();
        let log = bb_schema::log::read(&done.log).unwrap();
        for (ix, outs, batter, facts, actors) in plays {
            let contact = facts.iter().find_map(|f| match *f {
                Input::BatContact { t } => Some(t),
                _ => None,
            });
            let Some(contact) = contact else { continue };
            for (id, track) in &actors {
                let touch = |base: u8| {
                    facts.iter().find_map(|f| match *f {
                        Input::BaseTouched {
                            t,
                            agent,
                            base: b,
                            holding_ball: false,
                        } if agent == *id && b == base => Some(t),
                        _ => None,
                    })
                };
                let wide = |b: u8, t0: f64, t1: f64| {
                    let part = track.iter().filter(|(t, _)| *t > t0 && *t < t1);
                    part.map(|(_, p)| on_leg(*p, b).1).fold(0.0, f64::max)
                };
                for b in 2..=3u8 {
                    if let (Some(t0), Some(t1), Some(t2)) =
                        (touch(b - 1).or(Some(contact)), touch(b), touch(b + 1))
                    {
                        legs[b as usize - 2].push((wide(b, t0, t1), wide(b + 1, t1, t2)));
                    }
                }
                let Some(t1) = touch(1).filter(|_| *id == batter) else {
                    continue;
                };
                let Some(score) = score_play(log.plays[ix], outs as u32, DEFAULT_CHOICE_MARGIN_S)
                else {
                    continue;
                };
                let kind = match score.outcome {
                    Outcome::Hit(b) => b.min(3) as usize,
                    _ => 0,
                };
                let before: Vec<_> = track
                    .iter()
                    .filter(|(t, _)| *t > contact && *t <= t1)
                    .collect();
                let leaves = before
                    .iter()
                    .map(|(_, p)| on_leg(*p, 1))
                    .find(|(x, y)| *x > 5.0 && *y > 0.05)
                    .map_or(f64::NAN, |q| q.0);
                let width = before
                    .iter()
                    .map(|(_, p)| on_leg(*p, 1))
                    .filter(|q| q.0 > 5.0)
                    .map(|q| q.1)
                    .fold(0.0, f64::max);
                let i = before.len();
                let v = if i > 2 {
                    (before[i - 1].1 - before[i - 3].1).norm() / (before[i - 1].0 - before[i - 3].0)
                } else {
                    f64::NAN
                };
                let after = wide(2, t1, touch(2).unwrap_or(t1 + 1.5));
                rows[kind].push([
                    (width > 0.3) as u8 as f64,
                    leaves,
                    width,
                    after,
                    v,
                    t1 - contact,
                ]);
            }
        }
    }
    for (name, rows) in names.iter().zip(&rows) {
        let col = |i: usize, swung: bool| -> f64 {
            let v: Vec<f64> = rows
                .iter()
                .filter(|r| !swung || r[0] == 1.0)
                .map(|r| r[i])
                .filter(|x| x.is_finite())
                .collect();
            mean(&v)
        };
        println!(
            "{name}: {} touch first, {:.0}% swing out; those leave the line {:.1} m from home, {:.2} m wide before first, {:.2} m after; at first {:.2} m/s, {:.3} s (all)",
            rows.len(),
            100.0 * col(0, false),
            col(1, true),
            col(2, true),
            col(3, true),
            col(4, false),
            col(5, false)
        );
    }
    for (b, v) in ["second", "third"].iter().zip(&legs) {
        let (x, y): (Vec<f64>, Vec<f64>) = v.iter().copied().unzip();
        println!(
            "round {b} and on: {} runners, {:.2} m wide before, {:.2} m after",
            v.len(),
            mean(&x),
            mean(&y)
        );
    }
}
