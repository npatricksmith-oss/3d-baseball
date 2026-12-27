//! How often managers' signs show in league games, counted as in big-league play-by-play
//! (`analysis/retrosheet/manager_signs.py`): swings with the runner on first going, steal tries
//! by score, and walks by bases and outs. The games are those of `manager_styles`, with a style
//! drawn for each club.
//! `cargo run --release -p bb_league --example manager_signs -- [games] [seed] [common | style]`
use bb_game::game::Game;
use bb_game::running::Action;
use bb_game::spec::{GameSpec, TeamSpec};
use bb_game::style::Style;
use bb_league::runner::{all_threads, par_map};
use bb_league::scout::FogConfig;
use bb_league::season::League;
use bb_rules::{Event, PaResult};
use std::collections::BTreeMap;

const CLUBS: usize = 12;

/// Sums by name: (events, chances).
type Counts = BTreeMap<String, [f64; 2]>;

fn count(c: &mut Counts, key: String, hit: bool) {
    let e = c.entry(key).or_default();
    e[0] += f64::from(hit);
    e[1] += 1.0;
}

fn play(seed: u64, spec: &GameSpec) -> Counts {
    let mut g = Game::from_spec(seed, false, spec).expect("legal lineups");
    let mut c = Counts::new();
    while !g.finished() {
        g.managers_call();
        let st = &g.st;
        let on: String = st
            .bases
            .iter()
            .zip("123".chars())
            .map(|(b, n)| if b.is_some() { n } else { '-' })
            .collect();
        let (outs, balls, strikes, batting) = (st.outs, st.balls, st.strikes, st.half.batting());
        let score = st.score();
        let lead = i32::from(score[batting]) - i32::from(score[1 - batting]);
        let innings = ["1-3", "4-6", "7-8", "9+"][match st.inning {
            1..=3 => 0,
            4..=6 => 1,
            7..=8 => 2,
            _ => 3,
        }];
        if st.play == bb_rules::PlayState::Dead {
            use bb_game::{orders::StealSign, tactics::*};
            let field = 1 - batting;
            count(
                &mut c,
                "g hit and run signs".into(),
                g.steal_sign(batting) == StealSign::HitAndRun,
            );
            count(
                &mut c,
                "g hold signs".into(),
                g.steal_sign(batting) == StealSign::Hold,
            );
            count(
                &mut c,
                "g take signs".into(),
                g.tactics(batting).batting == Batting::Take,
            );
            count(
                &mut c,
                "g outfield deep".into(),
                g.tactics(field).field.outfield == Outfield::Deep,
            );
            if (balls, strikes) == (0, 0)
                && !st.bases[0].is_some()
                && (st.bases[1].is_some() || st.bases[2].is_some())
            {
                count(
                    &mut c,
                    format!("g pitched around, {outs} out"),
                    g.tactics(field).pitching == Pitching::Around,
                );
            }
        }
        let going = g
            .pitch_moves()
            .map(|m| m == bb_agents::running::OnThePitch::Go);
        let Some(Action::Pitch(p)) = g.step_action() else {
            continue;
        };
        let over = p.rules_events.iter().find_map(|e| match e {
            Event::PlateAppearanceEnded { result, .. } => Some(*result),
            _ => None,
        });
        if on == "1--" && outs < 2 {
            let full = (balls, strikes) == (3, 2);
            if !full {
                count(&mut c, format!("a going, {balls}-{strikes}"), going[1]);
                count(&mut c, "a going, all but 3-2".into(), going[1]);
            }
            if going[1] {
                count(
                    &mut c,
                    format!(
                        "b swings when going, {}",
                        if full { "3-2" } else { "all but 3-2" }
                    ),
                    p.record.swung,
                );
                if !full {
                    count(
                        &mut c,
                        format!("b swings when going, {balls}-{strikes}"),
                        p.record.swung,
                    );
                }
                if !full {
                    count(
                        &mut c,
                        "c in play when going, all but 3-2".into(),
                        p.record.batted.is_some() && over.is_some(),
                    );
                }
            }
        }
        if matches!(on.as_str(), "1--" | "-2-" | "12-") {
            let tries =
                going[1..3].iter().any(|x| *x) && !p.record.swung && (balls, strikes) != (3, 2);
            let key = format!("d steal tries, {innings}, lead {:+}", lead.clamp(-5, 5));
            let e = c.entry(key).or_default();
            e[0] += f64::from(tries);
            e[1] += f64::from(over.is_some());
        }
        if on == "1--" && innings == "9+" && lead <= -3 {
            let e = c
                .entry("f indifference, 9+, 3 or more behind".into())
                .or_default();
            e[0] += f64::from(going[1] && !p.record.swung && (balls, strikes) != (3, 2));
            e[1] += f64::from(over.is_some());
        }
        if let Some(r) = over {
            count(
                &mut c,
                format!("e walks, {on} {outs} out"),
                r == PaResult::Walk,
            );
        }
    }
    let runs = c
        .entry("h runs, a side in the last column".into())
        .or_default();
    *runs = [g.st.score().iter().map(|&r| f64::from(r)).sum(), 2.0];
    c
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let games: usize = args.first().map_or(40, |a| a.parse().expect("games"));
    let seed: u64 = args.get(1).map_or(1, |a| a.parse().expect("seed"));
    let asked = args.get(2).map(String::as_str);
    let league = League::with_fog(seed, CLUBS as u16, 12, FogConfig::off()).expect("a league");
    let manager = |club: usize| match asked {
        Some("common") => None,
        Some(name) => Some(
            *Style::ALL
                .iter()
                .find(|s| s.name() == name)
                .expect("a style"),
        ),
        None => Some(Style::ALL[club % Style::ALL.len()]),
    };
    let jobs: Vec<usize> = (0..games).collect();
    let played = par_map(&jobs, all_threads(), |&game| {
        let away = game % CLUBS;
        let clubs = [away, (away + 1 + (game / CLUBS) % (CLUBS - 1)) % CLUBS];
        let starters = clubs.map(|c| league.lineups[c].starter(game / CLUBS));
        let spec = GameSpec {
            teams: [0, 1].map(|side: usize| {
                let c = clubs[side];
                TeamSpec {
                    manager: manager(c),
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
        let e = all.entry(key).or_default();
        e[0] += n;
        e[1] += of;
    }
    println!("{games} games; a side's share of a game in the last column");
    for (key, [n, of]) in &all {
        println!(
            "{key:<42}{n:>7} of {of:>7}{:>7.1}%{:>9.3}",
            100.0 * n / of.max(1.0),
            n / (2 * games) as f64
        );
    }
}
