//! MLB's own balls to the outfield, each with the run MLB's outfielder had to make, played by
//! the game's fielders (#141; docs/calibration/2026-12-25-catch-chance-gate.md). Shared by
//! `tests/catch_chance_gate.rs` and `examples/of_chance_replay.rs`.
use bb_game::game::runner_speed_mps;
use bb_game::live::outfield_fly::{Config, Handback};
use bb_game::live::{LiveInput, Physical, believed_flight, simulate_live_physical};
use bb_game::play::{FielderAttrs, RunnerIn, home_positions_for};
use bb_math::units::{DEG, MPH};
use bb_math::{Vec3, m};
use bb_physics::ground::{Field, batted_path};
use bb_physics::{BallState, FlightEnv};
use bb_rules::{Event, Input, RulesState, step};

const CONTACT_S: f64 = 0.45;
const FT: f64 = 0.3048;

/// One ball: the measured launch, the responsible outfielder (7 to 9), his run from his spot to
/// where it came down (ft, x to right field, y to centre), and when and how far from home it did.
pub struct Ball {
    pub id: u32,
    pub ev: f64,
    pub la: f64,
    pub dir: f64,
    pub left: bool,
    pub pos: usize,
    pub run: (f64, f64),
    pub hang_s: f64,
    pub carry: f64,
    /// The way to the sun, when it shone.
    pub sun: Option<Vec3>,
}

impl Ball {
    /// `id,ev_mph,la_deg,dir_deg,stand,pos,run_x_ft,run_y_ft,hang_s,carry_ft`. For a ball hit in
    /// the sun then the word `sun`, how high it stands and its bearing clockwise from centre
    /// field, degrees; any other columns are ignored.
    pub fn parse(line: &str) -> Option<Self> {
        let f: Vec<&str> = line.split(',').collect();
        let num = |i: usize| f.get(i).and_then(|x| x.parse::<f64>().ok());
        Some(Ball {
            id: f.first()?.parse().ok()?,
            ev: num(1)?,
            la: num(2)?,
            dir: num(3)?,
            left: *f.get(4)? == "L",
            pos: f.get(5)?.parse().ok()?,
            run: (num(6)? * FT, num(7)? * FT),
            hang_s: num(8)?,
            carry: num(9)? * FT,
            sun: f
                .get(10)
                .filter(|x| **x == "sun")
                .and(num(11).zip(num(12)))
                .map(|(up, to)| {
                    let (up, to) = (up * DEG, to * DEG);
                    Vec3::new(m::sin(to) * m::cos(up), m::cos(to) * m::cos(up), m::sin(up))
                }),
        })
    }
}

/// What the game's fielders did with it.
pub struct Played {
    pub id: u32,
    pub land_s: f64,
    pub land_m: f64,
    pub wall_first: bool,
    pub caught: bool,
    /// Who caught it (position number, 0 when it fell), when after contact, how high.
    pub who: u16,
    pub catch_s: f64,
    pub catch_z: f64,
    pub dove: bool,
    /// Whether an outfielder left his feet for it before it came down.
    pub of_dive: bool,
    /// With the physical outfield on, how the responsible outfielder's own body ended it:
    /// `catch`, `rim`, `body`, `miss`, `wall`, `dive`, `long` (the last three handed back to
    /// the ordinary model), `chase` (engaged, and the ball never reached his glove), or `-`.
    pub physical: &'static str,
    /// When after contact he first saw the ball's angle bend, s.
    pub bend_s: f64,
}

/// The physical outfield's settings from `BB_OUTFIELD_FLY` (`default`, or parts such as
/// `no-optical,line-loss`); unset, the ordinary game.
pub fn outfield_mode() -> Option<Config> {
    let text = std::env::var("BB_OUTFIELD_FLY").ok()?;
    Some(Config::parse(&text).expect("BB_OUTFIELD_FLY: optical, line-loss, pacing, body, glove"))
}

/// Every ball that has a launch in the game, played on `threads` threads by average fielders.
#[allow(dead_code)] // the example plays them by other men
pub fn play_all(balls: &[Ball], plays: u32, threads: usize) -> Vec<Played> {
    let men = core::array::from_fn(FielderAttrs::average);
    play_all_by(&men, balls, plays, threads)
}

/// [`play_all`] by these fielders.
pub fn play_all_by(
    men: &[FielderAttrs; 9],
    balls: &[Ball],
    plays: u32,
    threads: usize,
) -> Vec<Played> {
    let env = FlightEnv::default_env();
    let field = Field::default();
    std::thread::scope(|s| {
        let (env, field) = (&env, &field);
        let hs: Vec<_> = (0..threads)
            .map(|k| {
                s.spawn(move || {
                    balls
                        .iter()
                        .skip(k)
                        .step_by(threads)
                        .filter_map(|b| replay(men, b, env, field, plays))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
    })
}

/// The game's typical ball at this launch.
fn typical(ev_mph: f64, la_deg: f64, dir_deg: f64, env: &FlightEnv) -> BallState {
    let (l, a) = (la_deg * DEG, dir_deg * DEG);
    let v = Vec3::new(m::sin(a) * m::cos(l), m::cos(a) * m::cos(l), m::sin(l)) * (ev_mph * MPH);
    // The rest of the typical spin (its drag only) is put along the flight, where it bends nothing.
    let (seen, back) = believed_flight(env, v, Some((0.0, v)));
    BallState {
        r: Vec3::new(0.0, 0.4, 0.8),
        v,
        w: back + v.normalized() * seen.unseen_spin,
    }
}

/// The launch, near the measured one, that comes down after `hang_s` at `carry` (Newton's method
/// on exit speed and launch angle).
fn launch_for(b: &Ball, env: &FlightEnv, field: &Field) -> Option<BallState> {
    let land = |ev: f64, la: f64| {
        batted_path(env, field, typical(ev, la, b.dir, env), 0.0, |_, _| {
            (0.0, 0.0)
        })
        .first_bounce()
        .map(|(t, x, y)| (t - b.hang_s, x.hypot(y) - b.carry))
    };
    let (mut ev, mut la) = (b.ev, b.la);
    for _ in 0..12 {
        let (t, c) = land(ev, la)?;
        if t.abs() < 0.01 && c.abs() < 0.2 {
            return Some(typical(ev, la, b.dir, env));
        }
        let ((te, ce), (tl, cl)) = (land(ev + 0.5, la)?, land(ev, la + 0.5)?);
        let (te, ce, tl, cl) = (
            (te - t) / 0.5,
            (ce - c) / 0.5,
            (tl - t) / 0.5,
            (cl - c) / 0.5,
        );
        let det = te * cl - tl * ce;
        if det.abs() < 1e-9 {
            return None;
        }
        ev = (ev - ((t * cl - tl * c) / det).clamp(-8.0, 8.0)).clamp(40.0, 125.0);
        la = (la - ((te * c - t * ce) / det).clamp(-5.0, 5.0)).clamp(2.0, 75.0);
    }
    None
}

fn replay(
    men: &[FielderAttrs; 9],
    b: &Ball,
    env: &FlightEnv,
    field: &Field,
    plays: u32,
) -> Option<Played> {
    let ball = launch_for(b, env, field)?;
    let path = batted_path(env, field, ball, 0.0, |_, _| (0.0, 0.0));
    let (land_s, lx, ly) = path.first_bounce()?;
    let wall = path.walls.first().is_some_and(|w| w.0 < land_s);
    let bats = if b.left {
        bb_observe::Hand::Left
    } else {
        bb_observe::Hand::Right
    };
    let spots = home_positions_for(bats, false, false, 0);
    let mut of = [spots[6], spots[7], spots[8]];
    of[b.pos - 7] = Vec3::new(lx - b.run.0, ly - b.run.1, 0.0);
    let mut st = RulesState::default_fixture();
    step(&mut st, &Input::StartGame);
    step(&mut st, &Input::PitchDelivered { t: 0.0 });
    step(&mut st, &Input::BatContact { t: CONTACT_S });
    let batter = st.batter;
    let side = if b.left { -1.0 } else { 1.0 };
    let r = simulate_live_physical(
        &LiveInput {
            env,
            field,
            ball,
            t_contact: CONTACT_S,
            runners: vec![RunnerIn {
                id: batter,
                base: 0,
                speed: runner_speed_mps(batter),
                tau_s: bb_agents::running::LEAGUE_TAU_S,
            }],
            fielders: core::array::from_fn(|i| 0x0180 | (i as u16 + 1)),
            fattrs: *men,
            bodies: Default::default(),
            batter_box: Vec3::new(-0.95 * side, 0.30, 0.0),
            bats,
            pitch_x: None,
            bat_yaw: None,
            swing_lead: None,
            seed: 1,
            play: plays + b.id,
            record: true,
            runner_start: Default::default(),
            tag_up: Default::default(),
            advance: Default::default(),
            of_home: Some(of),
            sun: b.sun,
        },
        &mut st,
        Physical {
            first_base: false,
            outfield: outfield_mode(),
        },
    );
    let man = r
        .outfield_fly
        .as_ref()
        .and_then(|track| track.men.iter().find(|m| (m.id & 0x7F) as usize == b.pos))
        .map(|m| m.evidence);
    let physical = match man {
        None => "-",
        Some(e) => match (
            e.hit.map(|h| h.kind),
            e.control,
            e.missed,
            e.handed_back,
            e.engaged,
        ) {
            (_, Some(_), ..) => "catch",
            (Some(bb_game::live::first_base_contact::Kind::Rim), ..) => "rim",
            (Some(_), ..) => "body",
            (_, _, Some(_), ..) => "miss",
            (_, _, _, Some((_, Handback::Wall)), _) => "wall",
            (_, _, _, Some((_, Handback::Dive)), _) => "dive",
            (_, _, _, Some((_, Handback::LongShot)), _) => "long",
            (_, _, _, Some((_, Handback::Hop)), _) => "hop",
            (_, _, _, Some((_, Handback::Late)), _) => "late",
            (_, _, _, _, Some(_)) => "chase",
            _ => "-",
        },
    };
    let bend_s = man
        .and_then(|e| e.bend_seen)
        .map_or(f64::NAN, |x| x.0 - CONTACT_S);
    let caught = r.events.iter().any(|e| matches!(e, Event::Catch { .. }));
    let (mut who, mut ts, mut z, mut dove) = (0u16, f64::NAN, f64::NAN, false);
    let secured = r.facts.iter().find_map(|f| match *f {
        Input::GloveSecured { t, fielder, .. } => Some((t, fielder)),
        _ => None,
    });
    if let Some((t, f)) = secured.filter(|_| caught) {
        (who, ts) = (f & 0x7F, t - CONTACT_S);
        z = r
            .ball_track
            .iter()
            .rev()
            .find(|s| s.0 <= t + 1e-9)
            .map_or(f64::NAN, |s| s.1.z);
        dove = r.dives.iter().any(|d| d.1 == f && (d.0 - t).abs() < 1e-6);
    }
    Some(Played {
        id: b.id,
        land_s,
        land_m: lx.hypot(ly),
        wall_first: wall,
        caught,
        who,
        catch_s: ts,
        catch_z: z,
        dove,
        of_dive: r
            .dives
            .iter()
            .any(|d| (7..=9).contains(&(d.1 & 0x7F)) && d.0 <= CONTACT_S + land_s + 0.02),
        physical,
        bend_s,
    })
}
