//! Diagnostic (two-out force at second, #123): one JSON line per play with two out, a runner on
//! first (`bases`: bit 0 first, 1 second, 2 third) and an infielder's first throw or carry: his
//! spot, the ball's exit speed, his believed options for the force at second and for the batter
//! at first as he chose, and what he took. `analysis/statcast/two_out_choice_rules.py` compares
//! choice rules on it with Statcast. `-- [games] [set]`.
use bb_game::live::choice_trace::capture;
use bb_physics::ground::Segment;
fn main() {
    let a: Vec<u64> = std::env::args()
        .skip(1)
        .map(|s| s.parse().unwrap())
        .collect();
    let games = a.first().copied().unwrap_or(200);
    let set = a.get(1).copied().unwrap_or(0);
    for i in 0..games {
        let seed = set * 1_000_003 + i;
        let mut g = bb_game::game::Game::new(seed, false);
        loop {
            let (outs, b) = (g.st.outs, g.st.bases);
            let (step, choices) = capture(|| g.step_pitch());
            let Some(step) = step else { break };
            if outs != 2 || b[0].is_none() {
                continue;
            }
            let Some(path) = step.batted.as_ref() else {
                continue;
            };
            let ev = match path.segments.first() {
                Some(Segment::Flight { tr, .. }) => tr.first().s.v.norm(),
                Some(Segment::Roll { v0, .. }) => v0.norm(),
                None => f64::NAN,
            };
            let Some(t) = choices
                .iter()
                .find(|c| c.action == "throw" || c.action.contains("carry"))
            else {
                continue;
            };
            // The table as he first could let the ball go (the "decide" record), else at the throw.
            let c = choices
                .iter()
                .find(|c| c.action == "decide" && c.holder == t.holder)
                .unwrap_or(t);
            let pos = c.holder & 0x7f;
            if !(1..=6).contains(&pos) {
                continue;
            }
            let opt = |b: u8, carry: bool| {
                c.options.iter().find(|o| o.base == b && (o.kind == "carry") == carry).map(|o| {
                    format!("{{\"runner_at\":{:.3},\"ball_at\":{:.3},\"recv_at\":{:.3},\"dist\":{:.2},\"p\":{:.4},\"set_at\":{:.3}}}", o.runner_at, o.ball_at, o.receiver_at.unwrap_or(f64::NAN), o.distance, o.p_out.unwrap_or(0.0), o.set_at.unwrap_or(f64::NAN))
                }).unwrap_or("null".to_string())
            };
            println!(
                "{{\"seed\":{seed},\"bases\":{},\"play\":{},\"pos\":{pos},\"x\":{:.2},\"y\":{:.2},\"t\":{:.3},\"ev\":{:.2},\"took\":{},\"action\":\"{}\",\"t1\":{},\"t2\":{},\"c1\":{},\"c2\":{}}}",
                (b[0].is_some() as u8)
                    | ((b[1].is_some() as u8) << 1)
                    | ((b[2].is_some() as u8) << 2),
                step.play,
                c.from.x,
                c.from.y,
                c.t,
                ev,
                t.base,
                c.action,
                opt(1, false),
                opt(2, false),
                opt(1, true),
                opt(2, true)
            );
        }
    }
}
