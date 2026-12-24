//! Diagnostic (issue #133): what the batter does when an infielder's throw to first gets away.
//! A play counts when an infielder fields a ball, his throw passes within 6 m of first and the
//! next man to have it takes it more than 3 m from the bag (and not at second), no sooner than
//! half a second before the batter touches first.
//! Prints each play, then where the batters ended by how far from the bag the ball was picked
//! up. Compare with `analysis/retrosheet/overthrows_at_first.py`. `-- [games] [first seed]`.
use bb_game::{game::Game, play::FielderAttrs};
use bb_rules::{Event, Input, ReleaseKind, Touch};
use std::collections::BTreeMap;

const FIRST: (f64, f64) = (19.397_352_394_109_67, 19.397_352_394_109_67);

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let n: u64 = a.get(1).map_or(300, |x| x.parse().unwrap());
    let first: u64 = a.get(2).map_or(0, |x| x.parse().unwrap());
    let mut rows: Vec<(u64, u32, String, f64, f64, i32, bool)> = std::thread::scope(|s| {
        let hs: Vec<_> = (0..4u64)
            .map(|k| {
                s.spawn(move || {
                    (first..first + n)
                        .filter(|x| x % 4 == k)
                        .flat_map(game)
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    rows.sort_by_key(|r| (r.0, r.1));
    let mut c: BTreeMap<(u8, String), u32> = BTreeMap::new();
    for (seed, play, on, far, wait, end, dead) in &rows {
        let ends = if *dead {
            "awarded bases".into()
        } else if *end < 0 {
            format!("out at {}", -end)
        } else {
            format!("ends at {end}")
        };
        println!(
            "{seed}/{play} {on:5} picked up {far:5.1} m from first, {wait:5.2} s after he touched it: {ends}"
        );
        let band = if *dead { 9 } else { (far / 5.0).min(6.0) as u8 };
        *c.entry((band, ends)).or_default() += 1;
    }
    println!("\n{} throws got away in {n} games", rows.len());
    for ((b, e), k) in c {
        let b = if b == 9 {
            "out of play".into()
        } else {
            format!("{}+ m", b * 5)
        };
        println!("  {b:12} {e:14} {k}");
    }
}

fn game(seed: u64) -> Vec<(u64, u32, String, f64, f64, i32, bool)> {
    let mut out = Vec::new();
    let mut g = Game::new(seed, true).with_fielders(core::array::from_fn(FielderAttrs::average));
    loop {
        let bat = g.st.batter;
        let on: String =
            g.st.bases
                .iter()
                .map(|b| if b.is_some() { 'x' } else { '-' })
                .collect();
        let Some(st) = g.step_pitch() else { break };
        if st.batted.is_none() {
            continue;
        }
        // The first man to have the ball, an infielder, and when he threw it.
        let Some(i) = st
            .facts
            .iter()
            .position(|f| matches!(f, Input::GloveSecured { .. }))
        else {
            continue;
        };
        let Input::GloveSecured { fielder, .. } = st.facts[i] else {
            continue;
        };
        if (fielder & 0x7f) > 6 {
            continue;
        }
        let Some((j, t0)) = st.facts[i..]
            .iter()
            .enumerate()
            .find_map(|(j, f)| match *f {
                Input::BallReleasedFromGlove {
                    t,
                    kind: ReleaseKind::Throw,
                    ..
                } => Some((i + j, t)),
                _ => None,
            })
        else {
            continue;
        };
        let next = st.facts[j..].iter().find_map(|f| match *f {
            Input::GloveSecured { t, x, y, .. } => Some((t, x, y, false)),
            Input::BallTouched {
                t,
                what: Touch::OutOfPlay { x, y, .. },
            } => Some((t, x, y, true)),
            _ => None,
        });
        let Some((t1, x, y, dead)) = next else {
            continue;
        };
        let near = st
            .viz
            .batted
            .iter()
            .filter(|p| p[0] >= t0 && p[0] <= t1)
            .map(|p| (p[1] - FIRST.0).hypot(p[2] - FIRST.1))
            .fold(f64::INFINITY, f64::min);
        let far = (x - FIRST.0).hypot(y - FIRST.1);
        let touched = st.facts.iter().find_map(|f| match *f {
            Input::BaseTouched {
                t,
                agent,
                base: 1,
                holding_ball: false,
            } if agent == bat => Some(t),
            _ => None,
        });
        // Taken at second, or well before he got there: a throw to another base.
        let at_second = x.hypot(y - 2.0 * FIRST.1) <= 3.0;
        let (Some(tb), true) = (touched, near <= 6.0 && !at_second && (far > 3.0 || dead)) else {
            continue;
        };
        if t1 < tb - 0.5 {
            continue;
        }
        let end = st.rules_events.iter().fold(1i32, |e, x| match *x {
            Event::RunnerOut { runner, base, .. } if runner == bat => -(base as i32).max(1),
            Event::RunnerAdvanced { runner, to, .. } if runner == bat && e > 0 => e.max(to as i32),
            _ => e,
        });
        out.push((seed, st.play, on, far, t1 - tb, end, dead));
    }
    out
}
