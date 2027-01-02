//! Diagnostic (what a fielder's speed is worth, #801, 2026-12-26;
//! docs/calibration/2026-12-26-fielders-speed.md): batted balls played again with the same
//! fielders and one skill of some of them changed, everything else and all luck the same.
//!
//! stdin: the rows of `hit_pickup_probe` (the game's own balls, each with its state off the bat),
//! or MLB's balls, `ev,la,spray,stand` (mph, degrees, 0 = centre field, + = right field, L or R),
//! which get the game's typical spin for the launch.
//! `-- <skill> <positions> [positions ...]`: a grade of a league player (`Speed`, `Reaction`, as
//! `Attr` names them) goes ten points down and ten up for the men at each group of positions
//! (such as `456` or `8`; `0` is the batter who runs), every other grade 50.
//! Prints, for each group: the outs its men add per ten grade points in a season (162 games of
//! 25.2 balls in play; the mean of the way up and the way down) for one man, the outs with the
//! men slower and faster, and the balls that changed. Bases empty, none out, four threads.
//! `BB_SEASON_BALLS`: how many such balls a team fields in a season, when they are not all the
//! balls in play (1720 for MLB's ground balls). `BB_CHANGED=1` lists the balls that changed on
//! stderr: group, ball, +1 out or -1, and who first had it and when, slower men and faster.
use bb_game::live::{LiveInput, believed_flight, simulate_live};
use bb_game::play::{FielderAttrs, RunnerIn};
use bb_league::attr::{Attr, value_of};
use bb_league::bootstrap::Person;
use bb_league::develop::scheduled;
use bb_league::game_spec::{fielder, running};
use bb_league::generate::{GenConfig, generate};
use bb_league::names::NameSet;
use bb_league::role::Role;
use bb_league::stream::Seeds;
use bb_math::units::{DEG, MPH};
use bb_math::{Vec3, m};
use bb_physics::ground::Field;
use bb_physics::{BallState, FlightEnv};
use bb_rules::{Event, Input, RulesState, step};
use std::io::BufRead;

/// Balls in play a team sees in the field in a season.
const SEASON_BALLS: f64 = 162.0 * 25.2;

struct Ball {
    id: u32,
    left: bool,
    s: BallState,
}

/// A league player of this role, every grade 50 but `skill`.
fn man(role: Role, skill: Attr, grade: f64) -> Person {
    let (seeds, mut names, cfg) = (Seeds::new(9), NameSet::default(), GenConfig::default());
    let mut p = (1..)
        .map(|id| generate(seeds.stream(), id, 1, &cfg, &mut names))
        .find(|g| g.player.role == role)
        .map(|g| Person {
            attrs: scheduled(role, &g.blueprint, 27),
            player: g.player,
            blueprint: g.blueprint,
        })
        .expect("a player of every role");
    for a in Attr::ALL.into_iter().filter(|a| a.applies(role)) {
        p.attrs
            .set(a, value_of(a, role, if a == skill { grade } else { 50.0 }));
    }
    p
}

/// Whether the fielders put the batter out, and who first had the ball (0: nobody) and when.
fn out(
    b: &Ball,
    fattrs: [FielderAttrs; 9],
    run: (f64, f64),
    env: &FlightEnv,
    field: &Field,
) -> (bool, u16, f64) {
    let mut st = RulesState::default_fixture();
    step(&mut st, &Input::StartGame);
    step(&mut st, &Input::PitchDelivered { t: 0.0 });
    step(&mut st, &Input::BatContact { t: 0.45 });
    let batter = st.batter;
    let (side, bats) = if b.left {
        (-1.0, bb_observe::Hand::Left)
    } else {
        (1.0, bb_observe::Hand::Right)
    };
    let r = simulate_live(
        &LiveInput {
            env,
            field,
            ball: b.s,
            t_contact: 0.45,
            runners: vec![RunnerIn {
                id: batter,
                base: 0,
                speed: run.0,
                tau_s: run.1,
            }],
            fielders: core::array::from_fn(|i| 0x0180 | (i as u16 + 1)),
            fattrs,
            bodies: Default::default(),
            batter_box: Vec3::new(-0.95 * side, 0.30, 0.0),
            bats,
            pitch_x: None,
            bat_yaw: None,
            swing_lead: None,
            seed: 1,
            play: b.id,
            record: false,
            runner_start: Default::default(),
            tag_up: Default::default(),
            advance: Default::default(),
            of_home: None,
            sun: None,
        },
        &mut st,
    );
    let (who, when) = r
        .facts
        .iter()
        .find_map(|f| match *f {
            Input::GloveSecured { t, fielder, .. } => Some((fielder & 0x7F, t - 0.45)),
            _ => None,
        })
        .unwrap_or((0, f64::NAN));
    let out = r
        .events
        .iter()
        .any(|e| matches!(e, Event::RunnerOut { runner, .. } if *runner == batter));
    (out, who, when)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (skill, groups) = args.split_first().expect("a skill and positions");
    let skill = Attr::ALL
        .into_iter()
        .find(|a| a.name() == skill)
        .expect("a grade's name");
    // How many such balls a team sees in a season, when they are not all the balls in play.
    let season = std::env::var("BB_SEASON_BALLS").map_or(SEASON_BALLS, |x| x.parse().unwrap());
    let mut lines = std::io::stdin().lock().lines().map_while(Result::ok);
    let head: Vec<String> = lines
        .next()
        .expect("a header")
        .split(',')
        .map(String::from)
        .collect();
    let col = |n: &str| head.iter().position(|h| h == n);
    let stand = col("stand").expect("a column stand");
    let (env, field) = (FlightEnv::default_env(), Field::default());
    let balls: Vec<Ball> = lines
        .enumerate()
        .filter_map(|(i, l)| {
            let f: Vec<&str> = l.split(',').collect();
            let num = |i: usize| f.get(i).and_then(|x| x.parse::<f64>().ok());
            let s = if let Some(rx) = col("rx") {
                let v =
                    |k: usize| Some(Vec3::new(num(rx + k)?, num(rx + k + 1)?, num(rx + k + 2)?));
                BallState {
                    r: v(0)?,
                    v: v(3)?,
                    w: v(6)?,
                }
            } else {
                let (ev, la, dir) = (num(0)? * MPH, num(1)? * DEG, num(2)? * DEG);
                let v = Vec3::new(
                    m::sin(dir) * m::cos(la),
                    m::cos(dir) * m::cos(la),
                    m::sin(la),
                ) * ev;
                let (seen, back) = believed_flight(&env, v, Some((0.0, v)));
                BallState {
                    r: Vec3::new(0.0, 0.4, 0.8),
                    v,
                    w: back + v.normalized() * seen.unseen_spin,
                }
            };
            Some(Ball {
                id: i as u32,
                left: f[stand] == "L",
                s,
            })
        })
        .collect();
    for group in groups {
        let men: Vec<usize> = group
            .bytes()
            .filter(|c| *c != b'0')
            .map(|c| usize::from(c - b'1'))
            .collect();
        let with = |grade: f64| -> ([FielderAttrs; 9], (f64, f64)) {
            let men = core::array::from_fn(|i| {
                let role = Role::ALL
                    .into_iter()
                    .find(|r| usize::from(r.position()) == i + 1);
                let role = role.expect("a role at every position");
                let (g, own) = if men.contains(&i) {
                    (grade, true)
                } else {
                    (50.0, false)
                };
                let f = fielder(&man(role, skill, g), i);
                // A pitcher's or a teammate's average is the game's own.
                if own { f } else { FielderAttrs::average(i) }
            });
            let runs = if group == "0" { grade } else { 50.0 };
            (men, running(&man(Role::RF, skill, runs).attrs, Role::RF))
        };
        let (low, high) = (with(40.0), with(60.0));
        let next = std::sync::atomic::AtomicUsize::new(0);
        let n = std::thread::scope(|s| {
            let hs: Vec<_> = (0..4)
                .map(|_| {
                    s.spawn(|| {
                        let mut n = [0u32; 4];
                        while let Some(b) =
                            balls.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
                        {
                            let (slow, w0, t0) = out(b, low.0, low.1, &env, &field);
                            let (fast, w1, t1) = out(b, high.0, high.1, &env, &field);
                            if slow != fast && std::env::var_os("BB_CHANGED").is_some() {
                                eprintln!(
                                    "{group},{},{},{w0},{t0:.2},{w1},{t1:.2}",
                                    b.id,
                                    i8::from(fast) - i8::from(slow)
                                );
                            }
                            n[0] += u32::from(slow);
                            n[1] += u32::from(fast);
                            n[2] += u32::from(fast && !slow);
                            n[3] += u32::from(slow && !fast);
                        }
                        n
                    })
                })
                .collect();
            hs.into_iter().fold([0u32; 4], |mut a, h| {
                for (x, y) in a.iter_mut().zip(h.join().unwrap()) {
                    *x += y;
                }
                a
            })
        });
        let each = season / balls.len() as f64 / 2.0 / men.len().max(1) as f64;
        println!(
            "{} {group}: {:+.1} +- {:.1} outs a season for ten grades; outs {} -> {} of {} balls (gained {}, lost {})",
            skill.name(),
            (f64::from(n[2]) - f64::from(n[3])) * each,
            f64::from(n[2] + n[3]).sqrt() * each,
            n[0],
            n[1],
            balls.len(),
            n[2],
            n[3]
        );
    }
}
