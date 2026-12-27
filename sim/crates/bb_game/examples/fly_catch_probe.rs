//! Measuring only: how high a man takes a batted ball in the air (agent-models §5.4, "How high he
//! takes a fly").
//! `-- [games=100] [first_seed=0] [list]`.
//!
//! Tries on his feet, by how fast he runs and how steeply the ball comes down.
use bb_game::live::read_trace;
use std::collections::BTreeMap;

const NAMES: [&str; 9] = ["P", "C", "1B", "2B", "3B", "SS", "LF", "CF", "RF"];

#[derive(Default, Clone)]
struct Line {
    z: Vec<f64>,
    held: u32,
}

type Lines = BTreeMap<(&'static str, &'static str, &'static str), Line>;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let games: u64 = args.first().map_or(100, |a| a.parse().unwrap());
    let first: u64 = args.get(1).map_or(0, |a| a.parse().unwrap());
    let list = args.get(2).is_some_and(|a| a == "list");
    let parts: Vec<_> = (0..4)
        .map(|k| {
            std::thread::spawn(move || {
                let mut lines = Lines::new();
                (first..first + games)
                    .filter(|s| s % 4 == k)
                    .for_each(|s| one_game(s, list, &mut lines));
                lines
            })
        })
        .collect();
    let mut lines = Lines::new();
    for p in parts {
        for (k, l) in p.join().unwrap() {
            let e = lines.entry(k).or_default();
            e.z.extend(l.z);
            e.held += l.held;
        }
    }
    println!("{games} games from seed {first}: height of the ball at tries in the air, m");
    println!(
        "{:11} {:18} {:22} {:>5} {:>6} {:>6} {:>6} {:>6} {:>7} {:>8}",
        "who", "he", "ball", "tries", "held", "10%", "middle", "90%", "< 1.4 m", "< 1.0 m"
    );
    for ((who, how, ball), mut l) in lines {
        l.z.sort_by(f64::total_cmp);
        let n = l.z.len();
        let at = |q: f64| l.z[((n - 1) as f64 * q).round() as usize];
        let under = |h: f64| 100.0 * l.z.iter().filter(|&&z| z < h).count() as f64 / n as f64;
        println!(
            "{who:11} {how:18} {ball:22} {n:5} {:5.1}% {:6.2} {:6.2} {:6.2} {:6.0}% {:7.0}%",
            100.0 * f64::from(l.held) / n as f64,
            at(0.1),
            at(0.5),
            at(0.9),
            under(1.4),
            under(1.0)
        );
    }
}

fn one_game(seed: u64, list: bool, lines: &mut Lines) {
    let mut g = bb_game::game::Game::new(seed, false);
    read_trace::ON.set(true);
    let mut n = 0;
    loop {
        read_trace::take();
        read_trace::take_caps();
        if g.step_pitch().is_none() {
            break;
        }
        n += 1;
        for c in read_trace::take_caps() {
            if c.thrown || !c.in_air || c.extending {
                continue;
            }
            let run = c.vel.x.hypot(c.vel.y);
            let how = match run {
                r if r < 1.0 => "1 stands",
                r if r < 3.0 => "2 to 3 m/s",
                _ => "3 runs",
            };
            let down = (-c.ball_v.z)
                .atan2(c.ball_v.x.hypot(c.ball_v.y))
                .to_degrees();
            let ball = match down {
                d if d < 20.0 => "a under 20 deg down",
                d if d < 45.0 => "b 20 to 45 deg down",
                d if d < 65.0 => "c 45 to 65 deg down",
                _ => "d steeper",
            };
            let who = if c.i < 6 { "infielders" } else { "outfielders" };
            let l = lines.entry((who, how, ball)).or_default();
            l.z.push(c.z);
            l.held += u32::from(c.d <= 0.06);
            if list && run < 1.0 && c.z < 1.2 && down > 45.0 {
                println!(
                    "seed {seed} pitch {n} t {:.2} {} z {:.2} falls {:.1} m/s, {down:.0} deg, {:.2} m from him, off by {:.1} cm",
                    c.t,
                    NAMES[c.i],
                    c.z,
                    -c.ball_v.z,
                    c.horiz,
                    100.0 * c.d
                );
            }
        }
    }
}
