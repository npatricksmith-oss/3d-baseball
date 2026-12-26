//! When runners on first go, in league games, counted as in big-league play-by-play
//! (`analysis/retrosheet/steal_timing.py`): by count, by the pitches the runner has seen from
//! first, and by the throws to first so far; with the lead he takes after each throw.
//! The games are those of `manager_signs`.
//! `cargo run --release -p bb_league --example steal_timing -- [games] [seed]`
use bb_agents::running::OnThePitch;
use bb_game::game::Game;
use bb_game::play::base_pos;
use bb_game::running::Action;
use bb_game::spec::{GameSpec, TeamSpec};
use bb_game::style::Style;
use bb_league::runner::{all_threads, par_map};
use bb_league::scout::FogConfig;
use bb_league::season::League;
use bb_rules::{AdvanceCause, Event};
use std::collections::BTreeMap;

const CLUBS: usize = 12;

/// Sums by name: (events or feet, chances).
type Counts = BTreeMap<String, [f64; 2]>;

fn add(c: &mut Counts, key: String, n: f64, of: f64) {
    let e = c.entry(key).or_default();
    e[0] += n;
    e[1] += of;
}

fn play(seed: u64, spec: &GameSpec) -> Counts {
    let mut g = Game::from_spec(seed, true, spec).expect("legal lineups");
    let mut c = Counts::new();
    // Throws over to this batter, and the pitches this runner has seen from first.
    let (mut throws, mut seen, mut runner, mut batter) = (0usize, 0usize, None, None);
    while !g.finished() {
        g.managers_call();
        let st = &g.st;
        if st.bases[0] != runner {
            (runner, seen, throws) = (st.bases[0], 0, 0);
        }
        let up = Some((st.half.batting(), st.next_up[st.half.batting()], st.inning));
        if up != batter {
            (batter, throws) = (up, 0);
        }
        let on: String = st
            .bases
            .iter()
            .zip("123".chars())
            .map(|(b, n)| if b.is_some() { n } else { '-' })
            .collect();
        let outs = st.outs;
        let alone = st.bases[0].is_some() && st.bases[1].is_none() && st.bases[2].is_none();
        let full = (st.balls, st.strikes) == (3, 2);
        let count = format!("{}-{}", st.balls, st.strikes);
        let out = if st.outs == 2 { "2 out" } else { "0-1 out" };
        let moves = g.pitch_moves();
        let going = moves[1] == OnThePitch::Go;
        let after = throws.min(2);
        let step = match g.step_action() {
            Some(Action::Pitch(p)) => p,
            Some(Action::ThrowOver(p)) => {
                if alone {
                    let key = format!("e throws to first, after {after}");
                    add(&mut c, key, 1.0, 0.0);
                    if p.out {
                        add(&mut c, "f picked off first".into(), 1.0, 0.0);
                    }
                }
                throws += 1;
                continue;
            }
            None => continue,
        };
        if on != "1--" && !full && ["-2-", "12-", "1-3"].contains(&on.as_str()) {
            let go = moves[1..3].contains(&OnThePitch::Go);
            add(
                &mut c,
                format!("i going, {on}, {outs} out"),
                f64::from(go),
                1.0,
            );
        }
        for e in &step.rules_events {
            match *e {
                Event::RunnerAdvanced {
                    to,
                    cause: AdvanceCause::Steal,
                    ..
                } => {
                    add(&mut c, format!("f SB{to}"), 1.0, 0.0);
                    add(&mut c, format!("j {on} {outs} out, SB{to}"), 1.0, 0.0);
                }
                Event::RunnerOut { runner: r, .. } if step.batted.is_none() => {
                    let steal = step
                        .viz
                        .contests
                        .iter()
                        .find(|k| k.runner == r && !k.uncaught_third);
                    if let Some(k) = steal {
                        add(&mut c, format!("f CS{}", k.base), 1.0, 0.0);
                        add(&mut c, format!("j {on} {outs} out, CS{}", k.base), 1.0, 0.0);
                    }
                }
                _ => {}
            }
        }
        if !alone {
            continue;
        }
        add(
            &mut c,
            format!("e throws to first, after {after}"),
            0.0,
            1.0,
        );
        let r = runner.expect("a runner on first");
        if let Some((_, p)) = step.viz.standing.iter().find(|x| x.0 == r) {
            let path = base_pos(2) - base_pos(1);
            let feet = (*p - base_pos(1)).dot(path) / path.norm() / 0.3048;
            add(&mut c, format!("g lead in feet, throws {after}"), feet, 1.0);
        }
        if !full {
            let go = f64::from(going);
            for key in [
                format!("a going, {out}, {count}"),
                format!("a going, {out}, all"),
                format!("b going, {out}, seen {}", seen.min(8)),
                format!("c going, {out}, throws {after}"),
            ] {
                add(&mut c, key, go, 1.0);
            }
            let safe = step.rules_events.iter().any(|e| {
                matches!(*e, Event::RunnerAdvanced { runner, cause: AdvanceCause::Steal, .. } if runner == r)
            });
            let caught = step.batted.is_none()
                && step
                    .rules_events
                    .iter()
                    .any(|e| matches!(*e, Event::RunnerOut { runner, .. } if runner == r));
            if going && (safe || caught) {
                add(
                    &mut c,
                    format!("d safe, throws {after}"),
                    f64::from(safe),
                    1.0,
                );
                add(&mut c, "d safe, all".into(), f64::from(safe), 1.0);
            }
        }
        seen += 1;
    }
    let runs: u32 = g.st.score().iter().map(|&r| u32::from(r)).sum();
    add(&mut c, "h runs".into(), f64::from(runs), 0.0);
    c
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let games: usize = args.first().map_or(40, |a| a.parse().expect("games"));
    let seed: u64 = args.get(1).map_or(1, |a| a.parse().expect("seed"));
    let league = League::with_fog(seed, CLUBS as u16, 12, FogConfig::off()).expect("a league");
    let jobs: Vec<usize> = (0..games).collect();
    let played = par_map(&jobs, all_threads(), |&game| {
        let away = game % CLUBS;
        let clubs = [away, (away + 1 + (game / CLUBS) % (CLUBS - 1)) % CLUBS];
        let starters = clubs.map(|c| league.lineups[c].starter(game / CLUBS));
        let spec = GameSpec {
            teams: [0, 1].map(|side: usize| {
                let c = clubs[side];
                TeamSpec {
                    manager: Some(Style::ALL[c % Style::ALL.len()]),
                    ..league.lineups[c].team_spec_full(
                        &league.teams[c].name(),
                        &league.people,
                        starters[side],
                        league.people[&starters[1 - side]].player.throws,
                        &league.active[c],
                        &|_| Default::default(),
                    )
                }
            }),
            game_id: 0,
        };
        play(seed << 32 | game as u64, &spec)
    });
    let mut all = Counts::new();
    for (key, [n, of]) in played.into_iter().flatten() {
        add(&mut all, key, n, of);
    }
    println!("{games} games; a side's share of a game in the last column");
    for (key, [n, of]) in &all {
        let share = n / of.max(1.0);
        let share = if key.starts_with('g') {
            format!("{share:>7.2} ")
        } else {
            format!("{:>7.1}%", 100.0 * share)
        };
        println!(
            "{key:<34}{n:>9.0} of {of:>7}{share}{:>9.3}",
            n / (2 * games) as f64
        );
    }
}
