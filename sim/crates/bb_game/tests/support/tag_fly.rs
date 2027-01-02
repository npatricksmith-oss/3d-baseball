//! Outfield flies with a runner on third and one out, played by average fielders (#153). Shared
//! by `tests/relay_man_by_arm.rs` and `examples/relay_probe.rs`.
use bb_agents::running::{LEAGUE_TAU_S, LEAGUE_TOP_SPEED_MPS};
use bb_game::live::cut_trace::{Throw, capture};
use bb_game::live::{LiveInput, believed_flight, simulate_live};
use bb_game::play::{FielderAttrs, RunnerIn, base_pos, home_positions_for};
use bb_math::units::{DEG, MPH};
use bb_math::{KeyedRng, Purpose, RngKey, Vec3, m};
use bb_physics::ground::Field;
use bb_physics::{BallState, FlightEnv};
use bb_rules::{Event, Input, RulesState, step};

const CONTACT_S: f64 = 0.45;
const FT: f64 = 0.3048;

/// One fly an outfielder caught.
pub struct Fly {
    pub depth_ft: f64,
    pub scored: bool,
    pub out: bool,
    /// The first throw home, and from his release to a glove within 5 m of the plate, s.
    pub home: Option<(Throw, Option<f64>)>,
}

/// Flies `plays`, those an outfielder catches, with `extra_mph` added to every outfielder's arm,
/// on four threads.
pub fn play_all(plays: core::ops::Range<u32>, extra_mph: f64) -> Vec<Fly> {
    let threads = 4;
    std::thread::scope(|s| {
        let jobs: Vec<_> = (0..threads)
            .map(|w| {
                let plays = plays.clone();
                s.spawn(move || {
                    plays
                        .filter(|p| p % threads == w)
                        .filter_map(|p| fly(p, extra_mph))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        jobs.into_iter()
            .flat_map(|j| j.join().expect("worker"))
            .collect()
    })
}

/// Play number `play`'s fly, if an outfielder catches it.
fn fly(play: u32, extra: f64) -> Option<Fly> {
    let env = FlightEnv::default_env();
    let field = Field::default();
    let mut r = KeyedRng::new(RngKey {
        game_seed: 153,
        play_index: play,
        agent_id: 0,
        purpose: Purpose::ThrowExecution,
        sub_index: 1 << 24,
    });
    let (ev, la, dir) = (
        78.0 + 22.0 * r.uniform(),
        (27.0 + 23.0 * r.uniform()) * DEG,
        (-36.0 + 72.0 * r.uniform()) * DEG,
    );
    let v = Vec3::new(
        m::sin(dir) * m::cos(la),
        m::cos(dir) * m::cos(la),
        m::sin(la),
    ) * (ev * MPH);
    let (seen, back) = believed_flight(&env, v, Some((0.0, v)));
    let ball = BallState {
        r: Vec3::new(0.0, 0.4, 0.8),
        v,
        w: back + v.normalized() * seen.unseen_spin,
    };
    let speed = LEAGUE_TOP_SPEED_MPS + 0.45 * r.truncated_normal(2.5);
    let mut st = RulesState::default_fixture();
    step(&mut st, &Input::StartGame);
    let (batter, runner) = (st.batter, st.batter + 3);
    st.bases[2] = Some(runner);
    st.outs = 1;
    step(&mut st, &Input::PitchDelivered { t: 0.0 });
    step(&mut st, &Input::BatContact { t: CONTACT_S });
    let on = |id, base, speed| RunnerIn {
        id,
        base,
        speed,
        tau_s: LEAGUE_TAU_S,
    };
    let bats = bb_observe::Hand::Right;
    let spots = home_positions_for(bats, false, false, 1);
    let (o, throws) = capture(|| {
        simulate_live(
            &LiveInput {
                env: &env,
                field: &field,
                ball,
                t_contact: CONTACT_S,
                runners: vec![on(batter, 0, LEAGUE_TOP_SPEED_MPS), on(runner, 3, speed)],
                fielders: core::array::from_fn(|i| 0x0180 | (i as u16 + 1)),
                fattrs: core::array::from_fn(|i| {
                    let mut f = FielderAttrs::average(i);
                    f.arm += if i >= 6 { extra * MPH } else { 0.0 };
                    f
                }),
                bodies: Default::default(),
                batter_box: Vec3::new(-0.95, 0.30, 0.0),
                bats,
                pitch_x: None,
                bat_yaw: None,
                swing_lead: None,
                seed: 153,
                play,
                record: false,
                runner_start: Default::default(),
                tag_up: Default::default(),
                advance: Default::default(),
                of_home: Some([spots[6], spots[7], spots[8]]),
                sun: None,
            },
            &mut st,
        )
    });
    if !o.events.iter().any(|e| matches!(e, Event::Catch { .. })) {
        return None;
    }
    let depth_ft = o.facts.iter().find_map(|f| match *f {
        Input::GloveSecured { x, y, fielder, .. } => {
            Some(((7..=9).contains(&(fielder & 0x7F)), x.hypot(y) / FT))
        }
        _ => None,
    });
    let depth_ft = depth_ft.filter(|d| d.0)?.1;
    let home = throws.iter().find(|t| t.base == 4).map(|t| {
        let plate = base_pos(4);
        let got = o.facts.iter().find_map(|f| match *f {
            Input::GloveSecured { t: at, x, y, .. }
                if at > t.t && (x - plate.x).hypot(y - plate.y) < 5.0 =>
            {
                Some(at - t.t)
            }
            _ => None,
        });
        (*t, got)
    });
    Some(Fly {
        depth_ft,
        scored: o
            .events
            .iter()
            .any(|e| matches!(e, Event::RunScored { runner: x } if *x == runner)),
        out: o
            .events
            .iter()
            .any(|e| matches!(e, Event::RunnerOut { runner: x, .. } if *x == runner)),
        home,
    })
}
