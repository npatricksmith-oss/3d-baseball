//! Do clubs win as much as their strength on paper says (#966)? Games between clubs of one new
//! league, rested and without a park, and games between two equal clubs of which one has better
//! men at one task only: at the plate, in the field, starting or in the bullpen.
//!
//! `cargo run --release -p bb_league --example paper_strength -- <league seed> <games> <out.csv> [arm ...]`
//!
//! Strength on paper is the exact `Value` of the men who play, in runs a game. Each row: the
//! arm, both sides' clubs, both sides' strength (bat, glove, starter, bullpen) and runs. The
//! better side is A; it is at home in every second game. `analysis/league/paper_strength.py`
//! reads the rows.
use bb_game::spec::{GameSpec, PlayerSpec, TeamSpec, simulate_spec};
use bb_league::bootstrap::Person;
use bb_league::game_spec::player_spec;
use bb_league::role::Role;
use bb_league::runner::{all_threads, par_map};
use bb_league::season::League;
use bb_league::value::ValueModel;
use std::io::Write;

const ARMS: [&str; 7] = [
    "strong-weak",
    "strong-middle",
    "middle-weak",
    "bat",
    "glove",
    "starter",
    "bullpen",
];
/// Games in a season, and the outs a game of a starter and of a bullpen in a full season of
/// this league (seed 2026).
const SEASON: f64 = 162.0;
const STARTER: f64 = 16.4;
const PEN: f64 = 10.6;

/// Runs that a pitcher saves with each out: `Value` counts a man-season of his role. About
/// half of a bullpen's outs come from men whose role is starter.
fn an_out(p: &Person, m: &ValueModel) -> f64 {
    let outs = if p.player.role == Role::RP {
        190.0
    } else {
        540.0
    };
    p.value(m) / outs
}

/// Runs a season on the field at the plate, and with legs and glove, of a hitter.
fn hitter(p: &Person, m: &ValueModel) -> (f64, f64) {
    let role = p.player.role;
    let bat = m.batting(&p.attrs.grades(role));
    let all = (p.value(m) - m.role_adjust[role.index()]) / m.hitter_scale;
    (bat, all - bat)
}

struct Side {
    club: usize,
    spec: TeamSpec,
    paper: [f64; 4],
}

fn side(l: &League, m: &ValueModel, club: usize, n: usize, against: usize) -> Side {
    let line = &l.lineups[club];
    let starter = line.starter(n);
    let facing = l.people[&l.lineups[against].starter(n)].player.throws;
    let spec = TeamSpec {
        manager: l.managers.get(club).copied(),
        ..line.team_spec_full(
            &l.teams[club].name(),
            &l.people,
            starter,
            facing,
            &l.active[club],
            &|_| Default::default(),
        )
    };
    let paper = paper(l, m, &spec);
    Side { club, spec, paper }
}

/// The strength of the men in a side as it takes the field.
fn paper(l: &League, m: &ValueModel, t: &TeamSpec) -> [f64; 4] {
    let of = |s: &PlayerSpec| &l.people[&s.who.player_id];
    let nine = t.fielders[1..].iter();
    let bat: f64 = nine.clone().chain(&t.dh).map(|s| hitter(of(s), m).0).sum();
    let glove: f64 = nine.map(|s| hitter(of(s), m).1).sum();
    let pen: f64 = t.bullpen.iter().map(|(s, _)| an_out(of(s), m)).sum();
    [
        bat / SEASON,
        glove / SEASON,
        an_out(of(&t.fielders[0]), m) * STARTER,
        pen / t.bullpen.len().max(1) as f64 * PEN,
    ]
}

/// The men of `pool`, best first.
fn ranked(mut pool: Vec<&Person>, by: impl Fn(&Person) -> f64) -> Vec<&Person> {
    pool.sort_by(|a, b| by(b).total_cmp(&by(a)));
    pool
}

/// Man `n` of the best (or worst) `few` of a ranked pool.
fn pick<'a>(pool: &[&'a Person], best: bool, few: usize, n: usize) -> &'a Person {
    let k = n % few;
    pool[if best { k } else { pool.len() - 1 - k }]
}

/// Another pitcher under this man's name, so that nobody is twice in a side.
fn stand_in(man: &mut PlayerSpec, p: &Person) {
    let new = player_spec(p, 1, 0, man.who.number);
    let throws = new.who.throws;
    *man = PlayerSpec {
        who: man.who.clone(),
        ..new
    };
    man.who.throws = throws;
}

/// The club's side with one task done by the best or the worst regulars of the league.
fn swap(l: &League, m: &ValueModel, s: &mut Side, arm: &str, best: bool, n: usize) {
    let regular =
        |i: usize| -> Vec<&Person> { l.lineups.iter().map(|x| &l.people[&x.field[i]]).collect() };
    match arm {
        "bat" => {
            let mut sum = 0.0;
            for i in 0..9 {
                let pool: Vec<&Person> = match i {
                    8 => l.lineups.iter().map(|x| &l.people[&x.dh]).collect(),
                    _ => regular(i),
                };
                let p = pick(&ranked(pool, |p| hitter(p, m).0), best, 5, n + i);
                sum += hitter(p, m).0;
                let man = match i {
                    8 => s.spec.dh.as_mut().expect("a designated hitter"),
                    _ => &mut s.spec.fielders[i + 1],
                };
                let new = player_spec(p, man.who.position, 0, 0);
                man.batter = new.batter;
                man.perception = new.perception;
                man.discipline = new.discipline;
                man.who.bats = new.who.bats;
            }
            s.paper[0] = sum / SEASON;
        }
        "glove" => {
            let mut sum = 0.0;
            for i in 0..8 {
                let p = pick(&ranked(regular(i), |p| hitter(p, m).1), best, 5, n + i);
                sum += hitter(p, m).1;
                let man = &mut s.spec.fielders[i + 1];
                let new = player_spec(p, man.who.position, 0, 0);
                man.fielder = new.fielder;
                man.who.throws = new.who.throws;
                // His paper has his legs in it, so he runs with them too.
                (man.run_speed, man.run_tau) = (new.run_speed, new.run_tau);
                man.jump_read_s = new.jump_read_s;
            }
            s.paper[1] = sum / SEASON;
        }
        "starter" => {
            let pool = l.lineups.iter().flat_map(|x| &x.rotation);
            let pool = ranked(pool.map(|id| &l.people[id]).collect(), |p| p.value(m));
            let p = pick(&pool, best, 20, n);
            stand_in(&mut s.spec.fielders[0], p);
            s.paper[2] = an_out(p, m) * STARTER;
        }
        "bullpen" => {
            let pool = l.active.iter().flatten().map(|id| &l.people[id]);
            let pool = pool.filter(|p| p.player.role == Role::RP).collect();
            let pool = ranked(pool, |p| p.value(m));
            let (mut sum, mut men) = (0.0, 0);
            for (man, _) in &mut s.spec.bullpen {
                let now = &l.people[&man.who.player_id];
                if now.player.role != Role::RP {
                    sum += an_out(now, m);
                    continue;
                }
                let p = pick(&pool, best, 40, 8 * n + men);
                stand_in(man, p);
                sum += an_out(p, m);
                men += 1;
            }
            s.paper[3] = sum / s.spec.bullpen.len().max(1) as f64 * PEN;
        }
        _ => unreachable!("{arm} is an arm between clubs"),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let seed: u64 = args[0].parse().expect("a league seed");
    let games: usize = args[1].parse().expect("games");
    let asked = |arm: &&str| args.len() <= 3 || args[3..].iter().any(|a| a == arm);
    let arms: Vec<&str> = ARMS.into_iter().filter(|arm| asked(arm)).collect();
    let mut out = std::fs::File::create(&args[2]).expect("the output file");
    let l = League::new(seed, 30, 162).expect("a league");
    let m = ValueModel::first();
    // The clubs' order by the mean strength of their five starters' days.
    let strength = |c: usize| -> f64 {
        (0..5)
            .map(|n| side(&l, &m, c, n, (c + 1) % 30).paper.iter().sum::<f64>())
            .sum::<f64>()
            / 5.0
    };
    let mut clubs: Vec<(f64, usize)> = (0..30).map(|c| (strength(c), c)).collect();
    clubs.sort_by(|a, b| b.0.total_cmp(&a.0));
    eprintln!("strength on paper: {clubs:.2?}");
    writeln!(
        out,
        "arm,n,club_a,club_b,bat_a,glove_a,sp_a,rp_a,bat_b,glove_b,sp_b,rp_b,runs_a,runs_b,home_a"
    )
    .unwrap();
    let jobs: Vec<usize> = (0..games).collect();
    for chunk in jobs.chunks(28) {
        let rows = par_map(chunk, all_threads(), |&i| {
            let (arm, n) = (arms[i % arms.len()], i / arms.len());
            // Three clubs of each kind, every pair, each pair with every starter.
            let at = |first: usize, k: usize| clubs[first + k % 3].1;
            let (ka, kb, day) = (n / 2, n / 6, n / 18);
            let pair = match arm {
                "strong-weak" => Some((at(0, ka), at(27, kb))),
                "strong-middle" => Some((at(0, ka), at(13, kb))),
                "middle-weak" => Some((at(13, ka), at(27, kb))),
                _ => None,
            };
            let (a, b) = match pair {
                Some((a, b)) => (side(&l, &m, a, day, b), side(&l, &m, b, day, a)),
                None => {
                    let c = (n / 2) % 30;
                    let mut both = [true, false].map(|best| {
                        let mut s = side(&l, &m, c, n / 60, c);
                        swap(&l, &m, &mut s, arm, best, n / 2);
                        s
                    });
                    // Two clubs of the same men: the second's get other ids.
                    let t = &mut both[1].spec;
                    let men = t.fielders.iter_mut().chain(&mut t.dh).chain(&mut t.bench);
                    for p in men.chain(t.bullpen.iter_mut().map(|x| &mut x.0)) {
                        p.who.player_id += 10_000_000;
                    }
                    let [a, b] = both;
                    (a, b)
                }
            };
            let home_a = n % 2 == 1;
            let row = |s: &Side| s.paper.map(|x| format!("{x:.4}")).join(",");
            let (ra, rb, ca, cb) = (row(&a), row(&b), a.club, b.club);
            let teams = if home_a {
                [b.spec, a.spec]
            } else {
                [a.spec, b.spec]
            };
            let r = simulate_spec(seed << 32 | i as u64, &GameSpec { teams, game_id: 0 });
            let r = r.expect("legal lineups").runs;
            let (x, y) = if home_a { (r[1], r[0]) } else { (r[0], r[1]) };
            format!("{arm},{n},{ca},{cb},{ra},{rb},{x},{y},{}", u8::from(home_a))
        });
        for row in rows {
            writeln!(out, "{row}").unwrap();
        }
        out.flush().unwrap();
    }
}
