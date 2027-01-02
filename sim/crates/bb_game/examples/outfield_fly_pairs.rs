//! Diagnostic (#857): the same fly with the physical outfield off and on.
//! Two games from one seed run pitch by pitch. While they stay in the same
//! state, each man whose own body chased a fly is one row (two men can chase
//! one ball, so a ball can have two rows): what he did with it in the
//! ordinary game and in the physical one. The clock for routes and speeds
//! starts when his body took the chase in the physical game (the first
//! time of `engaged`, after his reaction), not at contact. It ends when he
//! has the ball, or when the ball would come down untouched. "Caught" here
//! means that he was the first to have the ball and had it before that
//! time, by his own glove or by the ordinary reach test. His top speed is
//! the most he covers in any 0.25 s of that, and his speed at the ball is
//! over the last 0.25 s: the difference is what he braked.
//! `-- [first seed] [games] [settings]` (settings as `bb game
//! --physical-outfield`, default `default`).
use bb_game::{
    game::{Game, PitchStep},
    live::{
        first_base_contact::Kind,
        outfield_fly::{Config, Handback},
    },
};
use bb_math::Vec3;

/// The fielder's path length, m, over `from..=to`.
fn path(step: &PitchStep, id: u16, from: f64, to: f64) -> f64 {
    let Some((_, track)) = step.viz.actors.iter().find(|a| a.0 == id) else {
        return f64::NAN;
    };
    let at = |t: f64| -> Vec3 {
        let i = track.partition_point(|p| p.0 < t).clamp(1, track.len() - 1);
        let (a, b) = (track[i - 1], track[i]);
        a.1 + (b.1 - a.1) * ((t - a.0) / (b.0 - a.0)).clamp(0.0, 1.0)
    };
    let n = ((to - from) / 0.05).ceil().max(1.0) as usize;
    (0..n)
        .map(|k| {
            let (a, b) = (
                from + (to - from) * k as f64 / n as f64,
                from + (to - from) * (k + 1) as f64 / n as f64,
            );
            (at(b) - at(a)).norm()
        })
        .sum()
}

/// His top speed and his speed at the end of `from..=to`, m/s, each over 0.25 s.
fn speeds(step: &PitchStep, id: u16, from: f64, to: f64) -> (f64, f64) {
    const SPAN: f64 = 0.25;
    if to - from < SPAN {
        return (f64::NAN, f64::NAN);
    }
    let n = ((to - from - SPAN) / 0.05).floor() as usize;
    let top = (0..=n)
        .map(|k| {
            let a = from + 0.05 * k as f64;
            path(step, id, a, a + SPAN) / SPAN
        })
        .fold(0.0, f64::max);
    (top, path(step, id, to - SPAN, to) / SPAN)
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let first: u64 = a.first().and_then(|s| s.parse().ok()).unwrap_or(0);
    let games: u64 = a.get(1).and_then(|s| s.parse().ok()).unwrap_or(10);
    let config = Config::parse(a.get(2).map_or("default", |s| s.as_str())).expect("settings");
    println!(
        "seed,play,label,fielder,down_s,off_caught,off_s,on,on_s,gap_m,bend_s,reach_s,off_path_m,on_path_m,straight_m,off_top_mps,off_end_mps,on_top_mps,on_end_mps"
    );
    for seed in first..first + games {
        let mut off = Game::new(seed, true);
        let mut on = Game::new(seed, true).with_outfield_fly(config);
        while let (Some(x), Some(y)) = (off.step_pitch(), on.step_pitch()) {
            let down = |s: &PitchStep| s.batted.as_ref().and_then(|p| p.first_bounce());
            if x.batter != y.batter || x.outs_before != y.outs_before || down(&x) != down(&y) {
                // The games are no longer in the same state.
                break;
            }
            let (Some(track), Some((down, x0, y0))) = (y.outfield_fly.as_deref(), down(&y)) else {
                continue;
            };
            for man in &track.men {
                let e = man.evidence;
                let Some((from, _)) = e.engaged else { continue };
                let took = |s: &PitchStep| {
                    s.viz
                        .secured
                        .first()
                        .filter(|c| c.0 < down && c.1 == man.id)
                        .map(|c| c.0)
                };
                let (off_s, on_s) = (took(&x), took(&y));
                let label = match (e.hit.map(|h| h.kind), e.control, e.missed, e.handed_back) {
                    (_, Some(_), ..) => "catch",
                    (Some(Kind::Rim), ..) => "rim",
                    (Some(_), ..) => "body",
                    (_, _, Some(_), _) => "miss",
                    (_, _, _, Some((_, Handback::Wall))) => "wall",
                    (_, _, _, Some((_, Handback::Dive))) => "dive",
                    (_, _, _, Some((_, Handback::LongShot))) => "long",
                    (_, _, _, Some((_, Handback::Hop))) => "hop",
                    (_, _, _, Some((_, Handback::Late))) => "late",
                    _ => "chase",
                };
                let start = man
                    .frames
                    .first()
                    .map_or(Vec3::ZERO, |f| f.root + track.origin);
                let contact = from.min(down);
                let (off_top, off_end) = speeds(&x, man.id, contact, off_s.unwrap_or(down));
                let (on_top, on_end) = speeds(&y, man.id, contact, on_s.unwrap_or(down));
                println!(
                    "{seed},{},{:?},{},{down:.3},{},{:.3},{label},{:.3},{:.3},{:.3},{:.3},{:.2},{:.2},{:.2},{off_top:.2},{off_end:.2},{on_top:.2},{on_end:.2}",
                    y.play,
                    y.viz.label,
                    man.id & 0x7F,
                    u8::from(off_s.is_some()),
                    off_s.unwrap_or(f64::NAN),
                    on_s.unwrap_or(f64::NAN),
                    e.missed.map_or(f64::NAN, |m| m.1),
                    e.bend_seen.map_or(f64::NAN, |b| b.0),
                    e.reach_from.unwrap_or(f64::NAN),
                    path(&x, man.id, contact, off_s.unwrap_or(down)),
                    path(&y, man.id, contact, on_s.unwrap_or(down)),
                    (Vec3::new(x0, y0, 0.0) - start).norm(),
                );
            }
        }
    }
}
