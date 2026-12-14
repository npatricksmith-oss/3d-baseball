//! Runners' own steal decisions (agent-models §6.1, "The steal") against Statcast's
//! basestealing leaderboard (target base 2B, 2023-25, `analysis/statcast/steal_by_speed.py`):
//! attempts per opportunity and the share safe, for runners of one speed. An opportunity is
//! a pitch with a runner on first and second open (Statcast's `n_init` counts the same with
//! third taken too; the sim's runner does not decide with a man on third).
//!
//! cargo run --release -p bb_game --example steal_decisions [games] [speed ft/s] [first seed]
use bb_agents::running::OnThePitch;
use bb_game::game::Game;
use bb_rules::{AdvanceCause, Event};
use std::sync::atomic::{AtomicU64, Ordering};

static SPEED_BITS: AtomicU64 = AtomicU64::new(0);
fn speed(_id: bb_rules::AgentId) -> f64 {
    f64::from_bits(SPEED_BITS.load(Ordering::Relaxed))
}

#[derive(Default, Clone)]
struct C {
    opp: [u32; 3],
    att: [u32; 3],
    sb: [u32; 3],
    cs: [u32; 3],
    full_sends: u32,
    runs: u64,
    quick: u64,
    games: u64,
    margin: Vec<f64>,
    dist: Vec<f64>,
    gain: Vec<f64>,
    rows: Vec<String>,
}

fn run(seeds: std::ops::Range<u64>) -> C {
    let mut c = C::default();
    for seed in seeds {
        let mut g = Game::new(seed, false).with_runner_speed(speed);
        loop {
            let st = g.st.clone();
            let moves = g.pitch_moves();
            let opp = st.bases[0].is_some() && st.bases[1].is_none();
            let Some(step) = g.step_pitch() else { break };
            if !opp { continue; }
            let o = st.outs as usize;
            c.opp[o] += 1;
            if moves[1] != OnThePitch::Go { continue; }
            if st.balls == 3 && st.strikes == 2 { c.full_sends += 1; continue; }
            c.att[o] += 1;
            let ev = &step.rules_events;
            let r1 = st.bases[0].unwrap();
            if ev.iter().any(|e| matches!(e, Event::RunnerAdvanced { runner, cause: AdvanceCause::Steal, .. } if *runner == r1)) { c.sb[o] += 1 }
            else if ev.iter().any(|e| matches!(e, Event::RunnerOut { runner, .. } if *runner == r1)) && step.batted.is_none() { c.cs[o] += 1 }
        }
        let r = g.finish();
        c.runs += (r.runs[0] + r.runs[1]) as u64;
        c.quick += r.quick_pitches as u64;
        c.games += 1;
        for (_, s) in &r.steals { c.margin.push(s.t_tag - s.t_touch); c.dist.push(s.dist_at_catch_ft); c.gain.push(s.gain_at_catch_ft); c.rows.push(format!("{:.3},{:.4},{}", s.dist_at_catch_ft, s.pop_s, !s.safe as u8)); }
    }
    c
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let n: u64 = a.get(1).map(|x| x.parse().unwrap()).unwrap_or(300);
    let ft: f64 = a.get(2).map(|x| x.parse().unwrap()).unwrap_or(27.0);
    let s0: u64 = a.get(3).map(|x| x.parse().unwrap()).unwrap_or(0);
    SPEED_BITS.store((ft * 0.3048).to_bits(), Ordering::Relaxed);
    const THREADS: u64 = 4;
    let parts: Vec<C> = std::thread::scope(|sc| {
        let hs: Vec<_> = (0..THREADS).map(|i| sc.spawn(move || run(s0 + n * i / THREADS..s0 + n * (i + 1) / THREADS))).collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let mut t = C::default();
    for p in parts {
        for o in 0..3 { t.opp[o] += p.opp[o]; t.att[o] += p.att[o]; t.sb[o] += p.sb[o]; t.cs[o] += p.cs[o]; }
        t.full_sends += p.full_sends; t.runs += p.runs; t.quick += p.quick; t.games += p.games; t.margin.extend(p.margin); t.dist.extend(p.dist); t.gain.extend(p.gain); t.rows.extend(p.rows);
    }
    println!("{} games, runners {ft:.1} ft/s; runs/team-game {:.2}", t.games, t.runs as f64 / (2.0 * t.games as f64));
    let (mut o_, mut a_, mut s_, mut c_) = (0, 0, 0, 0);
    for o in 0..3 {
        println!("  {o} out: opportunities {:6}  attempts {:5} ({:.2}%)  safe {:4} out {:4} ({:.1}% safe)", t.opp[o], t.att[o], 100.0 * t.att[o] as f64 / t.opp[o].max(1) as f64, t.sb[o], t.cs[o], 100.0 * t.sb[o] as f64 / (t.sb[o] + t.cs[o]).max(1) as f64);
        o_ += t.opp[o]; a_ += t.att[o]; s_ += t.sb[o]; c_ += t.cs[o];
    }
    println!("  all : opportunities {o_:6} ({:.1}/game)  attempts {a_:5} ({:.2}%, {:.2}/game)  safe {:.1}%; 3-2 sends {}", o_ as f64 / t.games as f64, 100.0 * a_ as f64 / o_.max(1) as f64, a_ as f64 / t.games as f64, 100.0 * s_ as f64 / (s_ + c_).max(1) as f64, t.full_sends);
    println!("  quick deliveries: {:.1}% of opportunities", 100.0 * t.quick as f64 / o_.max(1) as f64);
    let n = t.dist.len().max(1) as f64;
    let m = t.dist.iter().sum::<f64>() / n;
    let sd = (t.dist.iter().map(|x| (x - m) * (x - m)).sum::<f64>() / n).sqrt();
    println!("  every steal race (3-2 sends too): {} races, runner's distance from second at the catch {m:.2} ft, sd {sd:.2} ft", t.dist.len());
    let mg = t.gain.iter().sum::<f64>() / n;
    let sg = (t.gain.iter().map(|x| (x - mg) * (x - mg)).sum::<f64>() / n).sqrt();
    println!("  ground gained past the primary lead by the catch {mg:.2} ft, sd {sg:.2} ft (MLB timing part about 2.5 ft)");
    if let Ok(path) = std::env::var("STEAL_ROWS") {
        std::fs::write(path, format!("dist,pop,cs\n{}\n", t.rows.join("\n"))).unwrap();
    }
}
