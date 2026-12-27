//! What the sun does to games (#148, docs/calibration/2026-12-25-lost-in-the-sun.md): each game
//! of a league season's parks, days and weather is played twice, with its sun and without.
//! `-- [first seed] [games]` (about 5 s for each game with a sun). Night games and cloudy days have no sun, so they are not played.
use bb_game::game::Game;
use bb_game::weather::Conditions;
use bb_rules::Event;

/// Balls hit, those caught in the air, plays called lost in the sun, and runs.
#[derive(Default, Clone, Copy)]
struct Tally([u32; 4]);

fn play(seed: u64, park: u16, weather: Conditions) -> Tally {
    let mut t = Tally::default();
    let mut g = Game::with_park(seed, false, &Default::default(), weather, park);
    while let Some(step) = g.step_pitch() {
        let caught = step
            .rules_events
            .iter()
            .any(|e| matches!(e, Event::Catch { .. }));
        t.0[0] += u32::from(step.batted.is_some());
        t.0[1] += u32::from(caught);
        t.0[2] += u32::from(step.viz.lost_in_sun.is_some());
    }
    let r = g.finish();
    t.0[3] = r.runs.iter().map(|&s| u32::from(s)).sum();
    t
}

fn main() {
    let mut a = std::env::args()
        .skip(1)
        .map(|s| s.parse::<u64>().expect("a number"));
    let (first, games) = (a.next().unwrap_or(0), a.next().unwrap_or(100));
    let (mut day, mut sunny) = (0, 0);
    let mut sums = [Tally::default(); 2];
    for seed in first..first + games {
        let (park, date) = ((seed % 30) as u16, 1 + (seed * 37 % 183) as u16);
        let weather = Conditions::seeded(seed, park, date);
        day += u32::from(weather.first_pitch_min < 17 * 60);
        if weather.sun(park, 1).is_none() {
            continue;
        }
        sunny += 1;
        for (sum, w) in sums.iter_mut().zip([
            weather,
            Conditions {
                sunny: false,
                ..weather
            },
        ]) {
            let t = play(seed, park, w);
            sum.0.iter_mut().zip(t.0).for_each(|(s, n)| *s += n);
        }
    }
    println!("{games} games, {day} by day, {sunny} with the sun out at first pitch");
    for (name, t) in ["with the sun", "without"].iter().zip(sums) {
        let [bip, caught, lost, runs] = t.0;
        println!("{name}: balls hit {bip}, caught {caught}, lost in the sun {lost}, runs {runs}");
    }
}
