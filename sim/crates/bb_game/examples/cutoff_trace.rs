//! Diagnostic: one play's runner ticks, base looks and facts, with average fielders as in
//! `caught_probe`. `-- <seed> <play>`
fn main() {
    let a: Vec<u64> = std::env::args().skip(1).map(|s| s.parse().unwrap()).collect();
    let (seed, play) = (a[0], a[1] as u32);
    let fattrs: [bb_game::play::FielderAttrs; 9] = core::array::from_fn(bb_game::play::FielderAttrs::average);
    let mut g = bb_game::game::Game::new(seed, false).with_fielders(fattrs);
    loop {
        let bases = g.st.bases;
        let outs = g.st.outs;
        let (step, ticks, looks) = bb_game::live::runner_trace::capture_with_looks(|| g.step_pitch());
        let Some(step) = step else { break };
        if step.play != play {
            continue;
        }
        println!("bases {bases:?} outs {outs}");
        for f in &step.facts {
            println!("  {f:?}");
        }
        for l in &looks {
            println!("look {l:?}");
        }
        let mut last = -1.0;
        for k in &ticks {
            if k.t - last >= 0.2 || k.t < 0.0 {
                println!("tick r{} t {:.2} s {:.1} v {:.1} goal {} {:?} down {}", k.runner, k.t, k.s, k.signed_mps, k.goal, k.cause, k.ball_down);
                last = k.t;
            }
        }
        for e in &step.rules_events {
            println!("ev {e:?}");
        }
        break;
    }
}
