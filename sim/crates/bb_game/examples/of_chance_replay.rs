//! Diagnostic (outfielders' catches by how hard they are, #141, 2026-12-25;
//! docs/calibration/2026-12-25-catch-chance-gate.md): MLB's own balls to the outfield, each with
//! the run MLB's outfielder had to make, played by the game's fielders.
//!
//! stdin: one line a ball, `id,ev_mph,la_deg,dir_deg,stand,pos,run_x_ft,run_y_ft,hang_s,carry_ft`
//! (dir: 0 = centre field, positive = right field; pos 7-9, the responsible outfielder; run: from
//! his spot to where the ball came down). The launch is moved from the measured one until the
//! game's typical ball of that launch comes down after `hang_s` at `carry_ft`, and he starts that
//! run away from where it lands; the other outfielders start at their usual spots. Balls with no
//! such launch are left out. A line may go on with `sun,<height>,<bearing>` (degrees, clockwise
//! from centre field): the ball is then hit in that sun (#148, analysis/statcast/lost_in_sun.py).
//!
//! out: `id,land_s,land_m,wall,caught,who,catch_s,catch_z,dove`: landing time after contact and
//! distance from home, whether a wall came first, whether it was caught, by whom, when, how high,
//! and with a dive. Average fielders, bases empty, none out, four threads.
//!
//! `-- [first ball's play number] [m/s of top speed more] [times his time constant]`: the last two
//! for the three outfielders (#801). Analysed by `analysis/statcast/outfield_chances.py`.
use std::io::BufRead;

#[path = "../tests/support/of_chance.rs"]
mod of_chance;
use bb_game::play::FielderAttrs;
use of_chance::{Ball, play_all_by};

fn main() {
    let plays: u32 = std::env::args()
        .nth(1)
        .and_then(|x| x.parse().ok())
        .unwrap_or(0);
    let arg = |i: usize, or: f64| {
        std::env::args()
            .nth(i)
            .and_then(|x| x.parse().ok())
            .unwrap_or(or)
    };
    let (faster, slower_start) = (arg(2, 0.0), arg(3, 1.0));
    let men = core::array::from_fn(|i| {
        let a = FielderAttrs::average(i);
        if i < 6 {
            return a;
        }
        FielderAttrs {
            speed: a.speed + faster,
            tau_a: a.tau_a * slower_start,
            in_slow: a.in_slow * (a.speed + faster) / a.speed,
            back_slow: a.back_slow * (a.speed + faster) / a.speed,
            ..a
        }
    });
    let balls: Vec<Ball> = std::io::stdin()
        .lock()
        .lines()
        .map_while(Result::ok)
        .filter_map(|l| Ball::parse(&l))
        .collect();
    println!("id,land_s,land_m,wall,caught,who,catch_s,catch_z,dove,of_dive,physical,bend_s");
    for p in play_all_by(&men, &balls, plays, 4) {
        println!(
            "{},{:.3},{:.2},{},{},{},{:.3},{:.2},{},{},{},{:.3}",
            p.id,
            p.land_s,
            p.land_m,
            p.wall_first as u8,
            p.caught as u8,
            p.who,
            p.catch_s,
            p.catch_z,
            p.dove as u8,
            p.of_dive as u8,
            p.physical,
            p.bend_s
        );
    }
}
