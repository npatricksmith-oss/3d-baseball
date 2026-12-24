//! What each of a manager's instructions does (`bb_game::tactics`): the same games, stopped at
//! the same moments, go on with the instruction and without it.
//!
//! `cargo run --release -p bb_game --example tactics_probe -- [games] [first seed] [part of a row's name]`
//! Note: docs/calibration/2026-12-24-manager-tactics.md.

use bb_game::game::Game;
use bb_game::orders::StealSign;
use bb_game::running::Action;
use bb_game::tactics::*;
use bb_observe::Hand;
use bb_rules::subs::Sub;
use bb_rules::{Event, PaResult};
use bb_stats::scorer::Outcome;
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Clone, Copy)]
enum Order {
    None,
    Give(Tactic),
    HitAndRun,
    Throw,
    /// A new pitcher: ready, or straight from his seat (`bb_game::bullpen`).
    Reliever {
        cold: bool,
    },
}

#[derive(Default, Clone, Copy)]
struct Tally {
    pa: f64,
    pitches: f64,
    zone: f64,
    walks: f64,
    strikeouts: f64,
    in_play: f64,
    hits: f64,
    extra: f64,
    grounders: f64,
    grounder_hits: f64,
    /// Ground balls on which the lead runner scored.
    grounder_runs: f64,
    double_plays: f64,
    runs: f64,
    outs_on_bases: f64,
}

impl Tally {
    fn add(&mut self, o: &Tally) {
        let a = [
            (&mut self.pa, o.pa),
            (&mut self.pitches, o.pitches),
            (&mut self.zone, o.zone),
            (&mut self.walks, o.walks),
            (&mut self.strikeouts, o.strikeouts),
            (&mut self.in_play, o.in_play),
            (&mut self.hits, o.hits),
            (&mut self.extra, o.extra),
            (&mut self.grounders, o.grounders),
            (&mut self.grounder_hits, o.grounder_hits),
            (&mut self.grounder_runs, o.grounder_runs),
            (&mut self.double_plays, o.double_plays),
            (&mut self.runs, o.runs),
            (&mut self.outs_on_bases, o.outs_on_bases),
        ];
        for (x, y) in a {
            *x += y;
        }
    }
}

/// Play the plate appearance, or with `one` only the next pitch, with `order`.
fn follow(g: &Game, order: Order, one: bool) -> Tally {
    let mut g = g.clone();
    let mut t = Tally::default();
    let batting = g.st.half.batting();
    let give = |g: &mut Game, first: bool| match order {
        Order::Give(x) if first => {
            let side = if matches!(x, Tactic::Batting(_) | Tactic::Running(_)) {
                batting
            } else {
                1 - batting
            };
            g.order_tactic(side, x).unwrap();
        }
        Order::HitAndRun if g.cannot_steal(batting).is_none() => {
            g.order_sign(batting, StealSign::HitAndRun).unwrap()
        }
        Order::Throw if first => {
            let _ = g.order_throw(1 - batting, Some(1));
        }
        Order::Reliever { cold } if first => {
            let side = 1 - batting;
            let player = g.pen_view(side)[0].id;
            if cold {
                g.order_pitcher(side, player).unwrap();
            } else {
                g.substitute(side, &[Sub::PitchingChange { player }])
                    .unwrap();
            }
        }
        _ => {}
    };
    let mut first = true;
    loop {
        give(&mut g, first);
        first = false;
        let events = match g.step_action() {
            None => break,
            Some(Action::ThrowOver(p)) => {
                t.outs_on_bases += f64::from(p.out);
                if g.st.half.batting() != batting {
                    break;
                }
                continue;
            }
            Some(Action::Pitch(p)) => {
                t.pitches += 1.0;
                t.zone += f64::from(p.record.in_zone);
                let over = p
                    .rules_events
                    .iter()
                    .any(|e| matches!(e, Event::PlateAppearanceEnded { .. }));
                if over {
                    t.pa += 1.0;
                }
                let outs = p
                    .rules_events
                    .iter()
                    .filter(|e| matches!(e, Event::RunnerOut { .. }))
                    .count();
                let runs = p
                    .rules_events
                    .iter()
                    .filter(|e| matches!(e, Event::RunScored { .. }))
                    .count();
                t.runs += runs as f64;
                if let (true, Some((_, la, _))) = (over, p.record.batted) {
                    t.in_play += 1.0;
                    let ground = la.to_degrees() < 10.0;
                    let hit = p.scorer_ruling.map_or(0, |r| match r.outcome {
                        Outcome::Hit(b) => b,
                        _ => 0,
                    });
                    t.hits += f64::from(hit > 0);
                    t.extra += f64::from(hit == 2 || hit == 3);
                    if ground {
                        t.grounders += 1.0;
                        t.grounder_hits += f64::from(hit > 0);
                        t.grounder_runs += f64::from(runs > 0);
                        t.double_plays += f64::from(outs > 1);
                    }
                    t.outs_on_bases += f64::from(hit > 0 && outs > 0);
                }
                for e in &p.rules_events {
                    if let Event::PlateAppearanceEnded { result, .. } = e {
                        t.walks += f64::from(matches!(result, PaResult::Walk));
                        t.strikeouts += f64::from(matches!(result, PaResult::Strikeout));
                    }
                }
                over
            }
        };
        if one || events || g.st.half.batting() != batting {
            break;
        }
    }
    t
}

type When = fn(&Game) -> bool;

/// The same moment with nobody on base, to tell which situations are always there.
fn bare(g: &Game) -> Game {
    let mut g = g.clone();
    g.st.bases = [None; 3];
    g
}

fn on(g: &Game, b: usize) -> bool {
    g.st.bases[b - 1].is_some()
}

fn lefty(g: &Game) -> bool {
    g.batter_side() == Hand::Left
}

fn main() {
    let args: Vec<u64> = std::env::args()
        .skip(1)
        .filter_map(|a| a.parse().ok())
        .collect();
    let (games, first) = (
        args.first().copied().unwrap_or(60),
        args.get(1).copied().unwrap_or(0),
    );
    let any: When = |_| true;
    let second: When = |g| on(g, 2);
    let third: When = |g| on(g, 3) && !on(g, 1) && g.st.outs < 2;
    let left: When = |g| lefty(g) && !on(g, 1);
    let right: When = |g| !lefty(g) && !on(g, 1);
    let runner: When = |g| on(g, 1) || on(g, 2);
    let first_only: When = |g| on(g, 1) && !on(g, 2) && !on(g, 3) && g.st.outs < 2;
    let change: When = |g| {
        let side = 1 - g.st.half.batting();
        g.st.inning >= 5
            && g.pitcher_must_stay(side).is_none()
            && !g.pen_view(side).is_empty()
            && bb_rules::subs::ready(&g.st).is_ok()
    };
    use Order::*;
    let infield = |i| Give(Tactic::Infield(i));
    let outfield = |o| Give(Tactic::Outfield(o));
    // The rows that keep the pitch the same: only balls in play are followed.
    let mut table: Vec<(&str, When, Order, bool)> = vec![
        ("any: none", any, None, false),
        (
            "any: attack",
            any,
            Give(Tactic::Pitching(Pitching::Attack)),
            false,
        ),
        (
            "any: pitch around",
            any,
            Give(Tactic::Pitching(Pitching::Around)),
            false,
        ),
        (
            "any: patient",
            any,
            Give(Tactic::Batting(Batting::Patient)),
            false,
        ),
        (
            "any: protect",
            any,
            Give(Tactic::Batting(Batting::Protect)),
            false,
        ),
        ("first, <2 out: none", first_only, None, false),
        ("first, <2 out: hit-and-run", first_only, HitAndRun, false),
        ("first, <2 out: throw over", first_only, Throw, false),
        (
            "new pitcher: ready",
            change,
            Reliever { cold: false },
            false,
        ),
        ("new pitcher: cold", change, Reliever { cold: true }, false),
        ("any: none", any, None, true),
        ("any: guard the lines", any, infield(Infield::Lines), true),
        ("any: outfield deep", any, outfield(Outfield::Deep), true),
        ("runner on 2nd: none", second, None, true),
        (
            "runner on 2nd: outfield shallow",
            second,
            outfield(Outfield::Shallow),
            true,
        ),
        ("3rd, <2 out: none", third, None, true),
        ("3rd, <2 out: infield in", third, infield(Infield::In), true),
        (
            "3rd, <2 out: corners in",
            third,
            infield(Infield::Corners),
            true,
        ),
        ("left bat, 1st open: none", left, None, true),
        (
            "left bat, 1st open: shift",
            left,
            infield(Infield::Shift),
            true,
        ),
        ("right bat, 1st open: none", right, None, true),
        (
            "right bat, 1st open: shift",
            right,
            infield(Infield::Shift),
            true,
        ),
        ("runner on: none", runner, None, true),
        (
            "runner on: careful",
            runner,
            Give(Tactic::Running(Running::Careful)),
            true,
        ),
        (
            "runner on: bold",
            runner,
            Give(Tactic::Running(Running::Bold)),
            true,
        ),
    ];
    let only = std::env::args().nth(3).unwrap_or_default();
    table.retain(|(name, ..)| name.contains(&only));
    let next = AtomicU64::new(first);
    let rows = std::thread::scope(|s| {
        let work = || {
            let mut rows = vec![(0u32, Tally::default()); table.len()];
            loop {
                let seed = next.fetch_add(1, Ordering::Relaxed);
                if seed >= first + games {
                    return rows;
                }
                let mut g = Game::new(seed, false);
                let mut appearances = 0u32;
                while !g.finished() {
                    let new = g.st.balls == 0 && g.st.strikes == 0;
                    appearances += u32::from(new);
                    let before = g.clone();
                    let Some(action) = g.step_action() else { break };
                    let in_play = matches!(&action, Action::Pitch(p) if p.record.batted.is_some());
                    for (row, (_, when, order, one)) in rows.iter_mut().zip(&table) {
                        // Whole plate appearances cost more. One in six is enough, unless it is rare.
                        let pick = new && (appearances.is_multiple_of(6) || !when(&bare(&before)));
                        if (if *one { in_play } else { pick }) && when(&before) {
                            row.0 += 1;
                            row.1.add(&follow(&before, *order, *one));
                        }
                    }
                }
            }
        };
        let threads: Vec<_> = (0..std::thread::available_parallelism().map_or(1, |n| n.get()))
            .map(|_| s.spawn(work))
            .collect();
        let mut all = vec![(0u32, Tally::default()); table.len()];
        for t in threads {
            for (a, b) in all.iter_mut().zip(t.join().unwrap()) {
                a.0 += b.0;
                a.1.add(&b.1);
            }
        }
        all
    });
    println!("* The same batted balls. The other rows are whole plate appearances.");
    println!(
        "{:32} {:>6} {:>5} {:>5} {:>5} {:>5} {:>6} {:>6} {:>6} {:>6} {:>6} {:>6} {:>7} {:>7}",
        "situation: order",
        "n",
        "P/PA",
        "zone",
        "BB%",
        "K%",
        "BIP H",
        "2B+3B",
        "GB n",
        "GB H",
        "GB run",
        "GB DP",
        "bases O",
        "runs"
    );
    for ((name, .., one), (n, t)) in table.iter().zip(rows) {
        let pc = |a: f64, b: f64| 100.0 * a / b.max(1.0);
        println!(
            "{:32} {n:6} {:5.2} {:5.1} {:5.1} {:5.1} {:6.1} {:6.1} {:6.0} {:6.1} {:6.1} {:6.1} {:7.2} {:7.1}",
            format!("{name}{}", if *one { " *" } else { "" }),
            t.pitches / t.pa.max(1.0),
            pc(t.zone, t.pitches),
            pc(t.walks, t.pa),
            pc(t.strikeouts, t.pa),
            pc(t.hits, t.in_play),
            pc(t.extra, t.in_play),
            t.grounders,
            pc(t.grounder_hits, t.grounders),
            pc(t.grounder_runs, t.grounders),
            pc(t.double_plays, t.grounders),
            pc(t.outs_on_bases, f64::from(n)),
            pc(t.runs, f64::from(n)),
        );
    }
}
