//! Diagnostics: outcome of synthetic batted balls by launch angle, bases empty, through the
//! live play (`live::simulate_live`, the routine games use; average fielders, no pitch or
//! swing seen, so nobody leans at contact). `secured` counts the first fielding of each ball
//! only (before 2026-12-07 the old lab simulator counted every catch, throws included).
use bb_game::live::{LiveInput, simulate_live};
use bb_game::play::{FielderAttrs, RunnerIn};
use bb_math::units::{DEG, MPH, RPM};
use bb_math::{Vec3, m};
use bb_physics::ground::Field;
use bb_physics::{BallState, FlightEnv};
use bb_rules::{Event, Input, RulesState, step};

fn main() {
    let env = FlightEnv::default_env();
    let field = Field::default();
    let fattrs: [FielderAttrs; 9] = core::array::from_fn(FielderAttrs::average);
    let fielders: [u16; 9] = core::array::from_fn(|i| 0x0180 | (i as u16 + 1));
    for la in [-10.0, 0.0, 8.0, 15.0, 22.0, 30.0, 40.0, 55.0] {
        let (mut outs, mut n, mut secured, mut caught) = (0, 0, 0, 0);
        let mut tsec = 0.0;
        for sp in [-35.0, -25.0, -15.0, -5.0, 5.0, 15.0, 25.0, 35.0] {
            for ev in [80.0, 90.0, 100.0] {
                let (l, s) = (la * DEG, sp * DEG);
                let v = Vec3::new(m::sin(s) * m::cos(l), m::cos(s) * m::cos(l), m::sin(l)) * (ev * MPH);
                let w = Vec3::new(m::cos(s), -m::sin(s), 0.0) * (if la > 5.0 { 2000.0 } else { -800.0 } * RPM);
                let ball = BallState { r: Vec3::new(0.0, 0.4, 0.9), v, w };
                let mut st = RulesState::default_fixture();
                step(&mut st, &Input::StartGame);
                step(&mut st, &Input::PitchDelivered { t: 0.0 });
                step(&mut st, &Input::BatContact { t: 0.45 });
                let batter = st.batter;
                let out = simulate_live(
                    &LiveInput {
                        env: &env,
                        field: &field,
                        ball,
                        t_contact: 0.45,
                        runners: vec![RunnerIn {
                            id: batter,
                            base: 0,
                            speed: 8.2,
                            tau_s: bb_agents::running::LEAGUE_TAU_S,
                        }],
                        fielders,
                        fattrs,
                        bodies: Default::default(),
                        batter_box: Vec3::new(-0.95, 0.30, 0.0),
                        bats: bb_observe::Hand::Right,
                        pitch_x: None,
                        bat_yaw: None,
                        swing_lead: None,
                        seed: 1,
                        play: (la * 100.0 + sp * 10.0 + ev) as u32,
                        record: false,
                        runner_start: Default::default(),
                        tag_up: Default::default(),
                        advance: Default::default(),
                        of_home: None,
                        sun: None,
                    },
                    &mut st,
                );
                if let Some(&(t, _)) = out.secured.first() {
                    secured += 1;
                    tsec += t;
                }
                let evs = &out.events;
                if evs.iter().any(|e| matches!(e, Event::Catch { .. })) { caught += 1; }
                n += 1;
                let is_out = evs.iter().any(|e| matches!(e, Event::RunnerOut { runner, .. } if *runner == batter));
                if is_out { outs += 1; }
                if std::env::var("BB_GB").is_ok() && la <= 0.0 {
                    let who = out.secured.first().map(|&(t, fielder)| (fielder & 0x7F, t));
                    let first = out.facts.iter().find_map(|f| if let Input::BaseTouched { agent, base: 1, t, .. } = f && *agent == batter { Some(*t) } else { None });
                    let force1 = out.facts.iter().find_map(|f| if let Input::BaseTouched { base: 1, holding_ball: true, t, .. } = f { Some(*t) } else { None });
                    println!("  LA {la} spray {sp:+} EV {ev}: out {is_out} secured by {:?} batter@1B {:?} ball@1B {:?}", who, first, force1);
                }
            }
        }
        println!("LA {la:5.0}: out {outs:2}/{n}  secured {secured}  caught-fly {caught}  mean t_secure {:.2}", tsec / secured.max(1) as f64);
    }
}
