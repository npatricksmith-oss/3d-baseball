//! cargo run --release -p bb_game --example park_factors -- 1000 [--match-elevation] [club IDs ...]
//! Both teams combined, identical seeds and still, dry 70 F air at local elevation.
//! --match-elevation also plays Cedar Hollow at the selected club's elevation.
//! --csv START writes one row per completed game in seed batches, for long runs.
use bb_game::{game::Game, park, weather::Conditions};

#[derive(Default, Clone, Copy)]
struct Totals {
    runs: u32,
    hr: u32,
    hits: u32,
    doubles: u32,
    triples: u32,
    foul_outs: u32,
}

fn play(index: u16, elevation_ft: i16, seed: u64, csv: bool) -> Totals {
    let weather = Conditions {
        elevation_ft,
        ..Default::default()
    };
    let mut game = Game::with_park(seed, false, &Default::default(), weather, index);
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
    if csv {
        let digest: String = r.digest.iter().map(|b| format!("{b:02x}")).collect();
        println!(
            "{index},{elevation_ft},{seed},{},{},{},{},{},{},{},{}",
            t.runs,
            t.hr,
            t.hits,
            t.doubles,
            t.triples,
            t.foul_outs,
            r.warnings.join("|"),
            digest
        );
    }
    t
}

fn sample(n: usize, play_game: impl Fn(usize) -> Totals + Sync) -> Vec<Totals> {
    // Let each worker take the next seed when ready. Extra innings and long
    // plays vary in cost. Restore seed order before taking paired differences.
    use std::sync::atomic::{AtomicUsize, Ordering};
    let next = AtomicUsize::new(0);
    let workers = std::thread::available_parallelism().unwrap().get().min(n);
    let mut games = vec![Totals::default(); n];
    std::thread::scope(|s| {
        let tasks: Vec<_> = (0..workers)
            .map(|_| {
                s.spawn(|| {
                    let mut results = Vec::new();
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        if i >= n {
                            return results;
                        }
                        results.push((i, play_game(i)));
                    }
                })
            })
            .collect();
        for task in tasks {
            for (i, game) in task.join().unwrap() {
                games[i] = game;
            }
        }
    });
    games
}

// Ratio of means and paired delta-method standard error. The same seed
// supplies both observations, including the reference in the denominator.
fn factor(games: &[Totals], reference: &[Totals], stat: fn(&Totals) -> u32) -> (f64, f64) {
    let n = games.len() as f64;
    let mean = |xs: &[Totals]| xs.iter().map(stat).sum::<u32>() as f64 / n;
    let base = mean(reference);
    if base == 0. {
        return (f64::NAN, f64::NAN);
    }
    let ratio = mean(games) / base;
    let ss = games
        .iter()
        .zip(reference)
        .map(|(a, b)| (stat(a) as f64 - ratio * stat(b) as f64).powi(2))
        .sum::<f64>();
    (ratio, (ss / (n * (n - 1.))).sqrt() / base)
}

fn main() {
    let mut args = std::env::args().skip(1).peekable();
    let n = args.next().map_or(1000, |a| a.parse().unwrap());
    assert!(n > 1);
    if args.next_if(|a| a == "--csv").is_some() {
        let start: u64 = args.next().expect("starting seed").parse().unwrap();
        assert!(args.next().is_none());
        let sites: Vec<_> = (0..park::COUNT)
            .chain([park::REFERENCE])
            .map(park::get)
            .collect();
        println!("park,feet,seed,runs,hr,non_hr_hits,doubles,triples,foul_outs,warnings,digest");
        sample(n * sites.len(), |i| {
            let site = &sites[i % sites.len()];
            play(
                site.index,
                site.elevation_ft,
                start + (i / sites.len()) as u64,
                true,
            )
        });
        return;
    }
    let sample = |id, elevation, n| sample(n, |i| play(id, elevation, i as u64, false));
    let match_elevation = args.next_if(|a| a == "--match-elevation").is_some();
    let mut clubs: Vec<u16> = args.map(|a| a.parse().unwrap()).collect();
    if clubs.is_empty() {
        clubs.extend(0..park::COUNT);
    }
    assert!(clubs.iter().all(|&id| id < park::COUNT));
    let reference = sample(park::REFERENCE, Conditions::default().elevation_ft, n);
    println!(
        "| ID | Park | R/G | HR/G | Non-HR H/G | 2B/G | 3B/G | Foul outs/G | Run factor | SE | HR factor | SE |"
    );
    println!("|---:|:---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|");
    let print_row = |id, name: &str, games: &[Totals]| {
        let mean = |f: fn(&Totals) -> u32| games.iter().map(f).sum::<u32>() as f64 / n as f64;
        let (runs, se) = factor(games, &reference, |t| t.runs);
        let (hr, hr_se) = factor(games, &reference, |t| t.hr);
        println!(
            "| {id} | {name} | {:.3} | {:.3} | {:.3} | {:.3} | {:.3} | {:.3} | {runs:.3} | {se:.3} | {hr:.3} | {hr_se:.3} |",
            mean(|t| t.runs),
            mean(|t| t.hr),
            mean(|t| t.hits),
            mean(|t| t.doubles),
            mean(|t| t.triples),
            mean(|t| t.foul_outs)
        );
    };
    print_row(park::REFERENCE, park::get(park::REFERENCE).name, &reference);
    for id in clubs {
        let club = park::get(id);
        if match_elevation {
            let label = format!("Cedar Hollow at {} ft", club.elevation_ft);
            print_row(
                park::REFERENCE,
                &label,
                &sample(park::REFERENCE, club.elevation_ft, n),
            );
        }
        print_row(id, club.name, &sample(id, club.elevation_ft, n));
    }
}
