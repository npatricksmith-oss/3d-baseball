//! Diagnostic: the first baseman's throws to a pitcher who covers first, one CSV row a play
//! (docs/calibration/2026-12-27-kinds-of-throw.md). `-- [games] [first seed]`, four threads.
//!
//! Columns: how long the first baseman had the ball (s), how long it flew (s), how far the
//! pitcher was from the bag as he took it (m), how fast he was going (m/s), and how long after
//! the catch he touched first (s; NaN: never).
use bb_game::play::base_pos;
use bb_rules::Input;

fn main() {
    let arg = |i: usize, or: u64| {
        let given = std::env::args().nth(i).and_then(|a| a.parse().ok());
        given.unwrap_or(or)
    };
    let (games, first) = (arg(1, 60), arg(2, 0));
    let workers: Vec<_> = (0..4)
        .map(|w| {
            std::thread::spawn(move || {
                (first..first + games)
                    .filter(|seed| seed % 4 == w)
                    .flat_map(game)
                    .collect::<Vec<_>>()
            })
        })
        .collect();
    println!("seed,play,held_s,flight_s,from_bag_m,speed_mps,touch_s");
    for w in workers {
        for row in w.join().expect("a worker") {
            println!("{row}");
        }
    }
}

fn game(seed: u64) -> Vec<String> {
    let mut rows = Vec::new();
    let mut g = bb_game::game::Game::new(seed, true);
    while let Some(step) = g.step_pitch() {
        let v = &step.viz;
        let [(pickup, first), (catch, pitcher), ..] = v.secured[..] else {
            continue;
        };
        if step.record.batted.is_none() || (first & 127, pitcher & 127) != (3, 1) {
            continue;
        }
        let Some(&(release, _)) = v.released.iter().find(|r| r.0 >= pickup && r.1 == first) else {
            continue;
        };
        let track = &v
            .actors
            .iter()
            .find(|a| a.0 == pitcher)
            .expect("he plays")
            .1;
        let from_bag =
            |p: bb_math::Vec3| bb_math::m::hypot(p.x - base_pos(1).x, p.y - base_pos(1).y);
        let Some(at) = track.windows(2).find(|w| w[1].0 >= catch) else {
            continue;
        };
        let speed = (at[1].1 - at[0].1).norm() / (at[1].0 - at[0].0);
        let touch = step.facts.iter().find_map(|f| match *f {
            Input::BaseTouched {
                t,
                agent,
                base: 1,
                holding_ball: true,
            } if agent == pitcher => Some(t - catch),
            _ => None,
        });
        rows.push(format!(
            "{seed},{},{:.2},{:.2},{:.2},{speed:.2},{:.2}",
            step.play,
            release - pickup,
            catch - release,
            from_bag(at[1].1),
            touch.unwrap_or(f64::NAN)
        ));
    }
    rows
}
