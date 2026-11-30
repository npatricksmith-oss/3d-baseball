//! Diagnostic: runners' leads on a game's pitches (agent-models §6.1).
//! `-- <seed>`: one line per pitch with a runner on (play, inning, outs, count, bases, label).
//! `-- <seed> <play> [<play> ...]`: those pitches' runner tracks, every 0.1 s, from the first
//! shuffle step; with `TIMELINES=<dir>` each is also written there as `<seed>-<play>.timeline`.
fn main() {
    let a: Vec<u64> = std::env::args().skip(1).map(|s| s.parse().unwrap()).collect();
    let seed = a.first().copied().unwrap_or(58186);
    let plays: Vec<u32> = a.iter().skip(1).map(|&p| p as u32).collect();
    let dir = std::env::var("TIMELINES").ok();
    let mut g = bb_game::game::Game::new(seed, true);
    loop {
        let (inning, half, outs, balls, strikes, bases) = (g.st.inning, g.st.half, g.st.outs, g.st.balls, g.st.strikes, g.st.bases);
        let Some(step) = g.step_pitch() else { break };
        let bits = bases.iter().enumerate().filter(|(_, b)| b.is_some()).fold(0u8, |m, (i, _)| m | 1 << i);
        if plays.is_empty() {
            if bits != 0 {
                println!("play {} {:?}{} outs {} count {}-{} bases {} | {}", step.play, half, inning, outs, balls, strikes, bits, step.viz.label);
            }
            continue;
        }
        if !plays.contains(&step.play) {
            continue;
        }
        println!("== play {} {:?}{} outs {} count {}-{} bases {} | {}", step.play, half, inning, outs, balls, strikes, bits, step.viz.label);
        println!("contact {:?} plate {:?}", step.record.contact_state.map(|c| c.0), step.record.t_plate);
        if let Some(d) = &dir {
            let bytes = bb_game::timeline::encode(&step, &g.st, &g.rosters);
            std::fs::write(format!("{d}/{seed}-{}.timeline", step.play), bytes).unwrap();
        }
        for (id, tr) in step.viz.actors.iter().filter(|(id, tr)| id & 0x80 == 0 && tr.first().is_some_and(|k| k.0 < 0.0)) {
            let mut s = Vec::new();
            let mut t = tr[0].0;
            let mut last = tr[0].1;
            let mut prev_t = t;
            while t <= tr.last().unwrap().0.min(12.0) {
                let i = tr.iter().take_while(|k| k.0 <= t).count().max(1) - 1;
                let p = tr[i].1;
                let v = (p - last).norm() / (t - prev_t).max(1e-9);
                s.push(format!("{t:.1}:({:.2},{:.2}) {v:.1}m/s", p.x, p.y));
                (last, prev_t) = (p, t);
                t += 0.1;
            }
            println!("runner {id:#x}\n  {}", s.join("\n  "));
        }
    }
}
