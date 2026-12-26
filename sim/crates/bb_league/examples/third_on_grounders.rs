//! What the runner on third does on a ground ball to an infielder with 0-1 out, in league games,
//! counted as in big-league play-by-play (`analysis/retrosheet/third_on_grounders.py`): by the
//! men on base, the outs and the fielder who first has the ball. The games are those of
//! `manager_signs`.
//! `cargo run --release -p bb_league --example third_on_grounders -- [games] [seed] [list] [every]`
//! With `every`, each batter also comes up in a copy of the game with each set of men on base
//! that has one on third: many more balls, but then the balls in 100 games mean nothing.
//! With `list`, one line for each ball: how far he was from third (m) when the first fielder
//! had it, the most he ever was, and when the throws were released.
use bb_game::game::{Game, PitchStep};
use bb_game::play::base_pos;
use bb_game::running::Action;
use bb_game::spec::{GameSpec, TeamSpec};
use bb_game::style::Style;
use bb_game::tactics::Infield;
use bb_league::runner::{all_threads, par_map};
use bb_league::scout::FogConfig;
use bb_league::season::League;
use bb_rules::{Event, OutKind};
use std::collections::BTreeMap;

const CLUBS: usize = 12;
const ENDS: [&str; 4] = ["scores", "stays", "out at home", "out at third"];
/// A ground ball leaves the bat below this launch angle (Statcast's class), rad.
const GROUND_BALL: f64 = 10.0 * std::f64::consts::PI / 180.0;

struct Ball {
    on: String,
    outs: u8,
    first: u16,
    close_late: bool,
    field: Infield,
    end: usize,
    line: String,
}

/// Plays the next pitch and keeps the ball if it is one of ours. Whether the batter is done.
fn pitch(seed: u64, g: &mut Game, balls: &mut Vec<Ball>) -> bool {
    let bases = g.st.bases;
    let score = g.st.score();
    let close_late = g.st.inning >= 7 && score[0].abs_diff(score[1]) <= 1;
    let inning = g.st.inning;
    let field = g.tactics(1 - g.st.half.batting()).field.infield;
    let Some(Action::Pitch(step)) = g.step_action() else {
        return false;
    };
    let ended = |e: &Event| matches!(e, Event::PlateAppearanceEnded { .. });
    let done = step.rules_events.iter().any(ended);
    if let Some(ball) = ball(seed, inning, close_late, field, bases, &step).filter(|_| done) {
        balls.push(ball);
    }
    done
}

fn ball(
    seed: u64,
    inning: u8,
    close_late: bool,
    field: Infield,
    bases: [Option<u16>; 3],
    step: &PitchStep,
) -> Option<Ball> {
    let (third, (speed, up, side)) = (bases[2]?, step.record.batted?);
    let &(t_first, first) = step.viz.secured.first()?;
    let first = first & 127;
    if step.outs_before > 1 || up > GROUND_BALL || first > 6 {
        return None;
    }
    let end = step
        .rules_events
        .iter()
        .find_map(|e| match *e {
            Event::RunScored { runner } if runner == third => Some(0),
            Event::RunnerOut { runner, base, kind } if runner == third => {
                Some(if base == 4 || kind == OutKind::Force {
                    2
                } else {
                    3
                })
            }
            _ => None,
        })
        .unwrap_or(1);
    let on: String = (0..3)
        .map(|b| {
            if bases[b].is_some() {
                char::from(b'1' + b as u8)
            } else {
                '-'
            }
        })
        .collect();
    let off = |p: bb_math::Vec3| {
        let path = base_pos(4) - base_pos(3);
        (p - base_pos(3)).dot(path) / path.norm()
    };
    let track = step.viz.actors.iter().find(|a| a.0 == third).map(|a| &a.1);
    let at = |t: f64| {
        track
            .and_then(|a| a.iter().find(|s| s.0 >= t))
            .map_or(f64::NAN, |s| off(s.1))
    };
    let far = track.map_or(f64::NAN, |a| {
        a.iter().map(|s| off(s.1)).fold(f64::MIN, f64::max)
    });
    let hit = step.record.contact_state.map_or(0.0, |c| c.0);
    // Each throw's release and the man who had the ball next.
    let throws: Vec<String> = step
        .viz
        .released
        .iter()
        .map(|&(t, who)| {
            let next = step.viz.secured.iter().find(|s| s.0 > t);
            let next = next.map_or("-".into(), |s| format!("{} {:.2}", s.1 & 127, s.0 - hit));
            format!("{:.2} {} to {next}", t - hit, who & 127)
        })
        .collect();
    let home = track
        .and_then(|a| a.iter().find(|s| off(s.1) > 27.0))
        .map_or(f64::NAN, |s| s.0 - hit);
    let line = format!(
        "{seed} play {} inning {inning} {on} {} out {field:?}, {:.0} mph {:.0} up {:.0} side, first {first} at {:.2}: {} | off third at contact {:.1}, +0.5 {:.1}, taken {:.1}, most {far:.1}, home {home:.2} | throws {}",
        step.play,
        step.outs_before,
        speed / 0.44704,
        up.to_degrees(),
        side.to_degrees(),
        t_first - hit,
        ENDS[end],
        at(hit),
        at(hit + 0.5),
        at(t_first),
        throws.join(", ")
    );
    Some(Ball {
        on,
        outs: step.outs_before,
        first,
        close_late,
        field,
        end,
        line,
    })
}

fn play(seed: u64, spec: &GameSpec, every: bool) -> Vec<Ball> {
    let mut g = Game::from_spec(seed, true, spec).expect("legal lineups");
    let mut balls = Vec::new();
    let mut fresh = true;
    while !g.finished() {
        if fresh && every {
            let side = g.st.half.batting();
            let up = g.st.next_up[side];
            // The three men who batted before him are on base.
            let man = |back: usize| g.st.lineup[side][(up + 9 - back) % 9];
            for on in 0..8u8 {
                let mut copy = g.clone();
                copy.st.outs = on >> 2;
                copy.st.bases = [
                    (on & 1 != 0).then(|| man(1)),
                    (on & 2 != 0).then(|| man(2)),
                    Some(man(3)),
                ];
                copy.managers_call();
                while !copy.finished() && !pitch(seed, &mut copy, &mut balls) {
                    copy.managers_call();
                    if copy.st.outs != on >> 2 || copy.st.bases[2].is_none() {
                        break;
                    }
                }
            }
        }
        g.managers_call();
        fresh = pitch(seed, &mut g, &mut balls);
    }
    balls
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let games: usize = args.first().map_or(40, |a| a.parse().expect("games"));
    let seed: u64 = args.get(1).map_or(1, |a| a.parse().expect("seed"));
    let asked = |word: &str| args.iter().skip(2).any(|a| a == word);
    let (list, every) = (asked("list"), asked("every"));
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
        play(seed << 32 | game as u64, &spec, every)
    });
    let mut n: BTreeMap<String, [u32; 4]> = BTreeMap::new();
    for b in played.iter().flatten() {
        if list {
            println!("{}", b.line);
        }
        let when = if b.close_late { "late" } else { "other" };
        for key in [
            format!("{} {} out", b.on, b.outs),
            format!("{} by {}", b.on, b.first),
            format!("{} {when}", b.on),
            format!("{} {} out {:?}", b.on, b.outs, b.field),
            format!("{} {:?}", b.on, b.field),
            format!("{} all", b.on),
        ] {
            n.entry(key).or_default()[b.end] += 1;
        }
    }
    println!("{games} games; balls in 100 games, then the share of each end in percent");
    for (key, ends) in &n {
        let of: u32 = ends.iter().sum();
        let shares: Vec<String> = ENDS
            .iter()
            .zip(ends)
            .map(|(name, &k)| format!("{name} {:4.1}", 100.0 * f64::from(k) / f64::from(of)))
            .collect();
        let rate = 100.0 * f64::from(of) / games as f64;
        println!("{key:<24}{rate:7.1}  {}  ({of})", shares.join("  "));
    }
}
