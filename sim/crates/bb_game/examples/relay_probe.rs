//! Outfield flies with a runner on third and one out: who stands in the throw home, whether he
//! is at his spot, how long the ball takes, and what becomes of the runner, by how deep the fly
//! is caught (#153, docs/calibration/2026-12-26-relay-man-by-arm.md).
//!   cargo run --release -p bb_game --example relay_probe -- [flies] [first play] [arm change, mph]
//! Every fielder is average; the arm change is added to all three outfielders. Runners' top
//! speeds are spread as MLB's are. Four threads.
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
/// Depths of the catch, ft, and MLB's share of runners sent and safe when sent there
/// (docs/calibration/2026-11-14-tag-ups.md §2; 225-275 ft is one figure).
const DEPTHS: [(f64, &str); 7] = [
    (0.0, "held"),
    (225.0, "sent 41%, safe 90%"),
    (250.0, "sent about half, safe 83%+"),
    (275.0, "sent about 90%, safe 95%"),
    (300.0, ""),
    (325.0, ""),
    (350.0, "all score"),
];

struct Row {
    depth_ft: f64,
    scored: bool,
    out: bool,
    /// The first throw home, and from his release to a glove within 5 m of the plate, s.
    home: Option<(Throw, Option<f64>)>,
}

fn main() {
    let a: Vec<f64> = std::env::args().skip(1).filter_map(|s| s.parse().ok()).collect();
    let arg = |i: usize, d: f64| a.get(i).copied().unwrap_or(d);
    let (n, first, extra) = (arg(0, 4000.0) as u32, arg(1, 0.0) as u32, arg(2, 0.0));
    let threads = 4;
    let rows: Vec<Row> = std::thread::scope(|s| {
        let jobs: Vec<_> = (0..threads)
            .map(|w| s.spawn(move || (first..first + n).filter(|p| p % threads == w).filter_map(|p| fly(p, extra)).collect::<Vec<_>>()))
            .collect();
        jobs.into_iter().flat_map(|j| j.join().expect("worker")).collect()
    });
    if std::env::var("LIST").is_ok() {
        for (t, ball) in rows.iter().filter_map(|r| r.home.as_ref()) {
            println!("play {} t {:.2} by {} at ({:.1}, {:.1}) {:.1} m deep {} to the man {} man {:?} ball {ball:?}", t.play, t.t, t.by, t.from.x, t.from.y, t.from.x.hypot(t.from.y), t.deep, t.relay, t.man);
        }
    }
    let mean = |x: &[f64]| x.iter().sum::<f64>() / x.len().max(1) as f64;
    println!("{} flies caught in the outfield, arms {extra:+} mph", rows.len());
    println!(" depth ft |    n  sent%  safe%  out | thrown home  to the man  deep | man from his spot m, over 5 m | ball home s (n) | MLB");
    for (i, &(from, mlb)) in DEPTHS.iter().enumerate() {
        let to = DEPTHS.get(i + 1).map_or(f64::INFINITY, |d| d.0);
        let v: Vec<&Row> = rows.iter().filter(|r| (from..to).contains(&r.depth_ft)).collect();
        let (scored, out) = (v.iter().filter(|r| r.scored).count(), v.iter().filter(|r| r.out).count());
        let home: Vec<&(Throw, Option<f64>)> = v.iter().filter_map(|r| r.home.as_ref()).collect();
        let off: Vec<f64> = home.iter().filter_map(|h| h.0.man.filter(|m| m.1 == 4).map(|m| m.2)).collect();
        let ball: Vec<f64> = home.iter().filter_map(|h| h.1).collect();
        println!(
            " {from:>4}+    | {:>4}  {:>4.0}  {:>5.1}  {:>3} | {:>4}  {:>4}  {:>4} | {:>5.1}  {:>4} | {:.2} ({}) | {mlb}",
            v.len(),
            100.0 * (scored + out) as f64 / v.len().max(1) as f64,
            100.0 * scored as f64 / (scored + out).max(1) as f64,
            out,
            home.len(),
            home.iter().filter(|h| h.0.relay).count(),
            home.iter().filter(|h| h.0.deep).count(),
            mean(&off),
            off.iter().filter(|&&x| x > 5.0).count(),
            mean(&ball),
            ball.len(),
        );
    }
}

/// Play number `play`'s fly, if an outfielder catches it.
fn fly(play: u32, extra: f64) -> Option<Row> {
    let env = FlightEnv::default_env();
    let field = Field::default();
    let mut r = KeyedRng::new(RngKey { game_seed: 153, play_index: play, agent_id: 0, purpose: Purpose::ThrowExecution, sub_index: 1 << 24 });
    let (ev, la, dir) = (78.0 + 22.0 * r.uniform(), (27.0 + 23.0 * r.uniform()) * DEG, (-36.0 + 72.0 * r.uniform()) * DEG);
    let v = Vec3::new(m::sin(dir) * m::cos(la), m::cos(dir) * m::cos(la), m::sin(la)) * (ev * MPH);
    let (seen, back) = believed_flight(&env, v, Some((0.0, v)));
    let ball = BallState { r: Vec3::new(0.0, 0.4, 0.8), v, w: back + v.normalized() * seen.unseen_spin };
    let speed = LEAGUE_TOP_SPEED_MPS + 0.45 * r.truncated_normal(2.5);
    let mut st = RulesState::default_fixture();
    step(&mut st, &Input::StartGame);
    let (batter, runner) = (st.batter, st.batter + 3);
    st.bases[2] = Some(runner);
    st.outs = 1;
    step(&mut st, &Input::PitchDelivered { t: 0.0 });
    step(&mut st, &Input::BatContact { t: CONTACT_S });
    let on = |id, base, speed| RunnerIn { id, base, speed, tau_s: LEAGUE_TAU_S };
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
        Input::GloveSecured { x, y, fielder, .. } => Some(((7..=9).contains(&(fielder & 0x7F)), x.hypot(y) / FT)),
        _ => None,
    });
    let depth_ft = depth_ft.filter(|d| d.0)?.1;
    let home = throws.iter().find(|t| t.base == 4).map(|t| {
        let plate = base_pos(4);
        let got = o.facts.iter().find_map(|f| match *f {
            Input::GloveSecured { t: at, x, y, .. } if at > t.t && (x - plate.x).hypot(y - plate.y) < 5.0 => Some(at - t.t),
            _ => None,
        });
        (*t, got)
    });
    Some(Row {
        depth_ft,
        scored: o.events.iter().any(|e| matches!(e, Event::RunScored { runner: x } if *x == runner)),
        out: o.events.iter().any(|e| matches!(e, Event::RunnerOut { runner: x, .. } if *x == runner)),
        home,
    })
}
