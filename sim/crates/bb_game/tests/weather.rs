use bb_game::{game::Game, weather::Conditions};
use bb_math::{
    Vec3, m,
    units::{DEG, FT, MPH, RPM},
};
use bb_physics::{
    BallState,
    flight::{Crossing, DT_BATTED, fly},
};

fn carry(c: Conditions) -> f64 {
    let env = c.flight();
    let angle = 28. * DEG;
    let ball = BallState {
        r: Vec3::new(0., 0., 3. * FT),
        v: Vec3::new(0., m::cos(angle), m::sin(angle)) * (98.5 * MPH),
        w: Vec3::new(2200. * RPM, 0., 0.),
    };
    fly(&env, ball, 0., DT_BATTED, &[Crossing::ZBelow(env.ball.radius)], 15.)
        .last()
        .s
        .r
        .y
        / FT
}

#[test]
fn carry_by_weather() {
    let calm = Conditions::default();
    let out = Conditions { wind_mph: 10, ..calm };
    let distances = [
        calm,
        out,
        Conditions { toward_deg: 180, ..out },
        Conditions { temp_f: 95, ..calm },
        Conditions {
            elevation_ft: 5280,
            ..calm
        },
    ]
    .map(carry);
    println!("carry ft {distances:?}");
    let [base, tail, head, hot, high] = distances;
    assert!((395.0..405.0).contains(&base));
    assert!((18.0..50.0).contains(&(tail - base)) && head < base);
    assert!((4.0..20.0).contains(&(hot - base)) && (20.0..60.0).contains(&(high - base)));
}

#[test]
#[ignore = "paired game report"]
fn weather_report() {
    let calm = Conditions::default();
    let out = Conditions { wind_mph: 10, ..calm };
    for c in [
        Conditions { rain: true, ..calm },
        calm,
        out,
        Conditions { toward_deg: 180, ..out },
    ] {
        let mut totals = [0; 7];
        let (mut misses, mut pitches) = (0., 0);
        for seed in 1..=16 {
            let mut game = Game::with_weather(seed, false, &Default::default(), c);
            while let Some(step) = game.step_pitch() {
                if let Some(p) = step.record.plate {
                    let (x, z) = step.record.target;
                    misses += m::hypot(p.x - x, p.z - z);
                    pitches += 1;
                }
            }
            let r = game.finish();
            assert!(r.complete);
            let b = bb_stats::box_score(&r.log).unwrap();
            let row = [
                r.pa,
                r.hr,
                r.bb,
                b.teams.iter().map(|t| t.thrown_award).sum(),
                r.fielder_slips,
                r.runner_slips,
                r.warnings.len() as u32,
            ];
            for (sum, n) in totals.iter_mut().zip(row) {
                *sum += n;
            }
        }
        println!("Mean pitch miss {:.2} cm", 100. * misses / pitches as f64);
        println!("{c:?}: PA HR BB throw-awards fielder-slips runner-slips warnings {totals:?}");
    }
}

#[test]
fn park_and_season() {
    let denver = Conditions::seeded(1, 27, 110);
    assert_eq!(denver, Conditions::seeded(1, 27, 110));
    assert_eq!(denver.elevation_ft, 5280);
    assert_ne!(denver, Conditions::seeded(2, 27, 110));
    let mut rain = 0;
    for seed in 0..100 {
        let spring = Conditions::seeded(seed, 0, 1);
        let summer = Conditions::seeded(seed, 0, 110);
        rain += summer.rain as usize;
        assert!(summer.temp_f > spring.temp_f);
    }
    assert!((1..30).contains(&rain));
    let calm = Conditions::default();
    assert!(
        Conditions {
            humidity_pct: 90,
            ..calm
        }
        .flight()
        .rho < calm.flight().rho
    );
    let cross = Conditions {
        wind_mph: 10,
        toward_deg: 90,
        ..calm
    }
    .flight()
    .wind;
    assert!((cross.x - 10. * MPH).abs() < 1e-9 && cross.y.abs() < 1e-9);
}

#[test]
fn wet_hops_skid_and_stay_lower() {
    use bb_physics::ground::{Field, bounce};
    let env = Conditions::default().flight();
    let ball = BallState {
        r: Vec3::new(0., 0., env.ball.radius),
        v: Vec3::new(0., 30., -6.),
        w: Vec3::ZERO,
    };
    for y in [0., 70.] {
        let dry = Field::default().surface_at(0., y);
        let wet = Field {
            wet: true,
            ..Default::default()
        }
        .surface_at(0., y);
        let hop = |s| bounce(&env, ball, s, (0., 0.)).v;
        assert!(hop(&wet).y > hop(&dry).y && hop(&wet).z < hop(&dry).z);
        assert!(wet.mu_r > dry.mu_r);
    }
}

#[test]
fn weather_survives_a_partial_box_and_recording_does_not_change_play() {
    let c = Conditions {
        rain: true,
        wind_mph: 12,
        toward_deg: 302,
        temp_f: 56,
        humidity_pct: 94,
        elevation_ft: 5280,
    };
    let run = |record| {
        let mut game = Game::with_weather(21, record, &Default::default(), c);
        for _ in 0..6 {
            game.step_pitch().unwrap();
        }
        game.log_through(6)
    };
    let log = run(false);
    assert_eq!(log, run(true));
    let producer = bb_schema::log::read(&log).unwrap().header.producer().unwrap();
    assert!((producer.schema_major(), producer.schema_minor()) >= (0, 6));
    let w = bb_stats::box_score(&log).unwrap().weather.unwrap();
    assert_eq!(
        (
            w.wind_mph,
            w.toward_deg,
            w.temp_f,
            w.humidity_pct,
            w.elevation_ft,
            w.rain
        ),
        (12, 302, 56, 94, 5280, true)
    );
    assert_eq!(w.density_mg_m3, (c.flight().rho * 1e6).round() as u32);
    assert_eq!(bb_stats::game::game_book(&log).unwrap().weather, Some(w));
}
