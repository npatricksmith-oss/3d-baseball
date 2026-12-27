//! Diagnostic: what an infielder does between picking up a batted ball on the run and his throw
//! (agent-models §5.5, "On the run"), in games with average fielders. For each throw to first
//! after a pickup at 3 m/s or more: his speed as he takes the ball and as he lets it go, the time
//! between, his hardest braking, and whether the batter was out. `-- [first seed] [games]`.
use bb_rules::Event;

fn main() {
    let a: Vec<u64> = std::env::args()
        .skip(1)
        .filter_map(|s| s.parse().ok())
        .collect();
    let (first, games) = (
        a.first().copied().unwrap_or(2000),
        a.get(1).copied().unwrap_or(50),
    );
    println!("seed,play,pos,hurry,speed_in,speed_out,brake,time,bare,out");
    for seed in first..first + games {
        let mut game = bb_game::game::Game::new(seed, true)
            .with_fielders(core::array::from_fn(bb_game::play::FielderAttrs::average));
        while let Some(step) = game.step_pitch() {
            let viz = &step.viz;
            if step.record.batted.is_none() {
                continue;
            }
            let (Some(&(t0, who)), Some(&(t1, by))) = (viz.secured.first(), viz.released.first())
            else {
                continue;
            };
            let pos = who & 0x7f;
            if who != by || !(1..=6).contains(&pos) || t1 <= t0 {
                continue;
            }
            let Some((_, track)) = viz.actors.iter().find(|(id, _)| *id == who) else {
                continue;
            };
            // His speed over the 0.1 s about `t`, or up to it.
            let at = |t: f64| {
                let i = track.partition_point(|s| s.0 < t).clamp(1, track.len() - 1);
                let ((ta, p), (tb, q)) = (track[i - 1], track[i]);
                p + (q - p) * ((t - ta) / (tb - ta).max(1e-9)).clamp(0.0, 1.0)
            };
            let speed = |t: f64| (at(t) - at(t - 0.1)).norm() / 0.1;
            let speed_in = speed(t0);
            if speed_in < 3.0 {
                continue;
            }
            let (mut brake, mut t) = (0.0_f64, t0 + 0.1);
            while t < t1 {
                brake = brake.max((speed(t - 0.1) - speed(t)) / 0.1);
                t += 0.05;
            }
            let out = step
                .rules_events
                .iter()
                .any(|e| matches!(e, Event::RunnerOut { base: 1, .. }));
            println!(
                "{seed},{},{pos},{:.2},{speed_in:.2},{:.2},{brake:.1},{:.2},{},{}",
                viz.play,
                viz.hurry.first().map_or(0.0, |h| h.0),
                speed(t1),
                t1 - t0,
                u8::from(viz.bare_hands.iter().any(|b| b.1 == who)),
                u8::from(out),
            );
        }
    }
}
