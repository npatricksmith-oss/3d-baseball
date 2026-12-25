//! The gate on outfielders' catches (calibration-targets §4.6, #141): how often MLB's
//! outfielders made the catch says how hard it is, not a formula of time and distance. The
//! balls are MLB's own (2024, Statcast), each with the run its outfielder had to make, drawn at
//! random from each group by `analysis/statcast/outfield_chances.py fixture`.
#[path = "support/of_chance.rs"]
#[allow(dead_code)]
mod of_chance;
use of_chance::{Ball, play_all};
use std::collections::HashMap;

struct Known {
    /// Statcast's estimate of the chance of a catch.
    chance: f64,
    /// Whether MLB's outfielder caught it.
    caught: bool,
    /// The angle of his run from the way to home plate, degrees: 0 straight in, 180 straight back.
    angle: f64,
}

#[test]
fn outfielders_catch_what_major_leaguers_catch() {
    let text = include_str!("fixtures/of_chances.csv");
    let balls: Vec<Ball> = text.lines().filter_map(Ball::parse).collect();
    let known: HashMap<u32, Known> = text
        .lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.split(',').collect();
            Some((
                f[0].parse().ok()?,
                Known {
                    chance: f[10].parse().ok()?,
                    caught: f[11] == "1",
                    angle: f[12].parse().ok()?,
                },
            ))
        })
        .collect();
    // An infielder's catch says nothing about the outfielder.
    let played: Vec<_> = play_all(&balls, 0, 4)
        .into_iter()
        .filter(|p| !(1..=6).contains(&p.who))
        .collect();
    assert!(
        played.len() * 10 >= balls.len() * 8,
        "{} of {} balls played",
        played.len(),
        balls.len()
    );
    // (balls, share the game caught, share MLB caught)
    let share = |pick: &dyn Fn(&Known) -> bool| {
        let v: Vec<_> = played.iter().filter(|p| pick(&known[&p.id])).collect();
        let n = v.len() as f64;
        assert!(n >= 60.0, "{n} balls in a group");
        let (game, mlb) = (
            v.iter().filter(|p| p.caught).count() as f64 / n,
            v.iter().filter(|p| known[&p.id].caught).count() as f64 / n,
        );
        println!("{n} balls: game {game:.3}, MLB {mlb:.3}");
        (game, mlb)
    };
    // Statcast's groups, hardest first: five stars, four, three, two and one, then routine.
    let groups = [
        (0.0, 0.25),
        (0.25, 0.5),
        (0.5, 0.75),
        (0.75, 0.95),
        (0.95, 1.01),
    ];
    let by_chance: Vec<f64> = groups
        .iter()
        .map(|g| share(&|k| k.chance >= g.0 && k.chance < g.1).0)
        .collect();
    assert!(
        by_chance.windows(2).all(|w| w[1] > w[0]),
        "an easier group is caught less often: {by_chance:.3?}"
    );
    assert!(
        by_chance[0] <= 0.25,
        "hardest group caught {:.3}",
        by_chance[0]
    );
    assert!(
        by_chance[4] >= 0.97,
        "routine group caught {:.3}",
        by_chance[4]
    );
    // The same middling balls, by the way he has to run.
    for (name, from, to) in [
        ("in", 0.0, 45.0),
        ("to the side", 60.0, 120.0),
        ("back", 150.0, 181.0),
    ] {
        println!("{name}");
        let (game, mlb) =
            share(&|k| (0.25..0.95).contains(&k.chance) && k.angle >= from && k.angle < to);
        assert!(
            (game - mlb).abs() <= 0.15,
            "running {name}: the game catches {game:.3}, MLB {mlb:.3}"
        );
    }
}
