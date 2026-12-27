//! Putouts, assists and errors in the standard games, with earned runs (issue #331), as the
//! statistics engine reads them from the logs. Checks that every out has one putout.
//! `errors_probe [games] [first seed] [list]`; `list` prints every play with an error.
use bb_schema::{ev::ErrorKind, log};
use bb_stats::{errors::fielding_errors, game::game_book, line::FldLine};
use std::collections::BTreeMap;

#[derive(Default)]
struct Tally {
    by_position: BTreeMap<u8, FldLine>,
    /// (kind, an out was lost) -> errors.
    kinds: BTreeMap<(u8, bool), u32>,
    /// (runs, earned runs, outs, hits, games).
    pitching: [u32; 5],
    /// Rows of misplays: (kind, lost out) -> all, and with a clean play in time.
    rows: BTreeMap<(u8, bool), [u32; 2]>,
    list: Vec<String>,
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let number = |i: usize, or: u64| args.get(i).and_then(|a| a.parse().ok()).unwrap_or(or);
    let (games, first) = (number(0, 200), number(1, 0));
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get() as u64);
    let tallies: Vec<Tally> = std::thread::scope(|sc| {
        let jobs: Vec<_> = (0..threads)
            .map(|k| sc.spawn(move || run((first + k..first + games).step_by(threads as usize))))
            .collect();
        jobs.into_iter().map(|j| j.join().unwrap()).collect()
    });
    let mut all = Tally::default();
    for t in tallies {
        for (p, l) in t.by_position {
            all.by_position.entry(p).or_default().add(&l);
        }
        for (k, n) in t.kinds {
            *all.kinds.entry(k).or_default() += n;
        }
        for (k, n) in t.rows {
            let e = all.rows.entry(k).or_default();
            (e[0], e[1]) = (e[0] + n[0], e[1] + n[1]);
        }
        for (a, b) in all.pitching.iter_mut().zip(t.pitching) {
            *a += b;
        }
        all.list.extend(t.list);
    }
    if args.get(2).is_some_and(|a| a == "list") {
        all.list.iter().for_each(|l| println!("{l}"));
    }
    println!("per club and 162 games: position, putouts, assists, errors, fielding percentage");
    let club = 162.0 / (2 * games) as f64;
    let mut total = FldLine::default();
    for (p, l) in &all.by_position {
        total.add(l);
        show(&p.to_string(), l, club);
    }
    show("all", &total, club);
    let [r, er, outs, h, n] = all.pitching;
    let per9 = |x: u32| 27.0 * x as f64 / outs as f64;
    println!(
        "{n} games: R/9 {:.2}, ERA {:.2}, unearned {:.1}% of runs, H/9 {:.2}",
        per9(r),
        per9(er),
        100.0 * (r - er) as f64 / r as f64,
        per9(h)
    );
    println!(
        "errors by kind (1 fielding, 2 throwing, 3 catching) and lost out: {:?}",
        all.kinds
    );
    println!(
        "rows by kind and lost out, [all, clean play in time]: {:?}",
        all.rows
    );
}

fn show(name: &str, l: &FldLine, club: f64) {
    let per = |x: u32| x as f64 * club;
    let chances = l.putouts + l.assists + l.errors;
    println!(
        "{name:>4} {:>8.1} {:>8.1} {:>7.1}   {:.3}",
        per(l.putouts),
        per(l.assists),
        per(l.errors),
        (l.putouts + l.assists) as f64 / chances.max(1) as f64
    );
}

fn run(seeds: impl Iterator<Item = u64>) -> Tally {
    let mut t = Tally::default();
    for seed in seeds {
        let result = bb_game::game::simulate_game(seed);
        let book = game_book(&result.log).unwrap();
        for side in &book.sides {
            for f in &side.fielders {
                t.by_position
                    .entry(f.who.position)
                    .or_default()
                    .add(&f.line);
            }
            let outs: u32 = side.pitchers.iter().map(|p| p.lines[0].outs).sum();
            let putouts: u32 = side.fielders.iter().map(|f| f.line.putouts).sum();
            assert_eq!(outs, putouts, "seed {seed}: each out has one putout");
            let p = side.pitching_total();
            for (a, b) in t.pitching.iter_mut().zip([p.r, p.er, p.outs, p.h, 0]) {
                *a += b;
            }
        }
        t.pitching[4] += 1;
        for play in log::read(&result.log).unwrap().plays {
            let events = play.events().unwrap();
            let evidence = events.iter().find_map(|e| e.body_as_scorer_evidence());
            for m in evidence
                .and_then(|e| e.misplays())
                .into_iter()
                .flat_map(|x| x.iter())
            {
                let e = t.rows.entry((m.kind().0, m.lost_out())).or_default();
                e[0] += 1;
                e[1] += (m.clean_margin_s() >= 0.15) as u32;
            }
            for e in fielding_errors(play) {
                *t.kinds.entry((e.kind.0, e.lost_out.is_some())).or_default() += 1;
                let kind = match e.kind {
                    ErrorKind::Fielding => "fielding",
                    ErrorKind::Throwing => "throwing",
                    _ => "catching",
                };
                t.list.push(format!(
                    "seed {seed} play {}: {kind} error by {} at {:.2} s, lost out {:?}, advanced {:?}",
                    play.play_index(),
                    e.fielder & 0x7f,
                    e.t,
                    e.lost_out,
                    e.advanced
                ));
            }
        }
    }
    t
}
