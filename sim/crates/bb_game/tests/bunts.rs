//! Sacrifice bunts as big leaguers make them (agent-models §3.9, #899): slow balls on the ground,
//! about as many foul as fair, and most of them move the runner up while the batter is out.
use bb_game::game::Game;
use bb_game::running::Action;
use bb_game::tactics::{Batting, Tactic};
use bb_rules::{Event, PitchCall};

#[derive(Default)]
struct Tally {
    speeds: Vec<f64>,
    foul: usize,
    missed: usize,
    moved_up: usize,
    batter_out: usize,
    /// Bunts that went foul for the third strike.
    struck_out: usize,
}

impl Tally {
    /// The man at bat bunts, with a runner on first, until the ball is in play or he is done.
    fn add(&mut self, mut g: Game) {
        let (side, batter) = (g.st.half.batting(), g.st.batter);
        let runner = g.st.bases[0];
        // A computer club gives its own signs.
        g.person_manages(side);
        while g.st.batter == batter && g.st.half.batting() == side {
            if g.order_tactic(side, Tactic::Batting(Batting::Sacrifice))
                .is_err()
            {
                return;
            }
            let Some(action) = g.step_action() else {
                return;
            };
            let Action::Pitch(p) = action else { continue };
            if !p.record.bunt.is_some_and(|b| b.offered()) {
                continue;
            }
            let called = |c| {
                p.rules_events
                    .iter()
                    .any(|e| matches!(e, Event::PitchResult { call, .. } if *call == c))
            };
            let two_strikes = p
                .rules_events
                .iter()
                .any(|e| matches!(e, Event::PitchResult { strikes: 3, .. }));
            if called(PitchCall::FoulBunt) {
                self.foul += 1;
                assert!(
                    !two_strikes || g.st.batter != batter,
                    "a foul bunt with two strikes is a strikeout"
                );
                if two_strikes {
                    self.struck_out += 1;
                    catcher_has_the_putout(&g, side, batter);
                }
                continue;
            }
            if called(PitchCall::MissedBunt) {
                self.missed += 1;
                continue;
            }
            self.speeds.push(p.record.batted.map_or(0.0, |b| b.0));
            let out = |who| {
                p.rules_events
                    .iter()
                    .any(|e| matches!(e, Event::RunnerOut { runner, .. } if Some(*runner) == who))
            };
            self.batter_out += usize::from(out(Some(batter)));
            self.moved_up += usize::from(
                !out(runner) && p.rules_events.iter().any(|e| matches!(e, Event::RunnerAdvanced { runner: r, .. } if Some(*r) == runner)),
            );
            return;
        }
    }
}

/// The batter's last out in the log is the catcher's putout (OBR 9.09(b)(2)), and each side has
/// one putout for each out. These games keep no tracks of the fielders.
fn catcher_has_the_putout(g: &Game, side: usize, batter: u16) {
    let log = g.log_through(u32::MAX);
    let plays = bb_schema::log::read(&log).unwrap().plays;
    let putouts = plays.iter().rev().flat_map(|play| {
        let outs = play
            .events()
            .unwrap()
            .iter()
            .filter_map(|e| e.body_as_runner_out());
        outs.filter(|o| o.runner() == batter)
            .map(|o| o.putout())
            .collect::<Vec<_>>()
    });
    let catcher = ((1 - side as u16) << 8) | 0x82;
    assert_eq!(
        putouts.into_iter().next(),
        Some(catcher),
        "the putout of a foul bunt for strike three"
    );
    for side in &bb_stats::game::game_book(&log).unwrap().sides {
        let outs: u32 = side.pitchers.iter().map(|p| p.lines[0].outs).sum();
        let putouts: u32 = side.fielders.iter().map(|f| f.line.putouts).sum();
        assert_eq!(outs, putouts, "each out has one putout");
    }
}

#[test]
fn a_sacrifice_moves_the_runner_up_and_costs_the_batter() {
    let mut t = Tally::default();
    let mut seed = 0;
    while t.speeds.len() < 60 {
        let parts: Vec<Tally> = std::thread::scope(|s| {
            let men: Vec<_> = (seed..seed + 4)
                .map(|seed| {
                    s.spawn(move || {
                        let mut t = Tally::default();
                        let mut g = Game::new(seed, false);
                        loop {
                            let on = g.st.bases.map(|b| b.is_some());
                            if on == [true, false, false]
                                && g.st.outs < 2
                                && (g.st.balls, g.st.strikes) == (0, 0)
                            {
                                t.add(g.clone());
                            }
                            if g.step_action().is_none() {
                                return t;
                            }
                        }
                    })
                })
                .collect();
            men.into_iter().map(|m| m.join().unwrap()).collect()
        });
        for mut p in parts {
            t.speeds.append(&mut p.speeds);
            t.foul += p.foul;
            t.missed += p.missed;
            t.moved_up += p.moved_up;
            t.batter_out += p.batter_out;
            t.struck_out += p.struck_out;
        }
        seed += 4;
        assert!(seed < 60, "too few bunts in play: {}", t.speeds.len());
    }
    let n = t.speeds.len();
    t.speeds.sort_by(f64::total_cmp);
    let mph = t.speeds[n / 2] / 0.44704;
    let (moved, out) = (t.moved_up as f64 / n as f64, t.batter_out as f64 / n as f64);
    println!(
        "{n} in play, {} foul, {} missed; median {mph:.0} mph; runner up {moved:.2}, batter out {out:.2}",
        t.foul, t.missed
    );
    // Statcast 2025, 294 bunts: 34 mph; 47% in play, 45% foul, 8% missed; the runner moves up in 85%.
    assert!(
        (22.0..46.0).contains(&mph),
        "median exit speed {mph:.0} mph"
    );
    let foul = t.foul as f64 / (n + t.foul + t.missed) as f64;
    assert!((0.25..0.60).contains(&foul), "{:.0}% foul", 100.0 * foul);
    assert!(t.missed * 4 < n + t.foul + t.missed, "{} missed", t.missed);
    assert!(t.struck_out > 0, "no bunt went foul for the third strike");
    assert!(moved > 0.65, "the runner moves up in {:.0}%", 100.0 * moved);
    assert!(
        (0.60..0.97).contains(&out),
        "the batter is out in {:.0}%",
        100.0 * out
    );
}
