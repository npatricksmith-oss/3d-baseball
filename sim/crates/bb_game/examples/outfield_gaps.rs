//! Outfield coordination on non-HR balls in play, the two standard ledger sets.
//! One row per game. Sum counts within a set before dividing hits by balls.
//! Run with cargo run --release -p bb_game --example outfield_gaps
use bb_game::{game::Game, live::job_trace, play::FielderAttrs};
use bb_rules::{Event, Input, PaResult, Touch};

fn game(seed: u64) {
    job_trace::ON.set(true);
    let mut g = Game::new(seed, false).with_fielders(core::array::from_fn(FielderAttrs::average));
    let (mut drops, mut pulls, mut overlaps) = (0, 0, 0);
    while let Some(step) = g.step_pitch() {
        let ticks = job_trace::take();
        if !step.rules_events.iter().any(|e| {
            matches!(
                e,
                Event::PlateAppearanceEnded {
                    result: PaResult::BattedBall,
                    ..
                }
            )
        }) {
            continue;
        }
        let Some(touch) = step
            .facts
            .iter()
            .find(|f| matches!(f, Input::BallTouched { .. } | Input::GloveSecured { .. }))
        else {
            continue;
        };
        let end = match touch {
            Input::BallTouched { t, .. } | Input::GloveSecured { t, .. } => *t,
            _ => unreachable!(),
        };
        let air = &ticks[..ticks.partition_point(|a| a.t <= end)];
        let Some(last) = air.last() else { continue };
        let pairs = [(6, 7), (6, 8), (7, 8)];
        // Centre separation as a proxy for contact. No body collision event in the sim.
        overlaps += air.iter().any(|a| {
            pairs
                .iter()
                .any(|&(i, j)| (a.pos[i] - a.pos[j]).norm() < 0.6)
        }) as usize;
        if let Input::BallTouched {
            what: Touch::Ground { x, y },
            ..
        } = touch
        {
            let near = |i: usize| (last.pos[i].x - x).hypot(last.pos[i].y - y) <= 3.0;
            drops += pairs.iter().any(|&(i, j)| near(i) && near(j)) as usize;
        }
        // Both chased in the last second and neither is still chasing at first touch.
        let stopped = |i: usize| {
            last.job[i] != 1
                && air
                    .iter()
                    .rev()
                    .take_while(|a| a.t >= end - 1.0)
                    .any(|a| a.job[i] == 1)
        };
        pulls += pairs.iter().any(|&(i, j)| stopped(i) && stopped(j)) as usize;
    }
    let r = g.finish();
    let digest: String = r.digest.iter().map(|b| format!("{b:02x}")).collect();
    let mut by = [0; 8];
    for b in &r.bip_detail {
        let k = [10.0, 25.0, 50.0].partition_point(|&x| x <= b.launch_rad.to_degrees());
        by[2 * k] += b.hit as u32;
        by[2 * k + 1] += 1;
    }
    let totals = [
        u32::from(r.runs[0] + r.runs[1]),
        r.pa,
        r.pitches,
        r.k,
        r.bb,
        r.hr,
        r.reached_bip,
        r.bip,
    ];
    let stats = totals
        .iter()
        .chain(&by)
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(" ");
    println!("{seed} {drops} {pulls} {overlaps} {digest} {stats}");
}

fn main() {
    println!(
        "seed drops pulls overlaps digest runs pa pitches k bb hr reached bip gb_h gb ld_h ld fb_h fb pu_h pu"
    );
    std::thread::scope(|s| {
        for k in 0..4 {
            s.spawn(move || {
                for i in (k..600).step_by(4) {
                    game(i / 300 * 1_000_003_000 + i % 300);
                }
            });
        }
    });
}
