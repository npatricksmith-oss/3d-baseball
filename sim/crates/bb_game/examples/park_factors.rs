//! cargo run --release -p bb_game --example park_factors -- 1000 [club IDs ...]
//! Both teams combined, identical seeds and still, dry 70 F air at local elevation.
use bb_game::{game::Game, park};

#[derive(Default, Clone, Copy)]
struct Totals {
    runs: u32,
    hr: u32,
    hits: u32,
    doubles: u32,
    triples: u32,
    foul_outs: u32,
}

fn play(index: u16, seed: u64) -> Totals {
    let mut game = Game::with_park(seed, false, &Default::default(), Default::default(), index);
    while game.step_pitch().is_some() {}
    let r = game.finish();
    assert!(r.complete, "park {index} seed {seed}");
    let mut t = Totals {
        foul_outs: r.foul_outs,
        ..Default::default()
    };
    for side in bb_stats::box_score(&r.log).unwrap().teams {
        t.runs += side.runs;
        t.hr += side.hr;
        t.hits += side.h - side.hr;
        t.doubles += side.doubles;
        t.triples += side.triples;
    }
    t
}

fn sample(index: u16, n: usize) -> Vec<Totals> {
    let mut games = vec![Totals::default(); n];
    let workers = std::thread::available_parallelism().unwrap().get();
    let size = n.div_ceil(workers);
    std::thread::scope(|s| {
        for (k, chunk) in games.chunks_mut(size).enumerate() {
            s.spawn(move || {
                for (i, game) in chunk.iter_mut().enumerate() {
                    *game = play(index, (k * size + i) as u64);
                }
            });
        }
    });
    games
}

fn main() {
    let mut args = std::env::args().skip(1);
    let n = args.next().map_or(1000, |a| a.parse().unwrap());
    assert!(n > 1);
    let mut clubs: Vec<u16> = args.map(|a| a.parse().unwrap()).collect();
    if clubs.is_empty() {
        clubs.extend(0..park::COUNT);
    }
    let reference = sample(park::REFERENCE, n);
    let count = n as f64;
    let base = reference.iter().map(|t| t.runs).sum::<u32>() as f64 / count;
    assert!(base > 0.);
    println!("| ID | Park | R/G | HR/G | Non-HR H/G | 2B/G | 3B/G | Foul outs/G | Factor | SE |");
    println!("|---:|:---|---:|---:|---:|---:|---:|---:|---:|---:|");
    for id in std::iter::once(park::REFERENCE).chain(clubs) {
        assert!(id == park::REFERENCE || id < park::COUNT);
        let games = if id == park::REFERENCE {
            reference.clone()
        } else {
            sample(id, n)
        };
        let mean = |f: fn(&Totals) -> u32| games.iter().map(f).sum::<u32>() as f64 / count;
        let runs = mean(|t| t.runs);
        let factor = runs / base;
        // Paired delta method for a ratio of means.
        let ss = games
            .iter()
            .zip(&reference)
            .map(|(a, b)| (a.runs as f64 - factor * b.runs as f64).powi(2))
            .sum::<f64>();
        let se = (ss / (count * (count - 1.))).sqrt() / base;
        println!(
            "| {id} | {} | {runs:.3} | {:.3} | {:.3} | {:.3} | {:.3} | {:.3} | {factor:.3} | {se:.3} |",
            park::get(id).name,
            mean(|t| t.hr),
            mean(|t| t.hits),
            mean(|t| t.doubles),
            mean(|t| t.triples),
            mean(|t| t.foul_outs)
        );
    }
}
