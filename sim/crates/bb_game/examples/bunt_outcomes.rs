//! What becomes of bunts in whole games, next to Statcast 2025
//! (docs/calibration/2026-12-27-bunts.md): before each plate appearance in one of the spots below
//! the game is copied, and in the copy the batter bunts until he puts one in play or the plate
//! appearance is over.
//!
//! `cargo run --release -p bb_game --example bunt_outcomes -- [games] [first seed] [1: a line for each ball in play]`

use bb_game::game::Game;
use bb_game::running::Action;
use bb_game::tactics::{Batting, Infield, Tactic};
use bb_rules::{Event, Input, PitchCall};

/// Spot: name, bases, most outs, kind of bunt, and MLB's shares in percent: batter out and
/// everybody moved up, other batter out, a runner out, batter safe with nobody out.
type Spot = (&'static str, [bool; 3], u8, Batting, [f64; 4]);
const SPOTS: [Spot; 5] = [
    (
        "first, 0 out",
        [true, false, false],
        0,
        Batting::Sacrifice,
        [76.0, 7.0, 8.0, 9.0],
    ),
    (
        "second, 0 out",
        [false, true, false],
        0,
        Batting::Sacrifice,
        [66.0, 15.0, 0.0, 19.0],
    ),
    (
        "first and second, 0 out",
        [true, true, false],
        0,
        Batting::Sacrifice,
        [64.0, 11.0, 13.0, 13.0],
    ),
    (
        "first and third, 1 out",
        [true, false, true],
        1,
        Batting::Sacrifice,
        [64.0, 0.0, 0.0, 36.0],
    ),
    (
        "nobody on",
        [false; 3],
        1,
        Batting::BuntForHit,
        [0.0, 63.0, 0.0, 37.0],
    ),
];

#[derive(Default, Clone)]
struct Tally {
    offers: f64,
    foul: f64,
    missed: f64,
    caught: f64,
    fair: f64,
    result: [f64; 4],
    by: [f64; 9],
    pickup: Vec<f64>,
    runner_out_by: f64,
}

fn play(g: &Game, spot: &Spot, t: &mut Tally, trace: bool) {
    let mut g = g.clone();
    let side = g.st.half.batting();
    let batter = g.st.batter;
    // A computer club gives its own signs.
    g.person_manages(side);
    let on: Vec<u16> = g.st.bases.iter().flatten().copied().collect();
    while g.st.batter == batter && g.st.half.batting() == side {
        // With first and second taken everybody looks for the bunt.
        if spot.1 == [true, true, false] {
            let _ = g.order_tactic(1 - side, Tactic::Infield(Infield::Bunt));
        }
        if g.order_tactic(side, Tactic::Batting(spot.3)).is_err() {
            return;
        }
        let p = match g.step_action() {
            None => return,
            Some(Action::ThrowOver(_)) => continue,
            Some(Action::Pitch(p)) => p,
        };
        if !p.record.bunt.is_some_and(|b| b.offered()) {
            continue;
        }
        t.offers += 1.0;
        let has = |c: PitchCall| {
            p.rules_events
                .iter()
                .any(|e| matches!(e, Event::PitchResult { call, .. } if *call == c))
        };
        if has(PitchCall::FoulBunt) {
            t.foul += 1.0;
            continue;
        }
        if has(PitchCall::MissedBunt) {
            t.missed += 1.0;
            continue;
        }
        let out = |id: u16| {
            p.rules_events
                .iter()
                .any(|e| matches!(e, Event::RunnerOut { runner, .. } if *runner == id))
        };
        let (b_out, r_out) = (out(batter), on.iter().any(|&r| out(r)));
        let secured = p.facts.iter().find_map(|f| match *f {
            Input::GloveSecured { t, fielder, x, y } => Some((t, fielder, x, y)),
            _ => None,
        });
        let caught = p.rules_events.iter().any(|e| {
            matches!(
                e,
                Event::RunnerOut {
                    kind: bb_rules::OutKind::FlyOut,
                    ..
                }
            )
        });
        t.caught += f64::from(u8::from(caught));
        t.fair += 1.0;
        // Everybody on base at the pitch is a base farther on, or home.
        let moved = on.iter().all(|&r| {
            p.rules_events
                .iter()
                .any(|e| matches!(e, Event::RunnerAdvanced { runner, .. } if *runner == r))
        });
        let k = match (b_out, r_out) {
            (_, true) => 2,
            (true, false) if moved && !on.is_empty() => 0,
            (true, false) => 1,
            (false, false) => 3,
        };
        t.result[k] += 1.0;
        if let (Some((t_got, by, ..)), Some((t_c, _))) = (secured, p.record.contact_state) {
            t.by[(by & 0x7f) as usize - 1] += 1.0;
            t.pickup.push(t_got - t_c);
        }
        if trace {
            let (ev, la, az) = p.record.batted.unwrap_or_default();
            let (t_got, by, x, y) = secured.unwrap_or_default();
            println!(
                "ball,{},{},{},{:.1},{:.1},{:.1},{},{},{:.2},{:.1},{:.1}",
                spot.0.replace(',', ""),
                p.play,
                k,
                ev / 0.44704,
                la.to_degrees(),
                az.to_degrees(),
                u8::from(caught),
                by & 0x7f,
                t_got - p.record.contact_state.unwrap().0,
                x / 0.3048,
                y / 0.3048,
            );
        }
        return;
    }
}

fn main() {
    let arg = |i: usize, or: u64| {
        std::env::args()
            .nth(i)
            .and_then(|s| s.parse().ok())
            .unwrap_or(or)
    };
    let (games, first, trace) = (arg(1, 40), arg(2, 0), arg(3, 0) == 1);
    let next = std::sync::atomic::AtomicU64::new(first);
    let parts: Vec<Vec<Tally>> = std::thread::scope(|s| {
        let work = || {
            let mut all = vec![Tally::default(); SPOTS.len()];
            loop {
                let seed = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if seed >= first + games {
                    return all;
                }
                let mut g = Game::new(seed, false);
                loop {
                    let bases = g.st.bases.map(|b| b.is_some());
                    if g.st.balls == 0 && g.st.strikes == 0 {
                        for (k, spot) in SPOTS.iter().enumerate() {
                            if bases == spot.1 && g.st.outs <= spot.2 {
                                play(&g, spot, &mut all[k], trace);
                            }
                        }
                    }
                    if g.step_action().is_none() {
                        break;
                    }
                }
            }
        };
        let men: Vec<_> = (0..4).map(|_| s.spawn(work)).collect();
        men.into_iter().map(|m| m.join().unwrap()).collect()
    });
    for (k, spot) in SPOTS.iter().enumerate() {
        let mut t = Tally::default();
        for p in &parts {
            let x = &p[k];
            for (a, b) in [
                (&mut t.offers, x.offers),
                (&mut t.foul, x.foul),
                (&mut t.missed, x.missed),
                (&mut t.caught, x.caught),
                (&mut t.fair, x.fair),
                (&mut t.runner_out_by, x.runner_out_by),
            ] {
                *a += b;
            }
            (0..4).for_each(|i| t.result[i] += x.result[i]);
            (0..9).for_each(|i| t.by[i] += x.by[i]);
            t.pickup.extend(&x.pickup);
        }
        t.pickup.sort_by(f64::total_cmp);
        let pct = |x: f64, of: f64| 100.0 * x / of;
        let q = |q: f64| {
            t.pickup
                .get((q * t.pickup.len() as f64) as usize)
                .copied()
                .unwrap_or(0.0)
        };
        println!(
            "{}: {} offers: in play {:.0}% (MLB 47), foul {:.0}% (45), missed {:.0}% (8); caught {:.0}% of those in play",
            spot.0,
            t.offers,
            pct(t.fair, t.offers),
            pct(t.foul, t.offers),
            pct(t.missed, t.offers),
            pct(t.caught, t.fair)
        );
        println!(
            "   moved up / batter out / runner out / safe: {:?} (MLB {:?})",
            t.result.map(|x| pct(x, t.fair).round()),
            spot.4
        );
        println!(
            "   first to it, P C 1B 2B 3B SS: {:?} (MLB 43 13 13 2 29 1); picked up {:.2} {:.2} {:.2} s",
            [0, 1, 2, 3, 4, 5].map(|i| pct(t.by[i], t.fair).round()),
            q(0.25),
            q(0.5),
            q(0.75)
        );
    }
}
