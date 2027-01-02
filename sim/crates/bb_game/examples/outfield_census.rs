//! Diagnostic (#857): in games with the physical outfield, who decided each
//! ball that an outfielder was the first to secure: his own glove, or the
//! ordinary fielding model. One row of totals.
//! `-- [first seed] [games] [settings]`.
use bb_game::{
    game::Game,
    live::outfield_fly::{Config, Handback},
};
use std::collections::BTreeMap;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let first: u64 = a.first().and_then(|s| s.parse().ok()).unwrap_or(0);
    let games: u64 = a.get(1).and_then(|s| s.parse().ok()).unwrap_or(10);
    let config = Config::parse(a.get(2).map_or("default", |s| s.as_str())).expect("settings");
    let mut n: BTreeMap<&str, usize> = BTreeMap::new();
    let (mut ticks, mut missing) = (0, 0);
    for seed in first..first + games {
        let mut game = Game::new(seed, true).with_outfield_fly(config);
        while let Some(step) = game.step_pitch() {
            let Some(track) = step.outfield_fly.as_deref() else {
                continue;
            };
            for man in &track.men {
                ticks += man.ticks;
                missing += man.missing_poses;
                let e = man.evidence;
                if e.hit.is_some() {
                    *n.entry("glove contact").or_default() += 1;
                }
                if e.missed.is_some() {
                    *n.entry("past his glove").or_default() += 1;
                }
            }
            let Some(&(t, id)) = step.viz.secured.first() else {
                continue;
            };
            if !(7..=9).contains(&(id & 0x7F)) || step.batted.is_none() {
                continue;
            }
            let air = step
                .batted
                .as_ref()
                .and_then(|p| p.first_bounce())
                .is_none_or(|down| t < down.0);
            let e = track.men.iter().find(|m| m.id == id).map(|m| m.evidence);
            let how = match e {
                Some(e) if e.control.is_some() => "own glove",
                Some(e) => match e.handed_back {
                    Some((_, Handback::Wall)) => "ordinary: wall",
                    Some((_, Handback::Dive)) => "ordinary: dive",
                    Some((_, Handback::LongShot)) => "ordinary: long shot",
                    Some((_, Handback::Hop)) => "ordinary: hop",
                    Some((_, Handback::Late)) => "ordinary: late",
                    None => "ordinary: no record",
                },
                None => "ordinary: no body",
            };
            let key: &'static str = Box::leak(
                format!("{} / {how}", if air { "in the air" } else { "after it came down" })
                    .into_boxed_str(),
            );
            *n.entry(key).or_default() += 1;
        }
    }
    println!("games {games} from seed {first}; body ticks {ticks}, missing poses {missing}");
    for (k, v) in n {
        println!("{v:6}  {k}");
    }
}
