//! Diagnostic: runners' leads as Statcast counts them (Savant basestealing leaderboard,
//! `analysis/statcast/runner_leads.py`): the primary lead and the lead at the release, off
//! first and second with the next base open and the runner not going on the pitch, from the
//! recorded pitches. Third has no tracked figure and is listed for information. The last
//! columns are the lead and the speed when the pitch reaches the plate.
//! `-- [games] [set]`.
use bb_game::play::base_pos;
use bb_math::Vec3;

fn at(track: &[(f64, Vec3)], t: f64) -> Vec3 {
    let i = track.partition_point(|k| k.0 <= t);
    if i == 0 {
        return track[0].1;
    }
    if i == track.len() {
        return track[i - 1].1;
    }
    let (a, b) = (track[i - 1], track[i]);
    a.1 + (b.1 - a.1) * ((t - a.0) / (b.0 - a.0))
}

fn main() {
    let a: Vec<u64> = std::env::args()
        .skip(1)
        .map(|s| s.parse().unwrap())
        .collect();
    let games = a.first().copied().unwrap_or(40);
    let set = a.get(1).copied().unwrap_or(0);
    let hs: Vec<_> = (0..4u64)
        .map(|w| {
            std::thread::spawn(move || {
                // [base][pitches, primary, at the release, at the plate, speed there]
                let mut sum = [[0.0f64; 5]; 4];
                for i in (w..games).step_by(4) {
                    let mut g = bb_game::game::Game::new(set * 1_000_003 + i, true);
                    while let Some(step) = g.step_pitch() {
                        let on = step.viz.delivery.runners;
                        for b in 1..=3usize {
                            let Some(id) = on[b - 1] else { continue };
                            if b < 3 && on[b].is_some()
                                || step.viz.contests.iter().any(|c| c.runner == id)
                            {
                                continue;
                            }
                            let Some((_, track)) = step.viz.actors.iter().find(|x| x.0 == id)
                            else {
                                continue;
                            };
                            let Some((_, stand)) = step.viz.standing.iter().find(|x| x.0 == id)
                            else {
                                continue;
                            };
                            let bag = base_pos(b as u8);
                            let path = base_pos((b as u8 + 1) % 4) - bag;
                            let off = |p: Vec3| (p - bag).dot(path) / path.norm();
                            // Still in his lead at the pitcher's first move: going on the pitch
                            // he is far past a shuffle by the plate.
                            let v = (off(at(track, 0.40)) - off(at(track, 0.36))) / 0.04;
                            if track[0].0 > 0.0 || v > 3.5 {
                                continue;
                            }
                            for (s, x) in sum[b].iter_mut().zip([
                                1.0,
                                off(*stand),
                                off(at(track, 0.0)),
                                off(at(track, 0.40)),
                                v,
                            ]) {
                                *s += x;
                            }
                        }
                    }
                }
                sum
            })
        })
        .collect();
    let mut sum = [[0.0f64; 5]; 4];
    for h in hs {
        for (s, x) in sum.iter_mut().zip(h.join().unwrap()) {
            s.iter_mut().zip(x).for_each(|(s, x)| *s += x);
        }
    }
    for (b, s) in sum.iter().enumerate().skip(1) {
        let ft = |k: usize| s[k] / s[0] / 0.3048;
        println!(
            "base {b}: pitches {} primary {:.2} ft, at release {:.2} ft (gain {:.2}), at the plate {:.2} ft moving {:.2} m/s",
            s[0],
            ft(1),
            ft(2),
            ft(2) - ft(1),
            ft(3),
            s[4] / s[0]
        );
    }
}
