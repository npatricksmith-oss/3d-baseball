//! Easy flies (agent-models §5.2, "No faster than he needs"; #149;
//! docs/calibration/2026-12-25-easy-flies.md).
use super::*;

/// How the centre fielder went to one easy fly.
struct EasyFly {
    /// From contact to where the ball comes down, s.
    hang: f64,
    /// Whether he caught it.
    caught: bool,
    /// What he ran more than the straight way there, m.
    extra: f64,
    /// His fastest on the way, m/s.
    fastest: f64,
}

/// Flies to center at `launch_deg` and `speed` m/s that come down `away` m from the center
/// fielder's spot, on every side of him, bases empty, each with its own errors of reading.
fn easy_flies(launch_deg: f64, speed: f64, away: f64) -> Vec<EasyFly> {
    let fx = fixture(&[]);
    let launch = launch_deg.to_radians();
    let v = Vec3::new(0.0, m::cos(launch), m::sin(launch)) * speed;
    let ball = typical_ball(&fx.env, Vec3::new(0.0, 0.5, 1.0), v);
    let one = |play: u32| {
        let batter = RunnerIn {
            id: fx.st.batter,
            base: 0,
            speed: 8.2,
            tau_s: bb_agents::running::LEAGUE_TAU_S,
        };
        let mut inp = input(&fx, vec![batter]);
        let path = batted_path(&fx.env, &fx.field, ball, inp.t_contact, |_, _| (0.0, 0.0));
        let (down, x, y) = path.first_bounce().expect("it comes down");
        let side = f64::from(play) * core::f64::consts::TAU / 8.0;
        let spot = Vec3::new(x, y, 0.0) + Vec3::new(m::cos(side), m::sin(side), 0.0) * away;
        (inp.ball, inp.play, inp.record) = (ball, play, true);
        inp.of_home = Some([
            Vec3::new(-40.0, 75.0, 0.0),
            spot,
            Vec3::new(40.0, 75.0, 0.0),
        ]);
        let out = simulate_live(&inp, &mut fx.st.clone());
        let taken = out.secured.first().filter(|s| s.0 < down).copied();
        let end = taken.map_or(down, |s| s.0);
        let track = &out.actors[CF].1;
        let way: Vec<Vec3> = (0..=((end - inp.t_contact) / 0.05) as usize)
            .map(|i| inp.t_contact + 0.05 * i as f64)
            .map(|t| {
                let i = track.partition_point(|p| p.0 < t).clamp(1, track.len() - 1);
                let (a, b) = (track[i - 1], track[i]);
                a.1 + (b.1 - a.1) * ((t - a.0) / (b.0 - a.0)).clamp(0.0, 1.0)
            })
            .collect();
        let steps = way.windows(2).map(|w| (w[1] - w[0]).norm());
        EasyFly {
            hang: down - inp.t_contact,
            caught: taken.is_some_and(|s| usize::from(s.1 & 0x7F) == CF + 1),
            extra: steps.clone().sum::<f64>() - (way[way.len() - 1] - way[0]).norm(),
            fastest: steps.fold(0.0, f64::max) / 0.05,
        }
    };
    (0..40).map(one).collect()
}

fn mean(flies: &[EasyFly], f: fn(&EasyFly) -> f64) -> f64 {
    flies.iter().map(f).sum::<f64>() / flies.len() as f64
}

/// He does not make a loop under a ball he has time for: he catches it, and runs little more
/// than the straight way there.
#[test]
fn he_goes_to_an_easy_fly_without_a_loop() {
    for away in [4.0, 8.0] {
        let flies = easy_flies(48.0, 39.0, away);
        let extra = mean(&flies, |f| f.extra);
        let caught = flies.iter().filter(|f| f.caught).count();
        eprintln!(
            "{away} m away, up {:.1} s: {caught} of {} caught, {extra:.2} m more than the straight way",
            flies[0].hang,
            flies.len()
        );
        assert_eq!(caught, flies.len(), "{away} m away: he catches every one");
        assert!(extra < 2.3, "{away} m away: he runs {extra:.2} m too far");
    }
}

/// With more time he runs more slowly, and not to the spot to wait there (McLeod & Dienes 1996,
/// experiment 2: the same 8 to 10 m, a higher ball).
#[test]
fn he_runs_more_slowly_to_a_higher_fly() {
    let (low, high) = (easy_flies(30.0, 34.0, 9.0), easy_flies(58.0, 41.0, 9.0));
    let fastest = [&low, &high].map(|v| mean(v, |f| f.fastest));
    eprintln!(
        "up {:.1} and {:.1} s: fastest {fastest:.2?} m/s",
        low[0].hang, high[0].hang
    );
    assert!(high[0].hang > low[0].hang + 1.5);
    assert!(fastest[1] < 0.85 * fastest[0], "{fastest:?} m/s");
}

/// A man under a high ball takes it in the glove he holds up over his cap, however steeply it
/// falls (it comes down 0.3 to 0.5 m between two looks at his glove): not in front of his face,
/// and not when it is nearest on the ground, at his chest.
#[test]
fn he_takes_a_high_fly_over_his_cap() {
    read_trace::ON.with(|x| x.set(true));
    read_trace::take_caps();
    let mut caught = 0;
    // Eight balls: each is at another height at the look before it comes to his glove.
    for k in 0..8 {
        let (launch, speed) = [(48.0, 39.0), (75.0, 46.0)][k % 2];
        let flies = easy_flies(launch, speed + 0.23 * k as f64, 4.0);
        caught += flies.iter().filter(|f| f.caught).count();
    }
    let caps = read_trace::take_caps();
    read_trace::ON.with(|x| x.set(false));
    let up: Vec<f64> = caps
        .iter()
        .filter(|c| c.in_air && !c.thrown && !c.extending)
        .map(|c| c.z)
        .collect();
    assert!(up.len() >= caught && caught > 200, "{caught} caught");
    let middle = up.iter().sum::<f64>() / up.len() as f64;
    let (low, high) = up
        .iter()
        .fold((f64::INFINITY, 0.0_f64), |(a, b), &z| (a.min(z), b.max(z)));
    eprintln!("{low:.2} to {high:.2} m, mean {middle:.2} m");
    assert!(
        middle > PLAN_CATCH_Z + 0.15 && middle < 2.1,
        "{middle:.2} m"
    );
    assert!(low > 1.6 && high < CATCH_MAX_Z, "{low:.2} to {high:.2} m");
}
