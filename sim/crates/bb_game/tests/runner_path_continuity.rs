//! Live runner track continuity (issue #309): across real games — specifically including
//! doubles and triples — every live runner's recorded track before `BallDead` must stay
//! continuous without sideways teleports, impossible speeds, standing-to-jog jumps, or sharp
//! mid-leg direction snaps away from a base. (Dead-ball `award_jog` tracks after `BallDead` are
//! covered separately by PR #366.)

use bb_game::game::Game;
use bb_game::live::RunnerDive;
use bb_rules::{AdvanceCause, Event};
use bb_schema::tl::{MarkerKind, PlayTimeline};

const H: f64 = 19.397_3; // 27.432 / sqrt(2)
const BASES: [(f64, f64); 4] = [(H, H), (0.0, 2.0 * H), (-H, H), (0.0, 0.0)];

fn near_base(x: f64, y: f64) -> bool {
    // At 0.1 s knot spacing and ~8 m/s approach speed, a runner turning tightly on a base can have
    // the nearest sample up to ~0.8 m from the bag.
    BASES.iter().any(|&(bx, by)| (x - bx).hypot(y - by) <= 0.85)
}

fn is_dive_touch(dives: &[RunnerDive], agent: u16, t0: f64, t1: f64) -> bool {
    dives
        .iter()
        .any(|d| d.agent == agent && d.touched && d.t_end >= t0 - 1e-3 && d.t_end <= t1 + 1e-3)
}

fn check_track(label: &str, agent: u16, pts: &[(f64, f64, f64)], dives: &[RunnerDive]) {
    for w in pts.windows(2) {
        let dt = w[1].0 - w[0].0;
        if dt <= 1e-4 {
            continue;
        }
        let d = (w[1].1 - w[0].1).hypot(w[1].2 - w[0].2);
        let spd = d / dt;
        let dive_touch = is_dive_touch(dives, agent, w[0].0, w[1].0);
        if dive_touch {
            // Diving back snaps `r.s` to the bag once the outstretched hand (`DIVE_REACH_M = 0.4`)
            // touches it. The 0.75 m / 2.0 m first-base lead blend scales Euclidean distance by
            // sqrt(1 + 0.375^2) ~= 1.068 (~0.43 m snap plus physical glide speed over `dt`).
            assert!(
                d <= 1.15 && d <= 0.46 + 10.5 * dt,
                "{label} agent {agent:#x}: dive-touch jump {d:.3} m in {dt:.3} s ({spd:.2} m/s) at t={:.3}->{:.3}",
                w[0].0,
                w[1].0
            );
        } else {
            assert!(
                spd <= 10.5,
                "{label} agent {agent:#x}: jumped {d:.3} m in {dt:.3} s ({spd:.2} m/s) from ({:.2},{:.2}) to ({:.2},{:.2}) at t={:.3}->{:.3}",
                w[0].1,
                w[0].2,
                w[1].1,
                w[1].2,
                w[0].0,
                w[1].0
            );
        }
    }

    for w in pts.windows(3) {
        let dt1 = w[1].0 - w[0].0;
        let dt2 = w[2].0 - w[1].0;
        if dt1 <= 1e-4 || dt2 <= 1e-4 {
            continue;
        }
        let v1x = (w[1].1 - w[0].1) / dt1;
        let v1y = (w[1].2 - w[0].2) / dt1;
        let v2x = (w[2].1 - w[1].1) / dt2;
        let v2y = (w[2].2 - w[1].2) / dt2;
        let v1 = v1x.hypot(v1y);
        let v2 = v2x.hypot(v2y);
        let dive_touch = is_dive_touch(dives, agent, w[0].0, w[2].0);
        if dive_touch {
            continue;
        }
        if dt1 >= 0.05 && dt2 >= 0.05 {
            assert!(
                !(v1 < 0.5 && v2 > 5.0),
                "{label} agent {agent:#x}: jumped from standing ({v1:.2} m/s) to {v2:.2} m/s at t={:.3}->{:.3}->{:.3}",
                w[0].0,
                w[1].0,
                w[2].0
            );
        }
        if !near_base(w[1].1, w[1].2) && v1 > 1.0 && v2 > 1.0 {
            let cross = v1x * v2y - v1y * v2x;
            let dot = v1x * v2x + v1y * v2y;
            let ang = cross.atan2(dot).abs().to_degrees();
            assert!(
                ang <= 45.0,
                "{label} agent {agent:#x}: turned {ang:.1} deg mid-leg away from any base at ({:.2},{:.2}) (v1={v1:.2}, v2={v2:.2}, t={:.3}->{:.3}->{:.3})",
                w[1].1,
                w[1].2,
                w[0].0,
                w[1].0,
                w[2].0
            );
        }
    }
}

/// What the games had, over which the tracks were checked.
#[derive(Default)]
struct Seen {
    doubles: usize,
    triples: usize,
    runner_tracks: usize,
    encoded_xbh_tracks: usize,
}

/// Checks every runner's track in one game.
fn check_game(seed: u64) -> Seen {
    let mut seen = Seen::default();
    let mut g = Game::new(seed, true);
    while let Some(s) = g.step_pitch() {
        if s.batted.is_none() {
            continue;
        }
        let mut has_double = false;
        let mut has_triple = false;
        for e in &s.rules_events {
            if let Event::RunnerAdvanced {
                from: 0,
                to,
                cause: AdvanceCause::OnPlay,
                ..
            } = e
            {
                match to {
                    2 => has_double = true,
                    3 => has_triple = true,
                    _ => {}
                }
            }
        }
        if has_double {
            seen.doubles += 1;
        }
        if has_triple {
            seen.triples += 1;
        }

        let label = format!("seed {seed} play {}", s.play);
        // Always verify raw live-play runner tracks (never include post-play dead-ball jogs).
        for (agent, tr) in &s.viz.actors {
            if agent & 0x80 != 0 {
                continue;
            }
            seen.runner_tracks += 1;
            let pts: Vec<(f64, f64, f64)> = tr.iter().map(|&(t, p)| (t, p.x, p.y)).collect();
            check_track(&label, *agent, &pts, &s.viz.runner_dives);
        }

        // On doubles and triples, also verify the encoded timeline strictly before `BallDead`.
        if has_double || has_triple {
            let bytes = bb_game::timeline::encode(&s, &g.st, &g.rosters);
            let tl = flatbuffers::root::<PlayTimeline>(&bytes).unwrap();
            let dead = tl
                .markers()
                .unwrap()
                .iter()
                .find(|m| m.kind() == MarkerKind::BallDead)
                .map(|m| m.t())
                .unwrap_or(f32::INFINITY);
            for a in tl.actors().unwrap().iter() {
                if a.agent() & 0x80 != 0 {
                    continue;
                }
                seen.encoded_xbh_tracks += 1;
                let pts: Vec<(f64, f64, f64)> = a
                    .root()
                    .unwrap()
                    .iter()
                    .filter(|k| k.t() < dead - 1e-4)
                    .map(|k| (k.t() as f64, k.p().x() as f64, k.p().y() as f64))
                    .collect();
                check_track(
                    &format!("{label} (tl)"),
                    a.agent(),
                    &pts,
                    &s.viz.runner_dives,
                );
            }
        }
    }
    seen
}

#[test]
fn live_runner_tracks_stay_continuous_including_doubles_and_triples() {
    let mut all = Seen::default();
    // Four games at a time: a triple comes about once in 27 games, so this can take a hundred.
    for first in (0..200u64).step_by(4) {
        // Scan at least 40 games, and keep going until we have checked multiple triples as well.
        if first >= 40 && all.triples >= 3 && all.doubles >= 40 {
            break;
        }
        std::thread::scope(|s| {
            let games: Vec<_> = (first..first + 4)
                .map(|seed| s.spawn(move || check_game(seed)))
                .collect();
            for game in games {
                let seen = game.join().unwrap_or_else(|e| std::panic::resume_unwind(e));
                all.doubles += seen.doubles;
                all.triples += seen.triples;
                all.runner_tracks += seen.runner_tracks;
                all.encoded_xbh_tracks += seen.encoded_xbh_tracks;
            }
        });
    }

    assert!(all.doubles > 0, "expected to scan at least one double");
    assert!(all.triples > 0, "expected to scan at least one triple");
    assert!(all.runner_tracks > 0 && all.encoded_xbh_tracks > 0);
}
