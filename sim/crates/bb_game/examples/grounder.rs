//! Trace one ground ball through the live play (`live::simulate_live`): path samples and
//! the rules facts.
use bb_game::live::{LiveInput, simulate_live};
use bb_game::play::{FielderAttrs, RunnerIn, home_positions};
use bb_math::units::{DEG, MPH, RPM};
use bb_math::{Vec3, m};
use bb_physics::ground::Field;
use bb_physics::{BallState, FlightEnv};
use bb_rules::{Input, RulesState, step};

fn main() {
    let env = FlightEnv::default_env();
    let field = Field::default();
    let fattrs: [FielderAttrs; 9] = core::array::from_fn(FielderAttrs::average);
    let fielders: [u16; 9] = core::array::from_fn(|i| 0x0180 | (i as u16 + 1));
    let (l, s) = (0.0 * DEG, -15.0 * DEG);
    let v = Vec3::new(m::sin(s) * m::cos(l), m::cos(s) * m::cos(l), m::sin(l)) * (90.0 * MPH);
    let ball = BallState { r: Vec3::new(0.0, 0.4, 0.9), v, w: Vec3::new(m::cos(s), -m::sin(s), 0.0) * (-800.0 * RPM) };
    let mut st = RulesState::default_fixture();
    step(&mut st, &Input::StartGame);
    step(&mut st, &Input::PitchDelivered { t: 0.0 });
    step(&mut st, &Input::BatContact { t: 0.45 });
    let out = simulate_live(
        &LiveInput {
            env: &env,
            field: &field,
            ball,
            t_contact: 0.45,
            runners: vec![RunnerIn {
                id: st.batter,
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
            play: 5,
            record: false,
            runner_start: Default::default(),
            tag_up: Default::default(),
            advance: Default::default(),
            of_home: None,
            sun: None,
        },
        &mut st,
    );
    for t in [0.6, 0.8, 1.0, 1.2, 1.5, 2.0, 3.0] {
        let (p, v) = out.path.at(t);
        println!("t {t:.1}: ball ({:6.1},{:6.1},{:4.2}) speed {:4.1}", p.x, p.y, p.z, v.norm());
    }
    let hp = home_positions();
    println!("SS home {:?}, 3B home {:?}", hp[5], hp[4]);
    for f in &out.facts {
        println!("{f:?}");
    }
}
