//! Runners going on a full count and the catcher's throw, against Retrosheet 2024
//! (analysis/retrosheet/run_on_pitch_outcomes.py): with first base alone taken and fewer than
//! two out, the share of 3-2 pitches the runner goes on, what the pitch then was, and on a
//! strikeout how often the catcher's throw got him (MLB: 62 of 156, 39.7%). Also the race's
//! parts as Statcast measures them (runner distance from second at the catch, pop time).
//!
//! cargo run --release -p bb_game --example steal_rates [games] [first seed] [runner speed ft/s]
//! (default: the league's; Retrosheet 2024 runners sent on 3-2 average 27.7 ft/s, Statcast
//! sprint speed: analysis/retrosheet/runner_speed_of_senders.py)
use bb_agents::running::OnThePitch;
use bb_game::game::Game;
use bb_rules::{AdvanceCause, Event, PaResult};
use std::sync::atomic::{AtomicU64, Ordering};

static SPEED_BITS: AtomicU64 = AtomicU64::new(0);
fn speed(_id: bb_rules::AgentId) -> f64 {
    f64::from_bits(SPEED_BITS.load(Ordering::Relaxed))
}

#[derive(Default, Clone)]
struct C {
    pitches: [u32; 2],
    going: [u32; 2],
    k_sb: [u32; 2],
    k_cs: [u32; 2],
    bb: [u32; 2],
    inplay: [u32; 2],
    foul: [u32; 2],
    dist: f64,
    pop: f64,
    margin: Vec<f64>,
    runs: u64,
    games: u64,
}

fn run(seeds: std::ops::Range<u64>) -> C {
    let mut c = C::default();
    for seed in seeds {
        let mut g = Game::new(seed, false).with_runner_speed(speed);
        loop {
            let st = g.st.clone();
            let moves = g.pitch_moves();
            let alone = st.bases[0].is_some() && st.bases[1].is_none() && st.bases[2].is_none();
            let full = st.balls == 3 && st.strikes == 2 && st.outs < 2 && alone;
            let Some(step) = g.step_pitch() else { break };
            if !full { continue; }
            let o = st.outs as usize;
            c.pitches[o] += 1;
            if moves[1] != OnThePitch::Go { continue; }
            c.going[o] += 1;
            let ev = &step.rules_events;
            let k = ev.iter().any(|e| matches!(e, Event::PlateAppearanceEnded { result: PaResult::Strikeout, .. }));
            let walk = ev.iter().any(|e| matches!(e, Event::PlateAppearanceEnded { result: PaResult::Walk | PaResult::HitByPitch, .. }));
            let inplay = step.batted.is_some() && ev.iter().any(|e| matches!(e, Event::PlateAppearanceEnded { .. }));
            if k {
                if ev.iter().any(|e| matches!(e, Event::RunnerAdvanced { cause: AdvanceCause::Steal, .. })) { c.k_sb[o] += 1 } else { c.k_cs[o] += 1 }
            } else if walk { c.bb[o] += 1 } else if inplay { c.inplay[o] += 1 } else { c.foul[o] += 1 }
        }
        let r = g.finish();
        c.runs += (r.runs[0] + r.runs[1]) as u64;
        c.games += 1;
        for (_, s) in &r.steals {
            c.dist += s.dist_at_catch_ft;
            c.pop += s.pop_s;
            c.margin.push(s.t_tag - s.t_touch);
        }
    }
    c
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let n: u64 = a.get(1).map(|x| x.parse().unwrap()).unwrap_or(300);
    let s0: u64 = a.get(2).map(|x| x.parse().unwrap()).unwrap_or(0);
    let ft: Option<f64> = a.get(3).map(|x| x.parse().unwrap());
    SPEED_BITS.store(ft.map(|f| f * 0.3048).unwrap_or(bb_agents::running::LEAGUE_TOP_SPEED_MPS).to_bits(), Ordering::Relaxed);
    const THREADS: u64 = 4;
    let parts: Vec<C> = std::thread::scope(|sc| {
        let hs: Vec<_> = (0..THREADS).map(|i| sc.spawn(move || run(s0 + n * i / THREADS..s0 + n * (i + 1) / THREADS))).collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let mut t = C::default();
    for p in parts {
        for o in 0..2 {
            t.pitches[o] += p.pitches[o]; t.going[o] += p.going[o]; t.k_sb[o] += p.k_sb[o]; t.k_cs[o] += p.k_cs[o];
            t.bb[o] += p.bb[o]; t.inplay[o] += p.inplay[o]; t.foul[o] += p.foul[o];
        }
        t.dist += p.dist; t.pop += p.pop; t.margin.extend(p.margin); t.runs += p.runs; t.games += p.games;
    }
    let pct = |a: u32, b: u32| if b == 0 { 0.0 } else { 100.0 * a as f64 / b as f64 };
    println!("games {} from seed {s0}: runs/game per team {:.2}", t.games, t.runs as f64 / (2 * t.games) as f64);
    for o in 0..2 {
        println!("{o} out: 3-2 pitches with first alone {} | runner goes {:.1}% (MLB {}) | of those: K+SB {} K+CS {} walk {} in play {} foul {}", t.pitches[o], pct(t.going[o], t.pitches[o]), ["25", "28"][o], t.k_sb[o], t.k_cs[o], t.bb[o], t.inplay[o], t.foul[o]);
    }
    let (sb, cs) = (t.k_sb[0] + t.k_sb[1], t.k_cs[0] + t.k_cs[1]);
    let go = t.going[0] + t.going[1];
    println!("strikeout and throw: CS {:.1}% of {} (MLB 39.7% of 156) | per going pitch: K {:.1}% (MLB 24.3%), walk {:.1}% (30.4%), in play {:.1}% (45.3%) [MLB shares of PA-ending pitches]", pct(cs, sb + cs), sb + cs, pct(sb + cs, go - t.foul[0] - t.foul[1]), pct(t.bb[0] + t.bb[1], go - t.foul[0] - t.foul[1]), pct(t.inplay[0] + t.inplay[1], go - t.foul[0] - t.foul[1]));
    let n = t.margin.len().max(1) as f64;
    let mut m = t.margin.clone();
    m.sort_by(|a, b| a.total_cmp(b));
    let q = |f: f64| m.get(((m.len() as f64 - 1.0) * f) as usize).copied().unwrap_or(f64::NAN);
    println!("races {}: runner at the catch {:.1} ft from second (Statcast stealers 54.7), pop {:.3} s (1.908); tag minus touch, s: p10 {:.2} p50 {:.2} p90 {:.2}", m.len(), t.dist / n, t.pop / n, q(0.1), q(0.5), q(0.9));
}
