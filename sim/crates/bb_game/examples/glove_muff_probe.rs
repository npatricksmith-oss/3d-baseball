//! Diagnostic (glove muffs, 2026-12-05): every glove attempt at a batted ball in games, from
//! the capture trace: the first attempt of each fielder on each play, split by who (outfield
//! / infield), the ball in the air or down, on his feet or reaching past his arm, and the
//! ball's speed at the glove. A muff is a miss of the pocket (agent-models §5.4).
//! `-- [first seed] [games]`.
use bb_game::live::read_trace;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let first: u64 = a.first().and_then(|s| s.parse().ok()).unwrap_or(0);
    let games: u64 = a.get(1).and_then(|s| s.parse().ok()).unwrap_or(300);
    let fattrs: [bb_game::play::FielderAttrs; 9] = core::array::from_fn(bb_game::play::FielderAttrs::average);
    read_trace::ON.with(|x| x.set(true));
    // BB_DUMP set: also one line per first attempt (who air extending view horiz v), for
    // computing the expected muff rate offline under another glove law.
    let dump = std::env::var("BB_DUMP").is_ok();
    // (who, air, how, speed bin) -> [attempts, pocket misses, rim misses, sum sigma]
    let mut t: std::collections::BTreeMap<(&str, &str, &str, u32), [f64; 4]> = Default::default();
    // (who, air, viewing-time bin in 50 ms) -> [attempts, pocket misses]; on his feet only.
    let mut slow = [0u32; 2];
    let mut tv: std::collections::BTreeMap<(&str, &str, u32), [f64; 2]> = Default::default();
    for seed in first..first + games {
        let mut g = bb_game::game::Game::new(seed, false).with_fielders(fattrs);
        loop {
            read_trace::take();
            read_trace::take_caps();
            let Some(step) = g.step_pitch() else { break };
            read_trace::take();
            let caps = read_trace::take_caps();
            if step.batted.is_none() {
                continue;
            }
            // Dives at a slow ball (under 10 m/s at the glove), every attempt: after an earlier
            // glove attempt on the same play (a ball off a glove) or not.
            for (k, c) in caps.iter().enumerate() {
                if c.diving && c.v < 10.0 {
                    slow[(k > 0) as usize] += 1;
                }
            }
            let mut seen = [false; 9];
            for c in caps {
                if c.i >= 9 || seen[c.i] {
                    continue;
                }
                seen[c.i] = true;
                let who = if c.i >= 6 { "OF" } else if c.i >= 2 { "IF" } else { "P/C" };
                let air = if c.thrown { "throw" } else if c.in_air { "air" } else { "ground" };
                let how = if c.diving { "dive" } else if c.extending { "stretch" } else { "feet" };
                if dump {
                    println!("CAP {who} {air} {} {:.4} {:.3} {:.2}", c.extending as u8, c.view, c.horiz, c.v);
                }
                let mph = c.v / 0.44704;
                let bin = ((mph / 10.0).floor() as u32 * 10).min(100);
                let e = t.entry((who, air, how, bin)).or_default();
                e[0] += 1.0;
                e[1] += (c.d > 0.06) as u32 as f64;
                e[2] += (c.d > 0.12) as u32 as f64;
                e[3] += c.sigma;
                if !c.extending {
                    let vb = ((c.view / 0.05).floor() as u32).min(12) * 50;
                    let e = tv.entry((who, air, vb)).or_default();
                    e[0] += 1.0;
                    e[1] += (c.d > 0.06) as u32 as f64;
                }
            }
        }
    }
    println!("who air    how     mph   n     muff%   past-rim%  mean sigma cm");
    for ((who, air, how, bin), e) in &t {
        println!("{who:3} {air:6} {how:7} {bin:3}+ {:5} {:7.2} {:8.2} {:8.2}", e[0], 100.0 * e[1] / e[0], 100.0 * e[2] / e[0], 100.0 * e[3] / e[0]);
    }
    println!("SLOWDIVES first-touch {} after-a-glove {}", slow[0], slow[1]);
    println!("VIEW who air viewing-ms n muff%  (on his feet)");
    for ((who, air, vb), e) in &tv {
        println!("VIEW {who:3} {air:6} {vb:4}+ {:5} {:7.2}", e[0], 100.0 * e[1] / e[0]);
    }
}
