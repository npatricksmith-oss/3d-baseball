//! Diagnostic (balls through the outfield, #136, 2026-12-25): MLB's own batted balls played by the
//! game's fielders. stdin: one line a ball, `id,ev_mph,la_deg,dir_deg,stand` (dir: 0 = centre
//! field, + = right field; Savant's fielded direction), or with nine more columns, the ball's
//! position, velocity and spin off the bat (SI) from `hit_pickup_probe`, to replay the game's own; out: `id,bases,out,pick_s,pick_x,pick_y,who,wall_s,dead,land_s,land_m,r1_end,r1_out`
//! (bases the batter ended on, 0 with out = 1 when he was put out; the same for a runner from
//! first; then the bases of the outs in order, and when the first baseman touched first with the
//! ball, s). `-- [1 = a runner on first, 0 = bases empty] [outs]` [runners' speed spread, m/s] [first ball's
//! play number] (default 0 0 0 0). Average fielders and runners (with a spread, each ball's two
//! runners draw their top speeds about the average), the game's typical spin for the launch, no pitch or swing seen. Four threads.
use bb_game::game::runner_speed_mps;
use bb_game::live::{LiveInput, believed_flight, simulate_live};
use bb_game::play::{FielderAttrs, RunnerIn};
use bb_math::units::{DEG, MPH};
use bb_math::{Vec3, m};
use bb_physics::ground::{Field, batted_path};
use bb_physics::{BallState, FlightEnv};
use bb_rules::{Event, Input, RulesState, Touch, step};
use std::io::BufRead;

fn main() {
    let arg = |i: usize| {
        std::env::args()
            .nth(i)
            .and_then(|x| x.parse::<u8>().ok())
            .unwrap_or(0)
    };
    let (on_first, outs) = (arg(1) == 1, arg(2));
    let num = |i: usize| {
        std::env::args()
            .nth(i)
            .and_then(|x| x.parse::<f64>().ok())
            .unwrap_or(0.0)
    };
    let (spread, plays) = (num(3), num(4) as u32);
    let balls: Vec<(u32, f64, f64, f64, bool, Vec<f64>)> = std::io::stdin()
        .lock()
        .lines()
        .map_while(Result::ok)
        .filter_map(|l| {
            let f: Vec<&str> = l.split(',').collect();
            Some((
                f.first()?.parse().ok()?,
                f.get(1)?.parse().ok()?,
                f.get(2)?.parse().ok()?,
                f.get(3)?.parse().ok()?,
                *f.get(4)? == "L",
                f[5..].iter().filter_map(|x| x.parse().ok()).collect(),
            ))
        })
        .collect();
    let env = FlightEnv::default_env();
    let field = Field::default();
    let rows: Vec<String> = std::thread::scope(|s| {
        let (balls, env, field) = (&balls, &env, &field);
        let hs: Vec<_> = (0..4usize)
            .map(|k| {
                s.spawn(move || {
                    let fattrs: [FielderAttrs; 9] = core::array::from_fn(FielderAttrs::average);
                    let fielders: [u16; 9] = core::array::from_fn(|i| 0x0180 | (i as u16 + 1));
                    let mut out = Vec::new();
                    for &(id, ev, la, dir, left, ref full) in balls.iter().skip(k).step_by(4) {
                        let (l, a) = (la * DEG, dir * DEG);
                        let v = Vec3::new(m::sin(a) * m::cos(l), m::cos(a) * m::cos(l), m::sin(l)) * (ev * MPH);
                        // The rest of the typical spin (its drag only) is put along the flight, where it
                        // bends nothing.
                        let (seen, back) = believed_flight(env, v, Some((0.0, v)));
                        let w = back + v.normalized() * seen.unseen_spin;
                        let ball = match full[..] {
                            [a, b, c, d, e, f, g, h, i] => BallState { r: Vec3::new(a, b, c), v: Vec3::new(d, e, f), w: Vec3::new(g, h, i) },
                            _ => BallState { r: Vec3::new(0.0, 0.4, 0.8), v, w },
                        };
                        let mut st = RulesState::default_fixture();
                        step(&mut st, &Input::StartGame);
                        st.outs = outs;
                        let r1: u16 = 5;
                        // Two normal draws from the ball's number (golden-ratio steps through the
                        // unit square, Box-Muller).
                        let (u, w2) = ((id as f64 * 0.754_877_666_246_69).fract().max(1e-9), (id as f64 * 0.569_840_290_998_05).fract());
                        let rad = m::sqrt(-2.0 * u.ln()) * spread;
                        let draws = (rad * m::cos(core::f64::consts::TAU * w2), rad * m::sin(core::f64::consts::TAU * w2));
                        let top = |id: u16, z: f64| runner_speed_mps(id) + z;
                        if on_first {
                            st.bases[0] = Some(r1);
                        }
                        step(&mut st, &Input::PitchDelivered { t: 0.0 });
                        step(&mut st, &Input::BatContact { t: 0.45 });
                        let batter = st.batter;
                        let mut runners = vec![RunnerIn { id: batter, base: 0, speed: top(batter, draws.0), tau_s: bb_agents::running::LEAGUE_TAU_S }];
                        if on_first {
                            runners.push(RunnerIn { id: r1, base: 1, speed: top(r1, draws.1), tau_s: bb_agents::running::LEAGUE_TAU_S });
                        }
                        let side = if left { -1.0 } else { 1.0 };
                        let r = simulate_live(
                            &LiveInput {
                                env,
                                field,
                                ball,
                                t_contact: 0.45,
                                runners,
                                fielders,
                                fattrs,
                                bodies: Default::default(),
                                batter_box: Vec3::new(-0.95 * side, 0.30, 0.0),
                                bats: if left { bb_observe::Hand::Left } else { bb_observe::Hand::Right },
                                pitch_x: None,
                                bat_yaw: None,
                                swing_lead: None,
                                seed: 1,
                                play: plays + id,
                                record: false,
                                runner_start: Default::default(),
                                tag_up: Default::default(),
                                advance: Default::default(),
                                of_home: None,
                                sun: None,
                            },
                            &mut st,
                        );
                        let ended = |who: u16| {
                            let (mut base, mut is_out) = (0i32, 0);
                            for e in &r.events {
                                match *e {
                                    Event::RunnerAdvanced { runner, to, .. } if runner == who => base = base.max(to as i32),
                                    Event::RunScored { runner } if runner == who => base = 4,
                                    Event::RunnerOut { runner, .. } if runner == who => is_out = 1,
                                    _ => {}
                                }
                            }
                            (base, is_out)
                        };
                        let ((base, is_out), (r1_end, r1_out)) = (ended(batter), ended(r1));
                        let nan = f64::NAN;
                        let (ts, who, x, y) = r.facts.iter().find_map(|f| match *f { Input::GloveSecured { t, fielder, x, y } => Some((t - 0.45, fielder & 0x7F, x, y)), _ => None }).unwrap_or((nan, 0, nan, nan));
                        let wall = r.facts.iter().find_map(|f| match *f { Input::BallTouched { t, what: Touch::Wall { .. } } => Some(t - 0.45), _ => None }).unwrap_or(nan);
                        let path = batted_path(env, field, ball, 0.0, |_, _| (0.0, 0.0));
                        let (tl, lx, ly) = path.bounces.first().copied().unwrap_or((nan, nan, nan));
                        let dead = r.facts.iter().any(|f| matches!(f, Input::BallTouched { what: Touch::OutOfPlay { .. }, .. }));
                        let order: String = r.events.iter().filter_map(|e| match *e { Event::RunnerOut { base, .. } => Some(base.to_string()), _ => None }).collect();
                        let bag = r.facts.iter().find_map(|f| match *f { Input::BaseTouched { t, agent, base: 1, holding_ball: true } if agent == fielders[2] => Some(t - 0.45), _ => None }).unwrap_or(nan);
                        out.push(format!("{id},{base},{is_out},{ts:.2},{x:.1},{y:.1},{who},{wall:.2},{},{tl:.2},{:.1},{r1_end},{r1_out},{order},{bag:.2}", dead as u8, lx.hypot(ly)));
                    }
                    out
                })
            })
            .collect();
        hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    println!(
        "id,bases,out,pick_s,pick_x,pick_y,who,wall_s,dead,land_s,land_m,r1_end,r1_out,out_bases,first_s"
    );
    for r in rows {
        println!("{r}");
    }
}
